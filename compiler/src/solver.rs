// Porównywanie warunków dla `sowa review`: czy stary warunek wynika z nowego.
//
// Warunek to wyrażenie logiczne nad value, jego polami, len(...) i parametrami funkcji. Porównania
// liniowe (+, -, mnożenie przez stałą) solver rozumie. Równość z wariantem albo tekstem
// (value.status == Issued) to przypisanie wartości. Reszta (valid_email(value), mnożenie dwóch
// zmiennych) to zdanie, o którym solver wie tylko tyle, że nie może być naraz prawdziwe i fałszywe.
//
// Pytanie „czy nowe ⇒ stare” solver zamienia na „czy nowe ∧ ¬stare ma rozwiązanie”. Formułę
// rozkłada na alternatywę koniunkcji (DNF), a każdą koniunkcję nierówności sprawdza eliminacją
// Fouriera–Motzkina na liczbach całkowitych (algebra.rs). Money liczy się w swojej najmniejszej części,
// więc też jest całkowite. Rozwiązanie to kontrprzykład: wartość, którą nowy warunek przepuszcza, a stary nie.

use crate::algebra::*;
use crate::ast::*;
use crate::runtime::own_name;
use std::collections::BTreeSet;

#[derive(Debug, PartialEq)]
pub enum Verdict {
    // Nowy warunek jest taki sam albo ostrzejszy.
    Implied,
    // Nowy warunek przepuszcza wartość, której stary nie przepuszczał.
    Counter(String),
    // Solver nie umie rozstrzygnąć.
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Num {
    Int,
    Money,
}

// Formuła po rozkładzie: alternatywa koniunkcji. None, gdy rozkład jest za duży.
type Dnf = Vec<Vec<F>>;
const MAX_CONJ: usize = 512;

fn and(a: Dnf, b: Dnf) -> Option<Dnf> {
    if a.len() * b.len() > MAX_CONJ {
        return None;
    }
    let mut out = vec![];
    for x in &a {
        for y in &b {
            let mut c = x.clone();
            c.extend(y.iter().cloned());
            out.push(c);
        }
    }
    Some(out)
}

struct Conv<'a> {
    num: &'a dyn Fn(&Expr) -> Option<Num>,
    dom: &'a dyn Fn(&Expr) -> Option<Vec<String>>,
    // Ile miejsc po przecinku ma Money.
    places: u32,
    world: World,
    // Zmienne len(...), które nie mogą być ujemne.
    nonneg: BTreeSet<Var>,
}

