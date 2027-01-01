// Wyrażenia: każde liczy się do wartości (Val), a porównania i warunki prosto do skoku.

use super::data::Desc;
use super::ir::*;
use super::lower::*;
use crate::ast::*;
use crate::env::{BUILTIN_RECORDS, BUILTIN_UNIONS};
use crate::moves::*;
use crate::runtime::P;
use std::collections::HashSet;

// Porównanie, z którego można zrobić skok albo wartość Bool.
pub enum Cmp {
    I(Cc, Reg, Opnd),
    F(Cc, Reg, Reg),
    K(bool),
}
impl Cmp {
    fn not(self) -> Cmp {
        match self {
            Cmp::I(c, a, b) => Cmp::I(c.not(), a, b),
            // Float w Sowie nigdy nie jest NaN, więc zaprzeczenie jest zwykłe.
            Cmp::F(c, a, b) => Cmp::F(c.not(), a, b),
            Cmp::K(b) => Cmp::K(!b),
        }
    }
}

// Co mówi typ o rodzaju wartości: nazwy rekordów i wariantów, typy proste i czy jest coś jeszcze.
#[derive(Default)]
pub struct Leaf {
    pub names: Vec<String>,
    pub prims: Vec<P>,
    pub more: bool,
}

fn is_cmp(op: &str) -> bool {
    matches!(op, "==" | "!=" | "<" | "<=" | ">" | ">=")
}
fn is_num(t: &Kt) -> bool {
    matches!(t, Kt::Int | Kt::Float)
}
// Położenie pól wektora w bloku listy: liczniki Rc zajmują pierwsze 16 bajtów. Sprawdza to
// `layout` w template.rs przy budowie kompilatora.
pub const CAP: i32 = 16;
pub const PTR: i32 = 24;
pub const LEN: i32 = 32;

// Krótki tekst (do 15 bajtów) jako dwa słowa, tak jak leży w wartości: bajty, a w ostatnim długość.
pub fn words(t: &str) -> Option<(u64, u64)> {
    if t.len() > 15 {
        return None;
    }
    let mut b = [0u8; 16];
    b[..t.len()].copy_from_slice(t.as_bytes());
    b[15] = t.len() as u8;
    Some((u64::from_le_bytes(b[..8].try_into().unwrap()), u64::from_le_bytes(b[8..].try_into().unwrap())))
}

impl<'a> Low<'a> {
    // ---------- stałe ----------

    pub fn text(&mut self, t: &str) -> Val {
        let m = self.temp(&Kt::Str);
        match words(t) {
            Some((a, b)) => {
                self.b.ins(Ins::Store(Size::X, Opnd::I(a as i64), m));
                self.b.ins(Ins::Store(Size::X, Opnd::I(b as i64), m.at(8)));
            }
            None => {
                let off = self.data.text(t.as_bytes());
                let p = self.b.int();
                self.b.ins(Ins::Data(p, off));
                self.b.ins(Ins::Store(Size::X, Opnd::R(p), m));
                self.b.ins(Ins::Store(Size::X, Opnd::I(t.len() as i64 | 17 << 56), m.at(8)));
            }
        }
        Val { konst: true, ..Val::new(Kt::Str, At::M(m)) }
    }
    pub fn flt(&mut self, x: f64) -> Val {
        let r = self.b.float();
        self.b.ins(Ins::Flt(r, x));
        Val::new(Kt::Float, At::F(r))
    }
    pub fn dyn_out(&mut self) -> (Mem, Opnd) {
        let m = self.temp(&Kt::Dyn);
        let a = self.addr(m);
        (m, a)
    }
    // Jedna z kilku dróg daje wartość; wspólny rodzaj wyniku pamięta klucz `k`.
    pub fn merge(&mut self, k: usize, n: usize, go: &mut dyn FnMut(&mut Self, usize) -> Val) -> Val {
        let end = self.b.label();
        let mut to: Option<(Kt, At)> = None;
        self.ways(n, end, |g, i| {
            let v = go(g, i);
            if !g.b.open {
                return g.done(v);
            }
            let t = g.note(k, &v.t);
            let (t0, at) = match &to {
                Some(x) => x.clone(),
                None => {
                    let at = if t.wide() { At::M(g.temp(&t)) } else { g.fresh(&t) };
                    to = Some((t.clone(), at));
                    (t.clone(), at)
                }
            };
            if t != t0 {
                // Rodzaj się zmienił: funkcja i tak będzie tłumaczona jeszcze raz.
                return g.done(v);
            }
            let v = g.coerce(v, &t0);
            let own = g.own(v);
            g.put(own, &t0, at);
        });
        self.b.start(end);
        match to {
            Some((t, at)) => self.owned(t, at),
            None => Val::new(Kt::Never, At::I(Opnd::I(0))),
        }
    }

    // ---------- kolejność ----------

    // Liczy wyrażenia w podanej kolejności, a oddaje w kolejności `items`. Wartość pożyczona ze
    // zmiennej, którą zabierze któreś z następnych, dostaje własną kopię.
    pub fn sequence(&mut self, items: &[&Expr], order: &[&Expr]) -> Vec<Val> {
        let mut out: Vec<Option<Val>> = items.iter().map(|_| None).collect();
        for (n, e) in order.iter().enumerate() {
            let mut v = self.ex(e);
            if v.tok.is_none() && !v.t.scalar() && !v.konst && self.upset(e, &order[n + 1..]) {
                v = self.pin(v);
            }
            let i = items.iter().position(|x| std::ptr::eq(*x, *e)).unwrap();
            out[i] = Some(v);
        }
        out.into_iter().map(|v| v.unwrap()).collect()
    }
    fn upset(&self, e: &Expr, later: &[&Expr]) -> bool {
        if later.iter().all(|x| matches!(x.kind, ExprKind::Int(_) | ExprKind::Str(_) | ExprKind::Bool(_))) {
            return false;
        }
        let ns = expr_names(e);
        later.iter().any(|x| ns.iter().any(|n| taken_in(x, n, &self.moves)))
    }
    pub fn in_order(&mut self, items: &[&Expr]) -> Vec<Val> {
        let order = args_order(items);
        self.sequence(items, &order)
    }
    pub fn pair(&mut self, l: &Expr, r: &Expr) -> (Val, Val) {
        let mut v = self.sequence(&[l, r], &[l, r]);
        let b = v.pop().unwrap();
        (v.pop().unwrap(), b)
    }

    // ---------- pomocniki dla Dyn ----------

    // Pomocnik (wynik, *wartości zużywane…) → błąd.
    pub fn dyn_call(&mut self, name: &str, vs: Vec<Val>) -> Val {
        // Element pustej listy: tego kodu nic nie uruchomi, a przy pierwszej próbie w fix jego rodzaju
        // jeszcze nie znamy.
        if vs.iter().any(|v| v.t == Kt::Never) {
            for v in vs {
                self.done(v);
            }
            return Val::new(Kt::Never, At::I(Opnd::I(0)));
        }
        let vs: Vec<Val> = vs.into_iter().map(|v| self.to_dyn(v)).collect();
        let (m, o) = self.dyn_out();
        let mut args = vec![o];
        for v in vs {
            let at = self.own(v);
            let p = self.mem_at(at, &Kt::Dyn);
            args.push(self.addr(p));
        }
        self.try_(name, args);
        self.owned(Kt::Dyn, At::M(m))
    }
    // Adres wartości Dyn, którą pomocnik tylko czyta.
    pub fn seen(&mut self, v: Val) -> (Val, Opnd) {
        let v = self.to_dyn(v);
        let m = self.mem(&v);
        let a = self.addr(m);
        (v, a)
    }
    // Adres tekstu.
    pub fn str_addr(&mut self, v: &Val) -> Opnd {
        let m = self.mem(v);
        self.addr(m)
    }

    // ---------- wyrażenia ----------

