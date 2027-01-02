// Wywołania: funkcje programu, rekordy, warianty, funkcje wbudowane i metody.

use crate::runtime::pl;
use super::data::Desc;
use super::expr::LEN;
use super::ir::*;
use super::lower::*;
use crate::ast::*;
use crate::env::builtin_fn;
use crate::moves::*;
use std::collections::HashSet;

impl<'a> Low<'a> {
    pub fn call_expr(&mut self, e: &Expr, name: &str, args: &[Arg]) -> Val {
        if self.fns.contains_key(name) {
            return self.call_fn(name, args);
        }
        let items: Vec<&Expr> = args.iter().map(|a| &a.value).collect();
        if let Some(fs) = self.fields(name) {
            let count = |f: &Field| args.iter().filter(|a| a.name.as_deref() == Some(f.name.as_str())).count();
            if args.len() == fs.len() && fs.iter().all(|f| count(f) == 1) {
                return self.record(name, fs, args);
            }
        }
        let rec = self.env.record_fields(name).is_some();
        if rec || self.env.variant_fields(name).is_some() {
            let vs = self.in_order(&items);
            let mut d = Desc::default();
            d.n(!rec as u32).s(&mut self.data, name).n(args.len() as u32);
            for a in args {
                d.s(&mut self.data, a.name.as_deref().unwrap_or(""));
            }
            let d = self.data.put(&d);
            return self.described("v_mk", d, vs);
        }
        let Some((arity, _)) = builtin_fn(name) else {
            let what = match name.strip_prefix(crate::rustlib::CALL) {
                Some(f) => t!("{} is in Rust", "{} jest w Ruście", f),
                None => t!("a call to {}", "wywołanie {}", name),
            };
            self.odd.get_or_insert(what);
            return Val::unit();
        };
        self.builtin(e, name, arity, &items)
    }

    // ---------- funkcje programu ----------

    fn call_fn(&mut self, name: &str, args: &[Arg]) -> Val {
        let s = &self.fns[name];
        let (d, ret) = (s.decl, s.ret.clone());
        let (mut params, mut lent) = (s.params.clone(), s.lent.clone());
        let mut to: Vec<Option<usize>> = vec![];
        let mut i = 0;
        for a in args {
            to.push(match &a.name {
                Some(n) => d.params.iter().position(|p| &p.name == n),
                None => {
                    i += 1;
                    Some(i - 1).filter(|k| *k < params.len())
                }
            });
        }
        // Argument, którego funkcja nie zna, nie jest liczony.
        let all: Vec<&Expr> = args.iter().map(|a| &a.value).collect();
        let known = |x: &&Expr| to[all.iter().position(|y| std::ptr::eq(*y, *x)).unwrap()].is_some();
        let items: Vec<&Expr> = all.iter().copied().filter(known).collect();
        let order: Vec<&Expr> = args_order(&all).into_iter().filter(known).collect();
        let mut got: Vec<Option<Val>> = params.iter().map(|_| None).collect();
        for (v, p) in self.sequence(&items, &order).into_iter().zip(to.into_iter().flatten()) {
            if let Some(old) = got[p].replace(v) {
                self.done(old);
            }
        }
        let fits = |v: &Option<Val>, t: &Kt| {
            v.as_ref().is_some_and(|v| *t == Kt::Dyn || v.t == Kt::Never || v.t.fits(t) || (&v.t, t) == (&Kt::Int, &Kt::Float))
        };
        let id = if got.iter().zip(&params).all(|(v, t)| fits(v, t)) {
            self.want(name)
        } else {
            // Rodzaj znany dopiero w trakcie: wersja, która sprawdza typy. Jako Dyn nie idą do niej argumenty,
            // których typ już wynika z rodzaju, bo zamiana rekordu albo listy przepisuje ją w całości.
            let dyns: Vec<bool> =
                got.iter().zip(&params).zip(&d.params).map(|((v, t), p)| !(fits(v, t) && self.trusted(&p.ty, t))).collect();
            params = Low::loose(&params, &dyns);
            lent = vec![false; params.len()];
            self.want_any(name, &dyns)
        };
        let vs = got.into_iter().map(|v| v.unwrap_or_else(Val::unit)).collect();
        self.call_sig(id, &ret, &params, &lent, vs)
    }

    fn record(&mut self, name: &str, fs: &[Field], args: &[Arg]) -> Val {
        let items: Vec<&Expr> = args.iter().map(|a| &a.value).collect();
        let t = Kt::Rec(self.intern(name));
        let l = self.rec_layout(&t);
        let mut by: Vec<Option<Val>> = fs.iter().map(|_| None).collect();
        for (v, a) in self.in_order(&items).into_iter().zip(args) {
            by[fs.iter().position(|f| Some(f.name.as_str()) == a.name.as_deref()).unwrap()] = Some(v);
        }
        let mut vs = vec![];
        for ((f, v), (_, t, _)) in fs.iter().zip(by).zip(l.fields.iter()) {
            let wh = self.wh_field(name, &f.name);
            vs.push(self.checked(v.unwrap(), &f.ty, wh, t));
        }
        let rep = self.rep(&t);
        let r = self.call_r("alloc", vec![Opnd::I(l.size as i64)]);
        let m = Mem { base: Base::Reg(r), off: 0 };
        self.b.ins(Ins::Store(Size::X, Opnd::I(rep as i64), m.at(8)));
        for (v, (_, t, off)) in vs.into_iter().zip(l.fields.iter()) {
            let at = self.own(v);
            self.store(at, t, m.at(*off as i32));
        }
        self.owned(t, At::I(Opnd::R(r)))
    }

    // ---------- listy i lambdy ----------