impl Conv<'_> {
    fn is_term(e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Ident(_) => true,
            ExprKind::Field { obj, .. } => Conv::is_term(obj),
            ExprKind::Call { name, args } => name == "len" && args.len() == 1,
            _ => false,
        }
    }

    fn lin(&mut self, e: &Expr) -> Option<Poly> {
        match &e.kind {
            ExprKind::Int(n) => Some(Poly::int(*n as i128)),
            ExprKind::Dec(s) => Rat::dec(s).map(Poly::konst),
            ExprKind::Neg(x) => Some(self.lin(x)?.neg()),
            ExprKind::Bin { op: "+", l, r } => self.lin(l)?.add(&self.lin(r)?),
            ExprKind::Bin { op: "-", l, r } => self.lin(l)?.sub(&self.lin(r)?),
            ExprKind::Bin { op: "*", l, r } => {
                let (a, b) = (self.lin(l)?, self.lin(r)?);
                (a.as_const().is_some() || b.as_const().is_some()).then(|| a.mul(&b))?
            }
            ExprKind::Call { .. } if Conv::is_term(e) => {
                let v = self.world.var(&e.to_string(), 0);
                self.nonneg.insert(v);
                Some(Poly::var(v))
            }
            _ if Conv::is_term(e) => {
                let places = if (self.num)(e)? == Num::Money { self.places } else { 0 };
                Some(Poly::var(self.world.var(&e.to_string(), places)))
            }
            _ => None,
        }
    }

    fn value_atom(e: &Expr) -> Option<String> {
        match &e.kind {
            ExprKind::Ident(n) if own_name(n).starts_with(char::is_uppercase) => Some(n.clone()),
            ExprKind::Str(s) => Some(quote(s)),
            _ => None,
        }
    }

    fn cmp(&mut self, op: &str, l: &Expr, r: &Expr) -> F {
        if op == "==" || op == "!=" {
            for (t, v) in [(l, r), (r, l)] {
                if let (Some(val), true) = (Conv::value_atom(v), Conv::is_term(t)) {
                    if let Some(d) = (self.dom)(t) {
                        self.world.domain(&t.to_string(), || d);
                    }
                    return F::Is(t.to_string(), val, op == "==");
                }
            }
        }
        self.arith(op, l, r).unwrap_or_else(|| F::Opaque(format!("{} {} {}", l, op, r), true))
    }

    fn arith(&mut self, op: &str, l: &Expr, r: &Expr) -> Option<F> {
        let (a, b) = (self.lin(l)?, self.lin(r)?);
        Some(match op {
            "<" => F::cmp(a.sub(&b)?, Rel::Lt),
            "<=" => F::cmp(a.sub(&b)?, Rel::Le),
            ">" => F::cmp(b.sub(&a)?, Rel::Lt),
            ">=" => F::cmp(b.sub(&a)?, Rel::Le),
            "==" => F::cmp(a.sub(&b)?, Rel::Eq),
            _ => F::cmp(a.sub(&b)?, Rel::Ne),
        })
    }

    // DNF wyrażenia albo jego zaprzeczenia (pos = false).
    fn dnf(&mut self, e: &Expr, pos: bool) -> Option<Dnf> {
        match &e.kind {
            ExprKind::Bool(b) => Some(if *b == pos { vec![vec![]] } else { vec![] }),
            ExprKind::Not(x) => self.dnf(x, !pos),
            ExprKind::Bin { op, l, r } if *op == "&&" || *op == "||" => {
                let a = self.dnf(l, pos)?;
                let b = self.dnf(r, pos)?;
                // ¬(a && b) = ¬a || ¬b
                if (*op == "&&") == pos {
                    and(a, b)
                } else {
                    let mut v = a;
                    v.extend(b);
                    (v.len() <= MAX_CONJ).then_some(v)
                }
            }
            ExprKind::Bin { op, l, r } if matches!(*op, "<" | "<=" | ">" | ">=" | "==" | "!=") => {
                let lit = self.cmp(op, l, r);
                Some(vec![vec![if pos { lit } else { lit.not() }]])
            }
            _ => Some(vec![vec![F::Opaque(e.to_string(), pos)]]),
        }
    }

    fn all(&mut self, es: &[Expr], pos: bool) -> Option<Dnf> {
        if pos {
            let mut acc: Dnf = vec![vec![]];
            for e in es {
                acc = and(acc, self.dnf(e, true)?)?;
            }
            Some(acc)
        } else {
            // ¬(a ∧ b) = ¬a ∨ ¬b
            let mut acc: Dnf = vec![];
            for e in es {
                acc.extend(self.dnf(e, false)?);
            }
            (acc.len() <= MAX_CONJ).then_some(acc)
        }
    }
}

fn opaque_keys(e: &Expr, out: &mut BTreeSet<String>) {
    match &e.kind {
        ExprKind::Not(x) => opaque_keys(x, out),
        ExprKind::Bin { op, l, r } if *op == "&&" || *op == "||" => {
            opaque_keys(l, out);
            opaque_keys(r, out);
        }
        ExprKind::Bin { op, l, r } if matches!(*op, "<" | "<=" | ">" | ">=" | "==" | "!=") => {
            out.insert(format!("{} {} {}", l, op, r));
        }
        _ => {
            out.insert(e.to_string());
        }
    }
}

fn show(v: i128, places: u32) -> String {
    let one = 10i128.pow(places);
    if v % one == 0 {
        return (v / one).to_string();
    }
    let mut frac = format!("{:0w$}", (v % one).abs(), w = places as usize);
    while frac.len() > 2 && frac.ends_with('0') {
        frac.pop();
    }
    format!("{}{}.{}", if v < 0 { "-" } else { "" }, (v / one).abs(), frac)
}

enum Conj {
    Unsat,
    Sat(String),
    Unknown,
}

