// Losowe programy i twierdzenia: co przeszło dowód, nie może być fałszywe dla losowych danych.
// Więcej programów: SOWA_ZIARNA=1000..2000 cargo test --release losowe_twierdzenia
use crate::ast::Diag;
use crate::runtime::Rng;
use crate::{cases, check, codegen, env, project, prove, vm};
use std::fmt;

#[derive(Clone, Copy, PartialEq, Debug)]
enum T {
    Int,
    Money,
    Bool,
    Ints,
    Moneys,
    Recs,
    Rec,
    Kind,
    Opt,
    // Int albo Money
    Mix,
    Str,
    Map,
    // rekord, którego pola zależą od siebie
    Tot,
    Float,
    // Float | NoValue
    MaybeF,
    // lista list
    Lists,
    // rekord w rekordzie
    Box,
    // Int | NoKey | NotANumber
    Res,
    // jedna z dwóch list kwot
    Both,
}

#[derive(Clone)]
enum E {
    // liczba albo jej nazwa
    A(String),
    // coś, co nie jest liczbą
    O(String),
    B(&'static str, Box<E>, Box<E>),
    F(String, Vec<E>),
    // lista.map(x => wyrażenie): lista, metoda, nazwa, treść
    M(Box<E>, &'static str, String, Box<E>),
}
use E::*;

impl fmt::Display for E {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            A(s) | O(s) => write!(f, "{}", s),
            B(op, a, b) => write!(f, "({} {} {})", a, op, b),
            F(n, xs) => {
                write!(f, "{}(", n)?;
                for (i, x) in xs.iter().enumerate() {
                    write!(f, "{}{}", if i > 0 { ", " } else { "" }, x)?;
                }
                write!(f, ")")
            }
            M(xs, m, v, e) if *m == "sort_by" => write!(f, "sort_by({}, {} => {})", xs, v, e),
            M(xs, m, v, e) => write!(f, "{}.{}({} => {})", xs, m, v, e),
        }
    }
}

fn a(s: impl ToString) -> E {
    A(s.to_string())
}

fn o(s: impl ToString) -> E {
    O(s.to_string())
}

fn b(op: &'static str, x: E, y: E) -> E {
    B(op, Box::new(x), Box::new(y))
}

fn f(n: &str, xs: Vec<E>) -> E {
    F(n.into(), xs)
}

type Scope = Vec<(String, T)>;

const TYPES: &str = "type Percent = Int(value >= 0 && value <= 100)
type Kind = Low | High | Part(n: Int(value > 0), m: Money(value >= 0))
type Rec
  a: Int(value >= 0)
  b: Money
  c: Int(value >= -5 && value <= 5)
type Tot
  x: Int
  y: Int(value >= 0)
  sum: Int
type Good = Tot(value.sum == value.x + value.y)
type Box
  r: Rec
  o: Int | NoValue
  xs: List<Int>
type Both = List<Money(round(value, 0) == value && value > 100)> | List<Money>

fn main()
";

const JSON: &str = r#""{\"a\": 5, \"b\": 1.5, \"c\": 0}""#;

const PARAMS: [(T, &str); 37] = [
    (T::Int, "Int"),
    (T::Int, "Int(value >= 0)"),
    (T::Int, "Int(value > 0)"),
    (T::Int, "Int(value != 0)"),
    (T::Int, "Int(value >= -3 && value <= 3)"),
    (T::Int, "Int(value == 7 || value == 10)"),
    (T::Int, "Percent"),
    (T::Money, "Money"),
    (T::Money, "Money(value >= 0)"),
    (T::Money, "Money(value > 0)"),
    (T::Money, "Money(value <= 0)"),
    (T::Money, "Money(value >= 0 && value <= 1)"),
    (T::Money, "Money(round(value, 2) == value)"),
    (T::Money, "Money(round(value, 1) == value && value >= 0)"),
    (T::Bool, "Bool"),
    (T::Ints, "List<Int>"),
    (T::Ints, "List<Int(value > 0)>(len(value) > 0)"),
    (T::Moneys, "List<Money(value >= 0)>"),
    (T::Recs, "List<Rec>"),
    (T::Rec, "Rec"),
    (T::Kind, "Kind"),
    (T::Opt, "Int | NoValue"),
    (T::Mix, "Int(value > 0) | Money(value <= 1)"),
    (T::Mix, "Int | Money"),
    (T::Str, "String"),
    (T::Str, "String(len(value) > 0)"),
    (T::Map, "Map<String, Int>"),
    (T::Tot, "Good"),
    (T::Tot, "Tot"),
    (T::Float, "Float"),
    (T::Float, "Float(value >= 0.5)"),
    (T::MaybeF, "Float | NoValue"),
    (T::Lists, "List<List<Int>>"),
    (T::Lists, "List<List<Int(value > 0)>>"),
    (T::Box, "Box"),
    (T::Res, "Int | NoKey | NotANumber"),
    (T::Both, "Both"),
];

struct Fun {
    name: String,
    params: Vec<(String, T, String)>,
    ret: T,
    // z pętlą i warunkiem wyniku: tego, czy warunek zachodzi, nie widać z zewnątrz
    hidden: bool,
}

struct Gen {
    g: Rng,
    fns: Vec<Fun>,
    next: usize,
    // tylko działania, które się nie psują
    safe: bool,
}

impl Gen {
    fn n(&mut self, n: usize) -> usize {
        self.g.int(0, n as i64 - 1) as usize
    }
    fn p(&mut self, percent: usize) -> bool {
        self.n(100) < percent
    }
    fn name(&mut self, p: &str) -> String {
        self.next += 1;
        format!("{}{}", p, self.next)
    }
    fn var(&mut self, s: &Scope, t: T) -> Option<E> {
        let v: Vec<&String> = s.iter().filter(|x| x.1 == t).map(|x| &x.0).collect();
        let x = if v.is_empty() { return None } else { v[self.n(v.len())] };
        Some(if matches!(t, T::Int | T::Money | T::Float) { a(x) } else { o(x) })
    }
    fn int_lit(&mut self) -> E {
        if self.p(3) { a([1000000007i64, 9007199254740991][self.n(2)]) } else { a([0, 1, 2, 3, 7, 10, 100, 1000][self.n(8)]) }
    }
    fn money_lit(&mut self) -> E {
        // Samo 0.5 byłoby liczbą Float. Za długą kwotę program obcina, a za dużej nie ma wcale.
        let odd = ["0.000000000000000000019", "0.00000000000000000001", "1700000000000000000.5", "99999999999999999999999999.5"];
        let x = if !self.safe && self.p(4) { odd[self.n(4)] } else { ["0.01", "0.5", "0.1", "2.5", "100.00", "0.005", "0.33", "1.0"][self.n(8)] };
        a(format!("({} as Money)", x))
    }