    // Element listy tego rodzaju: bardzo zagnieżdżone listy trzymają wartości dynamiczne.
    pub fn el_kind(t: &Kt) -> Kt {
        if Kt::list(t.clone()) == Kt::Dyn { Kt::Dyn } else { t.clone() }
    }
    // Wartość jako lista. Inna wartość to błąd.
    pub fn listed(&mut self, v: Val) -> Val {
        if let Kt::List(_) = v.t {
            return v;
        }
        let v = self.to_dyn(v);
        let at = self.own(v);
        let m = self.mem_at(at, &Kt::Dyn);
        let a = self.addr(m);
        let r = self.try_("v_iter", vec![a]);
        self.owned(Kt::list(Kt::Dyn), At::I(Opnd::R(r)))
    }
    // Lista, po której chodzi lambda. Zostaje w zmiennej, gdy lambda też ją czyta.
    fn source(&mut self, xs: &Expr, inner: &HashSet<String>) -> Val {
        if let ExprKind::Ident(n) = &xs.kind {
            if let (Some(at), true) = (self.find(n), inner.contains(n)) {
                return self.read_var(at);
            }
        }
        self.ex(xs)
    }

    // map i filter: ciało lambdy trafia wprost do pętli.
    fn map_filter(&mut self, e: &Expr, obj: &Expr, name: &str, le: &Expr) -> Val {
        let ExprKind::Lambda { param, body } = &le.kind else { unreachable!() };
        self.mark_lambda(param, body);
        let mut inner = expr_names(le);
        inner.remove(param);
        let o = self.source(obj, &inner);
        if let Kt::List(_) = o.t {
            let out = if name == "map" { self.mapped(&o, le) } else { self.filtered(&o, le) };
            self.done(o);
            return out;
        }
        // Lista w środku wartości dynamicznej.
        let (o, _) = self.seen(o);
        let m = self.mem(&o);
        let tag = self.b.int();
        self.b.ins(Ins::Load(Size::B, tag, m));
        let (yes, no) = (self.b.label(), self.b.label());
        self.b.br(Cc::Eq, tag, Opnd::I(9), yes, no);
        self.b.start(no);
        self.aside(|g| {
            let v = Val { tok: None, ..o.clone() };
            let v = g.invoke(e, name, vec![v, Val::unit()], &[None], &[]);
            g.done(v);
            let r = g.call_r("v_orblock", vec![]);
            g.b.fail(r);
        });
        self.b.start(yes);
        let l = self.load(m.at(8), &Kt::list(Kt::Dyn));
        let out = if name == "map" { self.mapped(&l, le) } else { self.filtered(&l, le) };
        self.done(o);
        out
    }
    // Pętla po elementach listy `l`, która w tym czasie się nie zmienia.
    pub fn each(&mut self, l: &Val, go: &mut dyn FnMut(&mut Self, Mem, Reg)) {
        let t = l.t.elem();
        let l = self.int_reg(l);
        let n = self.len(l);
        let Base::Reg(p) = self.items(l).base else { unreachable!() };
        let i = self.b.int();
        self.b.ins(Ins::Int(i, 0));
        let (top, body, end) = (self.b.label(), self.b.label(), self.b.label());
        self.b.jmp(top);
        self.b.deeper(1);
        self.b.start(top);
        self.b.br(Cc::Lt, i, Opnd::R(n), body, end);
        self.b.start(body);
        let temps = self.b.temps();
        let m = self.elem_at(p, i, &t);
        go(self, m, i);
        self.b.end_temps(temps);
        self.b.ins(Ins::Bin(Alu::Add, i, i, Opnd::I(1)));
        self.b.jmp(top);
        self.b.deeper(-1);
        self.b.start(end);
    }
    // Wynik lambdy dla elementu w `m`. Element, którego lambda nie zabiera, jest tylko czytany.
    fn applied(&mut self, le: &Expr, t: &Kt, m: Mem, only: Option<Reg>, go: &mut dyn FnMut(&mut Self, &Expr)) {
        let ExprKind::Lambda { param, body } = &le.kind else { unreachable!() };
        let mut set = HashSet::new();
        let taken = match body {
            LambdaBody::Expr(x) => taken_in(x, param, &self.moves),
            LambdaBody::Block(ss) => {
                assigned(ss, &mut set);
                taken_any(ss, param, &self.moves)
            }
        };
        self.open_scope();
        self.element(param, key(le), t, m, only, set.contains(param), taken);
        go(self, le);
        self.close_scope();
    }
    // Element na własność: z listy, która nie ma innych właścicieli (`only` = 1), znika.
    pub fn taken_from(&mut self, m: Mem, x: Val, only: Option<Reg>) -> At {
        let Some(only) = only else { return self.own(x) };
        let t = x.t.clone();
        let at = match x.at {
            At::M(from) => {
                let to = self.temp(&t);
                self.copy(to, from, t.size());
                At::M(to)
            }
            at => at,
        };
        let (one, many, end) = (self.b.label(), self.b.label(), self.b.label());
        self.b.br(Cc::Ne, only, Opnd::I(0), one, many);
        self.b.start(one);
        self.zero(At::M(m), &t);
        self.b.jmp(end);
        self.b.start(many);
        self.inc(at, &t);
        self.b.jmp(end);
        self.b.start(end);
        at
    }
    // Czy lista ma jednego właściciela i jest nim to wyrażenie.
    pub fn sole(&mut self, l: &Val) -> Option<Reg> {
        l.tok?;
        if l.t.elem().scalar() {
            return None;
        }
        let r = self.int_reg(l);
        let (c, d) = (self.b.int(), self.b.int());
        self.b.ins(Ins::Load(Size::X, c, Mem { base: Base::Reg(r), off: 0 }));
        self.b.ins(Ins::Set(Cc::Eq, d, c, Opnd::I(1)));
        Some(d)
    }
    fn lambda_value(&mut self, le: &Expr) -> Val {
        let ExprKind::Lambda { body, .. } = &le.kind else { unreachable!() };
        let ss = match body {
            LambdaBody::Expr(x) => return self.ex(x),
            LambdaBody::Block(ss) => ss,
        };
        self.views.extend(ref_lets(ss, &self.moves));
        let k = key(le) + 3;
        let t = self.note(k, &Kt::Never);
        let at = self.fresh(&t);
        let exit = self.b.label();
        let keep = self.b.held();
        self.rets.push(RetTo { t: t.clone(), at, exit, keep, ty: None, seen: vec![], got: Kt::Never, key: k, lam: false });
        self.open_scope();
        self.stmts(ss);
        self.fall_off();
        self.close_scope();
        self.rets.pop();
        self.b.start(exit);
        self.owned(t, at)
    }
    pub fn mapped(&mut self, l: &Val, le: &Expr) -> Val {
        let k = key(le) + 5;
        let to = Low::el_kind(&self.note(k, &Kt::Never));
        let el = self.el(&to);
        let r = self.int_reg(l);
        let n = self.len(r);
        // Długość rośnie z każdym wynikiem, więc przy błędzie zwolnią się tylko zapisane.
        let out = self.call_r("l_room", vec![Opnd::I(el as i64), Opnd::R(n)]);
        let v = self.owned(Kt::list(to.clone()), At::I(Opnd::R(out)));
        let Base::Reg(q) = self.items(out).base else { unreachable!() };
        let only = self.sole(l);
        let t = l.t.elem();
        self.each(l, &mut |g, m, i| {
            g.applied(le, &t, m, only, &mut |g, le| {
                let v = g.lambda_value(le);
                if Low::el_kind(&g.note(k, &v.t)) != to {
                    return g.done(v);
                }
                let v = g.coerce(v, &to);
                let at = g.own(v);
                let m = g.elem_at(q, i, &to);
                g.store(at, &to, m);
                let n = g.b.int();
                g.b.ins(Ins::Bin(Alu::Add, n, i, Opnd::I(1)));
                g.b.ins(Ins::Store(Size::X, Opnd::R(n), Mem { base: Base::Reg(out), off: LEN }));
            })
        });
        v
    }
    fn filtered(&mut self, l: &Val, le: &Expr) -> Val {
        let ExprKind::Lambda { body, .. } = &le.kind else { unreachable!() };
        let t = l.t.elem();
        let el = self.el(&t);
        let out = self.call_r("l_room", vec![Opnd::I(el as i64), Opnd::I(0)]);
        let v = self.owned(l.t.clone(), At::I(Opnd::R(out)));
        self.each(l, &mut |g, m, _| {
            let (yes, no) = (g.b.label(), g.b.label());
            let keep = g.b.int();
            g.applied(le, &t, m, None, &mut |g, le| match body {
                LambdaBody::Expr(x) => {
                    let (a, b, end) = (g.b.label(), g.b.label(), g.b.label());
                    g.cond(x, a, b);
                    for (l, n) in [(a, 1), (b, 0)] {
                        g.b.start(l);
                        g.b.ins(Ins::Int(keep, n));
                        g.b.jmp(end);
                    }
                    g.b.start(end);
                }
                LambdaBody::Block(_) => {
                    let v = g.lambda_value(le);
                    let o = g.boolean(v);
                    g.put(At::I(o), &Kt::Bool, At::I(Opnd::R(keep)));
                }
            });
            g.b.br(Cc::Ne, keep, Opnd::I(0), yes, no);
            g.b.start(yes);
            let x = g.load(m, &t);
            let at = g.own(x);
            let r = g.push(out, at, &t, el);
            g.b.ins(Ins::Mov(out, r));
            g.b.jmp(no);
            g.b.start(no);
        });
        v
    }