fn solve_conj(w: &World, lits: &[F], nonneg: &BTreeSet<Var>) -> Conj {
    let Some(known) = Known::of(lits, w) else { return Conj::Unsat };
    // != rozbija się na < albo >.
    let nes = lits.iter().filter(|l| matches!(l, F::Cmp(_, Rel::Ne))).count();
    if nes > 8 {
        return Conj::Unknown;
    }
    let mut gave_up = false;
    for mask in 0..(1u32 << nes) {
        let mut les: Vec<Le> = vec![];
        let mut i = 0;
        for l in lits {
            let F::Cmp(p, rel) = l else { continue };
            match rel {
                Rel::Le | Rel::Lt => les.push((p.clone(), *rel == Rel::Lt)),
                Rel::Eq => les.extend([(p.clone(), false), (p.neg(), false)]),
                Rel::Ne => {
                    les.push((if mask & (1 << i) == 0 { p.clone() } else { p.neg() }, true));
                    i += 1;
                }
            }
        }
        let used: BTreeSet<Var> = les.iter().flat_map(|(p, _)| p.vars()).collect();
        les.extend(used.intersection(nonneg).map(|v| (Poly::var(*v).neg(), false)));
        let (rows, vars) = w.rows(&les);
        // Sprawdzana wartość i jej pola idą pierwsze, a reszta od końca alfabetu, żeby kontrprzykład był zawsze ten sam.
        let mut order: Vec<u32> = (0..vars.len() as u32).collect();
        order.sort_by_key(|i| {
            let n = w.name(vars[*i as usize][0]);
            std::cmp::Reverse((n.split('.').next() == Some(VALUE), n))
        });
        let real: Vec<bool> = vars.iter().map(|m| w.is_real(m)).collect();
        match fm(rows, &real, Some(&order), &mut { u64::MAX }) {
            Fm::Unsat => continue,
            Fm::GiveUp => gave_up = true,
            // Rozwiązanie jest, ale bez wartości.
            Fm::Sat(_) if real.contains(&true) => gave_up = true,
            Fm::Sat(model) => {
                let value = |v: Var| {
                    let i = vars.iter().position(|m| m[0] == v)?;
                    Rat::int(model[i]).mul(Rat::unit(w.places_of(v))?)
                };
                if !les.iter().all(|(p, strict)| p.value(&value).is_some_and(|x| x.0 < 0 || x.0 == 0 && !strict)) {
                    gave_up = true;
                    continue;
                }
                let mut parts: Vec<(String, String)> = vec![];
                for i in order.iter().rev() {
                    let v = vars[*i as usize][0];
                    parts.push((w.name(v).to_string(), show(model[*i as usize], w.places_of(v))));
                }
                for (t, (eq, ne)) in &known.is {
                    // Przy znanej dziedzinie `!= Issued` wybiera inny wariant.
                    let other = || w.domain_of(t)?.iter().find(|x| !ne.contains(&x.as_str())).cloned();
                    parts.push(match eq.map(str::to_string).or_else(other) {
                        Some(v) => (t.to_string(), v),
                        None => (format!("{} !=", t), ne.join(", ")),
                    });
                }
                if parts.len() == 1 && parts[0].0 == VALUE {
                    return Conj::Sat(parts[0].1.clone());
                }
                let s: Vec<String> = parts
                    .iter()
                    .map(|(k, v)| if k.ends_with(" !=") { format!("{} {}", k, v) } else { format!("{} = {}", k, v) })
                    .collect();
                return Conj::Sat(s.join(", "));
            }
        }
    }
    if gave_up { Conj::Unknown } else { Conj::Unsat }
}

// Czy koniunkcja `new` pociąga koniunkcję `old`? Warunki muszą mieć parametr nazwany value.
// `num` mówi, czy term (value, value.pole, parametr) jest liczbą, a jeśli tak, to jaką.
// `dom` podaje warianty termu, którego typ to unia wariantów bez danych.
pub fn implies(
    new: &[Expr],
    old: &[Expr],
    num: &dyn Fn(&Expr) -> Option<Num>,
    dom: &dyn Fn(&Expr) -> Option<Vec<String>>,
) -> Verdict {
    // Kontrprzykład w pełnych groszach najłatwiej przeczytać, więc najpierw taki. Kwota może mieć jednak
    // ułamki grosza: `value > 0` przepuszcza 0.005, a `value >= 0.01` nie. Przy 20 miejscach Money jest dla
    // algebra.rs liczbą rzeczywistą, więc „wynika” obejmuje wszystkie kwoty.
    let at = |places| implies_at(places, new, old, num, dom);
    (2..=9).map(at).find(|v| *v != Verdict::Implied).unwrap_or_else(|| at(20))
}

