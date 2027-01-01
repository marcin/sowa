// Szybki tryb pracy: `sowa test` i `sowa run` bez rustc.
//
// Program z pamięci (AST) zamienia się na domknięcia Rusta i od razu działa. To nie jest kod
// maszynowy: każde wyrażenie i instrukcja to jedno wywołanie pośrednie, więc ciężkie obliczenia
// trwają dłużej niż po `rustc -O` (sowa build, --release), ale kompilacja zajmuje ułamek
// milisekundy zamiast sekundy. Wartości, typy, baza, HTTP i testy to ten sam runtime.rs, który
// trafia do skompilowanego programu, a tłumaczenie idzie śladem codegen_rs.rs.
//
// Ramka funkcji to okno `f` we wspólnym stosie wartości: `f[0..n]` to zmienne bieżącej funkcji,
// a wołana dostaje okno od `d`, do którego wołający wpisał argumenty. Gdy okna brakuje, funkcja
// działa na nowym kawałku stosu z puli (seg).
//
// Typy (Kt) są tylko tam, gdzie wartość na pewno je ma: po sprawdzeniu parametru, z literału albo
// z działania na Int. Dzięki nim liczby i warunki idą w rejestrach (IntEx, BoolEx), a sprawdzenia,
// które nic by nie zmieniły, znikają. Typ zmiennej to wspólny typ wszystkich przypisań, więc
// funkcja kompiluje się ponownie, aż typy przestaną się zmieniać (fix).

use crate::runtime::{pl, tr};
use crate::ast::*;
use crate::html::{known_places, Spot};
use crate::env::*;
use crate::cases::{Case, cases};
use crate::codegen_rs::Mutant;
use crate::moves::{
    Live, Moves, args_order, assigned, block_names, call_order, expr_names, keep_secret, keep_seen, key, right_first, taken_any, taken_in, takes,
    takes_value, type_names,
};
use crate::project::Project;
use crate::ask::Call;
use crate::runtime::{self as rt, Ctl, Fields, Obj, P, R, Res, Spec, T, Test, V, Wh};
use crate::toml;
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeSet, HashMap, HashSet};
use crate::runtime::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

type Er = Ctl;
type Rr<X> = Result<X, Er>;
type Fun<X> = Box<dyn Fn(&mut [V]) -> Rr<X>>;
type Ex = Fun<V>;
type IntEx = Fun<i64>;
type BoolEx = Fun<bool>;
type FloatEx = Fun<f64>;
// Instrukcja bez return, a niżej instrukcja, która może zakończyć funkcję z wartością.
type Act = Fun<()>;
type RetSt = Fun<Option<V>>;
// Miejsce w kodzie do opisu błędu.
type At = Option<&'static rt::Spot>;

enum S {
    A(Act),
    R(RetSt),
}

// ---------- typy znane w kompilacji ----------

#[derive(Clone, PartialEq, Debug)]
enum Kt {
    Never,
    Dyn,
    Int,
    Float,
    Bool,
    Str,
    Bytes,
    List(Rc<Kt>),
    Rec(&'static str),
}

impl Kt {
    // Wartość bez licznika referencji: kopia nic nie kosztuje i nie ma czego sprzątać.
    fn scalar(&self) -> bool {
        matches!(self, Kt::Int | Kt::Float | Kt::Bool)
    }
    fn depth(&self) -> usize {
        match self {
            Kt::List(e) => 1 + e.depth(),
            _ => 0,
        }
    }
    fn list(e: Kt) -> Kt {
        // Granica, żeby `x = [x]` w pętli nie budowało coraz głębszego typu.
        if e.depth() >= 4 { Kt::Dyn } else { Kt::List(Rc::new(e)) }
    }
    fn elem(&self) -> Kt {
        match self {
            Kt::List(e) => (**e).clone(),
            _ => Kt::Dyn,
        }
    }
}

fn join(a: &Kt, b: &Kt) -> Kt {
    match (a, b) {
        (Kt::Never, x) | (x, Kt::Never) => x.clone(),
        (Kt::List(x), Kt::List(y)) => Kt::list(join(x, y)),
        (x, y) if x == y => x.clone(),
        _ => Kt::Dyn,
    }
}

// ---------- stos ----------

pub const NATIVE: usize = 512 << 20;
// Zapas na runtime (sprawdzanie typów, JSON, zwalnianie zagnieżdżonych danych).
const RESERVE: usize = 16 << 20;
const SEG: usize = 8192;
static LIMIT: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static POOL: RefCell<Vec<Box<[V]>>> = const { RefCell::new(vec![]) };
}

#[inline(always)]
fn deep() -> Rr<()> {
    let x = 0u8;
    if (&raw const x as usize) < LIMIT.load(Relaxed) { too_deep() } else { Ok(()) }
}
#[cold]
#[inline(never)]
fn too_deep() -> Rr<()> {
    fail(tr("recursion is too deep", "zbyt głęboka rekurencja").into())
}
#[cold]
fn fail<X>(m: String) -> Rr<X> {
    Err(Ctl::Type(m))
}
// Dopisuje do błędu miejsce, jeśli głębsza instrukcja jeszcze go nie podała. Blok z jedną instrukcją to samo
// jej domknięcie, więc miejsce dopisuje ten, kto blok uruchamia (Vm::head), a w dłuższym robi to seq i tail.
#[inline(always)]
fn on<X>(mut r: Rr<X>, at: At) -> Rr<X> {
    if let Err(e) = &mut r {
        e.at(at);
    }
    r
}
// Miejsce, z którego błąd wychodzi z bloku kończącego się return. W funkcji (params) wychodzi tędy z niej
// samej, więc do opisu trafiają jeszcze parametry, na końcu ramki nieruszone.
#[derive(Clone, Copy)]
struct End {
    at: At,
    params: Option<Params>,
}
// Parametry funkcji do opisu błędu i czy któryś ma w sobie Secret.
#[derive(Clone, Copy)]
struct Params {
    all: &'static [(&'static str, fn(V) -> rt::Arg)],
    secret: bool,
}
impl End {
    #[inline(always)]
    fn on<X>(self, r: Rr<X>, f: &[V]) -> Rr<X> {
        match r {
            Err(e) => Err(self.out(e, f)),
            r => r,
        }
    }
    #[cold]
    #[inline(never)]
    fn out(self, mut e: Er, f: &[V]) -> Er {
        e.at(self.at);
        if let Some(ps) = self.params {
            e.leave(ps.secret, || ps.all.iter().zip(f.iter()).map(|((name, arg), x)| (*name, arg(x.clone()))).collect());
        }
        e
    }
}
#[cold]
#[inline(never)]
fn ice(v: &V) -> ! {
    panic!("{}", t!("internal compiler error: a value of another type than at compile time: {}", "błąd wewnętrzny kompilatora: wartość innego typu niż w kompilacji: {}", rt::show(v)))
}

// Osobny kawałek stosu wartości na n zmiennych.
fn seg<X>(n: usize, go: impl FnOnce(&mut [V]) -> Rr<X>) -> Rr<X> {
    let mut s = match POOL.with(|p| p.borrow_mut().pop()) {
        Some(s) if s.len() >= n => s,
        _ => vec![V::Unit; n.max(SEG)].into_boxed_slice(),
    };
    let r = go(&mut s);
    if r.is_err() {
        s.fill(V::Unit);
    }
    POOL.with(|p| p.borrow_mut().push(s));
    r
}

fn clean(f: &mut [V], slots: &[usize]) {
    for s in slots {
        f[*s] = V::Unit;
    }
}

#[inline(always)]
fn gi(f: &[V], s: usize) -> i64 {
    match &f[s] {
        V::Int(n) => *n,
        v => ice(v),
    }
}
#[inline(always)]
fn gb(f: &[V], s: usize) -> bool {
    match &f[s] {
        V::Bool(b) => *b,
        v => ice(v),
    }
}
// Liczba tam, gdzie typ to Float.
#[inline(always)]
fn num(v: &V) -> f64 {
    match v {
        V::Float(x) => *x,
        V::Int(n) => *n as f64,
        v => ice(v),
    }
}
#[inline(always)]
fn take(v: &mut V) -> V {
    std::mem::replace(v, V::Unit)
}
// Ostatni odczyt zmiennej. Zabiera tylko wartość z licznikiem referencji, a kwota czy data zostaje w zmiennej,
// żeby opis błędu mógł ją pokazać.
#[inline(always)]
fn last_read(v: &mut V) -> V {
    match v {
        V::Unit | V::Int(_) | V::Dec(_) | V::Float(_) | V::Bool(_) | V::Date(..) | V::DT(..) => v.clone(),
        v => take(v),
    }
}

// ---------- funkcje ----------

enum Body {
    V(Ex),
    Int(IntEx),
    Bool(BoolEx),
    Float(FloatEx),
}

struct Comp {
    n: usize,
    body: Body,
    checks: Vec<Option<Act>>,
}

struct Code {
    name: &'static str,
    np: usize,
    // Typ wyniku, na którym wołający może polegać.
    ret: Kt,
    comp: OnceCell<Comp>,
}

impl Code {
    #[inline(always)]
    fn enter<X>(&'static self, f: &mut [V], d: usize, chk: &[usize], go: impl Fn(&Body, &mut [V]) -> Rr<X>) -> Rr<X> {
        deep()?;
        let Some(c) = self.comp.get() else { return fail(t!("{}: the function has no body", "{}: funkcja nie ma ciała", self.name)) };
        let run = |w: &mut [V]| {
            for i in chk {
                if let Some(k) = &c.checks[*i] {
                    k(w)?;
                }
            }
            go(&c.body, w)
        };
        if f.len() >= d + c.n {
            return run(&mut f[d..]);
        }
        self.far(f, d, c.n, run)
    }
    #[cold]
    #[inline(never)]
    fn far<X>(&self, f: &mut [V], d: usize, n: usize, run: impl Fn(&mut [V]) -> Rr<X>) -> Rr<X> {
        seg(n, |s| {
            for i in 0..self.np {
                s[i] = take(&mut f[d + i]);
            }
            run(s)
        })
    }
    // Wywołanie z runtime (main, atrapa Http): argumenty jako wartości, sprawdzane wszystkie.
    fn invoke(&'static self, args: Vec<V>) -> R {
        let all: Vec<usize> = (0..self.np).collect();
        seg(self.np, |s| {
            for (i, a) in args.into_iter().take(self.np).enumerate() {
                s[i] = a;
            }
            self.enter(s, 0, &all, any_body)
        })
    }
}

fn any_body(b: &Body, w: &mut [V]) -> Rr<V> {
    match b {
        Body::V(x) => x(w),
        Body::Int(x) => Ok(V::Int(x(w)?)),
        Body::Bool(x) => Ok(V::Bool(x(w)?)),
        Body::Float(x) => Ok(V::Float(x(w)?)),
    }
}

// Lambda albo warunek typu jako V::Fn: własny kawałek stosu, parametr w 0, kopie z otoczenia dalej.
struct Lam {
    n: usize,
    body: Ex,
    clean: Vec<usize>,
    at: At,
}
impl Lam {
    fn run(&self, caps: &[V], x: V) -> R {
        deep()
            .and_then(|_| {
                seg(self.n, |s| {
                    s[0] = x;
                    for (i, c) in caps.iter().enumerate() {
                        s[i + 1] = c.clone();
                    }
                    let r = caught(on((self.body)(s), self.at));
                    clean(s, &self.clean);
                    r
                })
            })
    }
}

// `try` i `or return` kończą funkcję przez Ctl::Ret; tu wracają jako zwykły wynik.
#[inline(always)]
fn caught(r: Rr<V>) -> Rr<V> {
    match r {
        Err(e) => caught_err(e),
        ok => ok,
    }
}
#[cold]
fn caught_err(e: Er) -> Rr<V> {
    match e.0.why {
        rt::Why::Ret(v) => Ok(v),
        _ => Err(e),
    }
}

// ---------- wyrażenia ----------

type Path = Vec<(usize, &'static str)>;

enum K {
    Const(V),
    // mv: ostatni odczyt, wartość wychodzi ze zmiennej.
    Var { slot: usize, mv: bool },
    // Pole rekordu o znanym typie, czytane bez kopiowania rekordu.
    Path { slot: usize, path: Path, mv: bool },
    Int(IntEx),
    Bool(BoolEx),
    Float(FloatEx),
    // `a + b + c` na tekstach: części piszą do jednego bufora. grow: pierwsza część to ostatni odczyt
    // zmiennej albo pola, więc reszta dopisuje się do niej bez kopiowania.
    Cat { es: Vec<E>, grow: bool },
    // `[x]`, żeby `xs + [x]` dopisało element bez listy pośredniej.
    One(Box<E>),
    Any(Ex),
}
struct E {
    t: Kt,
    k: K,
}

fn any(t: Kt, x: Ex) -> E {
    E { t, k: K::Any(x) }
}
fn dynv(x: Ex) -> E {
    any(Kt::Dyn, x)
}
fn konst(t: Kt, v: V) -> E {
    E { t, k: K::Const(v) }
}
fn int(x: IntEx) -> E {
    E { t: Kt::Int, k: K::Int(x) }
}
fn boolean(x: BoolEx) -> E {
    E { t: Kt::Bool, k: K::Bool(x) }
}
fn float(x: FloatEx) -> E {
    E { t: Kt::Float, k: K::Float(x) }
}

fn same(a: &str, b: &str) -> bool {
    std::ptr::eq(a.as_ptr(), b.as_ptr()) && a.len() == b.len() || a == b
}

// Pole rekordu: indeks z definicji typu, a nazwa na wszelki wypadek sprawdzona.
#[inline]
fn fld<'a>(o: &'a V, i: usize, name: &str) -> &'a V {
    match o {
        V::Rec(r) => match r.f.get(i) {
            Some((n, v)) if same(n, name) => v,
            _ => r.f.iter().find(|(n, _)| *n == name).map(|(_, v)| v).unwrap_or_else(|| ice(o)),
        },
        v => ice(v),
    }
}
#[inline]
fn walk<'a>(f: &'a [V], slot: usize, path: &Path) -> &'a V {
    let mut v = &f[slot];
    for (i, n) in path {
        v = fld(v, *i, n);
    }
    v
}
// Pole z wartości, która nie będzie już potrzebna: bez klonu, gdy nikt inny jej nie trzyma.
fn field_own(mut o: V, name: &str) -> R {
    if let V::Rec(r) | V::Var(r) = &mut o {
        if let Some(r) = Rc::get_mut(r) {
            if let Some((_, v)) = r.f.iter_mut().find(|(n, _)| same(n, name)) {
                return Ok(take(v));
            }
        }
    }
    rt::field_ref(&o, name)
}

fn into_v(e: E) -> Ex {
    let sc = e.t.scalar();
    match e.k {
        K::Const(v) => Box::new(move |_| Ok(v.clone())),
        K::Var { slot, mv: true } => Box::new(move |f| Ok(last_read(&mut f[slot]))),
        K::Var { slot, .. } if sc => Box::new(move |f| {
            Ok(match &f[slot] {
                V::Int(n) => V::Int(*n),
                V::Bool(b) => V::Bool(*b),
                V::Float(x) => V::Float(*x),
                v => ice(v),
            })
        }),
        K::Var { slot, .. } => Box::new(move |f| Ok(f[slot].clone())),
        K::Path { slot, path, mv: true } => {
            let (_, name) = path[0];
            Box::new(move |f| Ok(field_own(take(&mut f[slot]), name)?))
        }
        K::Path { slot, path, .. } => Box::new(move |f| Ok(walk(f, slot, &path).clone())),
        K::Int(x) => Box::new(move |f| Ok(V::Int(x(f)?))),
        K::Bool(x) => Box::new(move |f| Ok(V::Bool(x(f)?))),
        K::Float(x) => Box::new(move |f| Ok(V::Float(x(f)?))),
        K::Cat { mut es, grow: true } => {
            let first = into_v(es.remove(0));
            let parts: Vec<Rf> = es.into_iter().map(rf).collect();
            Box::new(move |f| {
                let mut o = match first(f)? {
                    V::Str(s) => s,
                    v => ice(&v),
                };
                for p in &parts {
                    o = p.with(f, |v| match v {
                        V::Str(s) => Ok(rt::sone(o, s)),
                        v => ice(v),
                    })?;
                }
                Ok(V::Str(o))
            })
        }
        K::Cat { es, .. } => {
            let parts: Vec<Rf> = es.into_iter().map(rf).collect();
            Box::new(move |f| {
                let mut o = rt::sbuf();
                for p in &parts {
                    p.with(f, |v| match v {
                        V::Str(s) => {
                            rt::push_s(&mut o, s);
                            Ok(())
                        }
                        v => ice(v),
                    })?;
                }
                Ok(V::Str(rt::sdone(o)))
            })
        }
        K::One(e) => {
            let x = into_v(*e);
            Box::new(move |f| Ok(rt::list(vec![x(f)?])))
        }
        K::Any(x) => x,
    }
}

