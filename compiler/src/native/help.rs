// Funkcje runtime, które woła kod wygenerowany przez arm.rs, i start gotowego programu.
//
// Ten plik jest częścią runtime.rs (moduł-dziecko), więc działa tak samo w `sowa run` (kod w pamięci)
// i w pliku z `sowa build` (szablon). Program to dwa kawałki bajtów: kod maszynowy i dane. Dane opisują
// typy, stałe i zasoby; czyta je `Rd`, a pisze data.rs.
//
// Umowa z wygenerowanym kodem:
// - wartość szeroka (Str, V) jest w pamięci wołającego i funkcja dostaje jej adres,
// - `*mut` znaczy: funkcja zabiera wartość, `*const`: tylko czyta,
// - funkcja, która może się nie udać, zwraca Ri: wynik i błąd (0, gdy go nie ma),
// - `el` to rodzaj elementu listy albo pola: patrz `El`.
use super::*;
use std::ptr::{read, write};

#[repr(C)]
pub struct Ri {
    v: usize,
    e: usize,
}
fn fine(v: usize) -> Ri {
    Ri { v, e: 0 }
}
#[cold]
fn bad(e: Ctl) -> Ri {
    Ri { v: 0, e: Box::into_raw(e.0) as usize }
}
unsafe fn ctl(e: usize) -> Ctl {
    Ctl(Box::from_raw(e as *mut Fault))
}
#[inline(always)]
unsafe fn out<T>(p: *mut T, r: Result<T, Ctl>) -> Ri {
    match r {
        Ok(v) => {
            write(p, v);
            fine(0)
        }
        Err(e) => bad(e),
    }
}

// ---------- reprezentacja ----------

// Rodzaj wartości w polu, w liście i w zmiennej. Liczba w kodzie: 0–2 to liczby i Bool, a od 16 numer
// w tablicy `reps`.
#[derive(Clone, Copy, PartialEq)]
pub enum El {
    Int,
    Float,
    Bool,
    Dyn,
    Str,
    // Wskaźnik do bloku z licznikiem referencji na początku.
    P(u32),
}
impl El {
    pub fn of(n: u32) -> El {
        match n {
            0 => El::Int,
            1 => El::Float,
            2 => El::Bool,
            16 => El::Dyn,
            17 => El::Str,
            n => El::P(n - 16),
        }
    }
}
pub enum Rep {
    Dyn,
    Str,
    Bytes,
    Lines,
    List(El),
    // Rekord albo wariant z polami (var).
    Rec { var: bool, name: &'static str, size: usize, fields: Vec<(&'static str, El, usize)> },
    // Wariant bez pól: jego jedyny blok i ta sama wartość jako V.
    One { name: &'static str, at: usize, v: OnceCell<V> },
    // Wartość w unii, która nie jest rekordem ani wariantem.
    Box(El),
    // Numery opisów członów.
    Uni(Vec<u32>),
}
pub const REP_BYTES: u32 = 2;
pub const FREE_PTR: usize = 1 << 30;
pub const FREE_REF: usize = 1 << 31;

struct Prog {
    data: *const u8,
    code: usize,
    reps: Vec<Rep>,
    tys: Vec<(u32, OnceCell<T>)>,
}
static mut PROG: Option<Prog> = None;
#[inline(always)]
fn prog() -> &'static Prog {
    // SAFETY: ustawiane raz, zanim ruszy wygenerowany kod.
    unsafe { (*(&raw const PROG)).as_ref().unwrap_unchecked() }
}

// Otwarte wiersze jako blok z licznikiem.
#[repr(C)]
pub struct Open {
    rc: usize,
    lines: Lines,
}

// Wskaźnik do bloku: Rc<Vec<..>> albo rekord. Licznik leży pod samym adresem.
#[repr(transparent)]
pub struct P(usize);
impl Clone for P {
    #[inline(always)]
    fn clone(&self) -> P {
        // SAFETY: wskaźnik do żywego bloku albo 0, gdy wartość z tego miejsca zabrano.
        if self.0 != 0 {
            unsafe { *(self.0 as *mut usize) += 1 };
        }
        P(self.0)
    }
}

// Wykonuje kod dla typu elementu listy.
macro_rules! by_el {
    ($el:expr, $t:ident => $b:expr) => {
        match El::of($el) {
            El::Int => { type $t = i64; $b }
            El::Float => { type $t = f64; $b }
            El::Bool => { type $t = bool; $b }
            El::Dyn => { type $t = V; $b }
            El::Str => { type $t = Str; $b }
            El::P(_) => { type $t = P; $b }
        }
    };
}
unsafe fn rc<X>(p: usize) -> Rc<Vec<X>> {
    Rc::from_raw((p as *const u8).add(16) as *const Vec<X>)
}
fn raw<X>(r: Rc<Vec<X>>) -> usize {
    Rc::into_raw(r) as usize - 16
}
unsafe fn vec_of<'a, X>(p: usize) -> &'a Vec<X> {
    &*((p + 16) as *const Vec<X>)
}
// Lista z jednym właścicielem. Zabiera `p`, a gdy trzyma ją ktoś jeszcze, oddaje kopię.
unsafe fn only<X: Clone + 'static>(p: usize) -> usize {
    let mut r = rc::<X>(p);
    Rc::make_mut(&mut r);
    raw(r)
}

// Numer opisu bloku rekordu, wariantu albo pudełka.
unsafe fn kind(p: usize) -> u32 {
    *((p + 8) as *const u32)
}
// Zwalnia blok, do którego nikt już się nie odwołuje. To, co było w środku, czeka na liście, a nie w kolejnych
// wywołaniach, więc długi łańcuch rekordów nie przepełni stosu.
unsafe fn free_block(p: usize, rep: u32) {
    let mut more: Vec<(usize, u32)> = Vec::new();
    let mut now = Some((p, rep));
    while let Some((p, rep)) = now.take().or_else(|| more.pop()) {
        let mut drop_ref = |q: usize, r: u32| {
            if q == 0 {
                return;
            }
            if *(q as *const usize) != 1 {
                *(q as *mut usize) -= 1;
            } else if let Some(x) = now.replace((q, r)) {
                more.push(x);
            }
        };
        match &prog().reps[rep as usize] {
            Rep::Bytes => drop(rc::<u8>(p)),
            Rep::Lines => drop(Box::from_raw(p as *mut Open)),
            Rep::List(e) => match e {
                El::Int | El::Float => drop(rc::<i64>(p)),
                El::Bool => drop(rc::<bool>(p)),
                El::Dyn => drop(rc::<V>(p)),
                El::Str => drop(rc::<Str>(p)),
                El::P(r) => {
                    for x in rc::<P>(p).iter() {
                        drop_ref(x.0, *r);
                    }
                }
            },
            Rep::Rec { size, fields, .. } => {
                for (_, e, off) in fields {
                    match e {
                        El::P(r) => drop_ref(*((p + off) as *const usize), *r),
                        e => drop_at(p + off, *e),
                    }
                }
                std::alloc::dealloc(p as *mut u8, Layout::from_size_align_unchecked(*size, 16));
            }
            Rep::Box(e) => {
                match e {
                    El::P(r) => drop_ref(*((p + 16) as *const usize), *r),
                    e => drop_at(p + 16, *e),
                }
                std::alloc::dealloc(p as *mut u8, Layout::from_size_align_unchecked(box_size(*e), 16));
            }
            Rep::Uni(_) => now = Some((p, kind(p))),
            Rep::One { .. } | Rep::Dyn | Rep::Str => {}
        }
    }
}
fn box_size(e: El) -> usize {
    if e == El::Dyn { 48 } else { 32 }
}
unsafe fn unref(p: usize, rep: u32) {
    if p != 0 {
        let n = p as *mut usize;
        if *n == 1 { free_block(p, rep) } else { *n -= 1 }
    }
}
unsafe fn drop_at(p: usize, e: El) {
    match e {
        El::Dyn => drop(read(p as *const V)),
        El::Str => drop(read(p as *const Str)),
        El::P(r) => unref(*(p as *const usize), r),
        _ => {}
    }
}
unsafe fn clone_at(from: usize, to: usize, e: El) {
    match e {
        El::Dyn => write(to as *mut V, (*(from as *const V)).clone()),
        El::Str => write(to as *mut Str, (*(from as *const Str)).clone()),
        El::P(_) => write(to as *mut P, (*(from as *const P)).clone()),
        El::Bool => *(to as *mut u8) = *(from as *const u8),
        _ => *(to as *mut u64) = *(from as *const u64),
    }
}