fn implies_at(
    places: u32,
    new: &[Expr],
    old: &[Expr],
    num: &dyn Fn(&Expr) -> Option<Num>,
    dom: &dyn Fn(&Expr) -> Option<Vec<String>>,
) -> Verdict {
    let mut cv = Conv {
        num,
        dom,
        places,
        world: World::new(0),
        nonneg: BTreeSet::new(),
    };
    let (Some(a), Some(b)) = (cv.all(new, true), cv.all(old, false)) else {
        return Verdict::Unknown;
    };
    let Some(conjs) = and(a, b) else {
        return Verdict::Unknown;
    };
    let mut old_keys = BTreeSet::new();
    for e in old {
        opaque_keys(e, &mut old_keys);
    }
    let mut shared: Option<String> = None;
    let mut unknown = false;
    for c in &conjs {
        match solve_conj(&cv.world, c, &cv.nonneg) {
            Conj::Unsat => {}
            Conj::Unknown => unknown = true,
            Conj::Sat(s) => {
                let opaque: Vec<&F> = c.iter().filter(|l| matches!(l, F::Opaque(..))).collect();
                if opaque.is_empty() {
                    return Verdict::Counter(s);
                }
                // Zdanie, które stoi w obu warunkach i jest tu prawdziwe, nie tworzy kontrprzykładu:
                // Nip z len(value) == 11 zamiast 10 przepuszcza 11 cyfr niezależnie od sumy kontrolnej.
                let only_shared = opaque.iter().all(|l| matches!(l, F::Opaque(k, true) if old_keys.contains(k)));
                let has_values = c.iter().any(|l| !matches!(l, F::Opaque(..)));
                // Zdanie `round(value, 2) == value` wyklucza ułamki grosza, a solver tego nie wie.
                if only_shared && has_values && places == 2 {
                    shared.get_or_insert(s);
                } else {
                    unknown = true;
                }
            }
        }
    }
    match shared {
        Some(s) => Verdict::Counter(s),
        None if unknown => Verdict::Unknown,
        None => Verdict::Implied,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_file;

    // Warunki z typu `type T = Int(...)` w małym pliku.
    fn cond(src: &str) -> Vec<Expr> {
        let f = parse_file(&format!("type T = {}\n", src), "t.sowa", "t", false).unwrap();
        let Item::Type(t) = &f.items[0] else { panic!() };
        let TypeBody::Rhs(ts) = &t.body else { panic!() };
        let TypeExpr::Name { cond, .. } = &ts[0] else { panic!() };
        cond.iter().map(|c| c.expr.clone()).collect()
    }

    fn int(e: &Expr) -> Option<Num> {
        match &e.kind {
            ExprKind::Field { name, .. } if name == "status" => None,
            _ => Some(Num::Int),
        }
    }

    fn money(_: &Expr) -> Option<Num> {
        Some(Num::Money)
    }

    fn none(_: &Expr) -> Option<Vec<String>> {
        None
    }

    fn status(e: &Expr) -> Option<Vec<String>> {
        matches!(&e.kind, ExprKind::Field { name, .. } if name == "status").then(|| vec!["Issued".into(), "Paid".into()])
    }

    fn v(new: &str, old: &str) -> Verdict {
        implies(&cond(new), &cond(old), &int, &none)
    }

    #[test]
    fn looser_bound() {
        assert_eq!(v("Int(value >= 0 && value <= 1000)", "Int(value >= 0 && value <= 100)"), Verdict::Counter("101".into()));
        assert_eq!(v("Int(value >= 0)", "Int(value > 0)"), Verdict::Counter("0".into()));
        assert_eq!(v("Int", "Int(value >= 0)"), Verdict::Counter("-1".into()));
    }

    #[test]
    fn stricter_or_same() {
        assert_eq!(v("Int(value >= 0 && value <= 50)", "Int(value >= 0 && value <= 100)"), Verdict::Implied);
        assert_eq!(v("Int(value > 0)", "Int(value >= 1)"), Verdict::Implied);
        assert_eq!(v("Int(0 <= value && 100 >= value)", "Int(value >= 0 && value <= 100)"), Verdict::Implied);
        assert_eq!(v("Int(value >= 0)", "Int(value >= 0 || value == -5)"), Verdict::Implied);
    }

    #[test]
    fn len_and_opaque() {
        assert_eq!(v("String(len(value) <= 30)", "String(len(value) <= 20)"), Verdict::Counter("len(value) = 21".into()));
        assert_eq!(v("String", "String(len(value) > 0)"), Verdict::Counter("len(value) = 0".into()));
        assert_eq!(
            v("String(len(value) == 11 && only_digits(value))", "String(len(value) == 10 && only_digits(value))"),
            Verdict::Counter("len(value) = 11".into())
        );
        assert_eq!(v("String(valid_email(value))", "String(len(value) > 0)"), Verdict::Unknown);
        assert_eq!(v("String(valid_email(value) && len(value) > 0)", "String(valid_email(value))"), Verdict::Implied);
        assert_eq!(v("Int(value * value < 10)", "Int(value < 4)"), Verdict::Unknown);
    }

    #[test]
    fn variants_and_fields() {
        assert_eq!(v("Invoice(value.status == Paid)", "Invoice(value.status == Issued)"), Verdict::Counter("value.status = Paid".into()));
        assert_eq!(v("Invoice(value.status == Issued)", "Invoice(value.status == Issued)"), Verdict::Implied);
        assert_eq!(v("Invoice", "Invoice(value.status == Issued)"), Verdict::Counter("value.status != Issued".into()));
        // Przy dziedzinie Issued | Paid `!= Issued` to to samo co `== Paid`.
        let w = |n: &str, o: &str| implies(&cond(n), &cond(o), &int, &status);
        assert_eq!(w("Invoice(value.status != Issued)", "Invoice(value.status == Paid)"), Verdict::Implied);
        assert_eq!(w("Invoice", "Invoice(value.status == Issued)"), Verdict::Counter("value.status = Paid".into()));
    }

    #[test]
    fn money_in_grosze() {
        let r = implies(&cond("Money(value >= 0)"), &cond("Money(value > 0)"), &money, &none);
        assert_eq!(r, Verdict::Counter("0".into()));
        let r = implies(&cond("Money(value > 0.5)"), &cond("Money(value > 1)"), &money, &none);
        assert_eq!(r, Verdict::Counter("0.51".into()));
        let r = implies(&cond("Totals(value.gross == value.net + value.vat)"), &cond("Totals(value.gross >= value.net)"), &money, &none);
        assert_eq!(r, Verdict::Counter("value.gross = 0, value.net = 0.01, value.vat = -0.01".into()));
    }

    // Money ma 20 miejsc po przecinku, więc różnica mniejsza niż grosz też jest osłabieniem.
    #[test]
    fn money_below_grosz() {
        let w = |n: &str, o: &str| implies(&cond(n), &cond(o), &money, &none);
        assert_eq!(w("Money(value > 0)", "Money(value >= 0.01)"), Verdict::Counter("0.001".into()));
        assert_eq!(w("Money(value < 100.01)", "Money(value <= 100)"), Verdict::Counter("100.001".into()));
        assert_eq!(w("Money(value > -1)", "Money(value >= -0.99)"), Verdict::Counter("-0.991".into()));
        assert_eq!(w("Money(value <= 4.2346)", "Money(value <= 4.2345)"), Verdict::Counter("4.2346".into()));
        assert_eq!(w("Money(value > 0)", "Money(value >= 0.0000000001)"), Verdict::Unknown);
        assert_eq!(w("Money(value >= 0.01)", "Money(value > 0)"), Verdict::Implied);
        assert_eq!(w("Money(value >= 1.0)", "Money(value >= 1)"), Verdict::Implied);
        assert_eq!(w("Totals(value.net + value.vat == value.gross)", "Totals(value.gross == value.net + value.vat)"), Verdict::Implied);
        // Tu ułamków grosza nie ma, ale solver nie rozumie round, więc niczego nie zmyśla.
        let cents = |c: &str| format!("Money(round(value, 2) == value && {})", c);
        assert_eq!(w(&cents("value > 0"), &cents("value >= 0.01")), Verdict::Unknown);
        assert_eq!(w(&cents("value >= 0.01"), &cents("value > 0")), Verdict::Implied);
        assert_eq!(w(&cents("value >= 0"), &cents("value > 0")), Verdict::Counter("0".into()));
    }

    fn value(e: &Expr, at: &[(&str, Rat)]) -> Rat {
        match &e.kind {
            ExprKind::Int(n) => Rat::int(*n as i128),
            ExprKind::Dec(s) => Rat::dec(s).unwrap(),
            ExprKind::Neg(x) => value(x, at).neg(),
            ExprKind::Ident(x) => at.iter().find(|(k, _)| k == x).unwrap().1,
            ExprKind::Bin { op, l, r } => {
                let (l, r) = (value(l, at), value(r, at));
                match *op {
                    "+" => l.add(r).unwrap(),
                    "-" => l.add(r.neg()).unwrap(),
                    _ => l.mul(r).unwrap(),
                }
            }
            _ => panic!("{}", e),
        }
    }

    fn holds(e: &Expr, at: &[(&str, Rat)]) -> bool {
        let ExprKind::Bin { op, l, r } = &e.kind else { panic!("{}", e) };
        if *op == "&&" || *op == "||" {
            return if *op == "&&" { holds(l, at) && holds(r, at) } else { holds(l, at) || holds(r, at) };
        }
        let sign = value(l, at).add(value(r, at).neg()).unwrap().0.signum();
        match *op {
            "<" => sign < 0,
            "<=" => sign <= 0,
            ">" => sign > 0,
            ">=" => sign >= 0,
            "==" => sign == 0,
            _ => sign != 0,
        }
    }

    // Losowe warunki na kwotę value i liczbę całkowitą n. Gdy solver mówi „wynika”, żadna z próbnych wartości nie może
    // temu przeczyć, a jego kontrprzykład ma spełniać nowy warunek i nie spełniać starego.
    #[test]
    fn random_conditions() {
        let mut seed = 4242u64;
        let mut rnd = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        const NUMS: [&str; 11] = ["0", "0.01", "0.005", "0.0001", "1", "0.99", "1.01", "2.5", "3", "100", "99.99"];
        let num = |e: &Expr| Some(if e.to_string() == "value" { Num::Money } else { Num::Int });
        let dec = |s: &str| match s.strip_prefix('-') {
            Some(x) => Rat::dec(x).unwrap().neg(),
            None => Rat::dec(s).unwrap(),
        };
        let mut seen = [0; 3];
        for _ in 0..4000 {
            let mut side = || match rnd(6) {
                0..=2 => NUMS[rnd(11)].to_string(),
                3 => format!("{} * value + n", 1 + rnd(3)),
                4 => "value - 2 * n".into(),
                _ => "n + 0.5".into(),
            };
            let mut atom = || format!("value {} {}", ["<", "<=", ">", ">=", "==", "!="][side().len() % 6], side());
            let mut whole = || format!("Money({} && ({} || {}))", atom(), atom(), atom());
            let (new, old) = (cond(&whole()), cond(&whole()));
            let odd = |at: &[(&str, Rat)]| holds(&new[0], at) && !holds(&old[0], at);
            let verdict = implies(&new, &old, &num, &none);
            match &verdict {
                Verdict::Unknown => seen[0] += 1,
                Verdict::Implied => {
                    seen[1] += 1;
                    for x in NUMS {
                        for d in ["0", "0.01", "0.001", "0.00001", "-0.01", "-0.001", "-0.00001", "-200"] {
                            for n in -3..=3 {
                                let at = [("value", dec(x).add(dec(d)).unwrap()), ("n", Rat::int(n))];
                                assert!(!odd(&at), "{} nie wynika z {}, bo {:?}", old[0], new[0], at);
                            }
                        }
                    }
                }
                Verdict::Counter(s) => {
                    seen[2] += 1;
                    let mut at = [("value", Rat::ZERO), ("n", Rat::ZERO)];
                    for part in s.split(", ") {
                        let (k, v) = part.split_once(" = ").unwrap_or(("value", part));
                        at[(k == "n") as usize].1 = dec(v);
                    }
                    assert!(odd(&at), "{} nie obala: {} → {}", s, old[0], new[0]);
                }
            }
        }
        assert!(seen[0] < 40 && seen[1] > 400, "{:?}", seen);
    }
}