    // Wywołanie wcześniejszej funkcji o wyniku t.
    fn call(&mut self, s: &Scope, t: T, d: usize) -> Option<E> {
        let v: Vec<usize> = (0..self.fns.len()).filter(|&i| self.fns[i].ret == t && !self.fns[i].hidden).collect();
        if v.is_empty() || self.safe {
            return None;
        }
        let i = v[self.n(v.len())];
        self.call_to(i, s, d)
    }
    fn call_to(&mut self, i: usize, s: &Scope, d: usize) -> Option<E> {
        let ts: Vec<T> = self.fns[i].params.iter().map(|p| p.1).collect();
        let mut xs: Vec<E> = ts.into_iter().map(|t| self.expr(s, t, d)).collect();
        if self.p(15) {
            xs = self.fns[i].params.iter().zip(xs).map(|(p, x)| o(format!("{}: {}", p.0, x))).rev().collect();
        }
        Some(F(self.fns[i].name.clone(), xs))
    }

    fn expr(&mut self, s: &Scope, t: T, d: usize) -> E {
        if self.p(if d == 0 { 85 } else { 30 }) && let Some(x) = self.var(s, t) {
            return x;
        }
        if d > 0 && self.p(15) && let Some(x) = self.call(s, t, d - 1) {
            return x;
        }
        match t {
            T::Int => self.int(s, d),
            T::Money => self.money(s, d),
            T::Both => self.expr(s, T::Moneys, d),
            T::Bool => self.bool(s, d),
            T::Ints | T::Moneys | T::Recs | T::Lists => self.list(s, t, d),
            T::Float => self.float(s, d),
            T::MaybeF if self.p(25) => o("NoValue"),
            T::MaybeF => self.expr(s, T::Float, d.saturating_sub(1)),
            T::Box => {
                let d = d.saturating_sub(1);
                let (r, x, xs) = (self.expr(s, T::Rec, d), self.expr(s, T::Opt, 0), self.expr(s, T::Ints, d));
                match (self.var(s, T::Box), self.n(4)) {
                    (Some(b), 0) => o(format!("({} with o: {})", b, x)),
                    (Some(b), 1) => o(format!("({} with r: {}, xs: {})", b, r, xs)),
                    _ => o(format!("Box(r: {}, o: {}, xs: {})", r, x, xs)),
                }
            }
            T::Res => match self.n(4) {
                0 => f("get", vec![self.expr(s, T::Map, d.saturating_sub(1)), self.expr(s, T::Str, 0)]),
                1 => f("parse_int", vec![self.expr(s, T::Str, d.saturating_sub(1))]),
                _ => self.expr(s, T::Int, d.saturating_sub(1)),
            },
            T::Rec => self.rec(s, d),
            T::Mix => {
                let t = [T::Int, T::Money][self.n(2)];
                self.expr(s, t, d.saturating_sub(1))
            }
            T::Str => self.text(s, d),
            T::Map => {
                if d == 0 || self.p(20) {
                    return o("empty_map()");
                }
                let (m, k) = (self.expr(s, T::Map, d - 1), self.expr(s, T::Str, 0));
                if self.p(70) { f("put", vec![m, k, self.expr(s, T::Int, d - 1)]) } else { f("drop_key", vec![m, k]) }
            }
            T::Tot if self.safe => o("Tot(x: 1, y: 2, sum: 3)"),
            T::Tot => {
                let d = d.saturating_sub(1);
                let (x, y) = (self.expr(s, T::Int, d), self.expr(s, T::Int, d));
                let sum = if self.p(80) { b("+", x.clone(), y.clone()) } else { self.expr(s, T::Int, d) };
                o(format!("Tot(x: {}, y: {}, sum: {})", x, y, sum))
            }
            T::Kind => match self.n(if self.safe { 2 } else { 3 }) {
                0 => o("Low"),
                1 => o("High"),
                _ => {
                    let (n, m) = (self.expr(s, T::Int, 0), self.expr(s, T::Money, 0));
                    o(format!("Part(n: {}, m: {})", n, m))
                }
            },
            T::Opt => {
                if self.p(25) {
                    o("NoValue")
                } else {
                    self.expr(s, T::Int, d.saturating_sub(1))
                }
            }
        }
    }

    // Zawsze liczba Float, bo Int z tego miejsca zostałby liczbą całkowitą.
    fn float(&mut self, s: &Scope, d: usize) -> E {
        if d == 0 {
            return a(["0.5", "2.0", "0.1", "3.0", "0.30000000000000004"][self.n(5)]);
        }
        let d = d - 1;
        let other = if self.p(30) { T::Int } else { T::Float };
        match self.n(9) {
            0 | 1 => b("+", self.expr(s, T::Float, d), self.expr(s, other, d)),
            2 => b("-", self.expr(s, T::Float, d), self.expr(s, other, d)),
            3 => b("*", self.expr(s, T::Float, d), self.expr(s, other, d)),
            4 => b("/", self.expr(s, T::Float, d), a(["2.0", "4", "0.1"][self.n(3)])),
            5 if self.p(50) => f("abs", vec![self.expr(s, T::Float, d)]),
            5 if self.p(50) => f(["min", "max"][self.n(2)], vec![self.expr(s, T::Float, d), self.expr(s, other, d)]),
            5 => f("round", vec![self.expr(s, T::Float, d), a(2)]),
            6 => {
                let t = [T::Int, T::Money][self.n(2)];
                f("to_float", vec![self.expr(s, t, d)])
            }
            _ => match self.var(s, T::MaybeF) {
                Some(x) => a(format!("({} as Float or {})", x, self.expr(s, other, 0))),
                None => self.expr(s, T::Float, 0),
            },
        }
    }

    fn rec(&mut self, s: &Scope, d: usize) -> E {
        if self.safe {
            return o("Rec(a: 1, b: 2, c: 0)");
        }
        if self.p(20) && let Some(b) = self.var(s, T::Box) {
            return o(format!("{}.r", b));
        }
        if self.p(10) {
            let text = if self.p(60) { o(JSON) } else { self.expr(s, T::Str, 0) };
            return o(format!("({} as Rec{} or Rec(a: 1, b: 2, c: 0))", text, if self.p(50) { self.limit(s, "value.a") } else { String::new() }));
        }
        let d = d.saturating_sub(1);
        if self.p(35) && let Some(r) = self.var(s, T::Rec) {
            let x = match self.n(3) {
                0 => format!("a: {}", self.expr(s, T::Int, d)),
                1 => format!("b: {}", self.expr(s, T::Money, d)),
                _ => format!("b: {}, c: {}", self.expr(s, T::Money, d), self.expr(s, T::Int, 0)),
            };
            return o(format!("({} with {})", r, x));
        }
        let (x, y, z) = (self.expr(s, T::Int, d), self.expr(s, T::Money, d), a(self.n(12) as i64 - 6));
        o(format!("Rec(a: {}, b: {}, c: {})", x, y, z))
    }