// Wartość z miejsca `p` jako V. Miejsce traci wartość.
unsafe fn tv(p: usize, e: El) -> V {
    match e {
        El::Int => V::Int(*(p as *const i64)),
        El::Float => V::Float(*(p as *const f64)),
        El::Bool => V::Bool(*(p as *const u8) != 0),
        El::Dyn => read(p as *const V),
        El::Str => V::Str(read(p as *const Str)),
        El::P(r) => {
            let b = *(p as *const usize);
            match &prog().reps[r as usize] {
                Rep::Bytes => V::Bytes(rc::<u8>(b)),
                Rep::List(El::Dyn) => V::List(rc::<V>(b)),
                Rep::List(El::Int) => V::List(vals(b, r, |x: &i64| V::Int(*x))),
                Rep::List(El::Float) => V::List(vals(b, r, |x: &f64| V::Float(*x))),
                Rep::List(El::Bool) => V::List(vals(b, r, |x: &bool| V::Bool(*x))),
                Rep::List(El::Str) => V::List(vals(b, r, |x: &Str| V::Str(x.clone()))),
                Rep::List(e) => V::List(vals(b, r, |x: &P| {
                    let x = x.clone();
                    tv(&raw const x as usize, *e)
                })),
                Rep::Rec { var, name, fields, .. } => {
                    let f = fields.iter().map(|(n, e, off)| (*n, copy_v(b + off, *e))).collect();
                    unref(b, r);
                    let o = Rc::new(Obj { n: name, f });
                    if *var { V::Var(o) } else { V::Rec(o) }
                }
                Rep::One { name, v, .. } => v.get_or_init(|| vsing(name)).clone(),
                Rep::Box(e) => {
                    let v = copy_v(b + 16, *e);
                    unref(b, r);
                    v
                }
                Rep::Uni(_) => tv(p, El::P(kind(b))),
                _ => V::Unit,
            }
        }
    }
}
unsafe fn vals<X>(b: usize, rep: u32, f: impl Fn(&X) -> V) -> Rc<Vec<V>> {
    let v = vec_of::<X>(b).iter().map(f).collect();
    unref(b, rep);
    Rc::new(v)
}
// Kopia wartości z miejsca `p` jako V.
unsafe fn copy_v(p: usize, e: El) -> V {
    let mut w = [0u128; 2];
    let w = &raw mut w as usize;
    clone_at(p, w, e);
    tv(w, e)
}

fn odd<X>(what: &str, v: &V) -> Result<X, Ctl> {
    terr(t!("expected {}, found {}", "oczekiwano {}, jest {}", what, show(v)))
}
// Odwrotność tv. Typ był już sprawdzony, więc niezgodność to tylko Int na miejscu Float.
unsafe fn fv(v: V, e: El, p: usize) -> Result<(), Ctl> {
    match e {
        El::Dyn => write(p as *mut V, v),
        El::Int => match v {
            V::Int(n) => *(p as *mut i64) = n,
            v => return odd("Int", &v),
        },
        El::Float => match v {
            V::Float(n) => *(p as *mut f64) = n,
            V::Int(n) => *(p as *mut f64) = n as f64,
            v => return odd("Float", &v),
        },
        El::Bool => *(p as *mut u8) = bool_(v)? as u8,
        El::Str => match v {
            V::Str(t) => write(p as *mut Str, t),
            v => return odd("String", &v),
        },
        El::P(r) => {
            let b = match (&prog().reps[r as usize], v) {
                (Rep::Bytes, V::Bytes(b)) => raw(b),
                (Rep::List(El::Dyn), V::List(l)) => raw(l),
                (Rep::List(e), V::List(l)) => {
                    let e = *e;
                    match e {
                        El::Int => raw(from_vals::<i64>(l, e, r)?),
                        El::Float => raw(from_vals::<f64>(l, e, r)?),
                        El::Bool => raw(from_vals::<bool>(l, e, r)?),
                        El::Str => raw(from_vals::<Str>(l, e, r)?),
                        _ => raw(from_vals::<P>(l, e, r)?),
                    }
                }
                (Rep::One { name, at, .. }, V::Var(o)) if o.n == *name => *at,
                (Rep::Box(e), v) => {
                    let b = block(box_size(*e), r);
                    if let Err(e) = fv(v, *e, b + 16) {
                        unref(b, r);
                        return Err(e);
                    }
                    b
                }
                (Rep::Uni(arms), v) => match arm(arms, &v) {
                    Some(r) => return fv(v, El::P(r), p),
                    None => return odd(tr("a value from the union", "wartość z unii"), &v),
                },
                (Rep::Rec { name, size, fields, .. }, V::Rec(o) | V::Var(o)) if o.n == *name && o.f.len() == fields.len() => {
                    let b = block(*size, r);
                    let mut o = Rc::try_unwrap(o).unwrap_or_else(|o| (*o).clone());
                    for (i, (n, e, off)) in fields.iter().enumerate() {
                        let i = if o.f[i].0 == *n { i } else { o.f.iter().position(|f| f.0 == *n).unwrap_or(i) };
                        if let Err(e) = fv(std::mem::replace(&mut o.f[i].1, V::Unit), *e, b + off) {
                            unref(b, r);
                            return Err(e);
                        }
                    }
                    b
                }
                (rep, v) => {
                    return odd(match rep { Rep::Bytes => "Bytes", Rep::Rec { name, .. } | Rep::One { name, .. } => name, _ => "List" }, &v);
                }
            };
            *(p as *mut usize) = b;
        }
    }
    Ok(())
}
unsafe fn from_vals<X>(l: Rc<Vec<V>>, e: El, rep: u32) -> Result<Rc<Vec<X>>, Ctl> {
    let mut to: Vec<X> = Vec::with_capacity(l.len());
    let mut l = Rc::try_unwrap(l).unwrap_or_else(|l| (*l).clone());
    for v in l.drain(..) {
        let mut w = std::mem::MaybeUninit::<X>::uninit();
        if let Err(e) = fv(v, e, w.as_mut_ptr() as usize) {
            unref(raw(Rc::new(to)), rep);
            return Err(e);
        }
        to.push(w.assume_init());
    }
    Ok(Rc::new(to))
}
// Człon unii dla wartości.
fn arm(arms: &[u32], v: &V) -> Option<u32> {
    let find = |go: &dyn Fn(&Rep) -> bool| arms.iter().copied().find(|r| go(&prog().reps[*r as usize]));
    let boxed = |e: El| find(&|r| matches!(r, Rep::Box(x) if *x == e));
    let own = match v {
        V::Rec(o) | V::Var(o) => find(&|r| matches!(r, Rep::Rec { name, .. } | Rep::One { name, .. } if *name == o.n)),
        V::Int(_) => boxed(El::Int),
        V::Float(_) => boxed(El::Float),
        V::Bool(_) => boxed(El::Bool),
        V::Str(_) => boxed(El::Str),
        V::Bytes(_) => boxed(El::P(REP_BYTES)),
        V::List(_) => find(&|r| matches!(r, Rep::Box(El::P(l)) if matches!(prog().reps[*l as usize], Rep::List(_)))),
        _ => None,
    };
    own.or_else(|| boxed(El::Dyn)).or_else(|| if let V::Int(_) = v { boxed(El::Float) } else { None })
}
// Pusty rekord: licznik 1, numer opisu, a wszystkie pola puste (zera).
unsafe fn block(size: usize, rep: u32) -> usize {
    let p = std::alloc::alloc(Layout::from_size_align_unchecked(size, 16));
    std::ptr::write_bytes(p, 0, size);
    *(p as *mut usize) = 1;
    *(p as *mut usize).add(1) = rep as usize;
    p as usize
}
unsafe fn eq_at(a: usize, b: usize, e: El) -> bool {
    match e {
        El::Int => *(a as *const i64) == *(b as *const i64),
        El::Float => *(a as *const f64) == *(b as *const f64),
        El::Bool => *(a as *const u8) == *(b as *const u8),
        El::Dyn => eq(&*(a as *const V), &*(b as *const V)),
        El::Str => *(a as *const Str) == *(b as *const Str),
        El::P(r) => {
            let (a, b) = (*(a as *const usize), *(b as *const usize));
            match &prog().reps[r as usize] {
                Rep::Bytes => vec_of::<u8>(a) == vec_of::<u8>(b),
                Rep::List(e) => by_el!(num(*e), X => {
                    let (x, y) = (vec_of::<X>(a), vec_of::<X>(b));
                    x.len() == y.len() && x.iter().zip(y).all(|(x, y)| eq_at(x as *const X as usize, y as *const X as usize, *e))
                }),
                Rep::Rec { fields, .. } => a == b || fields.iter().all(|(_, e, off)| eq_at(a + off, b + off, *e)),
                Rep::Box(e) => eq_at(a + 16, b + 16, *e),
                Rep::One { .. } => a == b,
                Rep::Uni(_) => {
                    let (x, y) = (kind(a), kind(b));
                    if x == y {
                        return a == b || eq_at(&raw const a as usize, &raw const b as usize, El::P(x));
                    }
                    // Int bywa równy Float, a w pudełku Dyn może być cokolwiek.
                    let loose = |r: u32| matches!(prog().reps[r as usize], Rep::Box(El::Dyn | El::Int | El::Float));
                    loose(x) && loose(y) && eq(&copy_v(&raw const a as usize, El::P(x)), &copy_v(&raw const b as usize, El::P(y)))
                }
                _ => false,
            }
        }
    }
}
pub fn num(e: El) -> u32 {
    match e {
        El::Int => 0,
        El::Float => 1,
        El::Bool => 2,
        El::Dyn => 16,
        El::Str => 17,
        El::P(r) => 16 + r,
    }
}