    pub fn ex(&mut self, e: &Expr) -> Val {
        match &e.kind {
            ExprKind::Int(n) => Val::num(*n),
            ExprKind::Dec(t) => {
                let (m, o) = self.dyn_out();
                let d = { let mut d = Desc::default(); d.s(&mut self.data, t); self.data.put(&d) };
                self.call("v_dec", vec![o, Opnd::I(d as i64)]);
                Val { konst: true, ..Val::new(Kt::Dyn, At::M(m)) }
            }
            ExprKind::Float(t) => match t.parse::<f64>() {
                Ok(x) if x.is_finite() => self.flt(x + 0.0),
                _ => Val::unit(),
            },
            ExprKind::Str(t) => self.text(t),
            ExprKind::Bool(b) => Val::new(Kt::Bool, At::I(Opnd::I(*b as i64))),
            ExprKind::Html(segs) => self.html(segs),
            ExprKind::Ident(n) => match self.find(n) {
                Some(at) => {
                    let stays = self.stay.is_some_and(|(k, _)| k == key(e));
                    if self.moves.contains(&key(e)) && !stays { self.take_var(at) } else { self.read_var(at) }
                }
                None if self.env.variants.contains_key(n.as_str()) => self.single(n),
                None => Val::unit(),
            },
            ExprKind::List(xs) => self.list(xs),
            ExprKind::Call { name, args } => self.call_expr(e, name, args),
            ExprKind::Method { obj, name, targs, args } => self.method(e, obj, name, targs, args),
            ExprKind::Field { obj, name } => self.field(e, obj, name),
            ExprKind::Bin { op, .. } if *op == "+" => {
                let vs = self.plus(e);
                self.glue(vs, grows(e))
            }
            ExprKind::Bin { op, l, r } if !is_cmp(op) && *op != "&&" && *op != "||" => {
                let (a, b) = self.pair_num(l, r);
                self.arith(op, a, b)
            }
            ExprKind::Bin { op, l, r } if is_cmp(op) => {
                let c = self.compare(op, l, r);
                self.cmp_val(c)
            }
            ExprKind::Not(x) if !matches!(&x.kind, ExprKind::Bin { .. } | ExprKind::Is { .. } | ExprKind::Not(_)) => {
                let v = self.ex(x);
                match self.boolean(v) {
                    Opnd::I(n) => Val::new(Kt::Bool, At::I(Opnd::I(n ^ 1))),
                    Opnd::R(r) => {
                        let d = self.b.int();
                        self.b.ins(Ins::Bin(Alu::Xor, d, r, Opnd::I(1)));
                        Val::bool(d)
                    }
                }
            }
            ExprKind::Bin { .. } | ExprKind::Not(_) | ExprKind::Is { .. } => {
                let (yes, no, end) = (self.b.label(), self.b.label(), self.b.label());
                let d = self.b.int();
                self.cond(e, yes, no);
                self.b.start(yes);
                self.b.ins(Ins::Int(d, 1));
                self.b.jmp(end);
                self.b.start(no);
                self.b.ins(Ins::Int(d, 0));
                self.b.jmp(end);
                self.b.start(end);
                Val::bool(d)
            }
            ExprKind::Neg(x) => {
                let v = self.ex(x);
                self.neg(v)
            }
            ExprKind::As { e: x, ty, alt } => self.convert(e, x, ty, alt.as_deref()),
            ExprKind::With { e: x, fields } => self.with(x, fields),
            ExprKind::Lambda { param, body } => {
                self.mark_lambda(param, body);
                let mut names = expr_names(e);
                names.remove(param);
                self.closure(param, key(e), names, &mut |g| match body {
                    LambdaBody::Expr(x) => {
                        let v = g.ex(x);
                        g.return_(v);
                    }
                    LambdaBody::Block(ss) => {
                        g.views.extend(ref_lets(ss, &g.moves));
                        g.stmts(ss)
                    }
                })
            }
            ExprKind::Try(x) => self.try_expr(x),
        }
    }
    pub fn mark_lambda(&mut self, param: &str, body: &LambdaBody) {
        let outer: HashSet<String> = self.scopes.iter().flatten().map(|v| v.name.clone()).filter(|n| n != param).collect();
        let mut l = Live { outer: &outer, moves: &mut self.moves, look: true };
        match body {
            LambdaBody::Expr(x) => l.expr_body(x),
            LambdaBody::Block(ss) => l.body(ss),
        }
    }
    pub fn single(&mut self, n: &str) -> Val {
        if self.env.variants.get(n).is_some_and(|v| v.fields.is_none()) {
            let n = self.intern(n);
            return self.one_val(n);
        }
        let (m, o) = self.dyn_out();
        let n = self.txt(n);
        self.call("v_single", vec![o, Opnd::I(n as i64)]);
        self.owned(Kt::Dyn, At::M(m))
    }
    fn html(&mut self, segs: &[HtmlSeg]) -> Val {
        let xs: Vec<&Expr> = segs.iter().filter_map(|s| match s { HtmlSeg::Expr(e) => Some(e), _ => None }).collect();
        let vs = self.sequence(&xs, &xs);
        let mut d = Desc::default();
        d.n(segs.len() as u32).n(vs.len() as u32);
        let mut places = crate::html::known_places(segs).into_iter();
        for s in segs {
            match s {
                HtmlSeg::Lit(t) => d.n(0).s(&mut self.data, t),
                HtmlSeg::Expr(_) => d.n(places.next().unwrap() as u32),
            };
        }
        let d = self.data.put(&d);
        self.described("v_html", d, vs)
    }
    // Pomocnik (wynik, opis, tablica wartości) → błąd.
    pub fn described(&mut self, name: &str, d: u32, vs: Vec<Val>) -> Val {
        let (m, o) = self.dyn_out();
        let p = self.array(vs);
        self.try_(name, vec![o, Opnd::I(d as i64), p]);
        self.owned(Kt::Dyn, At::M(m))
    }
    fn list(&mut self, xs: &[Expr]) -> Val {
        let items: Vec<&Expr> = xs.iter().collect();
        let vs = self.in_order(&items);
        let t = vs.iter().fold(Kt::Never, |t, v| join(&t, &v.t));
        self.new_list(&t, vs)
    }
    pub fn new_list(&mut self, t: &Kt, vs: Vec<Val>) -> Val {
        let el = self.el(t);
        let vs: Vec<Val> = vs.into_iter().map(|v| { let v = self.coerce(v, t); self.sure(v) }).collect();
        let l = self.call_r("l_new", vec![Opnd::I(el as i64), Opnd::I(vs.len() as i64)]);
        if !vs.is_empty() {
            let p = self.items(l);
            for (i, v) in vs.into_iter().enumerate() {
                let at = self.own(v);
                self.store(at, t, p.at(i as i32 * t.step() as i32));
            }
        }
        self.owned(Kt::list(t.clone()), At::I(Opnd::R(l)))
    }
    // Pierwszy element listy.
    pub fn items(&mut self, l: Reg) -> Mem {
        let p = self.b.int();
        self.b.ins(Ins::Load(Size::X, p, Mem { base: Base::Reg(l), off: PTR }));
        Mem { base: Base::Reg(p), off: 0 }
    }
    pub fn len(&mut self, l: Reg) -> Reg {
        let n = self.b.int();
        self.b.ins(Ins::Load(Size::X, n, Mem { base: Base::Reg(l), off: LEN }));
        n
    }

    // ---------- pola ----------