// Argument działania na Int: stała, zmienna albo wyrażenie.
enum Ik {
    C(i64),
    S(usize),
    X(IntEx),
}
fn ik(e: E) -> Ik {
    match e.k {
        K::Const(V::Int(n)) => Ik::C(n),
        K::Var { slot, .. } => Ik::S(slot),
        K::Int(x) => Ik::X(x),
        K::Path { slot, path, .. } => Ik::X(Box::new(move |f| match walk(f, slot, &path) {
            V::Int(n) => Ok(*n),
            v => ice(v),
        })),
        k => {
            let x = into_v(E { t: Kt::Int, k });
            Ik::X(Box::new(move |f| match x(f)? {
                V::Int(n) => Ok(n),
                v => ice(&v),
            }))
        }
    }
}
fn into_int(e: E) -> IntEx {
    match ik(e) {
        Ik::C(n) => Box::new(move |_| Ok(n)),
        Ik::S(s) => Box::new(move |f| Ok(gi(f, s))),
        Ik::X(x) => x,
    }
}
fn into_bool(e: E) -> BoolEx {
    match (e.t == Kt::Bool, e.k) {
        (_, K::Bool(x)) => x,
        (_, K::Const(V::Bool(b))) => Box::new(move |_| Ok(b)),
        (true, K::Var { slot, .. }) => Box::new(move |f| Ok(gb(f, slot))),
        (true, K::Path { slot, path, .. }) => Box::new(move |f| match walk(f, slot, &path) {
            V::Bool(b) => Ok(*b),
            v => ice(v),
        }),
        (_, k) => {
            let x = into_v(E { t: Kt::Dyn, k });
            Box::new(move |f| match x(f)? {
                V::Bool(b) => Ok(b),
                v => Ok(rt::bool_(v)?),
            })
        }
    }
}

// Dwa argumenty Int bez wywołań pośrednich dla zmiennych i stałych.
fn int2<X: 'static>(l: Ik, r: Ik, op: impl Fn(i64, i64) -> Rr<X> + 'static) -> Fun<X> {
    match (l, r) {
        (Ik::S(a), Ik::C(b)) => Box::new(move |f| op(gi(f, a), b)),
        (Ik::S(a), Ik::S(b)) => Box::new(move |f| op(gi(f, a), gi(f, b))),
        (Ik::X(a), Ik::C(b)) => Box::new(move |f| op(a(f)?, b)),
        (Ik::X(a), Ik::S(b)) => Box::new(move |f| op(a(f)?, gi(f, b))),
        (Ik::C(a), Ik::S(b)) => Box::new(move |f| op(a, gi(f, b))),
        (Ik::C(a), Ik::C(b)) => Box::new(move |_| op(a, b)),
        (Ik::S(a), Ik::X(b)) => Box::new(move |f| {
            let x = gi(f, a);
            op(x, b(f)?)
        }),
        (Ik::C(a), Ik::X(b)) => Box::new(move |f| op(a, b(f)?)),
        (Ik::X(a), Ik::X(b)) => Box::new(move |f| {
            let x = a(f)?;
            op(x, b(f)?)
        }),
    }
}

const MAX_SAFE: u64 = 9_007_199_254_740_991;
#[inline(always)]
fn small(n: i64, slow: fn(i64, i64) -> Result<i64, Ctl>, a: i64, b: i64) -> Rr<i64> {
    if n.unsigned_abs() <= MAX_SAFE { Ok(n) } else { arith(slow, a, b) }
}
#[cold]
#[inline(never)]
fn arith(slow: fn(i64, i64) -> Result<i64, Ctl>, a: i64, b: i64) -> Rr<i64> {
    Ok(slow(a, b)?)
}

fn int_op(op: &str, l: Ik, r: Ik) -> IntEx {
    match op {
        // Oba argumenty mieszczą się w ±2⁵³, więc suma i różnica nie przepełnią i64.
        "+" => int2(l, r, |a, b| small(a.wrapping_add(b), rt::iadd, a, b)),
        "-" => int2(l, r, |a, b| small(a.wrapping_sub(b), rt::isub, a, b)),
        "*" => int2(l, r, |a, b| match a.checked_mul(b) {
            Some(n) => small(n, rt::imul, a, b),
            None => arith(rt::imul, a, b),
        }),
        "/" => int2(l, r, |a, b| if b > 0 { Ok(a / b) } else { arith(rt::idiv, a, b) }),
        _ => int2(l, r, |a, b| if b > 0 { Ok(a % b) } else { arith(rt::irem, a, b) }),
    }
}
fn int_cmp(op: &str, l: Ik, r: Ik) -> BoolEx {
    match op {
        "==" => int2(l, r, |a, b| Ok(a == b)),
        "!=" => int2(l, r, |a, b| Ok(a != b)),
        "<" => int2(l, r, |a, b| Ok(a < b)),
        "<=" => int2(l, r, |a, b| Ok(a <= b)),
        ">" => int2(l, r, |a, b| Ok(a > b)),
        _ => int2(l, r, |a, b| Ok(a >= b)),
    }
}

// To samo dla Float. Argument typu Int zamienia się w f64 dokładnie.
enum Fk {
    C(f64),
    S(usize),
    X(FloatEx),
}
fn fk(e: E) -> Fk {
    if e.t == Kt::Int {
        return match ik(e) {
            Ik::C(n) => Fk::C(n as f64),
            Ik::S(s) => Fk::S(s),
            Ik::X(x) => Fk::X(Box::new(move |f| Ok(x(f)? as f64))),
        };
    }
    match e.k {
        K::Const(V::Float(x)) => Fk::C(x),
        K::Var { slot, .. } => Fk::S(slot),
        K::Float(x) => Fk::X(x),
        K::Path { slot, path, .. } => Fk::X(Box::new(move |f| Ok(num(walk(f, slot, &path))))),
        k => {
            let x = into_v(E { t: e.t, k });
            Fk::X(Box::new(move |f| Ok(num(&x(f)?))))
        }
    }
}
fn into_float(e: E) -> FloatEx {
    match fk(e) {
        Fk::C(x) => Box::new(move |_| Ok(x)),
        Fk::S(s) => Box::new(move |f| Ok(num(&f[s]))),
        Fk::X(x) => x,
    }
}
fn float2<X: 'static>(l: Fk, r: Fk, op: impl Fn(f64, f64) -> Rr<X> + 'static) -> Fun<X> {
    match (l, r) {
        (Fk::S(a), Fk::C(b)) => Box::new(move |f| op(num(&f[a]), b)),
        (Fk::S(a), Fk::S(b)) => Box::new(move |f| op(num(&f[a]), num(&f[b]))),
        (Fk::X(a), Fk::C(b)) => Box::new(move |f| op(a(f)?, b)),
        (Fk::X(a), Fk::S(b)) => Box::new(move |f| op(a(f)?, num(&f[b]))),
        (Fk::C(a), Fk::S(b)) => Box::new(move |f| op(a, num(&f[b]))),
        (Fk::C(a), Fk::C(b)) => Box::new(move |_| op(a, b)),
        (Fk::S(a), Fk::X(b)) => Box::new(move |f| {
            let x = num(&f[a]);
            op(x, b(f)?)
        }),
        (Fk::C(a), Fk::X(b)) => Box::new(move |f| op(a, b(f)?)),
        (Fk::X(a), Fk::X(b)) => Box::new(move |f| {
            let x = a(f)?;
            op(x, b(f)?)
        }),
    }
}
fn float_op(op: &str, l: Fk, r: Fk) -> FloatEx {
    match op {
        "+" => float2(l, r, |a, b| Ok(rt::fadd(a, b)?)),
        "-" => float2(l, r, |a, b| Ok(rt::fsub(a, b)?)),
        "*" => float2(l, r, |a, b| Ok(rt::fmul(a, b)?)),
        _ => float2(l, r, |a, b| Ok(rt::fdiv(a, b)?)),
    }
}
fn float_cmp(op: &str, l: Fk, r: Fk) -> BoolEx {
    match op {
        "==" => float2(l, r, |a, b| Ok(a == b)),
        "!=" => float2(l, r, |a, b| Ok(a != b)),
        "<" => float2(l, r, |a, b| Ok(a < b)),
        "<=" => float2(l, r, |a, b| Ok(a <= b)),
        ">" => float2(l, r, |a, b| Ok(a > b)),
        _ => float2(l, r, |a, b| Ok(a >= b)),
    }
}

// Odczyt przez referencję: bez klonowania zmiennej, pola i stałej.
enum Rf {
    C(V),
    S(usize),
    P(usize, Path),
    X(Ex),
}
fn rf(e: E) -> Rf {
    match e.k {
        K::Const(v) => Rf::C(v),
        K::Var { slot, mv: false } => Rf::S(slot),
        K::Path { slot, path, mv: false } => Rf::P(slot, path),
        k => Rf::X(into_v(E { t: e.t, k })),
    }
}
impl Rf {
    #[inline(always)]
    fn get<'a>(&'a self, f: &'a [V], own: &'a Option<V>) -> &'a V {
        match self {
            Rf::C(v) => v,
            Rf::S(s) => &f[*s],
            Rf::P(s, p) => walk(f, *s, p),
            Rf::X(_) => own.as_ref().unwrap(),
        }
    }
    #[inline(always)]
    fn eval(&self, f: &mut [V]) -> Rr<Option<V>> {
        match self {
            Rf::X(x) => Ok(Some(x(f)?)),
            _ => Ok(None),
        }
    }
    #[inline(always)]
    fn with<X>(&self, f: &mut [V], g: impl FnOnce(&V) -> Rr<X>) -> Rr<X> {
        let own = self.eval(f)?;
        g(self.get(f, &own))
    }
}
#[inline(always)]
fn with2<X>(l: &Rf, r: &Rf, f: &mut [V], g: impl FnOnce(&V, &V) -> Rr<X>) -> Rr<X> {
    let a = l.eval(f)?;
    let b = r.eval(f)?;
    g(l.get(f, &a), r.get(f, &b))
}

// Dodawanie: lista bez innych referencji rośnie w miejscu.
fn vadd(a: V, b: V) -> Rr<V> {
    match (a, b) {
        (V::Int(x), V::Int(y)) => Ok(V::Int(small(x.wrapping_add(y), rt::iadd, x, y)?)),
        (V::List(x), V::List(y)) => Ok(V::List(rt::lcat(x, y))),
        (a, b) => Ok(rt::add(a, b)?),
    }
}

// ---------- typy w runtime ----------

// Typ z warunkiem, który czyta zmienne z otoczenia, powstaje dopiero przy użyciu.
enum Tx {
    S(T),
    D(Box<dyn Fn(&[V]) -> T>),
}
impl Tx {
    fn get(&self, f: &[V]) -> T {
        match self {
            Tx::S(t) => t.clone(),
            Tx::D(g) => g(f),
        }
    }
}

// Alternatywy bez warunków: najczęstsze sprawdzenie to porównanie nazwy albo rodzaju wartości.
#[derive(Default)]
struct Leaf {
    names: Vec<&'static str>,
    prims: Vec<P>,
    // Są też alternatywy, których tu nie ma (lista, warunek, uprawnienie).
    more: bool,
}
impl Leaf {
    fn prim(&self, v: &V) -> Option<P> {
        self.prims.iter().copied().find(|p| {
            matches!(
                (p, v),
                (P::Int, V::Int(_))
                    | (P::Money, V::Dec(_) | V::Int(_))
                    | (P::Float, V::Float(_) | V::Int(_))
                    | (P::String, V::Str(_))
                    | (P::Bool, V::Bool(_))
                    | (P::Html, V::Html(_))
                    | (P::Date, V::Date(..))
                    | (P::DateTime, V::DT(..))
                    | (P::Bytes, V::Bytes(_))
            )
        })
    }
    fn has(&self, v: &V) -> bool {
        match v {
            V::Var(o) | V::Rec(o) => self.names.iter().any(|n| same(n, o.n)),
            v => self.prim(v).is_some(),
        }
    }
    // Wartość pasuje i sprawdzenie jej nie zmieni (Int na miejscu Money i Float zmienia rodzaj).
    fn keeps(&self, v: &V) -> bool {
        self.has(v) && !(matches!(v, V::Int(_)) && self.prims.iter().any(|p| matches!(p, P::Money | P::Float)))
    }
}

struct IsT {
    leaf: Leaf,
    ty: Tx,
}
impl IsT {
    #[inline]
    fn test(&self, f: &[V], v: &V) -> bool {
        self.leaf.has(v) || self.leaf.more && rt::is(&self.ty.get(f), v)
    }
}