    fn list(&mut self, s: &Scope, t: T, d: usize) -> E {
        let of = match t {
            T::Ints => T::Int,
            T::Moneys => T::Money,
            T::Lists => T::Ints,
            _ => T::Rec,
        };
        if t == T::Ints && self.p(15) && let Some(b) = self.var(s, T::Box) {
            return o(format!("{}.xs", b));
        }
        if t == T::Ints && !self.safe && self.p(10) {
            let limit = self.limit(s, "value");
            return o(format!("(\"[5, -2]\" as List<Int{}> or [{}])", limit, self.expr(s, T::Int, 0)));
        }
        if d == 0 || self.p(25) {
            let n = self.n(3) + 1;
            let xs: Vec<String> = (0..n).map(|_| self.expr(s, of, 0).to_string()).collect();
            return o(format!("[{}]", xs.join(", ")));
        }
        let v = self.name("x");
        let mut inner = s.clone();
        match self.n(5) {
            0 | 1 => {
                let (from, item) = [(T::Ints, T::Int), (T::Moneys, T::Money), (T::Recs, T::Rec), (T::Lists, T::Ints)][self.n(4)];
                let xs = self.expr(s, from, d - 1);
                inner.push((v.clone(), item));
                M(Box::new(xs), "map", v, Box::new(self.expr(&inner, of, d - 1)))
            }
            2 => {
                let xs = self.expr(s, t, d - 1);
                inner.push((v.clone(), of));
                M(Box::new(xs), "filter", v, Box::new(self.bool(&inner, d - 1)))
            }
            3 => {
                let xs = self.expr(s, t, d - 1);
                inner.push((v.clone(), of));
                M(Box::new(xs), "sort_by", v, Box::new(self.expr(&inner, T::Int, d - 1)))
            }
            _ => match self.n(if self.safe { 4 } else { 5 }) {
                0 => f("distinct", vec![self.expr(s, t, d - 1)]),
                4 => f("replace_at", vec![self.expr(s, t, d - 1), self.expr(s, T::Int, 0), self.expr(s, of, 0)]),
                1 => o(format!("{}.reverse()", self.expr(s, t, d - 1))),
                _ => b("+", self.expr(s, t, d - 1), self.expr(s, t, d - 1)),
            },
        }
    }

    fn text(&mut self, s: &Scope, d: usize) -> E {
        if d == 0 {
            return o(["\"\"", "\"a\"", "\"-1\"", "\"Ab \""][self.n(4)]);
        }
        match self.n(5) {
            0 => f("to_string", vec![self.expr(s, T::Int, d - 1)]),
            1 | 2 => b("+", self.expr(s, T::Str, d - 1), self.expr(s, T::Str, d - 1)),
            3 => f(["lower", "trim"][self.n(2)], vec![self.expr(s, T::Str, d - 1)]),
            _ => {
                let (v, xs) = (self.name("x"), self.expr(s, T::Ints, d - 1));
                o(format!("join({}.map({} => to_string({})), \"\")", xs, v, v))
            }
        }
    }

    fn field(&mut self, s: &Scope, t: T, d: usize) -> E {
        if self.p(30) && let Some(b) = self.var(s, T::Box) {
            let int = [".r.a", ".r.c", ".o as Int or 0"][self.n(3)];
            return a(if t == T::Money { format!("{}.r.b", b) } else { format!("({}{})", b, int) });
        }
        if t == T::Int && self.p(40) && let Some(r) = self.var(s, T::Tot) {
            return a(format!("{}.{}", r, ["x", "y", "sum"][self.n(3)]));
        }
        let r = if d > 1 && self.p(30) { self.rec(s, d - 1) } else { self.var(s, T::Rec).unwrap_or(o("Rec(a: 1, b: 2, c: 0)")) };
        a(format!("{}.{}", r, if t == T::Money { "b" } else { ["a", "c"][self.n(2)] }))
    }

    fn int(&mut self, s: &Scope, d: usize) -> E {
        if d == 0 {
            return if self.p(25) { self.field(s, T::Int, 0) } else { self.int_lit() };
        }
        let d = d - 1;
        let kind = self.n(22);
        if self.safe && [6, 7, 8, 13].contains(&kind) {
            return b(["/", "%"][self.n(2)], self.expr(s, T::Int, d), a(3));
        }
        match kind {
            15 => f("len", vec![self.expr(s, T::Str, d)]),
            16 => f("len", vec![self.expr(s, T::Map, d)]),
            17 => a(format!("(get({}, {}) as Int or 0)", self.expr(s, T::Map, d), self.expr(s, T::Str, 0))),
            18 => a(format!("(parse_int({}) as Int or 0)", self.expr(s, T::Str, d))),
            19 => {
                let (v, xs) = (self.name("x"), self.expr(s, T::Ints, d));
                let mut inner = s.clone();
                inner.push((v.clone(), T::Int));
                let g = format!("group_by({}, {} => {})", xs, v, self.expr(&inner, T::Int, d));
                a(match self.n(3) {
                    0 => format!("len({})", g),
                    1 => format!("sum(keys({}))", g),
                    _ => format!("sum(values({}).map({}g => len({}g)))", g, v, v),
                })
            }
            20 => f("floor", vec![self.expr(s, T::Float, d)]),
            21 => match self.var(s, T::Res) {
                Some(x) => a(format!("({} as Int or {})", x, self.expr(s, T::Int, 0))),
                None if self.safe => self.int_lit(),
                None => f("at", vec![f("at", vec![self.expr(s, T::Lists, d), a(0)]), a(0)]),
            },
            0 | 1 => b("+", self.expr(s, T::Int, d), self.expr(s, T::Int, d)),
            2 | 3 => b("-", self.expr(s, T::Int, d), self.expr(s, T::Int, d)),
            4 | 5 => b("*", self.expr(s, T::Int, d), self.expr(s, T::Int, d)),
            6 => b("/", self.expr(s, T::Int, d), self.int_lit()),
            7 => b("%", self.expr(s, T::Int, d), self.int_lit()),
            8 => b(["/", "%"][self.n(2)], self.expr(s, T::Int, d), self.expr(s, T::Int, d)),
            9 => f("floor", vec![self.expr(s, T::Money, d)]),
            10 if self.p(50) => f(["min", "max"][self.n(2)], vec![self.expr(s, T::Int, d), self.expr(s, T::Int, d)]),
            10 => f("abs", vec![self.expr(s, T::Int, d)]),
            11 => f("len", vec![{
                let t = [T::Ints, T::Moneys, T::Recs][self.n(3)];
                self.expr(s, t, d)
            }]),
            12 => f("sum", vec![self.expr(s, T::Ints, d)]),
            13 => f("at", vec![self.expr(s, T::Ints, d), self.expr(s, T::Int, 0)]),
            _ => self.field(s, T::Int, d),
        }
    }