    pub fn rec_field(&mut self, t: &Kt, f: &str) -> Option<(Kt, u32)> {
        let Kt::Rec(_) = t else { return None };
        let l = self.rec_layout(t);
        l.fields.iter().find(|(n, _, _)| *n == f).map(|(_, t, o)| (t.clone(), *o))
    }
    fn field(&mut self, e: &Expr, obj: &Expr, name: &str) -> Val {
        let var = match &obj.kind {
            ExprKind::Ident(n) if !self.moves.contains(&key(obj)) => self.find(n),
            _ => None,
        };
        let own = var.is_some_and(|(i, j)| self.scopes[i][j].tok.is_some());
        if own && takes(e, &self.moves) {
            let (i, j) = var.unwrap();
            let v = self.read_var((i, j));
            match self.rec_field(&v.t, name) {
                Some((t, _)) if t.scalar() => {}
                Some((t, off)) => {
                    let r = self.int_reg(&v);
                    return self.take_out(r, &t, off);
                }
                None if v.t == Kt::Dyn => {
                    let (m, o) = self.dyn_out();
                    let a = self.str_addr(&v);
                    let n = self.txt(name);
                    self.try_("v_take", vec![o, a, Opnd::I(n as i64)]);
                    return self.owned(Kt::Dyn, At::M(m));
                }
                None => {}
            }
        }
        let o = match var {
            Some(at) if self.moves.contains(&key(e)) => self.take_var(at),
            Some(at) => self.read_var(at),
            None => self.ex(obj),
        };
        if o.t == Kt::Never {
            return o;
        }
        if let Some((t, off)) = self.rec_field(&o.t, name) {
            let r = self.int_reg(&o);
            let m = Mem { base: Base::Reg(r), off: off as i32 };
            if o.tok.is_none() {
                return self.load(m, &t);
            }
            let v = if t.scalar() { self.load(m, &t) } else { self.take_out(r, &t, off) };
            self.done(o);
            return v;
        }
        let o = match self.shared(o, name) {
            Ok(v) => return v,
            Err(o) => o,
        };
        let (o, a) = self.seen(o);
        let (m, d) = self.dyn_out();
        let n = self.txt(name);
        self.try_("v_field", vec![d, a, Opnd::I(n as i64)]);
        self.done(o);
        self.owned(Kt::Dyn, At::M(m))
    }
    // Pole, które mają wszystkie człony unii. Err: wartość bez zmian, bo pola nie da się wziąć wprost.
    fn shared(&mut self, o: Val, name: &str) -> Result<Val, Val> {
        let Kt::Uni(u) = o.t else { return Err(o) };
        let arms: Vec<Kt> = u.arms().to_vec();
        let got: Vec<_> = arms.iter().filter_map(|a| self.rec_field(a, name)).collect();
        if got.len() != arms.len() {
            return Err(o);
        }
        let p = self.int_reg(&o);
        let t = Kt::union(got.iter().map(|g| g.0.clone()));
        let at = if t.wide() { At::M(self.temp(&t)) } else { self.fresh(&t) };
        let r = self.arm_of(p);
        let starts: Vec<Label> = arms.iter().map(|_| self.b.label()).collect();
        let end = self.b.label();
        self.b.jmp(starts[0]);
        self.ways(arms.len(), end, |g, i| {
            g.b.start(starts[i]);
            if i + 1 < arms.len() {
                let (n, here) = (g.arm_rep(&arms[i]), g.b.label());
                g.b.br(Cc::Eq, r, Opnd::I(n as i64), here, starts[i + 1]);
                g.b.start(here);
            }
            let (f, off) = &got[i];
            let v = g.load(Mem { base: Base::Reg(p), off: *off as i32 }, f);
            let v = g.coerce(v, &t);
            let own = g.own(v);
            g.put(own, &t, at);
        });
        self.b.start(end);
        self.done(o);
        Ok(self.owned(t, at))
    }
    // Wyjmuje pole z rekordu. Gdy rekord ma jeszcze innego właściciela, pole zostaje, a wynik to kopia.
    fn take_out(&mut self, r: Reg, t: &Kt, off: u32) -> Val {
        let m = Mem { base: Base::Reg(r), off: off as i32 };
        let v = self.load(m, t);
        let at = if t.wide() {
            let to = self.temp(t);
            let At::M(from) = v.at else { unreachable!() };
            self.copy(to, from, t.size());
            At::M(to)
        } else {
            v.at
        };
        let (one, many, end) = (self.b.label(), self.b.label(), self.b.label());
        self.if_only(r, one, many);
        self.b.start(one);
        self.zero(At::M(m), t);
        self.b.jmp(end);
        self.b.start(many);
        self.inc(at, t);
        self.b.jmp(end);
        self.b.start(end);
        self.owned(t.clone(), at)
    }
    // Czy blok ma tylko jednego właściciela.
    pub fn if_only(&mut self, r: Reg, yes: Label, no: Label) {
        let c = self.b.int();
        self.b.ins(Ins::Load(Size::X, c, Mem { base: Base::Reg(r), off: 0 }));
        self.b.br(Cc::Eq, c, Opnd::I(1), yes, no);
    }

    fn with(&mut self, x: &Expr, fields: &[(String, Expr)]) -> Val {
        let items: Vec<&Expr> = std::iter::once(x).chain(fields.iter().map(|(_, e)| e)).collect();
        let mut vs = self.in_order(&items);
        let o = vs.remove(0);
        let known: Vec<_> = fields.iter().map(|(n, _)| self.rec_field(&o.t, n)).collect();
        if let (Kt::Rec(rec), true) = (o.t.clone(), known.iter().all(|k| k.is_some())) {
            let fs = self.fields(rec).unwrap();
            let mut new = vec![];
            for (((n, _), k), v) in fields.iter().zip(&known).zip(vs) {
                let ty = &fs.iter().find(|f| f.name == *n).unwrap().ty;
                let wh = self.wh_field(rec, n);
                new.push(self.checked(v, ty, wh, &k.as_ref().unwrap().0));
            }
            let t = o.t.clone();
            let rep = self.rep(&t);
            let At::I(at) = self.own(o) else { unreachable!() };
            let at = self.reg(at);
            let r = self.b.int();
            self.b.ins(Ins::Mov(r, at));
            let (one, many) = (self.b.label(), self.b.label());
            self.if_only(r, one, many);
            self.b.start(many);
            let c = self.call_r("rec_copy", vec![Opnd::R(r), Opnd::I(rep as i64)]);
            self.b.ins(Ins::Mov(r, c));
            self.b.jmp(one);
            self.b.start(one);
            for (v, k) in new.into_iter().zip(known) {
                let (t, off) = k.unwrap();
                let m = Mem { base: Base::Reg(r), off: off as i32 };
                if !t.scalar() {
                    let rep = self.rep(&t);
                    self.b.ins(Ins::DropM(m, rep));
                }
                let at = self.own(v);
                self.store(at, &t, m);
            }
            return self.owned(t, At::I(Opnd::R(r)));
        }
        let mut d = Desc::default();
        d.n(fields.len() as u32);
        for (n, _) in fields {
            d.s(&mut self.data, n);
        }
        let d = self.data.put(&d);
        let o = self.to_dyn(o);
        let (m, out) = self.dyn_out();
        let vs: Vec<Val> = vs.into_iter().map(|v| self.to_dyn(v)).collect();
        let at = self.own(o);
        let a = self.mem_at(at, &Kt::Dyn);
        let a = self.addr(a);
        let p = self.array(vs);
        self.try_("v_with", vec![out, a, Opnd::I(d as i64), p]);
        self.owned(Kt::Dyn, At::M(m))
    }
    // Wartość pola albo argumentu, sprawdzona i na własność.
    pub fn checked(&mut self, v: Val, ty: &TypeExpr, wh: u32, to: &Kt) -> Val {
        if self.trusted(ty, &v.t.clone()) {
            let v = self.coerce(v, to);
            let v = self.sure(v);
            return self.own_val(v);
        }
        if v.t.fits(to) || (v.t == Kt::Int && *to == Kt::Float) {
            let v = self.coerce(v, to);
            let own = self.own(v);
            let at = if to.wide() && own != At::U { own } else { self.fresh(to) };
            self.put(own, to, at);
            self.check_at(ty, to, at, wh);
            return self.owned(to.clone(), at);
        }
        let v = self.conform(v, ty, wh, to);
        self.own_val(v)
    }

    // ---------- as, try, is ----------