    // ---------- metody ----------

    pub fn method(&mut self, e: &Expr, obj: &Expr, name: &str, targs: &[TypeExpr], args: &[Arg]) -> Val {
        let positional = targs.is_empty() && args.iter().all(|a| a.name.is_none());
        // threads.map(lista, lambda) liczy tu po kolei: wynik jest ten sam.
        if let ("map", [l, _]) = (name, args) {
            return self.method(e, &l.value, name, targs, &args[1..]);
        }
        if let (true, "map" | "filter", [a]) = (positional, name, args) {
            if let ExprKind::Lambda { param, body } = &a.value.kind {
                let mut set = HashSet::new();
                if let LambdaBody::Block(ss) = body {
                    assigned(ss, &mut set);
                }
                set.remove(param);
                // Zmienna z otoczenia przypisywana w lambdzie zmienia się tylko w kopii.
                if !set.iter().any(|n| self.find(n).is_some()) {
                    return self.map_filter(e, obj, name, &a.value);
                }
            }
        }
        let items: Vec<&Expr> = std::iter::once(obj).chain(args.iter().map(|a| &a.value)).collect();
        let mut vs = self.in_order(&items);
        let line = Opnd::I(e.line as i64);
        match (name, positional, &mut vs[..]) {
            ("write", true, [_, x]) if x.t == Kt::Str => {
                let x = vs.pop().unwrap();
                let (c, a) = self.seen(vs.pop().unwrap());
                let (m, o) = self.dyn_out();
                let t = self.str_addr(&x);
                self.try_("write_", vec![o, a, t, line]);
                self.done(x);
                self.done(c);
                return self.owned(Kt::Dyn, At::M(m));
            }
            ("int", true, [_, a, b]) if a.t == Kt::Int && b.t == Kt::Int => {
                let (a, b) = (self.opnd(a), self.opnd(b));
                let (c, p) = self.seen(vs.swap_remove(0));
                let r = self.try_("random", vec![p, a, b, line]);
                self.done(c);
                return Val::int(r);
            }
            ("choice", true, [_, l]) if matches!(l.t, Kt::List(_)) => {
                let l = vs.pop().unwrap();
                let (c, p) = self.seen(vs.pop().unwrap());
                let t = l.t.elem();
                let el = self.el(&t);
                let list = self.int_reg(&l);
                let to = self.temp(&t);
                let o = self.addr(to);
                self.try_("choice", vec![o, p, Opnd::R(list), Opnd::I(el as i64), line]);
                let x = self.load(to, &t);
                let v = self.owned(t, x.at);
                self.done(l);
                self.done(c);
                return v;
            }
            ("reverse", true, [l]) if matches!(l.t, Kt::List(_)) => {
                let l = vs.pop().unwrap();
                let t = l.t.clone();
                let el = self.el(&t.elem());
                let At::I(o) = self.own(l) else { unreachable!() };
                let r = self.call_r("l_rev", vec![o, Opnd::I(el as i64)]);
                return self.owned(t, At::I(Opnd::R(r)));
            }
            _ => {}
        }
        let t = match (name, args.len()) {
            ("read" | "read_line" | "url" | "token", 0) => Kt::Str,
            ("read_bytes" | "nonce", 0) | ("recall", 1) => Kt::Bytes,
            ("args" | "lines" | "pressed" | "held", 0) => Kt::list(Kt::Str),
            ("touched" | "fingers", 0) => Kt::list(Kt::Int),
            ("chunks", 0) => Kt::list(Kt::Bytes),
            ("is_open" | "needs_tls", 0) => Kt::Bool,
            ("choice", 1) => vs[1].t.elem(),
            _ => Kt::Dyn,
        };
        let names: Vec<Option<&str>> = args.iter().map(|a| a.name.as_deref()).collect();
        let v = self.invoke(e, name, vs, &names, targs);
        self.coerce(v, &t)
    }
    // Opis wywołania metody i jej argumenty: najpierw te bez nazw.
    pub fn call_desc(&mut self, line: usize, name: &str, vs: Vec<Val>, names: &[Option<&str>], targs: &[TypeExpr]) -> (u32, Vec<Val>) {
        let mut d = Desc::default();
        let named = names.iter().filter(|n| n.is_some()).count();
        d.s(&mut self.data, name).n(line as u32).n((names.len() - named) as u32).n(named as u32).n(targs.len() as u32);
        for n in names.iter().flatten() {
            d.s(&mut self.data, n);
        }
        for t in targs {
            match self.ty(t) {
                Opnd::I(n) => d.n(n as u32),
                _ => {
                    self.odd.get_or_insert(t!("line {}: a type that depends on variables in a call to {}", "linia {}: typ zależny od zmiennych w wywołaniu {}", line, name));
                    d.n(0)
                }
            };
        }
        let mut vs = vs.into_iter();
        let mut all = vec![vs.next().unwrap()];
        let (pos, named): (Vec<_>, Vec<_>) = vs.zip(names).partition(|(_, n)| n.is_none());
        all.extend(pos.into_iter().chain(named).map(|(v, _)| v));
        (self.data.put(&d), all)
    }
    fn invoke(&mut self, e: &Expr, name: &str, vs: Vec<Val>, names: &[Option<&str>], targs: &[TypeExpr]) -> Val {
        let (d, vs) = self.call_desc(e.line, name, vs, names, targs);
        self.described("v_call", d, vs)
    }