#[derive(Clone, Copy)]
enum Place {
    S(&'static str),
    F(&'static str, &'static str),
}

// ---------- kompilacja ----------

struct Var {
    name: String,
    slot: usize,
    key: usize,
    // Typ stały, niezależny od tabeli typów zmiennych.
    fixed: Option<Kt>,
}

struct Cx {
    file: &'static str,
    // Funkcja, do której należą miejsca w opisie błędu. Warunek typu i test nie mają swoich miejsc.
    func: Option<&'static str>,
    params: Option<Params>,
    scopes: Vec<Vec<Var>>,
    depth: usize,
    max: usize,
    // Zmienne, które mogą trzymać referencję: do wyczyszczenia po funkcji i po obrocie pętli.
    refs: Vec<bool>,
    // Wspólny typ wartości z return poza końcem funkcji oraz z `try` i `or return`.
    ret: Kt,
    catch: bool,
    // Lambda jako wartość: `try` oddaje z niej błąd przez Ctl::Tried, a nie jak `return`.
    lam: bool,
    // Kroki testu: linia, która nie jest przypisaniem, jest sprawdzeniem, także w pętli, w `if` i w lambdzie.
    steps: bool,
}
impl Cx {
    fn new(file: &'static str) -> Cx {
        Cx { file, func: None, params: None, scopes: vec![vec![]], depth: 0, max: 0, refs: vec![], ret: Kt::Never, catch: false, lam: false, steps: false }
    }
    fn slots(&mut self, n: usize) -> usize {
        let s = self.depth;
        self.depth += n;
        self.max = self.max.max(self.depth);
        self.refs.resize(self.max.max(self.refs.len()), false);
        s
    }
    fn find(&self, n: &str) -> Option<&Var> {
        self.scopes.iter().rev().flat_map(|s| s.iter().rev()).find(|v| v.name == n)
    }
    fn names(&self) -> HashSet<String> {
        self.scopes.iter().flatten().map(|v| v.name.clone()).collect()
    }
    fn dirty(&self, from: usize, to: usize) -> Vec<usize> {
        (from..to.min(self.refs.len())).filter(|i| self.refs[*i]).collect()
    }
}

struct Vm<'a> {
    env: &'a Env<'a>,
    // Env::secret_names
    secrets: BTreeSet<&'a str>,
    moves: Moves,
    fns: HashMap<String, &'static Code>,
    names: HashSet<&'static str>,
    // Typy zmiennych według adresu miejsca deklaracji.
    tys: HashMap<usize, Kt>,
    again: bool,
    flat: HashMap<usize, (String, &'static [Expr])>,
    // Linie plików i gotowe miejsca, po jednym na linię funkcji.
    texts: HashMap<&'static str, Vec<&'a str>>,
    spots: HashMap<(&'static str, usize), &'static rt::Spot>,
    // Testy mutacyjne: które wyrażenie działa inaczej niż w kodzie (Mutant.at, Mutant.op).
    mutant: Option<(usize, Option<&'static str>)>,
    // Czy typy dostają powiązania dla generatora losowych danych (codegen_rs::links). Tylko w testach.
    links: bool,
}

pub fn always_returns(ss: &[Stmt]) -> bool {
    ss.iter().any(|s| match s {
        Stmt::Return { .. } => true,
        Stmt::If { then, els: Some(e), .. } => always_returns(then) && always_returns(e),
        Stmt::Match { arms, .. } => !arms.is_empty() && arms.iter().all(|a| always_returns(&a.body)),
        _ => false,
    })
}

fn seq(mut v: Vec<(Act, At)>) -> Act {
    match v.len() {
        0 => Box::new(|_| Ok(())),
        1 => v.pop().unwrap().0,
        2 => {
            let ((b, bt), (a, at)) = (v.pop().unwrap(), v.pop().unwrap());
            Box::new(move |f| {
                on(a(f), at)?;
                on(b(f), bt)
            })
        }
        3 => {
            let ((c, ct), (b, bt), (a, at)) = (v.pop().unwrap(), v.pop().unwrap(), v.pop().unwrap());
            Box::new(move |f| {
                on(a(f), at)?;
                on(b(f), bt)?;
                on(c(f), ct)
            })
        }
        _ => {
            let v = v.into_boxed_slice();
            Box::new(move |f| {
                for (a, at) in v.iter() {
                    on(a(f), *at)?;
                }
                Ok(())
            })
        }
    }
}
fn steps(v: Vec<(S, At)>) -> S {
    if v.iter().all(|(s, _)| matches!(s, S::A(_))) {
        return S::A(seq(v.into_iter().filter_map(|(s, at)| if let S::A(a) = s { Some((a, at)) } else { None }).collect()));
    }
    // Kolejne instrukcje bez return łączą się w jedną.
    let mut out: Vec<(S, At)> = vec![];
    let mut run: Vec<(Act, At)> = vec![];
    for (s, at) in v {
        match s {
            S::A(a) => run.push((a, at)),
            r => {
                if let Some(&(_, first)) = run.first() {
                    out.push((S::A(seq(std::mem::take(&mut run))), first));
                }
                out.push((r, at));
            }
        }
    }
    if let Some(&(_, first)) = run.first() {
        out.push((S::A(seq(run)), first));
    }
    if out.len() == 1 {
        return out.pop().unwrap().0;
    }
    S::R(Box::new(move |f| {
        for (s, at) in &out {
            match s {
                S::A(a) => on(a(f), *at)?,
                S::R(r) => {
                    if let Some(v) = on(r(f), *at)? {
                        return Ok(Some(v));
                    }
                }
            }
        }
        Ok(None)
    }))
}
fn ret_st(s: S) -> RetSt {
    match s {
        S::R(r) => r,
        S::A(a) => Box::new(move |f| {
            a(f)?;
            Ok(None)
        }),
    }
}

// Wpisanie wartości do zmiennej.
fn store(e: E, d: usize) -> Act {
    match (e.t.clone(), e.k) {
        (Kt::Int, k) => match ik(E { t: Kt::Int, k }) {
            Ik::C(n) => Box::new(move |f| {
                f[d] = V::Int(n);
                Ok(())
            }),
            Ik::S(s) => Box::new(move |f| {
                let n = gi(f, s);
                f[d] = V::Int(n);
                Ok(())
            }),
            Ik::X(x) => Box::new(move |f| {
                let n = x(f)?;
                match &mut f[d] {
                    V::Int(p) => *p = n,
                    p => *p = V::Int(n),
                }
                Ok(())
            }),
        },
        (Kt::Float, k) => {
            let x = into_float(E { t: Kt::Float, k });
            Box::new(move |f| {
                let n = x(f)?;
                match &mut f[d] {
                    V::Float(p) => *p = n,
                    p => *p = V::Float(n),
                }
                Ok(())
            })
        }
        (t, k) => {
            let x = into_v(E { t, k });
            Box::new(move |f| {
                let v = x(f)?;
                f[d] = v;
                Ok(())
            })
        }
    }
}

impl<'a> Vm<'a> {
    fn intern(&mut self, s: &str) -> &'static str {
        if let Some(x) = self.names.get(s) {
            return x;
        }
        let x: &'static str = Box::leak(s.to_string().into_boxed_str());
        self.names.insert(x);
        x
    }

    // ---------- zmienne ----------

    fn note(&mut self, key: usize, t: &Kt) {
        match self.tys.get(&key) {
            None => {
                self.tys.insert(key, t.clone());
            }
            Some(old) => {
                let j = join(old, t);
                if j != *old {
                    self.tys.insert(key, j);
                    self.again = true;
                }
            }
        }
    }
    fn declare(&mut self, cx: &mut Cx, name: &str, key: usize, t: &Kt) -> usize {
        let slot = cx.slots(1);
        self.declare_at(cx, name, key, t, slot);
        slot
    }
    fn declare_at(&mut self, cx: &mut Cx, name: &str, key: usize, t: &Kt, slot: usize) {
        self.note(key, t);
        if !self.tys[&key].scalar() {
            cx.refs[slot] = true;
        }
        cx.scopes.last_mut().unwrap().push(Var { name: name.to_string(), slot, key, fixed: None });
    }
    fn var(&self, cx: &Cx, n: &str) -> Option<(usize, Kt)> {
        let v = cx.find(n)?;
        Some((v.slot, v.fixed.clone().unwrap_or_else(|| self.tys.get(&v.key).cloned().unwrap_or(Kt::Dyn))))
    }
    // Kompiluje, aż typy zmiennych przestaną się zmieniać.
    fn fix<X>(&mut self, mut go: impl FnMut(&mut Self) -> X) -> X {
        self.tys.clear();
        loop {
            self.again = false;
            let x = go(self);
            if !self.again {
                return x;
            }
        }
    }
    fn scoped<X>(&mut self, cx: &mut Cx, go: impl FnOnce(&mut Self, &mut Cx) -> X) -> X {
        let d = cx.depth;
        cx.scopes.push(vec![]);
        let x = go(self, cx);
        cx.scopes.pop();
        cx.depth = d;
        x
    }

    // ---------- typy ----------

    fn flatten(&mut self, t: &TypeExpr) -> (String, &'static [Expr]) {
        let k = t as *const TypeExpr as usize;
        if let Some((b, c)) = self.flat.get(&k) {
            return (b.clone(), c);
        }
        let (b, c) = self.env.flatten(t);
        let c: &'static [Expr] = Box::leak(c.into_boxed_slice());
        self.flat.insert(k, (b.clone(), c));
        (b, c)
    }

    fn kt_of(&self, t: &TypeExpr) -> Kt {
        self.kt_d(t, 0)
    }
    fn kt_d(&self, t: &TypeExpr, depth: usize) -> Kt {
        let alts = t.alts();
        if alts.len() != 1 || depth > 20 {
            return Kt::Dyn;
        }
        let TypeExpr::Name { name, args, .. } = alts[0] else { return Kt::Dyn };
        match name.as_str() {
            "Int" => Kt::Int,
            "Float" => Kt::Float,
            "Bool" => Kt::Bool,
            "String" => Kt::Str,
            "Bytes" => Kt::Bytes,
            "List" => Kt::list(args.first().map_or(Kt::Dyn, |a| self.kt_d(a, depth + 1))),
            n => match self.env.find_type(n) {
                Some((d, _)) => match &d.body {
                    TypeBody::Record(_) => self.names.get(n).map_or(Kt::Dyn, |n| Kt::Rec(n)),
                    TypeBody::Rhs(ts) if ts.len() == 1 && self.env.is_refine(&ts[0]) => self.kt_d(&ts[0], depth + 1),
                    _ => Kt::Dyn,
                },
                None => Kt::Dyn,
            },
        }
    }
    // Sprawdzenie wartości typu kt nic by nie zmieniło.
    fn trusted(&self, t: &TypeExpr, kt: &Kt) -> bool {
        self.trusted_d(t, kt, 0)
    }
    fn trusted_d(&self, t: &TypeExpr, kt: &Kt, depth: usize) -> bool {
        let alts = t.alts();
        if *kt == Kt::Never {
            return true;
        }
        if alts.len() != 1 || depth > 20 {
            return false;
        }
        let TypeExpr::Name { name, args, cond: None, .. } = alts[0] else { return false };
        match (name.as_str(), kt) {
            ("Int", Kt::Int) | ("Float", Kt::Float) | ("Bool", Kt::Bool) | ("String", Kt::Str) | ("Bytes", Kt::Bytes) => true,
            ("List", Kt::List(e)) => args.first().is_none_or(|a| self.trusted_d(a, e, depth + 1)),
            (n, kt) => match self.env.find_type(n) {
                Some((d, _)) => match &d.body {
                    TypeBody::Record(_) => *kt == self.kt_of(t),
                    TypeBody::Rhs(ts) if ts.len() == 1 && self.env.is_refine(&ts[0]) => self.trusted_d(&ts[0], kt, depth + 1),
                    _ => false,
                },
                None => false,
            },
        }
    }

    fn leaf(&mut self, t: &TypeExpr) -> Leaf {
        let mut l = Leaf::default();
        self.leaf_in(t, &mut l, 0);
        l
    }
    fn leaf_in(&mut self, t: &TypeExpr, l: &mut Leaf, depth: usize) {
        for a in t.alts() {
            let TypeExpr::Name { name, cond, .. } = a else { continue };
            if cond.is_some() || depth > 20 {
                l.more = true;
                continue;
            }
            if let Some(p) = prim(name) {
                l.prims.push(p);
            } else if let Some((_, vs)) = BUILTIN_UNIONS.iter().find(|(u, _)| u == name) {
                l.names.extend(vs.iter());
            } else if BUILTIN_RECORDS.iter().any(|(r, _)| r == name) {
                let n = self.intern(name);
                l.names.push(n);
            } else if let Some((d, _)) = self.env.find_type(name) {
                match &d.body {
                    TypeBody::Record(_) => {
                        let n = self.intern(name);
                        l.names.push(n);
                    }
                    TypeBody::Rhs(ts) => {
                        for t in ts {
                            match t {
                                TypeExpr::Name { name: n, .. } if !self.env.is_type(n) => {
                                    let n = self.intern(n);
                                    l.names.push(n);
                                }
                                t => self.leaf_in(t, l, depth + 1),
                            }
                        }
                    }
                }
            } else if self.env.variants.contains_key(name) && !self.env.is_type(name) {
                let n = self.intern(name);
                l.names.push(n);
            } else {
                l.more = true;
            }
        }
    }

    fn is_test(&mut self, t: &TypeExpr, cx: &mut Cx) -> IsT {
        IsT { leaf: self.leaf(t), ty: self.ty(t, cx) }
    }

    fn ty(&mut self, t: &TypeExpr, cx: &mut Cx) -> Tx {
        match t {
            TypeExpr::Union(xs) => {
                let a: Vec<Tx> = xs.iter().map(|x| self.ty(x, cx)).collect();
                if a.iter().all(|x| matches!(x, Tx::S(_))) {
                    return Tx::S(rt::tunion(a.iter().map(|x| x.get(&[])).collect()));
                }
                Tx::D(Box::new(move |f| rt::tunion(a.iter().map(|x| x.get(f)).collect())))
            }
            TypeExpr::Name { name, args, cond, .. } => {
                let base = if let Some(p) = prim(name) {
                    Tx::S(rt::tp(p))
                } else if name == "List" {
                    match args.first().map(|a| self.ty(a, cx)) {
                        None => Tx::S(rt::tlist(rt::tany())),
                        Some(Tx::S(e)) => Tx::S(rt::tlist(e)),
                        Some(e) => Tx::D(Box::new(move |f| rt::tlist(e.get(f)))),
                    }
                } else if name == "Map" {
                    let mut a = args.iter().map(|a| self.ty(a, cx)).collect::<Vec<_>>().into_iter();
                    let mut n = || a.next().unwrap_or_else(|| Tx::S(rt::tany()));
                    match (n(), n()) {
                        (Tx::S(k), Tx::S(v)) => Tx::S(rt::tmap(k, v)),
                        (k, v) => Tx::D(Box::new(move |f| rt::tmap(k.get(f), v.get(f)))),
                    }
                } else if CAPS.contains(&name.as_str()) {
                    Tx::S(rt::tcap(self.intern(name)))
                } else if self.env.is_type(name) {
                    Tx::S(rt::tref(self.intern(name)))
                } else if self.env.variants.contains_key(name) {
                    Tx::S(rt::tvar(self.intern(name)))
                } else {
                    Tx::S(rt::tany())
                };
                let Some(c) = cond else { return base };
                let src = self.intern(&t.to_string());
                let hints = crate::codegen_rs::hints(c);
                let mut names = type_names(t);
                names.remove(VALUE);
                let func = cx.func.take();
                let mut links = vec![];
                for l in if self.links { crate::codegen_rs::links(c) } else { vec![] } {
                    let path: Vec<&'static str> = l.path.iter().map(|f| self.intern(f)).collect();
                    let (lam, _) = self.lam(VALUE, names.clone(), &Kt::Dyn, key(l.to) ^ 1, 0, cx, |g, cx| g.ex(l.to, cx));
                    links.push((&*Box::leak(path.into_boxed_slice()), l.len, l.op, l.own, lam));
                }
                let (lam, from) = self.lam(VALUE, names, &Kt::Dyn, key(c) ^ 1, 0, cx, |g, cx| g.ex(c, cx));
                cx.func = func;
                let make = move |b: T, caps: Vec<V>| {
                    let mut hints = hints.clone();
                    if !links.is_empty() {
                        let links = links.iter().map(|(path, len, op, own, lam)| {
                            let (lam, caps) = (lam.clone(), caps.clone());
                            rt::Link { path, len: *len, op, own: *own, to: rt::Dc::new(move |x| lam.run(&caps, x)) }
                        });
                        hints.links = Some(Rc::new(links.collect()));
                    }
                    let lam = lam.clone();
                    rt::trefine(b, rt::Dc::new(move |x| lam.run(&caps, x)), src, hints)
                };
                match base {
                    Tx::S(b) if from.is_empty() => Tx::S(make(b, vec![])),
                    b => Tx::D(Box::new(move |f| make(b.get(f), from.iter().map(|s| f[*s].clone()).collect()))),
                }
            }
        }
    }

    // Sprawdzenie zmiennej z typem: najpierw szybkie, w miejscu, a gdy zawiedzie, pełne z runtime,
    // które składa komunikat. None, gdy nie ma czego sprawdzać.
    fn checker(&mut self, t: &TypeExpr, kt: &Kt, slot: usize, wh: Place, cx: &mut Cx) -> Option<Act> {
        if self.trusted(t, kt) {
            return None;
        }
        let ty = self.ty(t, cx);
        let slow = move |f: &mut [V]| -> Rr<()> {
            let t = ty.get(f);
            let w = match wh {
                Place::S(s) => Wh::S(s),
                Place::F(n, k) => Wh::Field(n, k),
            };
            // Wartość zostaje w zmiennej, bo warunek może ją czytać pod inną nazwą.
            let v = f[slot].clone();
            f[slot] = rt::conform(&t, v, &w)?;
            Ok(())
        };
        let alts = t.alts();
        if alts.len() == 1 {
            let (base, conds) = self.flatten(alts[0]);
            let mut l = Leaf::default();
            match prim(&base) {
                Some(p) => l.prims.push(p),
                None if matches!(self.env.find_type(&base), Some((TypeDecl { body: TypeBody::Record(_), .. }, _))) => {
                    let n = self.intern(&base);
                    l.names.push(n);
                }
                // Unia albo lista.
                None => {
                    if !conds.is_empty() {
                        return Some(Box::new(slow));
                    }
                    l = self.leaf(t);
                }
            }
            let at = match prim(&base) {
                Some(P::Int) => Kt::Int,
                // Int czeka na zamianę w slow, więc warunek czyta tu już Float.
                Some(P::Float) => Kt::Float,
                Some(P::Bool) => Kt::Bool,
                Some(P::String) => Kt::Str,
                Some(P::Bytes) => Kt::Bytes,
                _ => Kt::Dyn,
            };
            let func = cx.func.take();
            let cs: Vec<BoolEx> = self.scoped(cx, |g, cx| {
                cx.scopes.last_mut().unwrap().push(Var { name: VALUE.into(), slot, key: 0, fixed: Some(at) });
                conds
                    .iter()
                    .map(|c| {
                        let e = g.ex(c, cx);
                        into_bool(e)
                    })
                    .collect()
            });
            cx.func = func;
            if let [_] = cs.as_slice() {
                let c = cs.into_iter().next().unwrap();
                return Some(Box::new(move |f| if l.keeps(&f[slot]) && matches!(c(f), Ok(true)) { Ok(()) } else { slow(f) }));
            }
            return Some(Box::new(move |f| {
                if l.keeps(&f[slot]) && cs.iter().all(|c| matches!(c(f), Ok(true))) { Ok(()) } else { slow(f) }
            }));
        }
        let l = self.leaf(t);
        Some(Box::new(move |f| if l.keeps(&f[slot]) { Ok(()) } else { slow(f) }))
    }

    // Domknięcie z własną ramką: parametr w 0, potem kopie zmiennych z otoczenia (names).
    #[allow(clippy::too_many_arguments)]
    fn lam(
        &mut self,
        param: &str,
        names: HashSet<String>,
        pt: &Kt,
        pkey: usize,
        line: usize,
        cx: &Cx,
        body: impl FnOnce(&mut Self, &mut Cx) -> E,
    ) -> (Rc<Lam>, Vec<usize>) {
        let mut names: Vec<String> = names.into_iter().filter(|n| cx.find(n).is_some()).collect();
        names.sort();
        let mut c = Cx { func: cx.func, steps: cx.steps, lam: true, ..Cx::new(cx.file) };
        self.declare(&mut c, param, pkey, pt);
        let mut from = vec![];
        for n in &names {
            let v = cx.find(n).unwrap();
            from.push(v.slot);
            let s = c.slots(1);
            c.refs[s] = true;
            c.scopes[0].push(Var { name: n.clone(), slot: s, key: v.key, fixed: v.fixed.clone() });
        }
        // Parametr przesłania zmienną o tej samej nazwie.
        let p = c.scopes[0].remove(0);
        c.scopes[0].push(p);
        c.scopes.push(vec![]);
        let e = body(self, &mut c);
        let clean = c.dirty(0, c.max);
        (Rc::new(Lam { n: c.max, body: into_v(e), clean, at: self.spot(line, cx) }), from)
    }

    // ---------- instrukcje ----------

    fn spot(&mut self, line: usize, cx: &Cx) -> At {
        let func = cx.func?;
        if let Some(at) = self.spots.get(&(func, line)) {
            return Some(at);
        }
        let code = self.texts.get(cx.file).and_then(|t| t.get(line.checked_sub(1)?)).map_or("", |s| s.trim());
        let at = Box::leak(Box::new(rt::Spot { func, file: cx.file, line, code: self.intern(code) }));
        self.spots.insert((func, line), at);
        Some(at)
    }
    // Miejsce pierwszej instrukcji bloku.
    fn head(&mut self, ss: &[Stmt], cx: &Cx) -> At {
        self.spot(ss.first()?.line(), cx)
    }

    fn block(&mut self, ss: &[Stmt], cx: &mut Cx) -> S {
        self.scoped(cx, |g, cx| {
            let v = ss.iter().map(|s| (g.stmt(s, cx), g.spot(s.line(), cx))).collect();
            steps(v)
        })
    }

    // Ciało funkcji albo lambdy jako wyrażenie. Bez return na końcu wynikiem jest Unit.
    fn body(&mut self, ss: &[Stmt], cx: &mut Cx) -> E {
        if always_returns(ss) {
            // Lambda w map i filter ma ramkę funkcji, ale błąd jeszcze z tej funkcji nie wychodzi.
            let ps = cx.params.take();
            let (e, _) = self.tail(ss, cx);
            cx.params = ps;
            return e;
        }
        cx.ret = Kt::Dyn;
        let b = ret_st(self.block(ss, cx));
        dynv(Box::new(move |f| Ok(b(f)?.unwrap_or(V::Unit))))
    }

    // Blok, który zawsze kończy się return: wartość wraca wprost, bez Option.
    // Drugi wynik: miejsce, które ma dopisać wołający. None: blok zrobił to sam albo nie ma w nim czego dopisać.
    fn tail(&mut self, ss: &[Stmt], cx: &mut Cx) -> (E, Option<End>) {
        let mut pre: Vec<(S, At)> = vec![];
        for (i, s) in ss.iter().enumerate() {
            let st = End { at: self.spot(s.line(), cx), params: cx.params };
            let (e, end) = match s {
                Stmt::Return { expr: Some(e), .. } => {
                    let e = self.ex(e, cx);
                    let safe = matches!(e.k, K::Const(_) | K::Var { .. } | K::Path { .. });
                    (e, (!safe).then_some(st))
                }
                Stmt::Return { expr: None, .. } => (konst(Kt::Dyn, V::Unit), None),
                Stmt::If { cond, then, els, .. }
                    if always_returns(then) && els.as_ref().is_none_or(|e| always_returns(e)) =>
                {
                    let c = self.ex(cond, cx);
                    let a = self.scoped(cx, |g, cx| g.tail(then, cx));
                    let b = match els {
                        Some(e) => self.scoped(cx, |g, cx| g.tail(e, cx)),
                        None => self.tail(&ss[i + 1..], cx),
                    };
                    (choose(into_bool(c), a, b, st), None)
                }
                Stmt::Match { subjects, arms, line } if arms.iter().all(|a| always_returns(&a.body)) => {
                    let (m, t) = self.matching(subjects, arms, *line, st, cx, |g, b, cx| {
                        let (e, end) = g.scoped(cx, |g, cx| g.tail(b, cx));
                        (e.t.clone(), into_v(e), end)
                    });
                    (any(t, m), None)
                }
                s => {
                    let x = self.stmt(s, cx);
                    pre.push((x, st.at));
                    continue;
                }
            };
            if pre.is_empty() {
                return (e, end);
            }
            let first = End { at: pre[0].1, ..st };
            let e = match (steps(pre), e.t.clone()) {
                (S::A(a), Kt::Int) => int(then(a, first, into_int(e), end)),
                (S::A(a), Kt::Float) => float(then(a, first, into_float(e), end)),
                (S::A(a), Kt::Bool) => boolean(then(a, first, into_bool(e), end)),
                (S::A(a), t) => any(t, then(a, first, into_v(e), end)),
                (S::R(r), t) => {
                    let t = join(&t, &cx.ret);
                    let x = into_v(e);
                    any(t, Box::new(move |f| {
                        let r = r(f);
                        match first.on(r, f)? {
                            Some(v) => Ok(v),
                            None => {
                                let r = x(f);
                                if let Some(end) = end { end.on(r, f) } else { r }
                            }
                        }
                    }))
                }
            };
            return (e, None);
        }
        unreachable!("{}", tr("a block without return at the end", "blok bez return na końcu"))
    }

    fn stmt(&mut self, s: &Stmt, cx: &mut Cx) -> S {
        match s {
            Stmt::Set { name, is_var, expr, .. } => {
                let e = self.ex(expr, cx);
                let slot = match cx.find(name) {
                    Some(v) if !*is_var => {
                        let (slot, key) = (v.slot, v.key);
                        self.note(key, &e.t);
                        if !self.tys[&key].scalar() {
                            cx.refs[slot] = true;
                        }
                        slot
                    }
                    _ => self.declare(cx, name, s as *const Stmt as usize, &e.t),
                };
                S::A(store(e, slot))
            }
            Stmt::Return { expr, .. } => {
                let e = match expr {
                    Some(e) => self.ex(e, cx),
                    None => konst(Kt::Dyn, V::Unit),
                };
                cx.ret = join(&cx.ret, &e.t);
                let x = into_v(e);
                S::R(Box::new(move |f| Ok(Some(x(f)?))))
            }
            Stmt::Expr { expr, .. } if cx.steps => S::A(self.assertion(expr, cx)),
            Stmt::Expr { expr, .. } => {
                let x = into_v(self.ex(expr, cx));
                S::A(Box::new(move |f| {
                    x(f)?;
                    Ok(())
                }))
            }
            Stmt::If { cond, then, els, .. } => {
                let c = into_bool(self.ex(cond, cx));
                let a = self.block(then, cx);
                let b = els.as_ref().map(|e| self.block(e, cx));
                let (at, bt) = (self.head(then, cx), els.as_ref().and_then(|e| self.head(e, cx)));
                match (a, b) {
                    (S::A(a), None) => S::A(Box::new(move |f| if c(f)? { on(a(f), at) } else { Ok(()) })),
                    (S::A(a), Some(S::A(b))) => S::A(Box::new(move |f| if c(f)? { on(a(f), at) } else { on(b(f), bt) })),
                    (S::R(a), None) => S::R(Box::new(move |f| if c(f)? { on(a(f), at) } else { Ok(None) })),
                    (a, b) => {
                        let (a, b) = (ret_st(a), ret_st(b.unwrap_or_else(|| S::A(seq(vec![])))));
                        S::R(Box::new(move |f| if c(f)? { on(a(f), at) } else { on(b(f), bt) }))
                    }
                }
            }
            Stmt::While { cond, body, .. } => {
                let c = into_bool(self.ex(cond, cx));
                let (b, cl) = self.looped(cx, |g, cx| g.block(body, cx));
                let at = self.head(body, cx);
                match b {
                    S::A(b) => S::A(Box::new(move |f| {
                        while c(f)? {
                            on(b(f), at)?;
                            clean(f, &cl);
                        }
                        Ok(())
                    })),
                    S::R(b) => S::R(Box::new(move |f| {
                        while c(f)? {
                            if let Some(v) = on(b(f), at)? {
                                return Ok(Some(v));
                            }
                            clean(f, &cl);
                        }
                        Ok(None)
                    })),
                }
            }
            Stmt::For { var, iter, body, .. } => {
                if let Some((m, tried)) = iter.lines_call() {
                    return self.for_lines(s, var, m, tried, body, cx);
                }
                let it = self.ex(iter, cx);
                let et = it.t.elem();
                let it = into_v(it);
                let d = cx.depth;
                let (b, cl) = self.looped(cx, |g, cx| {
                    g.scoped(cx, |g, cx| {
                        g.declare(cx, var, s as *const Stmt as usize, &et);
                        g.block(body, cx)
                    })
                });
                let at = self.head(body, cx);
                let b = match b {
                    S::R(b) => {
                        return S::R(Box::new(move |f| {
                            let xs = rt::iter_(it(f)?)?;
                            for x in xs.iter() {
                                f[d] = x.clone();
                                if let Some(v) = on(b(f), at)? {
                                    return Ok(Some(v));
                                }
                                clean(f, &cl);
                            }
                            Ok(None)
                        }));
                    }
                    S::A(b) => b,
                };
                S::A(Box::new(move |f| {
                    let xs = rt::iter_(it(f)?)?;
                    for x in xs.iter() {
                        f[d] = x.clone();
                        on(b(f), at)?;
                        clean(f, &cl);
                    }
                    Ok(())
                }))
            }
            Stmt::Match { subjects, arms, line } => {
                let act = std::cell::Cell::new(true);
                let st = End { at: self.spot(*line, cx), params: None };
                let (m, _) = self.matching(subjects, arms, *line, st, cx, |g, b, cx| {
                    let s = g.block(b, cx);
                    if matches!(s, S::R(_)) {
                        act.set(false);
                    }
                    (Kt::Dyn, ret_st(s), Some(End { at: g.head(b, cx), params: None }))
                });
                if act.get() {
                    return S::A(Box::new(move |f| {
                        m(f)?;
                        Ok(())
                    }));
                }
                S::R(m)
            }
        }
    }

    // `for line in x.lines(...)` i `for chunk in x.chunks(...)`: pamięć nie zależy od długości pliku.
    fn for_lines(&mut self, s: &Stmt, var: &str, m: &Expr, tried: bool, body: &[Stmt], cx: &mut Cx) -> S {
        let ExprKind::Method { obj, name, args, .. } = &m.kind else { unreachable!() };
        let name = self.intern(name);
        let chunks = name == "chunks";
        let items: Vec<&Expr> = std::iter::once(&**obj).chain(args.iter().map(|a| &a.value)).collect();
        let (items, _) = self.items(&items, cx);
        let names: Vec<Option<&'static str>> = args.iter().map(|a| a.name.as_ref().map(|n| self.intern(n))).collect();
        let line = m.line;
        if tried {
            cx.ret = Kt::Dyn;
            cx.catch = true;
        }
        let leave = if cx.lam { Ctl::Tried } else { Ctl::Ret };
        let open = move |f: &mut [V]| -> Rr<rt::Lines> {
            let mut vals = items.eval(f)?.into_iter();
            let o = vals.next().unwrap();
            let (mut pos, mut named) = (vec![], vec![]);
            for (n, v) in names.iter().zip(vals) {
                match n {
                    Some(n) => named.push((*n, v)),
                    None => pos.push(v),
                }
            }
            match rt::lines_open(o, name, pos, named, line)? {
                Err(v) if tried => Err(leave(v)),
                r => Ok(rt::for_lines(r)?),
            }
        };
        let next = move |xs: &mut rt::Lines| -> Rr<Option<V>> {
            Ok(if chunks { xs.chunk()?.map(V::Bytes) } else { xs.next()?.map(V::Str) })
        };
        let d = cx.depth;
        let (b, cl) = self.looped(cx, |g, cx| {
            g.scoped(cx, |g, cx| {
                g.declare(cx, var, s as *const Stmt as usize, if chunks { &Kt::Bytes } else { &Kt::Str });
                g.block(body, cx)
            })
        });
        let at = self.head(body, cx);
        match b {
            S::A(b) => S::A(Box::new(move |f| {
                let mut xs = open(f)?;
                while let Some(x) = next(&mut xs)? {
                    f[d] = x;
                    on(b(f), at)?;
                    clean(f, &cl);
                }
                Ok(())
            })),
            S::R(b) => S::R(Box::new(move |f| {
                let mut xs = open(f)?;
                while let Some(x) = next(&mut xs)? {
                    f[d] = x;
                    if let Some(v) = on(b(f), at)? {
                        return Ok(Some(v));
                    }
                    clean(f, &cl);
                }
                Ok(None)
            })),
        }
    }

    // Ciało pętli i zmienne, które trzeba wyczyścić po każdym obrocie, żeby stara wartość nie
    // trzymała referencji i nie wymuszała kopii.
    fn looped<X>(&mut self, cx: &mut Cx, go: impl FnOnce(&mut Self, &mut Cx) -> X) -> (X, Vec<usize>) {
        let (d, max) = (cx.depth, cx.max);
        cx.max = d;
        let x = go(self, cx);
        let cl = cx.dirty(d, cx.max);
        cx.max = cx.max.max(max);
        (x, cl)
    }

    fn matching<X: 'static>(
        &mut self,
        subjects: &[Expr],
        arms: &[Arm],
        line: usize,
        st: End,
        cx: &mut Cx,
        mut arm_body: impl FnMut(&mut Self, &[Stmt], &mut Cx) -> (Kt, Fun<X>, Option<End>),
    ) -> (Fun<X>, Kt) {
        let from = cx.depth;
        let mut pre: Vec<(Act, At)> = vec![];
        let mut subs: Vec<(usize, Kt)> = vec![];
        for sub in subjects {
            let e = self.ex(sub, cx);
            let t = e.t.clone();
            if let K::Var { slot, mv: false } = e.k {
                subs.push((slot, t));
                continue;
            }
            let slot = cx.slots(1);
            cx.refs[slot] |= !t.scalar();
            pre.push((store(e, slot), self.spot(sub.line, cx)));
            subs.push((slot, t));
        }
        let tmps: Vec<usize> = (from..cx.depth).collect();
        struct Compiled<X> {
            tests: Vec<(usize, Pt)>,
            // Skąd, dokąd i czy to wzorzec Float: `Float f` przyjmuje też Int.
            binds: Vec<(usize, Vec<usize>, usize, bool)>,
            body: Fun<X>,
            end: Option<End>,
        }
        let mut out: Vec<Compiled<X>> = vec![];
        let mut t = Kt::Never;
        for arm in arms {
            let wild = arm.pats.len() == 1 && matches!(arm.pats[0], Pat::Wild);
            let mut tests = vec![];
            let mut found: Vec<(&str, usize, usize, Vec<usize>, Kt)> = vec![];
            if !wild {
                for (p, (slot, st)) in arm.pats.iter().zip(&subs) {
                    let pt = self.pat(p, st, cx, *slot, &mut vec![], &mut found);
                    if !matches!(pt, Pt::Any) {
                        tests.push((*slot, pt));
                    }
                }
            }
            let (binds, (bt, body, end)) = self.scoped(cx, |g, cx| {
                let mut binds = vec![];
                for (n, key, slot, path, kt) in found {
                    let to = g.declare(cx, n, key, &kt);
                    binds.push((slot, path, to, kt == Kt::Float));
                }
                (binds, arm_body(g, &arm.body, cx))
            });
            t = join(&t, &bt);
            out.push(Compiled { tests, binds, body, end });
        }
        cx.depth = from;
        let pre = seq(pre);
        let file = cx.file;
        let run: Fun<X> = Box::new(move |f| {
            let r = pre(f);
            st.on(r, f)?;
            for a in &out {
                if !a.tests.iter().all(|(s, p)| p.test(f, &f[*s])) {
                    continue;
                }
                for (s, path, to, fl) in &a.binds {
                    let mut v = f[*s].clone();
                    for i in path {
                        v = rt::idx(&v, *i);
                    }
                    f[*to] = if *fl { rt::widen(v) } else { v };
                }
                // Dalej wartość żyje tylko w powiązanych nazwach.
                clean(f, &tmps);
                let r = (a.body)(f);
                return if let Some(end) = a.end { end.on(r, f) } else { r };
            }
            Err(st.out(rt::nomatch(subs.iter().map(|(s, _)| f[*s].clone()).collect(), file, line), f))
        });
        (run, t)
    }

    fn pat<'p>(
        &mut self,
        p: &'p Pat,
        t: &Kt,
        cx: &mut Cx,
        slot: usize,
        path: &mut Vec<usize>,
        binds: &mut Vec<(&'p str, usize, usize, Vec<usize>, Kt)>,
    ) -> Pt {
        let k = p as *const Pat as usize;
        match p {
            Pat::Wild => Pt::Any,
            Pat::Str(s) => Pt::Str(self.intern(s)),
            Pat::Bind(n) => {
                binds.push((n, k, slot, path.clone(), t.clone()));
                Pt::Any
            }
            Pat::List(ps) => {
                let et = t.elem();
                let mut v = vec![];
                for (i, p) in ps.iter().enumerate() {
                    path.push(i);
                    v.push(self.pat(p, &et, cx, slot, path, binds));
                    path.pop();
                }
                Pt::List(v)
            }
            Pat::Name { name, bind } => {
                let mut bt = t.clone();
                let pt = if self.env.is_type(name) {
                    let te = named(name);
                    if bt == Kt::Dyn {
                        bt = self.kt_of(te);
                    }
                    if self.env.flatten(te).0 == "Float" {
                        bt = Kt::Float;
                    }
                    Pt::Is(self.is_test(te, cx))
                } else if self.env.variants.contains_key(name) {
                    Pt::Var(self.intern(name))
                } else {
                    Pt::Any
                };
                if let Some(b) = bind {
                    binds.push((b, k, slot, path.clone(), bt));
                }
                pt
            }
        }
    }

    // ---------- wyrażenia ----------

    fn ex(&mut self, e: &Expr, cx: &mut Cx) -> E {
        if let Some((at, op)) = self.mutant {
            if at == key(e) {
                match (&e.kind, op) {
                    (ExprKind::Int(n), _) => return konst(Kt::Int, V::Int(*n + 1)),
                    (ExprKind::Dec(s), _) => return konst(Kt::Dyn, rt::dec_lit(&(s.parse::<i64>().unwrap_or(0) + 1).to_string())),
                    (ExprKind::Bool(b), _) => return konst(Kt::Bool, V::Bool(!*b)),
                    (ExprKind::Not(x), _) => {
                        let x = into_bool(self.ex(x, cx));
                        return boolean(x);
                    }
                    (ExprKind::Bin { l, r, .. }, Some(op)) => return self.bin(op, l, r, cx),
                    _ => {}
                }
            }
        }
        match &e.kind {
            ExprKind::Int(n) => konst(Kt::Int, V::Int(*n)),
            ExprKind::Dec(s) => konst(Kt::Dyn, rt::dec_lit(s)),
            ExprKind::Float(s) => konst(Kt::Float, rt::float_lit(s)),
            ExprKind::Str(s) => konst(Kt::Str, rt::s(s)),
            ExprKind::Bool(b) => konst(Kt::Bool, V::Bool(*b)),
            ExprKind::Html(segs) => {
                enum Seg {
                    Lit(String),
                    X(Rf, fn(&mut String, &V) -> Result<(), rt::Ctl>),
                }
                let mut places = known_places(segs).into_iter();
                let segs: Vec<Seg> = segs
                    .iter()
                    .map(|s| match s {
                        HtmlSeg::Lit(t) => Seg::Lit(t.clone()),
                        HtmlSeg::Expr(x) => Seg::X(
                            rf(self.ex(x, cx)),
                            match places.next() {
                                Some(Spot::Text) => rt::html_part,
                                Some(Spot::Attr) => rt::html_attr,
                                Some(Spot::Url) => rt::html_url,
                                Some(Spot::Tag) | None => rt::html_tag,
                            },
                        ),
                    })
                    .collect();
                dynv(Box::new(move |f| {
                    let mut o = String::new();
                    for s in &segs {
                        match s {
                            Seg::Lit(t) => o.push_str(t),
                            Seg::X(x, put) => x.with(f, |v| Ok(put(&mut o, v)?))?,
                        }
                    }
                    Ok(V::Html(rt::Str::from(o)))
                }))
            }
            ExprKind::Ident(n) => match self.var(cx, n) {
                Some((slot, t)) => {
                    let mv = !t.scalar() && self.moves.contains(&key(e));
                    E { t, k: K::Var { slot, mv } }
                }
                // Warianty bez danych powstają w init_types, a typy mogą się kompilować wcześniej.
                None if self.env.variants.contains_key(n) => {
                    let n = self.intern(n);
                    let c = OnceCell::new();
                    dynv(Box::new(move |_| Ok(V::clone(c.get_or_init(|| rt::vsing(n))))))
                }
                None => konst(Kt::Dyn, V::Unit),
            },
            ExprKind::List(xs) if xs.len() == 1 => {
                let x = self.ex(&xs[0], cx);
                E { t: Kt::list(x.t.clone()), k: K::One(Box::new(x)) }
            }
            ExprKind::List(xs) => {
                let (items, ts) = self.items(&xs.iter().collect::<Vec<_>>(), cx);
                let t = Kt::list(ts.iter().fold(Kt::Never, |a, t| join(&a, t)));
                any(t, Box::new(move |f| Ok(rt::list(items.eval(f)?))))
            }
            ExprKind::Call { name, args } => self.call(name, args, cx),
            ExprKind::Method { obj, name, targs, args } => self.method(obj, name, targs, args, e.line, cx),
            ExprKind::Field { obj, name } => self.field(e, obj, name, cx),
            ExprKind::Bin { op, l, r } => self.bin(op, l, r, cx),
            ExprKind::Not(x) => {
                let c = into_bool(self.ex(x, cx));
                boolean(Box::new(move |f| Ok(!c(f)?)))
            }
            ExprKind::Neg(x) => {
                let x = self.ex(x, cx);
                if let K::Const(V::Int(n)) = x.k {
                    return konst(Kt::Int, V::Int(-n));
                }
                if x.t == Kt::Int {
                    let x = into_int(x);
                    return int(Box::new(move |f| Ok(-x(f)?)));
                }
                if x.t == Kt::Float {
                    let x = into_float(x);
                    return float(Box::new(move |f| Ok(0.0 - x(f)?)));
                }
                let x = into_v(x);
                dynv(Box::new(move |f| Ok(rt::neg(x(f)?)?)))
            }
            ExprKind::Is { e: x, ty, neg } => {
                let a = rf(self.ex(x, cx));
                let t = self.is_test(ty, cx);
                let neg = *neg;
                boolean(Box::new(move |f| {
                    let own = a.eval(f)?;
                    Ok(t.test(f, a.get(f, &own)) != neg)
                }))
            }
            ExprKind::As { e: x, ty, alt } => self.conv(x, ty, alt.as_deref(), cx),
            ExprKind::With { e: x, fields } => self.with(x, fields, cx),
            ExprKind::Lambda { param, body } => {
                let (lam, from) = self.lambda(e, param, body, &Kt::Dyn, cx);
                closure(lam, from)
            }
            ExprKind::Try(x) => {
                let rest = self.env.try_rest(x);
                if rest.is_empty() {
                    return self.ex(x, cx);
                }
                let t = Box::leak(Box::new(TypeExpr::Union(rest)));
                let c = into_v(self.ex(x, cx));
                let t = self.is_test(t, cx);
                cx.ret = Kt::Dyn;
                cx.catch = true;
                let leave = if cx.lam { Ctl::Tried } else { Ctl::Ret };
                dynv(Box::new(move |f| {
                    let v = c(f)?;
                    if t.test(f, &v) { Err(leave(v)) } else { Ok(v) }
                }))
            }
        }
    }

    // Lista wartości liczona w kolejności z analizy przeniesień: zmienne na końcu.
    fn items(&mut self, xs: &[&Expr], cx: &mut Cx) -> (Items, Vec<Kt>) {
        self.items_by(args_order(xs), xs, cx)
    }
    fn items_by(&mut self, order: Vec<&Expr>, xs: &[&Expr], cx: &mut Cx) -> (Items, Vec<Kt>) {
        let mut ts = vec![Kt::Dyn; xs.len()];
        let mut v = vec![];
        for x in order {
            let i = xs.iter().position(|y| std::ptr::eq(*y, x)).unwrap();
            let e = self.ex(x, cx);
            ts[i] = e.t.clone();
            v.push((i, into_v(e)));
        }
        let straight = v.iter().enumerate().all(|(k, (i, _))| k == *i);
        (Items { v, straight }, ts)
    }

    fn conv(&mut self, x: &Expr, ty: &TypeExpr, alt: Option<&Alt>, cx: &mut Cx) -> E {
        let a = into_v(self.ex(x, cx));
        let t = self.ty(ty, cx);
        let kt = self.kt_of(ty);
        let Some(alt) = alt else {
            let src = self.intern(&ty.to_string());
            return any(kt, Box::new(move |f| {
                let v = a(f)?;
                Ok(rt::as_strict(&t.get(f), v, src)?)
            }));
        };
        let (b, bt): (Ex, Kt) = match alt {
            // `as Float or 1` daje Float także z `or`.
            Alt::Value(x) if self.env.flatten(ty).0 == "Float" => {
                let e = self.ex(x, cx);
                if matches!(e.t, Kt::Int | Kt::Float) {
                    (into_v(float(into_float(e))), Kt::Float)
                } else {
                    let x = into_v(e);
                    (Box::new(move |f| Ok(rt::widen(x(f)?))), Kt::Dyn)
                }
            }
            Alt::Value(x) => {
                let e = self.ex(x, cx);
                let t = e.t.clone();
                (into_v(e), t)
            }
            Alt::Return(x) => {
                let e = match x {
                    Some(x) => self.ex(x, cx),
                    None => konst(Kt::Dyn, V::Unit),
                };
                cx.ret = join(&cx.ret, &e.t);
                cx.catch = true;
                let x = into_v(e);
                (Box::new(move |f| Err(Ctl::Ret(x(f)?))), Kt::Never)
            }
            Alt::Block(ss) => {
                let s = ret_st(self.block(ss, cx));
                let at = self.head(ss, cx);
                cx.catch = true;
                let b: Ex = Box::new(move |f| {
                    Err(match on(s(f), at)? {
                        Some(v) => Ctl::Ret(v),
                        None => rt::orblock_end(),
                    })
                });
                (b, Kt::Never)
            }
        };
        any(join(&kt, &bt), Box::new(move |f| {
            let v = a(f)?;
            let v = match &t {
                Tx::S(t) => rt::as_(t, v)?,
                t => rt::as_(&t.get(f), v)?,
            };
            match v {
                Some(v) => Ok(v),
                None => b(f),
            }
        }))
    }

    // Indeks i typ pola rekordu użytkownika.
    fn rec_field(&mut self, rec: &str, f: &str) -> Option<(usize, &'static str, &'a TypeExpr)> {
        let (d, _) = self.env.find_type(rec)?;
        let TypeBody::Record(fs) = &d.body else { return None };
        let i = fs.iter().position(|x| x.name == f)?;
        Some((i, self.intern(f), &fs[i].ty))
    }

    fn field(&mut self, e: &Expr, obj: &Expr, name: &str, cx: &mut Cx) -> E {
        let mut o = self.ex(obj, cx);
        if let (K::Var { slot, .. }, true) = (&o.k, takes(e, &self.moves)) {
            let slot = *slot;
            let known = if let Kt::Rec(r) = o.t { self.rec_field(r, name) } else { None };
            let t = known.map_or(Kt::Dyn, |(_, _, te)| self.kt_of(te));
            if !t.scalar() {
                let n = self.intern(name);
                return any(t, Box::new(move |f| Ok(rt::take_field(&mut f[slot], n)?)));
            }
        }
        let last = matches!(o.k, K::Var { .. }) && self.moves.contains(&key(e));
        if let Kt::Rec(r) = o.t {
            if let Some((i, n, te)) = self.rec_field(r, name) {
                let t = self.kt_of(te);
                match o.k {
                    K::Var { slot, .. } => {
                        let mv = last && !is_plain(self.env, te);
                        return E { t, k: K::Path { slot, path: vec![(i, n)], mv } };
                    }
                    K::Path { slot, mut path, mv: false } => {
                        path.push((i, n));
                        return E { t, k: K::Path { slot, path, mv: false } };
                    }
                    k => o.k = k,
                }
                let x = into_v(o);
                return any(t, Box::new(move |f| Ok(field_own(x(f)?, n)?)));
            }
        }
        let n = self.intern(name);
        if let K::Var { mv, .. } = &mut o.k {
            *mv = last;
        }
        match rf(o) {
            Rf::X(x) => dynv(Box::new(move |f| Ok(field_own(x(f)?, n)?))),
            r => dynv(Box::new(move |f| Ok(rt::field_ref(r.get(f, &None), n)?))),
        }
    }

    // Obie strony działania. Lewa zmienna czytana przez referencję musi zostać skopiowana, gdy
    // prawa strona ją przenosi.
    fn sides(&mut self, l: &Expr, r: &Expr, cx: &mut Cx) -> (E, E) {
        let mut a = self.ex(l, cx);
        let deferred = matches!(a.k, K::Var { mv: false, .. } | K::Path { mv: false, .. });
        if deferred && !matches!(&a.k, K::Var { .. } if a.t.scalar()) && expr_names(l).iter().any(|n| taken_in(r, n, &self.moves)) {
            a = any(a.t.clone(), into_v(a));
        }
        let b = self.ex(r, cx);
        (a, b)
    }

    fn bin(&mut self, op: &'static str, l: &Expr, r: &Expr, cx: &mut Cx) -> E {
        if op == "&&" || op == "||" {
            let a = into_bool(self.ex(l, cx));
            let b = into_bool(self.ex(r, cx));
            return boolean(if op == "&&" {
                Box::new(move |f| Ok(a(f)? && b(f)?))
            } else {
                Box::new(move |f| Ok(a(f)? || b(f)?))
            });
        }
        let (a, b) = self.sides(l, r, cx);
        let ints = a.t == Kt::Int && b.t == Kt::Int;
        // Działanie, w którym jedna strona to Float, daje Float albo błąd.
        let fl = a.t == Kt::Float || b.t == Kt::Float;
        let floats = fl && [&a.t, &b.t].iter().all(|t| matches!(t, Kt::Int | Kt::Float));
        match op {
            "==" | "!=" | "<" | "<=" | ">" | ">=" if ints => boolean(int_cmp(op, ik(a), ik(b))),
            "==" | "!=" | "<" | "<=" | ">" | ">=" if floats => boolean(float_cmp(op, fk(a), fk(b))),
            "+" | "-" | "*" | "/" if floats => float(float_op(op, fk(a), fk(b))),
            "==" | "!=" => {
                let ne = op == "!=";
                let (a, b) = (rf(a), rf(b));
                boolean(Box::new(move |f| with2(&a, &b, f, |x, y| Ok(rt::eq(x, y) != ne))))
            }
            "<" | "<=" | ">" | ">=" => {
                let (a, b) = (rf(a), rf(b));
                let ok: fn(i32) -> bool = match op {
                    "<" => |c| c < 0,
                    "<=" => |c| c <= 0,
                    ">" => |c| c > 0,
                    _ => |c| c >= 0,
                };
                boolean(Box::new(move |f| with2(&a, &b, f, |x, y| Ok(ok(rt::cmp(x, y)?)))))
            }
            _ if ints => int(int_op(op, ik(a), ik(b))),
            "+" if a.t == Kt::Str && b.t == Kt::Str => {
                let mut es = vec![];
                let mut grow = takes(l, &self.moves);
                match a.k {
                    K::Cat { es: v, grow: g } => {
                        es.extend(v);
                        grow = g;
                    }
                    k => {
                        grow |= matches!(k, K::Var { mv: true, .. } | K::Path { mv: true, .. });
                        es.push(E { t: a.t, k });
                    }
                }
                match b.k {
                    K::Cat { es: v, .. } => es.extend(v),
                    k => es.push(E { t: b.t, k }),
                }
                E { t: Kt::Str, k: K::Cat { es, grow } }
            }
            "+" => {
                let t = match (&a.t, &b.t) {
                    (Kt::List(_), Kt::List(_)) => join(&a.t, &b.t),
                    (Kt::Bytes, Kt::Bytes) => Kt::Bytes,
                    _ if fl => Kt::Float,
                    _ => Kt::Dyn,
                };
                let a = into_v(a);
                if right_first(l, r) {
                    let b = into_v(b);
                    return any(t, Box::new(move |f| {
                        let y = b(f)?;
                        vadd(a(f)?, y)
                    }));
                }
                if let K::One(x) = b.k {
                    let x = into_v(*x);
                    return any(t, Box::new(move |f| {
                        let l = a(f)?;
                        let x = x(f)?;
                        match l {
                            V::List(xs) => Ok(V::List(rt::lpush(xs, x))),
                            l => vadd(l, rt::list(vec![x])),
                        }
                    }));
                }
                let b = into_v(b);
                any(t, Box::new(move |f| {
                    let x = a(f)?;
                    vadd(x, b(f)?)
                }))
            }
            _ => {
                let (a, b) = (into_v(a), into_v(b));
                let g: fn(V, V) -> R = match op {
                    "-" => rt::sub,
                    "*" => rt::mul,
                    "/" => rt::div,
                    _ => rt::rem,
                };
                any(if fl { Kt::Float } else { Kt::Dyn }, Box::new(move |f| {
                    let x = a(f)?;
                    Ok(g(x, b(f)?)?)
                }))
            }
        }
    }

    fn with(&mut self, x: &Expr, fields: &[(String, Expr)], cx: &mut Cx) -> E {
        let items: Vec<&Expr> = std::iter::once(x).chain(fields.iter().map(|(_, v)| v)).collect();
        let d = cx.depth;
        // Podstawa w d, nowe wartości w następnych.
        cx.slots(items.len());
        let mut pre = vec![];
        let mut ts = vec![Kt::Dyn; items.len()];
        for y in args_order(&items) {
            let i = items.iter().position(|z| std::ptr::eq(*z, y)).unwrap();
            let e = self.ex(y, cx);
            ts[i] = e.t.clone();
            pre.push((store(e, d + i), self.spot(y.line, cx)));
        }
        let known: Option<(&'static str, Vec<_>)> = match ts[0] {
            Kt::Rec(r) => fields.iter().map(|(n, _)| self.rec_field(r, n)).collect::<Option<Vec<_>>>().map(|v| (r, v)),
            _ => None,
        };
        let out = if let Some((r, fs)) = known {
            let mut chk = vec![];
            for (k, (_, n, te)) in fs.iter().enumerate() {
                let at = self.spot(fields[k].1.line, cx);
                chk.extend(self.checker(te, &ts[k + 1], d + k + 1, Place::F(r, n), cx).map(|c| (c, at)));
            }
            let set: Vec<(usize, &'static str)> = fs.iter().map(|(i, n, _)| (*i, *n)).collect();
            let (pre, chk) = (seq(pre), seq(chk));
            any(ts[0].clone(), Box::new(move |f| {
                pre(f)?;
                chk(f)?;
                let V::Rec(mut o) = take(&mut f[d]) else { ice(&f[d]) };
                let obj = Rc::make_mut(&mut o);
                for (k, (i, n)) in set.iter().enumerate() {
                    let v = take(&mut f[d + k + 1]);
                    match obj.f.get_mut(*i) {
                        Some(p) if same(p.0, n) => p.1 = v,
                        _ => {
                            if let Some(p) = obj.f.iter_mut().find(|p| p.0 == *n) {
                                p.1 = v;
                            }
                        }
                    }
                }
                Ok(V::Rec(o))
            }))
        } else {
            let names: Vec<&'static str> = fields.iter().map(|(n, _)| self.intern(n)).collect();
            let pre = seq(pre);
            dynv(Box::new(move |f| {
                pre(f)?;
                let upd = names.iter().enumerate().map(|(k, n)| (*n, take(&mut f[d + k + 1]))).collect();
                Ok(rt::with(take(&mut f[d]), upd)?)
            }))
        };
        cx.depth = d;
        out
    }

    fn mark_lambda(&mut self, param: &str, body: &LambdaBody, cx: &Cx) {
        let mut outer = cx.names();
        outer.remove(param);
        let mut live = Live { outer: &outer, moves: &mut self.moves, look: false };
        match body {
            LambdaBody::Expr(x) => live.expr_body(x),
            LambdaBody::Block(ss) => live.body(ss),
        }
    }
    fn lambda_body(&mut self, body: &LambdaBody, cx: &mut Cx) -> E {
        match body {
            LambdaBody::Expr(x) => self.ex(x, cx),
            LambdaBody::Block(ss) => self.body(ss, cx),
        }
    }
    fn lambda(&mut self, e: &Expr, param: &str, body: &LambdaBody, pt: &Kt, cx: &mut Cx) -> (Rc<Lam>, Vec<usize>) {
        self.mark_lambda(param, body, cx);
        let mut names = expr_names(e);
        names.remove(param);
        self.lam(param, names, pt, key(e), body_line(body), cx, |g, cx| g.lambda_body(body, cx))
    }

    fn method(&mut self, obj: &Expr, name: &str, targs: &[TypeExpr], args: &[Arg], line: usize, cx: &mut Cx) -> E {
        let positional = targs.is_empty() && args.iter().all(|a| a.name.is_none());
        // threads.map(lista, lambda) liczy tu po kolei: wynik jest ten sam.
        if let ("map", [l, _]) = (name, args) {
            return self.method(&l.value, name, targs, &args[1..], line, cx);
        }
        if let (true, "map" | "filter", [a]) = (positional, name, args) {
            if let ExprKind::Lambda { param, body } = &a.value.kind {
                return self.map_filter(obj, name, &a.value, param, body, line, cx);
            }
        }
        let items: Vec<&Expr> = std::iter::once(obj).chain(args.iter().map(|a| &a.value)).collect();
        if let ("write", true, [a]) = (name, positional, args) {
            // Zmienna uprawnienia jest czytana przez referencję, bez licznika.
            let x = self.ex(&a.value, cx);
            if x.t == Kt::Str {
                let (x, o) = (rf(x), rf(self.ex(obj, cx)));
                return dynv(Box::new(move |f| {
                    with2(&x, &o, f, |x, o| match x {
                        V::Str(t) => Ok(rt::term_write(o, t, line)?),
                        v => ice(v),
                    })
                }));
            }
        }
        if let ("int", true, [a, b]) = (name, positional, args) {
            let (a, b) = (self.ex(&a.value, cx), self.ex(&b.value, cx));
            if a.t == Kt::Int && b.t == Kt::Int {
                let (a, b, o) = (into_int(a), into_int(b), rf(self.ex(obj, cx)));
                return int(Box::new(move |f| {
                    let (x, y) = (a(f)?, b(f)?);
                    o.with(f, |o| Ok(rt::rnd_int(o, x, y, line)?))
                }));
            }
        }
        let (items, ts) = self.items(&items, cx);
        let targs: Vec<Tx> = targs.iter().map(|t| self.ty(t, cx)).collect();
        let names: Vec<Option<&'static str>> = args.iter().map(|a| a.name.as_ref().map(|n| self.intern(n))).collect();
        let mname = self.intern(name);
        let t = match (name, args.len()) {
            ("read" | "read_line" | "url" | "token", 0) => Kt::Str,
            ("read_bytes" | "nonce", 0) | ("recall", 1) => Kt::Bytes,
            ("args" | "lines" | "pressed" | "held", 0) => Kt::list(Kt::Str),
            ("chunks", 0) => Kt::list(Kt::Bytes),
            ("is_open" | "needs_tls", 0) => Kt::Bool,
            ("reverse", 0) if matches!(ts[0], Kt::List(_)) => ts[0].clone(),
            ("choice", 1) => ts[1].elem(),
            _ => Kt::Dyn,
        };
        any(t, Box::new(move |f| {
            let mut vals = items.eval(f)?.into_iter();
            let o = vals.next().unwrap();
            let (mut pos, mut named) = (vec![], vec![]);
            for (n, v) in names.iter().zip(vals) {
                match n {
                    Some(n) => named.push((*n, v)),
                    None => pos.push(v),
                }
            }
            let ts = targs.iter().map(|t| t.get(f)).collect();
            Ok(rt::call(o, mname, pos, named, ts, line)?)
        }))
    }

    // map i filter z lambdą: ciało lambdy działa w ramce funkcji, bez kopii zmiennych z otoczenia.
    #[allow(clippy::too_many_arguments)]
    fn map_filter(&mut self, obj: &Expr, name: &str, le: &Expr, param: &str, body: &LambdaBody, line: usize, cx: &mut Cx) -> E {
        self.mark_lambda(param, body, cx);
        let mut o = self.ex(obj, cx);
        let mut inner = expr_names(le);
        inner.remove(param);
        // Lambda czyta zmienną, której listę map by zabrał.
        if let (ExprKind::Ident(n), K::Var { mv, .. }) = (&obj.kind, &mut o.k) {
            *mv &= !inner.contains(n);
        }
        let (ot, et) = (o.t.clone(), o.t.elem());
        let o = into_v(o);
        let mut set = HashSet::new();
        if let LambdaBody::Block(ss) = body {
            assigned(ss, &mut set);
        }
        set.remove(param);
        let d = cx.depth;
        let map = name == "map";
        let mname = self.intern(name);
        // Zmienna z otoczenia przypisywana w lambdzie zmienia się tylko w kopii.
        if set.iter().any(|n| cx.find(n).is_some()) {
            let (lam, from) = self.lam(param, inner, &et, key(le), body_line(body), cx, |g, cx| g.lambda_body(body, cx));
            let c = into_v(closure(lam, from));
            return dynv(Box::new(move |f| {
                let l = o(f)?;
                Ok(rt::call(l, mname, vec![c(f)?], vec![], vec![], line)?)
            }));
        }
        let saved = (std::mem::replace(&mut cx.ret, Kt::Never), std::mem::replace(&mut cx.catch, false));
        let ((b, bt), cl) = self.looped(cx, |g, cx| {
            g.scoped(cx, |g, cx| {
                g.declare(cx, param, key(le), &et);
                let e = g.scoped(cx, |g, cx| g.lambda_body(body, cx));
                let t = join(&e.t, &cx.ret);
                (into_v(e), t)
            })
        });
        let catch = std::mem::replace(&mut cx.catch, saved.1);
        cx.ret = saved.0;
        let at = self.spot(body_line(body), cx);
        let run = move |f: &mut [V], x: V| -> Rr<V> {
            f[d] = x;
            let r = on(b(f), at);
            let v = if catch { caught(r)? } else { r? };
            clean(f, &cl);
            Ok(v)
        };
        let no = move |l: V| -> Rr<V> { Ok(rt::call(l, mname, vec![V::Unit], vec![], vec![], line)?) };
        if !map {
            return any(if matches!(ot, Kt::List(_)) { ot } else { Kt::Dyn }, Box::new(move |f| {
                let l = o(f)?;
                let V::List(xs) = l else { return no(l) };
                let mut out = vec![];
                for x in xs.iter() {
                    if rt::bool_(run(f, x.clone())?)? {
                        out.push(x.clone());
                    }
                }
                Ok(rt::list(out))
            }));
        }
        any(Kt::list(bt), Box::new(move |f| {
            let l = o(f)?;
            let V::List(mut xs) = l else { return no(l) };
            // Lista bez innych referencji: wyniki trafiają do tej samej tablicy.
            if let Some(out) = Rc::get_mut(&mut xs) {
                for x in out.iter_mut() {
                    *x = run(f, take(x))?;
                }
                return Ok(V::List(xs));
            }
            let mut out = Vec::with_capacity(xs.len());
            for x in xs.iter() {
                out.push(run(f, x.clone())?);
            }
            Ok(rt::list(out))
        }))
    }

    fn call(&mut self, name: &str, args: &[Arg], cx: &mut Cx) -> E {
        if let Some(code) = self.fns.get(name).copied() {
            return self.call_fn(code, name, args, cx);
        }
        let items: Vec<&Expr> = args.iter().map(|a| &a.value).collect();
        if let Some((TypeDecl { body: TypeBody::Record(fs), .. }, _)) = self.env.find_type(name) {
            let exact = args.len() == fs.len()
                && fs.iter().all(|f| args.iter().filter(|a| a.name.as_deref() == Some(f.name.as_str())).count() == 1);
            if exact {
                return self.record(name, fs, args, cx);
            }
        }
        let rec = self.env.record_fields(name).is_some();
        if rec || self.env.variant_fields(name).is_some() {
            let (items, _) = self.items(&items, cx);
            let names: Vec<&'static str> = args.iter().map(|a| self.intern(a.name.as_deref().unwrap_or(""))).collect();
            let n = self.intern(name);
            let g = if rec { rt::mk } else { rt::mkv };
            return dynv(Box::new(move |f| Ok(g(n, names.iter().copied().zip(items.eval(f)?).collect())?)));
        }
        if name == RUN_MAIN {
            let (items, _) = self.items(&items, cx);
            let at = RUN_MAIN_ARGS.map(|(n, _)| args.iter().position(|a| a.name.as_deref() == Some(n)));
            return dynv(Box::new(move |f| {
                let xs = items.eval(f)?;
                let get = |i: usize, none: V| at[i].map_or(none, |k| xs[k].clone());
                Ok(rt::b_run_main(get(0, rt::list(vec![])), get(1, rt::s("")))?)
            }));
        }
        if let Some(name) = name.strip_prefix(crate::rustlib::CALL) {
            let (items, _) = self.items(&items, cx);
            let name = self.intern(name);
            return dynv(Box::new(move |f| {
                let xs = items.eval(f)?;
                match crate::rustlib::loaded(name) {
                    Some((g, errors)) => Ok(rt::rust_call(g, name, errors, &xs)?),
                    None => Err(rt::Ctl::Type(t!("{} is in Rust, and only sowa test, run and build run its code", "{} jest w Ruście, a jego kod uruchamiają tylko sowa test, run i build", name)).into()),
                }
            }));
        }
        let Some((arity, _)) = builtin_fn(name) else { return konst(Kt::Dyn, V::Unit) };
        self.builtin(name, arity, &items, cx)
    }

    fn call_fn(&mut self, code: &'static Code, name: &str, args: &[Arg], cx: &mut Cx) -> E {
        let env = self.env;
        let ps = &env.fns[name].decl().params;
        let mut to: Vec<Option<usize>> = vec![];
        let mut i = 0;
        for a in args {
            to.push(match &a.name {
                Some(n) => ps.iter().position(|p| &p.name == n),
                None => {
                    i += 1;
                    Some(i - 1).filter(|k| *k < ps.len())
                }
            });
        }
        let d = cx.slots(ps.len());
        let items: Vec<&Expr> = args.iter().map(|a| &a.value).collect();
        let mut pre: Vec<(Act, At)> = vec![];
        let mut ts: Vec<Option<Kt>> = vec![None; ps.len()];
        for x in args_order(&items) {
            let k = items.iter().position(|y| std::ptr::eq(*y, x)).unwrap();
            let Some(p) = to[k] else { continue };
            let e = self.ex(x, cx);
            ts[p] = Some(e.t.clone());
            pre.push((store(e, d + p), self.spot(x.line, cx)));
        }
        let mut chk = vec![];
        for (p, t) in ts.iter().enumerate() {
            if t.is_none() {
                pre.push((store(konst(Kt::Dyn, V::Unit), d + p), None));
            }
            if !self.trusted(&ps[p].ty, t.as_ref().unwrap_or(&Kt::Dyn)) {
                chk.push(p);
            }
        }
        cx.depth = d;
        // Pojedynczy argument to samo jego domknięcie. Miejsce wywołania dopisze instrukcja, w której ono stoi.
        let at = pre.first().and_then(|(_, at)| *at);
        let pre = seq(pre);
        let chk = chk.into_boxed_slice();
        match code.ret {
            Kt::Int => int(Box::new(move |f| {
                on(pre(f), at)?;
                code.enter(f, d, &chk, |b, w| match b {
                    Body::Int(x) => x(w),
                    _ => unreachable!(),
                })
            })),
            Kt::Bool => boolean(Box::new(move |f| {
                on(pre(f), at)?;
                code.enter(f, d, &chk, |b, w| match b {
                    Body::Bool(x) => x(w),
                    _ => unreachable!(),
                })
            })),
            Kt::Float => float(Box::new(move |f| {
                on(pre(f), at)?;
                code.enter(f, d, &chk, |b, w| match b {
                    Body::Float(x) => x(w),
                    _ => unreachable!(),
                })
            })),
            _ => any(code.ret.clone(), Box::new(move |f| {
                on(pre(f), at)?;
                code.enter(f, d, &chk, |b, w| match b {
                    Body::V(x) => x(w),
                    _ => unreachable!(),
                })
            })),
        }
    }

    fn record(&mut self, name: &str, fs: &'a [Field], args: &[Arg], cx: &mut Cx) -> E {
        let rec = self.intern(name);
        let d = cx.slots(fs.len());
        let items: Vec<&Expr> = args.iter().map(|a| &a.value).collect();
        let mut pre: Vec<(Act, At)> = vec![];
        let mut ts = vec![Kt::Dyn; fs.len()];
        let mut at = vec![None; fs.len()];
        for x in args_order(&items) {
            let k = items.iter().position(|y| std::ptr::eq(*y, x)).unwrap();
            let i = fs.iter().position(|f| Some(f.name.as_str()) == args[k].name.as_deref()).unwrap();
            let e = self.ex(x, cx);
            ts[i] = e.t.clone();
            at[i] = self.spot(x.line, cx);
            pre.push((store(e, d + i), at[i]));
        }
        let names: Vec<&'static str> = fs.iter().map(|f| self.intern(&f.name)).collect();
        for (i, fl) in fs.iter().enumerate() {
            pre.extend(self.checker(&fl.ty, &ts[i], d + i, Place::F(rec, names[i]), cx).map(|c| (c, at[i])));
        }
        cx.depth = d;
        let pre = seq(pre);
        any(Kt::Rec(rec), Box::new(move |f| {
            pre(f)?;
            let f = names.iter().enumerate().map(|(i, n)| (*n, take(&mut f[d + i]))).collect();
            Ok(V::Rec(Rc::new(Obj { n: rec, f })))
        }))
    }

    fn builtin(&mut self, name: &str, arity: usize, items: &[&Expr], cx: &mut Cx) -> E {
        match (name, items) {
            ("len", [x]) => {
                let a = rf(self.ex(x, cx));
                return int(Box::new(move |f| {
                    a.with(f, |v| match v {
                        V::List(xs) => Ok(xs.len() as i64),
                        V::Str(t) => Ok(rt::slen(t)),
                        V::Bytes(b) => Ok(b.len() as i64),
                        v => match rt::b_len(v.clone())? {
                            V::Int(n) => Ok(n),
                            v => ice(&v),
                        },
                    })
                }));
            }
            // Kolejność liczenia nie ma znaczenia: zmienne w at nie są przenoszone.
            ("at", [xs, i]) => {
                let (a, b) = self.sides(xs, i, cx);
                if a.t == Kt::Bytes && b.t == Kt::Int {
                    let (a, i) = (rf(a), into_int(b));
                    return int(Box::new(move |f| {
                        let own = a.eval(f)?;
                        let i = i(f)?;
                        match a.get(f, &own) {
                            V::Bytes(b) => Ok(rt::byte_at(b, i)?),
                            v => ice(v),
                        }
                    }));
                }
                let t = a.t.elem();
                let (a, b) = (rf(a), rf(b));
                return any(t, Box::new(move |f| {
                    with2(&a, &b, f, |xs, i| {
                        if let (V::List(xs), V::Int(i)) = (xs, i) {
                            if let Some(x) = usize::try_from(*i).ok().and_then(|i| xs.get(i)) {
                                return Ok(x.clone());
                            }
                        }
                        Ok(rt::b_at(xs.clone(), i.clone())?)
                    })
                }));
            }
            ("bit_and" | "bit_or" | "bit_xor" | "shift_left" | "shift_right", [a, b]) => {
                let (a, b) = self.sides(a, b, cx);
                if a.t == Kt::Int && b.t == Kt::Int {
                    let (a, b) = (ik(a), ik(b));
                    return int(match name {
                        "bit_and" => int2(a, b, |x, y| Ok(rt::i_bit_and(x, y)?)),
                        "bit_or" => int2(a, b, |x, y| Ok(rt::i_bit_or(x, y)?)),
                        "bit_xor" => int2(a, b, |x, y| Ok(rt::i_bit_xor(x, y)?)),
                        "shift_left" => int2(a, b, |x, y| Ok(rt::i_shift_left(x, y)?)),
                        _ => int2(a, b, |x, y| Ok(rt::i_shift_right(x, y)?)),
                    });
                }
                let g = match name {
                    "bit_and" => rt::b_bit_and,
                    "bit_or" => rt::b_bit_or,
                    "bit_xor" => rt::b_bit_xor,
                    "shift_left" => rt::b_shift_left,
                    _ => rt::b_shift_right,
                };
                let (a, b) = (into_v(a), into_v(b));
                return any(Kt::Int, Box::new(move |f| {
                    let a = a(f)?;
                    Ok(g(a, b(f)?)?)
                }));
            }
            ("min" | "max", [a, b]) => {
                let (a, b) = self.sides(a, b, cx);
                let max = name == "max";
                let real = a.t == Kt::Float || b.t == Kt::Float;
                if a.t == Kt::Int && b.t == Kt::Int {
                    let (a, b) = (ik(a), ik(b));
                    return int(if max { int2(a, b, |x, y| Ok(rt::imax(x, y))) } else { int2(a, b, |x, y| Ok(rt::imin(x, y))) });
                }
                if real && [&a.t, &b.t].iter().all(|t| matches!(t, Kt::Int | Kt::Float)) {
                    let (a, b) = (fk(a), fk(b));
                    return float(if max { float2(a, b, |x, y| Ok(rt::fmax(x, y))) } else { float2(a, b, |x, y| Ok(rt::fmin(x, y))) });
                }
                let g = if max { rt::b_max } else { rt::b_min };
                let (a, b) = (into_v(a), into_v(b));
                return any(if real { Kt::Float } else { Kt::Dyn }, Box::new(move |f| {
                    let a = a(f)?;
                    Ok(g(a, b(f)?)?)
                }));
            }
            ("to_float" | "sqrt" | "floor" | "abs", [x]) => {
                let a = self.ex(x, cx);
                if a.t == Kt::Float || a.t == Kt::Int && matches!(name, "to_float" | "sqrt") {
                    let a = into_float(a);
                    return match name {
                        "to_float" => float(a),
                        "sqrt" => float(Box::new(move |f| Ok(rt::fsqrt(a(f)?)?))),
                        "abs" => float(Box::new(move |f| Ok(a(f)?.abs()))),
                        _ => int(Box::new(move |f| Ok(rt::ffloor(a(f)?)?))),
                    };
                }
                let (t, g): (Kt, fn(V) -> R) = match name {
                    "to_float" => (Kt::Float, rt::b_to_float),
                    "sqrt" => (Kt::Float, rt::b_sqrt),
                    "abs" => (if a.t == Kt::Int { Kt::Int } else { Kt::Dyn }, rt::b_abs),
                    _ => (Kt::Int, rt::b_floor),
                };
                let a = into_v(a);
                return any(t, Box::new(move |f| Ok(g(a(f)?)?)));
            }
            ("get", [m, k]) if takes_value(m, &self.moves) => {
                let (x, name) = match &m.kind {
                    ExprKind::Field { obj, name } => (&**obj, Some(self.intern(name))),
                    _ => (*m, None),
                };
                if let K::Var { slot, .. } = self.ex(x, cx).k {
                    let k = into_v(self.ex(k, cx));
                    return dynv(Box::new(move |f| {
                        let k = k(f)?;
                        Ok(match name {
                            Some(n) => rt::field_map_take(&k, &mut f[slot], n)?,
                            None => rt::map_take(&k, &mut f[slot])?,
                        })
                    }));
                }
            }
            ("get", [m, k]) => {
                let (a, b) = self.sides(m, k, cx);
                let (a, b) = (rf(a), rf(b));
                return dynv(Box::new(move |f| with2(&a, &b, f, |m, k| Ok(rt::map_get(m, k)?))));
            }
            ("has_key", [m, k]) => {
                let (a, b) = self.sides(m, k, cx);
                let (a, b) = (rf(a), rf(b));
                return boolean(Box::new(move |f| with2(&a, &b, f, |m, k| Ok(rt::map_has(m, k)?))));
            }
            ("sort_by", [xs, f]) => {
                if let ExprKind::Lambda { param, body } = &f.kind {
                    let mut l = self.ex(xs, cx);
                    let lt = l.t.clone();
                    if let (ExprKind::Ident(n), K::Var { mv, .. }) = (&xs.kind, &mut l.k) {
                        *mv &= !expr_names(f).contains(n);
                    }
                    let (lam, from) = self.lambda(f, param, body, &lt.elem(), cx);
                    let (l, c) = (into_v(l), into_v(closure(lam, from)));
                    return any(if matches!(lt, Kt::List(_)) { lt } else { Kt::Dyn }, Box::new(move |f| {
                        let xs = l(f)?;
                        Ok(rt::b_sort_by(xs, c(f)?)?)
                    }));
                }
            }
            _ => {}
        }
        let (args, ts) = self.items_by(call_order(name, items), items, cx);
        let t = match name {
            "to_string" | "to_json" | "trim" | "lower" | "upper" | "remove" | "drop_prefix" | "pad_left" | "join" | "char" | "to_hex" | "password_hash" => Kt::Str,
            "len" => Kt::Int,
            "has_key" | "starts_with" | "contains" | "matches" | "only_digits" | "nip_checksum_ok" | "valid_email" | "password_matches" => Kt::Bool,
            "segments" | "split" | "chars" => Kt::list(Kt::Str),
            "bytes" | "to_bytes" | "slice" => Kt::Bytes,
            "distinct" if matches!(ts.first(), Some(Kt::List(_))) => ts[0].clone(),
            "replace_at" => match &ts[0] {
                Kt::List(t) => Kt::list(join(t, &ts[2])),
                t => t.clone(),
            },
            _ => Kt::Dyn,
        };
        let one: Option<fn(V) -> R> = match name {
            "segments" => Some(rt::b_segments),
            "parse_int" => Some(rt::b_parse_int),
            "parse_ints" => Some(rt::b_parse_ints),
            "parse_money" => Some(rt::b_parse_money),
            "parse_date" => Some(rt::b_parse_date),
            "to_string" => Some(rt::b_to_string),
            "to_json" => Some(rt::b_to_json),
            "sum" => Some(rt::b_sum),
            "distinct" => Some(rt::b_distinct),
            "len" => Some(rt::b_len),
            "trim" => Some(rt::b_trim),
            "only_digits" => Some(rt::b_only_digits),
            "nip_checksum_ok" => Some(rt::b_nip_checksum_ok),
            "valid_email" => Some(rt::b_valid_email),
            "lower" => Some(rt::b_lower),
            "upper" => Some(rt::b_upper),
            "chars" => Some(rt::b_chars),
            "char" => Some(rt::b_char),
            "parse_float" => Some(rt::b_parse_float),
            "keys" => Some(rt::b_keys),
            "values" => Some(rt::b_values),
            "bytes" => Some(rt::b_bytes),
            "to_bytes" => Some(rt::b_to_bytes),
            "to_text" => Some(rt::b_to_text),
            "to_hex" => Some(rt::b_to_hex),
            _ => None,
        };
        let two: Option<fn(V, V) -> R> = match name {
            "round" => Some(rt::b_round),
            "sort_by" => Some(rt::b_sort_by),
            "remove" => Some(rt::b_remove),
            "drop_prefix" => Some(rt::b_drop_prefix),
            "starts_with" => Some(rt::b_starts_with),
            "contains" => Some(rt::b_contains),
            "matches" => Some(rt::b_matches),
            "password_hash" => Some(rt::b_password_hash),
            "password_matches" => Some(rt::b_password_matches),
            "at" => Some(rt::b_at),
            "join" => Some(rt::b_join),
            "split" => Some(rt::b_split),
            "to_money" => Some(rt::b_to_money),
            "get" => Some(rt::b_get),
            "drop_key" => Some(rt::b_drop_key),
            "has_key" => Some(rt::b_has_key),
            "group_by" => Some(rt::b_group_by),
            _ => None,
        };
        let three: Option<fn(V, V, V) -> R> = match name {
            "pad_left" => Some(rt::b_pad_left),
            "put" => Some(rt::b_put),
            "replace_at" => Some(rt::b_replace_at),
            "slice" => Some(rt::b_slice),
            _ => None,
        };
        if name == "empty_map" {
            return any(t, Box::new(|_| Ok(rt::b_empty_map()?)));
        }
        debug_assert!(one.is_some() as usize + two.is_some() as usize * 2 + three.is_some() as usize * 3 == arity);
        // Argumenty bez listy na stercie, bo put i get bywają w najgorętszej pętli.
        let mut v = args.v.into_iter();
        let mut n = || v.next().unwrap_or_else(|| (arity, Box::new(|_: &mut [V]| Ok(V::Unit))));
        match (one, two, three) {
            (Some(g), _, _) => {
                let (_, x) = n();
                any(t, Box::new(move |f| Ok(g(x(f)?)?)))
            }
            (_, Some(g), _) => {
                let ((i, x), (_, y)) = (n(), n());
                any(t, Box::new(move |f| {
                    let a = x(f)?;
                    let b = y(f)?;
                    Ok(if i == 0 { g(a, b) } else { g(b, a) }?)
                }))
            }
            (_, _, Some(g)) => {
                let ((i, x), (j, y), (k, z)) = (n(), n(), n());
                any(t, Box::new(move |f| {
                    let mut a = [V::Unit, V::Unit, V::Unit];
                    a[i % 3] = x(f)?;
                    a[j % 3] = y(f)?;
                    a[k % 3] = z(f)?;
                    let [a, b, c] = a;
                    Ok(g(a, b, c)?)
                }))
            }
            _ => konst(t, V::Unit),
        }
    }

    // ---------- program ----------

    fn program(&mut self) {
        let env = self.env;
        for (name, (d, _)) in &env.types {
            self.intern(name);
            if let TypeBody::Record(fs) = &d.body {
                for f in fs {
                    self.intern(&f.name);
                }
            }
        }
        for (name, info) in &env.fns {
            let d = info.decl();
            let ret = match (&d.ret, info.body()) {
                (Some(r), Some(b)) if always_returns(b) => self.kt_of(r),
                _ => Kt::Dyn,
            };
            let code = Code { name: self.intern(name), np: d.params.len(), ret, comp: OnceCell::new() };
            self.fns.insert(name.clone(), Box::leak(Box::new(code)));
            if let Some(b) = info.body() {
                Live { outer: &HashSet::new(), moves: &mut self.moves, look: false }.body(b);
                for p in &d.params {
                    // Pola żądania to teksty z zewnątrz, po jednym komplecie na żądanie, więc mogą zostać wszystkie.
                    let ty = env.flatten(&p.ty).0;
                    let web = ty == "HttpRequest" || ty == "Request";
                    let fs = match env.find_type(&ty).map(|(d, _)| &d.body) {
                        Some(TypeBody::Record(fs)) => &fs[..],
                        _ => &[],
                    };
                    let plain = |f: &str| web || fs.iter().any(|x| x.name == f && is_plain(env, &x.ty));
                    keep_seen(b, &p.name, plain, &mut self.moves);
                    if !names_any(&p.ty, &self.secrets) {
                        continue;
                    }
                    let secret = |f: &str| fs.iter().any(|x| x.name == f && is_secret_text(env, &x.ty));
                    let rest = fs.iter().any(|x| secret(&x.name));
                    keep_secret(b, &p.name, is_secret_text(env, &p.ty), rest, secret, &mut self.moves);
                }
            }
        }
        self.types();
        self.links = false;
        for (name, info) in &env.fns {
            let Some(body) = info.body() else { continue };
            let (decl, file) = match info.imp {
                Some((d, f)) => (d, &f.path),
                None => (info.decl(), &info.spec.unwrap().1.path),
            };
            let text = &info.imp.or(info.spec).unwrap().1.text;
            let file = self.intern(file);
            self.texts.entry(file).or_insert_with(|| text.lines().collect());
            let comp = self.fix(|g| g.function(name, decl, body, file));
            let _ = self.fns[name].comp.set(comp);
        }
    }

    fn function(&mut self, name: &str, d: &FnDecl, body: &[Stmt], file: &'static str) -> Comp {
        let code = self.fns[name];
        let mut c = Cx { func: Some(code.name), ..Cx::new(file) };
        let cx = &mut c;
        let mut checks = vec![];
        for p in &d.params {
            let kt = self.kt_of(&p.ty);
            self.declare(cx, &p.name, p as *const Param as usize, &kt);
        }
        // Typ parametru widzi tylko wcześniejsze parametry, a wszystkie mają już swoje miejsca.
        for (i, p) in d.params.iter().enumerate() {
            let wh = self.intern(&format!("{}: parameter {}", name, p.name));
            let later = cx.scopes[0].split_off(i);
            checks.push(self.checker(&p.ty, &Kt::Dyn, i, Place::S(wh), cx));
            cx.scopes[0].extend(later);
        }
        // Warunek wyniku czyta parametry z wejścia. Kopia jest potrzebna, gdy ciało je zmienia.
        let mut copies: Vec<(usize, usize)> = vec![];
        let mut seen: Vec<Var> = vec![];
        if let Some(r) = &d.ret {
            let used = type_names(r);
            let mut set = HashSet::new();
            assigned(body, &mut set);
            for (i, p) in d.params.iter().enumerate().filter(|(_, p)| used.contains(&p.name)) {
                let mut slot = i;
                if set.contains(&p.name) || taken_any(body, &p.name, &self.moves) {
                    slot = cx.slots(1);
                    cx.refs[slot] = true;
                    copies.push((i, slot));
                }
                let kt = self.kt_of(&p.ty);
                seen.push(Var { name: p.name.clone(), slot, key: 0, fixed: Some(kt) });
            }
        }
        let mut secret = false;
        let params: Vec<_> = d.params.iter().map(|p| {
            let arg: fn(V) -> rt::Arg = if CAPS.contains(&self.env.flatten(&p.ty).0.as_str()) {
                |_| rt::Arg::Cap
            } else if !names_any(&p.ty, &self.secrets) {
                rt::Arg::Data
            } else {
                secret = true;
                if self.env.is_secret(&p.ty) { rt::Arg::Secret } else { rt::Arg::Holds }
            };
            (self.intern(&p.name), arg)
        }).collect();
        cx.params = Some(Params { all: Box::leak(params.into_boxed_slice()), secret });
        let decl = End { at: self.spot(d.line, cx), params: cx.params };
        // Bez return na końcu wynikiem jest Unit, a typu wyniku nikt nie sprawdza.
        let (mut e, mut st) = (None, None);
        let end;
        let mut t = Kt::Dyn;
        if always_returns(body) {
            let (x, at) = self.scoped(cx, |g, cx| g.tail(body, cx));
            t = join(&x.t, &cx.ret);
            (e, end) = (Some(x), at);
        } else {
            st = Some(ret_st(self.block(body, cx)));
            end = Some(End { at: self.head(body, cx), ..decl });
        }
        let mut check = None;
        if let Some(r) = &d.ret {
            let params = std::mem::replace(&mut cx.scopes, vec![seen]);
            let slot = cx.slots(1);
            let wh = self.intern(&format!("{}: result", name));
            check = self.checker(r, &t, slot, Place::S(wh), cx).map(|c| (c, slot));
            cx.scopes = params;
        }
        let cl = cx.dirty(0, cx.max);
        let catch = cx.catch;
        let plain = check.is_none() && !catch;
        let n = cx.max;
        let body = match (&code.ret, e) {
            (Kt::Int, Some(e)) if plain && e.t == Kt::Int => Body::Int(close(into_int(e), end, cl)),
            (Kt::Float, Some(e)) if plain && e.t == Kt::Float => Body::Float(close(into_float(e), end, cl)),
            (Kt::Bool, Some(e)) if plain && e.t == Kt::Bool => Body::Bool(close(into_bool(e), end, cl)),
            (ret, e) => {
                let b = match e {
                    Some(e) => {
                        let x = into_v(e);
                        Box::new(move |f: &mut [V]| Ok(Some(x(f)?)))
                    }
                    None => st.unwrap(),
                };
                let full = finish(b, end, check, catch, cl, copies, decl);
                match ret {
                    Kt::Int => Body::Int(Box::new(move |f| match full(f)? {
                        V::Int(n) => Ok(n),
                        v => ice(&v),
                    })),
                    Kt::Float => Body::Float(Box::new(move |f| Ok(num(&full(f)?)))),
                    Kt::Bool => Body::Bool(Box::new(move |f| match full(f)? {
                        V::Bool(b) => Ok(b),
                        v => ice(&v),
                    })),
                    _ => Body::V(full),
                }
            }
        };
        Comp { n, body, checks }
    }

    fn fields(&mut self, fs: &[Field]) -> Fields {
        fs.iter()
            .map(|f| {
                let mut cx = Cx::new("");
                (self.intern(&f.name), self.ty(&f.ty, &mut cx).get(&[]))
            })
            .collect()
    }

    fn types(&mut self) {
        rt::init_builtins();
        let env = self.env;
        for (name, (d, f)) in &env.types {
            let n = self.intern(name);
            let mut cx = Cx::new(self.intern(&f.path));
            self.tys.clear();
            match &d.body {
                TypeBody::Record(fs) => {
                    let fs = self.fields(fs);
                    rt::defrec(n, fs);
                }
                TypeBody::Rhs(terms) => {
                    let mut alts = vec![];
                    for term in terms {
                        let TypeExpr::Name { name: tn, fields, .. } = term else { continue };
                        if env.is_type(tn) {
                            alts.push(self.ty(term, &mut cx).get(&[]));
                        } else {
                            let tn = self.intern(tn);
                            let fs = fields.as_ref().map(|fs| self.fields(fs));
                            rt::defvar(tn, fs);
                            alts.push(rt::tvar(tn));
                        }
                    }
                    let one = alts.len() == 1;
                    rt::defnamed(n, if one { alts.pop().unwrap() } else { rt::tunion(alts) });
                }
            }
        }
        rt::init_variants();
    }

    fn spec(&mut self, project: &Project, section: &str, fakes: &[String]) -> Vec<(&'static str, Spec)> {
        let entries = project.toml.get(section).cloned().unwrap_or_default();
        let test = project.toml.get("resources.test").cloned().unwrap_or_default();
        let mut out = vec![];
        let late = crate::late::of(project, self.env).map(|names| {
            let names: Vec<&'static str> = names.iter().map(|n| self.intern(n)).collect();
            &*Box::leak(names.into_boxed_slice())
        });
        for e in &entries {
            // Zasoby z `fakes` biorą opis z [resources.test].
            let e = test.iter().find(|t| fakes.contains(&e.key) && t.key == e.key).unwrap_or(e);
            let mut get = |k: &str| match e.value.get(k) {
                Some(toml::Value::Str(s)) => Some(self.intern(s)),
                _ => None,
            };
            let fake = get("fake");
            let (ty, url, now, seed_env, listen) =
                (get("type").unwrap_or(""), get("url"), get("now"), get("seed_env"), get("listen"));
            let (token_env, server, from, login_env, seed) =
                (get("token_env"), get("server"), get("from"), get("login_env"), get("seed"));
            let (ca, dir, input, cors, public) = (get("ca"), get("dir"), get("input"), get("cors"), get("static").map(rt::Public::Dir));
            let seed = match e.value.get("seed") {
                Some(toml::Value::Int(n)) => Some(self.intern(&n.to_string())),
                _ => seed,
            };
            let fake = fake.and_then(|f| self.fns.get(f).copied()).map(|c| {
                let g: &'static dyn Fn(V) -> R = Box::leak(Box::new(move |x| c.invoke(vec![x])));
                g
            });
            let args = match e.value.get("args") {
                Some(toml::Value::List(xs)) => {
                    let a: Vec<&'static str> = xs.iter().filter_map(|x| if let toml::Value::Str(s) = x { Some(self.intern(s)) } else { None }).collect();
                    Some(&*Box::leak(a.into_boxed_slice()))
                }
                _ => None,
            };
            let key = self.intern(&e.key);
            out.push((key, Spec { mk: rt::maker(ty).1, ty, url, now, fake, seed, seed_env, listen, token_env, server, from, login_env, ca, dir, args, input, cors, public, late: late.filter(|_| ty == "Server") }));
        }
        out
    }

    // ---------- testy ----------

    fn test_body(&mut self, stmts: &[Stmt], res: &[String], params: &[&Param], file: &'static str) -> &'static dyn Fn(&Res, &[V]) -> R {
        let used = block_names(stmts);
        let (b, n, cl, from) = self.fix(|g| {
            let mut cx = Cx::new(file);
            for p in params {
                g.declare(&mut cx, &p.name, *p as *const Param as usize, &Kt::Dyn);
            }
            let mut from = vec![];
            for r in res {
                if used.contains(r) && cx.find(r).is_none() {
                    from.push(g.intern(r));
                    g.declare(&mut cx, r, r as *const String as usize, &Kt::Dyn);
                }
            }
            cx.steps = true;
            let mut v = vec![];
            for s in stmts {
                v.push((g.stmt(s, &mut cx), None));
            }
            (ret_st(steps(v)), cx.max, cx.dirty(0, cx.max), from)
        });
        Box::leak(Box::new(move |res: &Res, p: &[V]| {
            seg(n, |f| {
                f[..p.len()].clone_from_slice(p);
                for (i, r) in from.iter().enumerate() {
                    f[p.len() + i] = rt::res(res, r)?;
                }
                b(f)?;
                clean(f, &cl);
                Ok(V::Unit)
            })
        }))
    }

    fn assertion(&mut self, expr: &Expr, cx: &mut Cx) -> Act {
        let src = self.intern(&expr.to_string());
        match &expr.kind {
            ExprKind::Bin { op: "==", l, r } => {
                let (a, b) = (into_v(self.ex(l, cx)), into_v(self.ex(r, cx)));
                Box::new(move |f| {
                    let x = a(f)?;
                    Ok(rt::check_eq(x, b(f)?, src)?)
                })
            }
            ExprKind::Is { e, ty, neg } => {
                let (a, t, neg) = (into_v(self.ex(e, cx)), self.ty(ty, cx), *neg);
                Box::new(move |f| {
                    let x = a(f)?;
                    Ok(rt::check_is(x, &t.get(f), neg, src)?)
                })
            }
            _ => {
                let check = if self.env.no_result(expr) { rt::check_done } else { rt::check };
                let a = into_v(self.ex(expr, cx));
                Box::new(move |f| Ok(check(a(f)?, src)?))
            }
        }
    }

    // Warunek wyniku: wywołanie funkcji z wylosowanymi parametrami.
    fn result(&mut self, c: &Case, file: &'static str) -> &'static dyn Fn(&Res, &[V]) -> R {
        let code = self.fns[c.fname.as_str()];
        let ret = self.env.fns[&c.fname].decl().ret.as_ref().unwrap();
        let t = self.fix(|g| {
            let mut cx = Cx::new(file);
            for p in &c.params {
                g.declare(&mut cx, &p.name, *p as *const Param as usize, &Kt::Dyn);
            }
            g.ty(ret, &mut cx)
        });
        Box::leak(Box::new(move |_: &Res, p: &[V]| rt::hit(&t.get(p), code.invoke(p.to_vec())?)))
    }

    // Typy parametrów. Typ może odwoływać się do wcześniejszych parametrów, czyli do wylosowanych już wartości.
    fn gens(&mut self, ps: &[&Param], file: &'static str) -> rt::Gens {
        self.links = true;
        let ts: Vec<(&'static str, Tx)> = self.fix(|g| {
            let mut cx = Cx::new(file);
            let mut ts = vec![];
            for p in ps {
                ts.push((g.intern(&p.name), g.ty(&p.ty, &mut cx)));
                g.declare(&mut cx, &p.name, *p as *const Param as usize, &Kt::Dyn);
            }
            ts
        });
        self.links = false;
        Box::leak(Box::new(move |i: usize, p: &[V]| ts.get(i).map(|(n, t)| (*n, t.get(p)))))
    }

    // Funkcje ze specyfikacji jako wywołania dla sowa ask.
    fn calls(&mut self) -> Vec<Call> {
        let env = self.env;
        let mut out = vec![];
        for (name, info) in &env.fns {
            let Some((d, f)) = info.spec else { continue };
            if info.is_foreign() || name == "main" {
                continue;
            }
            let Some(code) = self.fns.get(name).copied() else { continue };
            let ps: Vec<&Param> = d.params.iter().filter(|p| !crate::env::is_cap(&p.ty)).collect();
            let file = self.intern(&f.path);
            out.push(Call {
                name: self.intern(name),
                caps: d.params.iter().map(|p| crate::env::is_cap(&p.ty).then(|| (p.name.clone(), env.flatten(&p.ty).0))).collect(),
                gens: self.gens(&ps, file),
                returns: d.ret.iter().flat_map(|t| t.alts()).map(|t| env.flatten(t).0).collect(),
                go: Box::new(move |args| code.invoke(args)),
            });
        }
        out
    }

    fn tests(&mut self, cases: &[Case], res: &[String]) -> Vec<Test> {
        let mut out = vec![];
        for c in cases {
            let file = self.intern(&c.file);
            let gens = c.random().then(|| self.gens(&c.params, file));
            let run = match c.kind {
                "result" => self.result(c, file),
                _ => self.test_body(c.stmts, res, &c.params, file),
            };
            out.push(Test { kind: c.kind, fname: self.intern(&c.fname), file, line: c.line, src: self.intern(&c.src), gens, run });
        }
        out
    }
}

// Liczba jako wynik funkcji: na końcu zostaje tylko posprzątać ramkę.
fn close<X: 'static>(x: Fun<X>, end: Option<End>, cl: Vec<usize>) -> Fun<X> {
    if end.is_none() && cl.is_empty() {
        return x;
    }
    Box::new(move |f| {
        let r = x(f);
        let n = if let Some(end) = end { end.on(r, f)? } else { r? };
        clean(f, &cl);
        Ok(n)
    })
}

#[allow(clippy::too_many_arguments)]
fn finish(b: RetSt, end: Option<End>, check: Option<(Act, usize)>, catch: bool, cl: Vec<usize>, copies: Vec<(usize, usize)>, decl: End) -> Ex {
    if check.is_none() && !catch && cl.is_empty() {
        return Box::new(move |f| {
            let r = b(f);
            Ok(if let Some(end) = end { end.on(r, f)? } else { r? }.unwrap_or(V::Unit))
        });
    }
    Box::new(move |f| {
        for (a, b) in &copies {
            f[*b] = f[*a].clone();
        }
        let r = match b(f) {
            Err(e) => {
                let e = if let Some(end) = end { end.out(e, f) } else { e };
                Some(if catch { caught_err(e)? } else { return Err(e) })
            }
            Ok(v) => v,
        };
        let mut out = V::Unit;
        if let Some(v) = r {
            out = v;
            if let Some((c, s)) = &check {
                f[*s] = out;
                let r = c(f);
                decl.on(r, f)?;
                out = take(&mut f[*s]);
            }
        }
        clean(f, &cl);
        Ok(out)
    })
}

// Wzorce w match.
enum Pt {
    Any,
    Str(&'static str),
    Var(&'static str),
    Is(IsT),
    List(Vec<Pt>),
}
impl Pt {
    fn test(&self, f: &[V], v: &V) -> bool {
        match self {
            Pt::Any => true,
            Pt::Str(s) => rt::is_str(v, s),
            Pt::Var(n) => matches!(v, V::Var(o) if same(o.n, n)),
            Pt::Is(t) => t.test(f, v),
            Pt::List(ps) => matches!(v, V::List(xs) if xs.len() == ps.len() && ps.iter().zip(xs.iter()).all(|(p, x)| p.test(f, x))),
        }
    }
}

struct Items {
    v: Vec<(usize, Ex)>,
    straight: bool,
}
impl Items {
    fn eval(&self, f: &mut [V]) -> Rr<Vec<V>> {
        if self.straight {
            let mut out = Vec::with_capacity(self.v.len());
            for (_, x) in &self.v {
                out.push(x(f)?);
            }
            return Ok(out);
        }
        let mut out = vec![V::Unit; self.v.len()];
        for (i, x) in &self.v {
            out[*i] = x(f)?;
        }
        Ok(out)
    }
}

fn body_line(b: &LambdaBody) -> usize {
    match b {
        LambdaBody::Expr(x) => x.line,
        LambdaBody::Block(ss) => ss.first().map_or(0, |s| s.line()),
    }
}

fn closure(lam: Rc<Lam>, from: Vec<usize>) -> E {
    dynv(Box::new(move |f| {
        let caps: Vec<V> = from.iter().map(|s| f[*s].clone()).collect();
        let lam = lam.clone();
        Ok(V::Fn(rt::Dc::new(move |x| lam.run(&caps, x))))
    }))
}

fn choose(c: BoolEx, (a, p): (E, Option<End>), (b, q): (E, Option<End>), st: End) -> E {
    let t = join(&a.t, &b.t);
    match t {
        Kt::Int => int(either(c, into_int(a), p, into_int(b), q, st)),
        Kt::Float => float(either(c, into_float(a), p, into_float(b), q, st)),
        Kt::Bool => boolean(either(c, into_bool(a), p, into_bool(b), q, st)),
        t => any(t, either(c, into_v(a), p, into_v(b), q, st)),
    }
}
// Gałąź, która sama opisuje swoje błędy, wołana jest na końcu, więc nie zajmuje dodatkowego miejsca na stosie.
fn either<X: 'static>(c: BoolEx, a: Fun<X>, p: Option<End>, b: Fun<X>, q: Option<End>, st: End) -> Fun<X> {
    macro_rules! arms {
        ($f:ident, $a:expr, $b:expr) => {
            Box::new(move |$f| match c($f) {
                Ok(true) => $a,
                Ok(false) => $b,
                Err(e) => Err(st.out(e, $f)),
            })
        };
    }
    match (p, q) {
        (None, None) => arms!(f, a(f), b(f)),
        (Some(p), None) => arms!(f, { let r = a(f); p.on(r, f) }, b(f)),
        (None, Some(q)) => arms!(f, a(f), { let r = b(f); q.on(r, f) }),
        (Some(p), Some(q)) => arms!(f, { let r = a(f); p.on(r, f) }, { let r = b(f); q.on(r, f) }),
    }
}
// Instrukcje, a potem wynik bloku.
fn then<X: 'static>(a: Act, first: End, x: Fun<X>, end: Option<End>) -> Fun<X> {
    match end {
        Some(end) => Box::new(move |f| {
            let r = a(f);
            first.on(r, f)?;
            let r = x(f);
            end.on(r, f)
        }),
        None => Box::new(move |f| {
            let r = a(f);
            first.on(r, f)?;
            x(f)
        }),
    }
}

// Sam tekst Secret, także `Secret | NoField`. Listę lepiej przenieść, bo jej kopia kosztuje.
fn is_secret_text(env: &Env, t: &TypeExpr) -> bool {
    env.is_secret(t) && env.leaves(t).iter().all(|l| !matches!(env.flatten(&named(l)).0.as_str(), "List" | "Map"))
}

// Wartość bez licznika referencji: przeniesienie nic nie oszczędza.
fn is_plain(env: &Env, t: &TypeExpr) -> bool {
    t.alts().len() == 1 && matches!(prim(&env.flatten(t).0), Some(P::Int | P::Money | P::Float | P::Bool | P::Date | P::DateTime))
}

pub fn prim(n: &str) -> Option<P> {
    Some(match n {
        "Int" => P::Int,
        "Money" => P::Money,
        "Float" => P::Float,
        "String" => P::String,
        "Bool" => P::Bool,
        "Html" => P::Html,
        "Date" => P::Date,
        "DateTime" => P::DateTime,
        "Bytes" => P::Bytes,
        _ => return None,
    })
}

pub fn named(n: &str) -> &'static TypeExpr {
    Box::leak(Box::new(TypeExpr::Name { name: n.to_string(), args: vec![], cond: None, fields: None, line: 0 }))
}

// Kompiluje i uruchamia na osobnym wątku z dużym stosem. Pamięć stosu system przydziela dopiero
// przy użyciu, a rekurencja ponad limit kończy się zwykłym błędem programu.
fn on_stack(env: &Env, mutant: Option<&Mutant>, tests: bool, go: impl FnOnce(&mut Vm) + Send) -> i32 {
    let r = std::thread::scope(|s| {
        #[cfg(target_os = "macos")]
        let work = rt::main_thread::work();
        #[cfg(target_os = "macos")]
        let serves = work.is_some();
        let program = std::thread::Builder::new()
            .stack_size(NATIVE)
            .spawn_scoped(s, move || {
                #[cfg(target_os = "macos")]
                let _work = work;
                let x = 0u8;
                LIMIT.store(&raw const x as usize - NATIVE + RESERVE, Relaxed);
                rt::LOW.set(Some(|low| LIMIT.swap(low + RESERVE, Relaxed) - RESERVE));
                let mut vm = Vm {
                    env,
                    secrets: env.secret_names(),
                    moves: Moves::new(),
                    fns: HashMap::new(),
                    names: HashSet::new(),
                    tys: HashMap::new(),
                    again: false,
                    flat: HashMap::new(),
                    texts: HashMap::new(),
                    spots: HashMap::new(),
                    mutant: mutant.map(|m| (m.at, m.op)),
                    links: tests,
                };
                vm.program();
                go(&mut vm);
            });
        // Okno działa tylko w głównym wątku (main_thread w runtime.rs).
        #[cfg(target_os = "macos")]
        if serves {
            rt::main_thread::serve();
        }
        program.map(|t| t.join())
    });
    if matches!(r, Ok(Ok(()))) { 0 } else { 101 }
}

pub fn run_tests(project: &Project, env: &Env, res: &[String], mutant: Option<&Mutant>) -> i32 {
    on_stack(env, mutant, true, |vm| {
        let cases = cases(env, project);
        let tests = vm.tests(&cases, res);
        let spec = vm.spec(project, "resources.test", &[]);
        let main = crate::check::runs_main(env, &cases).then(|| {
            let main = vm.fns["main"];
            let names: Vec<&'static str> = env.fns["main"].decl().params.iter().map(|p| vm.intern(&p.name)).collect();
            &*Box::leak(Box::new(move |r: &Res| main.invoke(names.iter().map(|n| rt::res(r, n)).collect::<Result<_, _>>()?))) as rt::Main
        });
        rt::run_tests(tests, spec, main, project.cases);
    })
}

// Dane, dla których twierdzenie z `proof` nie zachodzi: z wielu losowych przypadków najkrótszy, bo taki
// najłatwiej przeczytać. Gdy żaden się nie znajdzie, dalej nie wiadomo, czy twierdzenie jest prawdziwe.
// Twierdzenia idą na zmianę po kilka przypadków, żeby jedno wolne nie zabrało czasu pozostałym.
pub fn refute(env: &Env, claims: &[Case], found: &Mutex<Vec<Option<String>>>) {
    on_stack(env, None, true, |vm| {
        rt::testing();
        let none = Res::new(&Rc::new(vec![]));
        // Uprawnień nie da się wylosować.
        let open = claims.iter().enumerate().filter(|(_, c)| env.fns[&c.fname].decl().params.len() == c.params.len());
        let mut open: Vec<_> = open
            .filter_map(|(i, c)| {
                let t = vm.tests(std::slice::from_ref(c), &[]).remove(0);
                Some((i, t.gens?, t.run, rt::Rng::new(rt::hash(t.src)), usize::MAX, 0))
            })
            .collect();
        for _ in 0..100 {
            for (i, gens, run, g, best, failed) in &mut open {
                for n in 0..20 {
                    // Lista elementów, których nie ma, da się wylosować tylko pusta, więc jedna porażka nie kończy szukania.
                    if *failed == 20 {
                        break;
                    }
                    rt::FINE.store(n % 2 == 1, Relaxed);
                    let (mut vals, mut p) = (vec![], vec![]);
                    if rt::gen_case(*gens, g, &mut vals, &mut p).is_err() {
                        *failed += 1;
                        continue;
                    }
                    let shown: String = vals.iter().map(|(k, x)| format!("\n    {} = {}", k, rt::show(x))).collect();
                    if shown.len() < *best && let Err(e) = run(&none, &p) && !rt::too_big(&e) {
                        *best = shown.len();
                        found.lock().unwrap()[*i] = Some(format!("{}\n    {}", shown, rt::explain(&e).replace('\n', "\n    ")));
                    }
                }
            }
        }
    });
}

// Pierwszy przykład funkcji ze specyfikacji: czy przechodzi, a jeśli nie, to dlaczego. None, gdy potrzebuje
// zasobu, który zapisuje coś poza programem.
pub fn example(project: &Project, env: &Env, name: &str) -> Option<Result<(), String>> {
    let done = Mutex::new(None);
    on_stack(env, None, true, |vm| {
        rt::testing();
        let all = cases(env, project);
        let Some(c) = all.iter().find(|c| c.kind == "example" && c.fname == name) else { return };
        let spec = vm.spec(project, "resources.test", &[]);
        if !crate::ask::all_harmless(&spec, &block_names(c.stmts)) {
            return;
        }
        let res = crate::check::resource_names(project, "resources.test");
        let t = vm.tests(std::slice::from_ref(c), &res).remove(0);
        let r = (t.run)(&Res::new(&Rc::new(spec)), &[]);
        *done.lock().unwrap() = Some(r.map(|_| ()).map_err(|e| {
            let why = rt::explain(&e);
            // Jednoliniowy przykład stoi już w raporcie.
            why.strip_prefix(&format!("{}\n", c.src)).unwrap_or(&why).lines().map(str::trim_start).collect::<Vec<_>>().join("\n")
        }));
    });
    done.into_inner().unwrap()
}

// Proces potomny sowa ask: wywołuje funkcję `target` dla wielu prostych danych i wypisuje wyniki.
pub fn probe(project: &Project, env: &Env, target: &str, mutant: Option<&Mutant>) -> i32 {
    on_stack(env, mutant, true, |vm| {
        let calls = vm.calls();
        let spec = vm.spec(project, "resources.test", &[]);
        crate::ask::probe(project, &calls, target, spec);
    })
}

pub fn run_main(project: &Project, env: &Env, res: &[String], fakes: &[String]) -> i32 {
    on_stack(env, None, false, |vm| {
        let spec = vm.spec(project, "resources", fakes);
        let Some(main) = vm.fns.get("main").copied() else {
            eprintln!("{}", tr("the program has no main function", "program nie ma funkcji main"));
            std::process::exit(1);
        };
        let [seconds, memory, request] = crate::project::program_limits(&project.toml, &mut vec![]);
        rt::program_limits(seconds, memory, request);
        rt::run_main(&|r| main.invoke(res.iter().map(|n| rt::res(r, n)).collect::<Result<_, _>>()?), spec);
    })
}
