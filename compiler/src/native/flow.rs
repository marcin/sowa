// Instrukcje: przypisania, warunki, pętle i match.

use super::data::Desc;
use super::expr::words;
use super::ir::*;
use super::lower::*;
use crate::ast::*;
use crate::codegen_rs::copy_loop;
use crate::moves::*;
use std::collections::HashSet;

impl<'a> Low<'a> {
    pub fn stmts(&mut self, ss: &[Stmt]) {
        for s in ss {
            let temps = self.b.temps();
            self.stmt(s);
            self.b.end_temps(temps);
        }
    }
    fn block(&mut self, ss: &[Stmt]) {
        self.open_scope();
        self.stmts(ss);
        self.close_scope();
    }

    fn stmt(&mut self, s: &Stmt) {
        let k = s as *const Stmt as usize;
        match s {
            Stmt::Set { name, is_var, expr, .. } => {
                if !is_var && self.append_to(name, expr) {
                    return;
                }
                let v = self.ex(expr);
                if let (false, Some(at)) = (*is_var, self.find(name)) {
                    return self.assign(at, v);
                }
                let steady = matches!(v.at, At::I(_) | At::M(Mem { base: Base::Reg(_), .. }));
                if v.tok.is_none() && !v.t.scalar() && !v.konst && steady && self.views.contains(&k) && self.note(k, &v.t) == v.t {
                    self.scopes.last_mut().unwrap().push(Var { name: name.clone(), key: k, t: v.t, at: v.at, tok: None, empty: false, range: None });
                    return;
                }
                self.declare(name, k, v);
            }
            Stmt::Return { expr, .. } => {
                let v = match expr {
                    Some(e) => self.ex(e),
                    None => Val::unit(),
                };
                self.return_(v);
            }
            Stmt::Expr { expr, .. } => {
                let v = self.ex(expr);
                self.done(v);
            }
            Stmt::If { cond, then, els, .. } => {
                let (yes, no, end) = (self.b.label(), self.b.label(), self.b.label());
                self.cond(cond, yes, no);
                self.ways(2, end, |g, i| {
                    g.b.start([yes, no][i]);
                    match (i, els) {
                        (0, _) => g.block(then),
                        (_, Some(e)) => g.block(e),
                        _ => {}
                    }
                });
                self.b.start(end);
            }
            Stmt::While { cond, body, .. } if self.copy_loop(cond, body) => {}
            Stmt::While { cond, body, .. } => {
                self.before_loop(body);
                let from = self.empties();
                let (top, go, end) = (self.b.label(), self.b.label(), self.b.label());
                self.b.jmp(top);
                self.b.deeper(1);
                self.b.start(top);
                let temps = self.b.temps();
                self.cond(cond, go, end);
                self.b.end_temps(temps);
                self.b.start(go);
                self.block(body);
                self.b.jmp(top);
                self.b.deeper(-1);
                self.set_empties(&from);
                self.b.start(end);
            }
            Stmt::For { var, iter, body, .. } => match iter.lines_call() {
                Some((m, tried)) => self.for_lines(k, var, m, tried, body),
                None => self.for_list(k, var, iter, body),
            },
            Stmt::Match { subjects, arms, line } => self.match_(subjects, arms, *line),
        }
    }

    // Zmienna z tekstem, który należy do niej.
    fn text_var(&self, name: &str) -> Option<(usize, usize)> {
        self.find(name).filter(|(i, j)| {
            let v = &self.scopes[*i][*j];
            v.t == Kt::Str && v.tok.is_some() && matches!(v.at, At::M(_))
        })
    }
    // `x = x + a + b`, gdy to ostatni odczyt starego x: dopisujemy do tekstu w zmiennej.
    fn append_to(&mut self, name: &str, e: &Expr) -> bool {
        let mut old = e;
        while let ExprKind::Bin { op: "+", l, .. } = &old.kind {
            old = l;
        }
        let (true, Some(x)) = (!std::ptr::eq(old, e) && self.moves.contains(&key(old)), self.text_var(name)) else { return false };
        if !matches!(&old.kind, ExprKind::Ident(n) if n == name) {
            return false;
        }
        self.stay = Some((key(old), x));
        let mut vs = self.plus(e);
        let at = self.scopes[x.0][x.1].at;
        if self.stay.take().is_some() && vs.len() > 1 && vs[0].tok.is_none() && vs[0].at == at {
            let a = vs.remove(0);
            self.grow(&a, vs);
            self.scopes[x.0][x.1].empty = false;
        } else {
            let v = self.glue(vs, true);
            self.assign(x, v);
        }
        true
    }