    // ---------- funkcje wbudowane ----------

    fn builtin(&mut self, e: &Expr, name: &str, arity: usize, items: &[&Expr]) -> Val {
        match (name, items) {
            ("len", [x]) => {
                let v = self.ex(x);
                return self.len_of(v);
            }
            ("at", [xs, i]) => {
                let (l, i) = self.pair(xs, i);
                return self.at(l, i);
            }
            ("bit_and" | "bit_or" | "bit_xor" | "shift_left" | "shift_right", [a, b]) => {
                let (a, b) = self.pair(a, b);
                if a.t == Kt::Int && b.t == Kt::Int {
                    return self.bits(name, a, b);
                }
                let v = self.dyn_call(&format!("b_{}_", name), vec![a, b]);
                return self.coerce(v, &Kt::Int);
            }
            ("min" | "max", [a, b]) => {
                let (a, b) = self.pair(a, b);
                return self.one_of(name, a, b);
            }
            ("to_float" | "sqrt" | "floor" | "abs", [x]) => {
                let v = self.ex(x);
                return self.number(name, v);
            }
            ("get", [m, k]) if takes_value(m, &self.moves) => {
                if let Some(v) = self.take_value(m, k) {
                    return v;
                }
            }
            ("sort_by", [xs, f]) => {
                if let ExprKind::Lambda { param, body } = &f.kind {
                    return self.sort_by(xs, f, param, body);
                }
            }
            ("join", [x, sep]) => {
                // join(split(t, a), b) bez listy kawałków.
                if let ExprKind::Call { name: s, args } = &x.kind {
                    if let ("split", [t, a], false) = (s.as_str(), &args[..], self.fns.contains_key("split")) {
                        let vs = self.sequence(&[&t.value, &a.value, sep], &[&t.value, &a.value, sep]);
                        if vs.iter().all(|v| v.t == Kt::Str) {
                            return self.str_out("s_swap", vs);
                        }
                        let mut vs = vs.into_iter();
                        let (t, a, b) = (vs.next().unwrap(), vs.next().unwrap(), vs.next().unwrap());
                        let l = self.dyn_call("b_split_", vec![t, a]);
                        let v = self.dyn_call("b_join_", vec![l, b]);
                        return self.coerce(v, &Kt::Str);
                    }
                }
            }
            _ => {}
        }
        let vs = self.sequence(items, &call_order(name, items));
        let str_list = Kt::list(Kt::Str);
        let ts: Vec<Kt> = vs.iter().map(|v| v.t.clone()).collect();
        match (name, &ts[..]) {
            ("get", [_, _]) => {
                let (m, a, k, b) = self.two_seen(vs);
                let (r, o) = self.dyn_out();
                self.try_("map_get_", vec![o, a, b]);
                self.done(k);
                self.done(m);
                return self.owned(Kt::Dyn, At::M(r));
            }
            ("has_key", [_, _]) => {
                let (m, a, k, b) = self.two_seen(vs);
                let r = self.try_("map_has_", vec![a, b]);
                self.done(k);
                self.done(m);
                return Val::bool(r);
            }
            ("to_string", [Kt::Str]) => return vs.into_iter().next().unwrap(),
            ("to_string", [Kt::Int]) => {
                let n = self.opnd(&vs[0]);
                let m = self.temp(&Kt::Str);
                let o = self.addr(m);
                self.call("s_int", vec![o, n]);
                return self.owned(Kt::Str, At::M(m));
            }
            ("char", [Kt::Int]) => {
                let n = self.opnd(&vs[0]);
                let known = if let Opnd::I(n) = n { u32::try_from(n).ok().and_then(char::from_u32) } else { None };
                if let Some(c) = known {
                    return self.text(c.encode_utf8(&mut [0; 4]));
                }
                let m = self.temp(&Kt::Str);
                let o = self.addr(m);
                self.try_("s_char", vec![o, n]);
                return self.owned(Kt::Str, At::M(m));
            }
            ("trim", [Kt::Str]) => return self.str_out("s_trim", vs),
            ("parse_int", [Kt::Str]) => {
                let a = self.str_addr(&vs[0]);
                let (r, o) = self.dyn_out();
                self.call("s_parse", vec![o, a]);
                let v = self.owned(Kt::Dyn, At::M(r));
                return self.after(v, vs);
            }
            ("parse_ints", [Kt::Str]) => {
                let a = self.str_addr(&vs[0]);
                let r = self.call_r("s_ints", vec![a]);
                let (list, none) = (self.b.label(), self.b.label());
                self.b.br(Cc::Eq, r, Opnd::I(0), none, list);
                let to = Kt::union([Kt::list(Kt::Int), Kt::One(self.intern("NotANumber"))]);
                let v = self.merge(key(e), 2, &mut |g, i| {
                    g.b.start(if i == 0 { list } else { none });
                    let v = if i == 0 { g.owned(Kt::list(Kt::Int), At::I(Opnd::R(r))) } else { g.one_val("NotANumber") };
                    g.coerce(v, &to)
                });
                return self.after(v, vs);
            }
            ("contains" | "starts_with", [Kt::Str, Kt::Str]) => {
                let (a, b) = (self.str_addr(&vs[0]), self.str_addr(&vs[1]));
                let r = self.call_b(if name == "contains" { "s_has" } else { "s_starts" }, vec![a, b]);
                self.all_done(vs);
                return Val::bool(r);
            }
            ("contains", [Kt::List(t), x]) if **t != Kt::Never && (x == &**t || **t == Kt::Dyn) => {
                let t = (**t).clone();
                let mut vs = vs;
                let x = vs.pop().unwrap();
                let x = self.coerce(x, &t);
                let x = self.sure(x);
                let l = self.opnd(&vs[0]);
                let m = self.cell_at(&x);
                let a = self.addr(m);
                let el = self.el(&t);
                let r = self.call_b("l_has", vec![l, a, Opnd::I(el as i64)]);
                self.done(x);
                self.all_done(vs);
                return Val::bool(r);
            }
            ("split", [Kt::Str, Kt::Str]) => {
                let (a, b) = (self.str_addr(&vs[0]), self.str_addr(&vs[1]));
                let r = self.call_r("s_split", vec![a, b]);
                let l = self.owned(str_list, At::I(Opnd::R(r)));
                return self.after(l, vs);
            }
            ("chars", [Kt::Str]) => {
                let a = self.str_addr(&vs[0]);
                let r = self.call_r("s_chars", vec![a]);
                let l = self.owned(str_list, At::I(Opnd::R(r)));
                return self.after(l, vs);
            }
            ("join", [l, Kt::Str]) if *l == str_list => {
                let (l, s) = (self.opnd(&vs[0]), self.str_addr(&vs[1]));
                let m = self.temp(&Kt::Str);
                let o = self.addr(m);
                self.call("s_join", vec![o, l, s]);
                let v = self.owned(Kt::Str, At::M(m));
                return self.after(v, vs);
            }
            ("replace_at", [Kt::Bytes, Kt::Int, Kt::Int] | [Kt::List(_), Kt::Int, _]) => return self.replace_at(vs),
            ("distinct", [Kt::List(t)]) => {
                let el = self.el(t);
                let l = self.opnd(&vs[0]);
                let r = self.call_r("l_distinct", vec![l, Opnd::I(el as i64)]);
                let v = self.owned(ts[0].clone(), At::I(Opnd::R(r)));
                return self.after(v, vs);
            }
            ("sum", [Kt::List(t)]) if **t == Kt::Int => {
                let acc = self.b.int();
                self.b.ins(Ins::Int(acc, 0));
                self.each(&vs[0], &mut |g, m, _| {
                    let x = g.load(m, &Kt::Int);
                    let x = g.opnd(&x);
                    g.b.ins(Ins::Bin(Alu::Add, acc, acc, x));
                    let c = g.b.clean();
                    g.b.ins(Ins::Chk(acc, true, true, c));
                });
                self.all_done(vs);
                return Val::int(acc);
            }
            _ => {}
        }
        let _ = e;
        let t = match name {
            "to_string" | "to_json" | "trim" | "lower" | "upper" | "remove" | "drop_prefix" | "pad_left" | "join" | "char" | "to_hex" | "password_hash" => Kt::Str,
            "has_key" | "starts_with" | "contains" | "matches" | "only_digits" | "nip_checksum_ok" | "valid_email" | "password_matches" => Kt::Bool,
            "segments" | "split" | "chars" => str_list,
            "bytes" | "to_bytes" | "slice" | "sha256" => Kt::Bytes,
            "distinct" if matches!(ts.first(), Some(Kt::List(_))) => ts[0].clone(),
            "replace_at" if ts[0] != Kt::Never => ts[0].clone(),
            _ => Kt::Dyn,
        };
        let f = format!("b_{}_", name);
        if !self.helps.contains_key(f.as_str()) {
            self.odd.get_or_insert(t!("function {}", "funkcja {}", name));
            return Val::unit();
        }
        let mut vs = vs;
        while vs.len() < arity {
            vs.push(Val::unit());
        }
        let v = self.dyn_call(&f, vs);
        self.coerce(v, &t)
    }
    fn all_done(&mut self, vs: Vec<Val>) {
        for v in vs.into_iter().rev() {
            self.done(v);
        }
    }
    fn after(&mut self, v: Val, vs: Vec<Val>) -> Val {
        self.all_done(vs);
        v
    }
    fn two_seen(&mut self, mut vs: Vec<Val>) -> (Val, Opnd, Val, Opnd) {
        let b = vs.pop().unwrap();
        let (a, p) = self.seen(vs.pop().unwrap());
        let (b, q) = self.seen(b);
        (a, p, b, q)
    }
    // Pomocnik (*wynik Str, *Str…).
    fn str_out(&mut self, name: &str, vs: Vec<Val>) -> Val {
        let m = self.temp(&Kt::Str);
        let mut args = vec![self.addr(m)];
        for v in &vs {
            args.push(self.str_addr(v));
        }
        self.call(name, args);
        let v = self.owned(Kt::Str, At::M(m));
        self.after(v, vs)
    }
    // Miejsce z wartością w takiej postaci, jaką ma element listy.
    pub fn cell_at(&mut self, v: &Val) -> Mem {
        if v.t != Kt::Bool {
            return self.mem(v);
        }
        let m = self.b.temp(16);
        self.store(v.at, &Kt::Bool, m);
        m
    }