    fn money(&mut self, s: &Scope, d: usize) -> E {
        if d == 0 {
            return if self.p(25) { self.field(s, T::Money, 0) } else { self.money_lit() };
        }
        let d = d - 1;
        let other = if self.p(50) { T::Int } else { T::Money };
        let kind = self.n(15);
        if self.safe && [7, 8].contains(&kind) {
            return b("/", self.expr(s, T::Money, d), a(3));
        }
        match kind {
            0 | 1 => b("+", self.expr(s, T::Money, d), self.expr(s, other, d)),
            2 | 3 => b("-", self.expr(s, T::Money, d), self.expr(s, other, d)),
            4 => b("-", self.expr(s, T::Int, d), self.expr(s, T::Money, d)),
            5 | 6 => b("*", self.expr(s, T::Money, d), self.expr(s, other, d)),
            7 => b("/", self.expr(s, T::Money, d), self.int_lit()),
            8 => b("/", self.expr(s, T::Money, d), self.expr(s, other, d)),
            9 | 10 => f("round", vec![self.expr(s, T::Money, d), a(self.n(4))]),
            11 if self.p(50) => f(["min", "max"][self.n(2)], vec![self.expr(s, T::Money, d), self.expr(s, other, d)]),
            11 => f("abs", vec![self.expr(s, T::Money, d)]),
            12 => f("sum", vec![self.expr(s, T::Moneys, d)]),
            14 => {
                let t = [T::Int, T::Float][self.n(2)];
                f("to_money", vec![self.expr(s, t, d), a(self.n(4))])
            }
            _ => self.field(s, T::Money, d),
        }
    }

    // Warunek w typie, który czyta zmienną.
    fn limit(&mut self, s: &Scope, what: &str) -> String {
        let n = self.var(s, T::Int).unwrap_or_else(|| self.int_lit());
        format!("({} {} {})", what, ["<", ">=", "!="][self.n(3)], n)
    }

    fn cmp(&mut self, x: E, y: E) -> E {
        b(["==", "!=", "<", "<=", ">", ">="][self.n(6)], x, y)
    }

    // Długość listy i tego, co z niej powstało.
    fn sizes(&mut self, s: &Scope, d: usize) -> Option<E> {
        let (t, item) = [(T::Ints, T::Int), (T::Moneys, T::Money), (T::Recs, T::Rec)][self.n(3)];
        let xs = self.var(s, t)?;
        let v = self.name("x");
        let mut inner = s.clone();
        inner.push((v.clone(), item));
        let new = match self.n(7) {
            0 => format!("{}.map({} => {})", xs, v, self.expr(&inner, T::Int, d)),
            1 => format!("{}.filter({} => {})", xs, v, self.expr(&inner, T::Bool, d)),
            2 => format!("{}.reverse()", xs),
            3 => format!("sort_by({}, {} => {})", xs, v, self.expr(&inner, T::Int, d)),
            4 => format!("distinct({})", xs),
            5 => format!("group_by({}, {} => {})", xs, v, self.expr(&inner, T::Int, d)),
            _ => self.expr(s, t, d).to_string(),
        };
        Some(self.cmp(f("len", vec![a(new)]), f("len", vec![xs])))
    }

    fn bool(&mut self, s: &Scope, d: usize) -> E {
        let d = d.saturating_sub(1);
        match self.n(19) {
            18 => match self.sizes(s, d) {
                Some(e) => e,
                None => self.expr(s, T::Bool, 0),
            },
            17 => {
                let limit = self.limit(s, "value");
                let (x, ty) = match self.n(3) {
                    0 => (self.expr(s, T::Int, d), format!("Int{}", limit)),
                    1 => (self.expr(s, T::Ints, d), format!("List<Int{}>", limit)),
                    _ => (self.expr(s, T::Lists, 0), format!("List<List<Int{}>>", limit)),
                };
                o(format!("({} is {})", x, ty))
            }
            15 => {
                let (x, y) = (self.expr(s, T::Float, d), self.expr(s, T::Float, d));
                self.cmp(x, y)
            }
            16 => {
                let (t, n) = [(T::Res, "NoKey"), (T::Res, "Int"), (T::MaybeF, "Float"), (T::MaybeF, "Int")][self.n(4)];
                match self.var(s, t).or_else(|| if t == T::Res { self.call(s, t, d) } else { None }) {
                    Some(x) => o(format!("({} {} {})", x, ["is", "is not"][self.n(2)], n)),
                    None => self.expr(s, T::Bool, 0),
                }
            }
            14 => {
                let t = [T::Ints, T::Moneys, T::Recs][self.n(3)];
                b(["==", "!="][self.n(2)], self.expr(s, t, d), o("[]"))
            }
            12 => {
                let (x, y) = (self.expr(s, T::Str, d), self.expr(s, T::Str, 0));
                match self.n(4) {
                    0 => f("starts_with", vec![x, y]),
                    1 => f("contains", vec![x, y]),
                    2 => f("has_key", vec![self.expr(s, T::Map, d), y]),
                    _ => f("only_digits", vec![x]),
                }
            }
            13 => match self.var(s, T::Mix) {
                Some(x) => o(format!("({} {} {})", x, ["is", "is not"][self.n(2)], ["Int", "Money"][self.n(2)])),
                None => self.expr(s, T::Bool, 0),
            },
            0..=3 => {
                let (x, y) = (self.expr(s, T::Int, d), self.expr(s, T::Int, d));
                self.cmp(x, y)
            }
            4 | 5 => {
                let (x, y) = (self.expr(s, T::Money, d), self.expr(s, T::Money, d));
                self.cmp(x, y)
            }
            6 => {
                let x = [T::Int, T::Money][self.n(2)];
                let x = self.expr(s, x, d);
                self.cmp(x, a(0))
            }
            7 => b("&&", self.expr(s, T::Bool, d), self.expr(s, T::Bool, d)),
            8 => b("||", self.expr(s, T::Bool, d), self.expr(s, T::Bool, d)),
            9 => o(format!("(not {})", self.expr(s, T::Bool, d))),
            10 => {
                let ts = [T::Rec, T::Kind, T::Ints, T::Moneys, T::Opt, T::Bool, T::Mix, T::Str, T::Map, T::Tot, T::Lists, T::Box, T::MaybeF, T::Res, T::Both];
                let t = ts[self.n(15)];
                let (x, y) = (self.expr(s, t, d), self.expr(s, t, d));
                b(["==", "!="][self.n(2)], x, y)
            }
            _ => {
                let kind = self.var(s, T::Kind).map(|k| (k, ["Low", "High", "Part"][self.n(3)]));
                let opt = self.var(s, T::Opt).map(|k| (k, ["Int", "NoValue"][self.n(2)]));
                match kind.or(opt) {
                    Some((x, t)) => o(format!("({} {} {})", x, ["is", "is not"][self.n(2)], t)),
                    None => self.expr(s, T::Bool, 0),
                }
            }
        }
    }