// ---------- dane programu ----------

pub struct Rd(*const u8);
impl Rd {
    fn at(off: u32) -> Rd {
        Rd(unsafe { prog().data.add(off as usize) })
    }
    fn n(&mut self) -> u32 {
        unsafe {
            let x = (self.0 as *const u32).read_unaligned();
            self.0 = self.0.add(4);
            x
        }
    }
    fn long(&mut self) -> u64 {
        self.n() as u64 | (self.n() as u64) << 32
    }
    fn bytes(&mut self) -> &'static [u8] {
        let (off, len) = (self.n(), self.n());
        unsafe { std::slice::from_raw_parts(prog().data.add(off as usize), len as usize) }
    }
    fn s(&mut self) -> &'static str {
        // SAFETY: kompilator zapisuje tu tylko teksty.
        unsafe { std::str::from_utf8_unchecked(self.bytes()) }
    }
    fn opt(&mut self) -> Option<&'static str> {
        if self.n() == 0 { None } else { Some(self.s()) }
    }
}

// Zmienne złapane przez funkcję w miejscu: rekord z kopiami.
struct Env(usize, u32);
impl Clone for Env {
    fn clone(&self) -> Env {
        if self.0 != 0 {
            unsafe { *(self.0 as *mut usize) += 1 };
        }
        Env(self.0, self.1)
    }
}
impl Drop for Env {
    fn drop(&mut self) {
        unsafe { unref(self.0, self.1) }
    }
}

// Ramki wygenerowanego kodu nie mają danych do rozwijania stosu, więc panika w pomocniku nie może przez nie
// przejść. Przy panic=unwind każdy pomocnik ją łapie (`guard`) i wraca od razu do najbliższego `enter`, jakby
// main albo domknięcie oddało błąd. Wartości z pominiętych ramek zostają w pamięci. Dzięki temu serwer
// przeżywa panikę w obsłudze żądania. Przy panic=abort (mini) panika kończy program jak dotąd.
#[cfg(panic = "unwind")]
thread_local! {
    // Stos i adres powrotu najbliższego `enter`.
    static BACK: Cell<*const [usize; 2]> = const { Cell::new(std::ptr::null()) };
}
#[inline(always)]
#[cold]
#[inline(never)]
unsafe fn sone_at(o: *mut Str, b: *const Str) {
    write(o, sone(read(o), &*b));
}
fn guard<X>(f: impl FnOnce() -> X) -> X {
    #[cfg(panic = "unwind")]
    return match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(x) => x,
        Err(p) => {
            drop(p);
            escape()
        }
    };
    #[cfg(not(panic = "unwind"))]
    f()
}
#[cfg(panic = "unwind")]
#[cold]
fn escape() -> ! {
    let back = BACK.get();
    if back.is_null() {
        std::process::abort();
    }
    // Fail, nie Type: błąd typu bywa połykany przy próbowaniu kolejnych typów.
    let e = bad(Ctl::Fail(tr("program error: panic in the runtime", "błąd programu: panika w runtime").into())).e;
    // SAFETY: `back` wypełnił `enter`, który jeszcze nie wrócił; dalej są tylko ramki wygenerowanego kodu.
    unsafe {
        let [sp, pc] = *back;
        core::arch::asm!("mov sp, {sp}", "br {pc}", sp = in(reg) sp, pc = in(reg) pc, in("x1") e, options(noreturn))
    }
}