    fn convert(&mut self, e: &Expr, x: &Expr, ty: &TypeExpr, alt: Option<&Alt>) -> Val {
        let v = self.ex(x);
        let to = self.kt_of(ty);
        if v.t == Kt::Never || v.t == to && self.trusted(ty, &to) {
            return v;
        }
        let float = self.flatten(ty).0 == "Float";
        // Najczęściej wartość jest już właściwego rodzaju: sprawdzamy ją na miejscu. Dopiero gdy nie
        // pasuje, pytamy runtime, bo `as` umie też zamieniać (np. tekst JSON na rekord).
        let mut v = self.pin(v);
        if v.t == Kt::Dyn {
            v.at = At::M(self.mem(&v));
        }
        let (quick, yes, no) = (self.b.label(), self.b.label(), self.b.label());
        self.quick(ty, &v.t, v.at, quick);
        // Obie drogi zaczynają z tą wartością i żadna jej nie zostawia.
        let held = self.b.save();
        let prim = matches!(ty, TypeExpr::Name { cond: None, name, .. } if crate::vm::prim(name).is_some());
        let sure = prim && matches!(to, Kt::Int | Kt::Bool | Kt::Str);
        let (m, o) = self.dyn_out();
        if sure && alt.is_some() {
            // Liczba, tekst i Bool nie powstają przez `as` z niczego innego.
            self.done(v.clone());
            self.b.jmp(no);
        } else {
            let x = self.to_dyn(v.clone());
            let t = self.ty(ty);
            let own = self.own(x);
            let a = self.mem_at(own, &Kt::Dyn);
            let a = self.addr(a);
            if alt.is_some() {
                let ok = self.try_("v_as", vec![o, t, a]);
                self.b.br(Cc::Ne, ok, Opnd::I(0), yes, no);
            } else {
                let src = self.txt(&ty.to_string());
                self.try_("v_strict", vec![o, t, a, Opnd::I(src as i64)]);
                self.b.jmp(yes);
            }
        }
        let after = self.b.save();
        let ways: &[usize] = match alt {
            None => &[0, 1],
            Some(_) if sure => &[0, 2],
            Some(_) => &[0, 1, 2],
        };
        self.merge(key(e) + 3, ways.len(), &mut |g, i| {
            let i = ways[i];
            g.b.restore(if i == 0 { held.clone() } else { after.clone() });
            if i == 0 {
                g.b.start(quick);
                if v.t != Kt::Dyn || !matches!(to, Kt::Int | Kt::Float | Kt::Bool | Kt::Str | Kt::Bytes) {
                    let x = g.narrow(v.clone(), &to);
                    return g.coerce(x, &to);
                }
                let u = g.unwrapped(v.at, &to);
                return match v.tok {
                    Some(k) => {
                        g.b.let_go(k);
                        g.owned(to.clone(), u.at)
                    }
                    None => Val { konst: v.konst, ..u },
                };
            }
            if i == 1 {
                g.b.start(yes);
                let r = g.owned(Kt::Dyn, At::M(m));
                return g.coerce(r, &to);
            }
            let alt = alt.unwrap();
            g.b.start(no);
            match alt {
                Alt::Value(a) => {
                    let a = g.ex(a);
                    if !float {
                        return a;
                    }
                    if is_num(&a.t) {
                        return g.coerce(a, &Kt::Float);
                    }
                    let a = g.to_dyn(a);
                    let at = g.own(a);
                    let at = g.mem_at(at, &Kt::Dyn);
                    let p = g.addr(at);
                    g.call("v_widen", vec![p]);
                    g.owned(Kt::Dyn, At::M(at))
                }
                Alt::Return(a) => {
                    g.aside(|g| {
                        let v = a.as_ref().map_or(Val::unit(), |a| g.ex(a));
                        g.return_(v);
                    });
                    Val::new(Kt::Never, At::I(Opnd::I(0)))
                }
                Alt::Block(ss) => {
                    g.aside(|g| {
                        g.open_scope();
                        g.stmts(ss);
                        g.close_scope();
                        if g.b.open {
                            let r = g.call_r("v_orblock", vec![]);
                            g.b.fail(r);
                        }
                    });
                    Val::new(Kt::Never, At::I(Opnd::I(0)))
                }
            }
        })
    }

    pub fn try_expr(&mut self, x: &Expr) -> Val {
        let rest = self.env.try_rest(x);
        let v = self.ex(x);
        if rest.is_empty() || !matches!(v.t, Kt::Dyn | Kt::Rec(_) | Kt::One(_) | Kt::Uni(_)) {
            return v;
        }
        let ty = self.leaked(key(x), rest);
        if let Kt::Uni(u) = v.t {
            let l = self.leaf(ty);
            if !l.more && !u.has(&Kt::Dyn) {
                return self.try_uni(ty, &l, v, u);
            }
        }
        let v = self.to_dyn(v);
        let m = self.mem(&v);
        let v = Val { at: At::M(m), ..v };
        let (go, bad) = (self.b.label(), self.b.label());
        self.fits_type(ty, &v, go, false);
        self.b.jmp(bad);
        self.b.start(bad);
        if self.b.open {
            let w = v.clone();
            self.aside(|g| g.return_(w));
        }
        self.b.start(go);
        v
    }

    // Błąd wychodzi z funkcji jako same człony-błędy, a dalej idą tylko pozostałe człony.
    fn try_uni(&mut self, ty: &TypeExpr, l: &Leaf, v: Val, u: Uni) -> Val {
        let err = |a: &Kt| matches!(a, Kt::Rec(n) | Kt::One(n) if l.names.iter().any(|x| x == n));
        let (bad, good): (Vec<Kt>, Vec<Kt>) = u.arms().iter().cloned().partition(err);
        let go = self.b.label();
        self.fits_type(ty, &v, go, false);
        if self.b.open {
            let mut w = v.clone();
            self.aside(|g| {
                if !bad.is_empty() {
                    w = g.narrow(w.clone(), &Kt::union(bad.clone()));
                }
                g.return_(w.clone());
            });
        }
        self.b.start(go);
        if good.is_empty() { v } else { self.narrow(v, &Kt::union(good)) }
    }