    // Ciało funkcji: zawsze kończy się przez return.
    fn body(&mut self, out: &mut String, s: &Scope, ret: T, ind: usize, d: usize) {
        let mut s = s.clone();
        let pad = "  ".repeat(ind);
        for _ in 0..self.n(3) {
            let ts = [T::Int, T::Money, T::Bool, T::Rec, T::Ints, T::Moneys, T::Str, T::Map, T::Tot, T::Float, T::Lists, T::Box, T::Res];
            let t = ts[self.n(13)];
            match self.n(9) {
                // Ten sam typ dwa razy, a zmienna z jego warunku mogła się zmienić.
                8 => {
                    let (n, x, v, w) = (self.name("v"), self.name("v"), self.name("v"), self.name("v"));
                    let (e, to, ty) = match self.n(3) {
                        0 => (self.expr(&s, T::Ints, 1), T::Ints, format!("List<Int(value < {})>", n)),
                        1 => (self.expr(&s, T::Lists, 1), T::Lists, format!("List<List<Int(value < {})>>", n)),
                        _ => (o(JSON), T::Rec, format!("Rec(value.a < {})", n)),
                    };
                    let (y, z) = (self.expr(&s, T::Int, 0), self.expr(&s, ret, 0));
                    out.push_str(&format!("{}var {} = {}\n{}{} = {}\n", pad, n, y, pad, x, e));
                    out.push_str(&format!("{}{} = {} as {} or return {}\n", pad, v, x, ty, z));
                    s.push((v, to));
                    if self.p(70) {
                        out.push_str(&format!("{}{} = {}\n", pad, n, self.expr(&s, T::Int, 1)));
                    }
                    s.push((n, T::Int));
                    if self.p(30) || to == T::Rec {
                        out.push_str(&format!("{}{} = {} as {}\n", pad, w, x, ty));
                        s.push((w, to));
                    } else {
                        out.push_str(&format!("{}{} = {} is {}\n", pad, w, x, ty));
                        s.push((w, T::Bool));
                    }
                }
                // Lambda ze zmiennej.
                4 => {
                    let (g, x, v) = (self.name("g"), self.name("x"), self.name("v"));
                    let (from, item) = [(T::Ints, T::Int), (T::Moneys, T::Money), (T::Lists, T::Ints)][self.n(3)];
                    let map = self.p(70);
                    let to = if map { [(T::Ints, T::Int), (T::Moneys, T::Money)][self.n(2)] } else { (from, T::Bool) };
                    let mut inner = s.clone();
                    inner.push((x.clone(), item));
                    let (e, xs) = (self.expr(&inner, to.1, 1), self.expr(&s, from, 1));
                    out.push_str(&format!("{}{} = {} => {}\n", pad, g, x, e));
                    out.push_str(&format!("{}{} = {}.{}({})\n", pad, v, xs, if map { "map" } else { "filter" }, g));
                    s.push((v, to.0));
                }
                // Lambda z blokiem, czasem w lambdzie.
                5 => {
                    let (x, v) = (self.name("x"), self.name("v"));
                    let nested = self.p(40);
                    let (from, to) = if nested { (T::Lists, T::Lists) } else { (T::Ints, [T::Ints, T::Moneys][self.n(2)]) };
                    let item = if to == T::Moneys { T::Money } else { T::Int };
                    let xs = self.expr(&s, from, 1);
                    let mut inner = s.clone();
                    let start = if nested { format!("{}r => {}r.map({} =>", x, x, x) } else { format!("{} =>", x) };
                    inner.push((x, T::Int));
                    let (c, y, z) = (self.bool(&inner, 1), self.expr(&inner, item, 1), self.expr(&inner, item, 1));
                    out.push_str(&format!("{}{} = {}.map({}\n{}  if {}\n{}    return {}\n", pad, v, xs, start, pad, c, pad, y));
                    out.push_str(&format!("{}  return {}){}\n", pad, z, if nested { ")" } else { "" }));
                    s.push((v, to));
                }
                6 => {
                    let (v, e, w, x) = (self.name("v"), self.expr(&s, T::Int, 1), self.name("v"), self.expr(&s, T::Int, 1));
                    out.push_str(&format!("{}{} = {} as Percent or\n{}  {} = {}\n", pad, v, e, pad, w, x));
                    let mut inner = s.clone();
                    inner.push((w, T::Int));
                    // Blok bez return przerywa program.
                    if self.p(92) {
                        out.push_str(&format!("{}  return {}\n", pad, self.expr(&inner, ret, 1)));
                    }
                    s.push((v, T::Int));
                }
                7 if ret == T::Res => {
                    let (v, e) = (self.name("v"), self.expr(&s, T::Str, 0));
                    let e = match self.call(&s, T::Res, 0) {
                        Some(x) if self.p(50) => x,
                        _ if self.p(50) => f("get", vec![self.expr(&s, T::Map, 1), e]),
                        _ => f("parse_int", vec![e]),
                    };
                    out.push_str(&format!("{}{} = try {}\n", pad, v, e));
                    s.push((v, T::Int));
                }
                0 | 1 => {
                    let (v, e) = (self.name("v"), self.expr(&s, t, 2));
                    out.push_str(&format!("{}{} = {}\n", pad, v, e));
                    s.push((v, t));
                }
                2 => {
                    let t = [T::Int, T::Money][self.n(2)];
                    let (v, e, c) = (self.name("v"), self.expr(&s, t, 1), self.bool(&s, 1));
                    out.push_str(&format!("{}var {} = {}\n{}if {}\n", pad, v, e, pad, c));
                    s.push((v.clone(), t));
                    out.push_str(&format!("{}  {} = {}\n", pad, v, self.expr(&s, t, 1)));
                }
                _ => {
                    let (v, e) = (self.name("v"), self.expr(&s, T::Int, 1));
                    let or = if self.p(50) { format!("return {}", self.expr(&s, ret, 1)) } else { "0".into() };
                    out.push_str(&format!("{}{} = {} as Percent or {}\n", pad, v, e, or));
                    s.push((v, T::Int));
                }
            }
        }
        if d > 0 && self.p(35) {
            out.push_str(&format!("{}if {}\n", pad, self.bool(&s, 2)));
            self.body(out, &s, ret, ind + 1, d - 1);
        }
        if d > 0 && self.p(35) && let Some(k) = self.var(&s, T::Kind) {
            out.push_str(&format!("{}match {}\n{}  Low =>\n", pad, k, pad));
            self.body(out, &s, ret, ind + 2, d - 1);
            out.push_str(&format!("{}  High => return {}\n", pad, self.expr(&s, ret, 1)));
            let v = self.name("p");
            out.push_str(&format!("{}  Part {} =>\n", pad, v));
            let (n, m) = (self.name("v"), self.name("v"));
            out.push_str(&format!("{}    {} = {}.n\n{}    {} = {}.m\n", pad, n, v, pad, m, v));
            s.extend([(n, T::Int), (m, T::Money)]);
            return self.body(out, &s, ret, ind + 2, d - 1);
        }
        if d > 0 && self.p(35) && let Some(o) = self.var(&s, T::Opt) {
            out.push_str(&format!("{}match {}\n{}  NoValue => return {}\n", pad, o, pad, self.expr(&s, ret, 1)));
            let v = self.name("v");
            if self.p(30) {
                self.money_arm(out, &s, ret, pad.len() + 2);
            }
            out.push_str(&format!("{}  Int {} =>\n", pad, v));
            s.push((v, T::Int));
            return self.body(out, &s, ret, ind + 2, d - 1);
        }
        if d > 0 && self.p(35) && let Some(x) = self.var(&s, T::Res) {
            let (y, z) = (self.expr(&s, ret, 1), self.expr(&s, ret, 1));
            out.push_str(&format!("{}match {}\n{}  NoKey => return {}\n{}  NotANumber => return {}\n", pad, x, pad, y, pad, z));
            let v = self.name("v");
            out.push_str(&format!("{}  Int {} =>\n", pad, v));
            s.push((v, T::Int));
            return self.body(out, &s, ret, ind + 2, d - 1);
        }
        if d > 0 && self.p(35) && let Some(x) = self.var(&s, T::MaybeF) {
            let v = self.name("v");
            out.push_str(&format!("{}match {}\n{}  NoValue => return {}\n{}  Float {} =>\n", pad, x, pad, self.expr(&s, ret, 1), pad, v));
            s.push((v, T::Float));
            return self.body(out, &s, ret, ind + 2, d - 1);
        }
        // Przejście po liście w przejściu po tej samej liście.
        if ret == T::Int && self.p(15) && let Some(xs) = self.var(&s, T::Ints) {
            let (l, x, y, z) = (self.name("v"), self.name("x"), self.name("x"), self.name("x"));
            let op = ["==", "!=", "<", ">="][self.n(4)];
            out.push_str(&format!("{}{} = {}.filter({} => {} != 7)\n", pad, l, xs, z, z));
            out.push_str(&format!("{}return sum({}.map({} => sum({}.filter({} => {} {} {}))))\n", pad, l, x, l, y, y, op, x));
            return;
        }
        if d > 0 && self.p(35) && let Some(x) = self.var(&s, T::Mix) {
            let (v, w) = (self.name("v"), self.name("v"));
            out.push_str(&format!("{}match {}\n", pad, x));
            if self.p(40) {
                self.money_arm(out, &s, ret, pad.len() + 2);
            }
            out.push_str(&format!("{}  Int {} =>\n", pad, v));
            let mut inner = s.clone();
            inner.push((v, T::Int));
            self.body(out, &inner, ret, ind + 2, d - 1);
            out.push_str(&format!("{}  Money {} =>\n", pad, w));
            s.push((w, T::Money));
            return self.body(out, &s, ret, ind + 2, d - 1);
        }
        if d > 0 && self.p(35) && let Some(xs) = self.var(&s, T::Ints) {
            let (v, w) = (self.name("v"), self.name("v"));
            out.push_str(&format!("{}match {}\n{}  [] => return {}\n", pad, xs, pad, self.expr(&s, ret, 1)));
            let mut inner = s.clone();
            inner.extend([(v.clone(), T::Int), (w.clone(), T::Int)]);
            out.push_str(&format!("{}  [{}, {}] =>\n", pad, v, w));
            self.body(out, &inner, ret, ind + 2, d - 1);
            out.push_str(&format!("{}  _ =>\n", pad));
            return self.body(out, &s, ret, ind + 2, d - 1);
        }
        out.push_str(&format!("{}return {}\n", pad, self.expr(&s, ret, 2)));
    }