// Wejście do wygenerowanego kodu. Kod trzyma w x28 największy Int, a w d15 nieskończoność. Po panice
// (`escape`) wykonanie wraca do etykiety 2 z błędem w x1. Rejestry mogą być wtedy dowolne, więc wszystkie są
// wymienione jako zmieniane, a x19 i x29, których wymienić nie można, leżą na stosie.
unsafe fn enter(code: usize, a: usize, b: usize, c: usize) -> usize {
    let mut back = [0usize; 2];
    #[cfg(panic = "unwind")]
    let old = BACK.replace(&raw const back);
    let e: usize;
    core::arch::asm!(
        "stp x29, x19, [sp, #-16]!",
        "mov x9, sp",
        "str x9, [{back}]",
        "adr x9, 2f",
        "str x9, [{back}, #8]",
        "blr {f}",
        "2:",
        "ldp x29, x19, [sp], #16",
        f = in(reg) code, back = in(reg) &raw mut back, out("x9") _,
        inout("x0") a => _, inout("x1") b => e, inout("x2") c => _,
        inout("x28") MAX_SAFE as usize => _, inout("d15") f64::INFINITY => _,
        out("x20") _, out("x21") _, out("x22") _, out("x23") _, out("x24") _, out("x25") _, out("x26") _, out("x27") _,
        out("d8") _, out("d9") _, out("d10") _, out("d11") _, out("d12") _, out("d13") _, out("d14") _,
        clobber_abi("C"),
    );
    #[cfg(panic = "unwind")]
    BACK.set(old);
    e
}
unsafe fn run(code: usize, env: usize, arg: V) -> R {
    let mut arg = std::mem::ManuallyDrop::new(arg);
    let mut res = std::mem::MaybeUninit::<V>::uninit();
    match enter(code, env, &raw mut arg as usize, res.as_mut_ptr() as usize) {
        0 => Ok(res.assume_init()),
        e => Err(ctl(e)),
    }
}
fn closure(code: usize, env: Env) -> Dc<dyn Fn(V) -> R> {
    Dc::new(move |v| {
        // Domknięcie trzyma całe `env`. Samo `env.0` skopiowałoby wskaźnik, a zmienne zwolniły się od razu.
        let env = &env;
        unsafe { run(code, env.0, v) }
    })
}

fn ty(r: &mut Rd, env: &Env) -> T {
    match r.n() {
        0 => tp(match r.n() {
            0 => super::P::Int,
            1 => super::P::Money,
            2 => super::P::Float,
            3 => super::P::String,
            4 => super::P::Bool,
            5 => super::P::Html,
            6 => super::P::Date,
            7 => super::P::DateTime,
            _ => super::P::Bytes,
        }),
        2 => tlist(ty(r, env)),
        3 => {
            let k = ty(r, env);
            tmap(k, ty(r, env))
        }
        4 => tcap(r.s()),
        5 => tref(r.s()),
        6 => tvar(r.s()),
        7 => {
            let n = r.n();
            tunion((0..n).map(|_| ty(r, env)).collect())
        }
        8 => {
            let base = ty(r, env);
            let code = prog().code + r.n() as usize;
            let src = r.s();
            let h = hints(r);
            trefine(base, closure(code, env.clone()), src, h)
        }
        _ => tany(),
    }
}
fn hints(r: &mut Rd) -> Hints {
    let m = r.n();
    let f = |r: &mut Rd, bit: u32| if m & bit != 0 { Some(f64::from_bits(r.long())) } else { None };
    let i = |r: &mut Rd, bit: u32| if m & bit != 0 { Some(r.long() as i64) } else { None };
    let s = |r: &mut Rd, bit: u32| if m & bit != 0 { Some(r.s()) } else { None };
    Hints {
        min: f(r, 1),
        max: f(r, 2),
        len: i(r, 4),
        minlen: i(r, 8),
        maxlen: i(r, 16),
        re: s(r, 32),
        prefix: s(r, 64),
        min_ex: m & 128 != 0,
        max_ex: m & 256 != 0,
        digits: m & 512 != 0,
        email: m & 1024 != 0,
        ..Default::default()
    }
}
// Typ podany przez kod: numer w tablicy albo typ zbudowany w miejscu, którego nikt więcej nie użyje.
fn typ(t: usize) -> T {
    if t < 1 << 32 {
        let (off, c) = &prog().tys[t];
        return c.get_or_init(|| ty(&mut Rd::at(*off), &Env(0, 0))).clone();
    }
    unsafe { Rc::from_raw(t as *const Ty) }
}
fn wh<X>(off: u32, go: impl FnOnce(&Wh) -> X) -> X {
    let r = &mut Rd::at(off);
    match r.n() {
        0 => go(&Wh::S(r.s())),
        _ => {
            let (a, b) = (r.s(), r.s());
            go(&Wh::Field(a, b))
        }
    }
}
unsafe fn args(p: *mut V, n: u32) -> Vec<V> {
    (0..n as usize).map(|i| read(p.add(i))).collect()
}
unsafe fn named(r: &mut Rd, p: *mut V, n: u32) -> Vec<(&'static str, V)> {
    (0..n as usize).map(|i| (r.s(), read(p.add(i)))).collect()
}

// ---------- pomocnicy ----------

pub struct Addr(pub *const ());
unsafe impl Sync for Addr {}