    pub fn leaf(&mut self, t: &TypeExpr) -> Leaf {
        let mut l = Leaf::default();
        self.leaf_in(t, &mut l, 0);
        l
    }
    fn leaf_in(&mut self, t: &TypeExpr, l: &mut Leaf, depth: usize) {
        let env = self.env;
        for a in t.alts() {
            let TypeExpr::Name { name, cond, .. } = a else { continue };
            if cond.is_some() || depth > 20 {
                l.more = true;
            } else if let Some(p) = crate::vm::prim(name) {
                l.prims.push(p);
            } else if let Some((_, vs)) = BUILTIN_UNIONS.iter().find(|(u, _)| u == name) {
                l.names.extend(vs.iter().map(|v| v.to_string()));
            } else if BUILTIN_RECORDS.iter().any(|(r, _)| r == name) {
                l.names.push(name.clone());
            } else if let Some((d, _)) = env.types.get(name.as_str()) {
                match &d.body {
                    TypeBody::Record(_) => l.names.push(name.clone()),
                    TypeBody::Rhs(ts) => {
                        for t in ts {
                            match t {
                                TypeExpr::Name { name: n, .. } if !env.is_type(n) => l.names.push(n.clone()),
                                t => self.leaf_in(t, l, depth + 1),
                            }
                        }
                    }
                }
            } else if env.variants.contains_key(name.as_str()) && !env.is_type(name) {
                l.names.push(name.clone());
            } else {
                l.more = true;
            }
        }
    }
    pub fn is_strict(&mut self, ty: &TypeExpr, v: &Val, no: Label) {
        self.fits_type(ty, v, no, true)
    }
    // Człon unii pod adresem `p`, pożyczony.
    pub fn inside(&mut self, p: Reg, a: &Kt) -> Val {
        if matches!(a, Kt::Rec(_) | Kt::One(_)) {
            return Val::new(a.clone(), At::I(Opnd::R(p)));
        }
        self.load(Mem { base: Base::Reg(p), off: 16 }, a)
    }
    // Ten sam blok, o którym wiadomo więcej.
    fn retag(&mut self, v: Val, t: &Kt) -> Val {
        let v = Val { t: t.clone(), ..v };
        match v.tok {
            Some(k) => {
                self.b.let_go(k);
                self.owned(v.t, v.at)
            }
            None => v,
        }
    }
    // Unia, o której wiadomo już, że jest jednym z członów `t`.
    pub fn narrow(&mut self, v: Val, t: &Kt) -> Val {
        let Kt::Uni(u) = v.t else { return v };
        match t {
            Kt::Rec(_) | Kt::One(_) if u.has(t) => self.retag(v, t),
            Kt::Uni(w) if w.arms().iter().all(|a| u.has(a)) => self.retag(v, t),
            Kt::Dyn | Kt::Never | Kt::Uni(_) => v,
            t if u.has(t) => self.coerce(v, t),
            _ => v,
        }
    }
    // Skacze do `no`, gdy wartość nie pasuje do typu. Dalszy kod widzi wartość, która pasuje. Przy
    // `strict` wartość ma pasować bez zamiany (Int nie jest wtedy Money ani Float).
    pub fn fits_type(&mut self, ty: &TypeExpr, v: &Val, no: Label, strict: bool) {
        let l = self.leaf(ty);
        let has = |ps: &[P]| l.prims.iter().any(|p| ps.contains(p));
        let wide = has(&[P::Money, P::Float]);
        let ints = if strict { has(&[P::Int]) && !wide } else { has(&[P::Int]) || wide };
        let ok = |t: &Kt| match t {
            Kt::Never => true,
            Kt::Int => ints,
            Kt::Float => has(&[P::Float]),
            Kt::Bool => has(&[P::Bool]),
            Kt::Str => has(&[P::String]),
            Kt::Bytes => has(&[P::Bytes]),
            Kt::Rec(n) | Kt::One(n) => l.names.iter().any(|x| x == n),
            _ => false,
        };
        if ok(&v.t) {
            return;
        }
        let more = l.more && !strict;
        if let Kt::Uni(u) = v.t {
            // Numer w bloku mówi, który to człon. O członie, którego typ nie rozstrzyga, decyduje jego wartość.
            let (good, rest): (Vec<Kt>, Vec<Kt>) = u.arms().iter().cloned().partition(|a| ok(a));
            let (open, bad): (Vec<Kt>, Vec<Kt>) = rest.into_iter().partition(|a| more || *a == Kt::Dyn);
            if good.is_empty() && open.is_empty() {
                return self.b.jmp(no);
            }
            if bad.is_empty() && open.is_empty() {
                return;
            }
            let p = self.int_reg(v);
            let r = self.arm_of(p);
            let yes = self.b.label();
            // Prościej zapytać o te człony, których jest mniej.
            if open.is_empty() && bad.len() < good.len() {
                for a in &bad {
                    let (n, next) = (self.arm_rep(a), self.b.label());
                    self.b.br(Cc::Eq, r, Opnd::I(n as i64), no, next);
                    self.b.start(next);
                }
                return;
            }
            for a in &good {
                let (n, next) = (self.arm_rep(a), self.b.label());
                self.b.br(Cc::Eq, r, Opnd::I(n as i64), yes, next);
                self.b.start(next);
            }
            for a in &open {
                let (n, look, next) = (self.arm_rep(a), self.b.label(), self.b.label());
                self.b.br(Cc::Eq, r, Opnd::I(n as i64), look, next);
                self.b.start(look);
                let x = self.inside(p, a);
                self.fits_type(ty, &x, no, strict);
                self.b.jmp(yes);
                self.b.start(next);
            }
            self.b.jmp(no);
            return self.b.start(yes);
        }
        if v.t != Kt::Dyn && !more {
            return self.b.jmp(no);
        }
        let v = self.to_dyn(Val { tok: None, ..v.clone() });
        let m = self.mem(&v);
        // Kopia rekordu na czas pytania runtime ma własnego właściciela, więc obie drogi ją zwalniają.
        let (yes, end) = (self.b.label(), self.b.label());
        if v.tok.is_none() {
            let mut tags: Vec<i64> = vec![];
            for p in &l.prims {
                tags.extend(match p {
                    P::Int => &[][..],
                    P::Money => &[2],
                    P::Float => &[3],
                    P::String => &[7],
                    P::Bool => &[4],
                    P::Html => &[8],
                    P::Date => &[5],
                    P::DateTime => &[6],
                    P::Bytes => &[11],
                });
            }
            if ints {
                tags.insert(0, 1);
            }
            let tag = self.b.int();
            self.b.ins(Ins::Load(Size::B, tag, m));
            for t in tags {
                let next = self.b.label();
                self.b.br(Cc::Eq, tag, Opnd::I(t), yes, next);
                self.b.start(next);
            }
            if !l.names.is_empty() {
                let (chk, next) = (self.b.label(), self.b.label());
                let d = self.b.int();
                self.b.ins(Ins::Bin(Alu::Sub, d, tag, Opnd::I(12)));
                self.b.br(Cc::Lo, d, Opnd::I(2), chk, next);
                self.b.start(chk);
                let a = self.addr(m);
                for n in &l.names {
                    let (n, after) = (self.txt(n), self.b.label());
                    let r = self.call_b("v_named", vec![a, Opnd::I(n as i64)]);
                    self.b.br(Cc::Ne, r, Opnd::I(0), yes, after);
                    self.b.start(after);
                }
                self.b.jmp(next);
                self.b.start(next);
            }
        }
        if more && self.b.open {
            let t = self.ty(ty);
            let a = self.addr(m);
            let r = self.call_b("v_is", vec![t, a]);
            if v.tok.is_some() {
                self.done(v);
                self.b.br(Cc::Ne, r, Opnd::I(0), end, no);
                return self.b.start(end);
            }
            self.b.br(Cc::Ne, r, Opnd::I(0), yes, no);
        } else {
            self.done(v);
            self.b.jmp(no);
        }
        self.b.start(yes);
    }

    // ---------- warunki ----------