    // ---------- pętle ----------

    // Pętla, która dopisuje kolejne teksty z listy: jedno wywołanie.
    fn copy_loop(&mut self, cond: &Expr, body: &[Stmt]) -> bool {
        let Some(c) = copy_loop(cond, body, self.env) else { return false };
        let (Some(out), Some(i), Some(xs)) = (self.text_var(c.out), self.find(c.i), self.find(c.xs)) else { return false };
        let t = |(i, j): (usize, usize)| &self.scopes[i][j].t;
        if c.list || !self.moves.contains(&key(c.old)) || *t(i) != Kt::Int || *t(xs) != Kt::List(Kt::Str.into()) {
            return false;
        }
        let end = self.ex(c.end);
        let end = self.sure(end);
        if end.t != Kt::Int {
            self.done(end);
            return false;
        }
        let (to, l, from) = (self.read_var(out), self.read_var(xs), self.read_var(i));
        let args = vec![self.str_addr(&to), Opnd::R(self.int_reg(&l)), self.opnd(&from), self.opnd(&end)];
        let n = self.try_("s_all", args);
        self.done(end);
        self.scopes[out.0][out.1].empty = false;
        self.assign(i, Val::int(n));
        true
    }

    // Zmienna, przez którą wyrażenie dochodzi do wartości: x, x.pole, at(x, i).
    fn root(e: &Expr) -> Option<&str> {
        match &e.kind {
            ExprKind::Ident(n) => Some(n),
            ExprKind::Field { obj, .. } => Low::root(obj),
            ExprKind::Call { name, args } if name == "at" && args.len() == 2 => Low::root(&args[0].value),
            _ => None,
        }
    }
    // Wartość wyrażenia `e`, którą pętla czyta przez cały czas. Zostaje w zmiennej, gdy pętla tej
    // zmiennej nie zmienia.
    fn still(&mut self, e: &Expr, v: Val, set: &HashSet<String>, body: &[Stmt]) -> Val {
        let still = match Low::root(e) {
            Some(n) => !set.contains(n) && !taken_any(body, n, &self.moves),
            None => false,
        };
        if v.tok.is_some() || v.konst || still { v } else { self.own_val(v) }
    }
    fn for_list(&mut self, k: usize, var: &str, iter: &Expr, body: &[Stmt]) {
        let mut set = HashSet::new();
        assigned(body, &mut set);
        // Znaki i kawałki tekstu bierzemy po jednym, bez budowania listy.
        let text = match &iter.kind {
            ExprKind::Call { name, args } if !self.fns.contains_key(name.as_str()) => match (name.as_str(), &args[..]) {
                ("chars", [t]) => Some((&t.value, "")),
                ("split", [t, Arg { value: Expr { kind: ExprKind::Str(p), .. }, .. }]) if !p.is_empty() => Some((&t.value, p.as_str())),
                _ => None,
            },
            _ => None,
        };
        let l = match text {
            Some((t, sep)) => {
                let v = self.ex(t);
                if v.t == Kt::Str {
                    let v = self.still(t, v, &set, body);
                    return self.for_text(k, var, v, sep, body);
                }
                if sep.is_empty() {
                    self.dyn_call("b_chars_", vec![v])
                } else {
                    let p = self.text(sep);
                    self.dyn_call("b_split_", vec![v, p])
                }
            }
            None => self.ex(iter),
        };
        let l = self.listed(l);
        let l = self.still(iter, l, &set, body);
        self.before_loop(body);
        let from = self.empties();
        let only = self.sole(&l);
        let t = l.t.elem();
        let taken = taken_any(body, var, &self.moves);
        self.each(&l, &mut |g, m, _| {
            g.open_scope();
            g.element(var, k, &t, m, only, set.contains(var), taken);
            g.stmts(body);
            g.close_scope();
        });
        self.set_empties(&from);
        self.done(l);
    }
    // Kawałki tekstu `v` między `sep` albo, gdy `sep` jest pusty, jego znaki.
    fn for_text(&mut self, k: usize, var: &str, v: Val, sep: &str, body: &[Stmt]) {
        let m = self.mem(&v);
        // Początek i długość: krótki tekst leży w samej wartości.
        let (p, n) = (self.b.int(), self.b.int());
        let (long, ready) = (self.b.label(), self.b.label());
        if sep.is_empty() {
            let short = self.b.label();
            self.b.ins(Ins::Load(Size::B, n, m.at(15)));
            self.b.br(Cc::Lo, n, Opnd::I(16), short, long);
            self.b.start(short);
            self.b.ins(Ins::Addr(p, m));
            self.b.jmp(ready);
            self.b.start(long);
            self.b.ins(Ins::Load(Size::X, p, m));
            self.b.ins(Ins::Load(Size::W, n, m.at(8)));
            self.b.jmp(ready);
            self.b.start(ready);
        } else {
            let off = self.data.text(sep.as_bytes());
            self.b.ins(Ins::Data(p, off));
            self.b.ins(Ins::Int(n, sep.len() as i64));
        }
        // Miejsce następnego kawałka; po ostatnim −1.
        let i = self.b.int();
        self.b.ins(Ins::Int(i, 0));
        self.before_loop(body);
        let from = self.empties();
        let (top, go, end) = (self.b.label(), self.b.label(), self.b.label());
        self.b.jmp(top);
        self.b.deeper(1);
        self.b.start(top);
        let temps = self.b.temps();
        // Miejsce zmiennej, a nie tymczasowe: te są do użycia ponownie już po pierwszej instrukcji.
        let x = self.b.place(Kt::Str.size());
        if sep.is_empty() {
            let (some, one, wide) = (self.b.label(), self.b.label(), self.b.label());
            self.b.br(Cc::Lt, i, Opnd::R(n), some, end);
            self.b.start(some);
            let c = self.b.int();
            self.b.ins(Ins::LoadX(Size::B, c, p, i));
            self.b.br(Cc::Lo, c, Opnd::I(128), one, wide);
            self.b.start(wide);
            let q = self.b.int();
            self.b.ins(Ins::Bin(Alu::Add, q, p, Opnd::R(i)));
            let o = self.addr(x);
            let step = self.call_r("s_first", vec![o, Opnd::R(q)]);
            self.b.ins(Ins::Bin(Alu::Add, i, i, Opnd::R(step)));
            self.b.jmp(go);
            self.b.start(one);
            self.b.ins(Ins::Store(Size::X, Opnd::R(c), x));
            self.b.ins(Ins::Store(Size::X, Opnd::I(1 << 56), x.at(8)));
            self.b.ins(Ins::Bin(Alu::Add, i, i, Opnd::I(1)));
            self.b.jmp(go);
        } else {
            let some = self.b.label();
            self.b.br(Cc::Ge, i, Opnd::I(0), some, end);
            self.b.start(some);
            let (o, t) = (self.addr(x), self.addr(m));
            let r = self.call_r("s_piece", vec![o, t, Opnd::R(i), Opnd::R(p), Opnd::R(n)]);
            self.b.ins(Ins::Mov(i, r));
            self.b.jmp(go);
        }
        self.b.start(go);
        self.open_scope();
        if self.note(k, &Kt::Str) == Kt::Str {
            self.add_var(var, k, Kt::Str, At::M(x), None);
        } else {
            let x = self.owned(Kt::Str, At::M(x));
            self.declare(var, k, x);
        }
        self.stmts(body);
        self.close_scope();
        self.b.end_temps(temps);
        self.b.jmp(top);
        self.b.deeper(-1);
        self.set_empties(&from);
        self.b.start(end);
        self.done(v);
    }
    // Zmienna z elementem listy. Element, którego kod nie zabiera ani nie zmienia, jest tylko czytany.
    pub fn element(&mut self, name: &str, k: usize, t: &Kt, m: Mem, only: Option<Reg>, set: bool, taken: bool) {
        let x = self.load(m, t);
        let kt = self.note(k, t);
        if (taken || set) && !t.scalar() && kt == *t {
            let at = self.taken_from(m, x, only);
            let to = self.fresh(t);
            self.put(at, t, to);
            self.add_var(name, k, t.clone(), to, None);
        } else if set || kt != *t {
            self.declare(name, k, x);
        } else {
            self.scopes.last_mut().unwrap().push(Var { name: name.into(), key: k, t: t.clone(), at: x.at, tok: None, empty: false, range: None });
        }
    }
    // Wiersze albo kawałki pliku i wejścia: czytane po jednym.
    fn for_lines(&mut self, k: usize, var: &str, m: &Expr, tried: bool, body: &[Stmt]) {
        let ExprKind::Method { obj, name, targs, args } = &m.kind else { unreachable!() };
        let items: Vec<&Expr> = std::iter::once(&**obj).chain(args.iter().map(|a| &a.value)).collect();
        let vs = self.in_order(&items);
        let names: Vec<Option<&str>> = args.iter().map(|a| a.name.as_deref()).collect();
        let (d, vs) = self.call_desc(m.line, name, vs, &names, targs);
        let p = self.array(vs);
        let (bad, o) = self.dyn_out();
        let l = self.try_("lines", vec![o, Opnd::I(d as i64), p]);
        let (ok, no) = (self.b.label(), self.b.label());
        self.b.br(Cc::Ne, l, Opnd::I(0), ok, no);
        self.b.start(no);
        self.aside(|g| {
            if tried {
                let v = g.owned(Kt::Dyn, At::M(bad));
                return g.return_(v);
            }
            let e = g.call_r("lines_bad", vec![o]);
            g.b.fail(e);
        });
        self.b.start(ok);
        let l = self.owned(Kt::Lines, At::I(Opnd::R(l)));
        self.before_loop(body);
        let from = self.empties();
        let (top, go, end) = (self.b.label(), self.b.label(), self.b.label());
        self.b.jmp(top);
        self.b.deeper(1);
        self.b.start(top);
        let temps = self.b.temps();
        let p = self.opnd(&l);
        let (r, t, at) = if name == "chunks" {
            let r = self.try_("chunks_next", vec![p]);
            (r, Kt::Bytes, At::I(Opnd::R(r)))
        } else {
            let line = self.temp(&Kt::Str);
            let o = self.addr(line);
            (self.try_("lines_next", vec![o, p]), Kt::Str, At::M(line))
        };
        self.b.br(Cc::Ne, r, Opnd::I(0), go, end);
        self.b.start(go);
        self.open_scope();
        let v = self.owned(t, at);
        self.declare(var, k, v);
        self.stmts(body);
        self.close_scope();
        self.b.end_temps(temps);
        self.b.jmp(top);
        self.b.deeper(-1);
        self.set_empties(&from);
        self.b.start(end);
        self.done(l);
    }