macro_rules! helpers {
    ($($n:ident($($a:ident: $t:ty),* $(,)?) $(-> $r:ty)? $b:block)*) => {
        // `guard`: patrz `enter`.
        $(pub unsafe extern "C" fn $n($($a: $t),*) $(-> $r)? { guard(move || $b) })*
        // Nazwa i adres każdego pomocnika. Numer to miejsce w tej tablicy.
        #[used]
        pub static TABLE: [(&str, Addr); [$(stringify!($n)),*].len()] = [$((stringify!($n), Addr($n as *const ()))),*];
    };
}
macro_rules! builtins {
    ($($n:ident $f:ident($($a:ident),*);)*) => {
        helpers_all! { $($n(o: *mut V, $($a: *mut V),*) -> Ri { out(o, $f($(read($a)),*)) })* }
    };
}
macro_rules! helpers_all {
    ($($b:tt)*) => {
        helpers! {
            // Zwalnianie: adres miejsca albo sam wskaźnik (FREE_PTR).
            free(p: usize, how: usize) {
                let rep = (how & 0xffffff) as u32;
                let el = El::of(rep + 16);
                match el {
                    El::P(r) => {
                        let b = if how & FREE_PTR != 0 { p } else { *(p as *const usize) };
                        if how & FREE_REF != 0 { unref(b, r) } else { free_block(b, r) }
                    }
                    e => drop_at(p, e),
                }
            }
            err_int(n: i64) -> usize { bad(int_err(Some(n))).e }
            err_mul() -> usize { bad(int_err(None)).e }
            err_fin() -> usize { bad(Ctl::Type(tr("number out of range", "liczba poza zakresem").into())).e }
            err_rem(a: i64) -> usize { bad(Ctl::Type(t!("remainder works only on Int: {} % 0", "reszta z dzielenia tylko dla Int: {} % 0", a).into())).e }
            err_div() -> usize { bad(Ctl::Type(tr("division by zero", "dzielenie przez zero").into())).e }
            err_at(i: i64, n: i64) -> usize { bad(Ctl::Type(t!("at: index {} is outside a list of length {}", "at: indeks {} poza listą o długości {}", i, n))).e }

            // Pamięć.
            alloc(size: usize) -> usize {
                let p = std::alloc::alloc(Layout::from_size_align_unchecked(size, 16)) as *mut usize;
                *p = 1;
                p as usize
            }
            rec_copy(p: usize, rep: u32) -> usize {
                let Rep::Rec { size, fields, .. } = &prog().reps[rep as usize] else { unreachable!() };
                let to = block(*size, rep);
                for (_, e, off) in fields {
                    clone_at(p + off, to + off, *e);
                }
                unref(p, rep);
                to
            }
            str_inc(p: *const Str) { std::mem::forget((*p).clone()) }
            dyn_inc(p: *const V) { std::mem::forget((*p).clone()) }
            tv_(o: *mut V, p: usize, el: u32) { write(o, tv(p, El::of(el))) }
            fv_(o: usize, v: *mut V, el: u32) -> Ri {
                match fv(read(v), El::of(el), o) { Ok(()) => fine(0), Err(e) => bad(e) }
            }
            // Wartość innego rodzaju: lista z innymi elementami, unia jako inna unia albo jako jej człon.
            conv(o: usize, to: u32, p: usize, from: u32) -> Ri {
                if let (El::P(f), El::P(t)) = (El::of(from), El::of(to)) {
                    if let Rep::Uni(_) = &prog().reps[f as usize] {
                        let k = kind(*(p as *const usize));
                        if match &prog().reps[t as usize] { Rep::Uni(a) => a.contains(&k), _ => k == t } {
                            *(o as *mut usize) = *(p as *const usize);
                            return fine(0);
                        }
                    }
                }
                match fv(tv(p, El::of(from)), El::of(to), o) { Ok(()) => fine(0), Err(e) => bad(e) }
            }
            same(a: usize, b: usize, el: u32) -> bool { eq_at(a, b, El::of(el)) }

            // Teksty.
            s_eq(a: *const Str, b: *const Str) -> bool { *a == *b }
            s_cmp(a: *const Str, b: *const Str) -> i64 { (*a).cmp(&*b) as i64 }
            s_cat(o: *mut Str, p: *const *const Str, n: usize) {
                let p = std::slice::from_raw_parts(p, n);
                let mut w = [""; 16];
                for (w, p) in w.iter_mut().zip(p) { *w = (**p).as_str(); }
                write(o, scat(&w[..n]))
            }
            s_add(o: *mut Str, p: *const *const Str, n: usize) {
                let p = std::slice::from_raw_parts(p, n);
                let mut w = [""; 16];
                for (w, p) in w.iter_mut().zip(p) { *w = (**p).as_str(); }
                write(o, sadd(read(o), &w[..n]))
            }
            // Dopisuje do `o` teksty z listy od i do end (patrz copy_loop) i oddaje następne i.
            s_all(o: *mut Str, l: usize, i: i64, end: i64) -> Ri {
                let l = vec_of::<Str>(l);
                if i >= end { return fine(i as usize) }
                if i < 0 || end as usize > l.len() {
                    return bad(at_err(if i < 0 { i } else { i.max(l.len() as i64) }, l.len()));
                }
                write(o, sall(read(o), &l[i as usize..end as usize]));
                fine(end as usize)
            }
            s_one(o: *mut Str, b: *const Str) {
                if !sput(&mut *o, &*b) { sone_at(o, b) }
            }
            s_int(o: *mut Str, n: i64) { write(o, int_str(n)) }
            s_len(a: *const Str) -> i64 { slen((*a).as_str()) }
            s_trim(o: *mut Str, a: *const Str) { write(o, trim_(&*a)) }
            s_parse(o: *mut V, a: *const Str) { write(o, parse_((*a).as_str()).map_or_else(|| vsing("NotANumber"), V::Int)) }
            // Liczby z tekstu; 0, gdy któreś słowo nie jest liczbą.
            s_ints(a: *const Str) -> usize { ints_((*a).as_str()).map_or(0, |xs| raw(Rc::new(xs))) }
            s_char(o: *mut Str, n: i64) -> Ri { out(o, char_(n)) }
            s_has(a: *const Str, b: *const Str) -> bool { str_contains((*a).as_str(), (*b).as_str()) }
            s_starts(a: *const Str, b: *const Str) -> bool { (*a).as_bytes().starts_with((*b).as_bytes()) }
            s_split(a: *const Str, b: *const Str) -> usize { raw(split_(&*a, (*b).as_str()).list()) }
            // Pierwszy znak tekstu spod `p`; oddaje jego długość w bajtach.
            s_first(o: *mut Str, p: *const u8) -> i64 {
                let n = match *p { 0..=0x7f => 1, 0..=0xdf => 2, 0..=0xef => 3, _ => 4 };
                write(o, Str::small(p, n));
                n as i64
            }
            // Kawałek tekstu od miejsca `i` do separatora i miejsce następnego kawałka; po ostatnim −1.
            s_piece(o: *mut Str, a: *const Str, i: i64, p: *const u8, n: usize) -> i64 {
                let (t, sep) = (&*a, std::slice::from_raw_parts(p, n));
                let (b, i) = (t.as_bytes(), i as usize);
                let end = match sep {
                    [x] => Some(find_byte(b, i, *x)).filter(|e| *e < b.len()),
                    _ => t.as_str()[i..].find(std::str::from_utf8_unchecked(sep)).map(|e| i + e),
                };
                write(o, t.cut(i, end.unwrap_or(b.len())));
                end.map_or(-1, |e| (e + n) as i64)
            }
            s_chars(a: *const Str) -> usize { raw(chars_(&*a).list()) }
            s_swap(o: *mut Str, a: *const Str, x: *const Str, y: *const Str) { write(o, swap_(&*a, (*x).as_str(), (*y).as_str())) }
            s_join(o: *mut Str, l: usize, sep: *const Str) {
                let l = std::mem::ManuallyDrop::new(Strs::L(rc::<Str>(l)));
                write(o, join_(&l, (*sep).as_str()))
            }

            // Listy.
            l_new(el: u32, n: usize) -> usize {
                by_el!(el, X => {
                    if n == 0 { return raw(Rc::new(Vec::<V>::new())) }
                    let mut v = Vec::<X>::with_capacity(n);
                    // SAFETY: wygenerowany kod od razu wpisuje wszystkie elementy.
                    v.set_len(n);
                    raw(Rc::new(v))
                })
            }
            l_room(el: u32, n: usize) -> usize {
                by_el!(el, X => raw(Rc::new(if n == 0 { Vec::<X>::new() } else { Vec::<X>::with_capacity(n) })))
            }
            l_push(l: usize, x: usize, el: u32) -> usize { by_el!(el, X => raw(lpush(rc::<X>(l), read(x as *const X)))) }
            l_cat(a: usize, b: usize, el: u32) -> usize {
                if vec_of::<u8>(a).is_empty() && *(a as *const usize) == 1 {
                    by_el!(el, X => drop(rc::<X>(a)));
                    return b;
                }
                by_el!(el, X => {
                    let r = lcat(rc::<X>(a), rc::<X>(b));
                    raw(r)
                })
            }
            l_rev(l: usize, el: u32) -> usize { by_el!(el, X => raw(lrev(rc::<X>(l)))) }
            // Lista, w której wolno zmienić element i: ta sama albo kopia, gdy ma innych właścicieli. Przy błędzie
            // zostaje u tego, kto ją miał.
            l_set(l: usize, i: i64, el: u32) -> Ri {
                let n = vec_of::<u8>(l).len();
                if i as u64 >= n as u64 { return bad(set_err(tr("a list", "listą"), i, n)) }
                by_el!(el, X => fine(only::<X>(l)))
            }
            // To samo dla bajtów, w których na pozycji i stanie x.
            bytes_set(b: usize, i: i64, x: i64) -> Ri {
                let n = vec_of::<u8>(b).len();
                if i as u64 >= n as u64 { return bad(set_err(tr("bytes", "bajtami"), i, n)) }
                if x as u64 > 255 { return bad(set_byte(x)) }
                fine(only::<u8>(b))
            }
            l_has(l: usize, x: usize, el: u32) -> bool {
                by_el!(el, X => vec_of::<X>(l).iter().any(|y| eq_at(x, y as *const X as usize, El::of(el))))
            }
            l_distinct(l: usize, el: u32) -> usize {
                let r = by_el!(el, X => {
                    let mut to: Vec<X> = vec![];
                    for x in vec_of::<X>(l).iter() {
                        if !to.iter().any(|y| eq_at(x as *const X as usize, y as *const X as usize, El::of(el))) {
                            to.push(x.clone());
                        }
                    }
                    raw(Rc::new(to))
                });
                r
            }
            l_same(l: usize, el: u32) -> usize {
                if el == 0 { raw(lsort_same(rc::<i64>(l))) } else { raw(ssort(Strs::L(rc::<Str>(l))).list()) }
            }
            // Lista ułożona według kluczy policzonych wcześniej. Zabiera listę, klucze tylko czyta.
            l_sort(l: usize, el: u32, ks: usize, k: u32) -> Ri {
                let at = match k {
                    0 => { let mut v: Vec<(i64, usize)> = vec_of::<i64>(ks).iter().copied().zip(0..).collect(); v.sort_unstable(); Ok(v.into_iter().map(|x| x.1).collect()) }
                    17 => { let mut v: Vec<(&Str, usize)> = vec_of::<Str>(ks).iter().zip(0..).collect(); v.sort_unstable(); Ok(v.into_iter().map(|x| x.1).collect()) }
                    _ => order_v(by_el!(k, X => vec_of::<X>(ks).iter().map(|x| copy_v(x as *const X as usize, El::of(k))).zip(0..).collect())),
                };
                match at {
                    Ok(at) => fine(by_el!(el, X => raw(arrange(rc::<X>(l), at)))),
                    Err(e) => {
                        unref(l, prog().reps.iter().position(|r| matches!(r, Rep::List(e) if num(*e) == el)).unwrap_or(0) as u32);
                        bad(e)
                    }
                }
            }

            // Wartości dynamiczne.
            v_add(o: *mut V, a: *mut V, b: *mut V) -> Ri { out(o, add(read(a), read(b))) }
            v_sub(o: *mut V, a: *mut V, b: *mut V) -> Ri { out(o, sub(read(a), read(b))) }
            v_mul(o: *mut V, a: *mut V, b: *mut V) -> Ri { out(o, mul(read(a), read(b))) }
            v_div(o: *mut V, a: *mut V, b: *mut V) -> Ri { out(o, div(read(a), read(b))) }
            v_rem(o: *mut V, a: *mut V, b: *mut V) -> Ri { out(o, rem(read(a), read(b))) }
            v_neg(o: *mut V, a: *mut V) -> Ri { out(o, neg(read(a))) }
            v_eq(a: *const V, b: *const V) -> bool { eq(&*a, &*b) }
            v_cmp(a: *const V, b: *const V) -> Ri { match cmp(&*a, &*b) { Ok(n) => fine(n as i64 as usize), Err(e) => bad(e) } }
            v_bool(a: *mut V) -> Ri { match bool_(read(a)) { Ok(b) => fine(b as usize), Err(e) => bad(e) } }
            v_iter(a: *mut V) -> Ri { match iter_(read(a)) { Ok(l) => fine(raw(l)), Err(e) => bad(e) } }
            v_widen(a: *mut V) { write(a, widen(read(a))) }
            v_str(a: *const V, b: *const Str) -> bool { is_str(&*a, (*b).as_str()) }
            v_is(t: usize, a: *const V) -> bool { is(&typ(t), &*a) }
            v_named(a: *const V, n: u32) -> bool {
                match &*a { V::Rec(o) => same_name(o.n, Rd::at(n).s()), V::Var(o) => same_name(o.n, Rd::at(n).s()), _ => false }
            }
            v_len(a: *const V) -> i64 { match &*a { V::List(l) => l.len() as i64, _ => -1 } }
            v_idx(o: *mut V, a: *const V, i: usize) { write(o, idx(&*a, i)) }
            conform_(o: *mut V, t: usize, a: *mut V, w: u32) -> Ri { let t = typ(t); wh(w, |w| out(o, conform(&t, read(a), w))) }
            // 1: wartość pasuje i jest w `o`; 0: nie pasuje.
            v_as(o: *mut V, t: usize, a: *mut V) -> Ri {
                match as_(&typ(t), read(a)) {
                    Ok(Some(v)) => { write(o, v); fine(1) }
                    Ok(None) => fine(0),
                    Err(e) => bad(e),
                }
            }
            v_strict(o: *mut V, t: usize, a: *mut V, src: u32) -> Ri { out(o, as_strict(&typ(t), read(a), Rd::at(src).s())) }
            ty_new(t: usize, env: usize, rep: u32) -> usize {
                let e = Env(env, rep);
                Rc::into_raw(ty(&mut Rd::at(prog().tys[t].0), &e)) as usize
            }
            v_single(o: *mut V, name: u32) { write(o, vsing(Rd::at(name).s())) }
            v_dec(o: *mut V, t: u32) { write(o, dec_lit(Rd::at(t).s())) }
            v_mk(o: *mut V, d: u32, p: *mut V) -> Ri {
                let r = &mut Rd::at(d);
                let (var, n, k) = (r.n(), r.s(), r.n());
                let given = named(r, p, k);
                out(o, if var != 0 { mkv(n, given) } else { mk(n, given) })
            }
            v_with(o: *mut V, a: *mut V, d: u32, p: *mut V) -> Ri {
                let r = &mut Rd::at(d);
                let k = r.n();
                out(o, with(read(a), named(r, p, k)))
            }
            v_field(o: *mut V, a: *const V, n: u32) -> Ri { out(o, field_ref(&*a, Rd::at(n).s())) }
            v_take(o: *mut V, a: *mut V, n: u32) -> Ri { out(o, take_field(&mut *a, Rd::at(n).s())) }
            // Wartości: obiekt, argumenty bez nazw, argumenty z nazwami.
            v_call(o: *mut V, d: u32, p: *mut V) -> Ri {
                let r = &mut Rd::at(d);
                let (n, line, pos, nam, tys) = (r.s(), r.n(), r.n(), r.n(), r.n());
                let obj = read(p);
                let a = args(p.add(1), pos);
                let b = named(r, p.add(1 + pos as usize), nam);
                let t = (0..tys).map(|_| typ(r.n() as usize)).collect();
                out(o, call(obj, n, a, b, t, line as usize))
            }
            v_nomatch(d: u32, p: *mut V) -> usize {
                let r = &mut Rd::at(d);
                let (f, line, n) = (r.s(), r.n(), r.n());
                bad(nomatch(args(p, n), f, line as usize)).e
            }
            v_orblock() -> usize { bad(orblock_end()).e }
            v_tried(v: *const V) -> usize { bad(Ctl::Tried((*v).clone())).e }
            v_fn(o: *mut V, code: usize, env: usize, rep: u32) { write(o, V::Fn(closure(code, Env(env, rep)))) }
            v_apply(o: *mut V, f: *const V, x: *mut V) -> Ri { out(o, apply(&*f, read(x))) }
            // Html z kawałków: stały tekst (0) i wartość (jej miejsce, Spot z html.rs).
            v_html(o: *mut V, d: u32, p: *mut V) -> Ri {
                let r = &mut Rd::at(d);
                let (k, n) = (r.n(), r.n());
                let vs = args(p, n);
                let mut vs = vs.iter();
                let mut b = String::new();
                for _ in 0..k {
                    let put = match r.n() {
                        0 => { b.push_str(r.s()); continue }
                        1 => html_part,
                        2 => html_attr,
                        3 => html_url,
                        _ => html_tag,
                    };
                    if let Err(e) = put(&mut b, vs.next().unwrap()) { return bad(e) }
                }
                write(o, V::Html(Str::new(&b)));
                fine(0)
            }
            map_get_(o: *mut V, m: *const V, k: *const V) -> Ri { out(o, map_get(&*m, &*k)) }
            map_take_(o: *mut V, m: *mut V, k: *const V) -> Ri { out(o, map_take(&*k, &mut *m)) }
            map_ftake(o: *mut V, m: *mut V, k: *const V, f: u32) -> Ri { out(o, field_map_take(&*k, &mut *m, Rd::at(f).s())) }
            map_has_(m: *const V, k: *const V) -> Ri { match map_has(&*m, &*k) { Ok(b) => fine(b as usize), Err(e) => bad(e) } }
            i_op(op: u32, a: i64, b: i64) -> Ri {
                match match op { 0 => i_bit_and(a, b), 1 => i_bit_or(a, b), 2 => i_bit_xor(a, b), 3 => i_shift_left(a, b), _ => i_shift_right(a, b) } {
                    Ok(n) => fine(n as usize),
                    Err(e) => bad(e),
                }
            }
            byte(b: usize, i: i64) -> Ri {
                let b = std::mem::ManuallyDrop::new(rc::<u8>(b));
                match byte_at(&b, i) { Ok(n) => fine(n as usize), Err(e) => bad(e) }
            }

            // Zasoby.
            write_(o: *mut V, c: *const V, t: *const Str, line: usize) -> Ri { out(o, term_write(&*c, (*t).as_str(), line)) }
            random(c: *const V, a: i64, b: i64, line: usize) -> Ri {
                match rnd_int(&*c, a, b, line) { Ok(n) => fine(n as usize), Err(e) => bad(e) }
            }
            // random.choice: kopia wylosowanego elementu w `o`.
            choice(o: usize, c: *const V, l: usize, el: u32, line: usize) -> Ri {
                let e = El::of(el);
                let r = by_el!(el, X => match rnd_at(&*c, vec_of::<X>(l).len()) {
                    Some(i) => { clone_at(&raw const vec_of::<X>(l)[i] as usize, o, e); Ok(()) }
                    None => {
                        let l = vec_of::<X>(l).iter().map(|x| copy_v(x as *const X as usize, e)).collect();
                        call((*c).clone(), "choice", vec![V::List(Rc::new(l))], vec![], vec![], line).and_then(|v| fv(v, e, o))
                    }
                });
                match r { Ok(()) => fine(0), Err(e) => bad(e) }
            }
            // Wiersze: wskaźnik do Lines, a gdy funkcja oddała błąd jako wartość, 0 i wartość w `o`.
            lines(o: *mut V, d: u32, p: *mut V) -> Ri {
                let r = &mut Rd::at(d);
                let (name, line, pos, nam, _) = (r.s(), r.n(), r.n(), r.n(), r.n());
                let obj = read(p);
                let a = args(p.add(1), pos);
                let b = named(r, p.add(1 + pos as usize), nam);
                match lines_open(obj, name, a, b, line as usize) {
                    Ok(Ok(l)) => fine(Box::into_raw(Box::new(Open { rc: 1, lines: l })) as usize),
                    Ok(Err(v)) => { write(o, v); fine(0) }
                    Err(e) => bad(e),
                }
            }
            lines_bad(v: *mut V) -> usize { match for_lines(Err(read(v))) { Err(e) => bad(e).e, Ok(_) => 0 } }
            lines_next(o: *mut Str, l: *mut Open) -> Ri {
                match (*l).lines.next() {
                    Ok(Some(t)) => { write(o, t); fine(1) }
                    Ok(None) => fine(0),
                    Err(e) => bad(e),
                }
            }
            // Kawałek jako wskaźnik, a na końcu 0.
            chunks_next(l: *mut Open) -> Ri {
                match (*l).lines.chunk() {
                    Ok(Some(b)) => fine(raw(b)),
                    Ok(None) => fine(0),
                    Err(e) => bad(e),
                }
            }
            $($b)*
        }
    };
}
builtins! {
    b_segments_ b_segments(a);
    b_parse_int_ b_parse_int(a);
    b_parse_ints_ b_parse_ints(a);
    b_parse_money_ b_parse_money(a);
    b_parse_float_ b_parse_float(a);
    b_parse_date_ b_parse_date(a);
    b_to_string_ b_to_string(a);
    b_to_json_ b_to_json(a);
    b_to_float_ b_to_float(a);
    b_to_money_ b_to_money(a, b);
    b_round_ b_round(a, b);
    b_floor_ b_floor(a);
    b_abs_ b_abs(a);
    b_min_ b_min(a, b);
    b_max_ b_max(a, b);
    b_sqrt_ b_sqrt(a);
    b_sum_ b_sum(a);
    b_distinct_ b_distinct(a);
    b_sort_by_ b_sort_by(a, b);
    b_group_by_ b_group_by(a, b);
    b_len_ b_len(a);
    b_at_ b_at(a, b);
    b_replace_at_ b_replace_at(a, b, c);
    b_join_ b_join(a, b);
    b_split_ b_split(a, b);
    b_chars_ b_chars(a);
    b_char_ b_char(a);
    b_trim_ b_trim(a);
    b_lower_ b_lower(a);
    b_upper_ b_upper(a);
    b_remove_ b_remove(a, b);
    b_drop_prefix_ b_drop_prefix(a, b);
    b_pad_left_ b_pad_left(a, b, c);
    b_starts_with_ b_starts_with(a, b);
    b_contains_ b_contains(a, b);
    b_matches_ b_matches(a, b);
    b_only_digits_ b_only_digits(a);
    b_nip_checksum_ok_ b_nip_checksum_ok(a);
    b_valid_email_ b_valid_email(a);
    b_put_ b_put(a, b, c);
    b_drop_key_ b_drop_key(a, b);
    b_keys_ b_keys(a);
    b_values_ b_values(a);
    b_bytes_ b_bytes(a);
    b_to_bytes_ b_to_bytes(a);
    b_to_text_ b_to_text(a);
    b_to_hex_ b_to_hex(a);
    b_slice_ b_slice(a, b, c);
    b_sha256_ b_sha256(a);
    b_bit_and_ b_bit_and(a, b);
    b_bit_or_ b_bit_or(a, b);
    b_bit_xor_ b_bit_xor(a, b);
    b_shift_left_ b_shift_left(a, b);
    b_shift_right_ b_shift_right(a, b);
    b_empty_map_ b_empty_map();
    b_password_hash_ b_password_hash(a, b);
    b_password_matches_ b_password_matches(a, b);
}