    // Do kwoty pasuje też liczba całkowita, więc ta gałąź stoi przed gałęzią Int.
    fn money_arm(&mut self, out: &mut String, s: &Scope, ret: T, pad: usize) {
        let (v, mut s) = (self.name("v"), s.clone());
        s.extend([(v.clone(), T::Money), (v.clone(), T::Mix)]);
        let (c, x, y) = (self.bool(&s, 1), self.expr(&s, ret, 1), self.expr(&s, ret, 1));
        let pad = " ".repeat(pad);
        out.push_str(&format!("{}Money {} =>\n{}  if {} is Int || {}\n{}    return {}\n{}  return {}\n", pad, v, pad, v, c, pad, x, pad, y));
    }

    // Pętla albo rekurencja, czyli funkcja, której dowód nie rozwija.
    fn closed(&mut self, out: &mut String, s: &Scope, name: &str, ret: T, free: Option<String>) {
        if let Some(n) = free && self.p(40) {
            out.push_str(&format!("  if {} > 5 || {} < 0\n    return {}\n", n, n, self.expr(s, ret, 1)));
            let args: Vec<String> = s.iter().map(|x| if x.0 == n { format!("{} - 1", n) } else { x.0.clone() }).collect();
            out.push_str(&format!("  return {}({})\n", name, args.join(", ")));
            return;
        }
        let mut s = s.clone();
        let (v, x, e, xs) = (self.name("v"), self.name("x"), self.expr(&s, ret, 1), self.expr(&s, T::Ints, 1));
        out.push_str(&format!("  var {} = {}\n  for {} in {}\n", v, e, x, xs));
        s.extend([(v.clone(), ret), (x, T::Int)]);
        out.push_str(&format!("    {} = {}\n  return {}\n", v, self.expr(&s, ret, 1), v));
    }

    // Pętla w funkcji z warunkiem wyniku, a po niej zwykły kod.
    fn looped(&mut self, out: &mut String, s: &Scope, ret: T) {
        let mut s = s.clone();
        for _ in 0..self.n(2) + 1 {
            let t = [T::Int, T::Money, T::Ints][self.n(3)];
            let (v, x, e, xs) = (self.name("v"), self.name("x"), self.expr(&s, t, 1), self.expr(&s, T::Ints, 1));
            out.push_str(&format!("  var {} = {}\n", v, e));
            s.push((v.clone(), t));
            let mut inner = s.clone();
            if self.p(70) {
                out.push_str(&format!("  for {} in {}\n", x, xs));
                inner.push((x, T::Int));
            } else {
                out.push_str(&format!("  var {} = 0\n  while {} < {}\n    {} = {} + 1\n", x, x, self.n(4), x, x));
                s.push((x, T::Int));
                inner.clone_from(&s);
            }
            let step = format!("{} = {}\n", v, self.expr(&inner, t, 1));
            match self.n(3) {
                0 => out.push_str(&format!("    {}", step)),
                1 => out.push_str(&format!("    if {}\n      {}", self.bool(&inner, 1), step)),
                _ => out.push_str(&format!("    if {}\n      return {}\n    {}", self.bool(&inner, 1), self.expr(&inner, ret, 1), step)),
            }
        }
        self.body(out, &s, ret, 1, 1);
    }