    pub fn cond(&mut self, e: &Expr, yes: Label, no: Label) {
        match &e.kind {
            ExprKind::Bool(b) => self.b.jmp(if *b { yes } else { no }),
            ExprKind::Not(x) => self.cond(x, no, yes),
            ExprKind::Bin { op, l, r } if *op == "&&" || *op == "||" => {
                let mid = self.b.label();
                if *op == "&&" { self.cond(l, mid, no) } else { self.cond(l, yes, mid) }
                self.b.start(mid);
                let before = self.empties();
                self.cond(r, yes, no);
                let after = self.empties();
                let both: Vec<Vec<bool>> =
                    before.iter().zip(&after).map(|(a, b)| a.iter().zip(b).map(|(a, b)| *a && *b).collect()).collect();
                self.set_empties(&both);
            }
            ExprKind::Bin { op, l, r } if is_cmp(op) => {
                let c = self.compare(op, l, r);
                self.jump(c, yes, no);
            }
            ExprKind::Is { e: x, ty, neg } => {
                let (yes, no) = if *neg { (no, yes) } else { (yes, no) };
                let v = self.ex(x);
                if v.tok.is_none() {
                    self.fits_type(ty, &v, no, false);
                    return self.b.jmp(yes);
                }
                let other = self.b.label();
                self.fits_type(ty, &v, other, false);
                let held = self.b.save();
                self.done(v.clone());
                self.b.jmp(yes);
                self.b.restore(held);
                self.b.start(other);
                self.done(v);
                self.b.jmp(no);
            }
            _ => {
                let v = self.ex(e);
                match self.boolean(v) {
                    Opnd::I(n) => self.b.jmp(if n != 0 { yes } else { no }),
                    Opnd::R(r) => self.b.br(Cc::Ne, r, Opnd::I(0), yes, no),
                }
            }
        }
    }
    pub fn jump(&mut self, c: Cmp, yes: Label, no: Label) {
        match c {
            Cmp::I(c, a, b) => self.b.br(c, a, b, yes, no),
            Cmp::F(c, a, b) => self.b.fbr(c, a, b, yes, no),
            Cmp::K(b) => self.b.jmp(if b { yes } else { no }),
        }
    }
    fn cmp_val(&mut self, c: Cmp) -> Val {
        let d = self.b.int();
        match c {
            Cmp::I(c, a, b) => self.b.ins(Ins::Set(c, d, a, b)),
            Cmp::F(c, a, b) => self.b.ins(Ins::FSet(c, d, a, b)),
            Cmp::K(b) => return Val::new(Kt::Bool, At::I(Opnd::I(b as i64))),
        }
        Val::bool(d)
    }
    fn compare(&mut self, op: &str, l: &Expr, r: &Expr) -> Cmp {
        let cc = op_cc(op);
        // Po porównaniu ułamków „mniejsze” to inne znaczniki niż po porównaniu liczb całkowitych.
        let fc = match cc {
            Cc::Lt => Cc::Mi,
            Cc::Le => Cc::Ls,
            c => c,
        };
        let eq = op == "==" || op == "!=";
        // Porównanie z krótkim stałym tekstem nie potrzebuje jego kopii w pamięci.
        for (x, k) in [(l, r), (r, l)] {
            if let (true, ExprKind::Str(t)) = (eq, &k.kind) {
                if let Some(w) = words(t) {
                    let v = self.ex(x);
                    let c = self.is_word(v, t, w);
                    return if op == "!=" { c.not() } else { c };
                }
            }
        }
        // O kolejności wobec tekstu z jednego znaku ASCII rozstrzyga pierwszy bajt.
        for (x, k, cc) in [(l, r, cc), (r, l, flip(cc))] {
            let ExprKind::Str(t) = &k.kind else { continue };
            if let (false, [c @ 1..=127]) = (eq, t.as_bytes()) {
                let v = self.ex(x);
                if v.t == Kt::Str {
                    return self.by_first(cc, v, *c as i64);
                }
                let k = self.text(t);
                return if std::ptr::eq(x, l) { self.by_order(op_cc(op), v, k) } else { self.by_order(op_cc(op), k, v) };
            }
        }
        let (a, b) = self.pair_num(l, r);
        if is_num(&a.t) && is_num(&b.t) {
            if a.t == Kt::Int && b.t == Kt::Int {
                return match (self.opnd(&a), self.opnd(&b)) {
                    (Opnd::I(x), Opnd::I(y)) => Cmp::K(match op {
                        "==" => x == y,
                        "!=" => x != y,
                        "<" => x < y,
                        "<=" => x <= y,
                        ">" => x > y,
                        _ => x >= y,
                    }),
                    (Opnd::I(x), Opnd::R(y)) => Cmp::I(flip(cc), y, Opnd::I(x)),
                    (Opnd::R(x), y) => Cmp::I(cc, x, y),
                };
            }
            let (a, b) = (self.finite(a), self.finite(b));
            return Cmp::F(fc, a, b);
        }
        if eq {
            let c = self.equal(a, b);
            return if op == "!=" { c.not() } else { c };
        }
        self.by_order(cc, a, b)
    }
    // Tekst wobec jednego znaku `c`: pierwszy bajt, a gdy jest ten sam, to czy jest coś dalej.
    fn by_first(&mut self, cc: Cc, v: Val, c: i64) -> Cmp {
        let m = self.mem(&v);
        let (r, len, b) = (self.b.int(), self.b.int(), self.b.int());
        let (short, long, end) = (self.b.label(), self.b.label(), self.b.label());
        self.b.ins(Ins::Load(Size::B, len, m.at(15)));
        self.b.br(Cc::Lo, len, Opnd::I(16), short, long);
        self.b.start(long);
        self.b.ins(Ins::Load(Size::X, r, m));
        self.b.ins(Ins::Load(Size::B, b, Mem { base: Base::Reg(r), off: 0 }));
        self.b.jmp(end);
        // Pusty tekst ma w tym miejscu 0.
        self.b.start(short);
        self.b.ins(Ins::Load(Size::B, b, m));
        self.b.jmp(end);
        self.b.start(end);
        self.done(v);
        if matches!(cc, Cc::Lt | Cc::Ge) {
            return Cmp::I(cc, b, Opnd::I(c));
        }
        let (more, twice, sum) = (self.b.int(), self.b.int(), self.b.int());
        self.b.ins(Ins::Set(Cc::Ne, more, len, Opnd::I(1)));
        self.b.ins(Ins::Bin(Alu::Add, twice, b, Opnd::R(b)));
        self.b.ins(Ins::Bin(Alu::Add, sum, twice, Opnd::R(more)));
        Cmp::I(cc, sum, Opnd::I(2 * c))
    }
    fn by_order(&mut self, cc: Cc, a: Val, b: Val) -> Cmp {
        let r = if a.t == Kt::Str && b.t == Kt::Str {
            let (x, y) = (self.str_addr(&a), self.str_addr(&b));
            let r = self.call_r("s_cmp", vec![x, y]);
            self.done(b);
            self.done(a);
            r
        } else {
            let (a, x) = self.seen(a);
            let (b, y) = self.seen(b);
            let r = self.try_("v_cmp", vec![x, y]);
            self.done(b);
            self.done(a);
            r
        };
        Cmp::I(cc, r, Opnd::I(0))
    }
    // Rejestr z liczbą Float, która na pewno jest skończona.
    fn finite(&mut self, v: Val) -> Reg {
        let v = self.coerce(v, &Kt::Float);
        let At::F(r) = v.at else { unreachable!() };
        if v.raw {
            let c = self.b.clean();
            self.b.ins(Ins::FChk(r, c));
        }
        r
    }
    pub fn is_text(&mut self, v: Val, t: &str) -> Cmp {
        if let (Kt::Str, Some(w)) = (&v.t, words(t)) {
            return self.is_word(v, t, w);
        }
        let k = self.text(t);
        self.equal(v, k)
    }
    // Typ złożony przy kompilacji, jeden na wyrażenie.
    fn leaked(&mut self, key: usize, ts: Vec<TypeExpr>) -> &'static TypeExpr {
        self.unions.entry(key).or_insert_with(|| Box::leak(Box::new(TypeExpr::Union(ts))))
    }
    pub fn is_word(&mut self, v: Val, t: &str, (p, q): (u64, u64)) -> Cmp {
        if v.t != Kt::Str {
            let k = self.text(t);
            return self.equal(v, k);
        }
        let m = self.mem(&v);
        if t.is_empty() {
            let n = self.b.int();
            self.b.ins(Ins::Load(Size::B, n, m.at(15)));
            self.done(v);
            return Cmp::I(Cc::Eq, n, Opnd::I(0));
        }
        let mut rs = vec![];
        for (off, w) in [(0, p), (8, q)] {
            let (a, x) = (self.b.int(), self.b.int());
            self.b.ins(Ins::Load(Size::X, a, m.at(off)));
            self.b.ins(Ins::Bin(Alu::Xor, x, a, Opnd::I(w as i64)));
            rs.push(x);
        }
        let z = self.b.int();
        self.b.ins(Ins::Bin(Alu::Or, z, rs[0], Opnd::R(rs[1])));
        self.done(v);
        Cmp::I(Cc::Eq, z, Opnd::I(0))
    }
    // Unia równa się wartości jednego rodzaju tylko wtedy, gdy jest tym członem i jego wartość jest równa.
    fn equal_arm(&mut self, a: Val, u: Uni, b: Val) -> Cmp {
        let list = |t: &Kt| matches!(t, Kt::List(_));
        let Some(arm) = u.arms().iter().find(|t| **t == b.t || list(t) && list(&b.t)) else {
            self.done(b);
            self.done(a);
            return Cmp::K(false);
        };
        let p = self.int_reg(&a);
        let r = self.arm_of(p);
        let n = Opnd::I(self.arm_rep(arm) as i64);
        if let Kt::One(_) = arm {
            self.done(a);
            return Cmp::I(Cc::Eq, r, n);
        }
        let out = self.b.int();
        self.b.ins(Ins::Int(out, 0));
        let (look, yes, end) = (self.b.label(), self.b.label(), self.b.label());
        self.b.br(Cc::Eq, r, n, look, end);
        self.b.start(look);
        let x = self.inside(p, arm);
        let c = self.equal(x, Val { tok: None, ..b.clone() });
        self.jump(c, yes, end);
        self.b.start(yes);
        self.b.ins(Ins::Int(out, 1));
        self.b.jmp(end);
        self.b.start(end);
        self.done(b);
        self.done(a);
        Cmp::I(Cc::Ne, out, Opnd::I(0))
    }
    pub fn equal(&mut self, a: Val, b: Val) -> Cmp {
        let (a, b) = match (&a.t, &b.t) {
            (Kt::Never, t) => { let t = t.clone(); (self.coerce(a, &t), b) }
            (t, Kt::Never) => { let t = t.clone(); (a, self.coerce(b, &t)) }
            _ => (a, b),
        };
        let (a, b) = if matches!(b.t, Kt::Uni(_)) && !matches!(a.t, Kt::Uni(_)) { (b, a) } else { (a, b) };
        if let (Kt::One(x), Kt::One(y)) = (&a.t, &b.t) {
            return Cmp::K(x == y);
        }
        if let Kt::Uni(u) = a.t {
            if !u.has(&Kt::Dyn) && !matches!(b.t, Kt::Uni(_) | Kt::Dyn | Kt::Float) && !(b.t == Kt::Int && u.has(&Kt::Float)) {
                return self.equal_arm(a, u, b);
            }
        }
        let r = match (&a.t, &b.t) {
            (Kt::Bool, Kt::Bool) | (Kt::Never, Kt::Never) => {
                let r = self.int_reg(&a);
                let o = self.opnd(&b);
                return Cmp::I(Cc::Eq, r, o);
            }
            (Kt::Str, Kt::Str) => {
                let (x, y) = (self.str_addr(&a), self.str_addr(&b));
                self.call_b("s_eq", vec![x, y])
            }
            (Kt::Dyn, Kt::Str) => {
                let (x, y) = (self.str_addr(&a), self.str_addr(&b));
                self.call_b("v_str", vec![x, y])
            }
            (Kt::Str, Kt::Dyn) => {
                let (x, y) = (self.str_addr(&a), self.str_addr(&b));
                self.call_b("v_str", vec![y, x])
            }
            (s, t) if (s.fits(t) || t.fits(s)) && matches!(s, Kt::Bytes | Kt::List(_) | Kt::Rec(_) | Kt::Uni(_)) => {
                let t = if s.fits(t) { t.clone() } else { s.clone() };
                let el = self.el(&t);
                let (x, y) = (self.str_addr(&a), self.str_addr(&b));
                self.call_b("same", vec![x, y, Opnd::I(el as i64)])
            }
            _ => {
                let (a, x) = self.seen(a);
                let (b, y) = self.seen(b);
                let r = self.call_b("v_eq", vec![x, y]);
                self.done(b);
                self.done(a);
                return Cmp::I(Cc::Ne, r, Opnd::I(0));
            }
        };
        self.done(b);
        self.done(a);
        Cmp::I(Cc::Ne, r, Opnd::I(0))
    }

    // ---------- liczby ----------

    // Obie strony działania. Float bez sprawdzenia zostaje po lewej tylko wtedy, gdy prawa strona nie
    // może zgłosić innego błędu ani niczego zrobić.
    fn pair_num(&mut self, l: &Expr, r: &Expr) -> (Val, Val) {
        let mut a = self.ex(l);
        if a.tok.is_none() && !a.t.scalar() && !a.konst && self.upset(l, &[r]) {
            a = self.pin(a);
        }
        if a.raw && !self.calm(r) {
            a = self.sure(a);
        }
        let b = self.ex(r);
        (a, b)
    }
    fn calm(&mut self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Int(_) | ExprKind::Float(_) => true,
            ExprKind::Ident(n) => self.find(n).is_some_and(|(i, j)| is_num(&self.scopes[i][j].t)),
            ExprKind::Bin { op, l, r } if matches!(*op, "+" | "-" | "*") => {
                self.calm(l) && self.calm(r) && (self.floaty(l) || self.floaty(r))
            }
            ExprKind::Field { .. } => self.floaty(e),
            _ => false,
        }
    }
    // Czy wyrażenie na pewno ma rodzaj Float (sprawdza tylko zmienne, ich pola i działania).
    fn floaty(&mut self, e: &Expr) -> bool {
        self.plain(e) == Some(Kt::Float)
    }
    fn plain(&mut self, e: &Expr) -> Option<Kt> {
        match &e.kind {
            ExprKind::Float(_) => Some(Kt::Float),
            ExprKind::Ident(n) => self.find(n).map(|(i, j)| self.scopes[i][j].t.clone()),
            ExprKind::Field { obj, name } => {
                let t = self.plain(obj)?;
                self.rec_field(&t, name).map(|x| x.0)
            }
            ExprKind::Bin { op, l, r } if matches!(*op, "+" | "-" | "*") => {
                let (a, b) = (self.plain(l), self.plain(r));
                (a == Some(Kt::Float) || b == Some(Kt::Float)).then_some(Kt::Float)
            }
            _ => None,
        }
    }

    pub fn arith(&mut self, op: &str, a: Val, b: Val) -> Val {
        if a.t == Kt::Int && b.t == Kt::Int {
            return self.ints(op, a, b);
        }
        let float = a.t == Kt::Float || b.t == Kt::Float;
        if float && op != "%" && is_num(&a.t) && is_num(&b.t) {
            return self.floats(op, a, b);
        }
        let name = match op {
            "+" => "v_add",
            "-" => "v_sub",
            "*" => "v_mul",
            "/" => "v_div",
            _ => "v_rem",
        };
        let v = self.dyn_call(name, vec![a, b]);
        if float { self.coerce(v, &Kt::Float) } else { v }
    }
    fn floats(&mut self, op: &str, a: Val, b: Val) -> Val {
        let konst = matches!(b.at, At::I(Opnd::I(n)) if n != 0);
        let (mut a, mut b) = (self.coerce(a, &Kt::Float), self.coerce(b, &Kt::Float));
        if op == "/" {
            (a, b) = (self.sure(a), self.sure(b));
        }
        let (At::F(x), At::F(y)) = (a.at, b.at) else { unreachable!() };
        if op == "/" && !konst {
            let (z, r) = (self.b.float(), self.b.int());
            self.b.ins(Ins::Flt(z, 0.0));
            self.b.ins(Ins::FSet(Cc::Eq, r, y, z));
            let c = self.b.clean();
            self.b.ins(Ins::Trap(Cc::Ne, r, Opnd::I(0), Why::Div, c));
        }
        let (f, neg0) = match op {
            "+" => (Fop::Add, a.neg0 && b.neg0),
            "-" => (Fop::Sub, a.neg0),
            "*" => (Fop::Mul, true),
            _ => (Fop::Div, true),
        };
        let d = self.b.float();
        self.b.ins(Ins::FBin(f, d, x, y));
        Val { raw: true, neg0, ..Val::new(Kt::Float, At::F(d)) }
    }
    fn neg(&mut self, v: Val) -> Val {
        match (&v.t, v.at) {
            (Kt::Int, At::I(Opnd::I(n))) => Val::num(-n),
            (Kt::Int, At::I(Opnd::R(r))) => {
                let (z, d) = (self.reg(Opnd::I(0)), self.b.int());
                self.b.ins(Ins::Bin(Alu::Sub, d, z, Opnd::R(r)));
                Val::int(d).within(-v.hi, -v.lo)
            }
            (Kt::Float, At::F(r)) => {
                let z = self.flt(0.0);
                let At::F(z) = z.at else { unreachable!() };
                let d = self.b.float();
                self.b.ins(Ins::FBin(Fop::Sub, d, z, r));
                Val { raw: v.raw, ..Val::new(Kt::Float, At::F(d)) }
            }
            _ => self.dyn_call("v_neg", vec![v]),
        }
    }
    fn ints(&mut self, op: &str, a: Val, b: Val) -> Val {
        let (x, y) = (self.opnd(&a), self.opnd(&b));
        let big = |v: &Val| v.lo.unsigned_abs().max(v.hi.unsigned_abs()) as i64;
        if op == "/" || op == "%" {
            let r = self.reg(x);
            if !matches!(y, Opnd::I(n) if n != 0) && !(b.lo > 0 || b.hi < 0) {
                let q = self.reg(y);
                let (why, c) = (if op == "/" { Why::Div } else { Why::Rem(r) }, self.b.clean());
                self.b.ins(Ins::Trap(Cc::Eq, q, Opnd::I(0), why, c));
            }
            let d = self.b.int();
            self.b.ins(Ins::Bin(if op == "/" { Alu::Div } else { Alu::Rem }, d, r, y));
            let v = Val::int(d);
            let m = if op == "/" {
                match y { Opnd::I(n) if n != 0 => big(&a) / n.abs(), _ => big(&a) }
            } else {
                big(&a).min(big(&b).max(1) - 1)
            };
            let plus = a.lo >= 0 && (op == "%" || b.lo >= 0);
            return v.within(if plus { 0 } else { -m }, m);
        }
        let (al, ah, bl, bh) = (a.lo as i128, a.hi as i128, b.lo as i128, b.hi as i128);
        let (lo, hi) = match op {
            "+" => (al + bl, ah + bh),
            "-" => (al - bh, ah - bl),
            _ => {
                let p = [al * bl, al * bh, ah * bl, ah * bh];
                (*p.iter().min().unwrap(), *p.iter().max().unwrap())
            }
        };
        let max = MAX as i128;
        if let (Opnd::I(_), Opnd::I(_)) = (x, y) {
            if lo.abs() <= max {
                return Val::num(lo as i64);
            }
        }
        let (x, y) = if matches!(x, Opnd::I(_)) && op != "-" { (y, x) } else { (x, y) };
        let x = self.reg(x);
        let d = self.b.int();
        let alu = match op { "+" => Alu::Add, "-" => Alu::Sub, _ => Alu::Mul };
        if lo < i64::MIN as i128 || hi > i64::MAX as i128 {
            let c = self.b.clean();
            self.b.ins(Ins::MulChk(d, x, y, c));
            // Iloczyn mieści się w 64 bitach, ale Int jest węższy.
            self.b.in_range(d, true, true);
            return Val::int(d);
        }
        self.b.ins(Ins::Bin(alu, d, x, y));
        let (low, high) = (lo < -max, hi > max);
        if low || high {
            self.b.in_range(d, low, high);
        }
        Val::int(d).within(lo.max(-max) as i64, hi.min(max) as i64)
    }

    // ---------- dodawanie i sklejanie ----------

    // Kawałki tekstu, które można skleić na raz, albo jedna wartość.
    pub fn plus(&mut self, e: &Expr) -> Vec<Val> {
        let ExprKind::Bin { op: "+", l, r } = &e.kind else { return vec![self.ex(e)] };
        if right_first(l, r) {
            let b = self.right(r);
            self.stay = None;
            let a = self.ex(l);
            return vec![self.append(a, b)];
        }
        let mut a = self.plus(l);
        if a.len() == 1 {
            let mut v = a.pop().unwrap();
            if v.tok.is_none() && !v.t.scalar() && !v.konst && self.upset(l, &[r]) {
                v = self.pin(v);
            }
            if v.raw && !self.calm(r) {
                v = self.sure(v);
            }
            a.push(v);
        } else if self.upset(l, &[r]) {
            a = a.into_iter().map(|v| self.pin(v)).collect();
        }
        if a[0].t != Kt::Str {
            let b = self.right(r);
            return vec![self.append(a.pop().unwrap(), b)];
        }
        let b = self.ex(r);
        if b.t == Kt::Str {
            if a.len() == 16 {
                a = vec![self.glue(a, grows(l))];
            }
            a.push(b);
            return a;
        }
        let a = self.glue(a, grows(l));
        vec![self.arith("+", a, b)]
    }
    // `grows`: pierwszy kawałek to zmienna, do której program pewnie jeszcze coś dopisze.
    pub fn glue(&mut self, mut vs: Vec<Val>, grows: bool) -> Val {
        if let Some((_, (i, j))) = self.stay.filter(|_| vs[0].tok.is_none()) {
            if vs[0].at == self.scopes[i][j].at {
                self.stay = None;
                vs[0] = self.take_var((i, j));
            }
        }
        if vs.len() == 1 {
            return vs.pop().unwrap();
        }
        if grows && vs[0].tok.is_some() {
            let a = vs.remove(0);
            self.grow(&a, vs);
            return a;
        }
        let (t, n) = self.table(&vs);
        let m = self.temp(&Kt::Str);
        let o = self.addr(m);
        self.call("s_cat", vec![o, t, n]);
        let v = self.owned(Kt::Str, At::M(m));
        for x in vs.into_iter().rev() {
            self.done(x);
        }
        v
    }
    // Dopisuje kawałki do tekstu `a` tam, gdzie leży.
    pub fn grow(&mut self, a: &Val, vs: Vec<Val>) {
        let to = self.str_addr(a);
        if let [b] = &vs[..] {
            let b = self.str_addr(b);
            self.call("s_one", vec![to, b]);
        } else {
            let (t, n) = self.table(&vs);
            self.call("s_add", vec![to, t, n]);
        }
        for x in vs.into_iter().rev() {
            self.done(x);
        }
    }
    // Tablica adresów kawałków i ich liczba.
    fn table(&mut self, vs: &[Val]) -> (Opnd, Opnd) {
        let tab = self.b.temp((8 * vs.len() as u32).next_multiple_of(16));
        for (i, v) in vs.iter().enumerate() {
            let a = self.str_addr(v);
            self.b.ins(Ins::Store(Size::X, a, tab.at(8 * i as i32)));
        }
        (self.addr(tab), Opnd::I(vs.len() as i64))
    }
    // Prawa strona `+`: elementy listy bez budowania samej listy.
    fn right(&mut self, r: &Expr) -> Right {
        match &r.kind {
            ExprKind::List(xs) if !xs.is_empty() && xs.len() <= 4 => {
                let items: Vec<&Expr> = xs.iter().collect();
                Right::Items(self.in_order(&items))
            }
            _ => Right::One(self.ex(r)),
        }
    }
    fn append(&mut self, a: Val, b: Right) -> Val {
        let vs = match b {
            Right::Items(vs) => vs,
            Right::One(b) => {
                return match (&a.t, &b.t) {
                    (Kt::List(_), Kt::List(_)) => {
                        let t = join(&a.t, &b.t);
                        let el = self.el(&t.elem());
                        let (a, b) = (self.coerce(a, &t), self.coerce(b, &t));
                        let (a, b) = (self.own_val(a), self.own_val(b));
                        let (a, b) = (self.own(a), self.own(b));
                        let (At::I(a), At::I(b)) = (a, b) else { unreachable!() };
                        let r = self.call_r("l_cat", vec![a, b, Opnd::I(el as i64)]);
                        self.owned(t, At::I(Opnd::R(r)))
                    }
                    (Kt::Bytes, Kt::Bytes) => {
                        let v = self.dyn_call("v_add", vec![a, b]);
                        self.coerce(v, &Kt::Bytes)
                    }
                    _ => self.arith("+", a, b),
                };
            }
        };
        let t = vs.iter().fold(Kt::Never, |t, v| join(&t, &v.t));
        if !matches!(a.t, Kt::List(_)) {
            let b = self.new_list(&t, vs);
            return self.arith("+", a, b);
        }
        let t = join(&a.t, &Kt::list(t));
        let el = t.elem();
        let a = self.coerce(a, &t);
        let vs: Vec<Val> = vs.into_iter().map(|v| { let v = self.coerce(v, &el); self.sure(v) }).collect();
        let At::I(o) = self.own(a) else { unreachable!() };
        let mut l = self.reg(o);
        let n = self.el(&el);
        for v in vs {
            // Dopisanie nie może się nie udać, więc między własnością a zapisem nie ma błędów.
            let at = self.own(v);
            l = self.push(l, at, &el, n);
        }
        self.owned(t, At::I(Opnd::R(l)))
    }
    // Dopisuje element, który ma już właściciela w `at`. Zwraca listę, zwykle tę samą.
    pub fn push(&mut self, l: Reg, at: At, t: &Kt, el: u32) -> Reg {
        let r = self.b.int();
        self.b.ins(Ins::Mov(r, l));
        let (one, room, slow, end) = (self.b.label(), self.b.label(), self.b.label(), self.b.label());
        self.if_only(l, one, slow);
        self.b.start(one);
        let n = self.len(l);
        let cap = self.b.int();
        self.b.ins(Ins::Load(Size::X, cap, Mem { base: Base::Reg(l), off: CAP }));
        self.b.br(Cc::Lt, n, Opnd::R(cap), room, slow);
        self.b.start(room);
        let p = self.items(l);
        let Base::Reg(p) = p.base else { unreachable!() };
        let to = self.elem_at(p, n, t);
        self.store(at, t, to);
        let m = self.b.int();
        self.b.ins(Ins::Bin(Alu::Add, m, n, Opnd::I(1)));
        self.b.ins(Ins::Store(Size::X, Opnd::R(m), Mem { base: Base::Reg(l), off: LEN }));
        self.b.jmp(end);
        self.b.start(slow);
        let m = if *t == Kt::Bool {
            let m = self.b.temp(16);
            self.store(at, t, m);
            m
        } else {
            self.mem_at(at, t)
        };
        let a = self.addr(m);
        let x = self.call_r("l_push", vec![Opnd::R(l), a, Opnd::I(el as i64)]);
        self.b.ins(Ins::Mov(r, x));
        self.b.jmp(end);
        self.b.start(end);
        r
    }
    // Miejsce elementu o numerze i.
    pub fn elem_at(&mut self, p: Reg, i: Reg, t: &Kt) -> Mem {
        let (o, a) = (self.b.int(), self.b.int());
        let shift = t.step().trailing_zeros() as i64;
        let o = if shift == 0 { i } else { self.b.ins(Ins::Bin(Alu::Shl, o, i, Opnd::I(shift))); o };
        self.b.ins(Ins::Bin(Alu::Add, a, p, Opnd::R(o)));
        Mem { base: Base::Reg(a), off: 0 }
    }
}
enum Right {
    One(Val),
    Items(Vec<Val>),
}
fn op_cc(op: &str) -> Cc {
    match op {
        "==" => Cc::Eq,
        "!=" => Cc::Ne,
        "<" => Cc::Lt,
        "<=" => Cc::Le,
        ">" => Cc::Gt,
        _ => Cc::Ge,
    }
}
fn flip(c: Cc) -> Cc {
    match c {
        Cc::Lt => Cc::Gt,
        Cc::Le => Cc::Ge,
        Cc::Gt => Cc::Lt,
        Cc::Ge => Cc::Le,
        c => c,
    }
}

// Czy `a + b + c` zaczyna się od zmiennej, do której program może dopisywać dalej.
fn grows(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Bin { op: "+", l, .. } => grows(l),
        k => matches!(k, ExprKind::Ident(_)),
    }
}