// ---------- start programu ----------

// Czyta opis programu i przygotowuje tablice. `data` i `code` muszą żyć do końca programu.
unsafe fn load(data: *const u8, code: usize, ones: usize) -> Rd {
    *(&raw mut PROG) = Some(Prog { data, code, reps: vec![], tys: vec![] });
    let mut r = Rd::at(0);
    // Na początku danych leży położenie nagłówka.
    r = Rd::at(r.n());
    let mut reps = vec![];
    for i in 0..r.n() {
        reps.push(match r.n() {
            0 => Rep::Dyn,
            1 => Rep::Str,
            2 => Rep::Bytes,
            3 => Rep::Lines,
            4 => Rep::List(El::of(r.n())),
            7 => {
                let (name, at) = (r.s(), ones + 16 * r.n() as usize);
                // Licznik tak duży, że zwalnianie nigdy nie dojdzie do zera.
                *(at as *mut usize) = 1 << 62;
                *(at as *mut usize).add(1) = i as usize;
                Rep::One { name, at, v: OnceCell::new() }
            }
            8 => Rep::Box(El::of(r.n())),
            9 => Rep::Uni((0..r.n()).map(|_| r.n()).collect()),
            k => {
                let (name, size, n) = (r.s(), r.n() as usize, r.n());
                Rep::Rec { var: k == 6, name, size, fields: (0..n).map(|_| (r.s(), El::of(r.n()), r.n() as usize)).collect() }
            }
        });
    }
    let tys = (0..r.n()).map(|_| (r.n(), OnceCell::new())).collect();
    *(&raw mut PROG) = Some(Prog { data, code, reps, tys });
    init_builtins();
    let none = Env(0, 0);
    for _ in 0..r.n() {
        let (kind, name) = (r.n(), r.s());
        let mut fields = |r: &mut Rd| -> Fields { (0..r.n()).map(|_| (r.s(), ty(r, &none))).collect() };
        match kind {
            0 => defrec(name, fields(&mut r)),
            1 => defvar(name, None),
            2 => defvar(name, Some(fields(&mut r))),
            _ => defnamed(name, ty(&mut r, &none)),
        }
    }
    init_variants();
    r
}