    // To samo wyrażenie zapisane inaczej: równe w zwykłej arytmetyce, ale niekoniecznie po obcinaniu.
    fn rewrite(&mut self, e: &E) -> E {
        let deep = |g: &mut Gen, x: &E| Box::new(if g.p(60) { g.rewrite(x) } else { x.clone() });
        let c = |x: &E| x.clone();
        match e {
            O(_) => c(e),
            A(_) => match self.n(5) {
                0 => b("+", c(e), a(0)),
                1 => b("*", a(1), c(e)),
                2 => b("/", b("*", c(e), a(3)), a(3)),
                3 => b("*", b("/", c(e), a(2)), a(2)),
                _ => c(e),
            },
            B(op, x, y) => match (*op, &**x, &**y, self.n(3)) {
                ("+" | "*", _, _, 0) if !matches!(**x, M(..)) => b(op, c(y), c(x)),
                ("+", B("+", p, q), z, _) | ("+", B("-", p, q), z, 1) => match &**x {
                    B("+", ..) => b("+", c(p), b("+", c(q), c(z))),
                    _ => b("-", b("+", c(p), c(z)), c(q)),
                },
                ("*", B("*", p, q), z, _) => b("*", c(p), b("*", c(q), c(z))),
                ("*", z, B(o @ ("+" | "-"), p, q), _) => b(o, b("*", c(z), c(p)), b("*", c(z), c(q))),
                ("*", B(o @ ("+" | "-"), p, q), z, _) => b(o, b("*", c(p), c(z)), b("*", c(q), c(z))),
                ("*", B("/", p, q), z, _) => b("/", b("*", c(p), c(z)), c(q)),
                ("*", z, B("/", p, q), _) => b("/", b("*", c(z), c(p)), c(q)),
                ("/", B("*", p, q), z, 0) => b("*", b("/", c(p), c(z)), c(q)),
                ("/", B("*", p, q), z, _) => b("*", c(p), b("/", c(q), c(z))),
                ("/", B(o @ ("+" | "-"), p, q), z, _) => b(o, b("/", c(p), c(z)), b("/", c(q), c(z))),
                ("/", B("/", p, q), z, _) => b("/", c(p), b("*", c(q), c(z))),
                ("-", _, _, 0) => b("-", a(0), b("-", c(y), c(x))),
                ("%", _, _, 0) => b("-", c(x), b("*", b("/", c(x), c(y)), c(y))),
                (_, _, _, 1) => B(op, deep(self, x), y.clone()),
                _ => B(op, x.clone(), deep(self, y)),
            },
            F(n, xs) => match (n.as_str(), &xs[..]) {
                ("round", [B(o @ ("+" | "-"), p, q), k]) if self.p(50) => {
                    b(o, f("round", vec![c(p), c(k)]), f("round", vec![c(q), c(k)]))
                }
                ("round", [x, k]) if self.p(30) => f("round", vec![f("round", vec![c(x), a(3)]), c(k)]),
                ("round", [x, _]) if self.p(30) => c(x),
                ("floor", [B("+", p, q)]) => b("+", f("floor", vec![c(p)]), f("floor", vec![c(q)])),
                ("abs", [x]) if self.p(50) => f("abs", vec![b("-", a(0), c(x))]),
                ("min" | "max", [x, y]) if self.p(50) => F(n.clone(), vec![c(y), c(x)]),
                ("min", [x, y]) if self.p(50) => b("-", b("+", c(x), c(y)), f("max", vec![c(x), c(y)])),
                ("sum", [M(l, "map", v, e)]) => match &**e {
                    B(o @ ("+" | "-"), p, q) => {
                        let part = |x: &E| f("sum", vec![M(l.clone(), "map", v.clone(), Box::new(x.clone()))]);
                        b(o, part(p), part(q))
                    }
                    _ => f("sum", vec![M(l.clone(), "map", v.clone(), deep(self, e))]),
                },
                ("sum" | "len", [M(l, "sort_by", ..)]) => F(n.clone(), vec![c(l)]),
                ("distinct" | "lower" | "trim", [x]) if self.p(30) => c(x),
                ("len", [M(l, "map", ..)]) => f("len", vec![c(l)]),
                ("sum" | "len", [B("+", p, q)]) => b("+", F(n.clone(), vec![c(p)]), F(n.clone(), vec![c(q)])),
                _ if xs.is_empty() => c(e),
                _ => {
                    let i = self.n(xs.len());
                    let mut ys = xs.clone();
                    ys[i] = self.rewrite(&xs[i]);
                    F(n.clone(), ys)
                }
            },
            M(l, _, _, _) if self.p(12) => c(l),
            M(l, m, v, x) => match (&**l, *m) {
                (B("+", p, q), _) if self.p(60) => b("+", M(p.clone(), m, v.clone(), x.clone()), M(q.clone(), m, v.clone(), x.clone())),
                (M(k, "filter", w, y), "filter") if self.p(60) => {
                    M(Box::new(M(k.clone(), "filter", v.clone(), x.clone())), "filter", w.clone(), y.clone())
                }
                _ => {
                if self.p(50) {
                    M(l.clone(), m, v.clone(), deep(self, x))
                } else {
                    M(deep(self, l), m, v.clone(), x.clone())
                }
                }
            },
        }
    }

    // Suma pustej listy kwot jest typu Int, więc dzieli się bez reszty.
    fn trap(&mut self, s: &Scope, own: &E, ret: T) -> Option<E> {
        if ret == T::Int && self.p(50) {
            return Some(self.cmp(own.clone(), a(0)));
        }
        // len zamiast literałów, bo literał w działaniu z kwotą sam jest kwotą.
        let two = a("len([0, 0])");
        let half = b("/", b("+", f("sum", vec![self.var(s, T::Moneys)?]), a("len([0])")), two.clone());
        Some(match self.n(3) {
            0 => b("==", b("*", half.clone(), two), b("+", half.clone(), half)),
            1 => b("!=", half, a(0)),
            _ => b(">", half, a(0)),
        })
    }

    fn claim(&mut self, i: usize, s: &Scope) -> E {
        let own = F(self.fns[i].name.clone(), self.fns[i].params.iter().map(|p| a(&p.0)).collect());
        let ret = self.fns[i].ret;
        let num = [T::Int, T::Money][self.n(2)];
        let trap = match self.n(20) {
            0 | 1 => self.trap(s, &own, ret),
            2 | 3 => self.sizes(s, 1),
            _ => None,
        };
        let base = match self.n(11) {
            _ if trap.is_some() => trap.unwrap(),
            0..=2 if matches!(ret, T::Int | T::Money) => {
                let y = self.expr(s, ret, 1);
                self.cmp(own, y)
            }
            0..=3 => {
                let t = if self.p(80) { ret } else { num };
                let e = if t == ret && self.p(50) { own } else { self.expr(s, t, 3) };
                let y = self.rewrite(&e);
                b("==", e, y)
            }
            4 | 5 => {
                let e = self.expr(s, num, 3);
                let y = self.rewrite(&e);
                let y = if self.p(40) { self.rewrite(&y) } else { y };
                b(["==", "<=", ">="][self.n(3)], e, y)
            }
            10 => {
                let e = self.expr(s, T::Float, 3);
                let y = self.rewrite(&e);
                b(["==", "<=", ">="][self.n(3)], e, y)
            }
            6 => {
                let t = [T::Ints, T::Moneys, T::Recs, T::Str, T::Map, T::Tot, T::Lists, T::Box][self.n(8)];
                let e = self.expr(s, t, 3);
                let y = self.rewrite(&e);
                b("==", e, y)
            }
            7 => {
                let e = self.expr(s, num, 3);
                self.cmp(e, a(0))
            }
            _ => self.bool(s, 3),
        };
        if self.p(30) { b("||", self.bool(s, 1), base) } else { base }
    }