    // ---------- match ----------

    fn match_(&mut self, subjects: &[Expr], arms: &[Arm], line: usize) {
        let items: Vec<&Expr> = subjects.iter().collect();
        let vs = self.in_order(&items);
        let vs: Vec<Val> = vs.into_iter().map(|v| self.sure(v)).collect();
        let vs: Vec<Val> = vs
            .into_iter()
            .map(|v| match v.t {
                // Pomocniki pytają o wartość w pamięci.
                Kt::Dyn => {
                    let m = self.mem(&v);
                    Val { at: At::M(m), ..v }
                }
                _ => v,
            })
            .collect();
        // Tekst porównywany z kilkoma stałymi czytamy raz.
        let read: Vec<Option<[Reg; 2]>> = (0..vs.len())
            .map(|j| {
                let n = arms.iter().filter(|a| matches!(a.pats.get(j), Some(Pat::Str(t)) if words(t).is_some())).count();
                (vs[j].t == Kt::Str && n > 1).then(|| {
                    let m = self.mem(&vs[j]);
                    [0, 8].map(|off| {
                        let r = self.b.int();
                        self.b.ins(Ins::Load(Size::X, r, m.at(off)));
                        r
                    })
                })
            })
            .collect();
        // Każda gałąź zaczyna z tematami i sama je zwalnia.
        let held = self.b.save();
        for v in &vs {
            if let Some(t) = v.tok {
                self.b.let_go(t);
            }
        }
        let starts: Vec<Label> = (0..=arms.len()).map(|_| self.b.label()).collect();
        let end = self.b.label();
        self.b.jmp(starts[0]);
        self.ways(arms.len() + 1, end, |g, i| {
            g.b.start(starts[i]);
            g.b.restore(held.clone());
            let Some(arm) = arms.get(i) else {
                let mut d = Desc::default();
                let file = g.file;
                d.s(&mut g.data, file).n(line as u32).n(vs.len() as u32);
                let d = g.data.put(&d);
                let p = g.array(vs.clone());
                let e = g.call_r("v_nomatch", vec![Opnd::I(d as i64), p]);
                return g.b.fail(e);
            };
            let next = starts[i + 1];
            let all = matches!(&arm.pats[..], [Pat::Wild]);
            if !all {
                for (j, (p, v)) in arm.pats.iter().zip(&vs).enumerate() {
                    if let (Pat::Str(t), Some(rs)) = (p, read[j]) {
                        if let Some((a, b)) = words(t) {
                            for (r, w) in rs.into_iter().zip([a, b]) {
                                let ok = g.b.label();
                                g.b.br(Cc::Eq, r, Opnd::I(w as i64), ok, next);
                                g.b.start(ok);
                            }
                            continue;
                        }
                    }
                    g.test(p, &Val { tok: None, ..v.clone() }, next);
                }
            }
            g.open_scope();
            for (j, v) in vs.iter().enumerate() {
                match arm.pats.get(j) {
                    Some(p) if !all => g.bind(p, v.clone()),
                    _ => g.done(v.clone()),
                }
            }
            g.stmts(&arm.body);
            g.close_scope();
        });
        self.b.start(end);
    }
    // Skok do `no`, gdy wartość nie pasuje do wzorca. Wartość zostaje na miejscu.
    fn test(&mut self, p: &Pat, v: &Val, no: Label) {
        match p {
            Pat::Wild | Pat::Bind(_) => {}
            Pat::Str(t) => {
                let ok = self.b.label();
                let c = self.is_text(v.clone(), t);
                self.jump(c, ok, no);
                self.b.start(ok);
            }
            Pat::List(ps) => {
                let Some(l) = self.as_list(v, no) else { return };
                let r = self.int_reg(&l);
                let n = self.len(r);
                let ok = self.b.label();
                self.b.br(Cc::Eq, n, Opnd::I(ps.len() as i64), ok, no);
                self.b.start(ok);
                for (i, p) in ps.iter().enumerate() {
                    if !matches!(p, Pat::Wild | Pat::Bind(_)) {
                        let x = self.item(&l, i);
                        self.test(p, &x, no);
                    }
                }
            }
            Pat::Name { name, .. } => {
                if self.env.is_type(name) || self.env.variants.contains_key(name.as_str()) {
                    let t = self.name_type(name);
                    self.fits_type(t, v, no, false);
                }
            }
        }
    }
    fn name_type(&mut self, name: &str) -> &'static TypeExpr {
        if let Some(t) = self.named.get(name) {
            return t;
        }
        let t = crate::vm::named(name);
        self.named.insert(name.into(), t);
        t
    }
    // Lista pod wartością. None: ta wartość nigdy nie jest listą.
    fn as_list(&mut self, v: &Val, no: Label) -> Option<Val> {
        match v.t {
            Kt::List(_) => Some(v.clone()),
            Kt::Uni(u) => {
                let arm = u.arms().iter().find(|a| matches!(a, Kt::List(_))).or(u.arms().iter().find(|a| **a == Kt::Dyn));
                let Some(arm) = arm else {
                    self.b.jmp(no);
                    return None;
                };
                let p = self.int_reg(v);
                let r = self.arm_of(p);
                let (n, ok) = (self.arm_rep(arm), self.b.label());
                self.b.br(Cc::Eq, r, Opnd::I(n as i64), ok, no);
                self.b.start(ok);
                let x = self.inside(p, arm);
                self.as_list(&x, no)
            }
            Kt::Dyn => {
                let m = self.mem(v);
                let tag = self.b.int();
                self.b.ins(Ins::Load(Size::B, tag, m));
                let ok = self.b.label();
                self.b.br(Cc::Eq, tag, Opnd::I(9), ok, no);
                self.b.start(ok);
                Some(self.load(m.at(8), &Kt::list(Kt::Dyn)))
            }
            _ => {
                self.b.jmp(no);
                None
            }
        }
    }
    fn item(&mut self, l: &Val, i: usize) -> Val {
        let r = self.int_reg(l);
        let t = l.t.elem();
        let m = self.items(r);
        self.load(m.at(i as i32 * t.step() as i32), &t)
    }
    // Zmienne wzorca, który już pasuje. Zabiera wartość.
    fn bind(&mut self, p: &Pat, v: Val) {
        let k = p as *const Pat as usize;
        match p {
            Pat::Bind(n) => self.declare(n, k, v),
            Pat::Name { name, bind: Some(n) } => {
                let mut v = v;
                if v.t == Kt::Dyn && self.env.is_type(name) {
                    let t = self.name_type(name);
                    let t = self.kt_of(t);
                    v = self.coerce(v, &t);
                } else if let Kt::Uni(_) = v.t {
                    let t = self.name_type(name);
                    let t = self.kt_of(t);
                    v = self.narrow(v, &t);
                }
                self.declare(n, k, v)
            }
            Pat::List(ps) => {
                if ps.iter().any(binds) {
                    let never = self.b.label();
                    let lent = Val { tok: None, ..v.clone() };
                    let lent = match lent.t {
                        Kt::Uni(u) => {
                            let list = u.arms().iter().find(|a| matches!(a, Kt::List(_)));
                            let p = self.int_reg(&lent);
                            self.inside(p, list.unwrap_or(&Kt::Dyn))
                        }
                        _ => lent,
                    };
                    let l = if lent.t == Kt::Dyn {
                        let m = self.mem(&lent);
                        Some(self.load(m.at(8), &Kt::list(Kt::Dyn)))
                    } else {
                        self.as_list(&lent, never)
                    };
                    if let Some(l) = l {
                        for (i, p) in ps.iter().enumerate().filter(|(_, p)| binds(p)) {
                            let x = self.item(&l, i);
                            self.bind(p, x);
                        }
                    }
                }
                self.done(v);
            }
            _ => self.done(v),
        }
    }
}

fn binds(p: &Pat) -> bool {
    match p {
        Pat::Bind(_) | Pat::Name { bind: Some(_), .. } => true,
        Pat::List(ps) => ps.iter().any(binds),
        _ => false,
    }
}