fn spec(r: &mut Rd) -> (&'static str, Spec) {
    let name = r.s();
    let ty = r.s();
    let mut o = || r.opt();
    let mut sp = Spec {
        mk: maker(ty).1,
        ty,
        url: o(),
        now: o(),
        fake: None,
        seed: o(),
        seed_env: o(),
        listen: o(),
        token_env: o(),
        login_env: o(),
        ca: o(),
        dir: o(),
        args: None,
        input: o(),
        cors: o(),
        public: None,
        late: None,
    };
    let fake = r.n();
    if fake != 0 {
        let code = prog().code + fake as usize;
        sp.fake = Some(Box::leak(Box::new(move |v| unsafe { run(code, 0, v) })));
    }
    if r.n() != 0 {
        let v: Vec<&'static str> = (0..r.n()).map(|_| r.s()).collect();
        sp.args = Some(Box::leak(v.into_boxed_slice()));
    }
    match r.n() {
        0 => {}
        1 => sp.public = Some(Public::Dir(r.s())),
        _ => {
            let v: Vec<(&'static str, &'static [u8])> = (0..r.n()).map(|_| (r.s(), r.bytes())).collect();
            sp.public = Some(Public::Files(Box::leak(v.into_boxed_slice())));
        }
    }
    // Tylko Server ma to w danych: 0 to None, a 1 to lista.
    if sp.ty == "Server" && r.n() != 0 {
        let v: Vec<&'static str> = (0..r.n()).map(|_| r.s()).collect();
        sp.late = Some(Box::leak(v.into_boxed_slice()));
    }
    (name, sp)
}