    pub fn len_of(&mut self, v: Val) -> Val {
        let r = match &v.t {
            Kt::List(_) | Kt::Bytes => {
                let l = self.int_reg(&v);
                self.len(l)
            }
            Kt::Str => {
                let a = self.str_addr(&v);
                self.call_r("s_len", vec![a])
            }
            _ => {
                let v = self.dyn_call("b_len_", vec![v]);
                return self.coerce(v, &Kt::Int);
            }
        };
        self.done(v);
        Val::int(r).within(0, 1 << 48)
    }
    // Element listy. Z listy, którą trzyma ktoś inny, jest tylko czytany.
    fn at(&mut self, l: Val, i: Val) -> Val {
        if l.t == Kt::Bytes && i.t == Kt::Int {
            let (b, i) = (self.int_reg(&l), self.int_reg(&i));
            let n = self.len(b);
            let d = self.b.int();
            let (ok, bad, end) = (self.b.label(), self.b.label(), self.b.label());
            self.b.br(Cc::Lo, i, Opnd::R(n), ok, bad);
            self.b.start(bad);
            self.aside(|g| {
                g.try_("byte", vec![Opnd::R(b), Opnd::R(i)]);
                let r = g.call_r("v_orblock", vec![]);
                g.b.fail(r);
            });
            self.b.start(ok);
            let Base::Reg(p) = self.items(b).base else { unreachable!() };
            self.b.ins(Ins::LoadX(Size::B, d, p, i));
            self.b.jmp(end);
            self.b.start(end);
            self.done(l);
            return Val::int(d).within(0, 255);
        }
        let t = l.t.elem();
        if !matches!(l.t, Kt::List(_)) || i.t != Kt::Int {
            let v = self.dyn_call("b_at_", vec![l, i]);
            return self.coerce(v, &t);
        }
        if t == Kt::Never {
            // Lista zawsze pusta albo taka, której rodzaju ta próba jeszcze nie zna: zostaje sam błąd. Rodzaj Dyn
            // zostałby przy zmiennej na zawsze.
            let v = self.dyn_call("b_at_", vec![l, i]);
            self.done(v);
            return Val::new(Kt::Never, At::I(Opnd::I(0)));
        }
        let (r, i) = (self.int_reg(&l), self.int_reg(&i));
        let n = self.len(r);
        let c = self.b.clean();
        self.b.ins(Ins::Trap(Cc::Hs, i, Opnd::R(n), Why::At(i, n), c));
        let Base::Reg(p) = self.items(r).base else { unreachable!() };
        let m = self.elem_at(p, i, &t);
        let v = self.load(m, &t);
        if l.tok.is_none() {
            return v;
        }
        let v = self.own_val(v);
        self.done(l);
        v
    }
    // replace_at(l, i, v). Lista z jednym właścicielem zmienia się w miejscu.
    fn replace_at(&mut self, vs: Vec<Val>) -> Val {
        let [l, i, v] = <[Val; 3]>::try_from(vs).unwrap();
        let bytes = l.t == Kt::Bytes;
        let t = if bytes { Kt::Bytes } else { join(&l.t, &Kt::list(v.t.clone())) };
        // Bajt leży w pamięci tak jak Bool.
        let el = if bytes { Kt::Bool } else { t.elem() };
        let (l, v) = if bytes { (l, v) } else { (self.coerce(l, &t), self.coerce(v, &el)) };
        let (l, v) = (self.own_val(l), self.sure(v));
        let (from, i) = (self.int_reg(&l), self.int_reg(&i));
        let r = self.b.int();
        self.b.ins(Ins::Mov(r, from));
        let n = self.len(from);
        let (one, slow, end) = (self.b.label(), self.b.label(), self.b.label());
        if bytes && (v.lo < 0 || v.hi > 255) {
            let (x, inside) = (self.int_reg(&v), self.b.label());
            self.b.br(Cc::Ls, x, Opnd::I(255), inside, slow);
            self.b.start(inside);
        }
        self.b.br(Cc::Lo, i, Opnd::R(n), one, slow);
        self.b.start(one);
        self.if_only(from, end, slow);
        self.b.start(slow);
        let x = if bytes {
            let x = self.opnd(&v);
            self.try_("bytes_set", vec![Opnd::R(from), Opnd::R(i), x])
        } else {
            let n = self.el(&el);
            self.try_("l_set", vec![Opnd::R(from), Opnd::R(i), Opnd::I(n as i64)])
        };
        self.b.ins(Ins::Mov(r, x));
        self.b.jmp(end);
        self.b.start(end);
        // Dalej nic nie może się nie udać, więc między własnością a zapisem nie ma błędów.
        self.own(l);
        let at = self.own(v);
        let Base::Reg(p) = self.items(r).base else { unreachable!() };
        let to = self.elem_at(p, i, &el);
        if !el.scalar() {
            let rep = self.rep(&el);
            self.b.ins(Ins::DropM(to, rep));
        }
        self.store(at, &el, to);
        self.owned(t, At::I(Opnd::R(r)))
    }
    fn bits(&mut self, name: &str, a: Val, b: Val) -> Val {
        let op = ["bit_and", "bit_or", "bit_xor", "shift_left", "shift_right"].iter().position(|x| *x == name).unwrap();
        let (x, y) = (self.int_reg(&a), self.opnd(&b));
        // Szybka droga: liczby nieujemne, a przesunięcie w lewo mieści się w zakresie.
        let n = if b.lo == b.hi { Some(b.lo) } else { None };
        let top = match (op, n) {
            (3 | 4, Some(n)) if (0..53).contains(&n) => if op == 3 { MAX >> n } else { MAX },
            (3 | 4, _) => return Val::int(self.try_("i_op", vec![Opnd::I(op as i64), Opnd::R(x), y])).within(0, MAX),
            _ => MAX,
        };
        let safe = a.lo >= 0 && b.lo >= 0 && a.hi <= top;
        let d = self.b.int();
        let (ok, slow, end) = (self.b.label(), self.b.label(), self.b.label());
        if !safe {
            let mut t = x;
            if op < 3 && b.lo < 0 {
                t = self.b.int();
                self.b.ins(Ins::Bin(Alu::Or, t, x, y));
            }
            if top == MAX {
                self.b.br(Cc::Ge, t, Opnd::I(0), ok, slow);
            } else {
                self.b.br(Cc::Ls, t, Opnd::I(top), ok, slow);
            }
            self.b.start(slow);
            let r = self.try_("i_op", vec![Opnd::I(op as i64), Opnd::R(x), y]);
            self.b.ins(Ins::Mov(d, r));
            self.b.jmp(end);
            self.b.start(ok);
        }
        let alu = [Alu::And, Alu::Or, Alu::Xor, Alu::Shl, Alu::Shr][op];
        self.b.ins(Ins::Bin(alu, d, x, y));
        self.b.jmp(end);
        self.b.start(end);
        let hi = match op {
            0 if b.lo >= 0 && a.lo >= 0 => a.hi.min(b.hi),
            0 => MAX,
            1 | 2 if a.lo >= 0 && b.lo >= 0 => ((a.hi | b.hi) as u64 + 1).next_power_of_two() as i64 - 1,
            3 => if a.lo >= 0 && a.hi <= top { a.hi << n.unwrap() } else { MAX },
            4 if a.lo >= 0 => a.hi >> n.unwrap(),
            _ => MAX,
        };
        Val::int(d).within(0, hi.min(MAX))
    }
    // min i max: z równych liczb zostaje pierwsza.
    fn one_of(&mut self, name: &str, a: Val, b: Val) -> Val {
        let max = name == "max";
        let num = |t: &Kt| matches!(t, Kt::Int | Kt::Float);
        if a.t == Kt::Int && b.t == Kt::Int {
            let (x, y) = (self.int_reg(&a), self.int_reg(&b));
            let d = self.b.int();
            self.b.ins(Ins::Mov(d, x));
            let (second, end) = (self.b.label(), self.b.label());
            let (l, r) = if max { (x, y) } else { (y, x) };
            self.b.br(Cc::Lt, l, Opnd::R(r), second, end);
            self.b.start(second);
            self.b.ins(Ins::Mov(d, y));
            self.b.jmp(end);
            self.b.start(end);
            let (lo, hi) = if max { (a.lo.max(b.lo), a.hi.max(b.hi)) } else { (a.lo.min(b.lo), a.hi.min(b.hi)) };
            return Val::int(d).within(lo, hi);
        }
        let real = a.t == Kt::Float || b.t == Kt::Float;
        if real && num(&a.t) && num(&b.t) {
            let (a, b) = (self.coerce(a, &Kt::Float), self.coerce(b, &Kt::Float));
            let (a, b) = (self.sure(a), self.sure(b));
            let (At::F(x), At::F(y)) = (a.at, b.at) else { unreachable!() };
            let d = self.b.float();
            self.b.ins(Ins::Mov(d, x));
            let (second, end) = (self.b.label(), self.b.label());
            let (l, r) = if max { (x, y) } else { (y, x) };
            self.b.fbr(Cc::Lt, l, r, second, end);
            self.b.start(second);
            self.b.ins(Ins::Mov(d, y));
            self.b.jmp(end);
            self.b.start(end);
            return Val::new(Kt::Float, At::F(d));
        }
        let v = self.dyn_call(&format!("b_{}_", name), vec![a, b]);
        if real { self.coerce(v, &Kt::Float) } else { v }
    }
    fn number(&mut self, name: &str, v: Val) -> Val {
        let v = if v.t == Kt::Int && matches!(name, "to_float" | "sqrt") { self.coerce(v, &Kt::Float) } else { v };
        let v = self.sure(v);
        match (name, &v.t) {
            ("to_float", Kt::Float) | ("floor", Kt::Int) => return v,
            ("sqrt", Kt::Float) => {
                let At::F(x) = v.at else { unreachable!() };
                let z = self.flt(0.0);
                let At::F(z) = z.at else { unreachable!() };
                let (bad, ok) = (self.b.label(), self.b.label());
                self.b.fbr(Cc::Lt, x, z, bad, ok);
                self.b.start(bad);
                self.aside(|g| g.refuse("b_sqrt_", v.clone()));
                self.b.start(ok);
                let d = self.b.float();
                self.b.ins(Ins::FUn(Fun::Sqrt, d, x));
                return Val::new(Kt::Float, At::F(d));
            }
            ("abs", Kt::Float) => {
                let At::F(x) = v.at else { unreachable!() };
                let d = self.b.float();
                self.b.ins(Ins::FUn(Fun::Abs, d, x));
                return Val::new(Kt::Float, At::F(d));
            }
            ("floor", Kt::Float) => {
                let At::F(x) = v.at else { unreachable!() };
                let (d, t) = (self.b.int(), self.b.int());
                self.b.ins(Ins::Floor(d, x));
                self.b.ins(Ins::Bin(Alu::Add, t, d, Opnd::I(MAX)));
                let (bad, ok) = (self.b.label(), self.b.label());
                self.b.br(Cc::Hi, t, Opnd::I(2 * MAX), bad, ok);
                self.b.start(bad);
                self.aside(|g| g.refuse("b_floor_", v.clone()));
                self.b.start(ok);
                return Val::int(d);
            }
            ("abs", Kt::Int) if v.lo >= 0 => return v,
            ("abs", Kt::Int) => {
                let x = self.int_reg(&v);
                let d = self.b.int();
                self.b.ins(Ins::Mov(d, x));
                let (neg, end) = (self.b.label(), self.b.label());
                self.b.br(Cc::Lt, x, Opnd::I(0), neg, end);
                self.b.start(neg);
                let z = self.reg(Opnd::I(0));
                self.b.ins(Ins::Bin(Alu::Sub, d, z, Opnd::R(x)));
                self.b.jmp(end);
                self.b.start(end);
                return Val::int(d).within(0, MAX);
            }
            _ => {}
        }
        let t = match name {
            "floor" => Kt::Int,
            "abs" => Kt::Dyn,
            _ => Kt::Float,
        };
        let r = self.dyn_call(&format!("b_{}_", name), vec![v]);
        self.coerce(r, &t)
    }
    // Pomocnik, o którym wiadomo, że zgłosi błąd.
    fn refuse(&mut self, name: &str, v: Val) {
        let v = self.dyn_call(name, vec![v]);
        self.done(v);
        let r = self.call_r("v_orblock", vec![]);
        self.b.fail(r);
    }
    // `get(m, k)`, po którym `put` i tak zastąpi tę wartość: wyjmuje ją ze słownika bez kopii.
    fn take_value(&mut self, m: &Expr, k: &Expr) -> Option<Val> {
        let (x, f) = match &m.kind {
            ExprKind::Field { obj, name } => (&**obj, Some(name)),
            _ => (m, None),
        };
        let ExprKind::Ident(n) = &x.kind else { return None };
        let (i, j) = self.find(n)?;
        let var = self.scopes[i][j].clone();
        var.tok?;
        let field = f.and_then(|f| self.rec_field(&var.t, f));
        let known = matches!(&field, Some((Kt::Dyn, _)));
        if !known && var.t != Kt::Dyn {
            return None;
        }
        let k = self.ex(k);
        let (k, kp) = self.seen(k);
        let (out, o) = self.dyn_out();
        if let Some((_, off)) = field {
            let r = self.int_reg(&self.read_var((i, j)));
            let p = self.addr(Mem { base: Base::Reg(r), off: off as i32 });
            let (one, many, end) = (self.b.label(), self.b.label(), self.b.label());
            self.if_only(r, one, many);
            self.b.start(one);
            self.try_("map_take_", vec![o, p, kp]);
            self.b.jmp(end);
            self.b.start(many);
            self.try_("map_get_", vec![o, p, kp]);
            self.b.jmp(end);
            self.b.start(end);
        } else {
            let At::M(m) = var.at else { unreachable!() };
            let p = self.addr(m);
            match f {
                Some(f) => {
                    let f = self.txt(f);
                    self.try_("map_ftake", vec![o, p, kp, Opnd::I(f as i64)]);
                }
                None => {
                    self.try_("map_take_", vec![o, p, kp]);
                }
            }
        }
        self.done(k);
        Some(self.owned(Kt::Dyn, At::M(out)))
    }
    fn sort_by(&mut self, xs: &Expr, f: &Expr, param: &str, body: &LambdaBody) -> Val {
        self.mark_lambda(param, body);
        let mut inner = expr_names(f);
        inner.remove(param);
        let l = self.source(xs, &inner);
        let l = self.listed(l);
        let t = l.t.clone();
        let el = self.el(&t.elem());
        let same = matches!(body, LambdaBody::Expr(x) if matches!(&x.kind, ExprKind::Ident(n) if n == param));
        if same && matches!(t.elem(), Kt::Int | Kt::Str) {
            let At::I(o) = self.own(l) else { unreachable!() };
            let r = self.call_r("l_same", vec![o, Opnd::I(el as i64)]);
            return self.owned(t, At::I(Opnd::R(r)));
        }
        // Klucze liczą się po kolei, zanim cokolwiek zmieni miejsce.
        let lent = Val { tok: None, ..l.clone() };
        let ks = self.mapped(&lent, f);
        let k = self.el(&ks.t.elem());
        let l = self.own_val(l);
        let Some(tok) = l.tok else { unreachable!() };
        self.b.let_go(tok);
        let r = self.try_("l_sort", vec![self_opnd(&l), Opnd::I(el as i64), self_opnd(&ks), Opnd::I(k as i64)]);
        let v = self.owned(t, At::I(Opnd::R(r)));
        self.done(ks);
        v
    }
}
fn self_opnd(v: &Val) -> Opnd {
    let At::I(o) = v.at else { unreachable!() };
    o
}