    // Specyfikacja i kod.
    fn program(&mut self) -> (String, String) {
        let (mut spec, mut out) = (TYPES.to_string(), "fn main()\n  return\n".to_string());
        for i in 0..8 {
            let mut params: Vec<(String, T, String)> = vec![];
            for _ in 0..self.n(3) + 1 {
                let (t, text) = PARAMS[self.n(PARAMS.len())];
                let first = params.iter().find(|p| p.1 == T::Int).map(|p| p.0.clone());
                let text = match first {
                    Some(p) if t == T::Int && self.p(50) => format!("Int(value {} {})", [">=", "<", "!="][self.n(3)], p),
                    _ => text.to_string(),
                };
                params.push((self.name("p"), t, text));
            }
            let num = params.iter().find(|p| matches!(p.1, T::Int | T::Money)).map(|p| p.0.clone());
            let (ret, text) = match (self.n(18), num) {
                (14, _) => (T::Float, "Float".into()),
                (15, _) => (T::Res, "Int | NoKey | NotANumber".into()),
                (16, _) => (T::Lists, "List<List<Int>>".into()),
                (17, _) => (T::Box, "Box".into()),
                (12, _) => (T::Tot, "Good".into()),
                (13, _) => (T::Str, "String".into()),
                (0 | 1, _) => (T::Int, "Int".into()),
                (2, _) => (T::Int, "Int(value >= 0)".into()),
                (3 | 4, _) => (T::Money, "Money".into()),
                (5, _) => (T::Money, "Money(round(value, 2) == value)".into()),
                (6, Some(p)) => (T::Money, format!("Money(value <= {})", p)),
                (7, _) => (T::Rec, "Rec".into()),
                (8, _) => (T::Ints, "List<Int>".into()),
                (9, _) => (T::Moneys, "List<Money>".into()),
                (10, _) => (T::Opt, "Int | NoValue".into()),
                _ => (T::Bool, "Bool".into()),
            };
            let s: Scope = params.iter().map(|p| (p.0.clone(), p.1)).collect();
            let mut body = String::new();
            // Własna funkcja może się nazywać jak wbudowana.
            let name = if i > 1 && self.p(10) && self.fns.iter().all(|f| f.name != "float") { "float".into() } else { format!("f{}", i) };
            let hidden = text.contains('(') && matches!(ret, T::Int | T::Money) && self.p(25);
            if hidden {
                self.looped(&mut body, &s, ret);
            } else if matches!(ret, T::Int | T::Bool | T::Ints) && !text.contains('(') && self.p(25) {
                let free = params.iter().find(|p| p.2 == "Int" && !params.iter().any(|q| q.2.contains(&p.0)));
                self.safe = true;
                self.closed(&mut body, &s, &name, ret, free.map(|p| p.0.clone()));
                self.safe = false;
            } else {
                self.body(&mut body, &s, ret, 1, 2);
            }
            let ps: Vec<String> = params.iter().map(|p| format!("{}: {}", p.0, p.2)).collect();
            let head = format!("\nfn {}({}) -> {}\n", name, ps.join(", "), text);
            spec.push_str(&head);
            out.push_str(&head);
            self.fns.push(Fun { name, params, ret, hidden });
            for _ in 0..if hidden { 0 } else { 6 } {
                spec.push_str(&format!("  proof {}\n", self.claim(i, &s)));
            }
            out.push_str(&body);
        }
        (spec, out)
    }
}

struct Sum {
    all: usize,
    proved: usize,
    wrong: Vec<String>,
}

fn one(seed: u32) -> Sum {
    let (spec, code) = Gen { g: Rng::new(seed), fns: vec![], next: 0, safe: false }.program();
    let src = format!("{}---\n{}", spec, code);
    let dir = std::env::temp_dir().join(format!("sowa-dowody-{}-{}", std::process::id(), seed));
    std::fs::create_dir_all(dir.join("impl")).unwrap();
    std::fs::write(dir.join("sowa.toml"), "[project]\nname = \"t\"\n").unwrap();
    std::fs::write(dir.join("impl/t.impl.sowa"), &code).unwrap();
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/t.sowa"), &spec).unwrap();
    let p = project::load(&dir);
    std::fs::remove_dir_all(&dir).unwrap();
    let show = |ds: &[Diag]| panic!("ziarno {}: {}\n{}", seed, ds.iter().map(|d| d.to_string()).collect::<Vec<_>>().join("\n"), src);
    let p = p.unwrap_or_else(|ds| show(&ds));
    let env = env::Env::of(&p);
    let mut g = codegen::Gen::new(&env);
    g.program();
    g.tests(&p, &[]);
    let mut errors = std::mem::take(&mut g.diags);
    errors.extend(check::check(&p, &env, false).0);
    let claims: Vec<cases::Case> = cases::cases(&env, &p).into_iter().filter(|c| c.kind == "proof" || c.kind == "result").collect();
    // Złe typy w linii proof odrzuca już check, ale dowodu ma dla nich nie być i bez tego.
    errors.retain(|d| !claims.iter().any(|c| c.kind == "proof" && c.file == d.file && c.line == d.line));
    // Liczba w liście, która stoi w działaniu na kwotach, staje się kwotą: at([1, n], 0) * price. Tak samo przy Float.
    if errors.iter().any(|d| d.msg.starts_with("lista łączy ")) {
        return Sum { all: 0, proved: 0, wrong: vec![] };
    }
    if !errors.is_empty() {
        show(&errors);
    }
    let bad: Vec<usize> = prove::unproved(&p, &env).iter().map(|(c, _)| c.line).collect();
    let all = claims.len();
    let sure = |c: &cases::Case| if c.kind == "proof" { !bad.contains(&c.line) } else { prove::prove(&env, &c.fname) == Some(true) };
    let proved: Vec<cases::Case> = claims.into_iter().filter(sure).collect();
    let found = std::sync::Mutex::new(vec![None; proved.len()]);
    vm::refute(&env, &proved, &found);
    let wrong = proved.iter().zip(found.into_inner().unwrap()).filter_map(|(c, w)| {
        // Udowodniony warunek wyniku nie obiecuje, że program się po drodze nie przerwie.
        let w = w.filter(|w| c.kind == "proof" || w.contains(&format!("{}: wynik: ", c.fname)));
        w.map(|w| format!("ziarno {}, linia {}: {}{}\n{}", seed, c.line, c.src, w, src))
    });
    Sum { all, proved: proved.len(), wrong: wrong.collect() }
}

#[test]
fn losowe_twierdzenia() {
    let seeds = std::env::var("SOWA_ZIARNA").unwrap_or("1..13".into());
    let (from, to) = seeds.split_once("..").unwrap();
    let (mut all, mut proved) = (0, 0);
    for seed in from.parse().unwrap()..to.parse().unwrap() {
        let s = one(seed);
        assert!(s.wrong.is_empty(), "fałszywy dowód: {}", s.wrong[0]);
        all += s.all;
        proved += s.proved;
    }
    println!("udowodnione {} z {}", proved, all);
    assert!(proved * 20 > all, "udowodnione tylko {} z {}, więc test niczego nie sprawdza", proved, all);
}