#[cfg(sowa_guard)]
struct Guard(isize);
#[cfg(sowa_guard)]
impl Drop for Guard {
    fn drop(&mut self) {
        let n = LIVE.load(std::sync::atomic::Ordering::Relaxed) - self.0;
        eprintln!("{}", t!("\nMEMORY: {} blocks left", "\nPAMIĘĆ: zostało {} bloków", n));
    }
}

// Uruchamia program: main dostaje tablicę zasobów w kolejności parametrów. `own`: to gotowy program, a nie
// `sowa run --native` w pamięci kompilatora, więc może się podzielić na procesy (runtime/server.rs).
pub unsafe fn start(data: *const u8, code: usize, ones: usize, own: bool) {
    let mut r = load(data, code, ones);
    let main = code + r.n() as usize;
    let count = r.n();
    if count >> 31 != 0 {
        program_limits(r.n(), r.n(), r.n());
    }
    if count >> 30 & 1 != 0 {
        let processes = r.n();
        server_setup(if own { processes } else { 0 }, r.n() != 0, r.n());
    }
    let params: Vec<&'static str> = (0..count & !(3 << 30)).map(|_| r.s()).collect();
    let specs: Vec<(&'static str, Spec)> = (0..r.n()).map(|_| spec(&mut r)).collect();
    let go = |res_: &Res| -> R {
        let vs: Result<Vec<V>, Ctl> = params.iter().map(|n| res(res_, n)).collect();
        let mut vs = vs?;
        // Kod zabiera wartości z tablicy.
        vs.set_len(0);
        let mut o = std::mem::MaybeUninit::<V>::uninit();
        match enter(main, 0, vs.as_mut_ptr() as usize, o.as_mut_ptr() as usize) {
            0 => Ok(o.assume_init()),
            e => Err(ctl(e)),
        }
    };
    // Za drugim razem runtime ma już wszystko, co zapamiętuje na później, więc widać tylko wycieki.
    #[cfg(sowa_guard)]
    let go = |r: &Res| -> R {
        // Każdy przebieg ma własną bazę, bo ta zapamiętuje odczytane listy.
        let once = || {
            let _guard = Guard(LIVE.load(std::sync::atomic::Ordering::Relaxed));
            go(&Res::new(&r.spec))
        };
        let _ = once();
        once()
    };
    if specs.iter().any(|s| s.1.ty == "Window") {
        return run_window(&go, specs);
    }
    run_main(&go, specs);
}

// To samo co w ministd.rs, tylko przy prawdziwej `std`, która sama też obsługuje ten sygnał, ale z innym
// komunikatem. Program działa w głównym wątku, a rozmiar jego stosu podaje linker (build.rs).
#[cfg(not(sowa_mini))]
pub mod overflow {
    use std::ffi::{c_int, c_void};

    #[repr(C)]
    struct Action {
        run: usize,
        mask: u32,
        flags: c_int,
    }
    #[repr(C)]
    struct AltStack {
        at: *mut u8,
        size: usize,
        flags: c_int,
    }
    unsafe extern "C" {
        fn write(fd: c_int, from: *const c_void, n: usize) -> isize;
        fn _exit(code: c_int) -> !;
        fn signal(sig: c_int, on: usize) -> usize;
        fn sigaction(sig: c_int, new: *const Action, old: *mut Action) -> c_int;
        fn sigaltstack(new: *const AltStack, old: *mut AltStack) -> c_int;
        fn pthread_self() -> *mut c_void;
        fn pthread_get_stackaddr_np(t: *mut c_void) -> usize;
        fn pthread_get_stacksize_np(t: *mut c_void) -> usize;
    }
    static mut ALT: [u8; 1 << 16] = [0; 1 << 16];
    // Koniec stosu wątku z programem.
    static mut END: usize = 0;

    extern "C" fn on_fault(sig: c_int, info: *const usize, _: *const c_void) {
        // SAFETY: si_addr leży 24 bajty od początku siginfo_t.
        unsafe {
            let at = *info.add(3);
            if at < END + (1 << 16) && at + (1 << 20) > END {
                super::out_rescue();
                let text = super::tr("program error: recursion is too deep\n", "błąd programu: zbyt głęboka rekurencja\n");
                write(2, text.as_ptr() as *const c_void, text.len());
                _exit(1);
            }
            signal(sig, 0);
        }
    }

    pub fn catch() {
        // Obsługa sygnału nie może szukać zmiennej SOWA_LANG, więc język musi być znany wcześniej.
        super::pl();
        // SAFETY: wywoływane raz, z wątku programu, przed jego kodem.
        unsafe {
            let t = pthread_self();
            END = pthread_get_stackaddr_np(t) - pthread_get_stacksize_np(t);
            // SAFETY: END czyta tylko on_fault, w tym samym wątku.
            super::LOW.set(Some(|low| std::mem::replace(unsafe { &mut *(&raw mut END) }, low)));
            let alt = AltStack { at: &raw mut ALT as *mut u8, size: 1 << 16, flags: 0 };
            sigaltstack(&alt, std::ptr::null_mut());
            // SA_ONSTACK | SA_SIGINFO
            let a = Action { run: on_fault as *const () as usize, mask: 0, flags: 0x41 };
            sigaction(10, &a, std::ptr::null_mut());
            sigaction(11, &a, std::ptr::null_mut());
        }
    }
}
