// Runtime Sowy w Ruście. Ten sam plik działa na trzy sposoby:
// - jako moduł kompilatora: `sowa test` i `sowa run` wykonują na nim program bez rustc (vm.rs),
// - w `sowa build` i `sowa run --release` jest doklejany na początek programu i kompilowany razem z nim,
// - w `sowa test --release` to osobna biblioteka, kompilowana raz (rust.rs).
// Dlatego nie używa innych modułów kompilatora, a to, czego używa wygenerowany kod, musi być `pub`.
// Ma wartości, typy w runtime, JSON, formularze, bazę (SQLite z systemu przez FFI), Http przez systemowy libcurl
// i generator liczb losowych w property. Serwer HTTP jest w runtime/server.rs. Bez zależności z crates.io.
//
// Wartości: Int to i64 w zakresie ±(2⁵³-1) jak w JS, Money to i128 ze skalą 10²⁰,
// rekord i wariant to nazwa i pola w kolejności z definicji typu.
#![allow(unused, unsafe_op_in_unsafe_fn, unreachable_code, unused_mut, unused_parens, dead_code, non_snake_case, non_camel_case_types, unused_braces, forgetting_copy_types, while_true)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::borrow::Cow;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::BTreeMap;
use std::ffi::{c_char, c_int, c_long, c_uchar, CStr, CString};
use std::fmt::Write as _;
pub use std::rc::Rc as Dc;

// ---------- język komunikatów ----------

// Komunikaty są po angielsku, a z SOWA_LANG=pl po polsku. Oba brzmienia stoją obok siebie w kodzie, a język
// wybiera się przy wypisywaniu, więc plik programu nie zależy od języka, w którym działa kompilator.
#[cold]
#[inline(never)]
pub fn pl() -> bool {
    // 0: jeszcze nie wiadomo, 1: angielski, 2: polski. Potem czyta to też obsługa sygnałów, która nie może
    // szukać zmiennej.
    static LANG: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(0);
    let known = LANG.load(core::sync::atomic::Ordering::Relaxed);
    if known > 0 {
        return known == 2;
    }
    let pl = std::env::var("SOWA_LANG").is_ok_and(|l| l == "pl");
    LANG.store(1 + pl as u8, core::sync::atomic::Ordering::Relaxed);
    pl
}
// Stały tekst: tr("po angielsku", "po polsku").
#[cold]
#[inline(never)]
pub fn tr<'a>(en: &'a str, pl_: &'a str) -> &'a str {
    if pl() { pl_ } else { en }
}
// Jak format!, ale z dwoma wzorami: t!("po angielsku {x}", "po polsku {x}", argumenty). Argumenty są wspólne.
macro_rules! t {
    ($en:literal, $pl:literal $(, $($arg:tt)*)?) => {
        if pl() { format!($pl $(, $($arg)*)?) } else { format!($en $(, $($arg)*)?) }
    };
}

// ---------- błędy ----------

// Jedno słowo: Result<Int, Ctl> i Result<String, Ctl> wracają z funkcji w rejestrach.
pub struct Ctl(pub Box<Fault>);
pub struct Fault {
    pub why: Why,
    // Dokleja ją maszyna wirtualna (vm.rs). Program z sowa build jej nie ma.
    pub trace: Option<Box<Trace>>,
}
pub enum Why {
    // Wynik `try` w teście: błąd wołanej funkcji.
    Ret(V),
    // Błąd, który `try` oddaje z lambdy. Cofa transakcję, a poza nią jest zwykłym wynikiem lambdy (`settled`).
    Tried(V),
    // Wartość niezgodna z typem: błąd programu.
    Type(String),
    // Niespełniony przykład.
    Fail(String),
    // Błąd SQLite; w transakcji zamienia się na DbError.
    Db(String),
    // terminal.exit w programie uruchomionym przez run_main.
    Exit(i64),
}
pub type R = Result<V, Ctl>;

#[rustfmt::skip]
#[allow(non_snake_case)]
impl Ctl {
    #[cold] #[inline(never)] pub fn Ret(v: V) -> Ctl { Ctl::new(Why::Ret(v)) }
    #[cold] #[inline(never)] pub fn Tried(v: V) -> Ctl { Ctl::new(Why::Tried(v)) }
    #[cold] #[inline(never)] pub fn Type(m: String) -> Ctl { Ctl::new(Why::Type(m)) }
    #[cold] #[inline(never)] pub fn Fail(m: String) -> Ctl { Ctl::new(Why::Fail(m)) }
    #[cold] #[inline(never)] pub fn Db(m: String) -> Ctl { Ctl::new(Why::Db(m)) }
    #[cold] #[inline(never)] pub fn Exit(n: i64) -> Ctl { Ctl::new(Why::Exit(n)) }
    #[inline] fn new(why: Why) -> Ctl { Ctl(Box::new(Fault { why, trace: None })) }
    // Wartość nie pasuje do typu: przy próbowaniu kolejnych typów to nie jest jeszcze błąd.
    pub(crate) fn misfit(&self) -> bool { matches!(self.0.why, Why::Type(_)) }
}

// Miejsce w kodzie: funkcja, plik, linia i jej tekst.
pub struct Spot {
    pub func: &'static str,
    pub file: &'static str,
    pub line: usize,
    pub code: &'static str,
}

// Droga błędu od miejsca, w którym powstał, do main. Jest częścią błędu, więc znika razem z nim, gdy
// program błąd obsłuży.
#[derive(Default)]
pub struct Trace {
    // Po jednym miejscu na funkcję i ile razy pod rząd wystąpiło, bo rekurencja wraca tą samą linią.
    stops: Vec<(&'static Spot, usize)>,
    // Ile wywołań wypadło ze środka, gdy głęboka rekurencja idzie przez kilka miejsc.
    cut: usize,
    // Ostatnie miejsce jest w funkcji, z której błąd jeszcze nie wyszedł.
    open: bool,
    // Parametry funkcji, w której błąd powstał.
    args: Option<Vec<(&'static str, Option<V>)>>,
}
// Tyle miejsc zostaje z początku drogi i tyle z końca.
const STOPS: usize = 8;

impl Ctl {
    // Miejsce w bieżącej funkcji. Błąd idzie od środka na zewnątrz, więc pierwsze jest najdokładniejsze.
    #[cold]
    #[inline(never)]
    pub fn at(&mut self, spot: Option<&'static Spot>) {
        let Some(spot) = spot else { return };
        if matches!(self.0.why, Why::Ret(_) | Why::Tried(_) | Why::Exit(_)) {
            return;
        }
        let t = self.0.trace.get_or_insert_default();
        if !t.open {
            t.open = true;
            match t.stops.as_mut_slice() {
                // Pierwsze miejsce to sam błąd, więc zostaje osobno.
                [_, .., (s, n)] if std::ptr::eq(*s, spot) => *n += 1,
                _ => t.stops.push((spot, 1)),
            }
            if t.stops.len() > 2 * STOPS {
                t.cut += t.stops.remove(STOPS).1;
            }
        }
    }
    // Błąd wychodzi z funkcji.
    pub fn leave(&mut self, args: impl FnOnce() -> Vec<(&'static str, Option<V>)>) {
        if let Some(t) = &mut self.0.trace {
            t.open = false;
            t.args.get_or_insert_with(args);
        }
    }
}

fn terr<T>(msg: impl Into<String>) -> Result<T, Ctl> {
    Err(Ctl::Type(msg.into()))
}

// ---------- pamięć ----------
//
// Programy w Sowie tworzą dużo małych wartości, które żyją krótko. Zwolniony blok do 512 bajtów trafia na
// listę bloków tego rozmiaru w swoim wątku, a następny przydział bierze go stamtąd. Nowe bloki są wycinane
// po kolei z większych kawałków. Małe bloki nie wracają więc do systemu. O większych: patrz BIG_MAX.
//
// Program działa w jednym wątku, a kompilator czasem w kilku i listy przepadałyby razem z wątkiem. Włącza
// je więc dopiero start programu, a w kompilatorze krótkie `sowa check`: blok wzięty wcześniej z System może
// potem trafić na listę, bo ma pełny rozmiar z tej listy.

// Kontrola pamięci w testach (RUSTFLAGS="--cfg sowa_guard"): ile bloków jest w użyciu.
#[cfg(sowa_guard)]
pub static LIVE: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

struct Small;
#[global_allocator]
static ALLOC: Small = Small;

const SMALL_STEP: usize = 16;
const SMALL_MAX: usize = 512;
const SMALL_CHUNK: usize = 64 << 10;
// Większe bloki też wracają na listy, po osiem rozmiarów na każde podwojenie. System oddaje świeże strony
// i zeruje je przy pierwszym zapisie, a program w pętli potrzebuje zwykle znowu tyle samo.
const BIG_MAX: usize = 32 << 20;
const BIG_LISTS: usize = 128;
// Tyle bajtów może czekać na listach. Potem wszystkie wracają do systemu.
const BIG_KEEP: usize = 32 << 20;

struct Pools {
    // Listy wolnych bloków: pierwsze słowo wolnego bloku to adres następnego.
    free: [Cell<*mut u8>; SMALL_MAX / SMALL_STEP + 1],
    // Niewykorzystana część ostatniego kawałka.
    next: Cell<*mut u8>,
    left: Cell<usize>,
    big: [Cell<*mut u8>; BIG_LISTS],
    kept: Cell<usize>,
    keep: usize,
}
thread_local! {
    static POOLS: Pools = const { Pools::new(BIG_KEEP) };
}
// Listy tego wątku. W pętli równoległej: patrz moduł par.
#[inline(always)]
fn pools() -> *const Pools {
    if region() == 0 { main_pools() } else { par::pools() }
}
#[inline(always)]
fn main_pools() -> *const Pools {
    POOLS.with(|p| p as *const Pools)
}
impl Pools {
    const fn new(keep: usize) -> Pools {
        Pools {
            free: [const { Cell::new(std::ptr::null_mut()) }; SMALL_MAX / SMALL_STEP + 1],
            next: Cell::new(std::ptr::null_mut()),
            left: Cell::new(0),
            big: [const { Cell::new(std::ptr::null_mut()) }; BIG_LISTS],
            kept: Cell::new(0),
            keep,
        }
    }
    fn big_take(&self, (i, size): (usize, usize)) -> *mut u8 {
        let x = self.big[i].get();
        if !x.is_null() {
            // SAFETY: pierwsze słowo wolnego bloku to adres następnego.
            self.big[i].set(unsafe { *(x as *mut *mut u8) });
            self.kept.set(self.kept.get() - size);
        }
        x
    }
    unsafe fn big_give(&self, x: *mut u8, (i, size): (usize, usize)) {
        if self.kept.get() + size > self.keep {
            self.big_clear();
        }
        *(x as *mut *mut u8) = self.big[i].get();
        self.big[i].set(x);
        self.kept.set(self.kept.get() + size);
    }
    #[cold]
    #[inline(never)]
    unsafe fn big_clear(&self) {
        for (i, list) in self.big.iter().enumerate() {
            let size = (i % 8 + 9) << (i / 8 + 6);
            let mut x = list.replace(std::ptr::null_mut());
            while !x.is_null() {
                let next = *(x as *mut *mut u8);
                sys_dealloc(x, Layout::from_size_align_unchecked(size, SMALL_STEP));
                x = next;
            }
        }
        self.kept.set(0);
    }
    #[cold]
    #[inline(never)]
    unsafe fn chunk(&self, size: usize) -> *mut u8 {
        let p = System.alloc(Layout::from_size_align_unchecked(SMALL_CHUNK, SMALL_STEP));
        if !p.is_null() {
            self.next.set(p.add(size));
            self.left.set(SMALL_CHUNK - size);
        }
        p
    }
}
#[inline]
fn is_small(size: usize, align: usize) -> bool {
    size <= SMALL_MAX && align <= SMALL_STEP
}
#[cfg(not(sowa_mini))]
static POOLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[inline(always)]
fn pooled() -> bool {
    #[cfg(not(sowa_mini))]
    return POOLED.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(sowa_mini)]
    true
}
pub fn pools_on() {
    #[cfg(not(sowa_mini))]
    POOLED.store(true, std::sync::atomic::Ordering::Relaxed);
}
// Numer listy większych bloków i rozmiar każdego bloku na niej.
#[inline]
fn big_list(size: usize, align: usize) -> Option<(usize, usize)> {
    if size > BIG_MAX || align > SMALL_STEP {
        return None;
    }
    let (s, e) = (size - 1, (size - 1).ilog2() as usize);
    let k = s >> (e - 3) & 7;
    Some(((e - 9) * 8 + k, (k + 9) << (e - 3)))
}
// Rozmiar, z jakim blok bierze się z System: cały rozmiar z listy, na którą może trafić.
#[inline]
unsafe fn full(l: Layout) -> Layout {
    if is_small(l.size(), l.align()) {
        return Layout::from_size_align_unchecked(l.size().next_multiple_of(SMALL_STEP), SMALL_STEP);
    }
    big_list(l.size(), l.align()).map_or(l, |(_, n)| Layout::from_size_align_unchecked(n, SMALL_STEP))
}
// Przed każdym blokiem od FRONTED bajtów zostaje FRONT bajtów. Tekst zrobiony z bajtów trzyma tam nagłówek
// bufora (text_in), więc nie musi ich kopiować. Nowy blok ma tam zera, czyli brak takiego tekstu.
const FRONTED: usize = 64 << 10;
const FRONT: usize = 32;
#[inline]
fn front(l: Layout) -> usize {
    if l.size() >= FRONTED && l.align() <= SMALL_STEP { FRONT } else { 0 }
}
#[inline]
unsafe fn with_front(l: Layout) -> Layout {
    Layout::from_size_align_unchecked(l.size() + front(l), l.align())
}
// Blok z System z miejscem z przodu. Rozmiar podaje `full`.
unsafe fn sys_alloc(l: Layout, zeroed: bool) -> *mut u8 {
    let all = with_front(l);
    let x = if zeroed { System.alloc_zeroed(all) } else { System.alloc(all) };
    if front(l) == 0 || x.is_null() {
        return x;
    }
    std::ptr::write_bytes(x, 0, FRONT);
    x.add(FRONT)
}
unsafe fn sys_dealloc(x: *mut u8, l: Layout) {
    System.dealloc(x.sub(front(l)), with_front(l))
}
// Większy blok: z listy albo z System.
#[inline(never)]
unsafe fn big_alloc(l: Layout, zeroed: bool) -> *mut u8 {
    if let (true, Some(list)) = (pooled(), big_list(l.size(), l.align())) {
        let x = (*pools()).big_take(list);
        if !x.is_null() {
            if zeroed {
                std::ptr::write_bytes(x, 0, l.size());
            }
            return x;
        }
    }
    sys_alloc(full(l), zeroed)
}
#[inline(never)]
unsafe fn big_dealloc(x: *mut u8, l: Layout) {
    match big_list(l.size(), l.align()) {
        Some(list) if pooled() => (*pools()).big_give(x, list),
        _ => sys_dealloc(x, full(l)),
    }
}
unsafe impl GlobalAlloc for Small {
    #[inline]
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        #[cfg(sowa_guard)]
        LIVE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if !is_small(l.size(), l.align()) {
            return big_alloc(l, false);
        }
        if !pooled() {
            return System.alloc(full(l));
        }
        let p = &*pools();
        let n = l.size().div_ceil(SMALL_STEP);
        let free = p.free[n].get();
        if !free.is_null() {
            p.free[n].set(*(free as *mut *mut u8));
            return free;
        }
        // W serwerze z threads.map także wątek serwera, bo oddał tam wcześniej swoje wolne bloki.
        if BACK || region() != 0 {
            let x = par::from_stash(n);
            if !x.is_null() {
                p.free[n].set(*(x as *mut *mut u8));
                return x;
            }
        }
        let size = n * SMALL_STEP;
        let left = p.left.get();
        if left < size {
            return p.chunk(size);
        }
        let next = p.next.get();
        p.next.set(next.add(size));
        p.left.set(left - size);
        next
    }
    #[inline]
    unsafe fn dealloc(&self, x: *mut u8, l: Layout) {
        // Zwolniony blok nie wraca do użytku, a jego treść wskazuje donikąd.
        #[cfg(sowa_guard)]
        if pooled() {
            LIVE.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
            return std::ptr::write_bytes(x, 0xdb, l.size());
        }
        if !is_small(l.size(), l.align()) {
            return big_dealloc(x, l);
        }
        if !pooled() {
            return System.dealloc(x, full(l));
        }
        let free = &(*pools()).free[l.size().div_ceil(SMALL_STEP)];
        *(x as *mut *mut u8) = free.get();
        free.set(x);
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        if !is_small(l.size(), l.align()) {
            #[cfg(sowa_guard)]
            LIVE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return big_alloc(l, true);
        }
        let x = self.alloc(l);
        if !x.is_null() {
            std::ptr::write_bytes(x, 0, l.size());
        }
        x
    }
    unsafe fn realloc(&self, x: *mut u8, l: Layout, size: usize) -> *mut u8 {
        let (old, new) = (is_small(l.size(), l.align()), is_small(size, l.align()));
        if !old && !new {
            let (was, now) = (full(l), full(Layout::from_size_align_unchecked(size, l.align())));
            if was.size() == now.size() {
                return x;
            }
            // Rosnąca lista bierze większy blok z zapasu, a mniejszy tam oddaje. Inaczej w każdym obrocie pętli
            // programu prosiłaby system o nowy, a zapas tylko by rósł.
            if let (true, Some(from), Some(to)) = (pooled(), big_list(l.size(), l.align()), big_list(size, l.align())) {
                let y = (*pools()).big_take(to);
                if !y.is_null() {
                    std::ptr::copy_nonoverlapping(x, y, l.size().min(size));
                    (*pools()).big_give(x, from);
                    return y;
                }
            }
            if front(was) == front(now) {
                let y = System.realloc(x.sub(front(was)), with_front(was), with_front(now).size());
                return if y.is_null() { y } else { y.add(front(now)) };
            }
        }
        if old && new && l.size().div_ceil(SMALL_STEP) == size.div_ceil(SMALL_STEP) {
            return x;
        }
        let y = self.alloc(Layout::from_size_align_unchecked(size, l.align()));
        if !y.is_null() {
            std::ptr::copy_nonoverlapping(x, y, l.size().min(size));
            self.dealloc(x, l);
        }
        y
    }
}

// ---------- liczniki referencji ----------
//
// Rc jak w `std`, ale z licznikiem, z którym pętla może działać w kilku wątkach (patrz „pętle równoległe")
// bez kosztownych działań atomowych. Starsze 24 bity licznika to numer pętli równoległej, w której wartość
// powstała, a 0 to każde inne miejsce. W trakcie pętli wartość z jej numerem widzi tylko wątek, który ją
// utworzył, więc zmienia jej licznik zwyczajnie. Każda inna jest wspólna: wątek zapisuje u siebie, ile
// referencji przybyło, a dodaje je na końcu. Program trzyma ją przez całą pętlę, więc nic jej nie zwolni.
// Wartości z domknięciami i innymi `dyn` trzyma Dc, czyli zwykły Rc. Pętle równoległe ich nie widzą.
//
// W serwerze z threads.map (rodzaj back w rtlib.rs) wątki liczą zlecenie, gdy wątek serwera obsługuje inne
// żądania. Każde zlecenie ma wtedy swój numer, a wątek serwera zmienia liczniki działaniami atomowymi, dopóki trwa
// jakiekolwiek zlecenie. Żądanie, które czeka na swoje, trzyma wszystko, co jego wątki widzą, więc inne żądanie nie
// zwolni takiej wartości ani nie zmieni jej w miejscu: widzi, że ma ją ktoś jeszcze.
const PAR: bool = cfg!(sowa_par);
const BACK: bool = cfg!(sowa_back);
const REFS_BITS: u32 = if usize::BITS == 64 { 40 } else { 31 };
const REFS: usize = (1 << REFS_BITS) - 1;
// Numer trwającej pętli równoległej razy 2^40. W rodzaju back: ile zleceń trwa, a numer ma każdy wątek swój.
static REGION: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);
use core::sync::atomic::Ordering::Relaxed;

#[inline(always)]
fn region() -> usize {
    let r = if PAR { REGION.load(Relaxed) } else { 0 };
    if BACK && r != 0 { par::job() } else { r }
}
#[repr(transparent)]
pub struct Count(core::sync::atomic::AtomicUsize);
impl Count {
    #[inline(always)]
    fn new() -> Count {
        Count(core::sync::atomic::AtomicUsize::new(region() | 1))
    }
    // Czy wartość widzi tylko ten wątek. Wątek serwera może zmienić każdą, której nie ma nikt inny.
    #[inline(always)]
    fn mine(n: usize) -> bool {
        let r = region();
        r == 0 || n & !REFS == r
    }
    // Czy licznik wolno zmienić zwyczajnie, bo żaden inny wątek go teraz nie zmienia.
    #[inline(always)]
    fn plain(n: usize) -> bool {
        if !BACK {
            return Count::mine(n);
        }
        REGION.load(Relaxed) == 0 || {
            let job = par::job();
            job != 0 && n & !REFS == job
        }
    }
    #[inline(always)]
    fn up(&self) {
        let n = self.0.load(Relaxed);
        if Count::plain(n) { self.0.store(n + 1, Relaxed) } else { par::later(self, 1); }
    }
    // Zwraca, czy to była ostatnia referencja.
    #[inline(always)]
    fn down(&self) -> bool {
        let n = self.0.load(Relaxed);
        if Count::plain(n) {
            self.0.store(n - 1, Relaxed);
            n & REFS == 1
        } else {
            // Bez `BACK` kompilator Rusta nie wie, że poza takim serwerem to zawsze false, i każdy program jest wolniejszy.
            par::later(self, -1) && BACK
        }
    }
    #[inline(always)]
    fn one(&self) -> bool {
        let n = self.0.load(Relaxed);
        n & REFS == 1 && Count::mine(n)
    }
}

// Układ jak w `std`, bo czyta go kod z native/: licznik, nieużywane słowo i wartość.
#[repr(C)]
struct Shared<T> {
    rc: Count,
    _weak: usize,
    x: T,
}
pub struct Rc<T: 'static>(std::ptr::NonNull<Shared<T>>, core::marker::PhantomData<Shared<T>>);
impl<T: 'static> Rc<T> {
    #[inline(always)]
    pub fn new(x: T) -> Rc<T> {
        let b = Box::new(Shared { rc: Count::new(), _weak: 1, x });
        Rc(std::ptr::NonNull::from(Box::leak(b)), core::marker::PhantomData)
    }
    #[inline(always)]
    fn at(r: &Rc<T>) -> &Shared<T> {
        // SAFETY: blok żyje, dopóki jest choć jedna referencja.
        unsafe { r.0.as_ref() }
    }
    #[inline(always)]
    pub fn ptr_eq(a: &Rc<T>, b: &Rc<T>) -> bool {
        a.0 == b.0
    }
    // Czy to jedyna referencja.
    #[inline(always)]
    pub fn alone(r: &Rc<T>) -> bool {
        Rc::at(r).rc.one()
    }
    #[inline(always)]
    pub fn get_mut(r: &mut Rc<T>) -> Option<&mut T> {
        // SAFETY: to jedyna referencja.
        if Rc::at(r).rc.one() { Some(unsafe { &mut r.0.as_mut().x }) } else { None }
    }
    #[inline(always)]
    pub fn try_unwrap(r: Rc<T>) -> Result<T, Rc<T>> {
        if !Rc::at(&r).rc.one() {
            return Err(r);
        }
        let r = std::mem::ManuallyDrop::new(r);
        // SAFETY: to jedyna referencja, a blok powstał w new.
        Ok(unsafe { Box::from_raw(r.0.as_ptr()) }.x)
    }
    // Wskaźnik na wartość; blok zaczyna się 16 bajtów wcześniej.
    pub fn into_raw(r: Rc<T>) -> *const T {
        let r = std::mem::ManuallyDrop::new(r);
        unsafe { &raw const (*r.0.as_ptr()).x }
    }
    // SAFETY: p pochodzi z into_raw.
    pub unsafe fn from_raw(p: *const T) -> Rc<T> {
        let b = unsafe { (p as *mut u8).sub(std::mem::offset_of!(Shared<T>, x)) } as *mut Shared<T>;
        Rc(unsafe { std::ptr::NonNull::new_unchecked(b) }, core::marker::PhantomData)
    }
    #[inline(never)]
    unsafe fn free(b: *mut Shared<T>) {
        if core::any::TypeId::of::<T>() == core::any::TypeId::of::<Vec<Str>>() {
            // SAFETY: T to Vec<Str>, a nikt inny już jej nie widzi.
            drop_all(unsafe { &mut *(&raw mut (*b).x).cast::<Vec<Str>>() });
        }
        drop(unsafe { Box::from_raw(b) })
    }
}
impl<T: Clone + 'static> Rc<T> {
    #[inline(always)]
    pub fn make_mut(r: &mut Rc<T>) -> &mut T {
        if !Rc::at(r).rc.one() {
            *r = Rc::new(T::clone(r));
        }
        // SAFETY: to jedyna referencja.
        unsafe { &mut r.0.as_mut().x }
    }
}
impl<T: 'static> Drop for Rc<T> {
    #[inline(always)]
    fn drop(&mut self) {
        if Rc::at(self).rc.down() {
            // SAFETY: to była ostatnia referencja.
            unsafe { Rc::free(self.0.as_ptr()) }
        }
    }
}
impl<T: 'static> Clone for Rc<T> {
    #[inline(always)]
    fn clone(&self) -> Rc<T> {
        Rc::at(self).rc.up();
        Rc(self.0, core::marker::PhantomData)
    }
}
impl<T: 'static> std::ops::Deref for Rc<T> {
    type Target = T;
    #[inline(always)]
    fn deref(&self) -> &T {
        &Rc::at(self).x
    }
}
impl<T: Default + 'static> Default for Rc<T> {
    fn default() -> Rc<T> {
        Rc::new(T::default())
    }
}
impl<T: std::fmt::Debug + 'static> std::fmt::Debug for Rc<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        (**self).fmt(f)
    }
}
impl<T: PartialEq + 'static> PartialEq for Rc<T> {
    fn eq(&self, o: &Rc<T>) -> bool {
        **self == **o
    }
}

// ---------- tekst ----------
//
// String zajmuje 16 bajtów. Tekst do 15 bajtów leży w samej wartości, dopełniony zerami, a dłuższy
// w buforze z licznikiem referencji albo w stałej programu. Wycinek dzieli bufor z oryginałem, a tekst,
// który kończy się tam, gdzie zajęta część bufora, rośnie w miejscu: nikt inny nie widzi dopisanych bajtów.
// Krótki tekst jest zawsze w środku, więc dwa krótkie napisy są równe, gdy mają te same 16 bajtów.

#[derive(Clone, Copy, PartialEq)]
#[repr(u8)]
#[rustfmt::skip]
enum Tag { L0, L1, L2, L3, L4, L5, L6, L7, L8, L9, L10, L11, L12, L13, L14, L15, Buf, Lit }

// Na WebAssembly wskaźnik ma 4 bajty, więc `pad` dopełnia go do 8 i układ jest wszędzie ten sam.
#[repr(C, align(8))]
pub struct Str {
    // Początek tekstu, jego długość i odległość od początku bufora w szesnastkach bajtów. W krótkim tekście:
    // 15 bajtów tekstu.
    p: *const u8,
    pad: Pad,
    n: u32,
    o: [u8; 3],
    t: Tag,
}
type Pad = [u32; 2 - std::mem::size_of::<usize>() / 4];
const PAD: Pad = [0; 2 - std::mem::size_of::<usize>() / 4];

// 16 bajtów także na WebAssembly: `o` w Str liczy szesnastki bajtów od początku bufora.
#[repr(C, align(16))]
struct Buf {
    rc: Count,
    used: Cell<u32>,
    cap: u32,
}
const BUF: usize = std::mem::size_of::<Buf>();
// Mały wycinek większego bufora jest kopiowany, żeby nie trzymał w pamięci całego tekstu. Gdy kopie zajmą
// razem 1/64 bufora, program najwyraźniej potrzebuje całości, więc następne wycinki już go dzielą. Ile bajtów
// skopiowano, mówi licznik za końcem takiego bufora.
const SHARE: usize = 4 << 20;
// Dalej niż 2^24 szesnastek bajtów wycinek nie może się zacząć.
const FAR: usize = 1 << 28;

#[allow(unsafe_op_in_unsafe_fn)]
impl Buf {
    #[inline]
    fn new(cap: usize) -> *mut Buf {
        let size = (cap + BUF + 15) & !15;
        if size > u32::MAX as usize {
            too_long();
        }
        // SAFETY: rozmiar jest większy od zera, a pamięć zwalnia Buf::free z tym samym rozmiarem.
        unsafe {
            let l = Buf::layout(size - BUF);
            let b = std::alloc::alloc(l) as *mut Buf;
            if b.is_null() {
                std::alloc::handle_alloc_error(l);
            }
            b.write(Buf { rc: Count::new(), used: Cell::new(0), cap: (size - BUF) as u32 });
            if size - BUF > SHARE {
                Buf::copied(b).store(0, Relaxed);
            }
            b
        }
    }
    #[inline(always)]
    fn layout(cap: usize) -> std::alloc::Layout {
        let size = cap + BUF + if cap > SHARE { 16 } else { 0 };
        // SAFETY: rozmiar jest mniejszy niż 5 GB, a wyrównanie to potęga dwójki.
        unsafe { std::alloc::Layout::from_size_align_unchecked(size, 16) }
    }
    // Czy to bufor z text_in, czyli z pamięci, którą trzymają bajty. Takiego nie wolno powiększyć ani zwolnić,
    // a poznaje się go po nieparzystym cap.
    #[inline(always)]
    unsafe fn lent(b: *mut Buf) -> bool {
        (*b).cap & 1 == 1
    }
    // Czy bufor można powiększyć: ma jednego właściciela i własną pamięć.
    #[inline(always)]
    unsafe fn alone(b: *mut Buf) -> bool {
        (*b).rc.one() && !Buf::lent(b)
    }
    // Tylko dla bufora większego niż SHARE.
    unsafe fn copied<'a>(b: *mut Buf) -> &'a core::sync::atomic::AtomicUsize {
        if Buf::lent(b) {
            return &*(b as *const core::sync::atomic::AtomicUsize).sub(1);
        }
        &*(Buf::data(b).add((*b).cap as usize) as *const core::sync::atomic::AtomicUsize)
    }
    // Większy bufor z tą samą treścią. Woła go tylko jedyny właściciel.
    unsafe fn grow(b: *mut Buf, cap: usize) -> *mut Buf {
        let size = (cap + BUF + 15) & !15;
        if size > u32::MAX as usize {
            too_long();
        }
        let new = Buf::layout(size - BUF);
        let b = std::alloc::realloc(b as *mut u8, Buf::layout((*b).cap as usize), new.size()) as *mut Buf;
        if b.is_null() {
            std::alloc::handle_alloc_error(new);
        }
        (*b).cap = (size - BUF) as u32;
        if size - BUF > SHARE {
            Buf::copied(b).store(0, Relaxed);
        }
        b
    }
    #[inline(never)]
    unsafe fn free(b: *mut Buf) {
        if Buf::lent(b) {
            // Bajty mogą żyć dalej, a licznik 0 mówi text_in, że ten nagłówek jest wolny.
            return drop(Rc::from_raw(*((b as *mut u8).sub(FRONT - BUF) as *const *const Vec<u8>)));
        }
        std::alloc::dealloc(b as *mut u8, Buf::layout((*b).cap as usize));
    }
    #[inline(always)]
    fn own(&self) -> bool {
        Count::mine(self.rc.0.load(Relaxed))
    }
    #[inline(always)]
    unsafe fn data(b: *mut Buf) -> *mut u8 {
        (b as *mut u8).add(BUF)
    }
}
#[cold]
fn too_long() -> ! {
    panic!("{}", tr("text longer than 4 GB", "tekst dłuższy niż 4 GB"))
}

// Kopia n bajtów. Krótkie idą bez wołania memcpy: dwa zachodzące na siebie kawałki stałej długości.
#[inline(always)]
#[allow(unsafe_op_in_unsafe_fn)]
unsafe fn put(d: *mut u8, p: *const u8, n: usize) {
    use std::ptr::copy_nonoverlapping as cp;
    if n > 32 {
        cp(p, d, n);
    } else if n >= 16 {
        cp(p, d, 16);
        cp(p.add(n - 16), d.add(n - 16), 16);
    } else if n >= 8 {
        cp(p, d, 8);
        cp(p.add(n - 8), d.add(n - 8), 8);
    } else if n >= 4 {
        cp(p, d, 4);
        cp(p.add(n - 4), d.add(n - 4), 4);
    } else if n > 0 {
        *d = *p;
        *d.add(n / 2) = *p.add(n / 2);
        *d.add(n - 1) = *p.add(n - 1);
    }
}

// 16 bajtów krótkiego tekstu: jako dwie liczby (key_of) i jako liczba w kolejności alfabetycznej (ord_of).
// Porównanie ze stałą programu to porównanie z taką liczbą.
const fn short(s: &str) -> [u8; 16] {
    let b = s.as_bytes();
    assert!(b.len() < 16);
    let mut w = [0u8; 16];
    let mut i = 0;
    while i < b.len() {
        w[i] = b[i];
        i += 1;
    }
    w[15] = b.len() as u8;
    w
}
pub const fn key_of(s: &str) -> [u64; 2] {
    // SAFETY: te same 16 bajtów.
    unsafe { std::mem::transmute(short(s)) }
}
pub const fn ord_of(s: &str) -> u128 {
    u128::from_be_bytes(short(s))
}

#[allow(unsafe_op_in_unsafe_fn)]
impl Str {
    // Stała programu: bez alokacji i licznika.
    pub const fn lit(s: &'static str) -> Str {
        if s.len() > 15 {
            assert!(s.len() <= u32::MAX as usize);
            return Str { p: s.as_ptr(), pad: PAD, n: s.len() as u32, o: [0; 3], t: Tag::Lit };
        }
        // SAFETY: ostatni bajt to długość do 15, czyli poprawny Tag.
        unsafe { std::mem::transmute(short(s)) }
    }
    #[inline]
    pub fn new(s: &str) -> Str {
        // SAFETY: bufor ma miejsce na cały tekst.
        unsafe {
            if s.len() < 16 {
                return Str::small(s.as_ptr(), s.len());
            }
            let b = Buf::new(s.len());
            std::ptr::copy_nonoverlapping(s.as_ptr(), Buf::data(b), s.len());
            (*b).used.set(s.len() as u32);
            Str::heap(b, 0, s.len())
        }
    }
    // Tekst do 15 bajtów. Czyta tylko te bajty.
    #[inline(always)]
    unsafe fn small(p: *const u8, n: usize) -> Str {
        let (lo, hi) = if n >= 8 {
            let h = (p.add(n - 8) as *const u64).read_unaligned();
            ((p as *const u64).read_unaligned(), h >> (8 * (15 - n)) >> 8)
        } else if n >= 4 {
            let l = (p as *const u32).read_unaligned() as u64;
            (l | ((p.add(n - 4) as *const u32).read_unaligned() as u64) << (8 * (n - 4)), 0)
        } else if n > 0 {
            (*p as u64 | (*p.add(n / 2) as u64) << (8 * (n / 2)) | (*p.add(n - 1) as u64) << (8 * (n - 1)), 0)
        } else {
            (0, 0)
        };
        std::mem::transmute([lo, hi | (n as u64) << 56])
    }
    // To samo, gdy od p można przeczytać 16 bajtów. Długości wycinków są zwykle różne, więc skok zależny od
    // długości procesor często źle by zgadywał.
    #[inline(always)]
    unsafe fn first(p: *const u8, n: usize) -> Str {
        let x = u128::from_le((p as *const u128).read_unaligned()) & ((1 << (8 * n)) - 1);
        std::mem::transmute([x as u64, (x >> 64) as u64 | (n as u64) << 56])
    }
    // Tekst jednego znaku ASCII.
    #[inline(always)]
    fn byte(b: u8) -> Str {
        // SAFETY: długość 1 to poprawny Tag.
        unsafe { std::mem::transmute([b as u64, 1u64 << 56]) }
    }
    #[inline]
    pub fn of(c: char) -> Str {
        if c.is_ascii() {
            return Str::byte(c as u8);
        }
        let mut b = [0; 4];
        let s = c.encode_utf8(&mut b);
        // SAFETY: znak ma najwyżej 4 bajty.
        unsafe { Str::small(s.as_ptr(), s.len()) }
    }
    // Przejmuje jedną referencję do bufora. Tekst ma co najmniej 16 bajtów, a at jest mniejsze od FAR. Bufor
    // zaczyna się na granicy 16 bajtów, więc wystarczy zapamiętać, ile szesnastek przed początkiem tekstu.
    #[inline(always)]
    unsafe fn heap(b: *mut Buf, at: usize, n: usize) -> Str {
        let k = at >> 4;
        Str { p: Buf::data(b).add(at), pad: PAD, n: n as u32, o: [k as u8, (k >> 8) as u8, (k >> 16) as u8], t: Tag::Buf }
    }
    #[inline(always)]
    pub fn key(&self) -> [u64; 2] {
        // SAFETY: Str ma 16 bajtów bez wypełnienia i wyrównanie 8.
        unsafe { *(self as *const Str as *const [u64; 2]) }
    }
    // Do porównania `<` z ord_of. Dłuższy tekst: pierwsze 15 bajtów i znak, że jest coś dalej.
    #[inline(always)]
    pub fn ord(&self) -> u128 {
        let k = if (self.t as u8) < 16 {
            self.key()
        } else {
            // SAFETY: tekst poza wartością ma co najmniej 16 bajtów.
            let k = unsafe { (self.p as *const [u64; 2]).read_unaligned() };
            [k[0], k[1] | u64::from_ne_bytes([0, 0, 0, 0, 0, 0, 0, 255])]
        };
        (k[0].to_be() as u128) << 64 | k[1].to_be() as u128
    }
    #[inline(always)]
    unsafe fn buf(&self) -> *mut Buf {
        let back = (self.key()[1] >> 32) as usize & 0xff_ffff;
        self.p.wrapping_sub((self.p as usize & 15) + (back << 4) + BUF) as *mut Buf
    }
    // Początek tekstu w buforze.
    #[inline(always)]
    unsafe fn at(&self) -> usize {
        self.p as usize - Buf::data(self.buf()) as usize
    }
    #[inline(always)]
    fn raw(&self) -> (*const u8, usize) {
        let t = self.t as usize;
        if t < 16 { (self as *const Str as *const u8, t) } else { (self.p, self.n as usize) }
    }
    // Bajty tekstu, który leży poza wartością. Sama wartość może wtedy zostać w rejestrach.
    #[inline(always)]
    fn outer(&self) -> &[u8] {
        debug_assert!(self.t as u8 >= 16);
        // SAFETY: jak w as_str.
        unsafe { std::slice::from_raw_parts(self.p, self.n as usize) }
    }
    #[inline(always)]
    pub fn as_str(&self) -> &str {
        let (p, n) = self.raw();
        // SAFETY: tekst jest zawsze poprawnym UTF-8, a żyje co najmniej tak długo jak self.
        unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(p, n)) }
    }
    // Wycinek od bajtu a do bajtu b, oba na granicy znaku.
    #[inline]
    pub fn cut(&self, a: usize, b: usize) -> Str {
        let (p, len) = self.raw();
        assert!(a <= b && b <= len);
        let n = b - a;
        // SAFETY: wycinek leży w tekście, a wspólny bufor dostaje kolejną referencję.
        unsafe {
            let q = p.add(a);
            if n < 16 {
                return if a + 16 <= len { Str::first(q, n) } else { Str::small(q, n) };
            }
            if self.t == Tag::Lit {
                return Str { p: q, pad: PAD, n: n as u32, o: [0; 3], t: Tag::Lit };
            }
            let (f, at) = (self.buf(), self.at() + a);
            if at >= FAR || (*f).cap as usize > SHARE && n < (*f).cap as usize / 16 && Str::apart(f, n) {
                return Str::new(std::str::from_utf8_unchecked(std::slice::from_raw_parts(q, n)));
            }
            (*f).rc.up();
            Str::heap(f, at, n)
        }
    }
    // Czy wycinek n bajtów dużego bufora skopiować.
    #[inline]
    unsafe fn apart(f: *mut Buf, n: usize) -> bool {
        let done = Buf::copied(f);
        if region() != 0 {
            return par::apart(f as usize, done, (*f).cap as usize / 64, n);
        }
        if done.load(Relaxed) + n > (*f).cap as usize / 64 {
            return false;
        }
        done.fetch_add(n, Relaxed);
        true
    }
    // Miejsce na n bajtów za końcem tekstu, w buforze, do którego nikt inny nie dopisze. None: tekst z nimi
    // jest za krótki albo za długi na bufor.
    unsafe fn room(&mut self, n: usize) -> Option<*mut u8> {
        let (k, all) = (self.len(), self.len() + n);
        if all < 16 || all + BUF + 15 > u32::MAX as usize {
            return None;
        }
        if self.t == Tag::Buf {
            let b = self.buf();
            let end = self.at() + k;
            if end == (*b).used.get() as usize && (*b).own() {
                if end + n <= (*b).cap as usize {
                    return Some(Buf::data(b).add(end));
                }
                if self.at() == 0 && Buf::alone(b) {
                    self.p = Buf::data(Buf::grow(b, all));
                    return Some((self.p as *mut u8).add(k));
                }
            }
        }
        let b = Buf::new(all);
        std::ptr::copy_nonoverlapping(self.as_ptr(), Buf::data(b), k);
        (*b).used.set(k as u32);
        *self = Str::heap(b, 0, k);
        Some(Buf::data(b).add(k))
    }
    // Miejsce z room jest już zapisane.
    unsafe fn longer(&mut self, n: usize) {
        if n > 0 {
            let used = &(*self.buf()).used;
            used.set(used.get() + n as u32);
            self.n += n as u32;
        }
    }
    // Wycinek podany jako &str, który leży w tym tekście.
    #[inline]
    pub fn part(&self, s: &str) -> Str {
        let a = s.as_ptr() as usize - self.raw().0 as usize;
        self.cut(a, a + s.len())
    }
}
impl Drop for Str {
    #[inline(always)]
    fn drop(&mut self) {
        if self.t == Tag::Buf {
            // SAFETY: ta wartość trzyma jedną referencję do bufora.
            unsafe {
                let b = self.buf();
                if (*b).rc.down() {
                    Buf::free(b);
                }
            }
        }
    }
}
// Wycinki jednego tekstu leżą zwykle na liście obok siebie. Licznik ich bufora maleje raz o tyle, ile ich jest,
// bo każde zmniejszenie z osobna czekałoby na poprzednie.
fn drop_all(v: &mut Vec<Str>) {
    if region() != 0 {
        return;
    }
    let (p, n) = (v.as_ptr(), v.len());
    // SAFETY: po set_len lista nie zwolni już tekstów, a każdy oddaje tu swoją jedną referencję. Bufor
    // znika dopiero z ostatnią, więc żyje, gdy zmniejsza się jego licznik.
    unsafe {
        v.set_len(0);
        let give = |b: *mut Buf, k: usize| {
            if k > 0 {
                let c = &(*b).rc.0;
                let was = if BACK && REGION.load(Relaxed) != 0 {
                    c.fetch_sub(k, Relaxed)
                } else {
                    let n = c.load(Relaxed);
                    c.store(n - k, Relaxed);
                    n
                };
                if was & REFS == k {
                    Buf::free(b);
                }
            }
        };
        let (mut last, mut k) = (std::ptr::null_mut(), 0);
        for i in 0..n {
            let s = &*p.add(i);
            if s.t == Tag::Buf {
                let b = s.buf();
                if b != last {
                    give(last, k);
                    (last, k) = (b, 0);
                }
                k += 1;
            }
        }
        give(last, k);
    }
}
impl Clone for Str {
    #[inline(always)]
    fn clone(&self) -> Str {
        // SAFETY: kopia dostaje własną referencję do bufora.
        unsafe {
            if self.t == Tag::Buf {
                (*self.buf()).rc.up();
            }
            std::ptr::read(self)
        }
    }
}
impl std::ops::Deref for Str {
    type Target = str;
    #[inline(always)]
    fn deref(&self) -> &str {
        self.as_str()
    }
}
impl PartialEq for Str {
    #[inline(always)]
    fn eq(&self, o: &Str) -> bool {
        let (a, b) = (self.key(), o.key());
        a == b || (a[1] >> 60) & (b[1] >> 60) & 1 == 1 && self.outer() == o.outer()
    }
}
impl Eq for Str {}
impl PartialOrd for Str {
    #[inline]
    fn partial_cmp(&self, o: &Str) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Str {
    #[inline]
    fn cmp(&self, o: &Str) -> std::cmp::Ordering {
        let (a, b) = (self.ord(), o.ord());
        if a != b || (self.t as u8) < 16 { a.cmp(&b) } else { self.outer().cmp(o.outer()) }
    }
}
impl From<&str> for Str {
    fn from(s: &str) -> Str {
        Str::new(s)
    }
}
impl From<Dc<str>> for Str {
    fn from(s: Dc<str>) -> Str {
        Str::new(&s)
    }
}
impl From<String> for Str {
    fn from(s: String) -> Str {
        Str::new(&s)
    }
}
impl std::fmt::Display for Str {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self)
    }
}
impl std::fmt::Debug for Str {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self.as_str(), f)
    }
}

// Kawałki sklejone w jeden tekst, z jedną alokacją.
pub fn scat(parts: &[&str]) -> Str {
    let n = parts.iter().map(|p| p.len()).sum();
    // SAFETY: kawałki zajmują razem n bajtów, a tyle ma bufor.
    unsafe {
        if n < 16 {
            let mut w = [0u8; 16];
            fill(w.as_mut_ptr(), parts);
            return Str::small(w.as_ptr(), n);
        }
        let b = Buf::new(n);
        fill(Buf::data(b), parts);
        (*b).used.set(n as u32);
        Str::heap(b, 0, n)
    }
}
#[inline(always)]
#[allow(unsafe_op_in_unsafe_fn)]
unsafe fn fill(mut d: *mut u8, parts: &[&str]) {
    for p in parts {
        put(d, p.as_ptr(), p.len());
        d = d.add(p.len());
    }
}
// Dopisanie na końcu a. Gdy a kończy się na końcu zajętej części bufora i jest miejsce, bez kopiowania a.
// Nowy bufor ma dwa razy tyle miejsca, więc n dopisań w pętli kosztuje tyle, co długość wyniku.
pub fn sadd(mut a: Str, parts: &[&str]) -> Str {
    let more: usize = parts.iter().map(|p| p.len()).sum();
    if more == 0 {
        return a;
    }
    let n = a.len() + more;
    // SAFETY: dopisane bajty leżą za końcem każdego innego tekstu z tego bufora, a kawałki z tego samego
    // bufora mają własną referencję, więc jedyny właściciel może go powiększyć.
    unsafe {
        if a.t != Tag::Buf {
            if n < 16 {
                let (mut w, k) = (a.key(), a.len());
                fill((w.as_mut_ptr() as *mut u8).add(k), parts);
                return Str::small(w.as_ptr() as *const u8, n);
            }
            let (b, k) = (Buf::new((2 * n).max(96)), a.len());
            put(Buf::data(b), a.as_str().as_ptr(), k);
            fill(Buf::data(b).add(k), parts);
            (*b).used.set(n as u32);
            return Str::heap(b, 0, n);
        }
        let mut b = a.buf();
        let (at, k) = (a.at(), a.len());
        let end = at + k;
        // W pętli równoległej do wspólnego bufora nie dopisuje nikt.
        let last = end == (*b).used.get() as usize && (*b).own();
        if !last || end + more > (*b).cap as usize {
            let cap = n.max(2 * k);
            if last && at == 0 && Buf::alone(b) {
                b = Buf::grow(b, cap);
                a.p = Buf::data(b);
            } else {
                let c = Buf::new(cap);
                std::ptr::copy_nonoverlapping(a.p, Buf::data(c), k);
                a = Str::heap(c, 0, k);
                b = c;
            }
        }
        let end = a.at() + k;
        fill(Buf::data(b).add(end), parts);
        (*b).used.set((end + more) as u32);
        a.n = n as u32;
        a
    }
}

// Dopisanie jednego tekstu. Dwa krótkie, których suma też jest krótka: działanie na liczbach.
#[inline]
pub fn sone(a: Str, b: &Str) -> Str {
    let (n, m) = (a.t as u32, b.t as u32);
    if n + m < 16 {
        let bits = |k: [u64; 2]| (k[0] as u128) | (k[1] as u128) << 64;
        // Najwyższy bajt to długość: z b znika przy przesunięciu, a suma długości jest dodana osobno.
        let text = (bits(b.key()) & (u128::MAX >> 8)) << (8 * n);
        let sum = bits(a.key()) + text + ((m as u128) << 120);
        // SAFETY: to bajty krótkiego tekstu o długości n + m, dalej same zera. Krótkie a niczego nie trzyma.
        return unsafe { std::mem::transmute::<[u64; 2], Str>([sum as u64, (sum >> 64) as u64]) };
    }
    if m < 16 { sshort(a, b.key()) } else { slong(a, b) }
}
// Dopisanie krótkiego b, gdy w buforze a jest na nie miejsce. Tak kończy się prawie każde dopisanie w pętli.
#[inline(always)]
pub fn sput(a: &mut Str, b: &Str) -> bool {
    let k = b.key();
    let m = (k[1] >> 56) as usize;
    if a.t != Tag::Buf || m > 15 {
        return false;
    }
    // SAFETY: za końcem zajętej części bufora nikt nie czyta, a zapis mieści się w buforze.
    unsafe {
        let w = a.buf();
        let end = a.at() + a.n as usize;
        if end != (*w).used.get() as usize || end + 16 > (*w).cap as usize || !(*w).own() {
            return false;
        }
        (Buf::data(w).add(end) as *mut [u64; 2]).write_unaligned(k);
        (*w).used.set((end + m) as u32);
        a.n += m as u32;
    }
    true
}
// Teksty z xs rozdzielone przez sep, w jednym buforze. None: wynik zmieści się w samej wartości.
fn packed(xs: &[Str], sep: &Str) -> Option<Str> {
    let n = xs.iter().map(|x| x.len()).sum::<usize>() + sep.len() * xs.len().saturating_sub(1);
    if n < 16 {
        return None;
    }
    let b = Buf::new(n + 16);
    // SAFETY: bufor ma miejsce na wszystkie teksty i 16 bajtów, które zapisuje ostatni krótki.
    unsafe {
        let mut p = Buf::data(b);
        let mut add = |x: &Str| {
            let m = x.len();
            if m < 16 { (p as *mut [u64; 2]).write_unaligned(x.key()) } else { put(p, x.p, m) }
            p = p.add(m);
        };
        for (i, x) in xs.iter().enumerate() {
            if i > 0 && !sep.is_empty() {
                add(sep);
            }
            add(x);
        }
        (*b).used.set(n as u32);
        Some(Str::heap(b, 0, n))
    }
}
// a i kolejne teksty z xs. Nowy tekst dostaje bufor dokładnie na swoją długość.
pub fn sall(mut a: Str, xs: &[Str]) -> Str {
    if a.is_empty() {
        // Najwyższy bajt krótkiego tekstu to jego długość, więc jedynka oznacza jeden znak ASCII.
        let ascii = xs.iter().fold(true, |ok, x| ok & (x.key()[1] >> 56 == 1));
        let n = xs.len();
        if !ascii {
            if let Some(t) = packed(xs, &Str::new("")) {
                return t;
            }
        } else if n > 15 {
            let b = Buf::new(n);
            // SAFETY: bufor ma miejsce na wszystkie znaki.
            unsafe {
                let p = Buf::data(b);
                for (i, x) in xs.iter().enumerate() {
                    *p.add(i) = x.key()[0] as u8;
                }
                (*b).used.set(n as u32);
                return Str::heap(b, 0, n);
            }
        }
    }
    for x in xs {
        if !sput(&mut a, x) {
            a = sone(a, x);
        }
    }
    a
}
#[inline(never)]
fn slong(mut a: Str, b: &Str) -> Str {
    if a.t == Tag::Buf {
        let (p, m) = (b.p, b.n as usize);
        // SAFETY: b ma co najmniej 16 bajtów poza wartością, a za końcem zajętej części bufora nikt nie czyta.
        unsafe {
            let w = a.buf();
            let end = a.at() + a.len();
            if end == (*w).used.get() as usize && end + m <= (*w).cap as usize && (*w).own() {
                put(Buf::data(w).add(end), p, m);
                (*w).used.set((end + m) as u32);
                a.n += m as u32;
                return a;
            }
        }
    }
    sadd(a, &[b])
}
// Krótki tekst (jego key()) na koniec bufora z miejscem na 16 bajtów: jeden zapis.
#[inline(never)]
fn sshort(mut a: Str, k: [u64; 2]) -> Str {
    let m = (k[1] >> 56) as usize;
    if a.t == Tag::Buf {
        // SAFETY: za końcem zajętej części bufora nikt nie czyta, a zapis mieści się w buforze.
        unsafe {
            let w = a.buf();
            let end = a.at() + a.len();
            if end == (*w).used.get() as usize && end + 16 <= (*w).cap as usize && (*w).own() {
                (Buf::data(w).add(end) as *mut [u64; 2]).write_unaligned(k);
                (*w).used.set((end + m) as u32);
                a.n += m as u32;
                return a;
            }
        }
    }
    // SAFETY: jak wyżej: to są bajty krótkiego tekstu.
    let b = unsafe { std::mem::transmute::<[u64; 2], Str>(k) };
    sadd(a, &[&b])
}

// ---------- pętle równoległe ----------
//
// Kod Sowy bez uprawnień niczego nie zmienia poza swoimi zmiennymi, więc kolejność obrotów pętli widać tylko
// w tym, co przechodzi z obrotu do obrotu. Takie zmienne są trzech rodzajów (generator wybiera je w par.rs):
// - Acc: pętla tylko do niej dopisuje. Każdy kawałek pętli zaczyna od pustej, a na końcu są sklejane.
// - Step: w każdym obrocie zmienia się o tyle samo, więc wartość na początku kawałka jest znana.
// - Guess: każda inna. Kawałek zaczyna od wartości sprzed pętli równoległej, robi na próbę obrót tuż przed
//   swoim i dopiero potem liczy swoje. Po pętli trzeba sprawdzić, czy zaczął od tego, co zostawił poprzedni
//   kawałek, albo czy nie czytał zmiennej przed pierwszym przypisaniem.
// - Exact: wartości na początku kawałków policzył wcześniej wątek programu (each_after).
// - Tail: jak Exact, ale pętla do niej tylko dopisuje, więc wartość na początku kawałka to początek końcowej.
//   Wystarczy zapamiętać długość, a skopiuje go dopiero wątek.
// Pętla zaczyna zwyczajnie. Dopiero gdy z czasu pierwszych obrotów widać, że reszta potrwa dłużej niż
// uruchomienie wątków, resztę dzielą między siebie wątki. Kawałek, który trafił na błąd albo na złe
// przypuszczenie, jest liczony jeszcze raz zwyczajnie, więc wynik i błąd są zawsze takie jak bez wątków.
pub mod par {
    use super::*;
    use std::cell::UnsafeCell;
    use std::ffi::c_void;
    use core::sync::atomic::{AtomicPtr, AtomicU64, AtomicUsize, Ordering::*};

    // Program widzi obrót pętli od a do b jako zwykłą funkcję, która zmienia stan.
    pub trait State: Sized {
        // Stan na początku kawałka, który zaczyna się `ahead` obrotów dalej.
        fn fork(&self, ahead: i64) -> Self;
        // Czy kawałek o numerze k zaczął od właściwego stanu: `from` daje stan na początku kawałka, a `all`
        // po nim.
        fn fits(&self, from: Nth<Self>, all: Nth<Self>, k: usize) -> bool;
        // Stan po wszystkich kawałkach.
        fn join(&mut self, all: Vec<Self>);
        // Dla `each_link`: czy następne obroty wyjdą z obu stanów tak samo, ile już dopisano i stan bez tego,
        // co dopisano wcześniej.
        fn same(&self, _: &Self) -> bool {
            true
        }
        fn sizes(&self, _: &mut Vec<i64>) {}
        // Dla `each_after`: stan bez tego, co odtworzy `fill` ze stanu po pętli i z długości z `sizes`.
        fn mark(&self) -> Self {
            self.fork(0)
        }
        fn fill(&mut self, _: &Self, _: &mut dyn Iterator<Item = i64>) {}
        fn cut(&mut self, _: &mut dyn Iterator<Item = i64>) {}
        // Ile bajtów list kopiuje kawałek, żeby mieć własny stan (zob. COPIES).
        fn weight(&self) -> usize {
            0
        }
        // To samo dla list i tekstów, które w pętli tylko rosną: tyle ma na końcu pętli ich kopia.
        fn grown(&self) -> usize {
            0
        }
        // Dla `each_after`: stan po kawałku bez tego, co następny kawałek i tak zna, i ten stan z powrotem.
        fn release(&mut self) {}
        fn restore(&mut self, _: Self) {}
    }
    // Stan z kawałka o podanym numerze.
    type Nth<'a, S> = &'a dyn Fn(usize) -> &'a S;
    pub struct Acc<T>(pub T);
    pub struct Link<T>(pub T);
    pub struct Step(pub i64, pub i64);
    pub struct Exact<T>(pub T);
    pub struct Tail<T>(pub T);
    pub struct Guess<T> {
        pub x: T,
        // Czy kawałek przypisał zmienną i czy czytał ją wcześniej.
        pub set: bool,
        pub used: bool,
    }
    impl<T> Guess<T> {
        #[inline(always)]
        pub fn new(x: T) -> Guess<T> {
            Guess { x, set: false, used: false }
        }
    }
    impl<T: Grow> State for Acc<T> {
        fn fork(&self, _: i64) -> Self {
            Acc(T::none())
        }
        fn fits(&self, _: Nth<Self>, all: Nth<Self>, k: usize) -> bool {
            self.0.fits(&mut (0..=k).map(|j| &all(j).0))
        }
        fn join(&mut self, all: Vec<Self>) {
            self.0.grow(all.into_iter().map(|x| x.0).collect())
        }
        fn sizes(&self, out: &mut Vec<i64>) {
            out.push(self.0.size());
        }
        fn fill(&mut self, _: &Self, sizes: &mut dyn Iterator<Item = i64>) {
            sizes.next();
        }
        fn cut(&mut self, sizes: &mut dyn Iterator<Item = i64>) {
            match sizes.next() {
                Some(n) if n != 0 => self.0.cut(n),
                _ => {}
            }
        }
    }
    impl<T: Val> State for Link<T> {
        fn fork(&self, _: i64) -> Self {
            Link(self.0.clone())
        }
        fn fits(&self, _: Nth<Self>, _: Nth<Self>, _: usize) -> bool {
            true
        }
        fn join(&mut self, all: Vec<Self>) {
            if let Some(x) = all.into_iter().last() {
                self.0 = x.0;
            }
        }
        fn same(&self, o: &Self) -> bool {
            self.0.eqv(&o.0)
        }
        fn weight(&self) -> usize {
            self.0.weight(2)
        }
    }
    impl State for Step {
        fn fork(&self, ahead: i64) -> Self {
            // Poza zakresem obrót i tak skończy się błędem, a powtórzy go zwykła pętla.
            Step(self.0.wrapping_add(self.1.wrapping_mul(ahead)), self.1)
        }
        fn fits(&self, _: Nth<Self>, _: Nth<Self>, _: usize) -> bool {
            true
        }
        fn join(&mut self, all: Vec<Self>) {
            if let Some(x) = all.last() {
                self.0 = x.0;
            }
        }
    }
    impl<T: Val> State for Exact<T> {
        fn fork(&self, _: i64) -> Self {
            Exact(self.0.clone())
        }
        fn weight(&self) -> usize {
            self.0.weight(2)
        }
        fn fits(&self, _: Nth<Self>, _: Nth<Self>, _: usize) -> bool {
            true
        }
        fn join(&mut self, all: Vec<Self>) {
            if let Some(x) = all.into_iter().last() {
                self.0 = x.0;
            }
        }
    }
    impl<T: Grow + Clone> State for Tail<T> {
        fn fork(&self, _: i64) -> Self {
            Tail(self.0.clone())
        }
        fn mark(&self) -> Self {
            Tail(T::none())
        }
        fn fits(&self, _: Nth<Self>, _: Nth<Self>, _: usize) -> bool {
            true
        }
        fn join(&mut self, all: Vec<Self>) {
            if let Some(x) = all.into_iter().last() {
                self.0 = x.0;
            }
        }
        fn sizes(&self, out: &mut Vec<i64>) {
            out.push(self.0.size());
        }
        fn fill(&mut self, end: &Self, sizes: &mut dyn Iterator<Item = i64>) {
            if let Some(n) = sizes.next() {
                self.0 = end.0.first(n as usize);
            }
        }
        fn grown(&self) -> usize {
            self.0.weight()
        }
        fn release(&mut self) {
            self.0 = T::none();
        }
        fn restore(&mut self, known: Self) {
            self.0 = known.0;
        }
    }
    impl<T: Val> State for Guess<T> {
        fn fork(&self, _: i64) -> Self {
            Guess::new(self.x.clone())
        }
        fn fits(&self, from: Nth<Self>, all: Nth<Self>, k: usize) -> bool {
            !all(k).used || (0..k).rev().map(all).find(|g| g.set).map_or(&self.x, |g| &g.x).eqv(&from(k).x)
        }
        fn join(&mut self, all: Vec<Self>) {
            if let Some(g) = all.into_iter().rev().find(|g| g.set) {
                self.x = g.x;
            }
        }
        fn weight(&self) -> usize {
            self.x.weight(2)
        }
    }
    macro_rules! states {
        ($($x:ident $i:tt),*) => {
            impl<$($x: State),*> State for ($($x,)*) {
                fn fork(&self, ahead: i64) -> Self {
                    ($(self.$i.fork(ahead),)*)
                }
                fn fits(&self, from: Nth<Self>, all: Nth<Self>, k: usize) -> bool {
                    $(self.$i.fits(&|j| &from(j).$i, &|j| &all(j).$i, k))&&*
                }
                fn join(&mut self, all: Vec<Self>) {
                    $(#[allow(non_snake_case)] let mut $x = Vec::with_capacity(all.len());)*
                    for s in all {
                        $($x.push(s.$i);)*
                    }
                    $(self.$i.join($x);)*
                }
                fn same(&self, o: &Self) -> bool {
                    $(self.$i.same(&o.$i))&&*
                }
                fn sizes(&self, out: &mut Vec<i64>) {
                    $(self.$i.sizes(out);)*
                }
                fn mark(&self) -> Self {
                    ($(self.$i.mark(),)*)
                }
                fn fill(&mut self, end: &Self, sizes: &mut dyn Iterator<Item = i64>) {
                    $(self.$i.fill(&end.$i, sizes);)*
                }
                fn cut(&mut self, sizes: &mut dyn Iterator<Item = i64>) {
                    $(self.$i.cut(sizes);)*
                }
                fn weight(&self) -> usize {
                    0 $(+ self.$i.weight())*
                }
                fn grown(&self) -> usize {
                    0 $(+ self.$i.grown())*
                }
                fn release(&mut self) {
                    $(self.$i.release();)*
                }
                fn restore(&mut self, known: Self) {
                    $(self.$i.restore(known.$i);)*
                }
            }
        };
    }
    states!(A 0);
    states!(A 0, B 1);
    states!(A 0, B 1, C 2);
    states!(A 0, B 1, C 2, D 3);
    states!(A 0, B 1, C 2, D 3, E 4);
    states!(A 0, B 1, C 2, D 3, E 4, F 5);
    states!(A 0, B 1, C 2, D 3, E 4, F 5, G 6);
    states!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7);

    // Zmienna, do której pętla tylko dopisuje.
    pub trait Grow: Sized {
        fn none() -> Self;
        fn grow(&mut self, more: Vec<Self>);
        // Ile dopisano do pustej wartości i ta wartość bez pierwszych n.
        fn size(&self) -> i64;
        fn cut(&mut self, n: i64);
        // Pierwsze n.
        fn first(&self, n: usize) -> Self;
        // Ile mniej więcej bajtów ma kopia.
        fn weight(&self) -> usize;
        // Czy zwykła pętla doszłaby do końca tych kawałków bez błędu.
        fn fits(&self, _: &mut dyn Iterator<Item = &Self>) -> bool {
            true
        }
    }
    // Licznik: pętla tylko dodaje do niego liczby jednego znaku i go nie czyta, więc wystarczy sprawdzić zakres
    // na końcu kawałka.
    impl Grow for i64 {
        fn none() -> i64 {
            0
        }
        fn grow(&mut self, more: Vec<i64>) {
            for x in more {
                *self += x;
            }
        }
        fn size(&self) -> i64 {
            *self
        }
        fn cut(&mut self, n: i64) {
            *self -= n;
        }
        fn first(&self, n: usize) -> i64 {
            n as i64
        }
        fn weight(&self) -> usize {
            0
        }
        fn fits(&self, more: &mut dyn Iterator<Item = &i64>) -> bool {
            more.fold(*self, |a, b| a + b).unsigned_abs() < 1 << 53
        }
    }
    impl Grow for Str {
        fn none() -> Str {
            const { Str::lit("") }
        }
        fn grow(&mut self, more: Vec<Str>) {
            let n: usize = more.iter().map(|x| x.len()).sum();
            // SAFETY: room daje bufor tylko dla tego tekstu, z miejscem na n bajtów za jego końcem.
            unsafe {
                let Some(to) = self.room(n) else { return more.iter().for_each(|x| *self = sone(std::mem::replace(self, Str::none()), x)) };
                let mut at = 0;
                let from: Vec<(*const u8, usize, usize)> = more.iter().map(|x| (x.as_ptr(), x.len(), place(&mut at, x.len()))).collect();
                copy(to, &from, n);
                self.longer(n);
            }
        }
        fn size(&self) -> i64 {
            self.len() as i64
        }
        fn weight(&self) -> usize {
            self.len()
        }
        fn cut(&mut self, n: i64) {
            *self = sadd(Str::none(), &[&self[n as usize..]]);
        }
        fn first(&self, n: usize) -> Str {
            Str::new(&self[..n])
        }
    }
    impl<T: Clone> Grow for Rc<Vec<T>> {
        fn none() -> Self {
            Rc::new(vec![])
        }
        fn grow(&mut self, more: Vec<Self>) {
            let to = Rc::make_mut(self);
            let mut own: Vec<Vec<T>> = more.into_iter().map(|x| Rc::try_unwrap(x).unwrap_or_else(|x| (*x).clone())).collect();
            append(to, &mut own);
        }
        fn size(&self) -> i64 {
            self.len() as i64
        }
        fn weight(&self) -> usize {
            self.len() * size_of::<T>()
        }
        fn cut(&mut self, n: i64) {
            Rc::make_mut(self).drain(..n as usize);
        }
        fn first(&self, n: usize) -> Self {
            // Zapas, żeby dopisywanie nie kopiowało od razu drugi raz.
            let mut v = Vec::with_capacity(n + n / 8 + 16);
            v.extend_from_slice(&self[..n]);
            Rc::new(v)
        }
    }
    impl Grow for Strs {
        fn none() -> Strs {
            Strs::E
        }
        fn grow(&mut self, more: Vec<Strs>) {
            let mut more: Vec<Strs> = more.into_iter().filter(|x| !x.is_empty()).collect();
            if more.is_empty() {
                return;
            }
            if self.is_empty() {
                *self = more.remove(0);
                if more.is_empty() {
                    return;
                }
            }
            if let Strs::P(p) = self {
                if let Some(p) = Rc::get_mut(p) {
                    match p.next_all(more) {
                        Ok(()) => return,
                        Err(x) => more = x,
                    }
                }
            }
            if let (Strs::A(t), true) = (&mut *self, more.iter().all(|x| matches!(x, Strs::A(_)))) {
                return t.grow(more.into_iter().map(|x| x.text()).collect());
            }
            let mut all = std::mem::take(self).list();
            all.grow(more.into_iter().map(|x| x.list()).collect());
            *self = Strs::L(all);
        }
        fn size(&self) -> i64 {
            self.len() as i64
        }
        fn weight(&self) -> usize {
            self.len() * size_of::<Str>()
        }
        fn cut(&mut self, n: i64) {
            let mut all = std::mem::take(self).list();
            all.cut(n);
            *self = Strs::L(all);
        }
        fn first(&self, n: usize) -> Strs {
            match self {
                Strs::A(t) => Strs::A(Str::new(&t[..n])),
                Strs::L(v) => Strs::L(v.first(n)),
                Strs::P(_) => Strs::of(self.iter().take(n).collect()),
            }
        }
    }
    // Przenosi elementy na koniec `to`.
    pub(super) fn append<T>(to: &mut Vec<T>, own: &mut [Vec<T>]) {
        let n: usize = own.iter().map(|x| x.len()).sum();
        to.reserve(n);
        let size = std::mem::size_of::<T>();
        let mut at = 0;
        let from: Vec<(*const u8, usize, usize)> =
            own.iter().map(|x| (x.as_ptr() as *const u8, x.len() * size, place(&mut at, x.len() * size))).collect();
        // SAFETY: miejsce jest zarezerwowane, a stare wektory oddają swoje elementy.
        unsafe {
            copy(to.as_mut_ptr().add(to.len()) as *mut u8, &from, n * size);
            own.iter_mut().for_each(|x| x.set_len(0));
            to.set_len(to.len() + n);
        }
    }
    fn place(at: &mut usize, n: usize) -> usize {
        *at += n;
        *at - n
    }
    // Kopiuje kawałki (skąd, ile, gdzie względem `to`). Dużo bajtów kopiuje kilka wątków.
    pub(super) unsafe fn copy(to: *mut u8, from: &[(*const u8, usize, usize)], n: usize) {
        let one = |&(p, n, at): &(*const u8, usize, usize)| unsafe { std::ptr::copy_nonoverlapping(p, to.add(at), n) };
        if n < 1 << 20 || !ready() {
            return from.iter().for_each(one);
        }
        run(from.len(), 6, &|k| one(&from[k]));
    }

    // ---------- wątki ----------

    unsafe extern "C" {
        fn pthread_create(t: *mut usize, attr: *const c_void, f: extern "C" fn(*mut c_void) -> *mut c_void, x: *mut c_void) -> c_int;
        fn pthread_attr_init(a: *mut c_void) -> c_int;
        fn pthread_attr_setstack(a: *mut c_void, x: *mut c_void, n: usize) -> c_int;
        fn pthread_attr_destroy(a: *mut c_void) -> c_int;
        fn pthread_mutex_init(m: *mut c_void, a: *const c_void) -> c_int;
        fn pthread_mutex_lock(m: *mut c_void) -> c_int;
        fn pthread_mutex_unlock(m: *mut c_void) -> c_int;
        fn pthread_cond_init(c: *mut c_void, a: *const c_void) -> c_int;
        fn pthread_cond_wait(c: *mut c_void, m: *mut c_void) -> c_int;
        fn pthread_cond_signal(c: *mut c_void) -> c_int;
        fn mmap(x: *mut u8, n: usize, prot: c_int, flags: c_int, file: c_int, at: i64) -> *mut u8;
        fn mprotect(x: *mut u8, n: usize, prot: c_int) -> c_int;
        fn sysconf(what: c_int) -> c_long;
    }
    // Więcej wątków przeszkadza sobie w systemie przy przydzielaniu pamięci.
    const MOST: usize = 20;
    // Tyle stosu ma wątek; dalej niż do LIMIT nie wejdzie żadna funkcja rekurencyjna.
    const STACK: usize = 256 << 20;
    const LIMIT: usize = 192 << 20;
    // Stosy wątków leżą obok siebie od adresu AREA, każdy na granicy STACK, więc swoje dane wątek znajduje
    // po adresie stosu. Są na początku tej pamięci, przed stroną, której nie wolno dotknąć: stos kończy się
    // przed nią. Wątek programu ma dane w MINE.
    static AREA: AtomicUsize = AtomicUsize::new(0);
    static MINE: AtomicPtr<Own> = AtomicPtr::new(std::ptr::null_mut());
    const GAP: usize = 64 << 10;

    // To, co wątek ma tylko dla siebie w trakcie pętli równoległej.
    #[repr(C, align(64))]
    struct Own {
        // Wątek programu używa swoich zwykłych list.
        pools: *const Pools,
        late: [Cell<(usize, isize)>; LATE],
        // Adres, poniżej którego stos jest za głęboki.
        deep: usize,
        // Kawałek liczony od złego stanu może nie mieć końca, więc ma czas do tej chwili. W rodzaju back to koniec
        // czasu żądania, a czyta go też strażnik limitów.
        until: AtomicU64,
        // Numer zlecenia, które wątek teraz liczy, razy 2^40. Tylko w rodzaju back.
        job: Cell<usize>,
        tick: Cell<u32>,
        no: usize,
        // Bufor i ile z niego wątek może jeszcze skopiować.
        spare: Cell<(usize, usize)>,
    }
    impl Own {
        fn new(pools: *const Pools, no: usize, deep: usize) -> Own {
            let late = [const { Cell::new((0, 0)) }; LATE];
            Own { pools, late, deep, until: AtomicU64::new(u64::MAX), job: Cell::new(0), tick: Cell::new(0), no, spare: Cell::new((0, 0)) }
        }
    }
    // Str::apart w pętli równoległej. Wątek bierze z limitu od razu 1/64, bo inaczej wszystkie zmieniałyby jeden
    // licznik w każdym obrocie.
    pub(super) fn apart(f: usize, done: &AtomicUsize, most: usize, n: usize) -> bool {
        let spare = &own().spare;
        let mut left = if spare.get().0 == f { spare.get().1 } else { 0 };
        if left < n {
            let more = n.max(most / 64);
            if done.load(Relaxed) + more > most {
                return false;
            }
            done.fetch_add(more, Relaxed);
            left = more;
        }
        spare.set((f, left - n));
        true
    }
    // Początek stosu programu, który ma go 512 MB.
    static BASE: AtomicUsize = AtomicUsize::new(0);
    #[inline(always)]
    fn sp() -> usize {
        let x: usize;
        // SAFETY: tylko odczyt rejestru.
        unsafe {
            #[cfg(target_arch = "aarch64")]
            core::arch::asm!("mov {}, sp", out(reg) x, options(pure, nomem, nostack, preserves_flags));
            #[cfg(target_arch = "x86_64")]
            core::arch::asm!("mov {}, rsp", out(reg) x, options(pure, nomem, nostack, preserves_flags));
        }
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        {
            let y = 0u8;
            x = std::hint::black_box(&y) as *const u8 as usize;
        }
        x
    }
    pub(super) fn base() {
        BASE.store(sp(), Relaxed);
        if std::env::var("SOWA_THREADS").is_ok_and(|x| x == "test") {
            LEAST.store(2, Relaxed);
        }
    }
    // Komunikat o błędzie składa tylko wątek programu, bo opisy typów nie są wspólne dla wątków. W pętli
    // równoległej błąd bez treści oznacza, że kawałek trzeba policzyć zwyczajnie.
    #[cold]
    #[inline(never)]
    pub fn fail(f: impl FnOnce() -> Ctl) -> Ctl {
        if region() != 0 { Ctl::Type(String::new()) } else { f() }
    }
    const LATE: usize = 64;
    #[repr(C, align(16))]
    struct Room(UnsafeCell<[u64; 16]>);
    unsafe impl Sync for Room {}
    static LOCK: Room = Room(UnsafeCell::new([0; 16]));
    static WAKE: Room = Room(UnsafeCell::new([0; 16]));
    static DONE: Room = Room(UnsafeCell::new([0; 16]));
    // Ile wątków może pracować razem z wątkiem programu. 0: jeszcze nie wiadomo, 1: tylko on.
    static THREADS: AtomicUsize = AtomicUsize::new(0);
    static STARTED: AtomicUsize = AtomicUsize::new(0);
    // Zlecenie, ile wątków ma je jeszcze zacząć i ile je wykonuje. Zmienia je tylko ten, kto ma LOCK.
    struct Job {
        f: Cell<Option<*const dyn Fn(usize)>>,
        want: Cell<usize>,
        busy: Cell<usize>,
    }
    unsafe impl Sync for Job {}
    static JOB: Job = Job { f: Cell::new(None), want: Cell::new(0), busy: Cell::new(0) };
    static LAST: AtomicUsize = AtomicUsize::new(0);

    fn room(r: &'static Room) -> *mut c_void {
        r.0.get() as *mut c_void
    }
    #[inline(always)]
    fn own() -> &'static Own {
        let area = AREA.load(Relaxed);
        let at = sp().wrapping_sub(area);
        let x = if (at as u64) < STACK as u64 * MOST as u64 { (area + (at & !(STACK - 1))) as *const Own } else { MINE.load(Relaxed) };
        // SAFETY: w pętli równoległej każdy wątek ma tu swój Own, który nigdy nie znika.
        unsafe { &*x }
    }
    // Numer zlecenia, które liczy ten wątek, razy 2^40. 0: to nie wątek z AREA, czyli np. wątek serwera.
    #[inline(always)]
    pub(super) fn job() -> usize {
        let area = AREA.load(Relaxed);
        let at = sp().wrapping_sub(area);
        // SAFETY: jak w own.
        if (at as u64) < STACK as u64 * MOST as u64 { unsafe { (*((area + (at & !(STACK - 1))) as *const Own)).job.get() } } else { 0 }
    }
    #[inline(always)]
    pub(super) fn pools() -> &'static Pools {
        // SAFETY: jak w own.
        unsafe { &*own().pools }
    }
    // Zmiana licznika wspólnej wartości, zapisana u siebie. Zwraca, czy to była ostatnia referencja: wie to tylko
    // wątek serwera, który zmienia licznik od razu.
    #[cold]
    #[inline(never)]
    pub(super) fn later(c: &Count, d: isize) -> bool {
        if BACK && job() == 0 {
            return c.0.fetch_add(d as usize, Relaxed) & REFS == 1 && d < 0;
        }
        let p = c as *const Count as usize;
        let at = &own().late[(p >> 4 ^ p >> 12) % LATE];
        let (q, n) = at.get();
        if q == p {
            at.set((p, n + d));
        } else {
            settle((q, n));
            at.set((p, d));
        }
        false
    }
    fn settle((p, n): (usize, isize)) {
        if p != 0 && n != 0 {
            // SAFETY: wspólna wartość żyje co najmniej do końca pętli równoległej.
            unsafe { &*(p as *const Count) }.0.fetch_add(n as usize, Relaxed);
        }
    }
    // Pętla `while` i funkcja rekurencyjna sprawdzają, czy wątek ma przerwać kawałek, bo stos jest za głęboki
    // albo praca trwa za długo.
    #[inline(always)]
    pub fn check() -> Result<(), Ctl> {
        check_turns(1)
    }
    // To samo w pętli, która pyta raz na `turns` obrotów, od 1 do 64. Zegar i tak sprawdza co 1024 obroty.
    #[inline(always)]
    pub fn check_turns(turns: u32) -> Result<(), Ctl> {
        if region() != 0 { slow_check(turns) } else { Ok(()) }
    }
    #[inline(never)]
    fn slow_check(turns: u32) -> Result<(), Ctl> {
        let own = own();
        own.tick.set(own.tick.get().wrapping_add(turns));
        let late = || own.tick.get() % 1024 < turns && clock() > own.until.load(Relaxed);
        if sp() < own.deep || late() { Err(Ctl::Type(String::new())) } else { Ok(()) }
    }

    fn cores() -> usize {
        let n = match std::env::var("SOWA_THREADS").ok().and_then(|x| x.parse().ok()) {
            Some(n) => {
                SHARE_NS.store(1, Relaxed);
                n
            }
            None => unsafe { sysconf(if cfg!(target_os = "macos") { 58 } else if cfg!(target_os = "android") { 97 } else { 84 }) }.max(1) as usize,
        };
        n.clamp(1, MOST)
    }
    // Uruchomienie wątku i jego pamięć też kosztują, więc na każdy ma przypaść co najmniej tyle nanosekund
    // przewidywanej pracy. SOWA_THREADS=n (pomiary) daje zawsze n wątków.
    static SHARE_NS: AtomicUsize = AtomicUsize::new(2_500_000);
    static CREW: AtomicUsize = AtomicUsize::new(1);
    // Praca wszystkich dotychczasowych pętli. Wątek uruchomiony raz służy też następnym, więc jego koszt dzieli się
    // na całą pracę, a w samej pętli na wątek ma przypaść tylko tyle, żeby opłaciło się go obudzić.
    static WORK: AtomicUsize = AtomicUsize::new(0);
    const WAKE_NS: f64 = 300_000.0;
    // Ile wątków weźmie pętla, w której zostało tyle pracy.
    fn crew(work: f64) -> usize {
        let all = WORK.load(Relaxed) as f64 + work;
        WORK.store(all.min(1e15) as usize, Relaxed);
        let n = (all / SHARE_NS.load(Relaxed) as f64).min(work / WAKE_NS) as usize + 1;
        let n = n.clamp(2, THREADS.load(Relaxed).max(2));
        CREW.store(n, Relaxed);
        n
    }
    // Czy są wątki do pomocy.
    pub(super) fn ready() -> bool {
        // Zapytania z threads.map mają swoje stosy, a `deep` liczy się od stosu programu.
        if !PAR || BACK || region() != 0 || HTTP_WAIT.get().is_some() {
            return false;
        }
        open() > 1
    }
    // Ile wątków może pracować razem z wątkiem programu. Pierwsze pytanie tworzy to, czego potrzebują.
    fn open() -> usize {
        // W Wasm miejsce na stosy nie mieści się w usize i bez tego warunku runtime się nie kompiluje.
        if !PAR {
            return 1;
        }
        if THREADS.load(Relaxed) == 0 {
            // SAFETY: tylko wątek programu, raz. Miejsce na stosy jest o jeden za duże, żeby je wyrównać, a pamięć
            // zajmie dopiero to, czego wątki dotkną.
            unsafe {
                pthread_mutex_init(room(&LOCK), std::ptr::null());
                pthread_cond_init(room(&WAKE), std::ptr::null());
                pthread_cond_init(room(&DONE), std::ptr::null());
                let flags = if cfg!(target_os = "macos") { 0x1042 } else { 0x4022 };
                let x = mmap(std::ptr::null_mut(), STACK * (MOST + 1), 3, flags, -1, 0) as usize;
                if x != usize::MAX {
                    AREA.store(x.next_multiple_of(STACK), Relaxed);
                }
                let mine = Own::new(main_pools(), 0, BASE.load(Relaxed).saturating_sub(448 << 20));
                MINE.store(Box::leak(Box::new(mine)), Relaxed);
                THREADS.store(if x != usize::MAX { cores() } else { 1 }, Relaxed);
            }
        }
        THREADS.load(Relaxed)
    }
    extern "C" fn worker(own: *mut c_void) -> *mut c_void {
        // SAFETY: pola JOB czyta i zmienia tylko ten, kto ma LOCK, a zlecenie żyje, dopóki busy > 0.
        unsafe {
            let own = &*(own as *const Own);
            let no = own.no;
            pthread_mutex_lock(room(&LOCK));
            loop {
                while JOB.want.get() == 0 {
                    pthread_cond_wait(room(&WAKE), room(&LOCK));
                }
                JOB.want.set(JOB.want.get() - 1);
                JOB.busy.set(JOB.busy.get() + 1);
                let f = JOB.f.get().unwrap();
                pthread_mutex_unlock(room(&LOCK));
                (*f)(no);
                finish();
                pthread_mutex_lock(room(&LOCK));
                JOB.busy.set(JOB.busy.get() - 1);
                if JOB.busy.get() == 0 {
                    pthread_cond_signal(room(&DONE));
                }
            }
        }
    }
    fn finish() {
        for x in &own().late {
            settle(x.replace((0, 0)));
        }
    }
    // Wykonuje f(k) dla każdego k < n: w wątku programu i w najwyżej `most - 1` innych.
    pub(super) fn run(n: usize, most: usize, f: &dyn Fn(usize)) {
        let next = AtomicUsize::new(0);
        together(n.min(most), &|_| loop {
            let k = next.fetch_add(1, Relaxed);
            if k >= n {
                break;
            }
            f(k);
        });
    }
    // Wykonuje f naraz w najwyżej tylu wątkach. Wraca, gdy skończą wszystkie. Każde f bierze kawałki ze wspólnej
    // kolejki, aż się skończą, więc gdy wątek programu wrócił ze swojego, wątek, który jeszcze nie zaczął, nie ma już
    // nic do zrobienia i nie trzeba na niego czekać.
    fn together(most: usize, f: &dyn Fn(usize)) {
        let want = hire(most.min(THREADS.load(Relaxed)).saturating_sub(1), worker);
        // SAFETY: jak w worker; f żyje dłużej niż praca wątków, bo ta funkcja na nie czeka.
        unsafe {
            if want > 0 {
                pthread_mutex_lock(room(&LOCK));
                JOB.f.set(Some(std::mem::transmute::<*const dyn Fn(usize), *const dyn Fn(usize)>(f)));
                JOB.want.set(want);
                pthread_mutex_unlock(room(&LOCK));
                for _ in 0..want {
                    pthread_cond_signal(room(&WAKE));
                }
            }
            f(0);
            finish();
            if want > 0 {
                pthread_mutex_lock(room(&LOCK));
                JOB.want.set(0);
                while JOB.busy.get() > 0 {
                    pthread_cond_wait(room(&DONE), room(&LOCK));
                }
                JOB.f.set(None);
                pthread_mutex_unlock(room(&LOCK));
            }
        }
    }
    // Uruchamia wątki, aż będzie ich tyle, i oddaje, ile z nich naprawdę jest.
    fn hire(want: usize, work: extern "C" fn(*mut c_void) -> *mut c_void) -> usize {
        // SAFETY: AREA jest gotowa, bo wcześniej było `open`, a wątki uruchamia tylko wątek programu.
        unsafe {
            while STARTED.load(Relaxed) < want {
                let (no, mut t, mut a) = (STARTED.load(Relaxed) + 1, 0, [0u64; 16]);
                let attr = a.as_mut_ptr() as *mut c_void;
                pthread_attr_init(attr);
                let x = AREA.load(Relaxed) + (no - 1) * STACK;
                let own = x as *mut Own;
                let pools = Box::leak(Box::new(Pools::new(BIG_KEEP / MOST)));
                own.write(Own::new(pools, no, x + STACK - LIMIT));
                let bad = mprotect((x + GAP) as *mut u8, GAP, 0) != 0
                    || pthread_attr_setstack(attr, (x + 2 * GAP) as *mut c_void, STACK - 2 * GAP) != 0
                    || pthread_create(&mut t, attr, work, own as *mut c_void) != 0;
                pthread_attr_destroy(attr);
                if bad {
                    break;
                }
                STARTED.store(no, Release);
            }
        }
        want.min(STARTED.load(Relaxed))
    }

    // ---------- pętla ----------

    // Zegar dla Own::until.
    #[inline]
    fn clock() -> u64 {
        #[cfg(sowa_back)]
        return limits::now();
        #[cfg(not(sowa_back))]
        now()
    }
    fn now() -> u64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64)
    }
    // Od tylu nanosekund przewidywanej reszty pętli warto uruchomić wątki, a krótszych kawałków nie warto dzielić.
    const WORTH: f64 = 250_000.0;
    const PIECE: f64 = 40_000.0;
    // Ile nanosekund trwał obrót od poprzedniego pytania i czy to dość długo, żeby zegar i zimna pamięć podręczna
    // nie zawyżyły wyniku.
    fn pace(from: &mut u64, turns: usize) -> (f64, bool) {
        let was = std::mem::replace(from, now());
        let took = from.saturating_sub(was);
        ((took as f64 / turns as f64).max(0.1), took >= 10_000)
    }
    // Od tylu obrotów pętla może być równoległa. SOWA_THREADS=test (testy kompilatora) ustawia 2, a wtedy
    // równoległa jest każda pętla, która może, i dzieli się na małe kawałki.
    static LEAST: AtomicUsize = AtomicUsize::new(64);
    // Ile kawałków było na nic w całym programie, po odjęciu dobrych.
    static BAD: AtomicUsize = AtomicUsize::new(0);
    const TOO_BAD: usize = 64;
    // Lista w stanie pętli jest wspólna tylko do pierwszej zmiany. Kawałek, który ją zmienia, kopiuje więc całą
    // i trzyma do końca pętli. Kopie ze wszystkich kawałków mogą zająć najwyżej tyle bajtów, a kopiowanie
    // najwyżej połowę czasu, w którym kawałek liczy. Inaczej pętla idzie po kolei, w miejscu i bez kopii.
    const COPIES: usize = 256 << 20;
    const COPY_NS: f64 = 0.25;
    const COPY_SHARE: f64 = 0.5;
    // Ile bajtów warto skopiować przy pracy, która trwa tyle nanosekund.
    fn worth(ns: f64) -> usize {
        if LEAST.load(Relaxed) == 2 { COPIES } else { ((COPY_SHARE * ns / COPY_NS) as usize).min(COPIES) }
    }
    // Stan dla `each_link` jest mały, bo zapisuje się go co kilka obrotów.
    const SMALL_STATE: usize = 64 << 10;

    // Pętla od 0 do n. `body(a, b, stan)` wykonuje obroty od a do b i oddaje stan po nich. `init` liczy stałe
    // programu, których używa pętla, bo robi to tylko wątek programu.
    #[inline(always)]
    pub fn each<S: State>(n: usize, st: S, init: impl Fn(), body: impl Fn(usize, usize, S) -> Result<S, Ctl>) -> Result<S, Ctl> {
        if !PAR || n < LEAST.load(Relaxed) || region() != 0 { body(0, n, st) } else { wide(n, st, &init, &body, None) }
    }
    // To samo, gdy obrót zależy od wyniku poprzedniego. `lite` to pętla bez dopisywania do Acc: wątek programu
    // wykonuje ją najpierw całą i zapamiętuje stany, od których wątki zaczną swoje kawałki.
    #[inline(always)]
    pub fn each_after<S: State>(
        n: usize,
        st: S,
        init: impl Fn(),
        body: impl Fn(usize, usize, S) -> Result<S, Ctl>,
        lite: impl Fn(usize, usize, S) -> Result<S, Ctl>,
        memos: &[&dyn Early],
    ) -> Result<S, Ctl> {
        if !PAR || n < LEAST.load(Relaxed) || region() != 0 { body(0, n, st) } else { wide(n, st, &init, &body, Some((&lite, memos))) }
    }
    type Lite<'a, S> = Option<(&'a dyn Fn(usize, usize, S) -> Result<S, Ctl>, &'a [&'a dyn Early])>;

    // Wyniki, które zależą tylko od numeru obrotu, a są potrzebne w `lite`. Wątki wykonują najpierw `lite` od
    // przypadkowych stanów, żeby je policzyć, a potem te obroty tylko je czytają.
    pub struct Memo<T> {
        // Kawałek k zaczyna się od obrotu from + k * size. Numery obrotów w kawałku rosną.
        parts: UnsafeCell<Vec<UnsafeCell<Vec<(usize, T)>>>>,
        from: Cell<usize>,
        size: Cell<usize>,
        fill: Cell<bool>,
    }
    pub trait Early {
        fn open(&self, from: usize, size: usize, count: usize);
        fn close(&self);
    }
    impl<T: Clone> Memo<T> {
        #[inline(always)]
        pub fn new() -> Memo<T> {
            Memo { parts: UnsafeCell::new(vec![]), from: Cell::new(0), size: Cell::new(1), fill: Cell::new(false) }
        }
        #[inline(always)]
        pub fn get(&self, i: usize, f: impl FnOnce() -> Result<T, Ctl>) -> Result<T, Ctl> {
            // SAFETY: tablicę zmieniają tylko `open` i `new`, gdy pętla nie działa.
            let Some(part) = unsafe { &*self.parts.get() }.get(i.wrapping_sub(self.from.get()) / self.size.get()) else { return f() };
            if self.fill.get() {
                let x = f()?;
                // SAFETY: kawałek liczy jeden wątek, a czytać można dopiero po `close`.
                unsafe { (*part.get()).push((i, x.clone())) };
                return Ok(x);
            }
            // SAFETY: po `close` nikt nie zapisuje.
            let part = unsafe { &*part.get() };
            match part.binary_search_by_key(&i, |x| x.0) {
                Ok(k) => Ok(part[k].1.clone()),
                Err(_) => f(),
            }
        }
    }
    impl<T> Early for Memo<T> {
        fn open(&self, from: usize, size: usize, count: usize) {
            // SAFETY: pętla jeszcze nie działa.
            unsafe { *self.parts.get() = (0..count).map(|_| UnsafeCell::new(vec![])).collect() };
            self.from.set(from);
            self.size.set(size);
            self.fill.set(true);
        }
        fn close(&self) {
            self.fill.set(false);
        }
    }
    // Funkcje ogólne niżej mają `#[inline]`, żeby rustc kompilował je razem z funkcją, która ich używa. Inaczej
    // wszystkie trafiłyby do jednego modułu, na który czekałaby reszta.
    #[cold]
    #[inline]
    fn wide<S: State>(
        n: usize,
        mut st: S,
        init: &dyn Fn(),
        body: &impl Fn(usize, usize, S) -> Result<S, Ctl>,
        lite: Lite<S>,
    ) -> Result<S, Ctl> {
        let test = LEAST.load(Relaxed) == 2;
        let (mut i, mut more, mut from) = (0, if test { 1 } else { 32 }, now());
        let each = loop {
            let end = n.min(i + more);
            let was = i;
            st = body(i, end, st)?;
            i = end;
            if i == n {
                return Ok(st);
            }
            let (ns, sure) = pace(&mut from, i - was);
            if sure && ns * (n - i) as f64 > WORTH || test {
                break ns;
            }
            more = i;
        };
        if BAD.load(Relaxed) > TOO_BAD || !ready() {
            return body(i, n, st);
        }
        init();
        let crew = crew(if test { f64::MAX } else { each * (n - i) as f64 });
        let mut size = if test { ((n - i) / 200).max(3) } else { (n - i).div_ceil(crew * 6).max((PIECE / each) as usize).max(1) };
        // Stan sprzed kawałka i po nim.
        let copied = 2 * st.weight();
        if copied > 0 {
            // Przy dużym stanie kawałki są większe, więc jest ich mniej.
            let most = (COPIES / copied).max(1);
            size = size.max((n - i).div_ceil(most));
            if !test {
                size = size.max((copied as f64 * COPY_NS / COPY_SHARE / each) as usize);
            }
            if !test && (n - i).div_ceil(size) < 4 {
                return body(i, n, st);
            }
        }
        split(i, n, size, each, crew, st, body, lite)
    }
    // Stan na początku i na końcu kawałka.
    type Piece<S> = UnsafeCell<Option<(S, S)>>;
    // Obroty od i do n w kawałkach po `size`.
    #[inline]
    fn split<S: State>(
        i: usize,
        n: usize,
        size: usize,
        each: f64,
        crew: usize,
        mut st: S,
        body: &impl Fn(usize, usize, S) -> Result<S, Ctl>,
        lite: Lite<S>,
    ) -> Result<S, Ctl> {
        let count = (n - i).div_ceil(size);
        let at = |k: usize| n.min(i + k * size);
        let time = 50_000_000 + (20.0 * each * size as f64) as u64;
        // Stany z each_after. Powstają przed pętlą równoległą, więc są wspólne dla wątków.
        let mut known: Vec<(S, Vec<i64>)> = vec![];
        let mut last = None;
        if let Some((lite, memos)) = lite {
            if !memos.is_empty() {
                memos.iter().for_each(|m| m.open(i, size, count));
                // Stany na początku kawałków są złe, więc wyniki i błędy są nieważne.
                region_run(count, time, &|k| lite(at(k), at(k + 1), st.fork((k * size) as i64)).ok().map(drop));
                memos.iter().for_each(|m| m.close());
            }
            let from = now();
            let mut s = st.fork(0);
            let mut held = 0;
            for k in 0..count {
                let mut sizes = vec![];
                s.sizes(&mut sizes);
                known.push((s.mark(), sizes));
                // Lista mogła urosnąć dopiero w pętli.
                held += s.weight();
                if held > COPIES {
                    return body(i, n, st);
                }
                // Błąd albo pętla, w której prawie cała praca jest w `lite`.
                let slow = k % 8 == 1 && now().saturating_sub(from) as f64 > 20_000.0 + 0.6 * each * (k * size) as f64;
                match lite(at(k), at(k + 1), s) {
                    Ok(x) if !slow || LEAST.load(Relaxed) == 2 => s = x,
                    _ => {
                        BAD.fetch_add(8, Relaxed);
                        return body(i, n, st);
                    }
                }
            }
            // Lista, która w pętli tylko rośnie: kawałek kopiuje jej początek, średnio połowę, i oddaje go zaraz
            // po swojej pracy. Naraz jest więc najwyżej tyle kopii, ile wątków.
            let half = s.grown() / 2;
            if half * crew > 2 * COPIES || half > worth(each * size as f64) {
                return body(i, n, st);
            }
            last = Some(s);
        }
        let done: Vec<Piece<S>> = (0..count).map(|_| UnsafeCell::new(None)).collect();
        let base = &st;
        let exact = |k: usize| {
            let (s, sizes) = known.get(k)?;
            let mut s = s.fork(0);
            s.fill(last.as_ref()?, &mut sizes.iter().copied());
            Some(s)
        };
        let start = |k: usize| {
            if let Some(s) = exact(k) {
                return s;
            }
            let from = (k * size) as i64;
            if k > 0 && size > 2 {
                if let Ok(s) = body(at(k) - 1, at(k), base.fork(from - 1)) {
                    return s.fork(0);
                }
            }
            base.fork(from)
        };
        let held = AtomicUsize::new(0);
        let ran = share(count, time, &|k| {
            if held.load(Relaxed) > COPIES {
                return;
            }
            let s = start(k);
            let was = s.mark();
            if let Ok(mut s) = body(at(k), at(k + 1), s) {
                held.fetch_add(was.weight() + s.weight(), Relaxed);
                if k + 1 < count {
                    s.release();
                }
                // SAFETY: kawałek k ma tylko ten wątek.
                unsafe { *done[k].get() = Some((was, s)) };
            }
        });
        if !ran {
            return body(i, n, st);
        }
        // Dobre kawałki po kolei trafiają do stanu, a pozostałe trzeba policzyć jeszcze raz.
        let mut done = done.into_iter().map(|p| p.into_inner());
        let mut k = 0;
        while k < count {
            let mut run: Vec<(S, S)> = vec![];
            let mut wrong = false;
            for p in done.by_ref() {
                let Some(p) = p else {
                    wrong = true;
                    break;
                };
                run.push(p);
                if !st.fits(&|j| &run[j].0, &|j| &run[j].1, run.len() - 1) {
                    run.pop();
                    wrong = true;
                    break;
                }
            }
            k += run.len();
            BAD.store(BAD.load(Relaxed).saturating_sub(run.len()), Relaxed);
            st.join(run.into_iter().map(|p| p.1).collect());
            if wrong {
                if let Some(s) = exact(k) {
                    st.restore(s);
                }
                st = body(at(k), at(k + 1), st)?;
                BAD.fetch_add(1, Relaxed);
                k += 1;
            }
        }
        Ok(st)
    }

    // ---------- pętla ze stanem ----------

    // Pętla, w której obrót zależy od stanu po poprzednim, ale stan często wraca do początkowego, jak po pustej
    // linii w Markdownie. Każdy kawałek zaczyna od stanu sprzed pętli i zapisuje stany po drodze. Potem kawałek
    // przed nim liczy dalej za swój koniec, aż trafi na taki sam stan. Od tego miejsca wynik jest ten sam.
    #[inline(always)]
    pub fn each_link<S: State>(n: usize, st: S, init: impl Fn(), body: impl Fn(usize, usize, S) -> Result<S, Ctl>) -> Result<S, Ctl> {
        if !PAR || n < LEAST.load(Relaxed) || region() != 0 { body(0, n, st) } else { wide_link(n, st, &init, &body) }
    }
    // Stan przed obrotem `at` i ile do tego miejsca dopisano.
    struct Mark<S> {
        at: usize,
        s: S,
        sizes: Vec<i64>,
    }
    struct Part<S> {
        marks: Vec<Mark<S>>,
        end: S,
    }
    // Pierwsze stany kawałka są zapisane co obrót, a dalsze rzadziej.
    const DENSE: usize = 48;
    const RARE: usize = 16;
    // None: błąd albo zapisane stany zajęłyby więcej niż `room` bajtów.
    #[inline]
    fn part<S: State>(lo: usize, hi: usize, mut s: S, room: usize, body: &impl Fn(usize, usize, S) -> Result<S, Ctl>) -> Option<Part<S>> {
        let mut marks = Vec::with_capacity(DENSE + (hi - lo) / RARE + 2);
        let mut at = lo;
        let mut held = 0;
        loop {
            let mut sizes = vec![];
            s.sizes(&mut sizes);
            held += s.weight();
            if held > room {
                return None;
            }
            marks.push(Mark { at, s: s.fork(0), sizes });
            if at == hi {
                return Some(Part { marks, end: s });
            }
            let to = hi.min(at + if at - lo < DENSE { 1 } else { RARE });
            s = body(at, to, s).ok()?;
            at = to;
        }
    }
    // Liczy od pierwszego zapisanego stanu do takiego samego: stan i numer zapisanego. Bez niego dochodzi do
    // ostatniego.
    #[inline]
    fn meet<S: State>(mut s: S, marks: &[Mark<S>], body: &impl Fn(usize, usize, S) -> Result<S, Ctl>) -> Result<(S, Option<usize>), Ctl> {
        for (j, m) in marks.iter().enumerate() {
            if j > 0 {
                s = body(marks[j - 1].at, m.at, s)?;
            }
            if s.same(&m.s) {
                return Ok((s, Some(j)));
            }
        }
        Ok((s, None))
    }
    #[cold]
    #[inline]
    fn wide_link<S: State>(n: usize, mut st: S, init: &dyn Fn(), body: &impl Fn(usize, usize, S) -> Result<S, Ctl>) -> Result<S, Ctl> {
        let test = LEAST.load(Relaxed) == 2;
        if st.weight() > SMALL_STATE {
            return body(0, n, st);
        }
        // Stan, od którego zaczynają kawałki, i numer obrotu przed nim.
        let mut origin = (st.fork(0), 0);
        let (mut i, mut more, mut from) = (0, if test { 1 } else { 32 }, now());
        let each = loop {
            let end = n.min(i + more);
            let was = i;
            st = body(i, end, st)?;
            i = end;
            if i == n {
                return Ok(st);
            }
            let (ns, sure) = pace(&mut from, i - was);
            // Część pracy pójdzie na marne, więc musi jej być więcej niż w zwykłej pętli.
            if sure && ns * (n - i) as f64 > 4.0 * WORTH || test {
                break ns;
            }
            more = i;
        };
        if BAD.load(Relaxed) > TOO_BAD || !ready() {
            return body(i, n, st);
        }
        // Najpierw próba na małym kawałku: czy stan liczony od początkowego w ogóle dogoni prawdziwy.
        let mut tries = 0;
        while !test {
            let to = n.min(i + ((n - i) / 64).max(64));
            let room = worth(each * (to - i) as f64) + SMALL_STATE;
            let Some(p) = part(i, to, origin.0.fork((i - origin.1) as i64), room, body) else { return body(i, n, st) };
            let (s, met) = match meet(st.fork(0), &p.marks, body) {
                Ok(x) => x,
                // Błąd zwykłej pętli.
                Err(_) => return body(i, n, st),
            };
            let mut found = vec![s];
            if let Some(j) = met {
                found.push(p.rest(j));
            }
            if !st.fits(&|j| &found[j], &|j| &found[j], found.len() - 1) {
                return body(i, n, st);
            }
            st.join(found);
            i = to;
            if met.is_some() {
                break;
            }
            origin = (st.fork(0), i);
            tries += 1;
            if tries == 3 || i == n {
                BAD.fetch_add(8, Relaxed);
                return body(i, n, st);
            }
        }
        if i == n {
            return Ok(st);
        }
        init();
        let crew = crew(if test { f64::MAX } else { each * (n - i) as f64 });
        let size = if test { ((n - i) / 40).max(3) } else { (n - i).div_ceil(crew * 4).max((PIECE / each) as usize).max(1) };
        // Gdy kawałek nie spotka się z następnym, w stanie mogło zostać coś, czego początkowy nie ma. Następne
        // kawałki zaczynają wtedy od nowego stanu.
        let (mut all, mut at, mut starts) = (vec![st.fork(0)], i, 0);
        while at < n {
            let Some(end) = link(at, n, size, each, &mut all, &origin, starts < 6, body) else { return body(i, n, st) };
            origin = (all[all.len() - 1].fork(0), end);
            at = end;
            starts += 1;
        }
        // Błąd ma zgłosić zwykła pętla, od początku.
        if !st.fits(&|j| &all[j], &|j| &all[j], all.len() - 1) {
            return body(i, n, st);
        }
        st.join(all);
        Ok(st)
    }
    impl<S: State> Part<S> {
        // Koniec kawałka bez tego, co dopisał przed stanem j.
        #[inline]
        fn rest(self, j: usize) -> S {
            let mut end = self.end;
            end.cut(&mut self.marks[j].sizes.iter().copied());
            end
        }
    }
    // Wykonuje f(k) dla k < n w pętli równoległej. Na jeden kawałek wątek ma `time` nanosekund. False: skończyły
    // się numery pętli i nic się nie wykonało.
    fn share(n: usize, time: u64, f: &dyn Fn(usize)) -> bool {
        let no = LAST.load(Relaxed) + 1;
        if no >> 24 != 0 {
            return false;
        }
        LAST.store(no, Relaxed);
        let next = AtomicUsize::new(0);
        let (from, crew) = (now(), n.min(CREW.load(Relaxed)));
        stash(true);
        REGION.store(no << REFS_BITS, SeqCst);
        together(crew, &|_| loop {
            let k = next.fetch_add(1, Relaxed);
            if k >= n {
                break;
            }
            own().until.store(now().saturating_add(time), Relaxed);
            f(k);
        });
        REGION.store(0, SeqCst);
        stash(false);
        SAVED.fetch_add(now().saturating_sub(from) as usize * (crew - 1), Relaxed);
        true
    }
    // To samo z wynikami. None w środku: kawałek się nie udał.
    #[inline]
    fn region_run<T>(n: usize, time: u64, f: &dyn Fn(usize) -> Option<T>) -> Option<Vec<Option<T>>> {
        let out: Vec<UnsafeCell<Option<T>>> = (0..n).map(|_| UnsafeCell::new(None)).collect();
        // SAFETY: wynik k ma tylko ten wątek.
        share(n, time, &|k| unsafe { *out[k].get() = f(k) }).then(|| out.into_iter().map(|x| x.into_inner()).collect())
    }
    // Ile nanosekund, najwyżej, zaoszczędziły dotąd pętle równoległe.
    static SAVED: AtomicUsize = AtomicUsize::new(0);
    // threads.map z lambdą, która tylko liczy: f(i) dla i < n, wyniki w kolejności listy. Program sam poprosił
    // o wątki, więc pracują od dwóch elementów i bez sprawdzania, czy to się opłaca.
    //
    // `inner`: w lambdzie są pętle, które umieją się podzielić. W wątku idą po kolei, więc przy kilku elementach
    // większość rdzeni by stała. Wtedy wątek programu liczy element sam (`alone` dzieli też pętle wprost w
    // lambdzie) i sprawdza, co jest szybsze: tak samo policzyć resztę czy rozdać ją wątkom.
    #[cfg(not(sowa_back))]
    pub fn map<B>(n: usize, inner: bool, alone: impl Fn(usize) -> Result<B, Ctl>, f: impl Fn(usize) -> Result<B, Ctl>) -> Result<Rc<Vec<B>>, Ctl> {
        let mut out = Vec::with_capacity(n);
        let mut few = inner && ready() && n * 2 <= THREADS.load(Relaxed);
        while out.len() < n {
            let from = out.len();
            if n - from < 2 || few || !ready() {
                let (start, saved) = (now(), SAVED.load(Relaxed));
                out.push(alone(from)?);
                let took = now().saturating_sub(start) as usize;
                // W jednym wątku ten element trwałby o tyle dłużej, ile zaoszczędziły jego pętle.
                few = few && took * (n - out.len()) < took + (SAVED.load(Relaxed) - saved);
                continue;
            }
            let threads = THREADS.load(Relaxed);
            CREW.store(threads, Relaxed);
            // Małe kawałki, bo jeden element może liczyć się dużo dłużej niż inne.
            let size = ((n - from) / (threads * 8)).max(1);
            let at = |k: usize| n.min(from + k * size);
            let bad = AtomicUsize::new(usize::MAX);
            let parts = region_run((n - from).div_ceil(size), u64::MAX, &|k| {
                if k > bad.load(Relaxed) {
                    return None;
                }
                let part = (at(k)..at(k + 1)).map(|i| f(i).ok()).collect::<Option<Vec<B>>>();
                if part.is_none() {
                    bad.fetch_min(k, Relaxed);
                }
                part
            });
            // Kawałek z błędem albo za głębokim stosem liczy jeszcze raz wątek programu: tylko on umie złożyć
            // komunikat. Dalej idą znowu wątki.
            let done = parts.into_iter().flatten().map_while(|p| p).flatten();
            out.extend(done);
            for i in out.len()..n.min(out.len() + size) {
                out.push(alone(i)?);
            }
        }
        Ok(Rc::new(out))
    }
    // ---------- threads.map w serwerze ----------

    // W serwerze elementy liczą osobne wątki, a wątek serwera obsługuje inne żądania, nawet gdy element jest jeden.
    // Dane są wspólne, bo kopia dużej listy trwałaby czasem dłużej niż samo liczenie.
    #[cfg(sowa_back)]
    pub fn map<B>(n: usize, _inner: bool, alone: impl Fn(usize) -> Result<B, Ctl>, f: impl Fn(usize) -> Result<B, Ctl>) -> Result<Rc<Vec<B>>, Ctl> {
        let mut out: Vec<B> = Vec::with_capacity(n);
        // Ile elementów wątki oddały, a wątek serwera policzył: zwykle ma większy stos.
        let mut helped = 0;
        while out.len() < n {
            let from = out.len();
            if helped < 8 && back::map(&mut out, n, &f)? {
                if out.len() == n {
                    break;
                }
                request_in_time()?;
                helped += 1;
            }
            // Element z błędem liczy jeszcze raz wątek serwera: tylko on umie złożyć komunikat.
            debug_assert!(out.len() >= from);
            out.push(alone(out.len())?);
        }
        Ok(Rc::new(out))
    }
    #[cfg(sowa_back)]
    pub mod back {
        use super::*;

        unsafe extern "C" {
            fn write(fd: c_int, from: *const c_void, n: usize) -> isize;
        }

        // Zlecenie leży na stosie żądania, które na nie czeka. Pola w Cell czyta i zmienia tylko ten, kto ma LOCK.
        struct Job {
            // Liczy elementy od a do b i zapisuje w Cell, ile już ma.
            f: *const dyn Fn(usize, usize, &Cell<usize>),
            // Numer razy 2^40.
            no: usize,
            until: u64,
            from: usize,
            n: usize,
            size: usize,
            // Ile elementów ma każdy z `parts` kawałków. Kawałek zapisuje swoje raz, po policzeniu.
            done: *const Cell<usize>,
            parts: usize,
            // Pierwszy kawałek, którego nikt jeszcze nie wziął, i ile ich teraz trwa.
            part: Cell<usize>,
            busy: Cell<usize>,
            // Pierwszy element, który się nie udał.
            bad: AtomicUsize,
            // Zadanie serwera, które czeka. NONE: wątek serwera czeka sam, na DONE.
            task: usize,
            over: Cell<bool>,
            next: Cell<*const Job>,
        }
        const NONE: usize = usize::MAX;
        // Zlecenia, które mają jeszcze kawałki do wzięcia, i te, które się skończyły, a serwer o tym nie wie.
        struct Queue {
            first: Cell<*const Job>,
            last: Cell<*const Job>,
        }
        unsafe impl Sync for Queue {}
        static TODO: Queue = Queue::new();
        static OVER: Queue = Queue::new();
        impl Queue {
            const fn new() -> Queue {
                Queue { first: Cell::new(std::ptr::null()), last: Cell::new(std::ptr::null()) }
            }
            // SAFETY dla wszystkich trzech: wątek ma LOCK, a zlecenia na liście żyją.
            unsafe fn push(&self, job: *const Job) {
                unsafe { (*job).next.set(std::ptr::null()) };
                match self.last.replace(job) {
                    x if x.is_null() => self.first.set(job),
                    x => unsafe { (*x).next.set(job) },
                }
            }
            unsafe fn pop(&self) -> *const Job {
                let job = self.first.get();
                if !job.is_null() {
                    self.first.set(unsafe { (*job).next.get() });
                    if self.first.get().is_null() {
                        self.last.set(std::ptr::null());
                    }
                }
                job
            }
            unsafe fn remove(&self, job: *const Job) {
                let mut left = self.first.replace(std::ptr::null());
                self.last.set(std::ptr::null());
                while !left.is_null() {
                    let next = unsafe { (*left).next.get() };
                    if left != job {
                        unsafe { self.push(left) };
                    }
                    left = next;
                }
            }
        }

        // Gniazdo, na którym serwer czeka na skończone zlecenia.
        static BELL: AtomicUsize = AtomicUsize::new(NONE);
        pub(in super::super) fn bell(fd: c_int) {
            BELL.store(fd as usize, Relaxed);
        }
        // Zadania, których zlecenia się skończyły.
        pub(in super::super) fn over(mut wake: impl FnMut(usize)) {
            // SAFETY: zadanie nie ruszy, dopóki nie dowie się o tym tutaj, więc jego zlecenie jeszcze żyje.
            unsafe {
                pthread_mutex_lock(room(&LOCK));
                loop {
                    let job = OVER.pop();
                    if job.is_null() {
                        break;
                    }
                    wake((*job).task);
                }
                pthread_mutex_unlock(room(&LOCK));
            }
        }

        extern "C" fn worker(me: *mut c_void) -> *mut c_void {
            // SAFETY: zlecenie żyje, dopóki ma kawałki do wzięcia albo takie, które trwają.
            unsafe {
                let me = &*(me as *const Own);
                pthread_mutex_lock(room(&LOCK));
                loop {
                    let job = TODO.pop();
                    if job.is_null() {
                        pthread_cond_wait(room(&WAKE), room(&LOCK));
                        continue;
                    }
                    let at = &*job;
                    let k = at.part.get();
                    at.part.set(k + 1);
                    at.busy.set(at.busy.get() + 1);
                    // Następny wątek weźmie kawałek innego zlecenia, więc małe nie czeka, aż skończy się duże.
                    if at.part.get() < at.parts {
                        TODO.push(job);
                    }
                    pthread_mutex_unlock(room(&LOCK));
                    let (a, done) = (at.from + k * at.size, Cell::new(0));
                    let b = at.n.min(a + at.size);
                    me.job.set(at.no);
                    me.until.store(at.until, Relaxed);
                    // Panikę powtórzy i opisze wątek serwera.
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (*at.f)(a, b, &done)));
                    finish();
                    me.until.store(u64::MAX, Relaxed);
                    me.job.set(0);
                    (*at.done.add(k)).set(done.get());
                    let bad = a + done.get() < b;
                    if bad {
                        at.bad.fetch_min(a + done.get(), Relaxed);
                    }
                    pthread_mutex_lock(room(&LOCK));
                    at.busy.set(at.busy.get() - 1);
                    // Kawałki są brane po kolei, więc te przed złym już ktoś ma, a dalsze nie są potrzebne.
                    if bad && at.part.get() < at.parts {
                        at.part.set(at.parts);
                        TODO.remove(job);
                    }
                    if at.part.get() == at.parts && at.busy.get() == 0 {
                        at.over.set(true);
                        if at.task == NONE {
                            pthread_cond_signal(room(&DONE));
                        } else {
                            let first = OVER.first.get().is_null();
                            OVER.push(job);
                            // Jeden bajt na całą listę, więc gniazdo się nie zapełni.
                            if first {
                                write(BELL.load(Relaxed) as c_int, [1u8].as_ptr() as *const c_void, 1);
                            }
                        }
                    }
                }
            }
        }

        // Numery zleceń. Zlecenie nie może dostać numeru, który ma jakaś wartość, którą widzi, a wartości z
        // numerem trzyma tylko to samo żądanie albo program od czasu sprzed `serve`. Numery sprzed `serve` nie
        // wracają więc nigdy, a pozostałe wracają dopiero po obejściu wszystkich.
        static SERVED: AtomicUsize = AtomicUsize::new(0);
        const ALL: u64 = (1 << 24) - 1;
        static COUNT: AtomicU64 = AtomicU64::new(0);
        pub(in super::super) fn serving() {
            SERVED.store(COUNT.load(Relaxed).min(ALL) as usize, Relaxed);
        }
        // `first`: pierwsze zlecenie tego żądania, 0: jeszcze go nie było. None: numerów zabrakło.
        fn number(first: Option<&Cell<u64>>) -> Option<usize> {
            let (no, old) = (COUNT.load(Relaxed) + 1, SERVED.load(Relaxed) as u64);
            let round = ALL - old;
            let from = first.map_or(old + 1, |x| if x.get() == 0 { no } else { x.get() });
            if no - from >= round {
                return None;
            }
            first.inspect(|x| x.set(from));
            COUNT.store(no, Relaxed);
            Some((old + 1 + (no - old - 1) % round) as usize)
        }

        struct Out<B>(*mut B);
        // SAFETY: każdy element pisze jeden wątek, a czyta go potem tylko wątek serwera.
        unsafe impl<B> Sync for Out<B> {}
        impl<B> Out<B> {
            unsafe fn at(&self, i: usize) -> *mut B {
                unsafe { self.0.add(i) }
            }
        }
        // Dopisuje do `out` elementy aż do pierwszego, który się nie udał. false: nie ma wątków i nic nie policzył.
        pub(super) fn map<B>(out: &mut Vec<B>, n: usize, f: &impl Fn(usize) -> Result<B, Ctl>) -> Result<bool, Ctl> {
            let (from, to) = (out.len(), Out(out.as_mut_ptr()));
            let bad = |b: &AtomicUsize, i: usize| i > b.load(Relaxed);
            // SAFETY: `out` ma miejsce na n elementów.
            let go = |a: usize, b: usize, done: &Cell<usize>, stop: &AtomicUsize| unsafe {
                for i in a..b {
                    let until = own().until.load(Relaxed);
                    if bad(stop, i) || until != u64::MAX && limits::now() > until {
                        return;
                    }
                    let Ok(x) = f(i) else { return };
                    to.at(i).write(x);
                    done.set(i + 1 - a);
                }
            };
            let Some((end, size, parts)) = run(from, n, &go)? else { return Ok(false) };
            // SAFETY: elementy do `end` są policzone, a te za nim nie są potrzebne.
            unsafe {
                for (k, done) in parts.iter().enumerate() {
                    let a = from + k * size;
                    for i in a.max(end)..a + done.get() {
                        to.at(i).drop_in_place();
                    }
                }
                out.set_len(end);
            }
            Ok(true)
        }
        // Wspólna część dla wszystkich typów: pierwszy element, którego nie ma, rozmiar kawałka i ile każdy policzył.
        #[allow(clippy::type_complexity)]
        fn run(from: usize, n: usize, go: &dyn Fn(usize, usize, &Cell<usize>, &AtomicUsize)) -> Result<Option<(usize, usize, Vec<Cell<usize>>)>, Ctl> {
            // Wątek serwera nie liczy, więc zostaje dla niego jeden rdzeń.
            let threads = match open() {
                1 => 0,
                n => hire(n - 1, worker),
            };
            if threads == 0 {
                return Ok(None);
            }
            // Skończony czas i to, że żądanie trzeba zacząć od nowa, są błędami jak przy każdym czekaniu.
            request_in_time()?;
            let task = crew::bell();
            if task.is_some() {
                crew::sending()?;
            }
            let Some(no) = number(crew::first_job()) else { return Ok(None) };
            // Małe kawałki, bo jeden element może liczyć się dużo dłużej niż inne.
            let size = ((n - from) / (threads * 8)).max(1);
            let done = vec![Cell::new(0); (n - from).div_ceil(size)];
            let end = UNTIL.get().map_or(u64::MAX, |t| {
                limits::now().saturating_add(t.saturating_duration_since(std::time::Instant::now()).as_nanos() as u64)
            });
            let mut job = Job {
                f: &|_, _, _| {},
                no: no << REFS_BITS,
                until: end,
                from,
                n,
                size,
                done: done.as_ptr(),
                parts: done.len(),
                part: Cell::new(0),
                busy: Cell::new(0),
                bad: AtomicUsize::new(n),
                task: task.unwrap_or(NONE),
                over: Cell::new(false),
                next: Cell::new(std::ptr::null()),
            };
            let stop = &raw const job.bad;
            // SAFETY: `bad` żyje tak długo jak zlecenie.
            let f = move |a: usize, b: usize, done: &Cell<usize>| go(a, b, done, unsafe { &*stop });
            let f: &dyn Fn(usize, usize, &Cell<usize>) = &f;
            lend();
            // SAFETY: ta funkcja nie skończy się, dopóki wątki używają zlecenia, więc czas życia można pominąć.
            unsafe {
                job.f = std::mem::transmute::<*const dyn Fn(usize, usize, &Cell<usize>), *const dyn Fn(usize, usize, &Cell<usize>)>(f);
                REGION.store(REGION.load(Relaxed) + 1, SeqCst);
                pthread_mutex_lock(room(&LOCK));
                TODO.push(&job);
                for _ in 0..threads.min(done.len()) {
                    pthread_cond_signal(room(&WAKE));
                }
                match task {
                    Some(_) => {
                        pthread_mutex_unlock(room(&LOCK));
                        crew::wait_job();
                    }
                    None => {
                        // Limitu czasu pilnuje teraz samo zlecenie.
                        idle(|| {
                            while !job.over.get() {
                                pthread_cond_wait(room(&DONE), room(&LOCK));
                            }
                        });
                        pthread_mutex_unlock(room(&LOCK));
                    }
                }
                REGION.store(REGION.load(Relaxed) - 1, SeqCst);
            }
            Ok(Some((job.bad.load(Relaxed), size, done)))
        }
        // Dla strażnika limitów: za ile ns jakiś wątek przekroczy koniec czasu żądania o `more`. Element, który nie
        // ma w sobie pętli `while` ani rekurencji, nie sprawdza czasu sam.
        pub(in super::super) fn overdue(more: u64, now: u64) -> u64 {
            (0..STARTED.load(Acquire)).fold(u64::MAX, |left, k| {
                // SAFETY: wątek k ma tam swój Own, który nigdy nie znika.
                let until = unsafe { (*((AREA.load(Relaxed) + k * STACK) as *const Own)).until.load(Relaxed) };
                left.min(until.saturating_add(more).saturating_sub(now))
            })
        }
    }

    // Dopisuje do `all` stany po kolejnych częściach pętli od i do n i oddaje numer obrotu, na którym skończył.
    // None: pętla kończy się błędem.
    #[inline]
    fn link<S: State>(
        i: usize,
        n: usize,
        size: usize,
        each: f64,
        all: &mut Vec<S>,
        origin: &(S, usize),
        again: bool,
        body: &impl Fn(usize, usize, S) -> Result<S, Ctl>,
    ) -> Option<usize> {
        let count = (n - i).div_ceil(size);
        let at = |k: usize| n.min(i + k * size);
        let time = 50_000_000 + (20.0 * each * size as f64) as u64;
        let st = &all[all.len() - 1];
        let room = worth(each * size as f64).min(COPIES / count) + SMALL_STATE;
        let parts = region_run(count, time, &|k| {
            let from = if k == 0 { st.fork(0) } else { origin.0.fork((at(k) - origin.1) as i64) };
            part(at(k), at(k + 1), from, room, body)
        })?;
        let ends = region_run(count - 1, time, &|k| meet(parts[k].as_ref()?.end.fork(0), &parts[k + 1].as_ref()?.marks, body).ok())?;
        let mut parts = parts.into_iter();
        all.push(parts.next()??.end);
        // Czy stan na końcu kawałka jest prawdziwy, a nie tylko policzony od stanu początkowego.
        let mut right = true;
        for (k, (p, end)) in parts.zip(ends).enumerate() {
            let last = all.last()?.fork(0);
            let (s, met) = match (end.filter(|_| right), &p) {
                (Some(x), _) => x,
                (None, Some(p)) => meet(last, &p.marks, body).ok()?,
                (None, None) => (body(at(k + 1), at(k + 2), last).ok()?, None),
            };
            all.push(s);
            let twice = !right && met.is_none();
            right = met.is_some();
            match (met, p) {
                (Some(j), Some(p)) => {
                    all.push(p.rest(j));
                    BAD.store(BAD.load(Relaxed).saturating_sub(1), Relaxed);
                }
                _ => {
                    BAD.fetch_add(1, Relaxed);
                    if again && twice && k + 8 < count {
                        return Some(at(k + 2));
                    }
                }
            }
        }
        Some(n)
    }

    // ---------- pamięć ----------
    //
    // Wyniki kawałków zwalnia potem wątek programu, więc wolne bloki zbierałyby się u niego, a wątki brałyby
    // ciągle nowe. Na czas pętli jego listy małych bloków są więc wspólne, oprócz kilkunastu ostatnio
    // zwolnionych. Te leżą często tuż obok danych, które w pętli czytają wszystkie wątki, a procesor przekazuje
    // pamięć po 128 bajtów: zapis w takim bloku ciągle zabierałby im te dane.
    type Lists = [AtomicPtr<u8>; SMALL_MAX / SMALL_STEP + 1];
    static STASH: Lists = [const { AtomicPtr::new(std::ptr::null_mut()) }; SMALL_MAX / SMALL_STEP + 1];
    static HELD: Lists = [const { AtomicPtr::new(std::ptr::null_mut()) }; SMALL_MAX / SMALL_STEP + 1];
    const HOLD: usize = 16;
    fn stash(give: bool) {
        // SAFETY: listy zmienia teraz tylko wątek programu.
        let free = unsafe { &(*main_pools()).free };
        for ((free, common), held) in free.iter().zip(&STASH).zip(&HELD) {
            if give {
                let first = free.replace(std::ptr::null_mut());
                held.store(first, Relaxed);
                // SAFETY: pierwsze słowo wolnego bloku to adres następnego.
                common.store(unsafe { cut_after(first, HOLD) }, Relaxed);
            } else {
                // To, co wątek programu sam zwolnił w pętli, trafia przed resztę.
                let (held, common) = (held.swap(std::ptr::null_mut(), Relaxed), common.swap(std::ptr::null_mut(), Relaxed));
                // SAFETY: jak wyżej.
                free.set(unsafe { linked(free.get(), linked(held, common)) });
            }
        }
    }
    // Serwer: oddaje wątkom bloki, które zwolnił wątek serwera, bo inaczej brałyby wciąż nową pamięć z systemu.
    #[cfg(sowa_back)]
    pub(super) fn lend() {
        // SAFETY: woła to tylko wątek serwera, a to jego listy. Pierwsze słowo wolnego bloku to adres następnego.
        let free = unsafe { &(*main_pools()).free };
        for (free, common) in free.iter().zip(&STASH) {
            let rest = unsafe { cut_after(free.get(), HOLD) };
            if rest.is_null() {
                continue;
            }
            unsafe {
                // Pusta lista już taka zostanie, bo pustą zmienia tylko wątek serwera. Końca swojej szuka on, zanim
                // zabierze wspólną. Jest to tanie, bo blok przechodzi tędy najwyżej raz po tym, jak serwer go zwolnił
                // albo wziął ze wspólnej, a bierze najwyżej 256 naraz.
                if !common.load(Relaxed).is_null() {
                    let last = last_of(rest);
                    *(last as *mut *mut u8) = take(common);
                }
                common.store(rest, Release);
            }
        }
    }
    // Lista a, a za nią lista b.
    unsafe fn linked(a: *mut u8, b: *mut u8) -> *mut u8 {
        if a.is_null() || b.is_null() {
            return if a.is_null() { b } else { a };
        }
        unsafe { *(last_of(a) as *mut *mut u8) = b };
        a
    }
    unsafe fn last_of(mut list: *mut u8) -> *mut u8 {
        unsafe {
            while !(*(list as *mut *mut u8)).is_null() {
                list = *(list as *mut *mut u8);
            }
        }
        list
    }
    // Zabiera wspólną listę. Dopóki wątek nie odda reszty, inne czekają: gdyby widziały pustą, brałyby nową pamięć
    // z systemu, a serwer działa długo i byłoby jej coraz więcej. Pustej listy nie zmienia, bo serwer może właśnie
    // wpisywać do niej swoje bloki.
    #[cfg(sowa_back)]
    unsafe fn take(common: &AtomicPtr<u8>) -> *mut u8 {
        let mut tries = 0;
        loop {
            let x = common.load(Relaxed);
            if x.is_null() || x != TAKEN && common.compare_exchange_weak(x, TAKEN, Acquire, Relaxed).is_ok() {
                return x;
            }
            tries += 1;
            if tries % 64 == 0 { std::thread::yield_now() } else { std::hint::spin_loop() }
        }
    }
    #[cfg(sowa_back)]
    const TAKEN: *mut u8 = std::ptr::without_provenance_mut(1);
    // Ucina listę po n blokach i oddaje resztę.
    unsafe fn cut_after(mut x: *mut u8, n: usize) -> *mut u8 {
        unsafe {
            for _ in 1..n {
                if x.is_null() {
                    return x;
                }
                x = *(x as *mut *mut u8);
            }
            if x.is_null() { x } else { std::mem::replace(&mut *(x as *mut *mut u8), std::ptr::null_mut()) }
        }
    }
    // Do 256 wolnych bloków ze wspólnej listy.
    #[cold]
    #[inline(never)]
    pub(super) unsafe fn from_stash(n: usize) -> *mut u8 {
        // Pusta lista to częsty przypadek. Sam odczyt nie zabiera jej innym wątkom, a zamiana tak.
        if STASH[n].load(Relaxed).is_null() {
            return std::ptr::null_mut();
        }
        unsafe {
            #[cfg(sowa_back)]
            {
                let x = take(&STASH[n]);
                if !x.is_null() {
                    STASH[n].store(cut_after(x, 256), Release);
                }
                x
            }
            #[cfg(not(sowa_back))]
            {
                let x = STASH[n].swap(std::ptr::null_mut(), AcqRel);
                let rest = cut_after(x, 256);
                if !rest.is_null() {
                    STASH[n].store(rest, Release);
                }
                x
            }
        }
    }
}


// ---------- wartości ----------

// Stały układ: numer wariantu w pierwszym bajcie, bo czyta go też kod z native/arm.rs. Warianty od Str
// trzymają pamięć (native/ir.rs: FIRST_HELD), wcześniejsze to same liczby.
#[derive(Clone)]
#[repr(u8)]
pub enum V {
    Unit,
    Int(i64),
    Dec(i128),
    // Zawsze skończona i nigdy −0: pilnuje tego float().
    Float(f64),
    Bool(bool),
    // Rok, miesiąc, dzień (i godzina, minuta, sekunda). Małe pola, żeby cała wartość miała 32 bajty.
    Date(i32, u8, u8),
    DT(i32, u8, u8, u8, u8, u8),
    Str(Str),
    Html(Str),
    List(Rc<Vec<V>>),
    Map(Rc<MapV>),
    Bytes(Rc<Vec<u8>>),
    Rec(Rc<Obj>),
    Var(Rc<Obj>),
    Cap(Rc<Cap>),
    Fn(Dc<dyn Fn(V) -> R>),
}

#[derive(Clone)]
pub struct Obj {
    pub n: &'static str,
    pub f: Vec<(&'static str, V)>,
}

impl Obj {
    fn get(&self, k: &str) -> Option<&V> {
        match self.f.iter().find(|(n, _)| std::ptr::eq(n.as_ptr(), k.as_ptr()) && n.len() == k.len()) {
            Some((_, v)) => Some(v),
            None => self.f.iter().find(|(n, _)| *n == k).map(|(_, v)| v),
        }
    }
}

pub fn s(x: &str) -> V {
    V::Str(Str::new(x))
}
pub fn list(v: Vec<V>) -> V {
    V::List(Rc::new(v))
}

// ---------- liczby ----------

const S: i128 = 100_000_000_000_000_000_000;
pub const MAX_SAFE: i64 = 9_007_199_254_740_991;

fn int(n: Option<i64>) -> R {
    match n {
        Some(n) if (-MAX_SAFE..=MAX_SAFE).contains(&n) => Ok(V::Int(n)),
        n => Err(int_err(n)),
    }
}
#[cold]
#[inline(never)]
fn int_err(n: Option<i64>) -> Ctl {
    Ctl::Type(match n {
        Some(n) => t!("number out of range for Int: {}", "liczba poza zakresem Int: {}", n),
        None => tr("number out of range for Int", "liczba poza zakresem Int").into(),
    })
}

pub fn dec(t: &str) -> R {
    let t = t.trim();
    let (neg, body) = match t.strip_prefix('-') {
        Some(b) => (true, b),
        None => (false, t),
    };
    let (ip, fp) = match body.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (body, None),
    };
    let digits = |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit());
    if !digits(ip) || fp.is_some_and(|f| !digits(f)) {
        return terr(t!("not an amount: {}", "to nie jest kwota: {}", js_quote(t)));
    }
    let mut frac: String = fp.unwrap_or("").chars().take(20).collect();
    while frac.len() < 20 {
        frac.push('0');
    }
    let i: i128 = match ip.parse::<i128>() {
        Ok(i) if i < i128::MAX / S => i,
        _ => return terr(t!("amount out of range: {}", "kwota poza zakresem: {}", t)),
    };
    let v = i * S + frac.parse::<i128>().unwrap();
    Ok(V::Dec(if neg { -v } else { v }))
}

pub fn dec_lit(t: &str) -> V {
    dec(t).unwrap_or(V::Unit)
}

// ---------- kod w Ruście ----------

// Argument dla biblioteki w Ruście (rustlib.rs): liczba albo początek i długość tekstu lub bajtów.
#[repr(C)]
pub struct RustArg {
    pub num: i64,
    pub ptr: *const u8,
    pub len: usize,
}
// Nakładka oddaje wynik przez to wywołanie: rodzaj, liczba i bajty, które trzeba od razu skopiować.
pub type RustPut = extern "C" fn(*mut std::ffi::c_void, u32, i64, *const u8, usize);
pub type RustFn = unsafe extern "C" fn(*const RustArg, *mut std::ffi::c_void, RustPut);

// Woła funkcję z biblioteki w Ruście. `errors` to warianty błędu z typu jej wyniku.
#[cold]
#[inline(never)]
pub fn rust_call(f: RustFn, name: &str, errors: &[&str], args: &[V]) -> R {
    extern "C" fn put(to: *mut std::ffi::c_void, kind: u32, num: i64, ptr: *const u8, len: usize) {
        // SAFETY: `to` to `got` poniżej, a nakładka podaje długość własnych danych, które żyją do końca wywołania.
        unsafe {
            let bytes = if len == 0 { vec![] } else { std::slice::from_raw_parts(ptr, len).to_vec() };
            *(to as *mut (u32, i64, Vec<u8>)) = (kind, num, bytes);
        }
    }
    let mut to = vec![];
    for x in args {
        let (num, data) = match x {
            V::Int(n) => (*n, &[][..]),
            V::Float(x) => (x.to_bits() as i64, &[][..]),
            V::Bool(b) => (*b as i64, &[][..]),
            V::Str(t) => (0, t.as_bytes()),
            V::Bytes(b) => (0, &b[..]),
            _ => return terr(t!("{}: {} cannot be passed to Rust", "{}: {} nie da się przekazać do Rusta", name, show(x))),
        };
        to.push(RustArg { num, ptr: data.as_ptr(), len: data.len() });
    }
    let mut got = (6u32, 0i64, vec![]);
    // SAFETY: nakładka czyta tyle argumentów, ile funkcja ma parametrów, a ich typy sprawdziła już funkcja w Sowie.
    unsafe { f(to.as_ptr(), &raw mut got as *mut std::ffi::c_void, put) };
    let (kind, num, bytes) = got;
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap_or_default();
    match kind {
        0 => int(Some(num)),
        1 => float(f64::from_bits(num as u64)),
        2 => Ok(V::Bool(num != 0)),
        3 => Ok(s(&text(bytes))),
        4 => Ok(V::Bytes(Rc::new(bytes))),
        5 => {
            let got = text(bytes);
            match errors.iter().find(|e| e.rsplit('.').next() == Some(&got)) {
                Some(e) => Ok(vsing(e)),
                None => terr(t!("{}: the Rust code returned the error {}, and the result type does not have it", "{}: kod w Ruście zwrócił błąd {}, a typ wyniku go nie ma", name, got)),
            }
        }
        _ => terr(t!("{}: panic in Rust: {}", "{}: panika w Ruście: {}", name, text(bytes))),
    }
}

// ---------- Float ----------

// Wynik działania na Float: NaN i nieskończoność nie są wartościami Sowy, a −0 to 0.
pub fn float(x: f64) -> R {
    if x.is_finite() { Ok(V::Float(x + 0.0)) } else { terr(tr("number out of range", "liczba poza zakresem")) }
}
pub fn float_lit(t: &str) -> V {
    t.parse::<f64>().ok().and_then(|x| float(x).ok()).unwrap_or(V::Unit)
}
// Najkrótszy zapis dziesiętny, który daje tę samą liczbę, bez wykładnika.
pub fn float_text(x: f64) -> String {
    format!("{}", x + 0.0)
}
// Zaokrągla zapis dziesiętny, a nie samą liczbę: round(1.005, 2) to 1.01, choć 1.005 w f64 leży
// tuż pod połówką. Połówki od zera, jak dla Money.
fn round_text(t: &str, places: usize) -> String {
    let (neg, t) = match t.strip_prefix('-') {
        Some(r) => ("-", r),
        None => ("", t),
    };
    let (a, b) = t.split_once('.').unwrap_or((t, ""));
    if b.len() <= places {
        return format!("{}{}", neg, t);
    }
    let mut d = [a.as_bytes(), &b.as_bytes()[..places]].concat();
    if b.as_bytes()[places] >= b'5' {
        match d.iter().rposition(|c| *c != b'9') {
            Some(i) => {
                d[i] += 1;
                d[i + 1..].fill(b'0');
            }
            None => {
                d.fill(b'0');
                d.insert(0, b'1');
            }
        }
    }
    let s = String::from_utf8(d).unwrap_or_default();
    let (a, b) = s.split_at(s.len() - places);
    if b.is_empty() { format!("{}{}", neg, a) } else { format!("{}{}.{}", neg, a, b) }
}
pub fn fround(x: f64, places: i64) -> R {
    float(round_text(&float_text(x), places.clamp(0, 400) as usize).parse().unwrap_or(f64::NAN))
}
// Obie strony działania, w którym choć jedna jest Float. None, gdy druga nie jest liczbą.
fn floats(a: &V, b: &V) -> Result<Option<(f64, f64)>, Ctl> {
    match (a, b) {
        (V::Float(x), V::Float(y)) => Ok(Some((*x, *y))),
        (V::Float(x), V::Int(y)) => Ok(Some((*x, *y as f64))),
        (V::Int(x), V::Float(y)) => Ok(Some((*x as f64, *y))),
        (V::Float(_), V::Dec(_)) | (V::Dec(_), V::Float(_)) => {
            terr(t!("Money and Float do not mix: {} and {} (convert one with to_float or to_money)",
                "Money i Float się nie mieszają: {} i {} (zamień jedno przez to_float albo to_money)", show(a), show(b)))
        }
        _ => Ok(None),
    }
}

fn isnum(x: &V) -> bool {
    matches!(x, V::Int(_) | V::Dec(_))
}
fn dm(x: &V) -> Result<i128, Ctl> {
    match x {
        V::Dec(m) => Ok(*m),
        V::Int(n) => Ok(*n as i128 * S),
        _ => terr(t!("expected a number, found {}", "oczekiwano liczby, jest {}", show(x))),
    }
}

fn mul128(a: u128, b: u128) -> (u128, u128) {
    const M: u128 = u64::MAX as u128;
    let (a0, a1, b0, b1) = (a & M, a >> 64, b & M, b >> 64);
    let (p00, p01, p10, p11) = (a0 * b0, a0 * b1, a1 * b0, a1 * b1);
    let mid = (p00 >> 64) + (p01 & M) + (p10 & M);
    let lo = (p00 & M) | ((mid & M) << 64);
    let hi = p11 + (p01 >> 64) + (p10 >> 64) + (mid >> 64);
    (hi, lo)
}

fn div256(hi: u128, lo: u128, d: u128) -> Option<u128> {
    if hi >= d {
        return None;
    }
    let (mut rem, mut q) = (hi, 0u128);
    for i in (0..128).rev() {
        let carry = rem >> 127;
        rem = (rem << 1) | ((lo >> i) & 1);
        if carry == 1 || rem >= d {
            rem = rem.wrapping_sub(d);
            q |= 1 << i;
        }
    }
    Some(q)
}

// a * b / c z obcięciem do zera, jak dzielenie bigintów w JS.
fn mul_div(a: i128, b: i128, c: i128) -> Result<i128, Ctl> {
    let neg = (a < 0) ^ (b < 0) ^ (c < 0);
    let (hi, lo) = mul128(a.unsigned_abs(), b.unsigned_abs());
    match div256(hi, lo, c.unsigned_abs()) {
        Some(q) if q <= i128::MAX as u128 => Ok(if neg { -(q as i128) } else { q as i128 }),
        _ => terr(tr("amount out of range", "kwota poza zakresem")),
    }
}

fn dec_mul(a: i128, b: i128) -> Result<i128, Ctl> {
    if b % S == 0 {
        if let Some(r) = a.checked_mul(b / S) {
            return Ok(r);
        }
    }
    if a % S == 0 {
        if let Some(r) = b.checked_mul(a / S) {
            return Ok(r);
        }
    }
    mul_div(a, b, S)
}

fn round_dec(m: i128, places: i64) -> i128 {
    let unit = 10i128.pow((20 - places.clamp(0, 20)) as u32);
    let a = m.abs();
    let mut q = a / unit;
    if (a % unit) * 2 >= unit {
        q += 1;
    }
    let r = q * unit;
    if m < 0 { -r } else { r }
}

pub(crate) fn dec_text(m: i128, min: usize, max: Option<i64>) -> String {
    let x = match max {
        Some(p) => round_dec(m, p),
        None => m,
    };
    let a = x.unsigned_abs();
    let ip = a / S as u128;
    let mut fp = format!("{:020}", a % S as u128);
    if let Some(p) = max {
        fp.truncate(p as usize);
    }
    while fp.ends_with('0') {
        fp.pop();
    }
    while fp.len() < min {
        fp.push('0');
    }
    let s = if fp.is_empty() { ip.to_string() } else { format!("{}.{}", ip, fp) };
    if x < 0 && s.bytes().any(|b| (b'1'..=b'9').contains(&b)) {
        format!("-{}", s)
    } else {
        s
    }
}

pub fn add(a: V, b: V) -> R {
    // Lista, której nikt inny nie trzyma, rośnie w miejscu. Bez tego pętla
    // `lista = lista + nowe` kopiowałaby ją przy każdym obrocie.
    let (a, b) = match (a, b) {
        (V::List(mut x), V::List(y)) => {
            match Rc::get_mut(&mut x) {
                Some(o) => o.extend(y.iter().cloned()),
                None => {
                    let mut o = Vec::with_capacity(x.len() + y.len());
                    o.extend(x.iter().cloned());
                    o.extend(y.iter().cloned());
                    x = Rc::new(o);
                }
            }
            return Ok(V::List(x));
        }
        (V::Bytes(x), V::Bytes(y)) => return Ok(V::Bytes(lcat(x, y))),
        other => other,
    };
    match (&a, &b) {
        (V::Str(x), V::Str(y)) => {
            Ok(V::Str(sadd(x.clone(), &[y])))
        }
        (V::Int(x), V::Int(y)) => int(x.checked_add(*y)),
        (V::Float(_), _) | (_, V::Float(_)) => match floats(&a, &b)? {
            Some((x, y)) => float(x + y),
            None => terr(t!("cannot add {} and {}", "nie da się dodać {} i {}", show(&a), show(&b))),
        },
        _ if isnum(&a) && isnum(&b) => match dm(&a)?.checked_add(dm(&b)?) {
            Some(m) => Ok(V::Dec(m)),
            None => terr(tr("amount out of range", "kwota poza zakresem")),
        },
        _ => terr(t!("cannot add {} and {}", "nie da się dodać {} i {}", show(&a), show(&b))),
    }
}
// `xs + [x]` na liście dynamicznej, bez listy pośredniej.
pub fn vpush(a: V, x: V) -> R {
    match a {
        V::List(xs) => Ok(V::List(lpush(xs, x))),
        a => add(a, list(vec![x])),
    }
}
pub fn sub(a: V, b: V) -> R {
    match (&a, &b) {
        (V::Int(x), V::Int(y)) => int(x.checked_sub(*y)),
        (V::Float(_), _) | (_, V::Float(_)) => match floats(&a, &b)? {
            Some((x, y)) => float(x - y),
            None => terr(t!("cannot subtract {} from {}", "nie da się odjąć {} od {}", show(&b), show(&a))),
        },
        _ if isnum(&a) && isnum(&b) => match dm(&a)?.checked_sub(dm(&b)?) {
            Some(m) => Ok(V::Dec(m)),
            None => terr(tr("amount out of range", "kwota poza zakresem")),
        },
        _ => terr(t!("cannot subtract {} from {}", "nie da się odjąć {} od {}", show(&b), show(&a))),
    }
}
pub fn mul(a: V, b: V) -> R {
    match (&a, &b) {
        (V::Int(x), V::Int(y)) => int(x.checked_mul(*y)),
        (V::Float(_), _) | (_, V::Float(_)) => match floats(&a, &b)? {
            Some((x, y)) => float(x * y),
            None => terr(t!("cannot multiply {} and {}", "nie da się pomnożyć {} i {}", show(&a), show(&b))),
        },
        _ if isnum(&a) && isnum(&b) => Ok(V::Dec(dec_mul(dm(&a)?, dm(&b)?)?)),
        _ => terr(t!("cannot multiply {} and {}", "nie da się pomnożyć {} i {}", show(&a), show(&b))),
    }
}
pub fn div(a: V, b: V) -> R {
    match (&a, &b) {
        (V::Int(_), V::Int(0)) => terr(tr("division by zero", "dzielenie przez zero")),
        (V::Int(x), V::Int(y)) => Ok(V::Int(x / y)),
        (V::Float(_), _) | (_, V::Float(_)) => match floats(&a, &b)? {
            Some((_, y)) if y == 0.0 => terr(tr("division by zero", "dzielenie przez zero")),
            Some((x, y)) => float(x / y),
            None => terr(t!("cannot divide {} by {}", "nie da się podzielić {} przez {}", show(&a), show(&b))),
        },
        _ if isnum(&a) && isnum(&b) => {
            let d = dm(&b)?;
            if d == 0 {
                return terr(tr("division by zero", "dzielenie przez zero"));
            }
            Ok(V::Dec(mul_div(dm(&a)?, S, d)?))
        }
        _ => terr(t!("cannot divide {} by {}", "nie da się podzielić {} przez {}", show(&a), show(&b))),
    }
}
pub fn rem(a: V, b: V) -> R {
    match (&a, &b) {
        (V::Int(x), V::Int(y)) if *y != 0 => Ok(V::Int(x % y)),
        _ => terr(t!("remainder works only on Int: {} % {}", "reszta z dzielenia tylko dla Int: {} % {}", show(&a), show(&b))),
    }
}
pub fn neg(a: V) -> R {
    match a {
        V::Int(n) => Ok(V::Int(-n)),
        V::Dec(m) => Ok(V::Dec(-m)),
        V::Float(x) => float(-x),
        _ => terr(t!("cannot negate {}", "nie da się zanegować {}", show(&a))),
    }
}

// ---------- daty ----------

fn mkdate(y: i64, m: i64, d: i64) -> V {
    V::Date(y as i32, m as u8, d as u8)
}
fn mkdt(y: i64, mo: i64, d: i64, h: i64, mi: i64, s: i64) -> V {
    V::DT(y as i32, mo as u8, d as u8, h as u8, mi as u8, s as u8)
}
fn valid_date(y: i64, m: i64, d: i64) -> bool {
    if !(1..=12).contains(&m) || d < 1 {
        return false;
    }
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    d <= days[(m - 1) as usize]
}
fn num_at(s: &[u8], i: usize, n: usize) -> Option<i64> {
    let p = s.get(i..i + n)?;
    if !p.iter().all(|b| b.is_ascii_digit()) {
        return None;
    }
    std::str::from_utf8(p).ok()?.parse().ok()
}
fn parse_date(t: &str) -> R {
    let b = t.as_bytes();
    let ok = b.len() == 10 && b[4] == b'-' && b[7] == b'-';
    if let (true, Some(y), Some(m), Some(d)) = (ok, num_at(b, 0, 4), num_at(b, 5, 2), num_at(b, 8, 2)) {
        if valid_date(y, m, d) {
            return Ok(mkdate(y, m, d));
        }
    }
    terr(t!("not a date: {}", "to nie jest data: {}", js_quote(t)))
}
fn parse_dt(t: &str) -> R {
    let b = t.as_bytes();
    let bad = || terr(t!("not a date with time: {}", "to nie jest data z godziną: {}", js_quote(t)));
    if !(b.len() == 16 || b.len() == 19) || b[4] != b'-' || b[7] != b'-' || !(b[10] == b'T' || b[10] == b' ') || b[13] != b':' {
        return bad();
    }
    let sec = if b.len() == 19 {
        if b[16] != b':' {
            return bad();
        }
        num_at(b, 17, 2)
    } else {
        Some(0)
    };
    match (num_at(b, 0, 4), num_at(b, 5, 2), num_at(b, 8, 2), num_at(b, 11, 2), num_at(b, 14, 2), sec) {
        (Some(y), Some(mo), Some(d), Some(h), Some(mi), Some(s)) if valid_date(y, mo, d) && h <= 23 && mi <= 59 && s <= 59 => {
            Ok(mkdt(y, mo, d, h, mi, s))
        }
        _ => bad(),
    }
}
fn date_text(y: i64, m: i64, d: i64) -> String {
    format!("{:04}-{:02}-{:02}", y, m, d)
}
fn dt_text(y: i64, mo: i64, d: i64, h: i64, mi: i64, s: i64, sep: char) -> String {
    format!("{:04}-{:02}-{:02}{}{:02}:{:02}:{:02}", y, mo, d, sep, h, mi, s)
}

// ---------- Html ----------

pub fn esc_into(out: &mut String, s: &str) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
}
pub fn html_part(out: &mut String, x: &V) -> Result<(), Ctl> {
    match x {
        V::Html(h) => out.push_str(h),
        V::List(xs) => {
            for x in xs.iter() {
                html_part(out, x)?;
            }
        }
        x => esc_into(out, &disp(x)),
    }
    Ok(())
}
// Wartość w atrybucie w cudzysłowie. Html też nie może go zamknąć.
pub fn html_attr(out: &mut String, x: &V) -> Result<(), Ctl> {
    match x {
        V::Html(h) => {
            for c in h.chars() {
                match c {
                    '&' => out.push('&'),
                    c => esc_into(out, c.encode_utf8(&mut [0; 4])),
                }
            }
        }
        V::List(xs) => {
            for x in xs.iter() {
                html_attr(out, x)?;
            }
        }
        x => esc_into(out, &disp(x)),
    }
    Ok(())
}
// Początek adresu w href, src i podobnych: javascript:... uruchomiłby kod, więc zamiast takiego adresu stoi
// adres, który donikąd nie prowadzi.
pub fn html_url(out: &mut String, x: &V) -> Result<(), Ctl> {
    if let V::List(xs) = x {
        for x in xs.iter() {
            html_url(out, x)?;
        }
        return Ok(());
    }
    if safe_url(&disp(x)) {
        return html_attr(out, x);
    }
    out.push_str("about:invalid");
    Ok(())
}
// Schemat kończy się na `:`, które stoi przed `/`, `?` i `#`. Białe znaki w nim przeglądarka pomija.
fn safe_url(s: &str) -> bool {
    let Some(end) = s.find(['/', '?', '#', ':']).filter(|&i| s.as_bytes()[i] == b':') else { return true };
    let scheme = || s[..end].chars().filter(|&c| c > ' ').map(|c| c.to_ascii_lowercase());
    ["http", "https", "mailto", "tel"].iter().any(|ok| scheme().eq(ok.chars()))
}
// Całe atrybuty w tagu, np. html" checked". Adresy i kod stoją wprost w tagu, bo tam widać, gdzie jest wartość.
pub fn html_tag(out: &mut String, x: &V) -> Result<(), Ctl> {
    match x {
        V::Html(h) => {
            if let Some(why) = wrong_attrs(h) {
                return terr(t!("cannot put {} in an html\"...\" tag: {}", "w tagu html\"...\" nie można wstawić {}: {}", show(x), why));
            }
            let white = |c: Option<char>| c.is_none_or(|c| c.is_ascii_whitespace());
            if !white(h.chars().next()) && !white(out.chars().next_back()) {
                out.push(' ');
            }
            out.push_str(h);
            Ok(())
        }
        V::List(xs) => {
            for x in xs.iter() {
                html_tag(out, x)?;
            }
            Ok(())
        }
        x => terr(t!("only Html with attributes can go in an html\"...\" tag, e.g. html\" checked\", not {}",
            "w tagu html\"...\" można wstawić tylko Html z atrybutami, np. html\" checked\", a jest {}", show(x))),
    }
}
fn wrong_attrs(h: &str) -> Option<String> {
    let mut s = h.trim_ascii_start();
    while !s.is_empty() {
        let end = s.find(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_').unwrap_or(s.len());
        let (name, mut rest) = s.split_at(end);
        let low = name.to_ascii_lowercase();
        if low.starts_with("on") || low.starts_with("hx-on") || ["href", "src", "action", "formaction", "data", "srcdoc"].contains(&low.as_str()) {
            return Some(t!("attribute {} must be written directly in the tag", "atrybut {} musi stać wprost w tagu", name));
        }
        if let Some(v) = rest.strip_prefix('=') {
            let q = v.chars().next().filter(|q| ['"', '\''].contains(q));
            let inside = q.and_then(|q| v[1..].split_once(q)).filter(|(t, _)| !t.contains(['<', '>']));
            let Some((_, after)) = inside else {
                return Some(t!("the value of attribute {} must be in quotes", "wartość atrybutu {} musi stać w cudzysłowie", name));
            };
            rest = after;
        }
        s = rest.trim_ascii_start();
        if name.is_empty() || (!s.is_empty() && s.len() == rest.len()) {
            return Some(tr("these are not attributes", "to nie są atrybuty").into());
        }
    }
    None
}

// ---------- wyświetlanie ----------

fn js_quote(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    quote_into(&mut o, s);
    o
}
// Tekst w cudzysłowie, jak w JSON-ie. Odcinki między znakami, które trzeba zamienić, kopiuje w całości.
fn quote_into(o: &mut String, s: &str) {
    o.push('"');
    let mut rest = s;
    loop {
        let n = plain(rest.as_bytes());
        o.push_str(&rest[..n]);
        let Some(&b) = rest.as_bytes().get(n) else { break };
        rest = &rest[n + 1..];
        match b {
            b'"' => o.push_str("\\\""),
            b'\\' => o.push_str("\\\\"),
            b'\n' => o.push_str("\\n"),
            b'\r' => o.push_str("\\r"),
            b'\t' => o.push_str("\\t"),
            8 => o.push_str("\\b"),
            12 => o.push_str("\\f"),
            b => {
                let _ = write!(o, "\\u{:04x}", b);
            }
        }
    }
    o.push('"');
}
// Ile bajtów na początku znaczy w JSON-ie to samo co poza nim: aż do cudzysłowu, ukośnika \ albo znaku
// sterującego. Sprawdza po 8 bajtów naraz.
fn plain(b: &[u8]) -> usize {
    const ONES: u64 = 0x0101_0101_0101_0101;
    let mut i = 0;
    while let Some(w) = b.get(i..i + 8) {
        let w = u64::from_le_bytes([w[0], w[1], w[2], w[3], w[4], w[5], w[6], w[7]]);
        let (quote, slash) = (w ^ (ONES * b'"' as u64), w ^ (ONES * b'\\' as u64));
        // Odejmowanie zapala najwyższy bit bajtu mniejszego od odjemnika. Pierwszy zapalony jest zawsze prawdziwy.
        let hit = (w.wrapping_sub(ONES * 0x20) | quote.wrapping_sub(ONES) | slash.wrapping_sub(ONES)) & !w & (ONES << 7);
        if hit != 0 {
            return i + hit.trailing_zeros() as usize / 8;
        }
        i += 8;
    }
    i + b[i..].iter().position(|&c| c < 0x20 || c == b'"' || c == b'\\').unwrap_or(b.len() - i)
}

// Nazwa typu, wariantu albo funkcji bez nazwy biblioteki: `Pln` dla `slownie.Pln`.
pub fn own_name(n: &str) -> &str {
    n.rsplit_once('.').map_or(n, |(_, x)| x)
}

// to_string: tekst dla człowieka. Nazwy są tu i w JSON-ie bez nazwy biblioteki, żeby kod biblioteki dawał
// w aplikacji to samo co we własnych testach.
pub fn disp(x: &V) -> String {
    match x {
        V::Str(s) => s.to_string(),
        V::Int(n) => n.to_string(),
        V::Bool(b) => b.to_string(),
        V::Dec(m) => dec_text(*m, 2, Some(2)),
        V::Float(x) => float_text(*x),
        V::Date(y, m, d) => date_text(*y as i64, *m as i64, *d as i64),
        V::DT(y, mo, d, h, mi, s) => dt_text(*y as i64, *mo as i64, *d as i64, *h as i64, *mi as i64, *s as i64, ' '),
        V::Html(h) => h.to_string(),
        x => text(x, own_name),
    }
}

// Zapis wartości w komunikatach testów: jak w kodzie Sowy.
pub fn show(x: &V) -> String {
    text(x, |n| n)
}

fn text(x: &V, name: fn(&str) -> &str) -> String {
    let show = |x: &V| text(x, name);
    match x {
        V::Unit => tr("(no value)", "(brak wartości)").into(),
        V::Str(s) => js_quote(s),
        V::Int(n) => n.to_string(),
        V::Bool(b) => b.to_string(),
        V::Dec(m) => dec_text(*m, 2, None),
        V::Float(x) => float_text(*x),
        V::Date(y, m, d) => date_text(*y as i64, *m as i64, *d as i64),
        V::DT(y, mo, d, h, mi, s) => dt_text(*y as i64, *mo as i64, *d as i64, *h as i64, *mi as i64, *s as i64, 'T'),
        V::Html(h) => format!("html{}", js_quote(h)),
        V::List(xs) => format!("[{}]", xs.iter().map(show).collect::<Vec<_>>().join(", ")),
        V::Map(m) => format!("Map({})", m.iter().map(|(k, v)| format!("{}: {}", show(k), show(v))).collect::<Vec<_>>().join(", ")),
        V::Bytes(b) => format!("Bytes({})", hex(b)),
        V::Fn(_) => tr("(function)", "(funkcja)").into(),
        V::Cap(c) => format!("({})", c.name()),
        V::Rec(o) | V::Var(o) => {
            if o.f.is_empty() {
                name(o.n).to_string()
            } else {
                let fs: Vec<String> = o.f.iter().map(|(k, v)| format!("{}: {}", k, show(v))).collect();
                format!("{}({})", name(o.n), fs.join(", "))
            }
        }
    }
}

// ---------- porównania ----------

pub fn eq(a: &V, b: &V) -> bool {
    match (a, b) {
        (V::Unit, V::Unit) => true,
        (V::Int(x), V::Int(y)) => x == y,
        (V::Str(x), V::Str(y)) => x == y,
        (V::Bool(x), V::Bool(y)) => x == y,
        (V::Float(x), V::Float(y)) => x == y,
        (V::Float(x), V::Int(y)) | (V::Int(y), V::Float(x)) => *x == *y as f64,
        _ if isnum(a) && isnum(b) => dm(a).ok() == dm(b).ok(),
        (V::Map(x), V::Map(y)) => Rc::ptr_eq(x, y) || (x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| eq(v, w)))),
        (V::Bytes(x), V::Bytes(y)) => x == y,
        (V::Date(..), V::Date(..)) | (V::DT(..), V::DT(..)) => date_key(a) == date_key(b),
        (V::Html(x), V::Html(y)) => x == y,
        (V::List(x), V::List(y)) => x.len() == y.len() && x.iter().zip(y.iter()).all(|(p, q)| eq(p, q)),
        (V::Rec(x), V::Rec(y)) | (V::Var(x), V::Var(y)) => {
            Rc::ptr_eq(x, y) || (x.n == y.n && x.f.len() == y.f.len() && x.f.iter().all(|(k, v)| y.get(k).is_some_and(|w| eq(v, w))))
        }
        (V::Cap(x), V::Cap(y)) => Rc::ptr_eq(x, y),
        (V::Fn(x), V::Fn(y)) => Dc::ptr_eq(x, y),
        _ => false,
    }
}

// Typy rekordów, które program podaje w `headers:` (check::header_types). Parametry w opisie błędu pokazuje tylko
// `sowa run`, więc tylko on je tu wpisuje. Działa od początku programu, także przed pierwszym zapytaniem.
static SENT_HEADERS: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
pub fn sent_headers(types: Vec<&'static str>) {
    let _ = SENT_HEADERS.set(types);
}

// Czego jeszcze nie pokazuje: nagłówki i ciasteczka żądania, bo bywają w nich klucze i hasła.
#[derive(Default)]
pub(crate) struct Hidden {
    // Typy pól `headers` i `cookies` z Request.
    types: Vec<&'static str>,
    // Wartości z tych pól, od najdłuższej. Program podaje je dalej, np. klucz sesji do funkcji, która szuka użytkownika.
    texts: Vec<String>,
}
impl Hidden {
    // Krótszy tekst, np. „pl”, bywa przypadkiem w środku innego, więc liczy się tylko jako cała wartość.
    const LONG: usize = 8;

    // Wartość z żądania albo jej część, np. klucz po „Bearer ”.
    fn is(&self, s: &str) -> bool {
        self.texts.iter().any(|t| t == s || s.len() >= Self::LONG && t.contains(s))
    }
    // Tekst, w którym wartość z żądania może być tylko kawałkiem.
    fn cut(&self, s: &str) -> String {
        self.texts.iter().fold(s.into(), |s, t| {
            let quoted = js_quote(t);
            if t.len() < Self::LONG { s.replace(&quoted, "…") } else { s.replace(t, "…").replace(&quoted[1..quoted.len() - 1], "…") }
        })
    }
}

// Wartość parametru przy błędzie: jak show, ale krótko, bo lista może mieć miliony elementów. `end` to długość
// `out`, po której zamiast reszty jest `…`.
fn brief(out: &mut String, end: usize, x: &V, hide: &Hidden) {
    fn each<X>(out: &mut String, end: usize, xs: impl Iterator<Item = X>, one: impl Fn(&mut String, X)) {
        for (i, x) in xs.enumerate() {
            out.push_str(if i > 0 { ", " } else { "" });
            if out.len() >= end {
                out.push('…');
                return;
            }
            one(out, x);
        }
    }
    let left = end.saturating_sub(out.len()).max(20);
    let quote = |s: &str| {
        if hide.is(s) {
            return "…".into();
        }
        let s = &*hide.cut(s);
        let n = (0..=left.min(s.len())).rev().find(|i| s.is_char_boundary(*i)).unwrap_or(0);
        format!("{}{}", js_quote(&s[..n]), if n < s.len() { "…" } else { "" })
    };
    match x {
        // Ostatni odczyt zabiera wartość ze zmiennej.
        V::Unit => out.push_str(tr("(value already used up)", "(wartość już zużyta)")),
        V::Str(s) => out.push_str(&quote(s)),
        V::Html(h) => {
            out.push_str("html");
            out.push_str(&quote(h));
        }
        V::Bytes(b) if std::str::from_utf8(b).is_ok_and(|t| hide.is(t) || hide.cut(t) != t) => out.push_str("Bytes(…)"),
        V::Bytes(b) => {
            let n = b.len().min(left / 2);
            let _ = write!(out, "Bytes({}{})", hex(&b[..n]), if n < b.len() { "…" } else { "" });
        }
        V::List(xs) => {
            out.push('[');
            each(out, end, xs.iter(), |out, x| brief(out, end, x, hide));
            out.push(']');
        }
        V::Map(m) => {
            out.push_str("Map(");
            each(out, end, m.iter(), |out, (k, v)| {
                brief(out, end, k, hide);
                out.push_str(": ");
                brief(out, end, v, hide);
            });
            out.push(')');
        }
        V::Rec(o) if hide.types.contains(&o.n) || SENT_HEADERS.get().is_some_and(|ts| ts.contains(&o.n)) => {
            out.push_str(o.n);
            out.push_str("(…)");
        }
        V::Rec(o) | V::Var(o) if !o.f.is_empty() => {
            out.push_str(o.n);
            out.push('(');
            each(out, end, o.f.iter(), |out, (k, v)| {
                out.push_str(k);
                out.push_str(": ");
                // Log serwera też tego nie pokazuje: w adresie po `?` bywają hasła i kody.
                if o.n == "Request" && *k == "query" { out.push('…') } else { brief(out, end, v, hide) }
            });
            out.push(')');
        }
        x => {
            let t = show(x);
            out.push_str(if hide.is(&t) { "…" } else { &t });
        }
    }
}

fn date_key(x: &V) -> i64 {
    match x {
        V::Date(y, m, d) => *y as i64 * 10000 + *m as i64 * 100 + *d as i64,
        V::DT(y, mo, d, h, mi, s) => [mo, d, h, mi, s].iter().fold(*y as i64, |a, x| a * 100 + **x as i64),
        _ => 0,
    }
}

pub fn cmp(a: &V, b: &V) -> Result<i32, Ctl> {
    let o = |c: std::cmp::Ordering| c as i32;
    match (a, b) {
        (V::Int(x), V::Int(y)) => Ok(o(x.cmp(y))),
        (V::Float(_), _) | (_, V::Float(_)) => match floats(a, b)? {
            Some((x, y)) => Ok(o(x.total_cmp(&y))),
            None => terr(t!("cannot compare {} and {}", "nie da się porównać {} i {}", show(a), show(b))),
        },
        _ if isnum(a) && isnum(b) => Ok(o(dm(a)?.cmp(&dm(b)?))),
        (V::Str(x), V::Str(y)) => Ok(o(x.cmp(y))),
        (V::Date(..), V::Date(..)) | (V::DT(..), V::DT(..)) => Ok(o(date_key(a).cmp(&date_key(b)))),
        _ => terr(t!("cannot compare {} and {}", "nie da się porównać {} i {}", show(a), show(b))),
    }
}

#[inline]
pub fn bool_(x: V) -> Result<bool, Ctl> {
    match x {
        V::Bool(b) => Ok(b),
        x => terr(t!("expected Bool, found {}", "oczekiwano Bool, jest {}", show(&x))),
    }
}
pub fn iter_(x: V) -> Result<Rc<Vec<V>>, Ctl> {
    match x {
        V::List(l) => Ok(l),
        x @ V::Map(_) => terr(t!("for works on a list, not on {} (use keys(...) or values(...))", "for działa na liście, a dostał {} (przejdź po keys(...) albo values(...))", show(&x))),
        x => terr(t!("for works on a list, not on {}", "for działa na liście, a dostał {}", show(&x))),
    }
}

// ---------- typy w runtime ----------

#[derive(Clone, Copy, PartialEq)]
pub enum P {
    Int,
    Money,
    Float,
    String,
    Bool,
    Html,
    Date,
    DateTime,
    Bytes,
}

#[derive(Default, Clone)]
pub struct Hints {
    pub min: Option<f64>,
    pub min_ex: bool,
    pub max: Option<f64>,
    pub max_ex: bool,
    pub len: Option<i64>,
    pub minlen: Option<i64>,
    pub maxlen: Option<i64>,
    pub re: Option<&'static str>,
    pub prefix: Option<&'static str>,
    pub digits: bool,
    pub email: bool,
    // Tylko w testach.
    pub links: Option<Rc<Vec<Link>>>,
}
impl Hints {
    // Obie podpowiedzi naraz: z dwóch granic zostaje ostrzejsza.
    fn narrow(&mut self, o: &Hints) {
        self.at_least(o.min, o.min_ex);
        self.at_most(o.max, o.max_ex);
        self.len = self.len.or(o.len);
        self.minlen = self.minlen.max(o.minlen);
        self.maxlen = self.maxlen.into_iter().chain(o.maxlen).min();
        self.re = self.re.or(o.re);
        self.prefix = self.prefix.or(o.prefix);
        self.digits |= o.digits;
        self.email |= o.email;
    }
    fn at_least(&mut self, n: Option<f64>, ex: bool) {
        let Some(n) = n else { return };
        if self.min.is_none_or(|m| n > m || n == m && ex) {
            (self.min, self.min_ex) = (Some(n), ex);
        }
    }
    fn at_most(&mut self, n: Option<f64>, ex: bool) {
        let Some(n) = n else { return };
        if self.max.is_none_or(|m| n < m || n == m && ex) {
            (self.max, self.max_ex) = (Some(n), ex);
        }
    }
}

// Część warunku, która wiąże wartość z inną, np. `len(value.values) == value.rows * value.cols`: po lewej pole
// wartości albo jego długość, po prawej dowolne działanie. Losowe dane korzystają z niego zamiast zgadywać.
pub struct Link {
    pub path: &'static [&'static str],
    pub len: bool,
    pub op: &'static str,
    // Czy prawa strona czyta sprawdzaną wartość. Gdy nie, można ją policzyć przed losowaniem.
    pub own: bool,
    pub to: Dc<dyn Fn(V) -> R>,
}

pub type Fields = Vec<(&'static str, T)>;

pub enum Ty {
    Any,
    Prim(P),
    List(T),
    Map(T, T),
    Cap(&'static str),
    // Nazwa i znaleziony dla niej typ (zob. known).
    Ref(&'static str, OnceCell<T>),
    Var(&'static str),
    Union(Vec<T>),
    Refine(T, Dc<dyn Fn(V) -> R>, &'static str, Hints),
    Rec(&'static str, Fields),
    Named(&'static str, T),
}
pub type T = Rc<Ty>;

pub fn tp(p: P) -> T {
    Rc::new(Ty::Prim(p))
}
pub fn tany() -> T {
    Rc::new(Ty::Any)
}
pub fn tlist(e: T) -> T {
    Rc::new(Ty::List(e))
}
pub fn tmap(k: T, v: T) -> T {
    Rc::new(Ty::Map(k, v))
}
pub fn tcap(n: &'static str) -> T {
    Rc::new(Ty::Cap(n))
}
pub fn tref(n: &'static str) -> T {
    Rc::new(Ty::Ref(n, OnceCell::new()))
}
pub fn tvar(n: &'static str) -> T {
    Rc::new(Ty::Var(n))
}
pub fn tunion(a: Vec<T>) -> T {
    Rc::new(Ty::Union(a))
}
pub fn trefine(b: T, c: Dc<dyn Fn(V) -> R>, src: &'static str, h: Hints) -> T {
    Rc::new(Ty::Refine(b, c, src, h))
}

// Tablica nazw typów, wariantów i wzorców: adresowanie otwarte ze skrótem FNV-1a. Klucze pochodzą tylko
// z kodu programu, więc odporność `HashMap` na złośliwe klucze jest tu niepotrzebna.
pub struct Names<'a, X>(Vec<Option<(&'a str, X)>>, usize);
impl<'a, X> Names<'a, X> {
    const fn new() -> Names<'a, X> {
        Names(vec![], 0)
    }
    // Miejsce klucza albo pierwsze wolne, w którym by leżał.
    fn slot(&self, k: &str) -> usize {
        let [a, b] = seeds();
        let mask = self.0.len() - 1;
        let mut i = bytes_hash(k.as_bytes(), a, b) as usize & mask;
        while self.0[i].as_ref().is_some_and(|(x, _)| *x != k) {
            i = (i + 1) & mask;
        }
        i
    }
    fn get(&self, k: &str) -> Option<&X> {
        if self.0.is_empty() {
            return None;
        }
        self.0[self.slot(k)].as_ref().map(|(_, x)| x)
    }
    // Czy klucz jest nowy.
    fn insert(&mut self, k: &'a str, x: X) -> bool {
        if 2 * self.1 >= self.0.len() {
            let more = (2 * self.0.len()).max(64);
            for (k, x) in std::mem::replace(&mut self.0, (0..more).map(|_| None).collect()).into_iter().flatten() {
                let i = self.slot(k);
                self.0[i] = Some((k, x));
            }
        }
        let i = self.slot(k);
        let new = self.0[i].is_none();
        self.1 += new as usize;
        self.0[i] = Some((k, x));
        new
    }
    fn iter(&self) -> impl Iterator<Item = &(&'a str, X)> {
        self.0.iter().flatten()
    }
}

thread_local! {
    static TYPES: RefCell<Names<'static, T>> = RefCell::new(Names::new());
    // Pola wariantu; None to wariant bez danych.
    static VD: RefCell<Names<'static, Option<Rc<Fields>>>> = RefCell::new(Names::new());
    static VS: RefCell<Names<'static, V>> = RefCell::new(Names::new());
}

pub fn deftype(n: &'static str, t: T) {
    TYPES.with(|m| m.borrow_mut().insert(n, t));
}
pub fn defrec(n: &'static str, f: Fields) {
    deftype(n, Rc::new(Ty::Rec(n, f)));
}
pub fn defnamed(n: &'static str, d: T) {
    deftype(n, Rc::new(Ty::Named(n, d)));
}
pub fn defvar(n: &'static str, f: Option<Fields>) {
    VD.with(|m| m.borrow_mut().insert(n, f.map(Rc::new)));
}

pub fn init_builtins() {
    defrec("HttpRequest", vec![("method", tref("Method")), ("path", tp(P::String)), ("body", tp(P::String))]);
    defrec("HttpResponse", vec![("status", tp(P::Int)), ("body", tp(P::String))]);
    defrec("ProgramResult", vec![("output", tp(P::String)), ("errors", tp(P::String)), ("code", tp(P::Int))]);
    defrec("WindowSize", vec![("width", tp(P::Int)), ("height", tp(P::Int))]);
    defrec("File", vec![("name", tp(P::String)), ("content", tp(P::Bytes))]);
    defnamed("Method", tunion(["Get", "Post", "Put", "Patch", "Delete"].iter().map(|n| tvar(n)).collect()));
    defnamed("FileError", tunion(vec![tvar("NoFile"), tvar("FileRefused")]));
    for n in [
        "Get", "Post", "Put", "Patch", "Delete", "HttpError", "DbError", "NoRow", "NotANumber", "NotADate", "NoKey",
        "NotText", "FileSaved", "NoFile", "FileRefused", "TcpError", "TlsStarted", NO_VALUE, NO_FIELD,
    ] {
        defvar(n, None);
    }
}

pub fn init_variants() {
    let names: Vec<&'static str> = VD.with(|m| m.borrow().iter().filter(|(_, f)| f.is_none()).map(|(n, _)| *n).collect());
    VS.with(|m| {
        let mut m = m.borrow_mut();
        for n in names {
            m.insert(n, V::Var(Rc::new(Obj { n, f: vec![] })));
        }
    });
}

// Wariant bez danych: jedna wspólna wartość.
pub fn vsing(n: &str) -> V {
    VS.with(|m| m.borrow().get(n).cloned()).unwrap_or(V::Unit)
}

fn lookup(n: &str) -> Result<T, Ctl> {
    match TYPES.with(|m| m.borrow().get(n).cloned()) {
        Some(t) => Ok(t),
        None => terr(t!("unknown type {}", "nieznany typ {}", n)),
    }
}
// Typ z tref: szukany po nazwie tylko raz.
#[inline]
fn known<'a>(n: &str, t: &'a OnceCell<T>) -> Result<&'a T, Ctl> {
    match t.get() {
        Some(t) => Ok(t),
        None => {
            let found = lookup(n)?;
            Ok(t.get_or_init(|| found))
        }
    }
}
pub(crate) fn vfields(n: &str) -> Option<Rc<Fields>> {
    VD.with(|m| m.borrow().get(n).cloned().flatten())
}

pub fn tname(d: &Ty) -> String {
    match d {
        Ty::Any => "Any".into(),
        Ty::Prim(p) => pname(*p).into(),
        Ty::List(e) => format!("List<{}>", tname(e)),
        Ty::Map(k, v) => format!("Map<{}, {}>", tname(k), tname(v)),
        Ty::Cap(n) | Ty::Ref(n, _) | Ty::Var(n) | Ty::Rec(n, _) | Ty::Named(n, _) => n.to_string(),
        Ty::Union(a) => a.iter().map(|t| tname(t)).collect::<Vec<_>>().join(" | "),
        Ty::Refine(_, _, src, _) => src.to_string(),
    }
}
fn pname(p: P) -> &'static str {
    match p {
        P::Int => "Int",
        P::Money => "Money",
        P::Float => "Float",
        P::String => "String",
        P::Bool => "Bool",
        P::Html => "Html",
        P::Date => "Date",
        P::DateTime => "DateTime",
        P::Bytes => "Bytes",
    }
}

fn prim_is(p: P, v: &V) -> bool {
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
}

fn cap_ok(n: &str, v: &V) -> bool {
    match v {
        V::Cap(c) => c.name() == n || (n == "DbRead" && c.name() == "Db"),
        _ => false,
    }
}

// `is` i dopasowanie w match.
pub fn is(d: &Ty, v: &V) -> bool {
    match d {
        Ty::Any => true,
        Ty::Prim(p) => prim_is(*p, v),
        Ty::List(e) => matches!(v, V::List(xs) if xs.iter().all(|x| is(e, x))),
        Ty::Map(k, e) => matches!(v, V::Map(m) if m.known(k, e) || m.iter().all(|(a, x)| is(k, a) && is(e, x))),
        Ty::Cap(n) => cap_ok(n, v),
        Ty::Ref(n, t) => known(n, t).is_ok_and(|t| is(t, v)),
        Ty::Named(_, t) => is(t, v),
        Ty::Rec(n, _) => matches!(v, V::Rec(o) if same_name(o.n, n)),
        Ty::Var(n) => matches!(v, V::Var(o) if same_name(o.n, n)),
        Ty::Union(a) => a.iter().any(|t| is(t, v)),
        Ty::Refine(b, c, _, _) => {
            if !is(b, v) {
                return false;
            }
            match conform(b, v.clone(), &Wh::S("")) {
                Ok(x) => matches!(c(x), Ok(V::Bool(true))),
                Err(_) => false,
            }
        }
    }
}

#[inline]
fn same_name(a: &str, b: &str) -> bool {
    a.len() == b.len() && (a.as_ptr() == b.as_ptr() || a == b)
}

// Czy wartość pasuje do typu bez żadnej zamiany. None: nie da się tego stwierdzić od razu, bo typ ma
// warunek, listę albo Money, albo Int stoi w miejscu na Float, więc trzeba wywołać conform.
fn same(d: &Ty, v: &V) -> Option<bool> {
    match d {
        Ty::Var(_) | Ty::Rec(..) => Some(is(d, v)),
        Ty::Prim(P::Float) if matches!(v, V::Int(_)) => None,
        Ty::Prim(p) if *p != P::Money || !prim_is(*p, v) => Some(prim_is(*p, v)),
        Ty::List(_) if !matches!(v, V::List(_)) => Some(false),
        Ty::Map(..) if !matches!(v, V::Map(_)) => Some(false),
        Ty::Refine(b, ..) if same(b, v) == Some(false) => Some(false),
        Ty::Ref(n, t) => same(known(n, t).ok()?, v),
        Ty::Named(_, t) => same(t, v),
        Ty::Union(a) => {
            for t in a {
                if same(t, v)? {
                    return Some(true);
                }
            }
            Some(false)
        }
        _ => None,
    }
}

// Opis miejsca w komunikacie o błędzie typu; składany tylko przy błędzie.
pub enum Wh<'a> {
    S(&'a str),
    Idx(&'a Wh<'a>, usize),
    Field(&'a str, &'a str),
    // Wartość pod kluczem i sam klucz słownika.
    At(&'a Wh<'a>, &'a V),
    Key(&'a Wh<'a>),
}
impl std::fmt::Display for Wh<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            // „f: parameter x” i „f: result” stoją w programie, a program jest ten sam w obu językach.
            Wh::S(s) if pl() => match s.strip_suffix(": result") {
                Some(name) => write!(f, "{}: wynik", name),
                None => write!(f, "{}", s.replacen(": parameter ", ": parametr ", 1)),
            },
            Wh::S(s) => write!(f, "{}", s),
            Wh::Idx(w, i) => write!(f, "{}[{}]", w, i),
            Wh::Field(n, k) => write!(f, "{}.{}", n, k),
            Wh::At(w, k) => write!(f, "{}[{}]", w, show(k)),
            Wh::Key(w) => write!(f, "{}", t!("{}, key", "{}, klucz", w)),
        }
    }
}

// Sprawdza wartość z typem i zwraca ją po zamianie Int na Money.
pub fn conform(d: &Ty, v: V, what: &Wh) -> R {
    let fail = |v: &V, why: &str| -> R {
        let w = what.to_string();
        terr(t!(
            "{}{} is not {}{}", "{}{} nie jest {}{}",
            if w.is_empty() { String::new() } else { format!("{}: ", w) },
            show(v),
            tname(d),
            if why.is_empty() { String::new() } else { format!(" ({})", why) }
        ))
    };
    match d {
        Ty::Any => Ok(v),
        Ty::Prim(p) => {
            if !prim_is(*p, &v) {
                return fail(&v, "");
            }
            if *p == P::Money {
                return Ok(V::Dec(dm(&v)?));
            }
            if let (P::Float, V::Int(n)) = (*p, &v) {
                return float(*n as f64);
            }
            Ok(v)
        }
        Ty::List(e) => {
            let V::List(xs) = &v else { return fail(&v, "") };
            if match **e {
                Ty::Prim(P::Int) => xs.iter().all(|x| matches!(x, V::Int(_))),
                Ty::Prim(P::String) => xs.iter().all(|x| matches!(x, V::Str(_))),
                _ => false,
            } {
                return Ok(v);
            }
            // Lista bez Int na miejscu Money zostaje ta sama.
            let mut out: Option<Vec<V>> = None;
            for (i, x) in xs.iter().enumerate() {
                if out.is_none() && same(e, x) == Some(true) {
                    continue;
                }
                let y = conform(e, x.clone(), &Wh::Idx(what, i))?;
                keep(&mut out, xs, i, y);
            }
            Ok(match out {
                Some(o) => list(o),
                None => v,
            })
        }
        Ty::Map(k, e) => {
            let V::Map(m) = v else { return fail(&v, "") };
            let one = |a: &V, x: &V| {
                conform(k, a.clone(), &Wh::Key(what))?;
                conform(e, x.clone(), &Wh::At(what, a)).map(Some)
            };
            Ok(MapV::check(m, k, e, one)?.map_or(V::Unit, V::Map))
        }
        Ty::Cap(n) => {
            if !cap_ok(n, &v) {
                return fail(&v, "");
            }
            Ok(v)
        }
        Ty::Ref(n, t) => conform(known(n, t)?, v, what),
        Ty::Rec(..) | Ty::Var(_) => {
            if !is(d, &v) {
                return fail(&v, "");
            }
            Ok(v)
        }
        Ty::Named(..) | Ty::Union(_) => {
            if same(d, &v) == Some(true) {
                return Ok(v);
            }
            match fits(d, &v)? {
                Some(x) => Ok(x),
                None => fail(&v, ""),
            }
        }
        Ty::Refine(b, c, _, _) => {
            let x = conform(b, v, what)?;
            match c(x.clone())? {
                V::Bool(true) => Ok(x),
                _ => fail(&x, tr("condition", "warunek")),
            }
        }
    }
}

// Pole typu d po dopisaniu jednego elementu: reszta listy była sprawdzona wcześniej.
pub fn conform_last(d: &Ty, v: V, what: &Wh) -> R {
    if let (Ty::List(e), V::List(xs)) = (d, &v) {
        if xs.last().is_some_and(|x| same(e, x) == Some(true)) {
            return Ok(v);
        }
    }
    conform(d, v, what)
}

// To samo sprawdzenie bez komunikatu: None, gdy wartość nie pasuje. Unia próbuje wariantów po kolei,
// a komunikat zawiera całą wartość, więc składany przy każdej próbie kosztowałby tyle, ile ma ona danych.
fn fits(d: &Ty, v: &V) -> Result<Option<V>, Ctl> {
    match d {
        Ty::Any => Ok(Some(v.clone())),
        Ty::Prim(_) | Ty::Cap(_) | Ty::Rec(..) | Ty::Var(_) if !is(d, v) => Ok(None),
        Ty::Prim(P::Money) => match dm(v) {
            Ok(m) => Ok(Some(V::Dec(m))),
            Err(e) if e.misfit() => Ok(None),
            Err(e) => Err(e),
        },
        Ty::Prim(P::Float) => Ok(Some(match v {
            V::Int(n) => V::Float(*n as f64),
            v => v.clone(),
        })),
        Ty::Prim(_) | Ty::Cap(_) | Ty::Rec(..) | Ty::Var(_) => Ok(Some(v.clone())),
        Ty::Ref(n, t) => match known(n, t) {
            Ok(t) => fits(t, v),
            Err(_) => Ok(None),
        },
        Ty::Named(_, t) => fits(t, v),
        Ty::Union(a) => {
            for t in a {
                if let Some(x) = fits(t, v)? {
                    return Ok(Some(x));
                }
            }
            Ok(None)
        }
        Ty::List(e) => {
            let V::List(xs) = v else { return Ok(None) };
            let mut out: Option<Vec<V>> = None;
            for (i, x) in xs.iter().enumerate() {
                let Some(y) = fits(e, x)? else { return Ok(None) };
                keep(&mut out, xs, i, y);
            }
            Ok(Some(out.map_or_else(|| v.clone(), list)))
        }
        Ty::Map(k, e) => {
            let V::Map(m) = v else { return Ok(None) };
            let one = |a: &V, x: &V| if fits(k, a)?.is_some() { fits(e, x) } else { Ok(None) };
            Ok(MapV::check(m.clone(), k, e, one)?.map(V::Map))
        }
        Ty::Refine(b, c, _, _) => {
            let Some(x) = fits(b, v)? else { return Ok(None) };
            match c(x.clone()) {
                Ok(V::Bool(true)) => Ok(Some(x)),
                Ok(_) => Ok(None),
                Err(e) if e.misfit() => Ok(None),
                Err(e) => Err(e),
            }
        }
    }
}

// Czy sprawdzenie typu zamieniło wartość: Int na Money albo Float, także w środku listy i słownika.
fn changed(a: &V, b: &V) -> bool {
    match (a, b) {
        (V::Int(_), V::Dec(_) | V::Float(_)) => true,
        (V::List(x), V::List(y)) => !Rc::ptr_eq(x, y),
        (V::Map(x), V::Map(y)) => !Rc::ptr_eq(x, y),
        _ => false,
    }
}

// Element i listy po sprawdzeniu: nowa lista powstaje dopiero, gdy któryś element się zmienił.
fn keep(out: &mut Option<Vec<V>>, xs: &[V], i: usize, y: V) {
    if let Some(o) = out.as_mut() {
        o.push(y);
    } else if changed(&xs[i], &y) {
        let mut o: Vec<V> = xs[..i].to_vec();
        o.push(y);
        *out = Some(o);
    }
}

pub fn conform_s(d: &Ty, v: V, what: &str) -> R {
    conform(d, v, &Wh::S(what))
}

fn target(d: &Ty) -> Result<T, Ctl> {
    let mut d: T = match d {
        Ty::Ref(n, t) => known(n, t)?.clone(),
        Ty::Named(_, t) | Ty::Refine(t, ..) => t.clone(),
        _ => return Ok(Rc::new(Ty::Any)),
    };
    for _ in 0..20 {
        let next = match &*d {
            Ty::Ref(n, t) => known(n, t)?.clone(),
            Ty::Named(_, t) | Ty::Refine(t, ..) => t.clone(),
            _ => break,
        };
        d = next;
    }
    Ok(d)
}
fn target_rec(d: &Ty) -> Option<T> {
    if let Ty::Rec(..) = d {
        return None;
    }
    target(d).ok().filter(|t| matches!(**t, Ty::Rec(..)))
}
fn is_rec(d: &Ty) -> bool {
    matches!(d, Ty::Rec(..)) || target_rec(d).is_some()
}
fn target_list(d: &Ty) -> bool {
    matches!(d, Ty::List(_)) || target(d).is_ok_and(|t| matches!(*t, Ty::List(_)))
}

fn target_map(d: &Ty) -> bool {
    matches!(d, Ty::Map(..)) || target(d).is_ok_and(|t| matches!(*t, Ty::Map(..)))
}

// `x as T`: None, gdy wartość nie pasuje. Tekst na rekord to JSON albo formularz, a na listę i słownik tylko JSON.
pub fn as_(d: &Ty, v: V) -> Result<Option<V>, Ctl> {
    // Najczęstsze przypadki, w tym NoKey z get, bez składania komunikatu, który i tak by przepadł.
    match (d, &v) {
        (Ty::Prim(P::Int), V::Int(_)) | (Ty::Prim(P::String), V::Str(_)) | (Ty::Prim(P::Bool), V::Bool(_)) => return Ok(Some(v)),
        (Ty::Prim(_) | Ty::List(_) | Ty::Map(..), V::Var(_)) => return Ok(None),
        _ => {}
    }
    let r = (|| {
        if let V::Str(t) = &v {
            if is_rec(d) {
                let r: T = match d {
                    Ty::Rec(..) => return as_rec(d, d, t),
                    _ => target_rec(d).unwrap(),
                };
                return as_rec(d, &r, t);
            }
            if target_list(d) || target_map(d) {
                return from_text(d, t, JSON_DEPTH);
            }
        }
        conform_s(d, v.clone(), "")
    })();
    match r {
        Ok(x) => Ok(Some(x)),
        Err(e) if e.misfit() => Ok(None),
        Err(e) => Err(e),
    }
}
fn as_rec(d: &Ty, r: &Ty, t: &str) -> R {
    let st = t.trim_start();
    let json = st.starts_with('{') || st.starts_with('[');
    let x = if json { from_text(r, t, JSON_DEPTH)? } else { from_json(r, &form_parse(t)?, true, true)? };
    conform_s(d, x, "")
}
pub fn as_strict(d: &Ty, v: V, src: &str) -> R {
    match as_(d, v.clone())? {
        Some(x) => Ok(x),
        None => Err(as_err(v, src)),
    }
}
#[cold]
#[inline(never)]
pub fn as_err(v: V, src: &str) -> Ctl {
    Ctl::Type(t!("{} as {}: the value does not fit the type", "{} as {}: wartość nie pasuje do typu", show(&v), src))
}
// Nazwa rodzaju wartości; według niej unia wybiera swój atom.
pub fn kind(v: &V) -> &'static str {
    match v {
        V::Int(_) => "int",
        V::Float(_) => "float",
        V::Bool(_) => "bool",
        V::Str(_) => "str",
        V::Bytes(_) => "bytes",
        V::List(_) => "list",
        V::Rec(o) | V::Var(o) => o.n,
        _ => "",
    }
}

fn build(n: &'static str, fs: &Fields, mut given: Vec<(&'static str, V)>) -> Result<Vec<(&'static str, V)>, Ctl> {
    // Pola podane w kolejności z definicji zostają w tej samej liście.
    if given.len() == fs.len() && given.iter().zip(fs).all(|((k, _), (f, _))| same_name(k, f)) {
        for ((f, x), (_, fd)) in given.iter_mut().zip(fs) {
            *x = conform(fd, mv(x), &Wh::Field(n, f))?;
        }
        return Ok(given);
    }
    let mut out = Vec::with_capacity(fs.len());
    for (f, fd) in fs.iter() {
        let Some(i) = given.iter().position(|(k, _)| k == f) else {
            return terr(t!("{}: missing field {}", "{}: brak pola {}", n, f));
        };
        let x = given.swap_remove(i).1;
        out.push((*f, conform(fd, x, &Wh::Field(n, f))?));
    }
    if let Some((k, _)) = given.first() {
        return terr(t!("{} has no field {}", "{} nie ma pola {}", n, k));
    }
    Ok(out)
}
pub fn mk(n: &'static str, given: Vec<(&'static str, V)>) -> R {
    let t = lookup(n)?;
    let Ty::Rec(_, fs) = &*t else { return terr(t!("{} is not a record", "{} nie jest rekordem", n)) };
    Ok(V::Rec(Rc::new(Obj { n, f: build(n, fs, given)? })))
}
pub fn mkv(n: &'static str, given: Vec<(&'static str, V)>) -> R {
    let Some(fs) = vfields(n) else { return terr(t!("{} has no fields", "{} nie ma pól", n)) };
    Ok(V::Var(Rc::new(Obj { n, f: build(n, &fs, given)? })))
}
// Pozostałe pola były sprawdzone przy budowie rekordu, więc sprawdza tylko zmienione.
// Rekord bez innych referencji zmienia w miejscu.
pub fn with(v: V, upd: Vec<(&'static str, V)>) -> R {
    let (mut o, rec) = match v {
        V::Rec(o) => (o, true),
        V::Var(o) if !o.f.is_empty() => (o, false),
        v => return terr(t!("with works on a record, not on {}", "with działa na rekordzie, a dostał {}", show(&v))),
    };
    let n = o.n;
    let (t, vf);
    let fs: &Fields = if rec {
        t = lookup(n)?;
        match &*t {
            Ty::Rec(_, fs) => fs,
            _ => return terr(t!("{} is not a record", "{} nie jest rekordem", n)),
        }
    } else {
        vf = vfields(n);
        match &vf {
            Some(fs) => fs,
            None => return terr(t!("{} has no fields", "{} nie ma pól", n)),
        }
    };
    let obj = Rc::make_mut(&mut o);
    for (k, x) in upd {
        let Some(i) = obj.f.iter().position(|(f, _)| *f == k) else { return terr(t!("{} has no field {}", "{} nie ma pola {}", n, k)) };
        let Some((_, fd)) = fs.iter().find(|(f, _)| *f == k) else { return terr(t!("{} has no field {}", "{} nie ma pola {}", n, k)) };
        obj.f[i].1 = conform(fd, x, &Wh::Field(n, k))?;
    }
    Ok(if rec { V::Rec(o) } else { V::Var(o) })
}

// Ostatni odczyt zmiennej: wartość przechodzi dalej bez klonu (zob. moves.rs w kompilatorze).
#[inline]
pub fn mv(x: &mut V) -> V {
    std::mem::replace(x, V::Unit)
}

pub fn field(o: V, name: &str) -> R {
    field_ref(&o, name)
}

// Pole, które zaraz dostanie nową wartość (moves::takes): wychodzi z rekordu, gdy nikt inny go nie trzyma.
pub fn take_field(o: &mut V, name: &str) -> R {
    if let V::Rec(r) | V::Var(r) = o {
        if let Some(r) = Rc::get_mut(r) {
            if let Some((_, v)) = r.f.iter_mut().find(|(n, _)| *n == name) {
                return Ok(mv(v));
            }
        }
    }
    field_ref(o, name)
}

pub fn field_ref(o: &V, name: &str) -> R {
    let got = match o {
        V::Date(y, m, d) => match name {
            "year" => Some(V::Int(*y as i64)),
            "month" => Some(V::Int(*m as i64)),
            "day" => Some(V::Int(*d as i64)),
            _ => None,
        },
        V::DT(y, mo, d, h, mi, s) => match name {
            "year" => Some(V::Int(*y as i64)),
            "month" => Some(V::Int(*mo as i64)),
            "day" => Some(V::Int(*d as i64)),
            "hour" => Some(V::Int(*h as i64)),
            "minute" => Some(V::Int(*mi as i64)),
            "second" => Some(V::Int(*s as i64)),
            _ => None,
        },
        V::Rec(x) | V::Var(x) => x.get(name).cloned(),
        _ => None,
    };
    match got {
        Some(v) => Ok(v),
        None => terr(t!("{} has no field {}", "{} nie ma pola {}", show(o), name)),
    }
}

#[inline]
pub fn isrec(v: &V, n: &str) -> bool {
    matches!(v, V::Rec(o) if o.n == n)
}
#[inline]
pub fn isv(v: &V, n: &str) -> bool {
    matches!(v, V::Var(o) if o.n == n)
}
#[inline]
pub fn is_str(v: &V, lit: &str) -> bool {
    matches!(v, V::Str(s) if &**s == lit)
}
// Wynik z tablicy `\0klucz\1wartość\0klucz\1wartość…` posortowanej według kluczy. Jeden tekst jest w programie
// kilka razy mniejszy niż tablica par i szybciej się kompiluje.
pub fn find_str(v: &V, table: &'static str) -> Option<&'static str> {
    let V::Str(s) = v else { return None };
    find_text(s, table)
}
pub fn find_text(t: &str, table: &'static str) -> Option<&'static str> {
    use std::cmp::Ordering::*;
    let b = table.as_bytes();
    let (mut lo, mut hi) = (0, b.len());
    while lo < hi {
        // Wiersz, w którym leży środek zakresu.
        let row = (lo..(lo + hi) / 2 + 1).rev().find(|i| b[*i] == 0)?;
        let val = row + b[row..].iter().position(|c| *c == 1)?;
        let end = b[val..].iter().position(|c| *c == 0).map_or(b.len(), |n| val + n);
        match b[row + 1..val].cmp(t.as_bytes()) {
            Less => lo = end,
            Greater => hi = row,
            Equal => return Some(&table[val + 1..end]),
        }
    }
    None
}
pub fn list_len(v: &V) -> Option<usize> {
    match v {
        V::List(xs) => Some(xs.len()),
        _ => None,
    }
}
pub fn idx(v: &V, i: usize) -> V {
    match v {
        V::List(xs) => xs.get(i).cloned().unwrap_or(V::Unit),
        _ => V::Unit,
    }
}
pub fn nomatch(vals: Vec<V>, file: &str, line: usize) -> Ctl {
    Ctl::Type(t!(
        "{}:{}: match has no branch for {}", "{}:{}: match bez pasującej gałęzi dla {}",
        file,
        line,
        vals.iter().map(show).collect::<Vec<_>>().join(", ")
    ))
}
pub fn orblock_end() -> Ctl {
    Ctl::Type(tr("the block after `or` must end with return", "blok po `or` musi zakończyć się return").into())
}
pub fn apply(f: &V, x: V) -> R {
    enter_fn(f, x).or_else(settled)
}
// Wynik lambdy razem z tym, czy oddał go `try` z błędem (Ctl::Tried).
fn enter_fn(f: &V, x: V) -> R {
    match f {
        V::Fn(f) => f(x),
        _ => terr(t!("{} is not a function", "{} nie jest funkcją", show(f))),
    }
}
#[cold]
fn settled(e: Ctl) -> R {
    match e.0.why {
        Why::Tried(v) => Ok(v),
        _ => Err(e),
    }
}

// ---------- JSON i formularze ----------

// JSON z liczbami jako tekst, żeby kwoty nie traciły groszy.
pub enum J {
    Null,
    Bool(bool),
    Num(String),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}

impl J {
    fn get(&self, k: &str) -> Option<&J> {
        match self {
            J::Obj(kv) => kv.iter().rev().find(|(n, _)| n == k).map(|(_, v)| v),
            _ => None,
        }
    }
}

// Dane do komunikatu o błędzie, a z długich tylko początek. Unia przymierza je do kolejnych typów na każdym
// poziomie, więc przy całym tekście czas rósłby z kwadratem jego długości.
fn j_text(j: &J) -> String {
    let mut o = String::new();
    j_start(&mut o, j);
    if o.len() > J_SHOWN {
        o.truncate(cut(&o, J_SHOWN).len());
        o.push('…');
    }
    o
}
const J_SHOWN: usize = 200;
fn j_start(o: &mut String, j: &J) {
    match j {
        J::Null => o.push_str("null"),
        J::Bool(b) => o.push_str(if *b { "true" } else { "false" }),
        J::Num(t) => o.push_str(cut(t, J_SHOWN + 1)),
        J::Str(s) => quote_into(o, cut(s, J_SHOWN + 1)),
        J::Arr(a) => {
            o.push('[');
            for (i, x) in a.iter().enumerate() {
                if o.len() > J_SHOWN {
                    return;
                }
                o.push_str(if i > 0 { "," } else { "" });
                j_start(o, x);
            }
            o.push(']');
        }
        J::Obj(kv) => {
            o.push('{');
            for (i, (k, x)) in kv.iter().enumerate() {
                if o.len() > J_SHOWN {
                    return;
                }
                o.push_str(if i > 0 { "," } else { "" });
                quote_into(o, cut(k, J_SHOWN + 1));
                o.push(':');
                j_start(o, x);
            }
            o.push('}');
        }
    }
}
// Początek tekstu: najwyżej n bajtów i tylko całe znaki.
fn cut(s: &str, n: usize) -> &str {
    let mut n = n.min(s.len());
    while !s.is_char_boundary(n) {
        n -= 1;
    }
    &s[..n]
}

// Wariant, który w JSON-ie jest `null`. Pole, którego typ go dopuszcza, może też nie wystąpić.
const NO_VALUE: &str = "NoValue";
// Pole, którego w JSON-ie nie ma. Razem z NO_VALUE odróżnia brak pola od `null`.
const NO_FIELD: &str = "NoField";

pub fn json(x: &V) -> Result<String, Ctl> {
    let mut o = String::new();
    json_into(&mut o, x)?;
    Ok(o)
}
fn json_into(o: &mut String, x: &V) -> Result<(), Ctl> {
    match x {
        V::Str(s) => quote_into(o, s),
        V::Int(n) => push_int(o, *n),
        V::Bool(b) => o.push_str(if *b { "true" } else { "false" }),
        V::Dec(m) => o.push_str(&dec_text(*m, 2, None)),
        V::Float(x) => o.push_str(&float_text(*x)),
        V::Date(y, m, d) => quote_into(o, &date_text(*y as i64, *m as i64, *d as i64)),
        V::DT(y, mo, d, h, mi, s) => quote_into(o, &dt_text(*y as i64, *mo as i64, *d as i64, *h as i64, *mi as i64, *s as i64, 'T')),
        V::Html(h) => quote_into(o, h),
        V::List(xs) => {
            o.push('[');
            for (i, x) in xs.iter().enumerate() {
                if i > 0 {
                    o.push(',');
                }
                json_into(o, x)?;
            }
            o.push(']');
        }
        V::Map(m) => {
            o.push('{');
            for (i, (k, v)) in m.iter().enumerate() {
                let V::Str(k) = k else { return terr(t!("{}, found {}", "{}, a jest {}", json_key(), show(k))) };
                if i > 0 {
                    o.push(',');
                }
                quote_into(o, k);
                o.push(':');
                json_into(o, v)?;
            }
            o.push('}');
        }
        V::Bytes(_) => return terr(tr("Bytes cannot be written as JSON (convert with to_hex or to_text)", "Bytes nie da się zapisać w JSON (zamień przez to_hex albo to_text)")),
        V::Rec(r) => {
            o.push('{');
            json_fields(o, &r.f, true)?;
            o.push('}');
        }
        V::Var(r) if r.n == NO_VALUE => o.push_str("null"),
        V::Var(r) if r.n == NO_FIELD => return terr(tr("NoField can be written as JSON only as a field of a record or variant", "NoField da się zapisać w JSON tylko jako pole rekordu albo wariantu")),
        V::Var(r) if r.f.is_empty() => quote_into(o, own_name(r.n)),
        V::Var(r) => {
            o.push_str("{\"$v\":");
            quote_into(o, own_name(r.n));
            json_fields(o, &r.f, false)?;
            o.push('}');
        }
        x => return terr(t!("cannot be written as JSON: {}", "nie da się zapisać w JSON: {}", show(x))),
    }
    Ok(())
}
// Pola po przecinku. Pole z NoField się nie pojawia.
fn json_fields(o: &mut String, fields: &[(&'static str, V)], mut first: bool) -> Result<(), Ctl> {
    for (k, v) in fields {
        if matches!(v, V::Var(x) if x.n == NO_FIELD) {
            continue;
        }
        if !first {
            o.push(',');
        }
        first = false;
        // W nazwie pola nie ma znaków, które trzeba zamienić.
        o.push('"');
        o.push_str(k);
        o.push_str("\":");
        json_into(o, v)?;
    }
    Ok(())
}

// Z powtórzonych kluczy obiektu zostaje ostatni. Sprawdzane raz, bo słownik może mieć milion kluczy.
fn last_keys(kv: Vec<(String, J)>) -> Vec<(String, J)> {
    let keep: Vec<bool> = if kv.len() <= 16 {
        kv.iter().enumerate().map(|(i, x)| kv[i + 1..].iter().all(|y| y.0 != x.0)).collect()
    } else {
        let mut seen = Names::new();
        let mut k: Vec<bool> = kv.iter().rev().map(|x| seen.insert(x.0.as_str(), ())).collect();
        k.reverse();
        k
    };
    if keep.iter().all(|k| *k) {
        return kv;
    }
    kv.into_iter().zip(keep).filter(|x| x.1).map(|x| x.0).collect()
}

// Czytanie JSON-a: `val` daje J, a `quick` od razu wartość podanego typu.
pub struct Pz<'a> {
    b: &'a [u8],
    s: &'a str,
    i: usize,
    // Najwięcej poziomów zagnieżdżenia.
    max: usize,
}
// Tyle poziomów może mieć tekst spoza programu. Każdy zajmuje miejsce na stosie, więc bez granicy megabajt
// samych nawiasów zająłby setki megabajtów pamięci.
const JSON_DEPTH: usize = 1000;
// Dane z własnej bazy zapisał ten sam program, więc nie mają granicy.
const DB_DEPTH: usize = usize::MAX;

pub fn jparse(s: &str) -> Result<J, Ctl> {
    Pz::new(s, JSON_DEPTH).all()
}

// Dlaczego `quick` nie dał wartości.
pub enum No {
    // Dane na pewno nie są tego typu, więc unia próbuje następnego.
    Misfit,
    // Nie wiadomo: rozstrzyga from_json.
    Unsure,
}
impl From<Ctl> for No {
    fn from(_: Ctl) -> No {
        No::Unsure
    }
}

impl<'a> Pz<'a> {
    fn new(s: &'a str, max: usize) -> Pz<'a> {
        Pz { b: s.as_bytes(), s, i: 0, max }
    }
    fn all(mut self) -> Result<J, Ctl> {
        let v = self.val(0)?;
        if self.peek().is_some() { self.bad() } else { Ok(v) }
    }
    fn bad<X>(&self) -> Result<X, Ctl> {
        terr(t!("invalid JSON at position {}", "niepoprawny JSON na pozycji {}", self.i))
    }
    // Pierwszy znak po odstępach.
    fn peek(&mut self) -> Option<u8> {
        while matches!(self.b.get(self.i), Some(b' ' | b'\t' | b'\r' | b'\n')) {
            self.i += 1;
        }
        self.b.get(self.i).copied()
    }
    fn word(&mut self, w: &str) -> bool {
        let yes = self.b[self.i..].starts_with(w.as_bytes());
        if yes {
            self.i += w.len();
        }
        yes
    }
    fn open(&mut self, deep: usize) -> Result<(), Ctl> {
        if deep >= self.max {
            return terr(t!("JSON has more than {} levels of nesting", "JSON ma więcej niż {} poziomów zagnieżdżenia", self.max));
        }
        self.i += 1;
        Ok(())
    }
    // Czy w liście albo obiekcie jest następny element. Przecinek stoi przed każdym poza pierwszym.
    fn more(&mut self, end: u8, first: bool) -> Result<bool, Ctl> {
        match self.peek() {
            Some(c) if c == end => {
                self.i += 1;
                Ok(false)
            }
            _ if first => Ok(true),
            Some(b',') => {
                self.i += 1;
                Ok(true)
            }
            _ => self.bad(),
        }
    }
    // Klucz obiektu razem z dwukropkiem.
    fn key(&mut self) -> Result<Cow<'a, str>, Ctl> {
        if self.peek() != Some(b'"') {
            return self.bad();
        }
        let k = self.str()?;
        if self.peek() != Some(b':') {
            return self.bad();
        }
        self.i += 1;
        Ok(k)
    }
    fn val(&mut self, deep: usize) -> Result<J, Ctl> {
        match self.peek() {
            Some(b'{') => {
                self.open(deep)?;
                let mut kv: Vec<(String, J)> = vec![];
                while self.more(b'}', kv.is_empty())? {
                    let k = self.key()?.into_owned();
                    kv.push((k, self.val(deep + 1)?));
                }
                Ok(J::Obj(last_keys(kv)))
            }
            Some(b'[') => {
                self.open(deep)?;
                let mut a = vec![];
                while self.more(b']', a.is_empty())? {
                    a.push(self.val(deep + 1)?);
                }
                Ok(J::Arr(a))
            }
            Some(b'"') => Ok(J::Str(self.str()?.into_owned())),
            Some(b'-' | b'0'..=b'9') => Ok(J::Num(self.num()?.to_string())),
            _ if self.word("true") => Ok(J::Bool(true)),
            _ if self.word("false") => Ok(J::Bool(false)),
            _ if self.word("null") => Ok(J::Null),
            _ => self.bad(),
        }
    }
    fn num(&mut self) -> Result<&'a str, Ctl> {
        let (st, b) = (self.i, self.b);
        let digits = |mut i: usize| {
            while b.get(i).is_some_and(|c| c.is_ascii_digit()) {
                i += 1;
            }
            i
        };
        let d0 = st + (b[st] == b'-') as usize;
        let mut i = digits(d0);
        // 007 to w JSON-ie nie liczba.
        if i == d0 || b[d0] == b'0' && i > d0 + 1 {
            return self.bad();
        }
        // Kropka albo wykładnik bez cyfr nie należy już do liczby.
        if b.get(i) == Some(&b'.') && digits(i + 1) > i + 1 {
            i = digits(i + 1);
        }
        if matches!(b.get(i), Some(b'e' | b'E')) {
            let k = i + 1 + matches!(b.get(i + 1), Some(b'+' | b'-')) as usize;
            if digits(k) > k {
                i = digits(k);
            }
        }
        self.i = i;
        Ok(&self.s[st..i])
    }
    fn hex4(&mut self) -> Result<u32, Ctl> {
        match self.s.get(self.i..self.i + 4).and_then(hex_num) {
            Some(h) => {
                self.i += 4;
                Ok(h)
            }
            None => self.bad(),
        }
    }
    // Tekst bez znaków zapisanych przez \ jest wycinkiem całości.
    fn str(&mut self) -> Result<Cow<'a, str>, Ctl> {
        self.i += 1;
        let t = self.run();
        if self.b.get(self.i) == Some(&b'"') {
            self.i += 1;
            return Ok(Cow::Borrowed(t));
        }
        let mut out = t.to_string();
        loop {
            match self.b.get(self.i) {
                Some(b'"') => {
                    self.i += 1;
                    return Ok(Cow::Owned(out));
                }
                Some(b'\\') => {
                    self.i += 1;
                    let Some(&e) = self.b.get(self.i) else { return self.bad() };
                    self.i += 1;
                    match e {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let mut h = self.hex4()?;
                            if (0xD800..0xDC00).contains(&h) && self.word("\\u") {
                                let l = self.hex4()?;
                                h = 0x10000 + ((h - 0xD800) << 10) + (l.wrapping_sub(0xDC00) & 0x3FF);
                            }
                            out.push(char::from_u32(h).unwrap_or('\u{FFFD}'));
                        }
                        _ => return self.bad(),
                    }
                }
                _ => return self.bad(),
            }
            out.push_str(self.run());
        }
    }
    fn run(&mut self) -> &'a str {
        let st = self.i;
        self.i += plain(&self.b[st..]);
        &self.s[st..self.i]
    }

    // Wartość typu d prosto z tekstu, bez J po drodze. Zna tylko JSON w takiej postaci, w jakiej zapisuje go
    // to_json (pola w kolejności z definicji, każde raz). Gdy daje wartość, from_json dałby tę samą.
    fn quick(&mut self, d: &Ty, deep: usize) -> Result<V, No> {
        use No::*;
        let c = self.peek();
        match d {
            Ty::Ref(n, t) => self.quick(known(n, t)?, deep),
            Ty::Named(_, t) => self.quick(t, deep),
            Ty::Refine(b, cond, _, _) => {
                let x = self.quick(b, deep)?;
                if matches!(cond(x.clone())?, V::Bool(true)) { Ok(x) } else { Err(Misfit) }
            }
            Ty::Union(a) => {
                let at = self.i;
                for t in a {
                    self.i = at;
                    match self.quick(t, deep) {
                        Err(Misfit) => {}
                        r => return r,
                    }
                }
                Err(Misfit)
            }
            Ty::Var(n) if *n == NO_VALUE => if self.word("null") { Ok(vsing(n)) } else { Err(Misfit) },
            Ty::Var(n) if *n == NO_FIELD => Err(Misfit),
            Ty::Any => Err(Unsure),
            _ => match (d, c) {
                (Ty::Prim(P::Bool), Some(b't')) if self.word("true") => Ok(V::Bool(true)),
                (Ty::Prim(P::Bool), Some(b'f')) if self.word("false") => Ok(V::Bool(false)),
                (Ty::Prim(p), Some(b'-' | b'0'..=b'9')) => {
                    let t = self.num()?;
                    let x = match p {
                        P::Int => int(t.parse().ok()),
                        P::Money => dec(t),
                        P::Float => float(float_of(t).unwrap_or(f64::NAN)),
                        _ => return Err(Misfit),
                    };
                    x.map_err(|_| Misfit)
                }
                (Ty::Prim(p), Some(b'"')) => {
                    let t = self.str()?;
                    let x = match p {
                        P::String => return Ok(s(&t)),
                        P::Money => dec(&t),
                        P::Date => parse_date(&t),
                        P::DateTime => parse_dt(&t),
                        _ => return Err(Misfit),
                    };
                    x.map_err(|_| Misfit)
                }
                (Ty::Var(n), Some(b'"')) if vfields(n).is_none() => {
                    if self.str()? == own_name(n) { Ok(vsing(n)) } else { Err(Misfit) }
                }
                (Ty::List(e), Some(b'[')) => {
                    self.open(deep)?;
                    let mut out = vec![];
                    while self.more(b']', out.is_empty())? {
                        out.push(self.quick(e, deep + 1)?);
                    }
                    Ok(list(out))
                }
                (Ty::Map(k, e), Some(b'{')) => {
                    self.open(deep)?;
                    let mut m = MapV::default();
                    while self.more(b'}', m.len() == 0)? {
                        let n = m.len();
                        if n == 0 && !text_key(k)? {
                            return Err(Unsure);
                        }
                        let a = conform_s(k, s(&self.key()?), "")?;
                        // Gdy wartość nie pasuje, ten sam klucz może się jeszcze powtórzyć, a liczy się ostatni.
                        m.put(a, self.quick(e, deep + 1).map_err(|_| Unsure)?);
                        if m.len() == n {
                            return Err(Unsure);
                        }
                    }
                    Ok(V::Map(Rc::new(m)))
                }
                (Ty::Rec(n, fs), Some(b'{')) => {
                    self.open(deep)?;
                    let f = self.fields(n, fs, true, deep)?;
                    Ok(V::Rec(Rc::new(Obj { n, f })))
                }
                (Ty::Var(n), Some(b'{')) => {
                    let Some(fs) = vfields(n) else { return Err(Misfit) };
                    self.open(deep)?;
                    if !self.more(b'}', true)? || self.key()? != "$v" || self.peek() != Some(b'"') {
                        return Err(Unsure);
                    }
                    if self.str()? != own_name(n) {
                        return Err(Misfit);
                    }
                    let f = self.fields(n, &fs, false, deep)?;
                    Ok(V::Var(Rc::new(Obj { n, f })))
                }
                _ => Err(Misfit),
            },
        }
    }
    fn fields(&mut self, n: &'static str, fs: &Fields, first: bool, deep: usize) -> Result<Vec<(&'static str, V)>, No> {
        let mut r = Row { p: self, n, first, deep };
        let mut out = Vec::with_capacity(fs.len());
        for f in fs.iter() {
            out.push((f.0, r.field(f.0, f)?));
        }
        r.end()?;
        Ok(out)
    }
    // To samo co quick, ale dla typu znanego w kompilacji jako X: rekord powstaje od razu jako struktura.
    fn typed<X: Val>(&mut self, d: &Ty, deep: usize) -> Result<X, No> {
        match d {
            Ty::Ref(n, t) => self.typed(known(n, t)?, deep),
            Ty::Named(_, t) => self.typed(t, deep),
            Ty::Refine(b, cond, _, _) => {
                let x: X = self.typed(b, deep)?;
                if matches!(cond(x.clone().tv())?, V::Bool(true)) { Ok(x) } else { Err(No::Misfit) }
            }
            _ => X::read(self, d, deep),
        }
    }
}

// Pola obiektu w kolejności z definicji rekordu.
pub struct Row<'p, 'a> {
    p: &'p mut Pz<'a>,
    n: &'static str,
    first: bool,
    deep: usize,
}
impl Row<'_, '_> {
    // Czy następny klucz to `f`. Jeśli tak, czytnik stoi już za dwukropkiem.
    #[inline(always)]
    fn at(&mut self, f: &str) -> Result<bool, No> {
        let (p, n) = (&mut *self.p, f.len());
        let i = p.i;
        if !p.more(b'}', self.first)? {
            p.i = i;
            return Ok(false);
        }
        let yes = match p.b.get(p.i..p.i + n + 3) {
            Some(k) if k[0] == b'"' && k[1..n + 1] == *f.as_bytes() && k[n + 1] == b'"' && k[n + 2] == b':' => {
                p.i += n + 3;
                true
            }
            _ => p.key()? == f,
        };
        if yes { self.first = false } else { p.i = i }
        Ok(yes)
    }
    pub fn field<X: Val>(&mut self, f: &str, d: &(&'static str, T)) -> Result<X, No> {
        if self.at(f)? {
            // Gdy wartość nie pasuje, ten sam klucz może się jeszcze powtórzyć, a liczy się ostatni.
            self.p.typed(&d.1, self.deep + 1).map_err(|_| No::Unsure)
        } else {
            Ok(X::fv(no_field(self.n, d.0, &d.1, self.p.max == DB_DEPTH)?)?)
        }
    }
    // Pole typu Int, Bool albo String. `ok` sprawdza warunki jego typu.
    #[inline(always)]
    pub fn plain<X: Val>(&mut self, f: &str, ok: impl FnOnce(&X) -> bool) -> Result<X, No> {
        if self.at(f)? {
            if let Some(x) = X::plain(self.p) {
                if ok(&x) {
                    return Ok(x);
                }
            }
        }
        Err(No::Unsure)
    }
    // Pole nieznane, powtórzone albo w innej kolejności rozstrzyga from_json.
    pub fn end(self) -> Result<(), No> {
        if self.p.more(b'}', self.first)? { Err(No::Unsure) } else { Ok(()) }
    }
}
// Rekord typu d: pola i miejsce, z którego się je czyta.
pub fn row<'p, 'a, 'd>(p: &'p mut Pz<'a>, d: &'d Ty, deep: usize) -> Result<(&'d Fields, Row<'p, 'a>), No> {
    match d {
        Ty::Rec(n, fs) if p.peek() == Some(b'{') => {
            p.open(deep)?;
            Ok((fs, Row { p, n, first: true, deep }))
        }
        _ => Err(No::Unsure),
    }
}
// Wartość typu d z JSON-a.
fn from_text<X: Val>(d: &Ty, t: &str, max: usize) -> Result<X, Ctl> {
    let mut p = Pz::new(t, max);
    if let Ok(x) = p.typed(d, 0) {
        if p.peek().is_none() {
            return Ok(x);
        }
    }
    X::fv(from_json(d, &Pz::new(t, max).all()?, false, max == DB_DEPTH)?)
}

// Same cyfry szesnastkowe: from_str_radix wziąłby też znak +.
fn hex_num(x: &str) -> Option<u32> {
    if x.bytes().all(|c| c.is_ascii_hexdigit()) { u32::from_str_radix(x, 16).ok() } else { None }
}

// Tekst z adresu: %XX to bajt, a w formularzu (`form`) + to spacja.
fn pct_decode(x: &str, form: bool) -> Option<String> {
    let b = x.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' if form => out.push(b' '),
            b'%' => {
                out.push(hex_num(x.get(i + 1..i + 3)?)? as u8);
                i += 2;
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8(out).ok()
}

// Bajty, których `keep` nie przepuszcza, idą jako %XX.
#[cfg(not(sowa_mini))]
fn pct_into(out: &mut String, x: &str, keep: impl Fn(u8) -> bool) {
    for b in x.bytes() {
        if keep(b) { out.push(b as char) } else { let _ = write!(out, "%{:02X}", b); }
    }
}

// buyer_name=Firma&lines[0].name=Usługa → {buyer_name: "Firma", lines: {"0": {name: "Usługa"}}}
pub fn form_parse(s: &str) -> Result<J, Ctl> {
    // Bez tego zwykły tekst pasowałby do każdego rekordu, w którym żadne pole nie jest wymagane.
    if !s.is_empty() && !s.contains('=') {
        return terr(tr("the text is neither JSON nor a form", "tekst nie jest JSON-em ani formularzem"));
    }
    let decode = |x: &str| pct_decode(x, true).map_or_else(|| terr(tr("invalid form encoding", "niepoprawne kodowanie formularza")), Ok);
    let mut rows = vec![];
    for pair in s.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        rows.push((decode(k)?, decode(v)?));
    }
    let rows: Vec<FormRow> = rows.iter().map(|(k, v)| (form_path(k), v.as_str())).filter(|r| !r.0.is_empty()).collect();
    if rows.iter().any(|r| r.0.len() > JSON_DEPTH) {
        return terr(t!("the form has more than {} levels of nesting", "formularz ma więcej niż {} poziomów zagnieżdżenia", JSON_DEPTH));
    }
    Ok(form_tree(rows.iter().collect(), 0))
}
// Klucz podzielony na części i wartość.
type FormRow<'a> = (Vec<&'a str>, &'a str);
// lines[0].name → lines, 0, name
fn form_path(key: &str) -> Vec<&str> {
    let b = key.as_bytes();
    let (mut path, mut st) = (vec![], 0);
    for i in 0..=b.len() {
        if i < b.len() && !matches!(b[i], b'.' | b'[' | b']') {
            continue;
        }
        let part = &key[st..i];
        // [01] to ten sam element listy co [1].
        let index = st > 0 && b[st - 1] == b'[' && b.get(i) == Some(&b']') && part.bytes().all(|c| c.is_ascii_digit());
        if !part.is_empty() {
            path.push(match part.trim_start_matches('0') {
                "" if index => "0",
                n if index => n,
                _ => part,
            });
        }
        st = i + 1;
    }
    path
}
// Obiekt z wierszy, których klucze mają taki sam początek długości `deep`. Późniejszy wiersz jest ważniejszy:
// a=1&a.b=2 to obiekt z polem b, a a.b=2&a=1 to tekst.
fn form_tree<'a>(rows: Vec<&'a FormRow<'a>>, deep: usize) -> J {
    let last = |r: &FormRow| r.0.len() == deep + 1;
    let mut fields: Vec<(&str, Vec<&FormRow>)> = vec![];
    // Indeks nazw jest potrzebny dopiero przy wielu polach.
    let (many, mut at) = (rows.len() > 16, Names::new());
    for r in rows {
        let k = r.0[deep];
        let i = if many { at.get(k).copied() } else { fields.iter().position(|f| f.0 == k) };
        let i = i.unwrap_or(fields.len());
        if i == fields.len() {
            fields.push((k, vec![]));
            if many {
                at.insert(k, i);
            }
        }
        let same = &mut fields[i].1;
        if last(r) || same.last().is_some_and(|x| last(x)) {
            same.clear();
        }
        same.push(r);
    }
    drop(at);
    let value = |same: Vec<&'a FormRow<'a>>| if last(same[0]) { J::Str(same[0].1.to_string()) } else { form_tree(same, deep + 1) };
    J::Obj(fields.into_iter().map(|(k, same)| (k.to_string(), value(same))).collect())
}

// Lista z JSON-a to tylko `[...]`, więc `{}` w odpowiedzi z błędem nie wygląda jak brak danych. Lista z formularza
// to obiekt z kluczami 0, 1, ...
fn as_array(j: &J, form: bool) -> Option<Vec<&J>> {
    match j {
        J::Arr(a) => Some(a.iter().collect()),
        J::Obj(kv) if form => {
            if !kv.iter().all(|(k, _)| !k.is_empty() && k.bytes().all(|b| b.is_ascii_digit())) {
                return None;
            }
            let mut ks: Vec<(u64, &J)> = kv.iter().map(|(k, v)| (k.parse::<u64>().unwrap_or(u64::MAX), v)).collect();
            ks.sort_by_key(|(k, _)| *k);
            Some(ks.into_iter().map(|(_, v)| v).collect())
        }
        _ => None,
    }
}

fn j_any(j: &J) -> V {
    match j {
        J::Null => V::Unit,
        J::Bool(b) => V::Bool(*b),
        J::Num(t) => t.parse::<i64>().map(V::Int).unwrap_or_else(|_| dec_lit(t)),
        J::Str(x) => s(x),
        J::Arr(a) => list(a.iter().map(j_any).collect()),
        J::Obj(_) => V::Unit,
    }
}

// Czy typ dopuszcza wariant bez danych.
fn allows(d: &Ty, var: &str) -> Result<bool, Ctl> {
    Ok(match d {
        Ty::Var(n) => *n == var,
        Ty::Ref(n, t) => allows(known(n, t)?, var)?,
        Ty::Named(_, t) | Ty::Refine(t, ..) => allows(t, var)?,
        Ty::Union(a) => {
            for t in a {
                if allows(t, var)? {
                    return Ok(true);
                }
            }
            false
        }
        _ => false,
    })
}

// Pole, którego nie ma w danych, to NoField albo NoValue, jeśli typ je dopuszcza, a inaczej błąd. Lista jest wtedy
// pusta (`no_list`) tylko w formularzu, który pustej listy nie umie zapisać, i we własnej bazie, gdzie rekord mógł
// powstać przed dodaniem pola.
fn no_field(n: &str, f: &str, d: &Ty, no_list: bool) -> R {
    if allows(d, NO_FIELD)? {
        Ok(vsing(NO_FIELD))
    } else if allows(d, NO_VALUE)? {
        Ok(vsing(NO_VALUE))
    } else if no_list && target_list(d) {
        conform_s(d, list(vec![]), f)
    } else {
        terr(t!("{}: missing field {}", "{}: brak pola {}", n, f))
    }
}

struct Read {
    // Dane z formularza, gdzie liczby przychodzą jako tekst.
    form: bool,
    // Brak pola z listą to pusta lista (no_field).
    no_list: bool,
    // Obiekty i listy czytane już jako unia kilku typów; None: żaden nie pasował. Przy type A z polem
    // n: A | B i takim samym type B do tego samego obiektu prowadzi wiele dróg i bez tej pamięci każdy
    // poziom podwajałby pracę.
    seen: RefCell<BTreeMap<(*const Ty, *const J), Option<V>>>,
}

fn from_json(d: &Ty, j: &J, form: bool, no_list: bool) -> R {
    read(d, j, &Read { form, no_list, seen: RefCell::default() })
}
fn read(d: &Ty, j: &J, how: &Read) -> R {
    let fields = |n: &str, fs: &Fields| -> Result<Vec<_>, Ctl> {
        fs.iter().map(|(f, fd)| Ok((*f, j.get(f).map_or_else(|| no_field(n, f, fd, how.no_list), |x| read(fd, x, how))?))).collect()
    };
    let bad = || -> R { terr(t!("the data does not fit {}: {}", "dane nie pasują do {}: {}", tname(d), j_text(j))) };
    match d {
        Ty::Any => Ok(j_any(j)),
        Ty::Prim(p) => {
            let text = match j {
                J::Num(t) => Some(t.as_str()),
                J::Str(t) if how.form => Some(t.as_str()),
                _ => None,
            };
            match p {
                P::Int => match text {
                    Some(t) if !t.is_empty() && t.strip_prefix('-').unwrap_or(t).bytes().all(|b| b.is_ascii_digit()) && t != "-" => {
                        int(t.parse::<i64>().ok())
                    }
                    _ => bad(),
                },
                P::Money => match j {
                    J::Num(t) | J::Str(t) => dec(t),
                    _ => bad(),
                },
                P::String => match j {
                    J::Str(t) => Ok(s(t)),
                    _ => bad(),
                },
                P::Bool => match j {
                    J::Bool(b) => Ok(V::Bool(*b)),
                    _ => bad(),
                },
                P::Date => match j {
                    J::Str(t) => parse_date(t),
                    _ => bad(),
                },
                P::DateTime => match j {
                    J::Str(t) => parse_dt(t),
                    _ => bad(),
                },
                P::Float => match text.and_then(|t| float_of(t.trim())) {
                    Some(x) => float(x),
                    None => bad(),
                },
                P::Html | P::Bytes => bad(),
            }
        }
        Ty::Map(k, e) => {
            let J::Obj(kv) = j else { return bad() };
            if !kv.is_empty() && !text_key(k)? {
                return terr(t!("{}, found {}", "{}, a jest {}", json_key(), tname(k)));
            }
            let mut m = MapV::default();
            for (a, x) in kv {
                m.put(conform_s(k, s(a), "")?, read(e, x, how)?);
            }
            Ok(V::Map(Rc::new(m)))
        }
        Ty::List(e) => {
            let Some(a) = as_array(j, how.form) else { return bad() };
            let mut out = Vec::with_capacity(a.len());
            for x in a {
                out.push(read(e, x, how)?);
            }
            Ok(list(out))
        }
        Ty::Ref(n, t) => read(known(n, t)?, j, how),
        Ty::Named(_, t) => read(t, j, how),
        Ty::Refine(b, ..) => {
            let x = read(b, j, how)?;
            conform_s(d, x, "")
        }
        Ty::Rec(n, fs) => {
            if !matches!(j, J::Obj(_)) {
                return bad();
            }
            mk(n, fields(n, fs)?)
        }
        Ty::Var(n) if *n == NO_VALUE => match j {
            J::Null => Ok(vsing(n)),
            _ => bad(),
        },
        Ty::Var(n) if *n == NO_FIELD => bad(),
        Ty::Var(n) => {
            let Some(fs) = vfields(n) else {
                return match j {
                    J::Str(t) if t == own_name(n) => Ok(vsing(n)),
                    _ => bad(),
                };
            };
            match j.get("$v") {
                Some(J::Str(t)) if t == own_name(n) => {}
                _ => return bad(),
            }
            mkv(n, fields(n, &fs)?)
        }
        Ty::Union(a) => {
            // Wariant rozpoznaje $v, więc drugą drogę daje dopiero drugi typ, który nie jest wariantem.
            let many = matches!(j, J::Obj(_) | J::Arr(_)) && a.iter().filter(|t| !matches!(***t, Ty::Var(_))).count() > 1;
            let at = (d as *const Ty, j as *const J);
            let seen = if many { how.seen.borrow().get(&at).cloned() } else { None };
            if let Some(x) = seen {
                return x.map_or_else(bad, Ok);
            }
            let mut out = None;
            for t in a {
                match read(t, j, how) {
                    Err(e) if e.misfit() => continue,
                    r => {
                        out = Some(r?);
                        break;
                    }
                }
            }
            if many {
                how.seen.borrow_mut().insert(at, out.clone());
            }
            out.map_or_else(bad, Ok)
        }
        Ty::Cap(_) => bad(),
    }
}

// ---------- wyrażenia regularne ----------

// Znaki, ., klasy [...] z zakresami i negacją, \d \w \s (i wielkie), kotwice ^ $, grupy (...) z |,
// kwantyfikatory ? * + {n} {n,} {n,m}.
#[derive(Clone)]
enum Cl {
    R(char, char),
    D(bool),
    W(bool),
    Sp(bool),
}
#[derive(Clone)]
enum Node {
    Ch(char),
    Any,
    Class(Vec<Cl>, bool),
    Start,
    End,
    Group(Vec<Vec<Piece>>),
}
#[derive(Clone)]
struct Piece {
    node: Rc<Node>,
    // Które znaki ASCII przyjmuje. Liczy się raz, także gdy powtórzenia dają wiele kopii.
    ascii: u128,
    min: usize,
    max: usize,
}

// Wyrażenie jako automat: czyta tekst raz, znak po znaku, i pamięta zbiór miejsc wyrażenia, w których
// może być. Czas rośnie więc liniowo z tekstem, a stos wcale. Silnik z nawrotami przy wyrażeniu
// ^([a-z0-9]+[.-]?)+@[a-z]+$ liczył 30 znaków od obcego klienta przez 30 s. Zbiór to `words` liczb
// po 64 bity, po jednym bicie na miejsce, które czyta znak.
#[derive(Default)]
pub struct Regex {
    words: usize,
    // Co czyta każde miejsce, a dla znaków ASCII także gotowe zbiory miejsc, które je przyjmują.
    eats: Vec<Rc<Node>>,
    ascii: Vec<u64>,
    // Dokąd można przejść po każdym miejscu, a na początku [w środku tekstu, na początku tekstu].
    next: Vec<u64>,
    first: [Vec<u64>; 2],
    // Miejsca, po których wyrażenie już pasuje: zawsze i tylko na końcu tekstu.
    done: [Vec<u64>; 2],
    // Czy pasuje bez czytania znaku: [na początku tekstu][na końcu tekstu].
    empty: [[bool; 2]; 2],
}

// Krok wyrażenia, który nie jest jeszcze zbiorem. Po Eat, Start i End następny jest kolejny krok.
enum Op {
    Eat(usize),
    Start,
    End,
    Fork(usize, usize),
    Jump(usize),
    Fail,
    Done,
}

// Najdłuższe wyrażenie po rozpisaniu powtórzeń ({3} to trzy kopie) i najgłębsze nawiasy.
const MAX_REGEX: usize = 10_000;
const MAX_GROUPS: usize = 200;

fn is_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}
fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}
fn cl_match(c: char, it: &Cl) -> bool {
    match it {
        Cl::R(a, b) => *a <= c && c <= *b,
        Cl::D(n) => c.is_ascii_digit() != *n,
        Cl::W(n) => is_word(c) != *n,
        Cl::Sp(n) => is_space(c) != *n,
    }
}

impl Regex {
    pub fn new(src: &str) -> Result<Regex, String> {
        let cs: Vec<char> = src.chars().collect();
        let mut i = 0;
        let alts = Self::alts(&cs, &mut i, 0)?;
        if i != cs.len() {
            return Err(t!("invalid pattern {}", "niepoprawne wyrażenie {}", src));
        }
        if regex_size(&alts) > MAX_REGEX {
            return Err(t!("pattern {} is too long: with its repetitions written out it has over {} characters",
                "za długie wyrażenie {}: po rozpisaniu powtórzeń ma ponad {} znaków", src, MAX_REGEX));
        }
        let (mut ops, mut eats) = (vec![], vec![]);
        put_alts(&alts, &mut ops, &mut eats);
        ops.push(Op::Done);
        Ok(Self::automaton(&ops, eats))
    }
    fn automaton(ops: &[Op], eats: Vec<&Piece>) -> Regex {
        // Długość zbioru znana przy kompilacji daje szybszą pętlę, więc są tylko trzy długości.
        let words = match eats.len() {
            0..=64 => 1,
            65..=256 => 4,
            _ => MAX_REGEX.div_ceil(64),
        };
        let mut r = Regex { words, ..Default::default() };
        let mut seen = vec![0; ops.len()];
        let mut turn = 0;
        // Miejsca, do których da się dojść od kroku `from` bez czytania znaku, i czy to już koniec.
        let mut reach = |from: usize, start: bool, end: bool| {
            let mut to = vec![0u64; words];
            let (mut ok, mut left) = (false, vec![from]);
            turn += 1;
            while let Some(at) = left.pop() {
                if std::mem::replace(&mut seen[at], turn) == turn {
                    continue;
                }
                match ops[at] {
                    Op::Eat(n) => to[n / 64] |= 1 << (n % 64),
                    Op::Start if !start => {}
                    Op::End if !end => {}
                    Op::Start | Op::End => left.push(at + 1),
                    Op::Fork(a, b) => left.extend([b, a]),
                    Op::Jump(a) => left.push(a),
                    Op::Fail => {}
                    Op::Done => ok = true,
                }
            }
            (to, ok)
        };
        for start in [false, true] {
            r.first[start as usize] = reach(0, start, false).0;
            for end in [false, true] {
                r.empty[start as usize][end as usize] = reach(0, start, end).1;
            }
        }
        r.done = [vec![0; words], vec![0; words]];
        for (at, op) in ops.iter().enumerate() {
            if let Op::Eat(n) = op {
                let (to, ok) = reach(at + 1, false, false);
                r.next.extend(to);
                for (end, ok) in [ok, reach(at + 1, false, true).1].into_iter().enumerate() {
                    r.done[end][n / 64] |= (ok as u64) << (n % 64);
                }
            }
        }
        r.ascii = vec![0; 128 * words];
        for (n, p) in eats.iter().enumerate() {
            let mut left = p.ascii;
            while left != 0 {
                r.ascii[left.trailing_zeros() as usize * words + n / 64] |= 1 << (n % 64);
                left &= left - 1;
            }
        }
        r.eats = eats.into_iter().map(|p| p.node.clone()).collect();
        r
    }
    // Ile bajtów zajmuje wyrażenie zrobione z `src`, z zapasem. Znak z `src` to najwyżej jeden Node w Rc.
    fn bytes(&self, src: &str) -> usize {
        const CHAR: usize = std::mem::size_of::<Node>() + 2 * std::mem::size_of::<usize>();
        (self.next.len() + self.ascii.len() + self.eats.len() + 4 * self.words) * 8 + src.len() * (CHAR + 1) + std::mem::size_of::<Regex>()
    }
    fn esc(c: char) -> Option<Cl> {
        match c {
            'd' => Some(Cl::D(false)),
            'D' => Some(Cl::D(true)),
            'w' => Some(Cl::W(false)),
            'W' => Some(Cl::W(true)),
            's' => Some(Cl::Sp(false)),
            'S' => Some(Cl::Sp(true)),
            _ => None,
        }
    }
    fn lit_esc(c: char) -> char {
        match c {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            c => c,
        }
    }
    fn alts(cs: &[char], i: &mut usize, depth: usize) -> Result<Vec<Vec<Piece>>, String> {
        let mut alts = vec![vec![]];
        while *i < cs.len() {
            let c = cs[*i];
            let node = match c {
                '|' => {
                    *i += 1;
                    alts.push(vec![]);
                    continue;
                }
                ')' => break,
                '(' => {
                    *i += 1;
                    if cs.get(*i) == Some(&'?') && cs.get(*i + 1) == Some(&':') {
                        *i += 2;
                    }
                    if depth == MAX_GROUPS {
                        return Err(t!("the pattern has over {} groups inside one another", "wyrażenie ma ponad {} nawiasów jeden w drugim", MAX_GROUPS));
                    }
                    let g = Self::alts(cs, i, depth + 1)?;
                    if cs.get(*i) != Some(&')') {
                        return Err(tr("missing )", "brak )").into());
                    }
                    *i += 1;
                    Node::Group(g)
                }
                '[' => {
                    *i += 1;
                    let negd = cs.get(*i) == Some(&'^');
                    if negd {
                        *i += 1;
                    }
                    let mut items = vec![];
                    let mut first = true;
                    loop {
                        let Some(&c) = cs.get(*i) else { return Err(tr("missing ]", "brak ]").into()) };
                        if c == ']' && !first {
                            *i += 1;
                            break;
                        }
                        first = false;
                        let lo = if c == '\\' {
                            *i += 1;
                            let e = *cs.get(*i).ok_or(tr("bad \\", "zły \\"))?;
                            *i += 1;
                            if let Some(cl) = Self::esc(e) {
                                items.push(cl);
                                continue;
                            }
                            Self::lit_esc(e)
                        } else {
                            *i += 1;
                            c
                        };
                        if cs.get(*i) == Some(&'-') && cs.get(*i + 1).is_some_and(|c| *c != ']') {
                            let mut hi = cs[*i + 1];
                            *i += 2;
                            if hi == '\\' {
                                hi = Self::lit_esc(*cs.get(*i).ok_or(tr("bad \\", "zły \\"))?);
                                *i += 1;
                            }
                            items.push(Cl::R(lo, hi));
                        } else {
                            items.push(Cl::R(lo, lo));
                        }
                    }
                    Node::Class(items, negd)
                }
                '\\' => {
                    let e = *cs.get(*i + 1).ok_or(tr("bad \\", "zły \\"))?;
                    *i += 2;
                    match Self::esc(e) {
                        Some(cl) => Node::Class(vec![cl], false),
                        None => Node::Ch(Self::lit_esc(e)),
                    }
                }
                '.' => {
                    *i += 1;
                    Node::Any
                }
                '^' => {
                    *i += 1;
                    Node::Start
                }
                '$' => {
                    *i += 1;
                    Node::End
                }
                c => {
                    *i += 1;
                    Node::Ch(c)
                }
            };
            let (mut min, mut max) = (1, 1);
            match cs.get(*i) {
                Some('?') => {
                    (min, max) = (0, 1);
                    *i += 1;
                }
                Some('*') => {
                    (min, max) = (0, usize::MAX);
                    *i += 1;
                }
                Some('+') => {
                    (min, max) = (1, usize::MAX);
                    *i += 1;
                }
                Some('{') => {
                    let mut j = *i + 1;
                    let num = |j: &mut usize| {
                        let st = *j;
                        while *j < cs.len() && cs[*j].is_ascii_digit() {
                            *j += 1;
                        }
                        cs[st..*j].iter().collect::<String>().parse::<usize>().ok()
                    };
                    if let Some(a) = num(&mut j) {
                        let b = if cs.get(j) == Some(&',') {
                            j += 1;
                            num(&mut j).unwrap_or(usize::MAX)
                        } else {
                            a
                        };
                        if cs.get(j) == Some(&'}') {
                            (min, max) = (a, b);
                            *i = j + 1;
                        }
                    }
                }
                _ => {}
            }
            if *i < cs.len() && cs[*i] == '?' && (min, max) != (1, 1) {
                *i += 1;
            }
            let ascii = (0..128u8).filter(|c| eats_char(&node, *c as char)).fold(0, |s, c| s | 1 << c);
            alts.last_mut().unwrap().push(Piece { node: Rc::new(node), ascii, min, max });
        }
        Ok(alts)
    }

    pub fn test(&self, s: &str) -> bool {
        match self.words {
            // Regex::default() nie pasuje do niczego.
            0 => false,
            1 => self.find::<1>(s),
            4 => self.find::<4>(s),
            _ => self.find::<{ MAX_REGEX.div_ceil(64) }>(s),
        }
    }
    fn find<const W: usize>(&self, s: &str) -> bool {
        if s.is_ascii() {
            return self.run::<W>(s.bytes().map(|b| b as char));
        }
        self.run::<W>(s.chars())
    }
    fn run<const W: usize>(&self, s: impl Iterator<Item = char>) -> bool {
        let set = |v: &[u64], n: usize| -> [u64; W] { v[n * W..(n + 1) * W].try_into().unwrap() };
        let common = |a: &[u64; W], b: &[u64; W]| (0..W).any(|w| a[w] & b[w] != 0);
        let (again, [done, at_end]) = (set(&self.first[0], 0), [set(&self.done[0], 0), set(&self.done[1], 0)]);
        if self.empty[1][0] {
            return true;
        }
        // `may` to miejsca, które mogą przeczytać następny znak, a `here` to te, które przeczytały ostatni.
        let (mut may, mut here, mut start) = (set(&self.first[1], 0), [0; W], true);
        for c in s {
            start = false;
            if c.is_ascii() {
                let eat = set(&self.ascii, c as usize);
                (0..W).for_each(|w| here[w] = may[w] & eat[w]);
            } else {
                here = [0; W];
                places(&may, |n| here[n / 64] |= (eats_char(&self.eats[n], c) as u64) << (n % 64));
            }
            if common(&here, &done) {
                return true;
            }
            // Wyrażenie może zacząć się też od następnego znaku, chyba że zaczyna się od ^.
            may = again;
            places(&here, |n| {
                let to = &self.next[n * W..(n + 1) * W];
                (0..W).for_each(|w| may[w] |= to[w]);
            });
            if may == [0; W] && here == [0; W] {
                break;
            }
        }
        self.empty[start as usize][1] || common(&here, &at_end)
    }
}

fn places<const W: usize>(set: &[u64; W], mut f: impl FnMut(usize)) {
    for (w, bits) in set.iter().enumerate() {
        let mut bits = *bits;
        while bits != 0 {
            f(w * 64 + bits.trailing_zeros() as usize);
            bits &= bits - 1;
        }
    }
}
fn eats_char(n: &Node, c: char) -> bool {
    match n {
        Node::Ch(x) => *x == c,
        Node::Any => !matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}'),
        Node::Class(items, negd) => items.iter().any(|it| cl_match(c, it)) != *negd,
        Node::Start | Node::End | Node::Group(_) => false,
    }
}

// Ile kopii elementu trzeba rozpisać. Ostatnią z powtórzeń bez końca czyta się w kółko.
fn regex_copies(p: &Piece) -> usize {
    if p.max == usize::MAX { p.min.max(1) } else { p.max }
}
fn regex_size(alts: &[Vec<Piece>]) -> usize {
    let piece = |p: &Piece| match &*p.node {
        Node::Group(g) => regex_size(g).saturating_add(1).saturating_mul(regex_copies(p)),
        _ => regex_copies(p),
    };
    alts.iter().flat_map(|a| a.iter().map(piece).chain([1])).fold(0, usize::saturating_add)
}
fn put_alts<'a>(alts: &'a [Vec<Piece>], ops: &mut Vec<Op>, eats: &mut Vec<&'a Piece>) {
    let mut ends = vec![];
    for (i, a) in alts.iter().enumerate() {
        let fork = ops.len();
        if i + 1 < alts.len() {
            ops.push(Op::Fail);
        }
        for p in a {
            put_piece(p, ops, eats);
        }
        if i + 1 < alts.len() {
            ends.push(ops.len());
            ops.push(Op::Fail);
            ops[fork] = Op::Fork(fork + 1, ops.len());
        }
    }
    for at in ends {
        ops[at] = Op::Jump(ops.len());
    }
}
fn put_piece<'a>(p: &'a Piece, ops: &mut Vec<Op>, eats: &mut Vec<&'a Piece>) {
    if p.max < p.min {
        return ops.push(Op::Fail);
    }
    let mut skips = vec![];
    for i in 0..regex_copies(p) {
        if i >= p.min {
            skips.push(ops.len());
            ops.push(Op::Fail);
        }
        let from = ops.len();
        match &*p.node {
            Node::Group(g) => put_alts(g, ops, eats),
            Node::Start => ops.push(Op::Start),
            Node::End => ops.push(Op::End),
            _ => {
                ops.push(Op::Eat(eats.len()));
                eats.push(p);
            }
        }
        if p.max == usize::MAX && i + 1 == regex_copies(p) {
            ops.push(Op::Fork(from, ops.len() + 1));
        }
    }
    for at in skips {
        ops[at] = Op::Fork(at + 1, ops.len());
    }
}

thread_local! {
    static REGEXES: RefCell<Names<'static, Rc<Regex>>> = RefCell::new(Names::new());
    static REGEXES_SIZE: Cell<usize> = const { Cell::new(0) };
}
fn regex(src: &str) -> Result<Rc<Regex>, Ctl> {
    if let Some(r) = REGEXES.with(|m| m.borrow().get(src).cloned()) {
        return Ok(r);
    }
    let r = Rc::new(Regex::new(src).map_err(Ctl::Type)?);
    // Wyrażenie może zależeć od danych od klienta, więc zapamiętane zajmują najwyżej 32 MB.
    let size = REGEXES_SIZE.get() + r.bytes(src);
    if size <= 32 << 20 {
        REGEXES_SIZE.set(size);
        REGEXES.with(|m| m.borrow_mut().insert(src.to_string().leak(), r.clone()));
    }
    Ok(r)
}

// ---------- funkcje wbudowane ----------

fn st(x: &V, f: &str) -> Result<Str, Ctl> {
    match x {
        V::Str(s) => Ok(s.clone()),
        _ => terr(t!("{}: expected String, found {}", "{}: oczekiwano String, jest {}", f, show(x))),
    }
}
pub fn only_digits(t: &str) -> bool {
    !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit())
}

pub fn b_segments(p: V) -> R {
    let p = st(&p, "segments")?;
    Ok(list(p.split('/').filter(|x| !x.is_empty()).map(|x| V::Str(p.part(x))).collect()))
}
pub fn b_parse_int(x: V) -> R {
    Ok(parse_(&st(&x, "parse_int")?).map_or_else(|| vsing("NotANumber"), V::Int))
}
pub fn b_parse_ints(x: V) -> R {
    Ok(ints_(&st(&x, "parse_ints")?).map_or_else(|| vsing("NotANumber"), |xs| list(xs.into_iter().map(V::Int).collect())))
}
// Liczby rozdzielone odstępami i końcami wierszy. None: któreś słowo nie jest liczbą dla parse_.
pub fn ints_(t: &str) -> Option<Vec<i64>> {
    let b = t.as_bytes();
    let space = |i: usize| matches!(b[i], b' ' | b'\n' | b'\r' | b'\t');
    let (mut out, mut i) = (Vec::new(), 0);
    loop {
        while i < b.len() && space(i) {
            i += 1;
        }
        if i == b.len() {
            return Some(out);
        }
        let start = i;
        i += (b[i] == b'-') as usize;
        let (from, mut n) = (i, 0);
        // Do 15 cyfr mieści się w Int.
        while i < b.len() && i - from < 15 && b[i].is_ascii_digit() {
            n = n * 10 + (b[i] - b'0') as i64;
            i += 1;
        }
        if i == from || i < b.len() && !space(i) {
            // Dłuższa liczba, inny odstęp albo nie liczba: resztę czyta po słowie parse_.
            for w in t[start..].split_whitespace() {
                out.push(parse_(w)?);
            }
            return Some(out);
        }
        out.push(if from > start { -n } else { n });
    }
}
pub fn parse_(t: &str) -> Option<i64> {
    let digits = t.strip_prefix('-').unwrap_or(t).as_bytes();
    // Do 15 cyfr mieści się w Int.
    if let 1..=15 = digits.len() {
        let mut n = 0;
        for d in digits {
            match d {
                b'0'..=b'9' => n = n * 10 + (d - b'0') as i64,
                _ => return parse_any(t),
            }
        }
        return Some(if digits.len() < t.len() { -n } else { n });
    }
    parse_any(t)
}
#[inline(never)]
fn parse_any(t: &str) -> Option<i64> {
    let t = t.trim();
    if !only_digits(t.strip_prefix('-').unwrap_or(t)) {
        return None;
    }
    t.parse().ok().filter(|n| (-MAX_SAFE..=MAX_SAFE).contains(n))
}
pub fn b_parse_money(x: V) -> R {
    let t = st(&x, "parse_money")?;
    let t = t.trim().replacen(',', ".", 1);
    let body = t.strip_prefix('-').unwrap_or(&t);
    let ok = match body.split_once('.') {
        Some((a, b)) => only_digits(a) && only_digits(b),
        None => only_digits(body),
    };
    if !ok {
        return Ok(vsing("NotANumber"));
    }
    // Zapis jest już sprawdzony, więc błąd to tylko kwota poza zakresem.
    Ok(dec(&t).unwrap_or_else(|_| vsing("NotANumber")))
}
pub fn b_parse_date(x: V) -> R {
    Ok(parse_date(st(&x, "parse_date")?.trim()).unwrap_or_else(|_| vsing("NotADate")))
}
pub fn b_to_string(x: V) -> R {
    Ok(s(&disp(&x)))
}
pub fn text_json(t: &str) -> Str {
    Str::new(&js_quote(t))
}
pub fn b_to_json(x: V) -> R {
    Ok(s(&json(&x)?))
}
pub fn b_round(x: V, places: V) -> R {
    match (&x, &places) {
        (V::Dec(m), V::Int(p)) => Ok(V::Dec(round_dec(*m, *p))),
        (V::Float(x), V::Int(p)) => fround(*x, *p),
        _ => Ok(x),
    }
}
pub fn b_sum(xs: V) -> R {
    let xs = iter_(xs)?;
    let mut acc = V::Int(0);
    for x in xs.iter() {
        acc = match (&acc, x) {
            (V::Float(a), V::Float(b)) => V::Float(fadd(*a, *b)?),
            _ => add(acc, x.clone())?,
        };
    }
    Ok(acc)
}
pub fn b_distinct(xs: V) -> R {
    let xs = iter_(xs)?;
    let mut out: Vec<V> = vec![];
    for x in xs.iter() {
        if !out.iter().any(|y| eq(x, y)) {
            out.push(x.clone());
        }
    }
    Ok(list(out))
}
pub fn b_sort_by(xs: V, f: V) -> R {
    Ok(V::List(lsort_v(iter_(xs)?, |x| apply(&f, x.clone()))?))
}
pub fn b_len(x: V) -> R {
    match &x {
        V::Str(t) => Ok(V::Int(t.chars().count() as i64)),
        V::List(xs) => Ok(V::Int(xs.len() as i64)),
        V::Map(m) => Ok(V::Int(m.len() as i64)),
        V::Bytes(b) => Ok(V::Int(b.len() as i64)),
        _ => terr(t!("len works on a text, list, map or bytes, not on {}", "len działa na tekście, liście, słowniku i bajtach, a dostał {}", show(&x))),
    }
}
pub fn b_at(xs: V, i: V) -> R {
    if let (V::Bytes(b), V::Int(i)) = (&xs, &i) {
        return Ok(V::Int(byte_at(b, *i)?));
    }
    let (V::List(xs), V::Int(i)) = (&xs, &i) else { return terr(t!("at works on a list and an index, not on {} and {}", "at działa na liście i indeksie, a dostał {} i {}", show(&xs), show(&i))) };
    match xs.get(index(*i)) {
        Some(x) if *i >= 0 => Ok(x.clone()),
        _ => terr(t!("at: index {} is outside a list of length {}", "at: indeks {} poza listą o długości {}", i, xs.len())),
    }
}
// Lista, której nikt inny nie trzyma, zmienia się w miejscu.
pub fn b_replace_at(xs: V, i: V, x: V) -> R {
    match (xs, i) {
        (V::Bytes(b), V::Int(i)) => match x {
            V::Int(x) => Ok(V::Bytes(bset(b, i, x)?)),
            x => terr(t!("replace_at: {} is not a number from 0 to 255", "replace_at: {} nie jest liczbą od 0 do 255", show(&x))),
        },
        (V::List(xs), V::Int(i)) => Ok(V::List(lset(xs, i, x)?)),
        (xs, i) => terr(t!("replace_at works on a list and an index, not on {} and {}", "replace_at działa na liście i indeksie, a dostał {} i {}", show(&xs), show(&i))),
    }
}
pub fn b_join(xs: V, sep: V) -> R {
    let V::List(xs) = &xs else { return terr(t!("join works on a list, not on {}", "join działa na liście, a dostał {}", show(&xs))) };
    let sep = st(&sep, "join")?;
    let mut ss = Vec::with_capacity(xs.len());
    for x in xs.iter() {
        match x {
            V::Str(t) => ss.push(t.as_str()),
            x => return st(x, "join").map(V::Str),
        }
    }
    Ok(V::Str(join_all(ss.into_iter(), &sep)))
}
pub fn b_split(x: V, sep: V) -> R {
    let (t, p) = (st(&x, "split")?, st(&sep, "split")?);
    if p.is_empty() {
        return Ok(list(t.encode_utf16().map(|u| s(&String::from_utf16_lossy(&[u]))).collect()));
    }
    Ok(list(t.split(&*p).map(|x| V::Str(t.part(x))).collect()))
}
pub fn b_chars(x: V) -> R {
    let t = st(&x, "chars")?;
    Ok(list(t.chars().map(|c| V::Str(Str::of(c))).collect()))
}
pub fn b_char(code: V) -> R {
    let V::Int(n) = code else { return terr(tr("char: expected Int", "char: oczekiwano Int")) };
    char_(n).map(V::Str)
}
pub fn b_trim(x: V) -> R {
    Ok(V::Str(trim_(&st(&x, "trim")?)))
}
// Tekst bez zmian wraca bez kopiowania.
pub fn lower_(t: &Str) -> Str {
    if !t.is_ascii() {
        return Str::from(t.to_lowercase());
    }
    if t.bytes().any(|b| b.is_ascii_uppercase()) { Str::from(t.to_ascii_lowercase()) } else { t.clone() }
}
pub fn upper_(t: &Str) -> Str {
    if !t.is_ascii() {
        return Str::from(t.to_uppercase());
    }
    if t.bytes().any(|b| b.is_ascii_lowercase()) { Str::from(t.to_ascii_uppercase()) } else { t.clone() }
}
pub fn remove_(t: &Str, p: &str) -> Str {
    if p.is_empty() || !str_contains(t, p) {
        return t.clone();
    }
    split_(t, p).text()
}
#[inline]
pub fn drop_prefix_(t: &Str, p: &str) -> Str {
    if t.starts_with(p) { t.cut(p.len(), t.len()) } else { t.clone() }
}
pub fn b_lower(x: V) -> R {
    Ok(V::Str(lower_(&st(&x, "lower")?)))
}
pub fn b_upper(x: V) -> R {
    Ok(V::Str(upper_(&st(&x, "upper")?)))
}
pub fn b_remove(x: V, part: V) -> R {
    Ok(V::Str(remove_(&st(&x, "remove")?, &st(&part, "remove")?)))
}
pub fn b_drop_prefix(x: V, p: V) -> R {
    Ok(V::Str(drop_prefix_(&st(&x, "drop_prefix")?, &st(&p, "drop_prefix")?)))
}
pub fn b_pad_left(x: V, n: V, ch: V) -> R {
    let (t, c) = (st(&x, "pad_left")?, st(&ch, "pad_left")?);
    let V::Int(n) = n else { return terr(tr("pad_left: expected Int", "pad_left: oczekiwano Int")) };
    Ok(V::Str(pad_(&t, n, &c)))
}
// Długość jest liczona w jednostkach UTF-16.
pub fn pad_(t: &Str, n: i64, c: &str) -> Str {
    let have = t.encode_utf16().count() as i64;
    if have >= n || c.is_empty() {
        return t.clone();
    }
    let k = (n - have) as usize;
    if let ([x], 0..=16) = (c.as_bytes(), k) {
        let w = [*x; 16];
        return scat(&[std::str::from_utf8(&w[..k]).unwrap(), t]);
    }
    let fill: Vec<u16> = c.encode_utf16().cycle().take(k).collect();
    scat(&[&String::from_utf16_lossy(&fill), t])
}
pub fn b_starts_with(x: V, p: V) -> R {
    Ok(V::Bool(st(&x, "starts_with")?.starts_with(&*st(&p, "starts_with")?)))
}
pub fn b_contains(x: V, part: V) -> R {
    match &x {
        V::List(xs) => Ok(V::Bool(xs.iter().any(|y| eq(y, &part)))),
        V::Map(_) => terr(tr("contains works on a text and a list; has_key(m, k) checks a map key", "contains działa na tekście i liście; klucz słownika sprawdza has_key(m, k)")),
        _ => Ok(V::Bool(str_contains(&st(&x, "contains")?, &st(&part, "contains")?))),
    }
}
pub fn b_matches(x: V, re: V) -> R {
    let t = st(&x, "matches")?;
    Ok(V::Bool(regex(&st(&re, "matches")?)?.test(&t)))
}
// matches ze stałym wyrażeniem, które kompilator już sprawdził.
pub fn matches_(t: &str, re: &Regex) -> bool {
    re.test(t)
}
pub fn regex_(src: &str) -> Regex {
    Regex::new(src).unwrap_or_default()
}
pub fn b_only_digits(x: V) -> R {
    Ok(V::Bool(only_digits(&st(&x, "only_digits")?)))
}
pub fn b_nip_checksum_ok(x: V) -> R {
    let t = st(&x, "nip_checksum_ok")?;
    let b = t.as_bytes();
    if b.len() != 10 || !only_digits(&t) {
        return Ok(V::Bool(false));
    }
    let w = [6, 5, 7, 2, 3, 4, 5, 6, 7];
    let sum: u32 = w.iter().zip(b).map(|(w, d)| w * (d - b'0') as u32).sum();
    Ok(V::Bool(sum % 11 == (b[9] - b'0') as u32))
}
// ^[^\s@]+@[^\s@]+\.[^\s@]+$
pub fn b_valid_email(x: V) -> R {
    let t = st(&x, "valid_email")?;
    if t.chars().any(is_space) {
        return Ok(V::Bool(false));
    }
    let mut parts = t.split('@');
    let (Some(local), Some(domain), None) = (parts.next(), parts.next(), parts.next()) else {
        return Ok(V::Bool(false));
    };
    let dc: Vec<char> = domain.chars().collect();
    let dot = dc.len() >= 3 && dc[1..dc.len() - 1].contains(&'.');
    Ok(V::Bool(!local.is_empty() && dot))
}

// ---------- funkcje na Float ----------

// Zapis liczby: [-]cyfry[.cyfry][e[+-]cyfry]. None także dla liczby poza zakresem.
fn float_of(t: &str) -> Option<f64> {
    // Do 15 cyfr i do 22 miejsc po kropce: obie liczby są dokładne, więc iloraz jest zaokrąglony raz, tak jak
    // w zwykłym czytaniu.
    let digits = t.strip_prefix('-').unwrap_or(t).as_bytes();
    if let Some((n, places)) = short_number(digits) {
        let x = n as f64 / POW10[places];
        return Some(if digits.len() < t.len() { 0.0 - x } else { x });
    }
    if let 1..=16 = digits.len() {
        let (mut n, mut dot) = (0u64, None);
        for (i, d) in digits.iter().enumerate() {
            match d {
                b'0'..=b'9' => n = n * 10 + (d - b'0') as u64,
                b'.' if dot.is_none() && i > 0 && i + 1 < digits.len() => dot = Some(i),
                _ => return float_any(t),
            }
        }
        if n < 1 << 53 {
            let x = n as f64 / POW10[dot.map_or(0, |i| digits.len() - 1 - i)];
            return Some(if digits.len() < t.len() { 0.0 - x } else { x });
        }
    }
    float_any(t)
}
// Liczba do 8 znaków, z cyframi po obu stronach kropki albo bez kropki: same cyfry i ile z nich jest po kropce.
// Wszystkie znaki naraz, bo długość i miejsce kropki są w każdej liczbie inne.
#[inline(always)]
fn short_number(t: &[u8]) -> Option<(u64, usize)> {
    const ONES: u64 = 0x0101_0101_0101_0101;
    let n = t.len();
    let mut x = match n {
        4..=8 => {
            let (a, b) = (t.first_chunk::<4>()?, t.last_chunk::<4>()?);
            // Ostatni znak trafia do najstarszego bajtu, a przed pierwszym są zera.
            (u32::from_le_bytes(*b) as u64) << 32 | ((u32::from_le_bytes(*a) as u64) << 32) >> (8 * (n - 4))
        }
        _ => return None,
    };
    // Najniższy bajt równy kropce. Wyżej mogą być fałszywe trafienia, ale tam druga kropka i tak nie jest cyfrą.
    let y = x ^ ONES * b'.' as u64;
    let dot = y.wrapping_sub(ONES) & !y & ONES << 7;
    let mut places = 0;
    if dot != 0 {
        let k = dot.trailing_zeros() as usize / 8;
        if k == 7 || k == 8 - n {
            return None;
        }
        places = 7 - k;
        // Cyfry sprzed kropki przesuwają się na jej miejsce.
        let low = (1u64 << (8 * k)) - 1;
        x = (x & low) << 8 | x & !low & !(0xff << (8 * k));
    }
    let empty = 8 - n + (dot != 0) as usize;
    x |= (ONES * b'0' as u64) & ((1u64 << (8 * empty)) - 1);
    x ^= ONES * b'0' as u64;
    if (x | x.wrapping_add(ONES * 0x76)) & ONES << 7 != 0 {
        return None;
    }
    x = (x * 10 + (x >> 8)) & 0x00ff_00ff_00ff_00ff;
    x = (x * 100 + (x >> 16)) & 0x0000_ffff_0000_ffff;
    x = (x * 10_000 + (x >> 32)) & 0xffff_ffff;
    Some((x, places))
}
#[rustfmt::skip]
static POW10: [f64; 17] = [1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16];
#[inline(never)]
fn float_any(t: &str) -> Option<f64> {
    let body = t.strip_prefix('-').unwrap_or(t);
    let (m, e) = match body.split_once(['e', 'E']) {
        Some((m, e)) => (m, Some(e.strip_prefix(['+', '-']).unwrap_or(e))),
        None => (body, None),
    };
    let ok = match m.split_once('.') {
        Some((a, b)) => only_digits(a) && only_digits(b),
        None => only_digits(m),
    };
    if !ok || e.is_some_and(|e| !only_digits(e)) {
        return None;
    }
    t.parse::<f64>().ok().filter(|x| x.is_finite()).map(|x| x + 0.0)
}
pub fn b_parse_float(x: V) -> R {
    Ok(float_of(st(&x, "parse_float")?.trim()).map_or_else(|| vsing("NotANumber"), V::Float))
}
pub fn float_(t: &str) -> Option<f64> {
    // Zwykle nie ma czego obcinać, a cyfra na obu końcach to wyklucza.
    match t.as_bytes() {
        [b'0'..=b'9' | b'-', .., b'0'..=b'9'] => float_of(t),
        _ => float_of(t.trim()),
    }
}
pub fn b_to_float(x: V) -> R {
    match &x {
        V::Float(_) => Ok(x),
        V::Int(n) => float(*n as f64),
        V::Dec(m) => float(dec_text(*m, 0, None).parse().unwrap_or(f64::NAN)),
        _ => terr(t!("to_float works on a number, not on {}", "to_float działa na liczbie, a dostał {}", show(&x))),
    }
}
pub fn b_to_money(x: V, places: V) -> R {
    let V::Int(p) = places else { return terr(tr("to_money: expected Int", "to_money: oczekiwano Int")) };
    match &x {
        V::Int(_) => Ok(V::Dec(dm(&x)?)),
        V::Float(f) => dec(&round_text(&float_text(*f), p.clamp(0, 20) as usize)),
        _ => terr(t!("to_money works on Int and Float, not on {}", "to_money działa na Int i Float, a dostał {}", show(&x))),
    }
}
#[inline]
pub fn ffloor(x: f64) -> Result<i64, Ctl> {
    let y = x.floor();
    if y.abs() <= MAX_SAFE as f64 { Ok(y as i64) } else { Err(floor_err(y)) }
}
#[cold]
#[inline(never)]
fn floor_err(y: f64) -> Ctl {
    Ctl::Type(t!("number out of range for Int: {}", "liczba poza zakresem Int: {}", float_text(y)))
}
pub fn b_floor(x: V) -> R {
    match &x {
        V::Int(_) => Ok(x),
        V::Dec(m) => int(i64::try_from(m.div_euclid(S)).ok()),
        V::Float(f) => ffloor(*f).map(V::Int),
        _ => terr(t!("floor works on a number, not on {}", "floor działa na liczbie, a dostał {}", show(&x))),
    }
}
pub fn b_abs(x: V) -> R {
    match x {
        V::Int(n) => Ok(V::Int(n.abs())),
        V::Dec(m) => Ok(V::Dec(m.abs())),
        V::Float(f) => float(f.abs()),
        _ => terr(t!("abs works on a number, not on {}", "abs działa na liczbie, a dostał {}", show(&x))),
    }
}
// Mniejsza i większa z dwóch liczb; z równych pierwsza.
#[inline(always)]
pub fn imin(a: i64, b: i64) -> i64 {
    if b < a { b } else { a }
}
#[inline(always)]
pub fn imax(a: i64, b: i64) -> i64 {
    if a < b { b } else { a }
}
#[inline(always)]
pub fn fmin(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
}
#[inline(always)]
pub fn fmax(a: f64, b: f64) -> f64 {
    if a < b { b } else { a }
}
pub fn b_min(a: V, b: V) -> R {
    one_of("min", a, b)
}
pub fn b_max(a: V, b: V) -> R {
    one_of("max", a, b)
}
fn one_of(name: &str, a: V, b: V) -> R {
    let max = name == "max";
    match (&a, &b) {
        (V::Int(x), V::Int(y)) => Ok(V::Int(if max { imax(*x, *y) } else { imin(*x, *y) })),
        (V::Dec(_), V::Int(_) | V::Dec(_)) | (V::Int(_), V::Dec(_)) => {
            let (x, y) = (dm(&a)?, dm(&b)?);
            Ok(V::Dec(if max { x.max(y) } else { x.min(y) }))
        }
        _ => match floats(&a, &b)? {
            Some((x, y)) => float(if max { fmax(x, y) } else { fmin(x, y) }),
            None => terr(t!("{} works on two numbers, not on {} and {}", "{} działa na dwóch liczbach, a dostał {} i {}", name, show(&a), show(&b))),
        },
    }
}
pub fn b_sqrt(x: V) -> R {
    let f = match &x {
        V::Int(n) => *n as f64,
        V::Float(f) => *f,
        _ => return terr(t!("sqrt works on Int and Float, not on {}", "sqrt działa na Int i Float, a dostał {}", show(&x))),
    };
    if f < 0.0 {
        return terr(t!("sqrt of a negative number: {}", "sqrt z liczby ujemnej: {}", show(&x)));
    }
    float(f.sqrt())
}

// ---------- Map ----------

// Wpisy leżą w kolejności dodania. Usunięty zostaje dziurą (klucz V::Unit), żeby nie przesuwać reszty,
// i znika przy przebudowie. Powyżej SMALL wpisów `t` trzyma ich numery według hasza: 0 to wolne
// miejsce, inaczej 32 bity hasza i numer + 1.
#[derive(Clone, Default)]
pub struct MapV {
    e: Vec<(V, V)>,
    t: Vec<u64>,
    holes: usize,
    seen: RefCell<Option<Seen>>,
}
const SMALL: usize = 8;

// Typ, z którym słownik jest już zgodny, i numery wpisów zmienionych od tamtej pory. Bez tego funkcja
// z parametrem Map przechodziłaby cały słownik przy każdym wywołaniu.
#[derive(Clone)]
struct Seen {
    k: T,
    v: T,
    new: Vec<usize>,
}

impl MapV {
    pub fn len(&self) -> usize {
        self.e.len() - self.holes
    }
    pub fn iter(&self) -> impl Iterator<Item = (&V, &V)> {
        self.e.iter().filter(|x| !matches!(x.0, V::Unit)).map(|(k, v)| (k, v))
    }
    // Numer wpisu z kluczem k albo miejsce w `t`, w które trafi nowy.
    #[inline]
    fn find(&self, k: &V, h: u32) -> Result<usize, usize> {
        if self.t.is_empty() {
            return self.e.iter().position(|x| key_eq(&x.0, k)).ok_or(0);
        }
        let mask = self.t.len() - 1;
        let mut i = h as usize & mask;
        loop {
            let x = self.t[i];
            if x == 0 {
                return Err(i);
            }
            let n = (x as u32).wrapping_sub(1) as usize;
            if (x >> 32) as u32 == h && key_eq(&self.e[n].0, k) {
                return Ok(n);
            }
            i = (i + 1) & mask;
        }
    }
    #[inline]
    fn hash(&self, k: &V) -> u32 {
        if self.t.is_empty() { 0 } else { key_hash(k) }
    }
    #[inline]
    pub fn get(&self, k: &V) -> Option<&V> {
        self.find(k, self.hash(k)).ok().map(|n| &self.e[n].1)
    }
    // Miejsce na wartość pod kluczem k. Nowy klucz idzie na koniec z wartością Unit.
    #[inline]
    pub fn at(&mut self, k: V) -> &mut V {
        let h = self.hash(&k);
        let n = match self.find(&k, h) {
            Ok(n) => n,
            Err(i) => {
                let n = self.e.len();
                self.e.push((k, V::Unit));
                if self.t.is_empty() {
                    if n >= SMALL {
                        self.index();
                    }
                } else {
                    self.t[i] = (h as u64) << 32 | (n as u64 + 1);
                    if n * 8 > self.t.len() * 5 {
                        self.index();
                    }
                }
                self.e.len() - 1
            }
        };
        if let Some(s) = self.seen.get_mut() {
            if s.new.len() > self.e.len() / 8 + 8 {
                *self.seen.get_mut() = None;
            } else if s.new.last() != Some(&n) {
                s.new.push(n);
            }
        }
        &mut self.e[n].1
    }
    #[inline]
    pub fn put(&mut self, k: V, v: V) {
        *self.at(k) = v;
    }
    pub fn del(&mut self, k: &V) {
        if let Ok(n) = self.find(k, self.hash(k)) {
            self.e[n] = (V::Unit, V::Unit);
            self.holes += 1;
            if self.t.is_empty() || self.holes * 2 > self.e.len() {
                self.index();
            }
        }
    }
    // Usuwa dziury i układa `t` od nowa.
    fn index(&mut self) {
        let mut old = std::mem::take(&mut self.t);
        if self.holes > 0 {
            self.e.retain(|x| !matches!(x.0, V::Unit));
            self.holes = 0;
            *self.seen.get_mut() = None;
            old.clear();
        }
        if self.e.len() <= SMALL {
            return;
        }
        assert!(self.e.len() < u32::MAX as usize, "{}", tr("the map has too many entries", "słownik ma za dużo wpisów"));
        let mut t = vec![0u64; (self.e.len() * 2).next_power_of_two()];
        let mask = t.len() - 1;
        let mut place = |x: u64| {
            let mut i = (x >> 32) as usize & mask;
            while t[i] != 0 {
                i = (i + 1) & mask;
            }
            t[i] = x;
        };
        if old.is_empty() {
            for (n, (k, _)) in self.e.iter().enumerate() {
                place((key_hash(k) as u64) << 32 | (n as u64 + 1));
            }
        } else {
            old.into_iter().filter(|x| *x != 0).for_each(place);
        }
        self.t = t;
    }

    // Czy słownik jest zgodny z Map<k, v> bez sprawdzania wpisów.
    fn known(&self, k: &T, v: &T) -> bool {
        matches!(&*self.seen.borrow(), Some(s) if s.new.is_empty() && same_ty(&s.k, k) && same_ty(&s.v, v))
    }
    // Sprawdza wpisy nowe dla typu Map<k, v>. f zwraca wartość po zamianie (Int na Money) albo None,
    // gdy wpis nie pasuje.
    fn check(mut m: Rc<MapV>, k: &T, v: &T, mut f: impl FnMut(&V, &V) -> Result<Option<V>, Ctl>) -> Result<Option<Rc<MapV>>, Ctl> {
        let new = match &*m.seen.borrow() {
            Some(s) if same_ty(&s.k, k) && same_ty(&s.v, v) => Some(s.new.clone()),
            _ => None,
        };
        let mut out = vec![];
        for i in 0..new.as_ref().map_or(m.e.len(), |n| n.len()) {
            let n = new.as_ref().map_or(i, |x| x[i]);
            let (a, x) = &m.e[n];
            if matches!(a, V::Unit) {
                continue;
            }
            let Some(y) = f(a, x)? else { return Ok(None) };
            if changed(x, &y) {
                out.push((n, y));
            }
        }
        if !out.is_empty() {
            let e = &mut Rc::make_mut(&mut m).e;
            for (n, y) in out {
                e[n].1 = y;
            }
        }
        if new.map_or(true, |n| !n.is_empty()) {
            *m.seen.borrow_mut() = Some(Seen { k: k.clone(), v: v.clone(), new: vec![] });
        }
        Ok(Some(m))
    }
}

// Typy o tym samym zapisie. Dwa zawężenia są równe tylko wtedy, gdy to ten sam warunek w kodzie.
fn same_ty(a: &T, b: &T) -> bool {
    Rc::ptr_eq(a, b)
        || match (&**a, &**b) {
            (Ty::Any, Ty::Any) => true,
            (Ty::Prim(x), Ty::Prim(y)) => x == y,
            (Ty::List(x), Ty::List(y)) => same_ty(x, y),
            (Ty::Map(k, x), Ty::Map(l, y)) => same_ty(k, l) && same_ty(x, y),
            (Ty::Cap(x), Ty::Cap(y)) | (Ty::Ref(x, _), Ty::Ref(y, _)) | (Ty::Var(x), Ty::Var(y)) => x == y,
            (Ty::Union(x), Ty::Union(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same_ty(p, q)),
            _ => false,
        }
}

#[inline]
fn key_eq(a: &V, b: &V) -> bool {
    match (a, b) {
        (V::Str(x), V::Str(y)) => x == y,
        (V::Int(x), V::Int(y)) => x == y,
        (V::Bool(x), V::Bool(y)) => x == y,
        (V::Date(..), V::Date(..)) | (V::DT(..), V::DT(..)) => date_key(a) == date_key(b),
        (V::Var(x), V::Var(y)) => x.n == y.n,
        _ => false,
    }
}

// Klucze przychodzą też z zewnątrz, a znany hasz pozwalałby dobrać je tak, żeby trafiały w jedno
// miejsce. Stąd losowe ziarno; kolejność wpisów od niego nie zależy.
fn seeds() -> [u64; 2] {
    unsafe extern "C" {
        fn getentropy(to: *mut [u64; 2], n: usize) -> c_int;
    }
    static S: std::sync::OnceLock<[u64; 2]> = std::sync::OnceLock::new();
    *S.get_or_init(|| {
        let mut x = [0; 2];
        // SAFETY: getentropy zapisuje podane 16 bajtów.
        if unsafe { getentropy(&mut x, 16) } != 0 {
            panic!("{}", tr("the system gives no random numbers", "system nie daje liczb losowych"));
        }
        [x[0], x[1] | 1]
    })
}
#[inline]
fn fold(a: u64, b: u64) -> u64 {
    let r = a as u128 * b as u128;
    r as u64 ^ (r >> 64) as u64
}
#[inline]
fn key_hash(k: &V) -> u32 {
    let [a, b] = seeds();
    (match k {
        V::Str(t) => bytes_hash(t.as_bytes(), a, b),
        V::Var(o) => bytes_hash(o.n.as_bytes(), a, b),
        V::Int(n) => fold(*n as u64 ^ a, b),
        V::Bool(x) => fold(*x as u64 ^ a, b),
        k => fold(date_key(k) as u64 ^ a, b),
    }) as u32
}
#[inline]
fn bytes_hash(t: &[u8], a: u64, b: u64) -> u64 {
    let r8 = |i: usize| u64::from_le_bytes(t[i..i + 8].try_into().unwrap());
    let r4 = |i: usize| u32::from_le_bytes(t[i..i + 4].try_into().unwrap()) as u64;
    let n = t.len();
    let mut h = a ^ n as u64;
    // Ostatnie 16 bajtów czytane razem, z zakładką na poprzednie.
    let (x, y) = match n {
        0 => (0, 0),
        1..=3 => (t[0] as u64 | (t[n / 2] as u64) << 8, t[n - 1] as u64),
        4..=7 => (r4(0), r4(n - 4)),
        8..=16 => (r8(0), r8(n - 8)),
        _ => {
            let mut i = 0;
            while i + 16 < n {
                h = fold(r8(i) ^ h, r8(i + 8) ^ b);
                i += 16;
            }
            (r8(n - 16), r8(n - 8))
        }
    };
    fold(x ^ h, y ^ b)
}

fn map_ref<'a>(x: &'a V, f: &str) -> Result<&'a Rc<MapV>, Ctl> {
    match x {
        V::Map(m) => Ok(m),
        _ => terr(t!("{} works on a map, not on {}", "{} działa na słowniku, a dostał {}", f, show(x))),
    }
}
fn map_own(x: V, f: &str) -> Result<Rc<MapV>, Ctl> {
    match x {
        V::Map(m) => Ok(m),
        x => map_ref(&x, f).cloned(),
    }
}
fn json_key() -> &'static str {
    tr("a map key in JSON must be a String", "w JSON kluczem słownika może być tylko String")
}
fn text_key(t: &Ty) -> Result<bool, Ctl> {
    match t {
        Ty::Prim(P::String) => Ok(true),
        Ty::Refine(b, ..) | Ty::Named(_, b) => text_key(b),
        Ty::Ref(n, t) => text_key(known(n, t)?),
        _ => Ok(false),
    }
}
#[inline]
fn key_ok(k: &V) -> Result<(), Ctl> {
    match k {
        V::Str(_) | V::Int(_) | V::Bool(_) | V::Date(..) | V::DT(..) => Ok(()),
        V::Var(o) if o.f.is_empty() => Ok(()),
        _ => terr(t!("{} cannot be a map key; a key is an Int, String, Bool, Date, DateTime or a variant without data",
            "{} nie może być kluczem słownika; klucz to Int, String, Bool, Date, DateTime albo wariant bez danych", show(k))),
    }
}
pub fn b_empty_map() -> R {
    Ok(V::Map(Rc::new(MapV::default())))
}
// get i has_key czytają słownik przez referencję (moves::BY_REF).
#[inline]
pub fn map_get(m: &V, k: &V) -> R {
    let m = map_ref(m, "get")?;
    key_ok(k)?;
    Ok(m.get(k).cloned().unwrap_or_else(|| vsing("NoKey")))
}
// get, po którym put zastąpi tę wartość (moves::takes_value): wychodzi ze słownika, gdy nikt inny go nie trzyma.
pub fn map_take(k: &V, m: &mut V) -> R {
    if let V::Map(r) = m {
        if let Some(r) = Rc::get_mut(r) {
            if let Ok(n) = r.find(k, r.hash(k)) {
                return Ok(mv(&mut r.e[n].1));
            }
        }
    }
    map_get(m, k)
}
pub fn field_map_take(k: &V, o: &mut V, f: &str) -> R {
    if let V::Rec(r) | V::Var(r) = o {
        if let Some((_, m)) = Rc::get_mut(r).and_then(|r| r.f.iter_mut().find(|(n, _)| *n == f)) {
            return map_take(k, m);
        }
    }
    map_get(&field_ref(o, f)?, k)
}
#[inline]
pub fn map_has(m: &V, k: &V) -> Result<bool, Ctl> {
    let m = map_ref(m, "has_key")?;
    key_ok(k)?;
    Ok(m.get(k).is_some())
}
pub fn b_get(m: V, k: V) -> R {
    map_get(&m, &k)
}
pub fn b_has_key(m: V, k: V) -> R {
    Ok(V::Bool(map_has(&m, &k)?))
}
// Słownik, którego nikt inny nie trzyma, zmienia się w miejscu.
pub fn b_put(m: V, k: V, v: V) -> R {
    let mut m = map_own(m, "put")?;
    key_ok(&k)?;
    Rc::make_mut(&mut m).put(k, v);
    Ok(V::Map(m))
}
pub fn b_drop_key(m: V, k: V) -> R {
    let mut m = map_own(m, "drop_key")?;
    key_ok(&k)?;
    if m.get(&k).is_some() {
        Rc::make_mut(&mut m).del(&k);
    }
    Ok(V::Map(m))
}
pub fn b_keys(m: V) -> R {
    Ok(list(map_ref(&m, "keys")?.iter().map(|(k, _)| k.clone()).collect()))
}
pub fn b_values(m: V) -> R {
    Ok(list(map_ref(&m, "values")?.iter().map(|(_, v)| v.clone()).collect()))
}
pub fn b_group_by(xs: V, f: V) -> R {
    let xs = match xs {
        V::List(l) => l,
        x => return terr(t!("group_by works on a list, not on {}", "group_by działa na liście, a dostał {}", show(&x))),
    };
    let mut m = MapV::default();
    for x in xs.iter() {
        let k = apply(&f, x.clone())?;
        key_ok(&k)?;
        match m.at(k) {
            V::List(l) => Rc::make_mut(l).push(x.clone()),
            new => *new = list(vec![x.clone()]),
        }
    }
    Ok(V::Map(Rc::new(m)))
}

// ---------- Bytes i bity ----------

fn hex(b: &[u8]) -> String {
    let mut o = String::with_capacity(b.len() * 2);
    for x in b {
        for d in [x >> 4, x & 15] {
            o.push(b"0123456789abcdef"[d as usize] as char);
        }
    }
    o
}
#[inline(always)]
pub fn byte_at(b: &[u8], i: i64) -> Result<i64, Ctl> {
    match b.get(index(i)) {
        Some(x) => Ok(*x as i64),
        None => Err(byte_err(i, b.len())),
    }
}
#[cold]
#[inline(never)]
fn byte_err(i: i64, n: usize) -> Ctl {
    Ctl::Type(t!("at: index {} is outside bytes of length {}", "at: indeks {} poza bajtami o długości {}", i, n))
}
fn bytes_of(x: &V, f: &str) -> Result<Rc<Vec<u8>>, Ctl> {
    match x {
        V::Bytes(b) => Ok(b.clone()),
        _ => terr(t!("{}: expected Bytes, found {}", "{}: oczekiwano Bytes, jest {}", f, show(x))),
    }
}
fn byte(x: &V) -> Result<u8, Ctl> {
    match x {
        V::Int(n) if (0..256).contains(n) => Ok(*n as u8),
        _ => terr(t!("bytes: {} is not a number from 0 to 255", "bytes: {} nie jest liczbą od 0 do 255", show(x))),
    }
}
pub fn b_bytes(xs: V) -> R {
    let b: Result<Vec<u8>, Ctl> = iter_(xs)?.iter().map(byte).collect();
    Ok(V::Bytes(Rc::new(b?)))
}
pub fn bytes_(xs: &[i64]) -> Result<Rc<Vec<u8>>, Ctl> {
    let b: Result<Vec<u8>, Ctl> = xs.iter().map(|x| u8::try_from(*x).or_else(|_| byte(&V::Int(*x)))).collect();
    Ok(Rc::new(b?))
}
pub fn to_bytes_(t: &str) -> Rc<Vec<u8>> {
    Rc::new(t.as_bytes().to_vec())
}
pub fn b_to_bytes(x: V) -> R {
    Ok(V::Bytes(to_bytes_(&st(&x, "to_bytes")?)))
}
pub fn b_to_text(x: V) -> R {
    let b = bytes_of(&x, "to_text")?;
    Ok(text_of(&b).map_or_else(|| vsing("NotText"), V::Str))
}
pub fn b_to_hex(x: V) -> R {
    Ok(s(&hex(&bytes_of(&x, "to_hex")?)))
}
// Bajty od `from` do `to`; bajt o indeksie `to` już się nie liczy.
#[inline(always)]
fn part(b: &[u8], from: i64, to: i64) -> Result<&[u8], Ctl> {
    match b.get(index(from)..index(to)) {
        Some(x) => Ok(x),
        None => Err(part_err(from, to, b.len())),
    }
}
#[cold]
#[inline(never)]
fn part_err(from: i64, to: i64, n: usize) -> Ctl {
    Ctl::Type(t!("slice: from {} to {} is outside bytes of length {}", "slice: od {} do {} wychodzi poza bajty o długości {}", from, to, n))
}
pub fn slice_(b: &[u8], from: i64, to: i64) -> Result<Rc<Vec<u8>>, Ctl> {
    Ok(Rc::new(part(b, from, to)?.to_vec()))
}
pub fn slice_text(b: &[u8], from: i64, to: i64) -> Result<Option<Str>, Ctl> {
    let b = part(b, from, to)?;
    // SAFETY: utf8_all sprawdza to samo, co std::str::from_utf8.
    Ok(utf8_all(b).then(|| Str::new(unsafe { std::str::from_utf8_unchecked(b) })))
}
pub fn text_(b: &Rc<Vec<u8>>) -> Option<Str> {
    text_of(b)
}
// a + slice(b, from, to)
pub fn add_part(mut a: Rc<Vec<u8>>, b: &[u8], from: i64, to: i64) -> Result<Rc<Vec<u8>>, Ctl> {
    Rc::make_mut(&mut a).extend_from_slice(part(b, from, to)?);
    Ok(a)
}
// a + to_bytes(t)
pub fn add_text(mut a: Rc<Vec<u8>>, t: &str) -> Rc<Vec<u8>> {
    Rc::make_mut(&mut a).extend_from_slice(t.as_bytes());
    a
}
pub fn b_slice(b: V, from: V, to: V) -> R {
    match (&b, &from, &to) {
        (V::Bytes(b), V::Int(from), V::Int(to)) => Ok(V::Bytes(slice_(b, *from, *to)?)),
        _ => terr(t!("slice works on Bytes and two indexes, not on {}, {} and {}", "slice działa na Bytes i dwóch indeksach, a dostał {}, {} i {}", show(&b), show(&from), show(&to))),
    }
}
// i_* działa na liczbach o typie znanym w kompilacji, b_* na wartościach V.
#[cold]
#[inline(never)]
fn bits_err(f: &str, a: &V, b: &V) -> Ctl {
    Ctl::Type(t!("{} works on Int from 0 up, not on {} and {}", "{} działa na Int od 0 w górę, a dostał {} i {}", f, show(a), show(b)))
}
#[inline(always)]
fn bits_ok(f: &str, a: i64, b: i64) -> Result<(), Ctl> {
    if (a | b) < 0 { Err(bits_err(f, &V::Int(a), &V::Int(b))) } else { Ok(()) }
}
fn bits(f: &str, g: fn(i64, i64) -> Result<i64, Ctl>, a: V, b: V) -> R {
    match (&a, &b) {
        (V::Int(x), V::Int(y)) => Ok(V::Int(g(*x, *y)?)),
        _ => Err(bits_err(f, &a, &b)),
    }
}
#[inline(always)]
pub fn i_bit_and(a: i64, b: i64) -> Result<i64, Ctl> {
    bits_ok("bit_and", a, b)?;
    Ok(a & b)
}
#[inline(always)]
pub fn i_bit_or(a: i64, b: i64) -> Result<i64, Ctl> {
    bits_ok("bit_or", a, b)?;
    Ok(a | b)
}
#[inline(always)]
pub fn i_bit_xor(a: i64, b: i64) -> Result<i64, Ctl> {
    bits_ok("bit_xor", a, b)?;
    Ok(a ^ b)
}
#[inline(always)]
pub fn i_shift_left(a: i64, n: i64) -> Result<i64, Ctl> {
    bits_ok("shift_left", a, n)?;
    if n < 53 && a <= MAX_SAFE >> n { Ok(a << n) } else { shift_over(a, n) }
}
#[cold]
#[inline(never)]
fn shift_over(a: i64, n: i64) -> Result<i64, Ctl> {
    if a == 0 { Ok(0) } else { Err(int_err(if n < 63 { a.checked_mul(1 << n) } else { None })) }
}
#[inline(always)]
pub fn i_shift_right(a: i64, n: i64) -> Result<i64, Ctl> {
    bits_ok("shift_right", a, n)?;
    Ok(if n < 63 { a >> n } else { 0 })
}
pub fn b_bit_and(a: V, b: V) -> R {
    bits("bit_and", i_bit_and, a, b)
}
pub fn b_bit_or(a: V, b: V) -> R {
    bits("bit_or", i_bit_or, a, b)
}
pub fn b_bit_xor(a: V, b: V) -> R {
    bits("bit_xor", i_bit_xor, a, b)
}
pub fn b_shift_left(a: V, n: V) -> R {
    bits("shift_left", i_shift_left, a, n)
}
pub fn b_shift_right(a: V, n: V) -> R {
    bits("shift_right", i_shift_right, a, n)
}

// ---------- uprawnienia ----------

pub struct DbShared {
    lib: &'static Sqlite,
    db: *mut Sqlite3,
    get: *mut Stmt3,
    all: *mut Stmt3,
    save: *mut Stmt3,
    delete: *mut Stmt3,
    begin: *mut Stmt3,
    commit: *mut Stmt3,
    version: *mut Stmt3,
    memo: RefCell<Memo>,
    // Plik bazy (None: baza w pamięci) i wątek, który w serwerze przepisuje do niego dziennik.
    path: Option<CString>,
    #[cfg(not(sowa_mini))]
    wal: OnceCell<Option<Box<Wal>>>,
    // Ten sam plik ma ten sam numer, także przez dwa uprawnienia Db.
    #[cfg(not(sowa_mini))]
    file: OnceCell<usize>,
}

//
// Kod bazy, HTTP i serwera program zna tylko przez `dyn` albo wskaźnik na funkcję, który wpisuje
// mk_… danego zasobu. Program bez tego zasobu nie ma więc jego kodu ani SQLite: linker je pomija.
pub enum Cap {
    Db(Dc<dyn DbCalls>, u32),
    // `now` z sowa.toml to zegar, który stoi, a przesuwa go tylko sleep: o `slept` ms.
    Clock { now: Option<V>, slept: Cell<i64>, from: std::time::Instant, sleep: fn(i64) -> Result<(), Ctl> },
    // Atrapa z [resources.test] albo prawdziwy serwer: adres i nazwa zmiennej z tokenem.
    Http { fake: Option<&'static dyn Fn(V) -> R>, url: &'static str, token_env: Option<&'static str>, send: HttpSend },
    Server(Site, fn(Site, &V, &V) -> R),
    Random(RefCell<Xoshiro>),
    Terminal(Term),
    Files(Box<dyn FilesApi>),
    ExecutableFiles(Box<dyn FilesApi>),
    Window(Box<dyn WindowApi>),
    Speaker(Box<dyn SpeakerApi>),
    Tcp(Box<dyn TcpApi>),
    // threads.map rozpisuje generator, więc wartość nic nie niesie.
    Threads,
}
impl Cap {
    fn name(&self) -> &'static str {
        match self {
            Cap::Db(..) => "Db",
            Cap::Clock { .. } => "Clock",
            Cap::Http { .. } => "Http",
            Cap::Server(..) => "Server",
            Cap::Random(_) => "Random",
            Cap::Terminal(_) => "Terminal",
            Cap::Files(_) => "Files",
            Cap::ExecutableFiles(_) => "ExecutableFiles",
            Cap::Window(_) => "Window",
            Cap::Speaker(_) => "Speaker",
            Cap::Tcp(_) => "Tcp",
            Cap::Threads => "Threads",
        }
    }
}

// Random: xoshiro256++ z ziarnem rozwiniętym przez SplitMix64, ten sam co w ttfx.
pub struct Xoshiro([u64; 4]);
impl Xoshiro {
    fn seeded(seed: u64) -> Xoshiro {
        let mut sm = seed;
        let mut next = || {
            sm = sm.wrapping_add(0x9E3779B97F4A7C15);
            let mut z = sm;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
            z ^ (z >> 31)
        };
        Xoshiro([next(), next(), next(), next()])
    }
    // Bez ziarna cały stan daje system. Z samego czasu startu dałoby się odtworzyć wszystkie liczby.
    fn fresh() -> Result<Xoshiro, Ctl> {
        unsafe extern "C" {
            fn getentropy(to: *mut [u64; 2], n: usize) -> c_int;
        }
        let mut x = [[0; 2]; 2];
        // SAFETY: getentropy zapisuje podane 32 bajty.
        if unsafe { getentropy(x.as_mut_ptr(), 32) } != 0 {
            return terr(tr("the system gave no random bytes", "system nie dał losowych bajtów"));
        }
        let [[a, b], [c, d]] = x;
        Ok(Xoshiro([a, b, c, d]))
    }
    fn next(&mut self) -> u64 {
        let s = &mut self.0;
        let r = s[0].wrapping_add(s[3]).rotate_left(23).wrapping_add(s[0]);
        let t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(45);
        r
    }
    fn below(&mut self, n: u64) -> u64 {
        let bits = 64 - (n - 1).leading_zeros();
        loop {
            let r = self.next() >> (64 - bits.max(1));
            if r < n {
                return r;
            }
        }
    }
}

// random.token: 160 bitów jako 32 znaki. Daje je system, także wtedy, gdy Random ma w sowa.toml ziarno: z ziarna
// i z liczb, które program już wylosował, można obliczyć następne. Tylko testy biorą je z ziarna.
fn token(g: &mut Xoshiro) -> R {
    let Xoshiro(x) = if TESTS.get() { Xoshiro([g.next(), g.next(), g.next(), g.next()]) } else { Xoshiro::fresh()? };
    let sign = |i: usize| b"abcdefghijklmnopqrstuvwxyz234567"[(x[i / 8] >> (i % 8 * 8)) as usize % 32] as char;
    Ok(s(&(0..32).map(sign).collect::<String>()))
}

// ---------- hasła ----------
//
// password_hash i password_matches: scrypt (RFC 7914), zapisany tak jak w innych językach:
// $scrypt$ln=14,r=8,p=5$sól$skrót. Ustawienia stoją w zapisie, więc gdy kiedyś urosną, stare skróty dalej działają.

// Jedno z ustawień zalecanych przez OWASP: 16 MB pamięci.
const HASH_COST: (u32, usize, usize) = (14, 8, 5);
// Najwięcej pracy (r * p * 2^ln), jaką może zlecić zapisany skrót: 128 MB.
const HASH_WORK: usize = 1 << 20;

pub fn b_password_hash(password: V, salt: V) -> R {
    let (password, salt) = (st(&password, "password_hash")?, st(&salt, "password_hash")?);
    if salt.len() != 32 || !salt.bytes().all(|c| matches!(c, b'a'..=b'z' | b'2'..=b'7')) {
        return terr(tr("password_hash: the second argument must be random.token()", "password_hash: drugi argument musi być z random.token()"));
    }
    let (log, r, p) = HASH_COST;
    let (text, bytes) = (password.as_bytes().to_vec(), unbase64(&salt).unwrap_or_default());
    let hash = aside(move || scrypt(&text, &bytes, log, r, p))?;
    Ok(s(&format!("$scrypt$ln={log},r={r},p={p}${}${}", &*salt, base64(&hash).trim_end_matches('='))))
}
// Zły zapis, np. pusty tekst, liczy się tak samo długo: po czasie odpowiedzi nie widać, że takiego konta nie ma.
pub fn b_password_matches(password: V, hash: V) -> R {
    let (password, hash) = (st(&password, "password_matches")?, st(&hash, "password_matches")?);
    let ((log, r, p), salt, want) = saved_hash(&hash).unwrap_or((HASH_COST, vec![], vec![]));
    let text = password.as_bytes().to_vec();
    let got = aside(move || scrypt(&text, &salt, log, r, p))?;
    Ok(V::Bool(want.len() == 32 && got.iter().zip(want).fold(0, |all, (a, b)| all | a ^ b) == 0))
}
type Cost = (u32, usize, usize);
fn saved_hash(hash: &str) -> Option<(Cost, Vec<u8>, Vec<u8>)> {
    let (log, rest) = hash.strip_prefix("$scrypt$ln=")?.split_once(",r=")?;
    let (r, rest) = rest.split_once(",p=")?;
    let (p, rest) = rest.split_once('$')?;
    let (salt, hash) = rest.split_once('$')?;
    let (log, r, p): (u32, usize, usize) = (log.parse().ok()?, r.parse().ok()?, p.parse().ok()?);
    let fits = (1..=20).contains(&log) && r > 0 && p > 0 && r.checked_mul(p)? <= HASH_WORK >> log;
    Some(((log, r, p), unbase64(salt)?, unbase64(hash)?)).filter(|_| fits)
}
fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}
fn unbase64(t: &str) -> Option<Vec<u8>> {
    let (mut out, mut bits, mut n) = (vec![], 0u32, 0);
    for b in t.bytes().filter(|b| !b.is_ascii_whitespace() && *b != b'=') {
        let x = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        bits = bits << 6 | x as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    Some(out)
}

// Długie liczenie. W serwerze robi je osobny wątek systemu, a inne żądania idą dalej. Koniec pracy widać po
// zamkniętym gnieździe. Poza serwerem i w transakcji, która trzyma całą bazę, liczy się na miejscu.
fn aside<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T, Ctl> {
    #[cfg(all(unix, not(sowa_mini)))]
    if let Some((done, end)) = crew::yields().then(std::os::unix::net::UnixStream::pair).and_then(|x| x.ok()) {
        use std::os::fd::AsRawFd;
        crew::sending()?;
        let (to, from) = std::sync::mpsc::channel();
        // Gdy żądaniu skończył się czas, zanim przyszła kolej na jego pracę, nikt już na nią nie czeka.
        let asked = std::sync::Arc::new(());
        let needed = std::sync::Arc::downgrade(&asked);
        workers(Box::new(move || {
            if needed.strong_count() > 0 {
                let _ = to.send(work());
            }
            drop(end);
        }));
        let heard = crew::wait_fd(done.as_raw_fd(), 1, false);
        drop(asked);
        request_in_time()?;
        return match from.try_recv() {
            Ok(x) if heard == Some(true) => Ok(x),
            _ => terr(tr("the calculation was stopped", "obliczenie zostało przerwane")),
        };
    }
    Ok(work())
}
// Wątków jest kilka, a reszta pracy czeka w kolejce: fala logowań nie zajmie całej pamięci ani rdzenia serwera.
#[cfg(all(unix, not(sowa_mini)))]
fn workers(job: Box<dyn FnOnce() + Send>) {
    use std::sync::{mpsc, Arc, Mutex, OnceLock};
    type Job = Box<dyn FnOnce() + Send>;
    static QUEUE: OnceLock<Mutex<mpsc::Sender<Job>>> = OnceLock::new();
    let queue = QUEUE.get_or_init(|| {
        let (to, from) = mpsc::channel::<Job>();
        let from = Arc::new(Mutex::new(from));
        for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get() - 1).clamp(1, 4) {
            let from = from.clone();
            let next = move || from.lock().ok().and_then(|q| q.recv().ok());
            let _ = std::thread::Builder::new().stack_size(1 << 20).spawn(move || {
                while let Some(job) = next() {
                    job();
                }
            });
        }
        Mutex::new(to)
    });
    // Gdy system nie dał ani jednego wątku, praca wraca i liczy się na miejscu.
    let left = queue.lock().map(|q| q.send(job));
    if let Ok(Err(mpsc::SendError(job))) = left {
        job();
    }
}

const PRIMES: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3,
    0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
    0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208,
    0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];
pub fn b_sha256(x: V) -> R {
    Ok(V::Bytes(Rc::new(sha256(&[&bytes_of(&x, "sha256")?]).to_vec())))
}
pub fn sha256(parts: &[&[u8]]) -> [u8; 32] {
    let joined;
    let b = match parts {
        [one] => *one,
        _ => {
            joined = parts.concat();
            &joined
        }
    };
    let mut s = [0x6a09e667u32, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let (whole, rest) = b.split_at(b.len() & !63);
    let mut end = [0; 128];
    end[..rest.len()].copy_from_slice(rest);
    end[rest.len()] = 128;
    let n = if rest.len() < 56 { 64 } else { 128 };
    end[n - 8..n].copy_from_slice(&(b.len() as u64 * 8).to_be_bytes());
    sha_blocks(&mut s, whole);
    sha_blocks(&mut s, &end[..n]);
    let mut out = [0; 32];
    for (o, x) in out.chunks_exact_mut(4).zip(s) {
        o.copy_from_slice(&x.to_be_bytes());
    }
    out
}
// Procesory mają instrukcje do SHA-256, a z nimi liczy się to kilka razy szybciej.
pub fn sha_blocks(s: &mut [u32; 8], b: &[u8]) {
    #[cfg(target_arch = "x86_64")]
    if is_x86_feature_detected!("sha") && is_x86_feature_detected!("sse4.1") && is_x86_feature_detected!("ssse3") {
        // SAFETY: procesor ma te instrukcje.
        return unsafe { sha_x86(s, b) };
    }
    #[cfg(target_arch = "aarch64")]
    if std::arch::is_aarch64_feature_detected!("sha2") {
        // SAFETY: procesor ma te instrukcje.
        return unsafe { sha_arm(s, b) };
    }
    sha_plain(s, b)
}
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sha,sse4.1,ssse3")]
unsafe fn sha_x86(s: &mut [u32; 8], b: &[u8]) {
    use std::arch::x86_64::*;
    // SAFETY: wszystkie odczyty mieszczą się w 64-bajtowych kawałkach b, w PRIMES i w s.
    unsafe {
        let turn = _mm_set_epi64x(0x0c0d0e0f08090a0b, 0x0405060700010203);
        let (x, y) = (_mm_loadu_si128(s.as_ptr().cast()), _mm_loadu_si128(s.as_ptr().add(4).cast()));
        // Instrukcje trzymają stan w kolejności ABEF i CDGH.
        let (x, y) = (_mm_shuffle_epi32::<0xB1>(x), _mm_shuffle_epi32::<0x1B>(y));
        let (mut a, mut c) = (_mm_alignr_epi8::<8>(x, y), _mm_blend_epi16::<0xF0>(y, x));
        for part in b.chunks_exact(64) {
            let (a0, c0) = (a, c);
            let [mut w0, mut w1, mut w2, mut w3] = [0, 16, 32, 48].map(|i| _mm_shuffle_epi8(_mm_loadu_si128(part.as_ptr().add(i).cast()), turn));
            // Cztery obroty naraz: słowa zostają w rejestrach, a nie w tablicy.
            macro_rules! four {
                ($w:ident, $i:expr) => {{
                    let k = _mm_add_epi32($w, _mm_loadu_si128(PRIMES.as_ptr().add(4 * $i).cast()));
                    c = _mm_sha256rnds2_epu32(c, a, k);
                    a = _mm_sha256rnds2_epu32(a, c, _mm_shuffle_epi32::<0x0E>(k));
                }};
            }
            macro_rules! next {
                ($w:ident, $x:ident, $y:ident, $z:ident) => {
                    $w = _mm_sha256msg2_epu32(_mm_add_epi32(_mm_sha256msg1_epu32($w, $x), _mm_alignr_epi8::<4>($z, $y)), $z)
                };
            }
            for i in 0..4 {
                if i > 0 {
                    next!(w0, w1, w2, w3);
                    next!(w1, w2, w3, w0);
                    next!(w2, w3, w0, w1);
                    next!(w3, w0, w1, w2);
                }
                four!(w0, 4 * i);
                four!(w1, 4 * i + 1);
                four!(w2, 4 * i + 2);
                four!(w3, 4 * i + 3);
            }
            (a, c) = (_mm_add_epi32(a, a0), _mm_add_epi32(c, c0));
        }
        let (x, y) = (_mm_shuffle_epi32::<0x1B>(a), _mm_shuffle_epi32::<0xB1>(c));
        _mm_storeu_si128(s.as_mut_ptr().cast(), _mm_blend_epi16::<0xF0>(x, y));
        _mm_storeu_si128(s.as_mut_ptr().add(4).cast(), _mm_alignr_epi8::<8>(y, x));
    }
}
#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "sha2")]
unsafe fn sha_arm(s: &mut [u32; 8], b: &[u8]) {
    use std::arch::aarch64::*;
    // SAFETY: wszystkie odczyty mieszczą się w 64-bajtowych kawałkach b, w PRIMES i w s.
    unsafe {
        let (mut a, mut e) = (vld1q_u32(s.as_ptr()), vld1q_u32(s.as_ptr().add(4)));
        for c in b.chunks_exact(64) {
            let (a0, e0) = (a, e);
            let mut w = [0, 16, 32, 48].map(|i| vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(c.as_ptr().add(i)))));
            for i in 0..16 {
                let k = vaddq_u32(w[i & 3], vld1q_u32(PRIMES.as_ptr().add(4 * i)));
                (a, e) = (vsha256hq_u32(a, e, k), vsha256h2q_u32(e, a, k));
                w[i & 3] = vsha256su1q_u32(vsha256su0q_u32(w[i & 3], w[(i + 1) & 3]), w[(i + 2) & 3], w[(i + 3) & 3]);
            }
            (a, e) = (vaddq_u32(a, a0), vaddq_u32(e, e0));
        }
        vst1q_u32(s.as_mut_ptr(), a);
        vst1q_u32(s.as_mut_ptr().add(4), e);
    }
}
pub fn sha_plain(s: &mut [u32; 8], b: &[u8]) {
    for c in b.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (x, c) in w.iter_mut().zip(c.chunks_exact(4)) {
            *x = u32::from_be_bytes([c[0], c[1], c[2], c[3]]);
        }
        for i in 16..64 {
            let (x, y) = (w[i - 15], w[i - 2]);
            let (x, y) = (x.rotate_right(7) ^ x.rotate_right(18) ^ x >> 3, y.rotate_right(17) ^ y.rotate_right(19) ^ y >> 10);
            w[i] = w[i - 16].wrapping_add(x).wrapping_add(w[i - 7]).wrapping_add(y);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *s;
        for (k, w) in PRIMES.iter().zip(w) {
            let t = h.wrapping_add(e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25));
            let t = t.wrapping_add(e & f ^ !e & g).wrapping_add(*k).wrapping_add(w);
            let u = (a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22)).wrapping_add(a & b ^ a & c ^ b & c);
            (h, g, f, e, d, c, b, a) = (g, f, e, d.wrapping_add(t), c, b, a, t.wrapping_add(u));
        }
        for (x, y) in s.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *x = x.wrapping_add(y);
        }
    }
}
// PBKDF2-HMAC-SHA256 z jednym powtórzeniem: tyle potrzebuje scrypt.
fn spread(password: &[u8], salt: &[u8], n: usize) -> Vec<u8> {
    let mut key = [0; 64];
    if password.len() > 64 {
        key[..32].copy_from_slice(&sha256(&[password]));
    } else {
        key[..password.len()].copy_from_slice(password);
    }
    let (inner, outer) = (key.map(|x| x ^ 54), key.map(|x| x ^ 92));
    let mut out = vec![];
    let mut i = 1u32;
    while out.len() < n {
        out.extend(sha256(&[&outer, &sha256(&[&inner, salt, &i.to_be_bytes()])]));
        i += 1;
    }
    out.truncate(n);
    out
}
type Block = [u32; 16];
// Salsa20/8 na x ^ y.
#[inline(always)]
fn salsa(x: &mut Block, y: &Block) {
    for (a, b) in x.iter_mut().zip(y) {
        *a ^= b;
    }
    let mut z = *x;
    for _ in 0..4 {
        for [a, b, c, d] in [[0, 4, 8, 12], [5, 9, 13, 1], [10, 14, 2, 6], [15, 3, 7, 11], [0, 1, 2, 3], [5, 6, 7, 4], [10, 11, 8, 9], [15, 12, 13, 14]] {
            z[b] ^= z[a].wrapping_add(z[d]).rotate_left(7);
            z[c] ^= z[b].wrapping_add(z[a]).rotate_left(9);
            z[d] ^= z[c].wrapping_add(z[b]).rotate_left(13);
            z[a] ^= z[d].wrapping_add(z[c]).rotate_left(18);
        }
    }
    for (a, b) in x.iter_mut().zip(z) {
        *a = a.wrapping_add(b);
    }
}
// BlockMix z `x`, a z `old` najpierw x ^= old. W wyniku stoją bloki parzyste, a po nich nieparzyste.
fn mix(x: &mut [Block], old: Option<&[Block]>, out: &mut [Block]) {
    if let Some(old) = old {
        for (a, b) in x.iter_mut().zip(old) {
            for (a, b) in a.iter_mut().zip(b) {
                *a ^= b;
            }
        }
    }
    let half = x.len() / 2;
    let mut t = x[x.len() - 1];
    for (i, b) in x.iter().enumerate() {
        salsa(&mut t, b);
        out[i / 2 + i % 2 * half] = t;
    }
}
fn scrypt(password: &[u8], salt: &[u8], log: u32, r: usize, p: usize) -> [u8; 32] {
    let n = 1usize << log;
    let mut b = spread(password, salt, p * r * 128);
    let mut memory = vec![[0u32; 16]; n * r * 2];
    let (mut x, mut y) = (vec![[0u32; 16]; r * 2], vec![[0u32; 16]; r * 2]);
    for part in b.chunks_exact_mut(r * 128) {
        for (x, c) in x.iter_mut().flatten().zip(part.chunks_exact(4)) {
            *x = u32::from_le_bytes([c[0], c[1], c[2], c[3]]);
        }
        for old in memory.chunks_exact_mut(r * 2) {
            old.copy_from_slice(&x);
            mix(&mut x, None, &mut y);
            std::mem::swap(&mut x, &mut y);
        }
        for _ in 0..n {
            let j = x[r * 2 - 1][0] as usize % n * r * 2;
            mix(&mut x, Some(&memory[j..j + r * 2]), &mut y);
            std::mem::swap(&mut x, &mut y);
        }
        for (x, c) in x.iter().flatten().zip(part.chunks_exact_mut(4)) {
            c.copy_from_slice(&x.to_le_bytes());
        }
    }
    let mut out = [0; 32];
    out.copy_from_slice(&spread(password, &b, 32));
    out
}
// ---------- wiersze (terminal) ----------

// Wiersze z pliku albo z wejścia programu, czytane po kawałku: pamięci starcza na najdłuższy wiersz.
// Wiersz nie ma końcowego `\n` ani `\r` przed nim, a po ostatnim `\n` nie ma pustego wiersza.
pub struct Lines {
    src: Box<dyn std::io::Read>,
    wh: String,
    buf: Vec<u8>,
    // Nieoddane bajty to buf[at..end].
    at: usize,
    end: usize,
    done: bool,
    n: usize,
    // Wejście programu: dopóki nic z niego nie przeczytano, read bierze całość bez bufora.
    stdin: bool,
    // Ostatni kawałek z chunk. Gdy program go już nie ma, następny trafia do tej samej pamięci.
    given: Option<Rc<Vec<u8>>>,
    // Rozmiar następnego kawałka.
    size: usize,
}

const LINES_BUF: usize = 1 << 17;
// Pierwszy kawałek jest mały, bo program często kończy po początku pliku. Następne rosną, żeby opłacało się dzielić
// pracę nad nimi między rdzenie. Większe niż CHUNK dają już tylko kilka procent, a pamięć rośnie razem z nimi.
const FIRST_CHUNK: usize = 1 << 16;
const CHUNK: usize = 4 << 20;

unsafe extern "C" {
    fn memchr(s: *const u8, c: c_int, n: usize) -> *const u8;
}

impl Lines {
    // wh: początek komunikatu o błędzie, np. `files.lines(dane.txt)`.
    pub fn new(src: Box<dyn std::io::Read>, wh: &str) -> Lines {
        Lines { src, wh: wh.to_string(), buf: vec![], at: 0, end: 0, done: false, n: 0, stdin: false, given: None, size: FIRST_CHUNK }
    }

    pub fn next(&mut self) -> Result<Option<Str>, Ctl> {
        match self.line_end()? {
            Some((to, next)) => self.take(to, next).map(Some),
            None => Ok(None),
        }
    }

    // Całe linie razem z ich końcami, najwyżej ok. CHUNK bajtów naraz. Koniec na `\n` nie przecina znaku ani `\r\n`.
    // W testach kawałek to jedna linia, więc małe dane też sprawdzają to, co przechodzi do następnego.
    pub fn chunk(&mut self) -> Result<Option<Rc<Vec<u8>>>, Ctl> {
        if TESTS.get() || std::env::var("SOWA_THREADS").is_ok_and(|x| x == "test") {
            let Some((_, next)) = self.line_end()? else { return Ok(None) };
            let b = self.buf[self.at..next].to_vec();
            self.at = next;
            return Ok(Some(Rc::new(b)));
        }
        let mut b = self.given.take().and_then(|b| Rc::try_unwrap(b).ok()).unwrap_or_default();
        // Zaczęta linia, która została z poprzedniego kawałka.
        let mut n = self.end - self.at;
        b.resize(b.len().max(self.size).max(n), 0);
        self.size = (self.size * 32).min(CHUNK);
        b[..n].copy_from_slice(&self.buf[self.at..self.end]);
        (self.at, self.end) = (0, 0);
        let mut seen = 0;
        let to = loop {
            while n < b.len() && !self.done {
                n += self.read(&mut b[n..])?;
            }
            if self.done {
                break n;
            }
            if let Some(i) = b[seen..n].iter().rposition(|x| *x == b'\n') {
                break seen + i + 1;
            }
            seen = n;
            b.resize(b.len() * 2, 0);
        };
        if to == 0 {
            return Ok(None);
        }
        let rest = n - to;
        if self.buf.len() < rest {
            self.buf.resize(rest, 0);
        }
        self.buf[..rest].copy_from_slice(&b[to..n]);
        self.end = rest;
        b.truncate(to);
        let b = Rc::new(b);
        self.given = Some(b.clone());
        Ok(Some(b))
    }

    // Gdzie kończy się następna linia i gdzie zaczyna kolejna. None: nie ma już nic.
    fn line_end(&mut self) -> Result<Option<(usize, usize)>, Ctl> {
        // Bajty już przejrzane bez `\n`, liczone od `at`.
        let mut seen = 0;
        loop {
            let tail = &self.buf[self.at + seen..self.end];
            // Bez memchr szukanie zajmowałoby większość czasu pętli po dużym pliku.
            let nl = unsafe { memchr(tail.as_ptr(), 10, tail.len()) };
            if !nl.is_null() {
                let to = self.at + seen + (nl as usize - tail.as_ptr() as usize);
                return Ok(Some((to, to + 1)));
            }
            if self.done {
                return Ok((self.at < self.end).then_some((self.end, self.end)));
            }
            seen = self.end - self.at;
            self.fill()?;
        }
    }

    // Jeden wiersz dla terminal.read_line; po końcu wejścia pusty tekst.
    fn line(&mut self) -> R {
        let wh = std::mem::replace(&mut self.wh, "terminal.read_line".to_string());
        let t = self.next();
        self.wh = wh;
        Ok(t?.map_or_else(|| s(""), V::Str))
    }

    fn take(&mut self, to: usize, next: usize) -> Result<Str, Ctl> {
        self.n += 1;
        let mut b = &self.buf[self.at..to];
        self.at = next;
        // Samo `\r` na końcu pliku, bez `\n`, należy do wiersza.
        if next > to {
            b = b.strip_suffix(b"\r").unwrap_or(b);
        }
        match std::str::from_utf8(b) {
            Ok(t) => Ok(Str::from(t)),
            Err(_) => terr(t!("{}: line {} is not UTF-8 text (read_bytes gives raw bytes)", "{}: wiersz {} nie jest tekstem UTF-8 (surowe bajty daje read_bytes)", self.wh, self.n)),
        }
    }

    // Jedno czytanie, bez czekania na pełny bufor: wiersz wpisany w terminalu ma być od razu.
    fn fill(&mut self) -> Result<(), Ctl> {
        if self.at > 0 {
            self.buf.copy_within(self.at..self.end, 0);
            self.end -= self.at;
            self.at = 0;
        }
        if self.end == self.buf.len() {
            self.buf.resize((self.end * 2).max(LINES_BUF), 0);
        }
        let mut b = std::mem::take(&mut self.buf);
        let n = self.read(&mut b[self.end..]);
        self.buf = b;
        self.end += n?;
        Ok(())
    }

    fn read(&mut self, to: &mut [u8]) -> Result<usize, Ctl> {
        loop {
            match self.src.read(to) {
                Ok(n) => {
                    self.done = n == 0;
                    return Ok(n);
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => return terr(t!("{}: read error", "{}: błąd odczytu", self.wh)),
            }
        }
    }

    // Wszystko, czego jeszcze nie oddał next.
    fn rest(&mut self, wh: &str) -> Result<Vec<u8>, Ctl> {
        let mut b = std::mem::take(&mut self.buf);
        b.truncate(self.end);
        b.drain(..self.at);
        (self.at, self.end) = (0, 0);
        if !std::mem::replace(&mut self.done, true) {
            if self.src.read_to_end(&mut b).is_err() {
                return terr(t!("{}: read error", "{}: błąd odczytu", wh));
            }
        }
        Ok(b)
    }

    fn text(&mut self) -> R {
        let t = if self.stdin && !self.done && self.buf.is_empty() {
            self.done = true;
            match read_all(0) {
                Ok(t) => Ok(t),
                Err(e) if e.kind() == std::io::ErrorKind::InvalidData => Err(()),
                Err(_) => return terr(tr("terminal.read: read error", "terminal.read: błąd odczytu")),
            }
        } else {
            String::from_utf8(self.rest("terminal.read")?).map(Str::from).map_err(|_| ())
        };
        match t {
            Ok(t) => Ok(V::Str(t)),
            Err(()) => terr(tr("terminal.read: the input is not UTF-8 text (read_bytes gives raw bytes)",
                "terminal.read: wejście nie jest tekstem UTF-8 (surowe bajty daje read_bytes)")),
        }
    }

    // Cała reszta naraz, dla `lines` poza `for`.
    pub fn all(mut self) -> R {
        let mut out = vec![];
        while let Some(t) = self.next()? {
            out.push(V::Str(t));
        }
        Ok(list(out))
    }
    // To samo dla `chunks`.
    pub fn all_chunks(mut self) -> R {
        let mut out = vec![];
        while let Some(b) = self.chunk()? {
            out.push(V::Bytes(b));
        }
        Ok(list(out))
    }
}

// Terminal: argumenty i wejście programu albo podane w sowa.toml lub w run_main.
pub struct Term {
    args: Option<V>,
    input: Rc<RefCell<Lines>>,
}

thread_local! {
    // Jedno wejście dla wszystkich zasobów Terminal: read, read_line, lines i read_bytes czytają z tego samego bufora.
    static STDIN: Rc<RefCell<Lines>> = Rc::new(RefCell::new(Lines { stdin: true, ..Lines::new(Box::new(Stdin), "terminal.lines") }));
    // W testach program nie czyta wejścia, nic nie wypisuje i nie kończy procesu.
    static TESTS: Cell<bool> = const { Cell::new(false) };
    // Program uruchomiony w teście przez run_main.
    static RUN: RefCell<Option<Run>> = const { RefCell::new(None) };
}

struct Run {
    args: V,
    input: Rc<RefCell<Lines>>,
    output: Vec<u8>,
    errors: String,
}

impl Term {
    fn new(sp: &Spec) -> Term {
        if let Some(t) = RUN.with(|r| r.borrow().as_ref().map(|r| Term { args: Some(r.args.clone()), input: r.input.clone() })) {
            return t;
        }
        let input = match sp.input.or(TESTS.get().then_some("")) {
            Some(t) => Rc::new(RefCell::new(Lines::new(Box::new(t.as_bytes()), "terminal.lines"))),
            None => STDIN.with(Rc::clone),
        };
        let args = sp.args.or(TESTS.get().then_some(&[]));
        Term { args: args.map(|a| list(a.iter().map(|x| s(x)).collect())), input }
    }
    // Lista wierszy zabiera całe wejście, więc pętla czytająca po wierszu też.
    fn lines(&self, name: &str) -> Lines {
        let wh = format!("terminal.{}", name);
        Lines { wh: wh.clone(), ..self.input.replace(Lines::new(Box::new(std::io::empty()), &wh)) }
    }
}

// `for line in x.lines(...)` i `for chunk in x.chunks(...)`. Wewnętrzne Err to wariant błędu z Files.
pub fn lines_open(o: V, name: &str, pos: Vec<V>, named: Vec<(&'static str, V)>, line: usize) -> Result<Result<Lines, V>, Ctl> {
    outside()?;
    if let V::Cap(c) = &o {
        let path = pos.first().or(named.iter().find(|(n, _)| *n == "path").map(|(_, v)| v));
        match (&**c, path) {
            (Cap::Terminal(t), _) => return Ok(Ok(t.lines(name))),
            (Cap::Files(_), Some(p)) => return files_open(&o, name, p),
            _ => {}
        }
    }
    call(o, name, pos, named, vec![], line).map(Err)
}
// Bez try wariant błędu daje w pętli ten sam komunikat co zwykłe `for`.
pub fn for_lines(r: Result<Lines, V>) -> Result<Lines, Ctl> {
    match r {
        Ok(l) => Ok(l),
        Err(v) => iter_(v).and_then(|_| terr(tr("loop over lines or chunks: expected Terminal or Files", "pętla po lines albo chunks: oczekiwano Terminal albo Files"))),
    }
}

struct Stdin;
impl std::io::Read for Stdin {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        // Pytanie do użytkownika ma się pokazać, zanim program zacznie czekać na odpowiedź.
        out_flush();
        // std::io::stdin czytałoby na zapas do swojego bufora, a wątki czytają od miejsca, w którym jest sam plik.
        #[cfg(unix)]
        return match read_fd(0, b) {
            // Wejście, z którego nie wolno czytać (EBADF), jest puste, tak jak w std::io::stdin.
            Err(e) if e.raw_os_error() == Some(9) => Ok(0),
            r => r,
        };
        #[cfg(not(unix))]
        std::io::stdin().read(b)
    }
}
// Jedno czytanie od bieżącego miejsca. Duży kawałek pliku czyta kilka wątków.
#[cfg(unix)]
fn read_fd(fd: c_int, b: &mut [u8]) -> std::io::Result<usize> {
    unsafe extern "C" {
        fn read(fd: c_int, to: *mut std::ffi::c_void, n: usize) -> isize;
        fn lseek(fd: c_int, at: i64, from: c_int) -> i64;
    }
    // SAFETY: read pisze tylko w b.
    unsafe {
        if b.len() > PARTS && par::ready() {
            // Potok i terminal nie mają pozycji, a rozmiarowi ponad 1 TB nie ufamy (katalog na Linuksie).
            let at = lseek(fd, 0, 1);
            let end = if at < 0 { -1 } else { lseek(fd, 0, 2) };
            let n = if end < 1 << 40 { b.len().min((end - at).max(0) as usize) } else { 0 };
            let all = n > PARTS && read_wide(fd, at, &mut b[..n]);
            if at >= 0 {
                lseek(fd, if all { at + n as i64 } else { at }, 0);
            }
            if all {
                return Ok(n);
            }
        }
        // Dłuższego odczytu niż i32::MAX macOS nie przyjmuje.
        let n = read(fd, b.as_mut_ptr() as *mut _, b.len().min(1 << 30));
        if n < 0 { Err(std::io::Error::last_os_error()) } else { Ok(n as usize) }
    }
}

// Argumenty programu uruchomionego przez `sowa run`; program z rustc ma je w swoim procesie.
static ARGS: std::sync::OnceLock<Vec<std::ffi::OsString>> = std::sync::OnceLock::new();
pub fn set_args(args: Vec<std::ffi::OsString>) {
    let _ = ARGS.set(args);
}
fn prog_args() -> R {
    let own;
    let args = match ARGS.get() {
        Some(a) => a,
        None => {
            own = std::env::args_os().skip(1).collect::<Vec<_>>();
            &own
        }
    };
    let mut out = vec![];
    for (i, a) in args.iter().enumerate() {
        let Some(t) = a.to_str() else { return terr(t!("terminal.args: argument {} is not UTF-8 text", "terminal.args: argument {} nie jest tekstem UTF-8", i + 1)) };
        out.push(s(t));
    }
    Ok(list(out))
}

// Terminal: stdout z buforem, opróżnianym co 64 KB, przed czekaniem na wejście i na sieć, przed
// pisaniem na stderr, przy exit i na końcu run_main. W oknie terminala także po każdym wierszu,
// bo ktoś na niego patrzy, a program może długo liczyć.
thread_local! {
    static TTY: bool = std::io::IsTerminal::is_terminal(&std::io::stdout());
    static OUT: RefCell<String> = RefCell::new(String::with_capacity(1 << 17));
    // Bajty z write_bytes razem z tekstem napisanym przed nimi: wychodzą przed OUT.
    static OUT_BYTES: RefCell<Vec<u8>> = const { RefCell::new(vec![]) };
}
// Ile bajtów tekstu czeka w buforze.
fn out_waiting() -> usize {
    OUT.with(|o| o.borrow().len())
}
fn out_due(b: &[u8]) -> bool {
    b.len() > 1 << 16 || b.last() == Some(&b'\n') && TTY.with(|t| *t)
}
fn out_flush() {
    let bytes = OUT_BYTES.take();
    out_raw(&bytes);
    OUT.with(|o| {
        let mut o = o.borrow_mut();
        out_raw(o.as_bytes());
        o.clear();
    });
}
// Po przepełnieniu stosu, tuż przed końcem programu: wypisuje to, co czeka w buforze.
pub fn out_rescue() {
    out_dump(out_raw);
}
fn out_dump(to: fn(&[u8])) {
    OUT_BYTES.with(|b| b.try_borrow().map_or((), |b| to(&b[..])));
    OUT.with(|o| o.try_borrow().map_or((), |o| to(o.as_bytes())));
}
// Zamknięte wyjście (`sowa run | head -1`) kończy program po cichu, z kodem jak po SIGPIPE.
fn out_raw(b: &[u8]) {
    if b.is_empty() {
        return;
    }
    if TESTS.get() {
        return RUN.with(|r| r.borrow_mut().iter_mut().for_each(|r| r.output.extend_from_slice(b)));
    }
    // Kilka procesów pisze do jednego logu. System nie miesza zapisów, które mają najwyżej tyle bajtów (PIPE_BUF).
    #[cfg(not(any(sowa_mini, target_family = "wasm")))]
    {
        const WHOLE: usize = if cfg!(target_os = "linux") { 4096 } else { 512 };
        let mut rest = b;
        while rest.len() > WHOLE && processes::split() {
            let n = rest[..WHOLE].iter().rposition(|c| *c == b'\n').map_or(WHOLE, |i| i + 1);
            out_all(&rest[..n]);
            rest = &rest[n..];
        }
        out_all(rest);
    }
    #[cfg(any(sowa_mini, target_family = "wasm"))]
    out_all(b);
}
fn out_all(b: &[u8]) {
    use std::io::Write;
    let mut o = std::io::stdout().lock();
    if let Err(e) = o.write_all(b).and_then(|_| o.flush()) {
        if e.kind() == std::io::ErrorKind::BrokenPipe {
            std::process::exit(141);
        }
        eprintln!("{}", tr("program error: terminal.write: write error", "błąd programu: terminal.write: błąd zapisu"));
        std::process::exit(1);
    }
}
fn out_write(t: &str) {
    // Długi tekst idzie prosto na stdout, bez kopii w buforze.
    if t.len() > 1 << 16 {
        out_flush();
        return out_raw(t.as_bytes());
    }
    let full = OUT.with(|o| {
        let mut o = o.borrow_mut();
        o.push_str(t);
        out_due(o.as_bytes())
    });
    if full {
        out_flush();
    }
}
fn out_bytes(b: &[u8]) {
    if b.len() > 1 << 16 {
        out_flush();
        return out_raw(b);
    }
    let full = OUT_BYTES.with(|o| {
        let mut o = o.borrow_mut();
        OUT.with(|t| {
            let mut t = t.borrow_mut();
            o.extend_from_slice(t.as_bytes());
            t.clear();
        });
        o.extend_from_slice(b);
        out_due(&o)
    });
    if full {
        out_flush();
    }
}
// Cały plik albo potok czytany od razu do bufora napisu. Plik ma znany rozmiar, więc wystarcza jedna alokacja.
// Błąd InvalidData: to nie jest tekst UTF-8.
fn read_all(fd: c_int) -> std::io::Result<Str> {
    use std::io::{Error, ErrorKind};
    unsafe extern "C" {
        fn read(fd: c_int, to: *mut std::ffi::c_void, n: usize) -> isize;
        fn lseek(fd: c_int, at: i64, from: c_int) -> i64;
    }
    // SAFETY: read pisze tylko w wolnym miejscu bufora b, a b ma jednego właściciela.
    unsafe {
        // Pozycja w pliku i jego koniec. Potok i terminal nie mają pozycji.
        let at = lseek(fd, 0, 1);
        let end = if at < 0 { -1 } else { lseek(fd, 0, 2) };
        // Jeden bajt więcej, żeby koniec pliku zauważyć bez powiększania bufora. Katalog na Linuksie podaje
        // koniec ok. i64::MAX, więc rozmiarowi ponad 1 GB nie ufamy: bufor rośnie wtedy w trakcie czytania.
        let left = if (1..1 << 30).contains(&end.saturating_sub(at)) { (end - at) as usize + 1 } else { 1 << 14 };
        let (mut b, mut n) = (Buf::new(left), 0);
        // Duży plik czytają i sprawdzają wątki, a pętla niżej dokańcza od miejsca, do którego doszły.
        let mut checked = 0;
        if left > PARTS && par::ready() {
            n = read_parts(fd, at, std::slice::from_raw_parts_mut(Buf::data(b), left - 1));
            checked = n;
        }
        if at >= 0 {
            lseek(fd, at + n as i64, 0);
        }
        let r = loop {
            if n == (*b).cap as usize {
                b = Buf::grow(b, 2 * n);
            }
            // Dłuższego odczytu niż i32::MAX macOS nie przyjmuje.
            let k = read(fd, Buf::data(b).add(n) as *mut _, ((*b).cap as usize - n).min(1 << 30));
            if k > 0 {
                n += k as usize;
                continue;
            }
            let e = Error::last_os_error();
            if k == 0 {
                break Ok(());
            } else if e.kind() != ErrorKind::Interrupted {
                break Err(e);
            }
        };
        let good = checked == n || utf8(std::slice::from_raw_parts(Buf::data(b), n));
        let bad = r.err().or((!good).then(|| Error::new(ErrorKind::InvalidData, "stream did not contain valid UTF-8")));
        if bad.is_some() || n < 16 {
            let t = Str::small(Buf::data(b), if bad.is_some() { 0 } else { n });
            Buf::free(b);
            return bad.map_or(Ok(t), Err);
        }
        if (*b).cap as usize / 4 * 3 > n {
            b = Buf::grow(b, n);
        }
        (*b).used.set(n as u32);
        Ok(Str::heap(b, 0, n))
    }
}
// Od tylu bajtów plik czyta kilka wątków. Więcej niż cztery przeszkadzają sobie w systemie.
const PARTS: usize = 2 << 20;
const READERS: usize = 4;
// Czyta plik od miejsca `at` w kawałkach. Wynik: b.len(), gdy udało się przeczytać wszystko i jest to UTF-8,
// a 0, gdy trzeba zacząć od nowa zwykłym czytaniem.
fn read_parts(fd: c_int, at: i64, b: &mut [u8]) -> usize {
    let (n, to) = (b.len(), b.as_mut_ptr() as usize);
    let good = text_parts(to as *const u8, n, 1 << 20, READERS, &|from, end| {
        // SAFETY: każdy fragment zapisuje tylko jedno wywołanie.
        let part = unsafe { std::slice::from_raw_parts_mut((to + from) as *mut u8, end - from) };
        read_at(fd, at + from as i64, part)
    });
    if good { n } else { 0 }
}
// To samo bez sprawdzania, czy to tekst.
fn read_wide(fd: c_int, at: i64, b: &mut [u8]) -> bool {
    const PART: usize = 1 << 20;
    let (n, to) = (b.len(), b.as_mut_ptr() as usize);
    let bad = core::sync::atomic::AtomicBool::new(false);
    par::run(n.div_ceil(PART), READERS, &|k| {
        let from = k * PART;
        // SAFETY: kawałek k zapisuje tylko to wywołanie.
        let part = unsafe { std::slice::from_raw_parts_mut((to + from) as *mut u8, PART.min(n - from)) };
        if !read_at(fd, at + from as i64, part) {
            bad.store(true, core::sync::atomic::Ordering::Relaxed);
        }
    });
    !bad.into_inner()
}
// Wypełnia b plikiem od miejsca `at`. false: błąd albo koniec pliku.
fn read_at(fd: c_int, at: i64, b: &mut [u8]) -> bool {
    unsafe extern "C" {
        fn pread(fd: c_int, to: *mut std::ffi::c_void, n: usize, at: i64) -> isize;
    }
    let mut i = 0;
    while i < b.len() {
        // SAFETY: pread pisze tylko w b.
        let got = unsafe { pread(fd, b[i..].as_mut_ptr() as *mut _, b.len() - i, at + i as i64) };
        if got <= 0 {
            return false;
        }
        i += got as usize;
    }
    true
}
// Wątki wypełniają b po `size` bajtów i od razu sprawdzają, czy to UTF-8. false: nie jest albo `fill` się nie udało.
fn text_parts(b: *const u8, n: usize, size: usize, most: usize, fill: &dyn Fn(usize, usize) -> bool) -> bool {
    use core::sync::atomic::Ordering::Relaxed;
    let at = b as usize;
    // SAFETY: b ma n bajtów, a fragment jest czytany po zapisaniu.
    let bytes = |from: usize, to: usize| unsafe { std::slice::from_raw_parts((at + from) as *const u8, to - from) };
    let count = n.div_ceil(size);
    let bad = core::sync::atomic::AtomicBool::new(false);
    // Pierwszy początek znaku od i. Znak ma najwyżej trzy dalsze bajty, więc gdy go nie ma, tekst jest zły.
    let next = |b: &[u8], i: usize| (i..b.len().min(i + 4)).find(|i| b[*i] & 0xc0 != 0x80).unwrap_or(b.len().min(i + 4));
    let last = |b: &[u8]| (b.len().saturating_sub(4)..b.len()).rev().find(|i| b[*i] & 0xc0 != 0x80).unwrap_or(b.len());
    par::run(count, most, &|k| {
        let (from, end) = (k * size, n.min((k + 1) * size));
        if !fill(from, end) {
            bad.store(true, Relaxed);
            return;
        }
        let b = bytes(from, end);
        let (first, last) = (if k == 0 { 0 } else { next(b, 0) }, if end == n { b.len() } else { last(b) });
        if first > last || !utf8(&b[first..last]) {
            bad.store(true, Relaxed);
        }
    });
    // Znaki na granicach kawałków.
    let seam = |i: usize| {
        let b = bytes(0, n);
        utf8(&b[i - size + last(&b[i - size..i])..next(b, i)])
    };
    !bad.into_inner() && (1..count).all(|k| seam(k * size))
}
// Czy bajty to UTF-8. Dużo bajtów sprawdzają wątki.
fn utf8_all(b: &[u8]) -> bool {
    if b.len() < 1 << 20 || !par::ready() {
        return utf8(b);
    }
    text_parts(b.as_ptr(), b.len(), 1 << 18, 6, &|_, _| true)
}
// Bajty jako tekst. None: to nie jest UTF-8.
fn text_of(b: &Rc<Vec<u8>>) -> Option<Str> {
    // Mały tekst w dużym bloku trzymałby w pamięci cały blok. W pętli równoległej z tych samych bajtów mogą robić
    // tekst dwa wątki naraz.
    if b.capacity() >= FRONTED && b.len() >= b.capacity() / 2 && b.len() <= 1 << 30 && region() == 0 {
        // SAFETY: blok ma co najmniej FRONTED bajtów, a przydzielił go Small z wyrównaniem najwyżej 16.
        return unsafe { text_in(b) };
    }
    // SAFETY: utf8_all sprawdza to samo, co std::str::from_utf8.
    utf8_all(b).then(|| Str::new(unsafe { std::str::from_utf8_unchecked(b) }))
}
// Tekst w tej samej pamięci, co bajty. Nagłówek jego bufora leży w miejscu, które alokator zostawia przed blokiem,
// a przed nim referencja do bajtów i licznik z Buf::copied. Dopóki tekst żyje, bajty mają więc drugą referencję
// i nikt nie zmieni ich w miejscu.
unsafe fn text_in(b: &Rc<Vec<u8>>) -> Option<Str> {
    // Przez liczbę, bo to pamięć alokatora, a nie samego Vec.
    let h = (b.as_ptr() as usize - BUF) as *mut Buf;
    if (*h).rc.0.load(Relaxed) == 0 {
        if !utf8_all(b) {
            return None;
        }
        let from = (h as *mut u8).sub(FRONT - BUF);
        (from as *mut *const Vec<u8>).write(Rc::into_raw(b.clone()));
        // Nieparzyste i najwyżej tyle, ile jest bajtów, więc nikt tu nic nie dopisze.
        let cap = (b.len() as u32 - 1) | 1;
        h.write(Buf { rc: Count::new(), used: Cell::new(b.len() as u32), cap });
        Buf::copied(h).store(0, Relaxed);
    } else {
        (*h).rc.up();
    }
    Some(Str::heap(h, 0, b.len()))
}
#[repr(C)]
pub struct Sqlite3 {
    _p: [u8; 0],
}
#[repr(C)]
pub struct Stmt3 {
    _p: [u8; 0],
}
// Systemowe SQLite. Runtime ładuje je przez dlopen przy otwarciu bazy, tak jak libcurl, więc program bez
// Db go nie potrzebuje ani przy kompilacji, ani przy uruchomieniu. Pola są w kolejności nazw w sqlite().
#[repr(C)]
struct Sqlite {
    open: unsafe extern "C" fn(*const c_char, *mut *mut Sqlite3) -> c_int,
    close: unsafe extern "C" fn(*mut Sqlite3) -> c_int,
    exec: unsafe extern "C" fn(*mut Sqlite3, *const c_char, *const u8, *mut u8, *mut *mut c_char) -> c_int,
    prepare_v2: unsafe extern "C" fn(*mut Sqlite3, *const c_char, c_int, *mut *mut Stmt3, *mut *const c_char) -> c_int,
    bind_text: unsafe extern "C" fn(*mut Stmt3, c_int, *const c_char, c_int, isize) -> c_int,
    step: unsafe extern "C" fn(*mut Stmt3) -> c_int,
    column_text: unsafe extern "C" fn(*mut Stmt3, c_int) -> *const c_uchar,
    column_bytes: unsafe extern "C" fn(*mut Stmt3, c_int) -> c_int,
    reset: unsafe extern "C" fn(*mut Stmt3) -> c_int,
    finalize: unsafe extern "C" fn(*mut Stmt3) -> c_int,
    errmsg: unsafe extern "C" fn(*mut Sqlite3) -> *const c_char,
    get_autocommit: unsafe extern "C" fn(*mut Sqlite3) -> c_int,
    changes: unsafe extern "C" fn(*mut Sqlite3) -> c_int,
    total_changes: unsafe extern "C" fn(*mut Sqlite3) -> c_int,
    threadsafe: unsafe extern "C" fn() -> c_int,
    wal_hook: unsafe extern "C" fn(*mut Sqlite3, Option<WalHook>, *mut u8) -> *mut u8,
    wal_checkpoint: unsafe extern "C" fn(*mut Sqlite3, *const c_char, c_int, *mut c_int, *mut c_int) -> c_int,
    config: unsafe extern "C" fn(c_int, ...) -> c_int,
}
type WalHook = extern "C" fn(*mut u8, *mut Sqlite3, *const c_char, c_int) -> c_int;
fn sqlite() -> Option<&'static Sqlite> {
    static LIB: std::sync::OnceLock<Option<Sqlite>> = std::sync::OnceLock::new();
    LIB.get_or_init(|| {
        let p: [*mut u8; 18] = dlfuns(
            &[c"/usr/lib/libsqlite3.dylib", c"libsqlite3.so.0", c"libsqlite3.so"],
            [
                c"sqlite3_open",
                c"sqlite3_close",
                c"sqlite3_exec",
                c"sqlite3_prepare_v2",
                c"sqlite3_bind_text",
                c"sqlite3_step",
                c"sqlite3_column_text",
                c"sqlite3_column_bytes",
                c"sqlite3_reset",
                c"sqlite3_finalize",
                c"sqlite3_errmsg",
                c"sqlite3_get_autocommit",
                c"sqlite3_changes",
                c"sqlite3_total_changes",
                c"sqlite3_threadsafe",
                c"sqlite3_wal_hook",
                c"sqlite3_wal_checkpoint_v2",
                c"sqlite3_config",
            ],
        )?;
        let lib = unsafe { std::mem::transmute::<[*mut u8; 18], Sqlite>(p) };
        // SQLite z macOS po każdym poleceniu oddaje systemowi pamięć przeczytanych stron, a przy następnym bierze ją
        // z powrotem. Serwerowi pod obciążeniem zajmowało to piątą część czasu. Zwykłe SQLite tego nie robi: trzyma
        // tyle stron, na ile pozwala `cache_size`, w macOS do 8 MB. Ostatnia z 13 pozycji `sqlite3_pcache_methods2`
        // to `xShrink`, czyli właśnie to oddawanie.
        const GETPCACHE2: c_int = 19;
        const PCACHE2: c_int = 18;
        extern "C" fn keep(_: *mut u8) {}
        let mut cache = [0usize; 13];
        unsafe {
            if (lib.config)(GETPCACHE2, cache.as_mut_ptr()) == 0 {
                cache[12] = keep as extern "C" fn(*mut u8) as usize;
                (lib.config)(PCACHE2, cache.as_ptr());
            }
        }
        Some(lib)
    })
    .as_ref()
}
// Funkcje z biblioteki systemowej: z pierwszej z podanych, która jest w systemie.
fn dlfuns<const N: usize>(libs: &[&CStr], names: [&CStr; N]) -> Option<[*mut u8; N]> {
    let h = libs.iter().map(|l| unsafe { dlopen(l.as_ptr(), 2) }).find(|h| !h.is_null())?;
    let p = names.map(|n| unsafe { dlsym(h, n.as_ptr()) });
    p.iter().all(|x| !x.is_null()).then_some(p)
}
const SQLITE_ROW: c_int = 100;
const SQLITE_DONE: c_int = 101;
const SQLITE_TRANSIENT: isize = -1;

impl Drop for DbShared {
    fn drop(&mut self) {
        #[cfg(not(sowa_mini))]
        self.wal.take();
        unsafe {
            for st in [self.get, self.all, self.save, self.delete, self.begin, self.commit, self.version] {
                (self.lib.finalize)(st);
            }
            (self.lib.close)(self.db);
        }
    }
}

impl DbShared {
    fn err(&self) -> Ctl {
        self.forget();
        Ctl::Db(unsafe { CStr::from_ptr((self.lib.errmsg)(self.db)) }.to_string_lossy().into_owned())
    }
    fn exec(&self, sql: &str) -> Result<(), Ctl> {
        let c = CString::new(sql).unwrap();
        let rc = unsafe { (self.lib.exec)(self.db, c.as_ptr(), std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut()) };
        if rc != 0 { Err(self.err()) } else { Ok(()) }
    }
    fn bind(&self, st: *mut Stmt3, args: &[&str]) {
        for (i, a) in args.iter().enumerate() {
            unsafe { (self.lib.bind_text)(st, i as c_int + 1, a.as_ptr() as *const c_char, a.len() as c_int, SQLITE_TRANSIENT) };
        }
    }
    fn run(&self, st: *mut Stmt3, args: &[&str]) -> Result<(), Ctl> {
        #[cfg(not(sowa_mini))]
        if SERVING.get() {
            self.wal.get_or_init(|| {
                let w = Wal::start(self.lib, self.db, self.path.clone()?)?;
                unsafe { (self.lib.wal_hook)(self.db, Some(wal_grew), &*w as *const Wal as *mut u8) };
                Some(w)
            });
        }
        self.rows(st, args, |_| Ok(()))
    }
    // Wiersze. `row` czyta kolumny przez column, a ich tekst leży w buforze SQLite, więc nic się nie kopiuje.
    fn rows(&self, st: *mut Stmt3, args: &[&str], mut row: impl FnMut(&DbRow) -> Result<(), Ctl>) -> Result<(), Ctl> {
        // Wspólną transakcję ma inna baza albo SQLite cofnął ją po błędzie. Inna może być w tym samym pliku, a wtedy nie
        // widać w niej niezatwierdzonych zmian.
        #[cfg(not(sowa_mini))]
        if GROUP.get() == Group::Open && self.idle() {
            return Err(over_again());
        }
        let _reset = Reset(self.lib, st);
        self.bind(st, args);
        loop {
            match unsafe { (self.lib.step)(st) } {
                SQLITE_ROW => row(&DbRow(self.lib, st))?,
                SQLITE_DONE => return Ok(()),
                _ => return Err(self.err()),
            }
        }
    }
    // Zapis jednego wiersza. Lista w pamięci dowiaduje się o nim od razu, a zmieni się przy następnym odczycie.
    fn change(&self, st: *mut Stmt3, coll: &str, key: String, json: Option<String>) -> Result<(), Ctl> {
        let total = || unsafe { (self.lib.total_changes)(self.db) };
        let before = total();
        match &json {
            Some(j) => self.run(st, &[coll, &key, j])?,
            None => self.run(st, &[coll, &key])?,
        }
        match (unsafe { (self.lib.changes)(self.db) }, total().wrapping_sub(before)) {
            (0, 0) => {}
            (1, 1) => self.memo.borrow_mut().note(coll, key, json),
            // Coś jeszcze zmienił wyzwalacz, który ktoś dodał do pliku bazy.
            _ => self.forget(),
        }
        Ok(())
    }
    fn forget(&self) {
        *self.memo.borrow_mut() = Memo::default();
    }
    // Żadna transakcja nie jest otwarta.
    fn idle(&self) -> bool {
        unsafe { (self.lib.get_autocommit)(self.db) != 0 }
    }
    // Przed każdym zapisem i transakcją: w serwerze pierwszy zapis może otworzyć wspólną transakcję.
    #[cfg(not(sowa_mini))]
    fn join(self: &Dc<Self>) {
        if GROUP.get() == Group::May {
            GROUP.set(Group::No);
            // Baza w pamięci nie czeka na dysk, a gdy pisze akurat inny program, BEGIN IMMEDIATE się nie uda.
            if self.path.is_some() && self.exec("BEGIN IMMEDIATE").is_ok() {
                GROUP_DB.set(Some(self.clone()));
                GROUP.set(Group::Open);
            }
        }
    }
    #[cfg(sowa_mini)]
    fn join(self: &Dc<Self>) {}
    // Przed każdym odczytem i zapisem klucza albo całej kolekcji (None): `crew` pilnuje, żeby żądania, które czekają
    // na odpowiedź z sieci, nie zmieniały sobie nawzajem danych.
    #[cfg(not(sowa_mini))]
    fn touch(&self, coll: &str, key: Option<&str>, write: bool) -> Result<(), Ctl> {
        if !crew::on() {
            return Ok(());
        }
        let file = *self.file.get_or_init(|| {
            use std::hash::{Hash, Hasher};
            let Some(p) = &self.path else { return self as *const DbShared as usize };
            // Ścieżka pochodzi z sowa.toml, więc jest w UTF-8.
            let p = p.to_string_lossy().into_owned();
            let mut h = std::hash::DefaultHasher::new();
            std::fs::canonicalize(&p).unwrap_or(p.into()).hash(&mut h);
            h.finish() as usize
        });
        crew::touch(file, coll, key, write)
    }
    #[cfg(sowa_mini)]
    fn touch(&self, _: &str, _: Option<&str>, _: bool) -> Result<(), Ctl> {
        Ok(())
    }
    // Zapis, który nie jest częścią większej transakcji, zostaje w bazie od razu.
    fn lasting(&self) -> Result<(), Ctl> {
        #[cfg(not(sowa_mini))]
        if crew::on() && GROUP.get() != Group::Open && self.idle() {
            return crew::fix();
        }
        Ok(())
    }
}
// Wiersz, na którym stoi zapytanie.
struct DbRow(&'static Sqlite, *mut Stmt3);
impl DbRow {
    fn bytes(&self, i: c_int) -> &[u8] {
        // SAFETY: bufor jest ważny do następnego step albo reset, a DbRow istnieje tylko w czasie wywołania `row`.
        unsafe { std::slice::from_raw_parts((self.0.column_text)(self.1, i), (self.0.column_bytes)(self.1, i) as usize) }
    }
    fn text(&self, i: c_int) -> Cow<'_, str> {
        let b = self.bytes(i);
        std::str::from_utf8(b).map_or_else(|_| String::from_utf8_lossy(b), Cow::Borrowed)
    }
}

// Dziennik bazy (WAL) w serwerze. SQLite dopisuje zmiany do dziennika, a co WAL_COPY stron przepisuje je do pliku bazy
// i dopiero wtedy czeka na dysk. Zwykle robi to zapis, który akurat trafił na tę stronę, i trwa sto razy dłużej niż inne.
// W serwerze robi to osobny wątek na własnym połączeniu, więc żądania na to nie czekają. Dziennik zaczyna się od nowa
// tylko wtedy, gdy przepisano go do końca, a przy ciągłych zapisach wątek zawsze jest trochę w tyle. Dlatego od WAL_MAX
// stron (16 MB) przepisuje go zapis, jak zwykle.
//
// SQLite przed wersją 3.51.3 ma błąd (https://www.sqlite.org/wal.html#walresetbug): może uszkodzić bazę, gdy ktoś zaczyna
// przepisywać dziennik już przepisany do końca, a zapis w tej samej chwili zaczyna go od nowa. macOS ma wersję 3.43.
// Dlatego w całym programie dziennik przepisuje tylko jeden wątek naraz, a zadanie dostaje dopiero, gdy już przy
// poprzednim zapisie nikt nie przepisywał. Wtedy ostatni zapis jest w dzienniku jeszcze nieprzepisany, a takiego
// dziennika SQLite nie zaczyna od nowa.
#[cfg(not(sowa_mini))]
struct Wal {
    lib: &'static Sqlite,
    // Ile stron miał dziennik, gdy ostatnio zaczęto go przepisywać.
    last: Cell<c_int>,
    end: std::sync::Arc<std::sync::atomic::AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}
#[cfg(not(sowa_mini))]
const WAL_COPY: c_int = 1000;
#[cfg(not(sowa_mini))]
const WAL_MAX: c_int = 4000;
// Baza, której dziennik ma teraz przepisać jej wątek. 0: wszystkie wątki są wolne.
#[cfg(not(sowa_mini))]
static WAL_JOB: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);
#[cfg(not(sowa_mini))]
thread_local! {
    // Czy wątki były wolne przy poprzednim zapisie, w którejkolwiek bazie, bo dwie mogą być w jednym pliku.
    static WAL_FREE: Cell<bool> = const { Cell::new(true) };
}
#[cfg(not(sowa_mini))]
impl Wal {
    fn start(lib: &'static Sqlite, db: *mut Sqlite3, path: CString) -> Option<Box<Wal>> {
        // Biblioteka zbudowana bez obsługi wątków.
        if unsafe { (lib.threadsafe)() } == 0 {
            return None;
        }
        let end = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (stop, job) = (end.clone(), db as usize);
        let copy = move || {
            let mut db = std::ptr::null_mut();
            unsafe {
                // Bez żadnego odczytu połączenie jeszcze nie wie, że baza ma dziennik.
                let open = (lib.open)(path.as_ptr(), &mut db) == 0
                    && (lib.exec)(db, c"PRAGMA user_version".as_ptr(), std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut()) == 0;
                loop {
                    if WAL_JOB.load(std::sync::atomic::Ordering::Acquire) == job {
                        // Bez połączenia zostaje przepisywanie przez zapis.
                        if open {
                            wal_copy(lib, db);
                        }
                        WAL_JOB.store(0, std::sync::atomic::Ordering::Release);
                    } else if stop.load(std::sync::atomic::Ordering::Acquire) {
                        break;
                    } else {
                        std::thread::park();
                    }
                }
                (lib.close)(db);
            }
        };
        let thread = std::thread::Builder::new().name("sowa-baza".into()).stack_size(512 << 10).spawn(copy).ok()?;
        Some(Box::new(Wal { lib, last: Cell::new(0), end, thread: Some(thread) }))
    }
}
#[cfg(not(sowa_mini))]
impl Drop for Wal {
    // Połączenie wątku zamyka się pierwsze, więc główne przepisze resztę dziennika i usunie jego plik.
    fn drop(&mut self) {
        self.end.store(true, std::sync::atomic::Ordering::Release);
        if let Some(t) = self.thread.take() {
            t.thread().unpark();
            let _ = t.join();
        }
    }
}
// Przepisuje tyle, ile się da bez czekania na innych.
#[cfg(not(sowa_mini))]
fn wal_copy(lib: &Sqlite, db: *mut Sqlite3) {
    const PASSIVE: c_int = 0;
    unsafe { (lib.wal_checkpoint)(db, std::ptr::null(), PASSIVE, std::ptr::null_mut(), std::ptr::null_mut()) };
}
// SQLite woła to po każdym zatwierdzonym zapisie. `pages`: ile stron ma dziennik.
#[cfg(not(sowa_mini))]
extern "C" fn wal_grew(w: *mut u8, db: *mut Sqlite3, _: *const c_char, pages: c_int) -> c_int {
    // SAFETY: to Wal z DbShared, a DbShared usuwa go dopiero przed zamknięciem bazy, bez zapisów pomiędzy.
    let w = unsafe { &*(w as *const Wal) };
    let free = WAL_JOB.load(std::sync::atomic::Ordering::Acquire) == 0;
    let free = WAL_FREE.replace(free) && free;
    if pages < w.last.get() {
        w.last.set(0);
    }
    if free && pages - w.last.get() >= WAL_COPY {
        w.last.set(pages);
        if pages >= WAL_MAX {
            wal_copy(w.lib, db);
        } else if let Some(t) = &w.thread {
            WAL_FREE.set(false);
            WAL_JOB.store(db as usize, std::sync::atomic::Ordering::Release);
            t.thread().unpark();
        }
    }
    0
}

// Zapytanie do użycia od nowa, także po błędzie i po panice w `row`: niedokończone trzymałoby blokadę bazy.
struct Reset(&'static Sqlite, *mut Stmt3);
impl Drop for Reset {
    fn drop(&mut self) {
        unsafe { (self.0.reset)(self.1) };
    }
}

// Transakcja w toku. Bez zatwierdzenia (błąd w środku, nieudany zapis, panika w żądaniu) jest cofana.
struct Undo<'a>(&'a DbShared, &'static str);
impl Drop for Undo<'_> {
    fn drop(&mut self) {
        if !self.1.is_empty() {
            // Po niektórych błędach SQLite cofa transakcję sam i wtedy nie ma już czego cofać.
            let _ = self.0.exec(self.1);
            self.0.forget();
        }
    }
}

// Metody uprawnienia Db.
pub trait DbCalls {
    fn call(self: Dc<Self>, depth: u32, name: &str, arg: &dyn Fn(usize, &str) -> V, targs: &[T]) -> R;
    // JSON i klucz każdej wartości z kolekcji.
    fn each(&self, coll: &str, row: &mut dyn FnMut(&str, &[u8]) -> Result<(), Ctl>) -> Result<(), Ctl>;
    // Wyjmuje kolekcję z pamięci. None: program nie czytał jej jeszcze jako listy tego typu.
    fn recall(&self, coll: &str, t: &T) -> Result<Option<Kept>, Ctl>;
    fn keep(&self, k: Kept);
    fn touch_all(&self, coll: &str) -> Result<(), Ctl>;
    // Zatwierdza albo cofa wspólną transakcję. Zwraca, czy się udało.
    fn end(&self, save: bool) -> bool;
}

// Kolekcje w pamięci. Kolekcja, którą program czyta przez `all` drugi raz, zostaje jako gotowa lista. Zapis dodaje
// do niej tylko swój JSON, a następny odczyt wpisuje go na miejsce. Bez tego serwer przy każdym żądaniu czytałby
// wszystkie wiersze z bazy i zamieniał je z JSON-a. Lista jest taka jak prosto z bazy:
// - zmieniony wiersz powstaje z zapisanego JSON-a tą samą drogą,
// - zmianę, którą zrobił inny program, zdradza PRAGMA data_version,
// - po błędzie bazy i po cofniętej transakcji pamięć jest pusta.
#[derive(Default)]
struct Memo {
    all: Vec<Kept>,
    version: Option<i64>,
}
pub struct Kept {
    coll: String,
    t: T,
    // Listed<X>. None: był dopiero jeden odczyt.
    list: Option<Box<dyn std::any::Any>>,
    // Zmiany od ostatniego odczytu: klucz i JSON albo None, gdy wartość usunięto.
    fresh: Vec<(String, Option<String>)>,
    size: usize,
}
struct Listed<X: 'static> {
    keys: Vec<String>,
    rows: Rc<Vec<X>>,
}
// Najwięcej kolekcji i najwięcej zmian, które w jednej kolekcji czekają na odczyt.
const MEMO_MAX: usize = 64;
// Najwięcej miejsca na kolekcje jednej bazy: klucze, JSON i ROW_SIZE na każdy wiersz.
const MEMO_SIZE: usize = 32 << 20;
const ROW_SIZE: usize = 100;

impl Memo {
    fn note(&mut self, coll: &str, key: String, json: Option<String>) {
        let Some(i) = self.all.iter().position(|k| k.coll == coll) else { return };
        let k = &mut self.all[i];
        k.size += ROW_SIZE + key.len() + json.as_ref().map_or(0, String::len);
        k.fresh.push((key, json));
        if k.fresh.len() > MEMO_MAX || k.size > MEMO_SIZE {
            self.all.swap_remove(i);
        }
    }
}
impl<X: Val> Listed<X> {
    fn update(&mut self, t: &Ty, fresh: Vec<(String, Option<String>)>) -> Result<(), Ctl> {
        for (key, json) in fresh {
            let x: Option<X> = json.map(|j| from_text(t, &j, DB_DEPTH)).transpose()?;
            let rows = Rc::make_mut(&mut self.rows);
            match (self.keys.binary_search(&key), x) {
                (Ok(i), Some(x)) => rows[i] = x,
                (Ok(i), None) => {
                    self.keys.remove(i);
                    rows.remove(i);
                }
                (Err(i), Some(x)) => {
                    self.keys.insert(i, key);
                    rows.insert(i, x);
                }
                (Err(_), None) => {}
            }
        }
        Ok(())
    }
}

// Wartość zapisana w bazie. Gdy nie pasuje do typu, komunikat mówi, z której jest kolekcji. Klucza nie podaje,
// bo bywa tajny, np. klucz sesji.
fn from_row<X: Val>(t: &T, coll: &str, json: &str) -> Result<X, Ctl> {
    from_text(t, json, DB_DEPTH).map_err(|e| misplaced(e, coll))
}
#[cold]
#[inline(never)]
fn misplaced(mut e: Ctl, coll: &str) -> Ctl {
    if let Why::Type(m) = &mut e.0.why {
        *m = t!("collection {}: {}", "kolekcja {}: {}", coll, m);
    }
    e
}

fn db_list<X: Val>(db: &dyn DbCalls, coll: &str, t: &T) -> Result<Rc<Vec<X>>, Ctl> {
    db.touch_all(coll)?;
    let kept = db.recall(coll, t)?;
    let mut keep = kept.is_some();
    if let Some(Kept { coll, t, list: Some(l), fresh, size }) = kept {
        if let Ok(mut l) = l.downcast::<Listed<X>>() {
            // Gdy zapisana wartość nie pasuje do typu, błąd zgłosi zwykły odczyt.
            if l.update(&t, fresh).is_ok() {
                let rows = l.rows.clone();
                db.keep(Kept { coll, t, list: Some(l), fresh: vec![], size });
                return Ok(rows);
            }
        }
    }
    let (mut keys, mut rows, mut size) = (vec![], vec![], 0);
    db.each(coll, &mut |json, key| {
        rows.push(from_row(t, coll, json)?);
        size += ROW_SIZE + key.len() + json.len();
        if keep {
            // Klucze spoza UTF-8 i ułożone inaczej niż w Ruście (baza w UTF-16) mógł zapisać tylko inny program.
            match std::str::from_utf8(key) {
                Ok(k) if size <= MEMO_SIZE && keys.last().is_none_or(|l: &String| &**l < k) => keys.push(k.to_string()),
                _ => keep = false,
            }
        }
        Ok(())
    })?;
    let rows = Rc::new(rows);
    if size <= MEMO_SIZE {
        let list = keep.then(|| Box::new(Listed { keys, rows: rows.clone() }) as Box<dyn std::any::Any>);
        db.keep(Kept { coll: coll.into(), t: t.clone(), list, fresh: vec![], size });
    }
    Ok(rows)
}
impl DbCalls for DbShared {
    fn each(&self, coll: &str, row: &mut dyn FnMut(&str, &[u8]) -> Result<(), Ctl>) -> Result<(), Ctl> {
        self.rows(self.all, &[coll], |r| row(&r.text(0), r.bytes(1)))
    }
    fn recall(&self, coll: &str, t: &T) -> Result<Option<Kept>, Ctl> {
        let Some(i) = self.memo.borrow().all.iter().position(|k| k.coll == coll) else { return Ok(None) };
        let mut now = None;
        self.rows(self.version, &[], |r| {
            now = r.text(0).parse().ok();
            Ok(())
        })?;
        let mut m = self.memo.borrow_mut();
        if std::mem::replace(&mut m.version, now).is_some_and(|v| Some(v) != now) {
            m.all.clear();
            return Ok(None);
        }
        // Ten sam typ: z tego samego miejsca w programie albo o tej samej nazwie.
        let same = |k: &Kept| Rc::ptr_eq(&k.t, t) || matches!((&*k.t, &**t), (Ty::Ref(a, _), Ty::Ref(b, _)) if a == b);
        Ok(Some(m.all.swap_remove(i)).filter(same))
    }
    fn keep(&self, k: Kept) {
        let all = &mut self.memo.borrow_mut().all;
        if all.len() >= MEMO_MAX || k.size + all.iter().map(|k| k.size).sum::<usize>() > MEMO_SIZE {
            all.clear();
        }
        all.push(k);
    }
    fn touch_all(&self, coll: &str) -> Result<(), Ctl> {
        self.touch(coll, None, false)
    }
    fn end(&self, save: bool) -> bool {
        let done = save && self.exec("COMMIT").is_ok();
        if !done {
            // Po niektórych błędach SQLite cofa transakcję sam i wtedy nie ma już czego cofać.
            let _ = self.exec("ROLLBACK");
            self.forget();
        }
        done
    }
    fn call(self: Dc<Self>, depth: u32, name: &str, arg: &dyn Fn(usize, &str) -> V, targs: &[T]) -> R {
        match name {
            "get" => {
                let key = disp(&arg(1, "key"));
                let coll = disp(&arg(0, "collection"));
                let t = targs.first().cloned().unwrap_or_else(tany);
                let mut got = Ok(vsing("NoRow"));
                self.touch(&coll, Some(&key), false)?;
                self.rows(self.get, &[&coll, &key], |r| {
                    got = from_row(&t, &coll, &r.text(0));
                    Ok(())
                })?;
                got
            }
            "all" => {
                let t = targs.first().cloned().unwrap_or_else(tany);
                Ok(V::List(db_list(&*self, &disp(&arg(0, "collection")), &t)?))
            }
            "save" => {
                let (coll, key, val) = (disp(&arg(0, "collection")), disp(&arg(1, "key")), json(&arg(2, "value"))?);
                self.touch(&coll, Some(&key), true)?;
                self.join();
                self.lasting()?;
                self.change(self.save, &coll, key, Some(val))?;
                Ok(V::Unit)
            }
            "delete" => {
                let (coll, key) = (disp(&arg(0, "collection")), disp(&arg(1, "key")));
                self.touch(&coll, Some(&key), true)?;
                self.join();
                self.lasting()?;
                self.change(self.delete, &coll, key, None)?;
                Ok(V::Unit)
            }
            // Punkt zapisu ma zawsze tę samą nazwę: w transakcji w transakcji SQLite bierze ostatni.
            _ => loop {
                let f = arg(0, "");
                self.join();
                let outer = self.idle();
                self.run(self.begin, &[])?;
                let mut undo = Undo(&self, if outer { "ROLLBACK" } else { "ROLLBACK TO sowa; RELEASE sowa" });
                let inner = V::Cap(Rc::new(Cap::Db(self.clone(), depth + 1)));
                #[cfg(not(sowa_mini))]
                let inside = crew::Inside::new();
                let r = enter_fn(&f, inner);
                #[cfg(not(sowa_mini))]
                drop(inside);
                // `try` z błędem kończy transakcję bez zatwierdzenia, a ten błąd jest jej wynikiem.
                if matches!(&r, Err(e) if matches!(e.0.why, Why::Tried(_))) {
                    return r.or_else(settled);
                }
                // Żądanie, które niczego jeszcze nie wysłało, nie zapisze niczego poza wspólnym zapisem, dopóki
                // czeka na te same dane inne.
                #[cfg(not(sowa_mini))]
                let r = match r {
                    Ok(r) if outer && crew::on() => crew::fix().map(|_| r),
                    r => r,
                };
                return match r.and_then(|r| self.run(self.commit, &[]).map(|_| r)) {
                    Ok(r) => {
                        undo.1 = "";
                        Ok(r)
                    }
                    // Po niektórych błędach SQLite sam cofa całość. Wtedy o błędzie musi wiedzieć zewnętrzna
                    // transakcja, bo jej wcześniejszych zmian też już nie ma.
                    Err(e) if matches!(e.0.why, Why::Db(_)) && (outer || !self.idle()) => Ok(vsing("DbError")),
                    // Dane zajęło żądanie, które czeka na odpowiedź z sieci. Lambda nie zmienia zmiennych spoza
                    // siebie, więc po jego końcu można zacząć ją od nowa. Gdy to transakcja w transakcji innej bazy,
                    // od nowa zaczyna zewnętrzna: czekając z otwartą, wciągnęłaby w nią cudze zapisy.
                    #[cfg(not(sowa_mini))]
                    Err(_) if outer && crew::postponed() => {
                        drop(undo);
                        crew::wait_turn();
                        request_in_time()?;
                        continue;
                    }
                    Err(e) => Err(e),
                };
            },
        }
    }
}

fn mkdb(path: &str) -> Result<V, Ctl> {
    let c = CString::new(path).unwrap();
    let Some(lib) = sqlite() else { return terr(tr("Db: the libsqlite3 library was not found", "Db: nie znaleziono biblioteki libsqlite3")) };
    let mut db = std::ptr::null_mut();
    if unsafe { (lib.open)(c.as_ptr(), &mut db) } != 0 {
        return terr(t!("Db: cannot open {}", "Db: nie da się otworzyć {}", path));
    }
    let mut sh = DbShared {
        lib,
        db,
        get: std::ptr::null_mut(),
        all: std::ptr::null_mut(),
        save: std::ptr::null_mut(),
        delete: std::ptr::null_mut(),
        begin: std::ptr::null_mut(),
        commit: std::ptr::null_mut(),
        version: std::ptr::null_mut(),
        memo: RefCell::default(),
        path: (path != ":memory:").then_some(c),
        #[cfg(not(sowa_mini))]
        wal: OnceCell::new(),
        #[cfg(not(sowa_mini))]
        file: OnceCell::new(),
    };
    if path != ":memory:" {
        // SQLite z macOS po przepisaniu dziennika do bazy obcina jego plik do 32 KB, więc następne zapisy od nowa go
        // powiększają i trwają o jedną czwartą dłużej. Bez limitu, jak w zwykłym SQLite, plik zostaje.
        sh.exec("PRAGMA journal_mode = WAL; PRAGMA journal_size_limit = -1")?;
    }
    sh.exec("CREATE TABLE IF NOT EXISTS sowa_kv (collection TEXT NOT NULL, key TEXT NOT NULL, value TEXT NOT NULL, PRIMARY KEY (collection, key))")?;
    let prep = |sql: &str| -> Result<*mut Stmt3, Ctl> {
        let c = CString::new(sql).unwrap();
        let mut st = std::ptr::null_mut();
        if unsafe { (lib.prepare_v2)(db, c.as_ptr(), -1, &mut st, std::ptr::null_mut()) } != 0 {
            return Err(Ctl::Db(unsafe { CStr::from_ptr((lib.errmsg)(db)) }.to_string_lossy().into_owned()));
        }
        Ok(st)
    };
    sh.get = prep("SELECT value FROM sowa_kv WHERE collection = ?1 AND key = ?2")?;
    sh.all = prep("SELECT value, key FROM sowa_kv WHERE collection = ?1 ORDER BY key")?;
    sh.save = prep(
        "INSERT INTO sowa_kv (collection, key, value) VALUES (?1, ?2, ?3) ON CONFLICT (collection, key) DO UPDATE SET value = excluded.value",
    )?;
    sh.delete = prep("DELETE FROM sowa_kv WHERE collection = ?1 AND key = ?2")?;
    sh.begin = prep("SAVEPOINT sowa")?;
    sh.commit = prep("RELEASE sowa")?;
    sh.version = prep("PRAGMA data_version")?;
    Ok(V::Cap(Rc::new(Cap::Db(Dc::new(sh), 0))))
}

#[repr(C)]
struct Tm {
    sec: c_int,
    min: c_int,
    hour: c_int,
    mday: c_int,
    mon: c_int,
    year: c_int,
    wday: c_int,
    yday: c_int,
    isdst: c_int,
    gmtoff: c_long,
    zone: *const c_char,
    // Biblioteka C dla WASI ma tu jeszcze jedno pole.
    #[cfg(target_family = "wasm")]
    nsec: c_int,
}
unsafe extern "C" {
    fn time(t: *mut i64) -> i64;
    fn localtime_r(t: *const i64, tm: *mut Tm) -> *mut Tm;
}
fn now_dt() -> V {
    unsafe {
        let t = time(std::ptr::null_mut());
        let mut tm: Tm = std::mem::zeroed();
        localtime_r(&t, &mut tm);
        mkdt(tm.year as i64 + 1900, tm.mon as i64 + 1, tm.mday as i64, tm.hour as i64, tm.min as i64, tm.sec as i64)
    }
}

fn utc_dt() -> V {
    later(&V::DT(1970, 1, 1, 0, 0, 0), unsafe { time(std::ptr::null_mut()) })
}

// Chwila `s` sekund po `t`.
fn later(t: &V, s: i64) -> V {
    let &V::DT(y, mo, d, h, mi, sec) = t else { return t.clone() };
    let secs = (h as i64 * 60 + mi as i64) * 60 + sec as i64 + s;
    // Dni od 1 marca roku 0: dzień przestępny wypada wtedy na końcu roku, a 400 lat to zawsze 146097 dni.
    let (m, y) = ((mo as i64 + 9) % 12, y as i64 - (mo < 3) as i64);
    let days = y * 365 + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + (m * 153 + 2) / 5 + d as i64 - 1 + secs / 86400;
    let (era, day) = (days.div_euclid(146097), days.rem_euclid(146097));
    let year = (day - day / 1460 + day / 36524 - day / 146096) / 365;
    let rest = day - (year * 365 + year / 4 - year / 100);
    let m = (rest * 5 + 2) / 153;
    let mo = (m + 2) % 12 + 1;
    let s = secs % 86400;
    mkdt(era * 400 + year + (mo < 3) as i64, mo, rest - (m * 153 + 2) / 5 + 1, s / 3600, s / 60 % 60, s % 60)
}

// clock.sleep. W serwerze śpi samo żądanie, a inne idą dalej. Poza nim, także w transakcji, śpi cały program.
fn sleep(ms: i64) -> Result<(), Ctl> {
    // Ponad 30 lat wystarczy, a większe liczby nie mieszczą się w zegarach systemów.
    let long = std::time::Duration::from_millis(ms.min(1 << 40) as u64);
    #[cfg(not(sowa_mini))]
    if crew::nap(long) {
        return request_in_time();
    }
    #[cfg(not(sowa_mini))]
    let long = UNTIL.get().map_or(long, |t| long.min(t.saturating_duration_since(std::time::Instant::now())));
    out_flush();
    idle(|| std::thread::sleep(long));
    #[cfg(not(sowa_mini))]
    request_in_time()?;
    Ok(())
}

// ---------- Files i ExecutableFiles ----------

// Runtime sięga do katalogu tylko przez dyn, a `files_new` wpisuje do Spec dopiero codegen, więc program
// bez zasobów Files i ExecutableFiles nie ma tego kodu.
pub trait FilesApi {
    fn open(&self, path: &str, wh: &str) -> Result<Lines, FileErr>;
    fn call(&self, c: &V, name: &str, path: V, data: V) -> R;
    fn executable(&self, path: V, data: V) -> R;
}

pub enum FileErr {
    NoFile,
    Refused,
}
use FileErr::{NoFile, Refused};
impl FileErr {
    fn v(self) -> V {
        vsing(match self {
            NoFile => "NoFile",
            Refused => "FileRefused",
        })
    }
}

// Otwarcie pliku dla lines, bez bufora; NoFile albo FileRefused jako wartość.
pub fn files_open(c: &V, name: &str, path: &V) -> Result<Result<Lines, V>, Ctl> {
    let p = st(path, &format!("files.{}", name))?;
    match c {
        V::Cap(c) => match &**c {
            Cap::Files(d) => Ok(d.open(&p, &format!("files.{}({})", name, p)).map_err(FileErr::v)),
            _ => terr(t!("files.{}: expected Files, found {}", "files.{}: oczekiwano Files, jest {}", name, c.name())),
        },
        _ => terr(t!("files.{}: expected Files, found {}", "files.{}: oczekiwano Files, jest {}", name, show(c))),
    }
}

#[cfg(not(sowa_mini))]
pub use files::*;
#[cfg(not(sowa_mini))]
mod files {
    use super::*;

    // Katalog z sowa.toml. W pamięci ("memory") zaczyna się pusty przy każdym przykładzie i ma dawać
    // te same wyniki co na dysku, więc obie wersje mają wspólne reguły: ścieżkę rozwija files_path,
    // brak pliku to NoFile, a każda inna przeszkoda to FileRefused.
    pub enum FilesDir {
        // Po rozwinięciu dowiązań, bo z tym porównuje się rozwinięte ścieżki.
        Disk(std::path::PathBuf),
        // Ścieżka → treść, None to katalog. Każdy plik ma wpisy wszystkich swoich katalogów.
        // W przeglądarce dir z sowa.toml też jest w pamięci, a strona trzyma kopię pod tą nazwą.
        Mem(RefCell<MemFiles>, Option<&'static str>),
        // Katalog `static`, tylko do odczytu: drzewo nazw bez treści i miejsce, z którego ją wziąć.
        Static(RefCell<MemFiles>, Public),
    }

    pub fn files_new(sp: &Spec) -> R {
        let d = Box::new(FilesDir::new(sp)?);
        Ok(V::Cap(Rc::new(if sp.ty == "ExecutableFiles" { Cap::ExecutableFiles(d) } else { Cap::Files(d) })))
    }

    impl From<std::io::Error> for FileErr {
        fn from(e: std::io::Error) -> FileErr {
            if e.kind() == std::io::ErrorKind::NotFound { NoFile } else { Refused }
        }
    }

    impl FilesDir {
        fn new(sp: &Spec) -> Result<FilesDir, Ctl> {
            if let Some(public) = sp.public {
                let Ok(names) = public.names() else { return terr(tr("Files: cannot read the static directory from sowa.toml", "Files: nie można odczytać katalogu static z sowa.toml")) };
                let mut tree = MemFiles::new();
                for n in names {
                    let _ = mem_write(&mut tree, &n, &[], false);
                }
                return Ok(FilesDir::Static(RefCell::new(tree), public));
            }
            match sp.dir {
                None => terr(t!("{}: dir is missing in sowa.toml (a directory with files, e.g. dir = \"data\")", "{}: brak dir w sowa.toml (katalog z plikami, np. dir = \"dane\")", sp.ty)),
                Some("memory") => Ok(FilesDir::Mem(Default::default(), None)),
                #[cfg(target_family = "wasm")]
                Some(d) => {
                    let mut m = MemFiles::new();
                    for (name, data) in page::files(d)? {
                        let _ = mem_path(&name).and_then(|p| mem_write(&mut m, &p, &data, false));
                    }
                    Ok(FilesDir::Mem(RefCell::new(m), Some(d)))
                }
                // Aplikacja na iPhonie może pisać tylko w swoich danych, a katalogu nikt by jej tam nie założył.
                #[cfg(target_os = "macos")]
                Some(d) if on_iphone() => {
                    let home = std::env::var_os("HOME").unwrap_or_default();
                    let all = std::path::Path::new(&home).join("Library/Application Support").join(d);
                    match std::fs::create_dir_all(&all).and_then(|()| all.canonicalize()) {
                        Ok(p) => Ok(FilesDir::Disk(p)),
                        Err(e) => terr(t!("{}: cannot create directory {}: {}", "{}: nie można utworzyć katalogu {}: {}", sp.ty, d, e)),
                    }
                }
                #[cfg(not(target_family = "wasm"))]
                Some(d) => match std::fs::canonicalize(d) {
                    Ok(p) if p.is_dir() => Ok(FilesDir::Disk(p)),
                    Ok(_) => terr(t!("{}: {} is a file, and dir in sowa.toml must be a directory", "{}: {} to plik, a dir w sowa.toml ma być katalogiem", sp.ty, d)),
                    Err(_) => terr(t!("{}: there is no directory {} (dir in sowa.toml)", "{}: nie ma katalogu {} (dir w sowa.toml)", sp.ty, d)),
                },
            }
        }

        fn read(&self, path: &str) -> Result<Rc<Vec<u8>>, FileErr> {
            match self {
                FilesDir::Disk(root) => Ok(Rc::new(std::fs::read(disk_path(root, path)?)?)),
                FilesDir::Mem(m, _) => mem_get(&m.borrow(), &mem_path(path)?)?.ok_or(Refused),
                FilesDir::Static(m, public) => {
                    let p = mem_path(path)?;
                    mem_get(&m.borrow(), &p)?.ok_or(Refused)?;
                    Ok(Rc::new(public.read(&p).ok_or(NoFile)?.into_owned()))
                }
            }
        }

        // None: plik nie jest tekstem UTF-8.
        fn text(&self, path: &str) -> Result<Option<Str>, FileErr> {
            use std::os::fd::AsRawFd;
            if let FilesDir::Disk(root) = self {
                return match read_all(std::fs::File::open(disk_path(root, path)?)?.as_raw_fd()) {
                    Ok(t) => Ok(Some(t)),
                    Err(e) if e.kind() == std::io::ErrorKind::InvalidData => Ok(None),
                    Err(e) => Err(e.into()),
                };
            }
            Ok(std::str::from_utf8(&self.read(path)?).ok().map(Str::new))
        }

        fn write(&self, path: &str, data: &[u8], append: bool) -> Result<Result<(), FileErr>, Ctl> {
            match self {
                FilesDir::Disk(root) => match disk_path(root, path) {
                    Ok(p) => {
                        if !append {
                            finish_reading(&p)?;
                        }
                        Ok(disk_write(&p, data, append).map_err(FileErr::from))
                    }
                    Err(e) => Ok(Err(e)),
                },
                FilesDir::Mem(m, dir) => Ok(mem_path(path).and_then(|p| {
                    let mut m = m.borrow_mut();
                    let old = m.get(&p).cloned();
                    mem_write(&mut m, &p, data, append)?;
                    let kept = keep(*dir, &p, m.get(&p).and_then(|f| f.as_deref()).map(|f| f.as_slice()));
                    if kept.is_err() {
                        match old {
                            Some(f) => m.insert(p, f),
                            None => m.remove(&p),
                        };
                    }
                    kept
                })),
                FilesDir::Static(..) => Ok(Err(Refused)),
            }
        }

        // Nazwy po kolei jak w sort, katalogi z `/` na końcu. Dowiązanie do katalogu nie ma `/`, więc
        // przejście całego drzewa zawsze się kończy.
        fn list(&self, path: &str) -> Result<Vec<String>, FileErr> {
            let mut out = vec![];
            match self {
                FilesDir::Disk(root) => {
                    for e in std::fs::read_dir(disk_path(root, path)?)? {
                        let e = e?;
                        let mut name = e.file_name().to_string_lossy().into_owned();
                        if e.file_type().is_ok_and(|t| t.is_dir()) {
                            name.push('/');
                        }
                        out.push(name);
                    }
                }
                FilesDir::Mem(m, _) | FilesDir::Static(m, _) => {
                    let (m, p) = (m.borrow(), mem_path(path)?);
                    if mem_get(&m, &p)?.is_some() {
                        return Err(Refused);
                    }
                    let start = if p.is_empty() { p } else { p + "/" };
                    for (k, v) in m.range(start.clone()..).take_while(|(k, _)| k.starts_with(&start)) {
                        let name = &k[start.len()..];
                        if !name.contains('/') {
                            out.push(if v.is_none() { format!("{}/", name) } else { name.to_string() });
                        }
                    }
                }
            }
            out.sort();
            Ok(out)
        }

        fn remove(&self, path: &str) -> Result<(), FileErr> {
            match self {
                FilesDir::Disk(root) => {
                    // Dowiązanie znika samo, bez pliku, na który wskazuje.
                    let (abs, p) = files_path(path)?;
                    let (dir, name) = p.rsplit_once('/').unwrap_or(("", &p));
                    let dir = if abs { format!("/{}", dir) } else { dir.to_string() };
                    let p = disk_path(root, &dir)?.join(name);
                    if name.is_empty() || p.symlink_metadata()?.is_dir() {
                        return Err(Refused);
                    }
                    Ok(std::fs::remove_file(p)?)
                }
                FilesDir::Mem(m, dir) => {
                    let (mut m, p) = (m.borrow_mut(), mem_path(path)?);
                    mem_get(&m, &p)?.ok_or(Refused)?;
                    keep(*dir, &p, None)?;
                    m.remove(&p);
                    Ok(())
                }
                FilesDir::Static(..) => Err(Refused),
            }
        }
    }

    // Ścieżka bez `.`, `..` i zbędnych `/`, z informacją, czy była bezwzględna; pusta to katalog zasobu.
    // `..` skraca sam tekst, więc wynik nie zależy od tego, co jest na dysku.
    fn files_path(path: &str) -> Result<(bool, String), FileErr> {
        let abs = path.starts_with('/');
        let mut out: Vec<&str> = vec![];
        for p in path.split('/') {
            match p {
                "" | "." => {}
                ".." => {
                    if out.pop().is_none() && !abs {
                        return Err(Refused);
                    }
                }
                // Dłuższej nazwy nie przyjmuje żaden system, a na każdym limit liczy się trochę inaczej.
                p if p.len() > 255 || p.contains('\0') => return Err(Refused),
                p => out.push(p),
            }
        }
        Ok((abs, out.join("/")))
    }

    // Miejsce na dysku, zawsze wewnątrz root. Dowiązania rozwija system: w całej ścieżce albo, gdy
    // pliku jeszcze nie ma, w jej najdłuższej istniejącej części.
    fn disk_path(root: &std::path::Path, path: &str) -> Result<std::path::PathBuf, FileErr> {
        use std::io::ErrorKind::{NotADirectory, NotFound};
        let (abs, p) = files_path(path)?;
        let full = if abs { std::path::Path::new("/").join(p) } else { root.join(p) };
        let mut have = full.as_path();
        while let Err(e) = have.symlink_metadata() {
            match (e.kind(), have.parent()) {
                (NotFound | NotADirectory, Some(up)) => have = up,
                _ => return Err(Refused),
            }
        }
        // Nieudane rozwinięcie to dowiązanie donikąd: zapis przez nie mógłby wyjść poza root.
        let real = have.canonicalize().map_err(|_| Refused)?;
        if !real.starts_with(root) {
            return Err(Refused);
        }
        match full.strip_prefix(have) {
            Ok(rest) if rest.as_os_str().is_empty() => Ok(real),
            Ok(rest) => Ok(real.join(rest)),
            Err(_) => Err(Refused),
        }
    }

    fn disk_write(p: &std::path::Path, data: &[u8], append: bool) -> std::io::Result<()> {
        use std::io::Write;
        let open = || std::fs::OpenOptions::new().create(true).write(true).append(append).truncate(!append).open(p);
        let mut f = match open() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                std::fs::create_dir_all(p.parent().unwrap_or(p))?;
                open()?
            }
            f => f?,
        };
        f.write_all(data)
    }

    // Zapisuje program z prawami 0755, niezależnie od umask. Plik powstaje obok pod nazwą tymczasową
    // i dopiero gotowy zastępuje stary. Zapis w miejscu mógłby się urwać w połowie, a na macOS, gdy stary
    // program jeszcze działa, nowy byłby zabijany: jądro pamięta podpis poprzedniej treści.
    pub fn write_executable(p: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
        use std::io::Write;
        #[cfg(unix)]
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        // Plik tymczasowy dla katalogu samego zasobu leżałby już poza zasobem.
        let (false, Some(dir)) = (p.is_dir(), p.parent()) else { return Err(std::io::ErrorKind::IsADirectory.into()) };
        if !dir.as_os_str().is_empty() {
            std::fs::create_dir_all(dir)?;
        }
        let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let tmp = dir.join(format!(".sowa-{}-{}.tmp", std::process::id(), n));
        // Mógł zostać po przerwanym procesie o tym samym numerze.
        let _ = std::fs::remove_file(&tmp);
        let mut how = std::fs::OpenOptions::new();
        #[cfg(unix)]
        how.mode(0o755);
        let done = how.write(true).create_new(true).open(&tmp).and_then(|mut f| {
            #[cfg(unix)]
            f.set_permissions(std::fs::Permissions::from_mode(0o755))?;
            f.write_all(data)?;
            std::fs::rename(&tmp, p)
        });
        if done.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        done
    }

    type MemFiles = BTreeMap<String, Option<Rc<Vec<u8>>>>;

    // W pamięci nie ma nic poza katalogiem zasobu, więc ścieżka bezwzględna zawsze z niego wychodzi.
    fn mem_path(path: &str) -> Result<String, FileErr> {
        match files_path(path)? {
            (false, p) => Ok(p),
            (true, _) => Err(Refused),
        }
    }
    // Treść pliku albo None dla katalogu.
    fn mem_get(m: &MemFiles, p: &str) -> Result<Option<Rc<Vec<u8>>>, FileErr> {
        match m.get(p) {
            Some(f) => Ok(f.clone()),
            None if p.is_empty() => Ok(None),
            None => Err(if mem_dirs(p).any(|d| matches!(m.get(d), Some(Some(_)))) { Refused } else { NoFile }),
        }
    }
    // a/b/c → a, a/b
    fn mem_dirs(p: &str) -> impl Iterator<Item = &str> {
        p.match_indices('/').map(|(i, _)| &p[..i])
    }
    fn mem_write(m: &mut MemFiles, p: &str, data: &[u8], append: bool) -> Result<(), FileErr> {
        match mem_get(m, p) {
            Ok(None) | Err(Refused) => return Err(Refused),
            _ => {}
        }
        for d in mem_dirs(p) {
            m.entry(d.to_string()).or_default();
        }
        let f = m.entry(p.to_string()).or_default().get_or_insert_default();
        if append {
            Rc::make_mut(f).extend_from_slice(data);
        } else {
            *f = Rc::new(data.to_vec());
        }
        Ok(())
    }

    // Kopia pliku u strony; None usuwa. Tylko w przeglądarce, i tylko dla zasobu z dir.
    fn keep(dir: Option<&str>, path: &str, data: Option<&[u8]>) -> Result<(), FileErr> {
        #[cfg(target_family = "wasm")]
        if let Some(d) = dir {
            return if page::keep(d, path, data) { Ok(()) } else { Err(Refused) };
        }
        let _ = (dir, path, data);
        Ok(())
    }

    // Plik otwarty przez lines albo chunks. Pętla ma widzieć treść z chwili otwarcia, tak jak zwykła lista:
    // dopisane później wiersze odcina długość, a zapis od nowa najpierw doczytuje resztę do pamięci.
    struct Reading {
        id: (u64, u64),
        wh: String,
        src: RefCell<Box<dyn std::io::Read>>,
    }
    thread_local! {
        static READING: RefCell<Vec<std::rc::Weak<Reading>>> = const { RefCell::new(vec![]) };
    }
    // Plik i liczba bajtów, które z niego jeszcze zostały.
    struct Part(std::fs::File, u64);
    impl std::io::Read for Part {
        fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
            let most = b.len().min(self.1.min(1 << 40) as usize);
            #[cfg(unix)]
            let n = read_fd(std::os::fd::AsRawFd::as_raw_fd(&self.0), &mut b[..most])?;
            #[cfg(not(unix))]
            let n = std::io::Read::read(&mut self.0, &mut b[..most])?;
            self.1 -= n as u64;
            Ok(n)
        }
    }
    struct DiskFile(Dc<Reading>);
    impl std::io::Read for DiskFile {
        fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
            self.0.src.borrow_mut().read(b)
        }
    }
    struct MemFile(Rc<Vec<u8>>, usize);
    impl std::io::Read for MemFile {
        fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
            let n = (&self.0[self.1..]).read(b)?;
            self.1 += n;
            Ok(n)
        }
    }

    // Numer pliku w systemie: ten sam plik pod dwiema ścieżkami ma ten sam.
    #[cfg(unix)]
    fn file_id(m: &std::fs::Metadata) -> (u64, u64) {
        use std::os::unix::fs::MetadataExt;
        (m.dev(), m.ino())
    }
    // Na WebAssembly nie ma plików z dysku.
    #[cfg(not(unix))]
    fn file_id(_: &std::fs::Metadata) -> (u64, u64) {
        (0, 0)
    }

    fn finish_reading(p: &std::path::Path) -> Result<(), Ctl> {
        let open: Vec<Dc<Reading>> = READING.with_borrow(|r| r.iter().filter_map(|x| x.upgrade()).collect());
        if open.is_empty() {
            return Ok(());
        }
        let Ok(m) = std::fs::metadata(p) else { return Ok(()) };
        for x in open.iter().filter(|x| x.id == file_id(&m)) {
            let mut rest = vec![];
            if x.src.borrow_mut().read_to_end(&mut rest).is_err() {
                return terr(t!("{}: read error", "{}: błąd odczytu", x.wh));
            }
            *x.src.borrow_mut() = Box::new(std::io::Cursor::new(rest));
        }
        Ok(())
    }

    fn saved(r: Result<(), FileErr>) -> V {
        r.map_or_else(FileErr::v, |_| vsing("FileSaved"))
    }

    impl FilesApi for FilesDir {
        fn open(&self, path: &str, wh: &str) -> Result<Lines, FileErr> {
            let FilesDir::Disk(root) = self else { return Ok(Lines::new(Box::new(MemFile(self.read(path)?, 0)), wh)) };
            let f = std::fs::File::open(disk_path(root, path)?)?;
            let m = f.metadata()?;
            if m.is_dir() {
                return Err(Refused);
            }
            // Pliki systemowe (np. w /proc) mają długość 0, choć mają treść.
            let src = Box::new(Part(f, if m.is_file() && m.len() > 0 { m.len() } else { u64::MAX }));
            let r = Dc::new(Reading { id: file_id(&m), wh: wh.to_string(), src: RefCell::new(src) });
            READING.with_borrow_mut(|all| {
                all.retain(|x| x.strong_count() > 0);
                all.push(Dc::downgrade(&r));
            });
            Ok(Lines::new(Box::new(DiskFile(r)), wh))
        }

        fn call(&self, c: &V, name: &str, path: V, data: V) -> R {
            let wh = format!("files.{}", name);
            let p = st(&path, &wh)?;
            Ok(match name {
                "read" => match self.text(&p) {
                    Ok(t) => t.map_or_else(|| vsing("NotText"), V::Str),
                    Err(e) => e.v(),
                },
                "read_bytes" => self.read(&p).map_or_else(FileErr::v, V::Bytes),
                "lines" | "chunks" => match files_open(c, name, &path)? {
                    Ok(r) if name == "lines" => r.all()?,
                    Ok(r) => r.all_chunks()?,
                    Err(e) => e,
                },
                "write" | "append" => saved(self.write(&p, st(&data, &wh)?.as_bytes(), name == "append")?),
                "write_bytes" => saved(self.write(&p, &bytes_of(&data, &wh)?, false)?),
                "list" => self.list(&p).map_or_else(FileErr::v, |xs| list(xs.iter().map(|x| s(x)).collect())),
                _ => saved(self.remove(&p)),
            })
        }

        fn executable(&self, path: V, data: V) -> R {
            let wh = "ExecutableFiles.write";
            let (p, data) = (st(&path, wh)?, bytes_of(&data, wh)?);
            Ok(saved(match self {
                FilesDir::Disk(root) => disk_path(root, &p).and_then(|p| Ok(write_executable(&p, &data)?)),
                _ => self.write(&p, &data, false)?,
            }))
        }
    }
}

// ---------- Window ----------

// Runtime zna okno tylko przez dyn, a `mk_window` wpisuje do Spec dopiero codegen, więc program bez zasobu
// Window nie ma tego kodu.
pub trait WindowApi {
    fn is_open(&self) -> bool;
    // Kolory 0xRRGGBB, wiersz po wierszu od góry.
    fn show(&self, pixels: Vec<u32>, width: usize) -> Result<(), Ctl>;
    fn set_title(&self, title: &str) -> Result<(), Ctl>;
    fn pressed(&self) -> Vec<String>;
    fn held(&self) -> Vec<String>;
    // Numery punktów obrazu: dotknięte od ostatniego pytania i te, na których palec jest teraz.
    fn touched(&self) -> Vec<i64>;
    fn fingers(&self) -> Vec<i64>;
    // Największy obraz, który pokaże się bez zmniejszania: szerokość i wysokość.
    fn size(&self) -> Result<(i64, i64), Ctl>;
    // Język z ustawień systemu, w jego zapisie: pl-PL, pl_PL.UTF-8 albo pl.
    fn language(&self) -> String;
    // Na telefonie otwiera „Udostępnij”, a na komputerze kopiuje tekst do schowka.
    fn share(&self, text: &str) -> Result<(), Ctl>;
    // Link, którym ktoś otworzył program, albo pusty tekst. Każdy link jest tu raz.
    fn opened_link(&self) -> String;
}
// Sam język, małymi literami. Gdy system go nie podaje (np. LANG=C), to angielski.
fn language_code(all: &str) -> String {
    let code = all.split(['-', '_', '.', '@']).next().unwrap_or_default().to_ascii_lowercase();
    if matches!(code.len(), 2 | 3) && code.bytes().all(|b| b.is_ascii_lowercase()) { code } else { "en".into() }
}
fn window_call(w: &dyn WindowApi, name: &str, a: V, b: V) -> R {
    let keys = |ks: Vec<String>| Ok(list(ks.iter().map(|k| s(k)).collect()));
    let points = |ps: Vec<i64>| Ok(list(ps.into_iter().map(V::Int).collect()));
    match name {
        "is_open" => Ok(V::Bool(w.is_open())),
        "pressed" => keys(w.pressed()),
        "held" => keys(w.held()),
        "touched" => points(w.touched()),
        "fingers" => points(w.fingers()),
        "size" => {
            let (width, height) = w.size()?;
            mk("WindowSize", vec![("width", V::Int(width)), ("height", V::Int(height))])
        }
        "language" => Ok(s(&language_code(&w.language()))),
        "opened_link" => Ok(s(&w.opened_link())),
        "share" => {
            w.share(&st(&a, "window.share")?)?;
            Ok(V::Unit)
        }
        "set_title" => {
            w.set_title(&st(&a, "window.set_title")?)?;
            Ok(V::Unit)
        }
        _ => {
            let V::Int(width) = b else { return terr(tr("window.show: the image width must be an Int", "window.show: szerokość obrazu musi być Int")) };
            w.show(picture(&a, width)?, width as usize)?;
            Ok(V::Unit)
        }
    }
}
fn picture(pixels: &V, width: i64) -> Result<Vec<u32>, Ctl> {
    let V::List(xs) = pixels else { return terr(tr("window.show: the image must be a list of Int colors", "window.show: obraz musi być listą kolorów Int")) };
    if width < 1 || xs.is_empty() || xs.len() as i64 % width != 0 {
        return terr(t!("window.show: {} colors do not make full rows of width {}", "window.show: {} kolorów nie da się ułożyć w pełne wiersze o szerokości {}", xs.len(), width));
    }
    let mut out = Vec::with_capacity(xs.len());
    for (i, x) in xs.iter().enumerate() {
        match x {
            V::Int(c @ 0..=0xff_ffff) => out.push(*c as u32),
            _ => return terr(t!("window.show: color {} is {}, and it must be a number from 0 to 16777215", "window.show: kolor {} to {}, a ma być liczbą od 0 do 16777215", i, show(x))),
        }
    }
    Ok(out)
}

pub fn mk_window(_: &Spec) -> R {
    let w: Box<dyn WindowApi> = if TESTS.get() { Box::new(NoWindow(Cell::new(true))) } else { real_window()? };
    Ok(V::Cap(Rc::new(Cap::Window(w))))
}
#[cfg(target_os = "macos")]
fn real_window() -> Result<Box<dyn WindowApi>, Ctl> {
    mac::open()
}
#[cfg(target_family = "wasm")]
fn real_window() -> Result<Box<dyn WindowApi>, Ctl> {
    page::window()
}
#[cfg(target_os = "android")]
fn real_window() -> Result<Box<dyn WindowApi>, Ctl> {
    Ok(android::window())
}
#[cfg(target_os = "linux")]
fn real_window() -> Result<Box<dyn WindowApi>, Ctl> {
    x11::open()
}
#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "android", target_family = "wasm")))]
fn real_window() -> Result<Box<dyn WindowApi>, Ctl> {
    terr(tr("Window works only on macOS, Linux and in the browser for now", "Window działa na razie tylko na macOS, Linuksie i w przeglądarce"))
}

// W testach okna nie ma i nikt nie naciska klawiszy. Pierwszy obraz je zamyka, więc pętla programu
// przechodzi raz i się kończy.
struct NoWindow(Cell<bool>);
impl WindowApi for NoWindow {
    fn is_open(&self) -> bool {
        self.0.get()
    }
    fn show(&self, _: Vec<u32>, _: usize) -> Result<(), Ctl> {
        self.0.set(false);
        Ok(())
    }
    fn set_title(&self, _: &str) -> Result<(), Ctl> {
        Ok(())
    }
    fn pressed(&self) -> Vec<String> {
        vec![]
    }
    fn held(&self) -> Vec<String> {
        vec![]
    }
    fn touched(&self) -> Vec<i64> {
        vec![]
    }
    fn fingers(&self) -> Vec<i64> {
        vec![]
    }
    fn size(&self) -> Result<(i64, i64), Ctl> {
        Ok((1280, 720))
    }
    fn language(&self) -> String {
        "en".into()
    }
    fn share(&self, _: &str) -> Result<(), Ctl> {
        Ok(())
    }
    fn opened_link(&self) -> String {
        String::new()
    }
}

// Punkty obrazu pod palcem albo kursorem z wciśniętym przyciskiem.
#[cfg(any(target_os = "macos", target_os = "android"))]
#[derive(Default)]
struct Fingers {
    // Szerokość i wysokość obrazu.
    size: (usize, usize),
    // Palec rozpoznaje numer, bo naraz może ich być kilka.
    down: Vec<(usize, i64)>,
    touched: Vec<i64>,
}
#[cfg(any(target_os = "macos", target_os = "android"))]
impl Fingers {
    // Miejsce na obrazie powiększonym do `w` na `h`, od lewego górnego rogu. Poza obrazem palca nie ma.
    fn at(&mut self, id: usize, new: bool, (x, y): (f64, f64), (w, h): (f64, f64)) {
        let (wide, high) = (self.size.0 as f64, self.size.1 as f64);
        self.down.retain(|f| f.0 != id);
        if x < 0.0 || y < 0.0 || x >= w || y >= h {
            return;
        }
        let point = (y * high / h) as i64 * self.size.0 as i64 + (x * wide / w) as i64;
        self.down.push((id, point));
        if new {
            self.touched.push(point);
        }
    }
    fn points(&self) -> Vec<i64> {
        self.down.iter().map(|f| f.1).collect()
    }
}

// ---------- Speaker ----------

// Tak jak przy oknie, runtime zna głośnik tylko przez dyn, więc program bez zasobu Speaker nie ma tego kodu.
pub trait SpeakerApi {
    // Próbki trafiają na koniec tego, co już gra; funkcja nie czeka, aż zabrzmią.
    fn play(&self, samples: &[i16]) -> Result<(), Ctl>;
}
fn speaker_play(speaker: &dyn SpeakerApi, samples: &V) -> R {
    let V::List(xs) = samples else { return terr(tr("speaker.play: the sound must be a list of Int samples", "speaker.play: dźwięk musi być listą próbek Int")) };
    let mut out = Vec::with_capacity(xs.len());
    for (i, x) in xs.iter().enumerate() {
        match x {
            V::Int(n @ -32768..=32767) => out.push(*n as i16),
            _ => return terr(t!("speaker.play: sample {} is {}, and it must be a number from -32768 to 32767", "speaker.play: próbka {} to {}, a ma być liczbą od -32768 do 32767", i, show(x))),
        }
    }
    if !out.is_empty() {
        speaker.play(&out)?;
    }
    Ok(V::Unit)
}

pub fn mk_speaker(_: &Spec) -> R {
    let sp: Box<dyn SpeakerApi> = if TESTS.get() { Box::new(NoSpeaker) } else { real_speaker()? };
    Ok(V::Cap(Rc::new(Cap::Speaker(sp))))
}
#[cfg(target_os = "macos")]
fn real_speaker() -> Result<Box<dyn SpeakerApi>, Ctl> {
    mac_sound::open()
}
#[cfg(target_family = "wasm")]
fn real_speaker() -> Result<Box<dyn SpeakerApi>, Ctl> {
    page::speaker()
}
#[cfg(target_os = "android")]
fn real_speaker() -> Result<Box<dyn SpeakerApi>, Ctl> {
    Ok(android::speaker())
}
#[cfg(target_os = "linux")]
fn real_speaker() -> Result<Box<dyn SpeakerApi>, Ctl> {
    linux_sound::open()
}
#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "android", target_family = "wasm")))]
fn real_speaker() -> Result<Box<dyn SpeakerApi>, Ctl> {
    terr(tr("Speaker works only on macOS, Linux and in the browser for now", "Speaker działa na razie tylko na macOS, Linuksie i w przeglądarce"))
}

// W testach nic nie gra, a próbki i tak są sprawdzane.
struct NoSpeaker;
impl SpeakerApi for NoSpeaker {
    fn play(&self, _: &[i16]) -> Result<(), Ctl> {
        Ok(())
    }
}

// Dźwięk na Linuksie: ALSA z dlopen, a PipeWire i PulseAudio podstawiają pod nią swoje wyjście. Osobny wątek pisze
// do niej próbki, a gdy nie ma co grać, ciszę, bo ALSA rusza dopiero z pełnym buforem i krótki dźwięk by nie zabrzmiał.
#[cfg(target_os = "linux")]
mod linux_sound {
    use super::*;
    use std::ffi::{c_uint, c_ulong, c_void};
    use std::mem::transmute;
    use std::sync::mpsc::{channel, Receiver, Sender};

    type Ptr = *mut c_void;

    // Pola stoją w kolejności nazw w `render`.
    #[repr(C)]
    struct Api {
        on_error: unsafe extern "C" fn(unsafe extern "C" fn()) -> c_int,
        open: unsafe extern "C" fn(*mut Ptr, *const c_char, c_int, c_int) -> c_int,
        set: unsafe extern "C" fn(Ptr, c_int, c_int, c_uint, c_uint, c_int, c_uint) -> c_int,
        write: unsafe extern "C" fn(Ptr, *const i16, c_ulong) -> c_long,
        recover: unsafe extern "C" fn(Ptr, c_int, c_int) -> c_int,
    }
    // ALSA wypisuje błędy na stderr, a komputer bez głośników to nie błąd.
    unsafe extern "C" fn quiet() {}

    // Kończy się, gdy nie ma na czym grać. Kanał jest wtedy zamknięty, więc program działa dalej, tylko po cichu.
    fn render(sounds: Receiver<Vec<i16>>) -> Option<()> {
        let p = dlfuns(
            &[c"libasound.so.2"],
            [c"snd_lib_error_set_handler", c"snd_pcm_open", c"snd_pcm_set_params", c"snd_pcm_writei", c"snd_pcm_recover"],
        )?;
        // SAFETY: pola Api to same wskaźniki na funkcje, w kolejności nazw. `quiet` nie czyta argumentów. Wyjścia używa
        // tylko ten wątek, a write czyta tyle próbek, ile ich zostało w `out`.
        unsafe {
            let a = transmute::<[*mut u8; 5], Api>(p);
            (a.on_error)(quiet);
            let mut pcm = std::ptr::null_mut();
            // Granie (0), liczby 16-bitowe od najmłodszego bajtu (2), próbki po kolei (3), mono, z przeliczaniem na
            // częstotliwość karty. Dźwięk słychać najwyżej 50 ms po `play`.
            if (a.open)(&mut pcm, c"default".as_ptr(), 0, 0) < 0 || (a.set)(pcm, 2, 3, 1, 44100, 1, 50_000) < 0 {
                return None;
            }
            let mut now = vec![].into_iter();
            loop {
                let mut out = [0i16; 441];
                for x in &mut out {
                    let mut sample = now.next();
                    while sample.is_none() {
                        let Ok(next) = sounds.try_recv() else { break };
                        now = next.into_iter();
                        sample = now.next();
                    }
                    *x = sample.unwrap_or(0);
                }
                let mut done = 0;
                while done < out.len() {
                    let n = (a.write)(pcm, out[done..].as_ptr(), (out.len() - done) as c_ulong);
                    // Bufor się opróżnił, bo komputer był zajęty albo spał: recover pozwala grać dalej.
                    if n < 0 && (a.recover)(pcm, n as c_int, 1) < 0 {
                        return None;
                    }
                    done += n.max(0) as usize;
                }
            }
        }
    }

    // Wątek rusza przy pierwszym dźwięku.
    struct Linux(OnceCell<Sender<Vec<i16>>>);
    pub fn open() -> Result<Box<dyn SpeakerApi>, Ctl> {
        Ok(Box::new(Linux(OnceCell::new())))
    }
    impl SpeakerApi for Linux {
        fn play(&self, samples: &[i16]) -> Result<(), Ctl> {
            let to = self.0.get_or_init(|| {
                let (to, sounds) = channel();
                let _ = std::thread::Builder::new().name("sowa-sound".into()).spawn(move || render(sounds));
                to
            });
            let _ = to.send(samples.to_vec());
            Ok(())
        }
    }
}

// Dźwięki w kolejności grania. Program dopisuje następne na końcu, a wątek systemu idzie po nich i niczego nie
// przydziela ani nie zwalnia, bo pamięć w programie z ministd.rs jest dla jednego wątku.
#[cfg(any(target_os = "macos", target_os = "android"))]
mod sound {
    use super::*;
    use core::sync::atomic::{
        AtomicPtr, AtomicUsize,
        Ordering::{Acquire, Relaxed, Release},
    };
    use std::ptr::null_mut;

    // Dźwięk z jednego play.
    struct Part {
        samples: Vec<i16>,
        next: AtomicPtr<Part>,
    }
    fn part(samples: &[i16]) -> *mut Part {
        Box::into_raw(Box::new(Part { samples: samples.to_vec(), next: AtomicPtr::new(null_mut()) }))
    }
    // Miejsce, w którym jest wątek systemu.
    pub struct Place {
        part: AtomicPtr<Part>,
        index: AtomicUsize,
    }
    // Następne próbki, a gdy nie ma co grać, cisza. Woła to wątek systemu, zawsze jeden.
    pub fn fill(place: &Place, out: &mut [i16]) {
        // SAFETY: części od `part` w przód zwalnia dopiero push po ich zagraniu.
        unsafe {
            let mut now = place.part.load(Relaxed);
            let mut index = place.index.load(Relaxed);
            for x in out {
                while index == (&(*now).samples).len() {
                    let next = (*now).next.load(Acquire);
                    if next.is_null() {
                        break;
                    }
                    (now, index) = (next, 0);
                }
                let sample = (&(*now).samples).get(index);
                *x = sample.copied().unwrap_or(0);
                index += sample.is_some() as usize;
            }
            place.index.store(index, Relaxed);
            place.part.store(now, Release);
        }
    }
    // Nikt jej nie zwalnia na końcu programu, bo wątek systemu może jeszcze z niej czytać.
    pub struct Queue {
        pub place: &'static Place,
        // Pierwsza niezwolniona część i ostatnia.
        first: *mut Part,
        last: *mut Part,
    }
    impl Queue {
        pub fn new(samples: &[i16]) -> Queue {
            let first = part(samples);
            let place = Box::leak(Box::new(Place { part: AtomicPtr::new(first), index: AtomicUsize::new(0) }));
            Queue { place, first, last: first }
        }
        pub fn push(&mut self, samples: &[i16]) {
            let new = part(samples);
            // SAFETY: wątek systemu nie wraca do części przed `part`, a `last` jest zawsze niezwolniona.
            unsafe {
                (*self.last).next.store(new, Release);
                self.last = new;
                let now = self.place.part.load(Acquire);
                while self.first != now {
                    let next = (*self.first).next.load(Relaxed);
                    drop(Box::from_raw(self.first));
                    self.first = next;
                }
            }
        }
    }
}

// Okno i dźwięk w aplikacji na Androida. Kompiluje je tylko build.rs, do szablonu dla `--target android`.
// `cfg` stoi tuż nad `mod`, bo tylko tam szuka go rust.rs.
#[path = "runtime/android.rs"]
#[cfg(target_os = "android")]
pub mod android;

// Domyślne wyjście dźwięku z systemu (AudioUnit); funkcje daje dlopen, tak jak w oknie. Działa od pierwszego
// dźwięku do końca programu, a gdy nie ma co grać, dostaje ciszę.
#[cfg(target_os = "macos")]
mod mac_sound {
    use super::sound::{Place, Queue, fill};
    use super::*;
    use std::ffi::c_void;
    use std::mem::transmute;
    use std::ptr::null_mut;

    type Ptr = *mut c_void;

    // AudioComponentDescription
    #[repr(C)]
    struct Component {
        kind: u32,
        subkind: u32,
        maker: u32,
        flags: u32,
        mask: u32,
    }
    // AudioStreamBasicDescription
    #[repr(C)]
    struct Format {
        rate: f64,
        id: u32,
        flags: u32,
        packet_bytes: u32,
        packet_frames: u32,
        frame_bytes: u32,
        channels: u32,
        bits: u32,
        reserved: u32,
    }
    // AudioBufferList z jednym buforem, bo dźwięk jest mono.
    #[repr(C)]
    struct Buffers {
        count: u32,
        // Opis bufora zaczyna się od adresu podzielnego przez 8.
        gap: u32,
        channels: u32,
        bytes: u32,
        data: *mut i16,
    }
    type Render = unsafe extern "C" fn(Ptr, Ptr, Ptr, u32, u32, *mut Buffers) -> i32;
    // AURenderCallbackStruct
    #[repr(C)]
    struct Callback(Render, Ptr);

    #[repr(C)]
    struct Api {
        find: unsafe extern "C" fn(Ptr, *const Component) -> Ptr,
        new: unsafe extern "C" fn(Ptr, *mut Ptr) -> i32,
        set: unsafe extern "C" fn(Ptr, u32, u32, u32, *const c_void, u32) -> i32,
        init: unsafe extern "C" fn(Ptr) -> i32,
        start: unsafe extern "C" fn(Ptr) -> i32,
    }

    unsafe extern "C" fn render(place: Ptr, _: Ptr, _: Ptr, _: u32, _: u32, out: *mut Buffers) -> i32 {
        // SAFETY: to Place z `start`. System daje bufor na `bytes` bajtów.
        unsafe { fill(&*(place as *const Place), std::slice::from_raw_parts_mut((*out).data, (*out).bytes as usize / 2)) };
        0
    }

    enum Output {
        New,
        Runs(Queue),
        // Komputer bez głośników: program działa dalej, tylko po cichu.
        Silent,
    }
    struct Mac(Api, RefCell<Output>);

    pub fn open() -> Result<Box<dyn SpeakerApi>, Ctl> {
        let p = dlfuns(
            &[c"/System/Library/Frameworks/AudioToolbox.framework/AudioToolbox"],
            [
                c"AudioComponentFindNext",
                c"AudioComponentInstanceNew",
                c"AudioUnitSetProperty",
                c"AudioUnitInitialize",
                c"AudioOutputUnitStart",
            ],
        );
        let Some(p) = p else { return terr(tr("Speaker: the AudioToolbox library is missing", "Speaker: nie ma biblioteki AudioToolbox")) };
        // SAFETY: pola Api stoją w tej samej kolejności co nazwy.
        Ok(Box::new(Mac(unsafe { transmute::<[*mut u8; 5], Api>(p) }, RefCell::new(Output::New))))
    }

    impl Mac {
        // false: nie ma na czym grać.
        fn start(&self, place: &'static Place) -> bool {
            // 'auou', 'def ', 'appl': wyjście, które człowiek wybrał w ustawieniach.
            let wanted = Component { kind: 0x6175_6f75, subkind: 0x6465_6620, maker: 0x6170_706c, flags: 0, mask: 0 };
            // 'lpcm', liczby ze znakiem (4) bez przerw między próbkami (8)
            let format = Format {
                rate: 44100.0,
                id: 0x6c70_636d,
                flags: 4 | 8,
                packet_bytes: 2,
                packet_frames: 1,
                frame_bytes: 2,
                channels: 1,
                bits: 16,
                reserved: 0,
            };
            let callback = Callback(render, place as *const Place as Ptr);
            let a = &self.0;
            // SAFETY: opisy żyją przez całe wywołania, a rozmiary to rozmiary tych struktur.
            unsafe {
                let mut found = (a.find)(null_mut(), &wanted);
                if found.is_null() {
                    // 'rioc': na iPhonie jest tylko to wyjście.
                    found = (a.find)(null_mut(), &Component { subkind: 0x7269_6f63, ..wanted });
                }
                let mut unit = null_mut();
                !found.is_null()
                    && (a.new)(found, &mut unit) == 0
                    // StreamFormat (8) i SetRenderCallback (23) na wejściu (1) tego wyjścia
                    && (a.set)(unit, 8, 1, 0, &raw const format as *const c_void, size_of::<Format>() as u32) == 0
                    && (a.set)(unit, 23, 1, 0, &raw const callback as *const c_void, size_of::<Callback>() as u32) == 0
                    && (a.init)(unit) == 0
                    && (a.start)(unit) == 0
            }
        }
    }
    impl SpeakerApi for Mac {
        fn play(&self, samples: &[i16]) -> Result<(), Ctl> {
            let mut output = self.1.borrow_mut();
            match &mut *output {
                Output::Silent => {}
                Output::New => {
                    let queue = Queue::new(samples);
                    *output = if self.start(queue.place) { Output::Runs(queue) } else { Output::Silent };
                }
                Output::Runs(queue) => queue.push(samples),
            }
            Ok(())
        }
    }
}

// Okna na macOS wolno dotykać tylko w głównym wątku. Program po rustc z `std` i `sowa run` działa w osobnym
// wątku z dużym stosem, więc główny czeka w serve i robi to, co mu zleci do_main. Program z ministd.rs i po
// --native sam jest w głównym wątku.
#[cfg(target_os = "macos")]
pub mod main_thread {
    use super::*;
    unsafe extern "C" {
        fn pthread_main_np() -> c_int;
    }
    #[cfg(not(sowa_mini))]
    mod other {
        use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering::SeqCst};
        type Job<'a> = (&'a mut dyn FnMut(), std::thread::Thread, AtomicBool);
        static MAIN: std::sync::OnceLock<std::thread::Thread> = std::sync::OnceLock::new();
        static JOB: AtomicPtr<Job> = AtomicPtr::new(std::ptr::null_mut());
        static END: AtomicBool = AtomicBool::new(false);

        // Trzyma go wątek programu; gdy się skończy, także przez panikę, główny przestaje czekać.
        pub struct Work;
        impl Drop for Work {
            fn drop(&mut self) {
                END.store(true, SeqCst);
                if let Some(t) = MAIN.get() {
                    t.unpark();
                }
            }
        }
        // None: to nie jest główny wątek (tak `sowa check` szuka danych, które obalają proof), więc nie ma
        // po co czekać na zlecenia.
        pub fn work() -> Option<Work> {
            // SAFETY: funkcja systemu bez argumentów.
            if unsafe { super::pthread_main_np() } == 0 {
                return None;
            }
            END.store(false, SeqCst);
            let _ = MAIN.set(std::thread::current());
            Some(Work)
        }
        // Tylko po work, które dało Some.
        pub fn serve() {
            while !END.load(SeqCst) {
                let job = JOB.swap(std::ptr::null_mut(), SeqCst);
                if job.is_null() {
                    std::thread::park();
                    continue;
                }
                // SAFETY: zlecenie leży na stosie wątku, który czeka na `done`; potem nikt go już nie czyta.
                unsafe {
                    let back = (*job).1.clone();
                    ((*job).0)();
                    (*job).2.store(true, SeqCst);
                    back.unpark();
                }
            }
        }
        pub fn ask(f: &mut dyn FnMut()) -> bool {
            let Some(main) = MAIN.get() else { return false };
            let mut job: Job = (f, std::thread::current(), AtomicBool::new(false));
            let p = &raw mut job;
            JOB.store(p as *mut Job, SeqCst);
            main.unpark();
            // SAFETY: job żyje do końca tej funkcji.
            while !unsafe { (*p).2.load(SeqCst) } {
                std::thread::park();
            }
            true
        }
    }
    #[cfg(not(sowa_mini))]
    pub use other::{serve, work};

    // false: nie ma jak dostać się do głównego wątku.
    pub fn do_main(f: &mut dyn FnMut()) -> bool {
        // SAFETY: funkcja systemu bez argumentów.
        if unsafe { pthread_main_np() } != 0 {
            f();
            return true;
        }
        #[cfg(not(sowa_mini))]
        return other::ask(f);
        #[cfg(sowa_mini)]
        false
    }
}

// Ten sam kod działa na macOS i na iPhonie, a różni je platforma zapisana w pliku programu (1 to macOS).
#[cfg(all(target_os = "macos", not(sowa_mini)))]
fn on_iphone() -> bool {
    unsafe extern "C" {
        fn _dyld_get_image_header(i: u32) -> *const u32;
    }
    const LC_BUILD_VERSION: u32 = 0x32;
    // SAFETY: nagłówek programu leży w pamięci do końca, a każde polecenie zaczyna się od numeru i swojej długości.
    unsafe {
        let head = _dyld_get_image_header(0);
        let mut at = head.add(8);
        for _ in 0..*head.add(4) {
            if *at == LC_BUILD_VERSION {
                return *at.add(2) != 1;
            }
            at = at.byte_add(*at.add(1) as usize);
        }
    }
    false
}

// Okno na Linuksie: Xlib z dlopen, tak jak AppKit w `mac`. Na Waylandzie okno idzie przez XWayland.
// Wszystko dzieje się w wątku programu, bo Xlib, inaczej niż AppKit, nie wymaga głównego.
#[cfg(target_os = "linux")]
mod x11 {
    use super::*;
    use std::ffi::{c_uint, c_ulong, c_void};
    use std::mem::transmute;

    type Ptr = *mut c_void;
    const NIL: Ptr = std::ptr::null_mut();

    // Pola stoją w kolejności nazw w `api`.
    #[repr(C)]
    struct Api {
        open: unsafe extern "C" fn(*const c_char) -> Ptr,
        screen: unsafe extern "C" fn(Ptr) -> c_int,
        root: unsafe extern "C" fn(Ptr, c_int) -> c_ulong,
        wide: unsafe extern "C" fn(Ptr, c_int) -> c_int,
        high: unsafe extern "C" fn(Ptr, c_int) -> c_int,
        depth: unsafe extern "C" fn(Ptr, c_int) -> c_int,
        visual: unsafe extern "C" fn(Ptr, c_int) -> Ptr,
        gc: unsafe extern "C" fn(Ptr, c_int) -> Ptr,
        create: unsafe extern "C" fn(Ptr, c_ulong, c_int, c_int, c_uint, c_uint, c_uint, c_ulong, c_ulong) -> c_ulong,
        destroy: unsafe extern "C" fn(Ptr, c_ulong) -> c_int,
        select: unsafe extern "C" fn(Ptr, c_ulong, c_long) -> c_int,
        map: unsafe extern "C" fn(Ptr, c_ulong) -> c_int,
        clear: unsafe extern "C" fn(Ptr, c_ulong) -> c_int,
        atom: unsafe extern "C" fn(Ptr, *const c_char, c_int) -> c_ulong,
        protocols: unsafe extern "C" fn(Ptr, c_ulong, *mut c_ulong, c_int) -> c_int,
        property: unsafe extern "C" fn(Ptr, c_ulong, c_ulong, c_ulong, c_int, c_int, *const u8, c_int) -> c_int,
        repeat: unsafe extern "C" fn(Ptr, c_int, *mut c_int) -> c_int,
        pending: unsafe extern "C" fn(Ptr) -> c_int,
        next: unsafe extern "C" fn(Ptr, *mut Event) -> c_int,
        keysym: unsafe extern "C" fn(*mut Event, c_int) -> c_ulong,
        image: unsafe extern "C" fn(Ptr, Ptr, c_uint, c_int, c_int, *const u32, c_uint, c_uint, c_int, c_int) -> Ptr,
        put: unsafe extern "C" fn(Ptr, c_ulong, Ptr, Ptr, c_int, c_int, c_int, c_int, c_uint, c_uint) -> c_int,
        free: unsafe extern "C" fn(Ptr) -> c_int,
        flush: unsafe extern "C" fn(Ptr) -> c_int,
        owner: unsafe extern "C" fn(Ptr, c_ulong, c_ulong, c_ulong) -> c_int,
        send: unsafe extern "C" fn(Ptr, c_ulong, c_int, c_long, *mut Event) -> c_int,
        errors: unsafe extern "C" fn(extern "C" fn(Ptr, Ptr) -> c_int) -> Ptr,
    }
    fn api() -> Option<&'static Api> {
        static API: std::sync::OnceLock<Option<Api>> = std::sync::OnceLock::new();
        API.get_or_init(|| {
            let p = dlfuns(
                &[c"libX11.so.6"],
                [
                    c"XOpenDisplay",
                    c"XDefaultScreen",
                    c"XRootWindow",
                    c"XDisplayWidth",
                    c"XDisplayHeight",
                    c"XDefaultDepth",
                    c"XDefaultVisual",
                    c"XDefaultGC",
                    c"XCreateSimpleWindow",
                    c"XDestroyWindow",
                    c"XSelectInput",
                    c"XMapWindow",
                    c"XClearWindow",
                    c"XInternAtom",
                    c"XSetWMProtocols",
                    c"XChangeProperty",
                    c"XkbSetDetectableAutoRepeat",
                    c"XPending",
                    c"XNextEvent",
                    c"XLookupKeysym",
                    c"XCreateImage",
                    c"XPutImage",
                    c"XFree",
                    c"XFlush",
                    c"XSetSelectionOwner",
                    c"XSendEvent",
                    c"XSetErrorHandler",
                ],
            )?;
            // SAFETY: pola Api to same wskaźniki na funkcje, w kolejności nazw.
            Some(unsafe { transmute::<[*mut u8; 27], Api>(p) })
        })
        .as_ref()
    }

    fn library() -> Result<&'static Api, Ctl> {
        let Some(a) = api() else { return terr(tr("Window: the libX11 library is missing", "Window: nie ma biblioteki libX11")) };
        Ok(a)
    }

    // XEvent z Xlib.h: unia zdarzeń, które wszystkie zaczynają się od numeru rodzaju.
    #[repr(C)]
    #[derive(Clone, Copy)]
    union Event {
        kind: c_int,
        input: Input,
        size: Resized,
        message: Message,
        asked: Asked,
        given: Given,
        whole: [c_long; 24],
    }
    // XKeyEvent, XButtonEvent i XMotionEvent. W `code` jest klawisz albo przycisk.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Input {
        any: Any,
        root: c_ulong,
        child: c_ulong,
        time: c_ulong,
        x: c_int,
        y: c_int,
        root_x: c_int,
        root_y: c_int,
        state: c_uint,
        code: c_uint,
    }
    // XConfigureEvent
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Resized {
        any: Any,
        window: c_ulong,
        x: c_int,
        y: c_int,
        w: c_int,
        h: c_int,
    }
    // XClientMessageEvent
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Message {
        any: Any,
        what: c_ulong,
        format: c_int,
        data: [c_ulong; 5],
    }
    // XSelectionRequestEvent: okno `from` prosi o schowek, w postaci `target`, do swojej własności `property`.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Asked {
        any: Any,
        from: c_ulong,
        what: Piece,
    }
    // XSelectionEvent: odpowiedź.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Given {
        any: Any,
        what: Piece,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Piece {
        selection: c_ulong,
        target: c_ulong,
        property: c_ulong,
        time: c_ulong,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Any {
        kind: c_int,
        serial: c_ulong,
        sent: c_int,
        display: Ptr,
        window: c_ulong,
    }

    struct State {
        // NIL, dopóki program nie pokaże obrazu ani nie zapyta o rozmiar.
        display: Ptr,
        // 0, dopóki pierwszy obraz nie otworzy okna.
        window: c_ulong,
        // Atom, którym menedżer okien prosi o zamknięcie.
        delete: c_ulong,
        closed: bool,
        title: String,
        // Wnętrze okna w punktach ekranu.
        room: (usize, usize),
        // Ostatni obraz i jego szerokość. Ten sam obraz nie idzie do systemu drugi raz, chyba że `dirty`.
        pixels: Vec<u32>,
        width: usize,
        dirty: bool,
        // Zmienił się rozmiar okna albo obrazu, więc przed rysowaniem trzeba usunąć stary obraz z boków.
        clear: bool,
        // Obraz powiększony do okna.
        big: Vec<u32>,
        held: Vec<(c_uint, String)>,
        pressed: Vec<String>,
        finger: Option<i64>,
        touched: Vec<i64>,
        // Tekst, który program skopiował do schowka.
        copied: Option<String>,
        // Czas ostatniego obrazu w sekundach.
        last: f64,
    }
    struct X11(RefCell<State>);

    pub fn open() -> Result<Box<dyn WindowApi>, Ctl> {
        Ok(Box::new(X11(RefCell::new(State {
            display: NIL,
            window: 0,
            delete: 0,
            closed: false,
            title: "Sowa".into(),
            room: (0, 0),
            pixels: vec![],
            width: 1,
            dirty: true,
            clear: false,
            big: vec![],
            held: vec![],
            pressed: vec![],
            finger: None,
            touched: vec![],
            copied: None,
            last: 0.0,
        }))))
    }

    fn now() -> f64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
    }
    // Nazwa klawisza ze znaku bez Shift (keysymdef.h).
    // shortcut: bez klawiatury numerycznej i liter z keysymów sprzed Unikodu (np. ą jako 0x1b1); dopisać, gdy program ich potrzebuje.
    fn key_name(sym: c_ulong) -> Option<String> {
        let name = match sym {
            0xff51 => "left",
            0xff52 => "up",
            0xff53 => "right",
            0xff54 => "down",
            0x20 => "space",
            0xff0d | 0xff8d => "enter",
            0xff1b => "escape",
            0xff09 => "tab",
            0xff08 => "backspace",
            0xffe1 | 0xffe2 => "shift",
            0xffe3 | 0xffe4 => "control",
            // Lewy i prawy Alt, a prawy także jako AltGr.
            0xffe9 | 0xffea | 0xfe03 => "option",
            0x21..=0x7e | 0xa1..=0xff => return char::from_u32(sym as u32).map(String::from),
            0x100_0100..=0x110_ffff => return char::from_u32(sym as u32 - 0x100_0000).map(String::from),
            _ => return None,
        };
        Some(name.into())
    }

    impl State {
        // Miejsce obrazu w oknie: lewy górny róg i rozmiar. Obraz jest pośrodku i zachowuje proporcje.
        fn place(&self) -> (usize, usize, usize, usize) {
            let (w, h) = (self.width, self.pixels.len() / self.width);
            let (rw, rh) = self.room;
            let (bw, bh) = if rw * h <= rh * w { (rw, rw * h / w) } else { (rh * w / h, rh) };
            let (bw, bh) = (bw.max(1), bh.max(1));
            (rw.saturating_sub(bw) / 2, rh.saturating_sub(bh) / 2, bw, bh)
        }
        // Numer punktu obrazu w tym miejscu okna.
        fn point(&self, x: c_int, y: c_int) -> Option<i64> {
            let (left, top, w, h) = self.place();
            let (x, y) = (usize::try_from(x).ok()?.checked_sub(left)?, usize::try_from(y).ok()?.checked_sub(top)?);
            (x < w && y < h).then(|| (y * (self.pixels.len() / self.width) / h * self.width + x * self.width / w) as i64)
        }

        // Największe wnętrze nowego okna: 4/5 ekranu.
        unsafe fn largest(&mut self, a: &Api) -> Result<(usize, usize), Ctl> {
            if self.display.is_null() {
                self.display = (a.open)(std::ptr::null());
            }
            let d = self.display;
            if d.is_null() {
                return terr(tr("Window: there is no screen to open a window on", "Window: nie ma ekranu, na którym można otworzyć okno"));
            }
            let screen = (a.screen)(d);
            Ok(((a.wide)(d, screen) as usize * 4 / 5, (a.high)(d, screen) as usize * 4 / 5))
        }
        // Okno ma rozmiar największej całkowitej wielokrotności obrazu, która się w tym mieści.
        unsafe fn create(&mut self, a: &Api) -> Result<(), Ctl> {
            let (most_w, most_h) = self.largest(a)?;
            let d = self.display;
            let screen = (a.screen)(d);
            if !matches!((a.depth)(d, screen), 24 | 32) {
                return terr(tr("Window: the screen must have 24-bit colors", "Window: ekran musi mieć kolory 24-bitowe"));
            }
            let (w, h) = (self.width, self.pixels.len() / self.width);
            let times = (most_w / w).min(most_h / h).max(1);
            // Więcej niż 32767 punktów okno w X11 mieć nie może.
            self.room = ((w * times).min(32767), (h * times).min(32767));
            let (rw, rh) = self.room;
            let win = (a.create)(d, (a.root)(d, screen), 0, 0, rw as c_uint, rh as c_uint, 0, 0, 0);
            // Klawisze, przyciski myszy, ruch z wciśniętym lewym, odsłonięcie, zmiana rozmiaru i aktywne okno.
            (a.select)(d, win, 0b1111 | 1 << 8 | 1 << 15 | 1 << 17 | 1 << 21);
            self.delete = (a.atom)(d, c"WM_DELETE_WINDOW".as_ptr(), 0);
            (a.protocols)(d, win, &mut self.delete, 1);
            // Przytrzymany klawisz nie udaje, że ktoś go w kółko puszcza.
            (a.repeat)(d, 1, std::ptr::null_mut());
            self.window = win;
            self.show_title(a);
            (a.map)(d, win);
            if self.copied.is_some() {
                self.copy(a);
            }
            Ok(())
        }
        // W X11 schowek to okno, które ma tekst: inne programy proszą je o niego dopiero przy wklejaniu.
        unsafe fn copy(&self, a: &Api) {
            // Okno, które poprosiło, mogło już zniknąć. Domyślnie taki błąd kończy program.
            extern "C" fn ignore(_: Ptr, _: Ptr) -> c_int {
                0
            }
            (a.errors)(ignore);
            (a.owner)(self.display, (a.atom)(self.display, c"CLIPBOARD".as_ptr(), 0), self.window, 0);
            (a.flush)(self.display);
        }
        unsafe fn answer(&self, a: &Api, Asked { from, mut what, .. }: Asked) {
            let d = self.display;
            let (list, utf8) = ((a.atom)(d, c"TARGETS".as_ptr(), 0), (a.atom)(d, c"UTF8_STRING".as_ptr(), 0));
            let text = self.copied.as_deref().unwrap_or_default();
            if what.target == list {
                // Jakie postacie tekstu są do wyboru: lista atomów (4).
                let all = [list, utf8];
                (a.property)(d, from, what.property, 4, 32, 0, all.as_ptr().cast(), 2);
            } else if what.target == utf8 {
                (a.property)(d, from, what.property, utf8, 8, 0, text.as_ptr(), text.len() as c_int);
            } else {
                what.property = 0;
            }
            let any = Any { kind: 31, serial: 0, sent: 1, display: d, window: from };
            let mut e = Event { whole: [0; 24] };
            e.given = Given { any, what };
            (a.send)(d, from, 0, 0, &mut e);
            (a.flush)(d);
        }
        unsafe fn show_title(&self, a: &Api) {
            let atom = |n: &CStr| (a.atom)(self.display, n.as_ptr(), 0);
            let (name, utf8) = (atom(c"_NET_WM_NAME"), atom(c"UTF8_STRING"));
            (a.property)(self.display, self.window, name, utf8, 8, 0, self.title.as_ptr(), self.title.len() as c_int);
        }

        // shortcut: powiększa procesor, a cały obraz idzie do X11 przez gniazdo; gdy gra rysuje 60 nowych obrazów na sekundę na dużym ekranie, przejść na XRender.
        unsafe fn draw(&mut self, a: &Api) {
            let (left, top, w, h) = self.place();
            let (iw, ih) = (self.width, self.pixels.len() / self.width);
            self.big.clear();
            let mut before = usize::MAX;
            for y in 0..h {
                let from = y * ih / h;
                if from == before {
                    self.big.extend_from_within((y - 1) * w..);
                } else {
                    let row = &self.pixels[from * iw..][..iw];
                    self.big.extend((0..w).map(|x| row[x * iw / w]));
                }
                before = from;
            }
            let d = self.display;
            let screen = (a.screen)(d);
            // 2 to ZPixmap. XImage tylko wskazuje na `big`, więc XFree zwalnia sam opis.
            let image = (a.image)(d, (a.visual)(d, screen), (a.depth)(d, screen) as c_uint, 2, 0, self.big.as_ptr(), w as c_uint, h as c_uint, 32, 4 * w as c_int);
            if !image.is_null() {
                (a.put)(d, self.window, (a.gc)(d, screen), image, 0, 0, left as c_int, top as c_int, w as c_uint, h as c_uint);
                (a.free)(image);
            }
            self.dirty = false;
        }

        unsafe fn events(&mut self, a: &Api) {
            while !self.closed && (a.pending)(self.display) > 0 {
                let mut e = Event { whole: [0; 24] };
                (a.next)(self.display, &mut e);
                match e.kind {
                    // Klawisz wciśnięty. Przytrzymany wysyła to samo zdarzenie wiele razy, a `pressed` podaje go raz.
                    2 => {
                        let code = e.input.code;
                        if let Some(name) = key_name((a.keysym)(&mut e, 0)) {
                            if !self.held.iter().any(|k| k.0 == code) {
                                self.pressed.push(name.clone());
                                self.held.push((code, name));
                            }
                        }
                    }
                    3 => self.held.retain(|k| k.0 != e.input.code),
                    // Lewy przycisk wciśnięty i puszczony, a potem ruch: kursor to jeden palec.
                    4 if e.input.code == 1 => {
                        self.finger = self.point(e.input.x, e.input.y);
                        self.touched.extend(self.finger);
                    }
                    5 if e.input.code == 1 => self.finger = None,
                    6 if self.finger.is_some() => self.finger = self.point(e.input.x, e.input.y),
                    // Gdy pisze się już w innym oknie, o puszczeniu klawisza nikt tu nie powie.
                    10 => self.held.clear(),
                    12 => self.dirty = true,
                    22 => {
                        let room = (e.size.w.max(1) as usize, e.size.h.max(1) as usize);
                        self.clear |= room != self.room;
                        self.room = room;
                    }
                    30 => self.answer(a, e.asked),
                    33 if e.message.data[0] == self.delete => {
                        (a.destroy)(self.display, self.window);
                        (a.flush)(self.display);
                        self.closed = true;
                        self.held.clear();
                        self.finger = None;
                    }
                    _ => {}
                }
            }
        }
    }

    const FRAME: f64 = 1.0 / 60.0;
    impl WindowApi for X11 {
        fn is_open(&self) -> bool {
            !self.0.borrow().closed
        }
        fn show(&self, pixels: Vec<u32>, width: usize) -> Result<(), Ctl> {
            out_flush();
            let a = library()?;
            let s = &mut *self.0.borrow_mut();
            s.clear |= (width, pixels.len()) != (s.width, s.pixels.len());
            s.dirty |= s.clear || pixels != s.pixels;
            (s.pixels, s.width) = (pixels, width);
            // SAFETY: funkcje Xlib woła tylko ten wątek, a okno żyje, dopóki nie ma `closed`.
            unsafe {
                if s.window == 0 {
                    s.create(a)?;
                }
                if !s.closed {
                    if std::mem::take(&mut s.clear) {
                        (a.clear)(s.display, s.window);
                    }
                    if s.dirty {
                        s.draw(a);
                    }
                    (a.flush)(s.display);
                }
                // Stałe tempo, tak jak na macOS: następny obraz 1/60 s po poprzednim, bez nadrabiania zaległych.
                let t = now();
                let next = s.last + FRAME;
                s.last = if next < t || next > t + FRAME { t } else { next };
                std::thread::sleep(std::time::Duration::from_secs_f64((s.last - t).max(0.0)));
                s.events(a);
            }
            Ok(())
        }
        fn set_title(&self, title: &str) -> Result<(), Ctl> {
            let s = &mut *self.0.borrow_mut();
            if s.title != title {
                s.title = title.to_string();
                if let (Some(a), false, false) = (api(), s.window == 0, s.closed) {
                    // SAFETY: okno jest otwarte.
                    unsafe { s.show_title(a) }
                }
            }
            Ok(())
        }
        // Klawisze zbiera show, więc te metody niczego nie pytają systemu.
        fn pressed(&self) -> Vec<String> {
            std::mem::take(&mut self.0.borrow_mut().pressed)
        }
        fn held(&self) -> Vec<String> {
            let mut out: Vec<String> = vec![];
            for (_, k) in &self.0.borrow().held {
                if !out.contains(k) {
                    out.push(k.clone());
                }
            }
            out
        }
        fn touched(&self) -> Vec<i64> {
            std::mem::take(&mut self.0.borrow_mut().touched)
        }
        fn fingers(&self) -> Vec<i64> {
            self.0.borrow().finger.into_iter().collect()
        }
        fn size(&self) -> Result<(i64, i64), Ctl> {
            let a = library()?;
            let s = &mut *self.0.borrow_mut();
            // SAFETY: jak w show.
            let (width, height) = if s.window == 0 { unsafe { s.largest(a)? } } else { s.room };
            Ok((width as i64, height as i64))
        }
        fn language(&self) -> String {
            let set = |name| std::env::var(name).ok().filter(|x| !x.is_empty());
            set("LC_ALL").or_else(|| set("LC_MESSAGES")).or_else(|| set("LANG")).unwrap_or_default()
        }
        fn share(&self, text: &str) -> Result<(), Ctl> {
            let a = library()?;
            let s = &mut *self.0.borrow_mut();
            s.copied = Some(text.to_string());
            // Bez okna nie ma kto trzymać schowka, więc przed pierwszym obrazem zrobi to dopiero create.
            if s.window != 0 && !s.closed {
                // SAFETY: jak w show.
                unsafe { s.copy(a) }
            }
            Ok(())
        }
        fn opened_link(&self) -> String {
            String::new()
        }
    }
}

// AppKit bez bibliotek z crates.io: wywołania idą przez objc_msgSend, a funkcje daje dlopen, więc programy
// bez okna nie są z nim zlinkowane.
#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use std::ffi::c_void;
    use std::mem::transmute;

    type Id = *mut c_void;
    const NIL: Id = std::ptr::null_mut();

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Rect {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Size(f64, f64);

    #[repr(C)]
    struct Api {
        msg: *mut u8,
        class: unsafe extern "C" fn(*const c_char) -> Id,
        sel: unsafe extern "C" fn(*const c_char) -> Id,
        push: unsafe extern "C" fn() -> Id,
        pop: unsafe extern "C" fn(Id),
        new_class: unsafe extern "C" fn(Id, *const c_char, usize) -> Id,
        add_method: unsafe extern "C" fn(Id, Id, extern "C" fn(Id, Id, Id), *const c_char) -> bool,
        register: unsafe extern "C" fn(Id),
        srgb: *const Id,
        space: unsafe extern "C" fn(Id) -> Id,
        data: unsafe extern "C" fn(Id, *const u8, isize) -> Id,
        provider: unsafe extern "C" fn(Id) -> Id,
        image: unsafe extern "C" fn(usize, usize, usize, usize, usize, Id, u32, Id, *const f64, bool, u32) -> Id,
        release: unsafe extern "C" fn(Id),
        // Na iPhonie nie jest potrzebne i tam go nie ma.
        screen: Option<Screen>,
    }
    #[repr(C)]
    struct Screen {
        session: unsafe extern "C" fn() -> Id,
        display: unsafe extern "C" fn() -> u32,
        bounds: unsafe extern "C" fn(u32) -> Rect,
    }
    fn api() -> Option<&'static Api> {
        static API: std::sync::OnceLock<Option<Api>> = std::sync::OnceLock::new();
        API.get_or_init(|| {
            // Ten sam program działa na macOS i na iPhonie. UIKit jest pod tą ścieżką tylko na iPhonie.
            let libs = [phone::UIKIT, c"/System/Library/Frameworks/AppKit.framework/AppKit"];
            let screen = dlfuns(&libs[1..], [c"CGSessionCopyCurrentDictionary", c"CGMainDisplayID", c"CGDisplayBounds"]);
            let p = dlfuns(
                &libs,
                [
                    c"objc_msgSend",
                    c"objc_getClass",
                    c"sel_registerName",
                    c"objc_autoreleasePoolPush",
                    c"objc_autoreleasePoolPop",
                    c"objc_allocateClassPair",
                    c"class_addMethod",
                    c"objc_registerClassPair",
                    c"kCGColorSpaceSRGB",
                    c"CGColorSpaceCreateWithName",
                    c"CFDataCreate",
                    c"CGDataProviderCreateWithCFData",
                    c"CGImageCreate",
                    c"CFRelease",
                ],
            )?;
            // SAFETY: każde pole dostaje funkcję, którą nazywa, a pola Screen stoją w kolejności nazw.
            unsafe {
                let screen = screen.map(|s| transmute::<[*mut u8; 3], Screen>(s));
                let [msg, class, sel, push, pop, new_class, add_method, register, srgb, space, data, provider, image, release] = p;
                Some(Api {
                    msg,
                    class: transmute(class),
                    sel: transmute(sel),
                    push: transmute(push),
                    pop: transmute(pop),
                    new_class: transmute(new_class),
                    add_method: transmute(add_method),
                    register: transmute(register),
                    srgb: srgb as *const Id,
                    space: transmute(space),
                    data: transmute(data),
                    provider: transmute(provider),
                    image: transmute(image),
                    release: transmute(release),
                    screen,
                })
            }
        })
        .as_ref()
    }
    // SAFETY: wskaźniki na funkcje i stałą systemu.
    unsafe impl Sync for Api {}
    unsafe impl Send for Api {}

    // msg!(odbiorca, "metoda:", typ argumentu = wartość, …) -> typ wyniku
    macro_rules! msg {
        ($api:expr, $to:expr, $name:literal $(, $t:ty = $x:expr)* => $r:ty) => {{
            let sel = ($api.sel)(concat!($name, "\0").as_ptr() as *const c_char);
            let f: unsafe extern "C" fn(Id, Id $(, $t)*) -> $r = transmute($api.msg);
            f($to, sel $(, $x)*)
        }};
    }

    // Zamknięcie okna. Okno jest jedno: main ma najwyżej jeden zasób Window, bo drugi korzysta z tego samego.
    static CLOSED: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
    extern "C" fn will_close(_: Id, _: Id, _: Id) {
        CLOSED.store(true, core::sync::atomic::Ordering::Relaxed);
    }

    #[derive(Default)]
    struct State {
        app: usize,
        window: usize,
        layer: usize,
        title: String,
        // Kod klawisza i jego nazwa: puszczony klawisz ma czasem inny znak, bo zmienił się Shift.
        held: Vec<(u16, String)>,
        pressed: Vec<String>,
        // Czas ostatniego obrazu w sekundach.
        last: f64,
        touch: Fingers,
    }
    // Stan czyta i zmienia tylko główny wątek.
    struct Mac(RefCell<State>);

    pub fn open() -> Result<Box<dyn WindowApi>, Ctl> {
        Ok(Box::new(Mac(RefCell::new(State { title: "Sowa".into(), ..State::default() }))))
    }
    // AppKit ładuje się kilka milisekund i zajmuje pamięć, więc dopiero przy pierwszym obrazie: program,
    // który tym razem okna nie otwiera, nie płaci za nie i działa też bez ekranu.
    fn first() -> Result<&'static Api, Ctl> {
        let Some(a) = api() else { return terr(tr("Window: the AppKit library is missing", "Window: nie ma biblioteki AppKit")) };
        // SAFETY: funkcje systemu; słownik sesji oddajemy.
        unsafe {
            let Some(screen) = &a.screen else { return Ok(a) };
            let session = (screen.session)();
            if session.is_null() {
                return terr(tr("Window: there is no screen to open a window on", "Window: nie ma ekranu, na którym można otworzyć okno"));
            }
            (a.release)(session);
        }
        Ok(a)
    }

    fn now() -> f64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
    }
    // Nazwy klawiszy bez znaku; reszta nazywa się tak jak jej znak bez Shift.
    fn special(code: u16) -> Option<&'static str> {
        Some(match code {
            123 => "left",
            124 => "right",
            125 => "down",
            126 => "up",
            49 => "space",
            36 | 76 => "enter",
            53 => "escape",
            48 => "tab",
            51 => "backspace",
            56 | 60 => "shift",
            59 | 62 => "control",
            58 | 61 => "option",
            _ => return None,
        })
    }

    impl Mac {
        fn run<X>(&self, f: impl Fn(&Api, &mut State) -> X) -> Result<X, Ctl> {
            let a = match api() {
                Some(a) if self.0.borrow().window != 0 => a,
                _ => first()?,
            };
            let mut out = None;
            let ok = main_thread::do_main(&mut || {
                // SAFETY: pula żyje tylko na czas f.
                unsafe {
                    let pool = (a.push)();
                    out = Some(f(a, &mut self.0.borrow_mut()));
                    (a.pop)(pool);
                }
            });
            match out {
                Some(x) if ok => Ok(x),
                _ => terr(tr("Window: a window works only in the main thread of the program", "Window: okno działa tylko w głównym wątku programu")),
            }
        }
    }
    unsafe fn text(a: &Api, t: &str) -> Id {
        let t = CString::new(t.replace('\0', "")).unwrap();
        msg!(a, (a.class)(c"NSString".as_ptr()), "stringWithUTF8String:", *const c_char = t.as_ptr() => Id)
    }

    unsafe fn string(a: &Api, t: Id) -> String {
        let t = if t.is_null() { std::ptr::null() } else { msg!(a, t, "UTF8String" => *const c_char) };
        if t.is_null() { String::new() } else { CStr::from_ptr(t).to_string_lossy().into_owned() }
    }

    unsafe fn largest(screen: &Screen) -> Size {
        let all = (screen.bounds)((screen.display)());
        Size(0.8 * all.w, 0.8 * all.h)
    }
    // Okno ma rozmiar największej całkowitej wielokrotności obrazu, która zajmuje do 4/5 ekranu.
    unsafe fn create(a: &Api, s: &mut State, width: usize, height: usize) {
        let class = |n: &CStr| (a.class)(n.as_ptr());
        let app = msg!(a, class(c"NSApplication"), "sharedApplication" => Id);
        msg!(a, app, "setActivationPolicy:", isize = 0 => bool);
        msg!(a, app, "finishLaunching" => ());
        let (w, h) = (width as f64, height as f64);
        let Some(screen) = &a.screen else { return phone::create(a, s) };
        let most = largest(screen);
        let times = (most.0 / w).min(most.1 / h).floor().max(1.0);
        let all = Rect { x: 0.0, y: 0.0, w: w * times, h: h * times };
        let win = msg!(a, class(c"NSWindow"), "alloc" => Id);
        // Styl: pasek tytułu, zamykanie, minimalizacja, zmiana rozmiaru.
        let win = msg!(a, win, "initWithContentRect:styleMask:backing:defer:", Rect = all, usize = 15, usize = 2, bool = false => Id);
        msg!(a, win, "setReleasedWhenClosed:", bool = false => ());
        msg!(a, win, "setContentAspectRatio:", Size = Size(w, h) => ());
        msg!(a, win, "setBackgroundColor:", Id = msg!(a, class(c"NSColor"), "blackColor" => Id) => ());
        // Powiększony obraz ma ostre piksele, a nie rozmyte.
        let layer = msg!(a, class(c"CALayer"), "layer" => Id);
        msg!(a, layer, "setMagnificationFilter:", Id = text(a, "nearest") => ());
        msg!(a, layer, "setContentsGravity:", Id = text(a, "resizeAspect") => ());
        let view = msg!(a, win, "contentView" => Id);
        msg!(a, view, "setLayer:", Id = layer => ());
        msg!(a, view, "setWantsLayer:", bool = true => ());
        let mut watch = class(c"SowaWindow");
        if watch.is_null() {
            watch = (a.new_class)(class(c"NSObject"), c"SowaWindow".as_ptr(), 0);
            (a.add_method)(watch, (a.sel)(c"windowWillClose:".as_ptr()), will_close, c"v@:@".as_ptr());
            (a.register)(watch);
        }
        msg!(a, win, "setDelegate:", Id = msg!(a, watch, "new" => Id) => ());
        msg!(a, win, "setTitle:", Id = text(a, &s.title) => ());
        msg!(a, win, "center" => ());
        msg!(a, win, "makeKeyAndOrderFront:", Id = NIL => ());
        msg!(a, app, "activateIgnoringOtherApps:", bool = true => ());
        (s.app, s.window, s.layer) = (app as usize, win as usize, layer as usize);
    }

    unsafe fn draw(a: &Api, s: &State, pixels: &[u32], width: usize) {
        let data = (a.data)(NIL, pixels.as_ptr() as *const u8, 4 * pixels.len() as isize);
        let from = (a.provider)(data);
        let space = (a.space)(*a.srgb);
        // Słowa 32-bitowe od najmłodszego bajtu, najstarszy bajt pominięty.
        const LAYOUT: u32 = 2 << 12 | 6;
        let image = (a.image)(width, pixels.len() / width, 8, 32, 4 * width, space, LAYOUT, from, std::ptr::null(), false, 0);
        // Bez animacji: zwykła zmiana obrazu w warstwie to przenikanie przez ćwierć sekundy.
        let moves = (a.class)(c"CATransaction".as_ptr());
        msg!(a, moves, "begin" => ());
        msg!(a, moves, "setDisableActions:", bool = true => ());
        msg!(a, s.layer as Id, "setContents:", Id = image => ());
        msg!(a, moves, "commit" => ());
        for x in [image, space, from, data] {
            (a.release)(x);
        }
    }

    // Obsługuje zdarzenia do chwili `until`, a te, które już czekają, zawsze.
    unsafe fn events(a: &Api, s: &mut State, until: f64) {
        let app = s.app as Id;
        let mode = text(a, "kCFRunLoopDefaultMode");
        loop {
            let left = (until - now()).max(0.0);
            let date = msg!(a, (a.class)(c"NSDate".as_ptr()), "dateWithTimeIntervalSinceNow:", f64 = left => Id);
            let e = msg!(a, app, "nextEventMatchingMask:untilDate:inMode:dequeue:", usize = usize::MAX, Id = date, Id = mode, bool = true => Id);
            if e.is_null() {
                if left == 0.0 {
                    break;
                }
                continue;
            }
            match msg!(a, e, "type" => usize) {
                10 => key_down(a, s, e),
                11 => {
                    let code = msg!(a, e, "keyCode" => u16);
                    s.held.retain(|k| k.0 != code);
                }
                12 => modifier(a, s, e),
                // Przycisk wciśnięty, puszczony i kursor przesunięty z wciśniętym przyciskiem.
                kind @ (1 | 2 | 6) => {
                    msg!(a, app, "sendEvent:", Id = e => ());
                    mouse(a, s, e, kind);
                }
                _ => msg!(a, app, "sendEvent:", Id = e => ()),
            }
        }
        // Gdy pisze się już w innym oknie, o puszczeniu klawisza nikt tu nie powie.
        if !msg!(a, app, "isActive" => bool) {
            s.held.clear();
        }
    }
    unsafe fn inside(a: &Api, s: &State) -> Rect {
        let view = msg!(a, s.window as Id, "contentView" => Id);
        let mut all = Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 };
        let bounds = msg!(a, view, "valueForKey:", Id = text(a, "bounds") => Id);
        msg!(a, bounds, "getValue:", *mut Rect = &mut all => ());
        all
    }
    // Kursor z wciśniętym przyciskiem to jeden palec. Obraz jest pośrodku okna, a (0, 0) okna to lewy dolny róg.
    unsafe fn mouse(a: &Api, s: &mut State, e: Id, kind: usize) {
        if kind == 2 || msg!(a, e, "window" => usize) != s.window {
            return s.touch.down.clear();
        }
        let at = msg!(a, e, "locationInWindow" => Size);
        let all = inside(a, s);
        let times = (all.w / s.touch.size.0 as f64).min(all.h / s.touch.size.1 as f64);
        let (w, h) = (s.touch.size.0 as f64 * times, s.touch.size.1 as f64 * times);
        let (x, y) = (at.0 - (all.w - w) / 2.0, all.h - at.1 - (all.h - h) / 2.0);
        if kind == 1 || !s.touch.down.is_empty() {
            s.touch.at(0, kind == 1, (x, y), (w, h));
        }
    }
    const COMMAND: usize = 1 << 20;
    unsafe fn key_down(a: &Api, s: &mut State, e: Id) {
        let code = msg!(a, e, "keyCode" => u16);
        let name = match special(code) {
            Some(n) => n.to_string(),
            None => {
                let t = msg!(a, e, "charactersIgnoringModifiers" => Id);
                string(a, t).to_lowercase()
            }
        };
        if msg!(a, e, "modifierFlags" => usize) & COMMAND != 0 {
            if name == "q" || name == "w" {
                msg!(a, s.window as Id, "close" => ());
            }
            return;
        }
        down(s, code, name);
    }
    // Shift, Control i Option: zdarzenie mówi tylko, które są teraz wciśnięte.
    unsafe fn modifier(a: &Api, s: &mut State, e: Id) {
        let code = msg!(a, e, "keyCode" => u16);
        let bit = match special(code) {
            Some("shift") => 17,
            Some("control") => 18,
            Some("option") => 19,
            _ => return,
        };
        let on = msg!(a, e, "modifierFlags" => usize) >> bit & 1 == 1;
        if on && !s.held.iter().any(|k| k.0 == code) {
            down(s, code, special(code).unwrap().to_string());
        } else {
            s.held.retain(|k| k.0 != code);
        }
    }
    // Przytrzymany klawisz wysyła to samo zdarzenie wiele razy, a `pressed` podaje go raz.
    fn down(s: &mut State, code: u16, name: String) {
        if !name.is_empty() && !s.held.iter().any(|k| k.0 == code) {
            s.pressed.push(name.clone());
            s.held.push((code, name));
        }
    }

    const FRAME: f64 = 1.0 / 60.0;
    impl WindowApi for Mac {
        fn is_open(&self) -> bool {
            !CLOSED.load(core::sync::atomic::Ordering::Relaxed)
        }
        fn show(&self, pixels: Vec<u32>, width: usize) -> Result<(), Ctl> {
            out_flush();
            // SAFETY: wszystko niżej działa w głównym wątku, a obiekty okna żyją do końca programu.
            self.run(|a, s| unsafe {
                if s.window == 0 {
                    create(a, s, width, pixels.len() / width);
                }
                s.touch.size = (width, pixels.len() / width);
                if self.is_open() {
                    draw(a, s, &pixels, width);
                }
                if a.screen.is_none() {
                    return phone::frame(a, s);
                }
                // Stałe tempo: następny obraz 1/60 s po poprzednim, a nie po końcu obliczeń. Po dłuższej
                // przerwie program nie nadrabia zaległych obrazów.
                let t = now();
                let next = s.last + FRAME;
                s.last = if next < t || next > t + FRAME { t } else { next };
                events(a, s, s.last);
            })
        }
        fn set_title(&self, title: &str) -> Result<(), Ctl> {
            let mut s = self.0.borrow_mut();
            if s.title == title {
                return Ok(());
            }
            s.title = title.to_string();
            let window = s.window;
            drop(s);
            if window == 0 {
                return Ok(());
            }
            // Na iPhonie okno nie ma paska z tytułem.
            self.run(|a, _| unsafe {
                if a.screen.is_some() {
                    msg!(a, window as Id, "setTitle:", Id = text(a, title) => ())
                }
            })
        }
        // Klawisze zbiera show, więc te dwie metody niczego nie pytają systemu.
        fn pressed(&self) -> Vec<String> {
            std::mem::take(&mut self.0.borrow_mut().pressed)
        }
        fn held(&self) -> Vec<String> {
            let mut out: Vec<String> = vec![];
            for (_, k) in &self.0.borrow().held {
                if !out.contains(k) {
                    out.push(k.clone());
                }
            }
            out
        }
        fn touched(&self) -> Vec<i64> {
            std::mem::take(&mut self.0.borrow_mut().touch.touched)
        }
        fn fingers(&self) -> Vec<i64> {
            self.0.borrow().touch.points()
        }
        fn size(&self) -> Result<(i64, i64), Ctl> {
            // SAFETY: jak w show.
            let Size(width, height) = self.run(|a, s| unsafe {
                match &a.screen {
                    None => phone::size(a),
                    Some(screen) if s.window == 0 => largest(screen),
                    Some(_) => {
                        let all = inside(a, s);
                        Size(all.w, all.h)
                    }
                }
            })?;
            Ok((width as i64, height as i64))
        }
        // Nie potrzebuje ekranu ani głównego wątku.
        fn language(&self) -> String {
            let Some(a) = api() else { return String::new() };
            // SAFETY: napis systemu żyje, dopóki jest pula, a tu powstaje jego kopia.
            unsafe {
                let pool = (a.push)();
                let all = msg!(a, (a.class)(c"NSLocale".as_ptr()), "preferredLanguages" => Id);
                let out = string(a, msg!(a, all, "firstObject" => Id));
                (a.pop)(pool);
                out
            }
        }
        fn share(&self, t: &str) -> Result<(), Ctl> {
            // SAFETY: jak w show.
            self.run(|a, _| unsafe {
                if a.screen.is_none() {
                    return phone::share(a, t);
                }
                let board = msg!(a, (a.class)(c"NSPasteboard".as_ptr()), "generalPasteboard" => Id);
                msg!(a, board, "clearContents" => isize);
                msg!(a, board, "setString:forType:", Id = text(a, t), Id = text(a, "public.utf8-plain-text") => bool);
            })
        }
        fn opened_link(&self) -> String {
            phone::opened_link()
        }
    }

    // Program z oknem. Na iPhonie pętlę głównego wątku prowadzi system, więc program rusza dopiero z niej.
    pub fn launch(go: &dyn Fn()) {
        phone::launch(go)
    }

    // Okno na iPhonie (`sowa build --target ios`): obraz na całym ekranie, a zamiast klawiszy palce. Wszystko
    // dzieje się w głównym wątku: UIKit woła program, a show oddaje mu sterowanie do następnej klatki.
    mod phone {
        use super::*;
        use core::sync::atomic::{AtomicBool, AtomicPtr, Ordering::Relaxed};

        pub const UIKIT: &CStr = c"/System/Library/Frameworks/UIKit.framework/UIKit";
        #[repr(C)]
        struct Ui {
            main: unsafe extern "C" fn(c_int, *const Id, Id, Id) -> c_int,
            run: unsafe extern "C" fn(Id, f64, bool) -> i32,
            mode: *const Id,
        }
        // SAFETY: wskaźniki na funkcje i stałą systemu.
        unsafe impl Sync for Ui {}
        unsafe impl Send for Ui {}
        fn ui() -> Option<&'static Ui> {
            static UI: std::sync::OnceLock<Option<Ui>> = std::sync::OnceLock::new();
            UI.get_or_init(|| {
                let p = dlfuns(&[UIKIT], [c"UIApplicationMain", c"CFRunLoopRunInMode", c"kCFRunLoopDefaultMode"])?;
                // SAFETY: pola Ui stoją w tej samej kolejności co nazwy.
                Some(unsafe { transmute::<[*mut u8; 3], Ui>(p) })
            })
            .as_ref()
        }

        type Go<'a> = &'a dyn Fn();
        static GO: AtomicPtr<Go> = AtomicPtr::new(std::ptr::null_mut());
        // Okno, widok i to, co zebrały dotknięcia od ostatniego obrazu.
        static VIEW: AtomicPtr<c_void> = AtomicPtr::new(NIL);
        static WINDOW: AtomicPtr<c_void> = AtomicPtr::new(NIL);
        static TICK: AtomicBool = AtomicBool::new(false);
        struct Main<T>(RefCell<T>);
        // SAFETY: czyta i zmienia je tylko główny wątek, bo na iPhonie program działa właśnie w nim.
        unsafe impl<T> Sync for Main<T> {}
        static TOUCHES: Main<Vec<Touch>> = Main(RefCell::new(Vec::new()));
        static LINK: Main<String> = Main(RefCell::new(String::new()));
        struct Touch {
            id: usize,
            // 0 początek, 1 i 2 ruch albo bez ruchu, 3 i 4 koniec.
            phase: isize,
            x: f64,
            y: f64,
        }

        pub fn launch(go: &dyn Fn()) {
            let (Some(ui), Some(a)) = (ui(), api()) else { return go() };
            let mut go: Go = go;
            GO.store((&raw mut go).cast(), Relaxed);
            // SAFETY: UIApplicationMain nie wraca, więc `go` żyje do końca programu. Metody mają typy, które podaje
            // napis obok.
            unsafe {
                let class = |n: &CStr| (a.class)(n.as_ptr());
                let method = |of: Id, name: &CStr, f: *const (), types: &CStr| {
                    let f: extern "C" fn(Id, Id, Id) = transmute(f);
                    (a.add_method)(of, (a.sel)(name.as_ptr()), f, types.as_ptr())
                };
                let app = (a.new_class)(class(c"UIResponder"), c"SowaApp".as_ptr(), 0);
                method(app, c"application:didFinishLaunchingWithOptions:", ready as *const (), c"B@:@@");
                method(app, c"application:openURL:options:", link as *const (), c"B@:@@@");
                method(app, c"sowaRun:", run as *const (), c"v@:@");
                method(app, c"sowaTick:", tick as *const (), c"v@:@");
                (a.register)(app);
                let view = (a.new_class)(class(c"UIView"), c"SowaView".as_ptr(), 0);
                for name in [c"touchesBegan:withEvent:", c"touchesMoved:withEvent:", c"touchesEnded:withEvent:", c"touchesCancelled:withEvent:"] {
                    method(view, name, touch as *const (), c"v@:@@");
                }
                (a.register)(view);
                let pool = (a.push)();
                let name = text(a, "SowaApp");
                (ui.main)(0, std::ptr::null(), NIL, name);
                (a.pop)(pool);
            }
        }

        extern "C" fn ready(me: Id, _: Id, _: Id, _: Id) -> bool {
            let Some(a) = api() else { return false };
            // SAFETY: główny wątek; okno i widok żyją do końca programu.
            unsafe {
                let class = |n: &CStr| (a.class)(n.as_ptr());
                let window = msg!(a, class(c"UIWindow"), "new" => Id);
                let control = msg!(a, class(c"UIViewController"), "new" => Id);
                let view = msg!(a, class(c"SowaView"), "new" => Id);
                msg!(a, view, "setMultipleTouchEnabled:", bool = true => ());
                msg!(a, view, "setBackgroundColor:", Id = msg!(a, class(c"UIColor"), "blackColor" => Id) => ());
                msg!(a, control, "setView:", Id = view => ());
                msg!(a, window, "setRootViewController:", Id = control => ());
                msg!(a, window, "makeKeyAndVisible" => ());
                VIEW.store(view, Relaxed);
                WINDOW.store(window, Relaxed);
                // Ta metoda ma wrócić, a program nie wraca, więc rusza zaraz po niej.
                msg!(a, me, "performSelector:withObject:afterDelay:", Id = (a.sel)(c"sowaRun:".as_ptr()), Id = NIL, f64 = 0.0 => ());
            }
            true
        }
        // Ktoś otworzył aplikację linkiem, także wtedy, gdy już działała.
        extern "C" fn link(_: Id, _: Id, _: Id, url: Id, _: Id) -> bool {
            let Some(a) = api() else { return false };
            // SAFETY: główny wątek, a adres żyje przez to wywołanie.
            *LINK.0.borrow_mut() = unsafe { string(a, msg!(a, url, "absoluteString" => Id)) };
            true
        }
        pub fn opened_link() -> String {
            LINK.0.take()
        }
        pub unsafe fn share(a: &Api, t: &str) {
            let class = |n: &CStr| (a.class)(n.as_ptr());
            let all = msg!(a, class(c"NSArray"), "arrayWithObject:", Id = text(a, t) => Id);
            let sheet = msg!(a, msg!(a, class(c"UIActivityViewController"), "alloc" => Id), "initWithActivityItems:applicationActivities:", Id = all, Id = NIL => Id);
            // Na iPadzie to dymek, który musi wychodzić z jakiegoś widoku. Na iPhonie dymka nie ma.
            let bubble = msg!(a, sheet, "popoverPresentationController" => Id);
            if !bubble.is_null() {
                msg!(a, bubble, "setSourceView:", Id = VIEW.load(Relaxed) => ());
            }
            let control = msg!(a, WINDOW.load(Relaxed), "rootViewController" => Id);
            msg!(a, control, "presentViewController:animated:completion:", Id = sheet, bool = true, Id = NIL => ());
            (a.release)(sheet);
        }
        extern "C" fn run(me: Id, _: Id, _: Id) {
            if let Some(a) = api() {
                // SAFETY: główny wątek; pętlę systemu trzyma ten sam wątek do końca programu.
                unsafe {
                    let sel = (a.sel)(c"sowaTick:".as_ptr());
                    let link = msg!(a, (a.class)(c"CADisplayLink".as_ptr()), "displayLinkWithTarget:selector:", Id = me, Id = sel => Id);
                    let runs = msg!(a, (a.class)(c"NSRunLoop".as_ptr()), "mainRunLoop" => Id);
                    msg!(a, link, "addToRunLoop:forMode:", Id = runs, Id = text(a, "kCFRunLoopDefaultMode") => ());
                }
            }
            // SAFETY: launch zapisał adres przed startem aplikacji.
            unsafe { (*GO.load(Relaxed))() };
            std::process::exit(0)
        }
        extern "C" fn tick(_: Id, _: Id, _: Id) {
            TICK.store(true, Relaxed);
        }
        extern "C" fn touch(me: Id, _: Id, touches: Id, _: Id) {
            let Some(a) = api() else { return };
            // SAFETY: główny wątek, a obiekty żyją przez to wywołanie.
            unsafe {
                let all = msg!(a, touches, "allObjects" => Id);
                for i in 0..msg!(a, all, "count" => usize) {
                    let t = msg!(a, all, "objectAtIndex:", usize = i => Id);
                    let at = msg!(a, t, "locationInView:", Id = me => Size);
                    TOUCHES.0.borrow_mut().push(Touch { id: t as usize, phase: msg!(a, t, "phase" => isize), x: at.0, y: at.1 });
                }
            }
        }

        // Obraz pod wyspą, narożnikami i paskiem na dole byłby zasłonięty, więc leży w bezpiecznej części ekranu.
        pub unsafe fn create(a: &Api, s: &mut State) {
            let layer = msg!(a, (a.class)(c"CALayer".as_ptr()), "new" => Id);
            msg!(a, layer, "setMagnificationFilter:", Id = text(a, "nearest") => ());
            let under = msg!(a, VIEW.load(Relaxed), "layer" => Id);
            msg!(a, under, "addSublayer:", Id = layer => ());
            (s.window, s.layer) = (WINDOW.load(Relaxed) as usize, layer as usize);
            place(a, s);
        }
        // Bezpieczna część ekranu i ile prawdziwych punktów ekranu ma jeden punkt systemu.
        unsafe fn room(a: &Api) -> (Rect, f64) {
            let view = VIEW.load(Relaxed);
            let all = msg!(a, view, "bounds" => Rect);
            // Odstępy: góra, lewo, dół, prawo.
            let Rect { x: top, y: left, w: bottom, h: right } = msg!(a, view, "safeAreaInsets" => Rect);
            let dots = msg!(a, msg!(a, (a.class)(c"UIScreen".as_ptr()), "mainScreen" => Id), "nativeScale" => f64);
            (Rect { x: left, y: top, w: all.w - left - right, h: all.h - top - bottom }, dots)
        }
        pub unsafe fn size(a: &Api) -> Size {
            let (all, dots) = room(a);
            Size(all.w * dots, all.h * dots)
        }
        // Obraz wypełnia całą szerokość albo wysokość, więc powiększenie bywa ułamkowe. Na gęstym ekranie telefonu nie
        // widać, że jedne piksele są o punkt szersze od innych, a czarne pasy widać.
        unsafe fn place(a: &Api, s: &State) -> Rect {
            let (Rect { x: left, y: top, w, h }, dots) = room(a);
            let (wide, high) = (s.touch.size.0.max(1) as f64, s.touch.size.1.max(1) as f64);
            let times = (w / wide).min(h / high);
            let size = (wide * times, high * times);
            let round = |x: f64| (x * dots + 0.5).floor() / dots;
            Rect { x: round(left + (w - size.0) / 2.0), y: round(top + (h - size.1) / 2.0), w: size.0, h: size.1 }
        }

        // Oddaje sterowanie systemowi do następnej klatki ekranu. W tle klatek nie ma, więc program czeka tu, aż
        // człowiek do niego wróci.
        pub unsafe fn frame(a: &Api, s: &mut State) {
            let Some(ui) = ui() else { return };
            let now = place(a, s);
            let moves = (a.class)(c"CATransaction".as_ptr());
            msg!(a, moves, "begin" => ());
            msg!(a, moves, "setDisableActions:", bool = true => ());
            msg!(a, s.layer as Id, "setFrame:", Rect = now => ());
            msg!(a, moves, "commit" => ());
            loop {
                (ui.run)(*ui.mode, 0.1, true);
                if TICK.swap(false, Relaxed) {
                    break;
                }
            }
            for t in TOUCHES.0.take() {
                s.touch.at(t.id, t.phase == 0, (t.x - now.x, t.y - now.y), (now.w, now.h));
                if t.phase > 2 {
                    s.touch.down.retain(|f| f.0 != t.id);
                }
            }
        }
    }
}

// Okno, dźwięk i pliki w przeglądarce. Funkcje daje sowa.js, a tam strona decyduje, co program dostanie.
#[cfg(target_family = "wasm")]
mod page {
    use super::*;

    #[link(wasm_import_module = "sowa")]
    unsafe extern "C" {
        // Każde *_open: 0, gdy strona tego nie podała.
        fn window_open() -> i32;
        fn window_is_open() -> i32;
        // Wstrzymuje program do następnej klatki, a strona w tym czasie działa.
        fn window_show(pixels: *const u32, count: usize, width: usize);
        fn window_title(text: *const u8, len: usize);
        // Nazwy klawiszy albo numery punktów (0 pressed, 1 held, 2 touched, 3 fingers) rozdzielone zerem;
        // długość wyniku, a treść odbiera take.
        fn window_keys(what: i32) -> usize;
        // 0 szerokość, 1 wysokość.
        fn window_size(what: i32) -> i32;
        // Długość jak w window_keys.
        fn window_language() -> usize;
        fn window_link() -> usize;
        fn window_share(text: *const u8, len: usize);
        fn speaker_open() -> i32;
        fn speaker_play(samples: *const i16, count: usize);
        fn files_open() -> i32;
        fn files_list(dir: *const u8, len: usize) -> usize;
        fn files_read(path: *const u8, len: usize) -> usize;
        // 0, gdy strona nie ma już miejsca.
        fn files_write(path: *const u8, len: usize, data: *const u8, size: usize) -> i32;
        fn files_remove(path: *const u8, len: usize);
        fn take(to: *mut u8);
    }

    // SAFETY (cały moduł): sowa.js czyta podane kawałki pamięci tylko w czasie wywołania, a take zapisuje
    // dokładnie tyle bajtów, ile zwróciła funkcja przed nim.
    pub fn taken(len: usize) -> Vec<u8> {
        let mut out = vec![0; len];
        unsafe { take(out.as_mut_ptr()) };
        out
    }
    fn names(len: usize) -> Vec<String> {
        let all = String::from_utf8_lossy(&taken(len)).into_owned();
        all.split('\0').filter(|x| !x.is_empty()).map(String::from).collect()
    }

    struct Page;
    pub fn window() -> Result<Box<dyn WindowApi>, Ctl> {
        if unsafe { window_open() } == 0 {
            return terr(tr("Window: the page gave the program no place for the image (canvas in run from sowa.js)",
                "Window: strona nie dała programowi miejsca na obraz (canvas w run z sowa.js)"));
        }
        Ok(Box::new(Page))
    }
    impl WindowApi for Page {
        fn is_open(&self) -> bool {
            unsafe { window_is_open() != 0 }
        }
        fn show(&self, pixels: Vec<u32>, width: usize) -> Result<(), Ctl> {
            out_flush();
            unsafe { window_show(pixels.as_ptr(), pixels.len(), width) };
            Ok(())
        }
        fn set_title(&self, title: &str) -> Result<(), Ctl> {
            unsafe { window_title(title.as_ptr(), title.len()) };
            Ok(())
        }
        fn pressed(&self) -> Vec<String> {
            names(unsafe { window_keys(0) })
        }
        fn held(&self) -> Vec<String> {
            names(unsafe { window_keys(1) })
        }
        fn touched(&self) -> Vec<i64> {
            names(unsafe { window_keys(2) }).iter().filter_map(|n| n.parse().ok()).collect()
        }
        fn fingers(&self) -> Vec<i64> {
            names(unsafe { window_keys(3) }).iter().filter_map(|n| n.parse().ok()).collect()
        }
        fn size(&self) -> Result<(i64, i64), Ctl> {
            Ok(unsafe { (window_size(0) as i64, window_size(1) as i64) })
        }
        fn language(&self) -> String {
            String::from_utf8_lossy(&taken(unsafe { window_language() })).into_owned()
        }
        fn share(&self, text: &str) -> Result<(), Ctl> {
            unsafe { window_share(text.as_ptr(), text.len()) };
            Ok(())
        }
        fn opened_link(&self) -> String {
            String::from_utf8_lossy(&taken(unsafe { window_link() })).into_owned()
        }
    }

    pub fn speaker() -> Result<Box<dyn SpeakerApi>, Ctl> {
        if unsafe { speaker_open() } == 0 {
            return terr(tr("Speaker: the page did not let the program play (sound in run from sowa.js)", "Speaker: strona nie pozwoliła programowi grać (sound w run z sowa.js)"));
        }
        Ok(Box::new(Page))
    }
    impl SpeakerApi for Page {
        fn play(&self, samples: &[i16]) -> Result<(), Ctl> {
            unsafe { speaker_play(samples.as_ptr(), samples.len()) };
            Ok(())
        }
    }

    // Pliki z katalogu dir: ścieżka wewnątrz niego i treść.
    pub fn files(dir: &str) -> Result<Vec<(String, Vec<u8>)>, Ctl> {
        if unsafe { files_open() } == 0 {
            return terr(t!("Files: the page gave the program no place for files from directory {} (files in run from sowa.js)",
                "Files: strona nie dała programowi miejsca na pliki z katalogu {} (files w run z sowa.js)", dir));
        }
        let all = names(unsafe { files_list(dir.as_ptr(), dir.len()) });
        Ok(all
            .into_iter()
            .map(|name| {
                let path = format!("{}/{}", dir, name);
                let data = taken(unsafe { files_read(path.as_ptr(), path.len()) });
                (name, data)
            })
            .collect())
    }
    pub fn keep(dir: &str, path: &str, data: Option<&[u8]>) -> bool {
        let path = format!("{}/{}", dir, path);
        unsafe {
            match data {
                Some(d) => files_write(path.as_ptr(), path.len(), d.as_ptr(), d.len()) != 0,
                None => {
                    files_remove(path.as_ptr(), path.len());
                    true
                }
            }
        }
    }
}

pub struct Spec {
    // Funkcja, która tworzy zasób (maker).
    pub mk: fn(&Spec) -> R,
    pub ty: &'static str,
    pub url: Option<&'static str>,
    pub now: Option<&'static str>,
    pub fake: Option<&'static dyn Fn(V) -> R>,
    pub seed: Option<&'static str>,
    pub seed_env: Option<&'static str>,
    pub listen: Option<&'static str>,
    pub token_env: Option<&'static str>,
    pub login_env: Option<&'static str>,
    pub ca: Option<&'static str>,
    pub dir: Option<&'static str>,
    pub args: Option<&'static [&'static str]>,
    pub input: Option<&'static str>,
    pub cors: Option<&'static str>,
    pub public: Option<Public>,
    // Tylko Server: kolekcje, które zapytanie może zapisać po wysłaniu czegoś na zewnątrz (late.rs); samo "*" to
    // każda. None: program niczego nie wysyła ani nie śpi.
    pub late: Option<&'static [&'static str]>,
}

// Nazwa i funkcja tworząca zasób danego typu. Generator wpisuje samą nazwę.
pub fn maker(ty: &str) -> (&'static str, fn(&Spec) -> R) {
    match ty {
        "Db" => ("mk_db", mk_db),
        "Http" => ("mk_http", mk_http),
        "Window" => ("mk_window", mk_window),
        "Speaker" => ("mk_speaker", mk_speaker),
        "Clock" => ("mk_clock", mk_clock),
        "Tcp" => ("mk_tcp", mk_tcp),
        #[cfg(not(sowa_mini))]
        "Server" => ("mk_server", mk_server),
        #[cfg(not(sowa_mini))]
        "Files" | "ExecutableFiles" => ("files_new", files_new),
        _ => ("mk_small", mk_small),
    }
}
pub fn mk_db(sp: &Spec) -> R {
    match sp.url.unwrap_or("memory") {
        "memory" => mkdb(":memory:"),
        u if u.starts_with("sqlite:") => mkdb(&u["sqlite:".len()..]),
        u => terr(t!("Db: unsupported address {} (only sqlite:file and memory)", "Db: nieobsługiwany adres {} (tylko sqlite:plik i memory)", u)),
    }
}
pub fn mk_http(sp: &Spec) -> R {
    match (sp.fake, sp.url) {
        (None, None) => terr(tr("Http: sowa.toml has neither url nor fake", "Http: brak url ani fake w sowa.toml")),
        (fake, url) => {
            Ok(V::Cap(Rc::new(Cap::Http { fake, url: url.unwrap_or(""), token_env: sp.token_env, send: http_send })))
        }
    }
}
// Adres serwera, gdy w sowa.toml nie ma listen: tylko ten komputer.
#[cfg(not(sowa_mini))]
pub const LISTEN: &str = "127.0.0.1:7777";
#[cfg(not(sowa_mini))]
pub fn mk_server(sp: &Spec) -> R {
    let site = Site { listen: sp.listen.unwrap_or(LISTEN), cors: sp.cors, public: sp.public, late: sp.late };
    Ok(V::Cap(Rc::new(Cap::Server(site, serve))))
}
pub fn mk_clock(sp: &Spec) -> R {
    let now = sp.now.map(parse_dt).transpose()?;
    Ok(V::Cap(Rc::new(Cap::Clock { now, slept: Cell::new(0), from: std::time::Instant::now(), sleep })))
}
pub fn mk_small(sp: &Spec) -> R {
    match sp.ty {
        "Threads" => Ok(V::Cap(Rc::new(Cap::Threads))),
        "Random" => {
            let text = sp.seed.map(String::from).or_else(|| sp.seed_env.and_then(|k| std::env::var(k).ok()));
            let x = match text {
                Some(t) => match t.trim().parse::<i128>() {
                    // Każdy proces serwera losuje co innego.
                    Ok(n) => Xoshiro::seeded((n as u64).wrapping_add(process_number())),
                    Err(_) => return terr(t!("Random: seed {} is not a number", "Random: ziarno {} nie jest liczbą", t)),
                },
                None => Xoshiro::fresh()?,
            };
            Ok(V::Cap(Rc::new(Cap::Random(RefCell::new(x)))))
        }
        "Terminal" => Ok(V::Cap(Rc::new(Cap::Terminal(Term::new(sp))))),
        t => terr(t!("resource {} is not supported in the Rust backend", "zasób {} nie jest obsługiwany w backendzie Rust", t)),
    }
}

// ---------- Server ----------

// Numer procesu serwera od 0 (`processes` w sowa.toml).
fn process_number() -> u64 {
    #[cfg(not(any(sowa_mini, target_family = "wasm")))]
    return processes::number() as u64;
    #[cfg(any(sowa_mini, target_family = "wasm"))]
    0
}

mod server;
pub use server::*;

// ---------- Http: klient przez libcurl ----------
//
// std nie ma TLS, więc zapytania idą przez systemowy libcurl. Runtime ładuje go przez dlopen dopiero
// przy pierwszym zapytaniu: program bez Http nie potrzebuje libcurl ani przy kompilacji, ani przy
// uruchomieniu. Błąd połączenia to HttpError, a każdy kod HTTP to HttpResponse.

type CurlSetopt = unsafe extern "C" fn(*mut u8, c_int, ...) -> c_int;
struct Curl {
    handle: usize,
    init: unsafe extern "C" fn() -> *mut u8,
    setopt: CurlSetopt,
    perform: unsafe extern "C" fn(*mut u8) -> c_int,
    getinfo: unsafe extern "C" fn(*mut u8, c_int, ...) -> c_int,
    cleanup: unsafe extern "C" fn(*mut u8),
    strerror: unsafe extern "C" fn(c_int) -> *const c_char,
    slist_append: unsafe extern "C" fn(*mut u8, *const c_char) -> *mut u8,
    slist_free_all: unsafe extern "C" fn(*mut u8),
}

unsafe extern "C" {
    fn dlopen(file: *const c_char, mode: c_int) -> *mut u8;
    fn dlsym(handle: *mut u8, name: *const c_char) -> *mut u8;
}

// Stałe z curl/curl.h.
const CURLOPT_WRITEDATA: c_int = 10001;
const CURLOPT_URL: c_int = 10002;
const CURLOPT_POSTFIELDS: c_int = 10015;
const CURLOPT_HTTPHEADER: c_int = 10023;
const CURLOPT_CUSTOMREQUEST: c_int = 10036;
const CURLOPT_WRITEFUNCTION: c_int = 20011;
const CURLOPT_POST: c_int = 47;
const CURLOPT_POSTFIELDSIZE: c_int = 60;
const CURLOPT_FRESH_CONNECT: c_int = 74;
const CURLOPT_FORBID_REUSE: c_int = 75;
const CURLOPT_NOSIGNAL: c_int = 99;
const CURLOPT_TIMEOUT_MS: c_int = 155;
const CURLINFO_RESPONSE_CODE: c_int = 0x200000 + 2;
const CURLE_WRITE_ERROR: c_int = 23;

fn curl() -> Result<&'static Curl, &'static str> {
    out_flush();
    static LIB: std::sync::OnceLock<Result<Curl, &'static str>> = std::sync::OnceLock::new();
    LIB.get_or_init(|| unsafe {
        let mut h = std::ptr::null_mut();
        for name in [c"libcurl.4.dylib", c"libcurl.so.4", c"libcurl.so"] {
            h = dlopen(name.as_ptr(), 2);
            if !h.is_null() {
                break;
            }
        }
        if h.is_null() {
            return Err(tr("the libcurl library was not found", "nie znaleziono biblioteki libcurl"));
        }
        let sym = |n: &CStr| {
            let p = dlsym(h, n.as_ptr());
            if p.is_null() { Err(tr("libcurl lacks the needed functions", "libcurl bez potrzebnych funkcji")) } else { Ok(p) }
        };
        Ok(Curl {
            handle: h as usize,
            init: std::mem::transmute(sym(c"curl_easy_init")?),
            setopt: std::mem::transmute(sym(c"curl_easy_setopt")?),
            perform: std::mem::transmute(sym(c"curl_easy_perform")?),
            getinfo: std::mem::transmute(sym(c"curl_easy_getinfo")?),
            cleanup: std::mem::transmute(sym(c"curl_easy_cleanup")?),
            strerror: std::mem::transmute(sym(c"curl_easy_strerror")?),
            slist_append: std::mem::transmute(sym(c"curl_slist_append")?),
            slist_free_all: std::mem::transmute(sym(c"curl_slist_free_all")?),
        })
    })
    .as_ref()
    .map_err(|e| *e)
}

extern "C" fn curl_write(data: *const u8, size: usize, n: usize, out: *mut u8) -> usize {
    let out = unsafe { &mut *(out as *mut Vec<u8>) };
    // Inna liczba niż `size * n` kończy zapytanie.
    if out.len() + size * n > HTTP_MAX_ANSWER {
        return 0;
    }
    out.extend_from_slice(unsafe { std::slice::from_raw_parts(data, size * n) });
    size * n
}

// Własne połączenie. Na używanym już, które druga strona właśnie zamknęła, libcurl wysyła zapytanie drugi raz.
unsafe fn one_shot(lib: &Curl, h: *mut u8) {
    unsafe {
        (lib.setopt)(h, CURLOPT_FRESH_CONNECT, 1 as c_long);
        (lib.setopt)(h, CURLOPT_FORBID_REUSE, 1 as c_long);
    }
}
// Wysyła zapytanie i czeka na wynik: sam albo oddając w tym czasie wątek innym.
unsafe fn curl_go(lib: &Curl, h: *mut u8) -> c_int {
    match HTTP_WAIT.get() {
        Some(wait) => unsafe { wait(h) },
        None => unsafe { curl_wait(lib.perform, h) },
    }
}

// Najdłuższa odpowiedź. Dłuższa zajęłaby pamięć całemu programowi.
const HTTP_MAX_ANSWER: usize = 64 << 20;
// Adres do logu. Po `?` bywają hasła i kody, tak jak w logu serwera.
fn no_query(path: &str) -> String {
    path.split_once('?').map_or(path.into(), |(p, _)| format!("{}?…", p))
}

// Nagłówki z rekordu w `headers:` jako (nazwa, cała linia), np. pole `content_type` to `Content-Type`. Pole z NoField nie
// idzie wcale. None, gdy wartość mogłaby zacząć następną linię zapytania; log mówi, która, ale jej nie pokazuje.
type Headers = Vec<(String, CString)>;
fn http_headers(v: &V) -> Result<Option<Headers>, Ctl> {
    let fields = match v {
        V::Unit => return Ok(Some(vec![])),
        V::Rec(o) => &o.f,
        _ => return terr(tr("headers in Http is not a record", "headers w Http to nie rekord")),
    };
    let mut out = vec![];
    for (k, x) in fields.iter() {
        if matches!(x, V::Var(o) if o.n == NO_FIELD) {
            continue;
        }
        let x = st(x, k)?;
        let x = x.trim_matches([' ', '\t']);
        let big = |p: &str| p.get(..1).map_or(String::new(), |c| c.to_ascii_uppercase() + &p[1..]);
        let name = k.split('_').map(big).collect::<Vec<_>>().join("-");
        // `Nazwa:` bez wartości usuwa w libcurl nagłówek, a `Nazwa;` wysyła pusty.
        let line = if x.is_empty() { format!("{};", name) } else { format!("{}: {}", name, x) };
        match CString::new(line) {
            Ok(line) if !x.bytes().any(|b| (b < 32 && b != b'\t') || b == 127) => out.push((name, line)),
            _ => {
                eprintln!("{}", t!("[sowa] Http: the header {} has a control character, e.g. a line break", "[sowa] Http: nagłówek {} ma znak sterujący, np. koniec linii", name));
                return Ok(None);
            }
        }
    }
    Ok(Some(out))
}

type HttpSend = fn(&str, Option<&str>, &str, &str, &str, Headers) -> R;
fn http_send(url: &str, token_env: Option<&str>, method: &str, path: &str, body: &str, own: Headers) -> R {
    let full = format!("{}{}", url.trim_end_matches('/'), path);
    let fail = |why: &str| {
        eprintln!("[sowa] {}: {}", no_query(&full), why);
        Ok(vsing("HttpError"))
    };
    let lib = match curl() {
        Ok(l) => l,
        Err(e) => return fail(e),
    };
    let (Ok(c_url), Ok(c_body)) = (CString::new(full.as_str()), CString::new(body)) else { return fail(tr("zero byte in the address or body", "bajt zerowy w adresie albo treści")) };
    // Bez User-Agent niektóre serwery, np. api.github.com, odrzucają każde zapytanie.
    let given = |name: &str| own.iter().any(|(k, _)| k.eq_ignore_ascii_case(name));
    let mut headers: Vec<CString> = own.iter().map(|(_, line)| line.clone()).collect();
    if !given("Content-Type") {
        headers.push(c"Content-Type: application/json".into());
    }
    if !given("User-Agent") {
        headers.push(c"User-Agent: sowa".into());
    }
    if let Some(t) = token_env.filter(|_| !given("Authorization")).and_then(|k| std::env::var(k).ok()).filter(|t| !t.is_empty()) {
        match CString::new(format!("Authorization: Bearer {}", t)) {
            Ok(h) => headers.push(h),
            Err(_) => return fail(tr("zero byte in the token", "bajt zerowy w tokenie")),
        }
    }
    let mut out: Vec<u8> = vec![];
    let mut code: c_long = 0;
    let rc = unsafe {
        let h = (lib.init)();
        if h.is_null() {
            return fail(tr("curl_easy_init failed", "curl_easy_init nie zadziałał"));
        }
        let mut list = std::ptr::null_mut();
        for x in &headers {
            list = (lib.slist_append)(list, x.as_ptr());
        }
        (lib.setopt)(h, CURLOPT_URL, c_url.as_ptr());
        (lib.setopt)(h, CURLOPT_NOSIGNAL, 1 as c_long);
        (lib.setopt)(h, CURLOPT_TIMEOUT_MS, net_ms(10000));
        (lib.setopt)(h, CURLOPT_HTTPHEADER, list);
        if matches!(method, "Post" | "Put" | "Patch") {
            (lib.setopt)(h, CURLOPT_POST, 1 as c_long);
            (lib.setopt)(h, CURLOPT_POSTFIELDSIZE, body.len() as c_long);
            (lib.setopt)(h, CURLOPT_POSTFIELDS, c_body.as_ptr());
        }
        if let Some(m) = [("Put", c"PUT"), ("Patch", c"PATCH"), ("Delete", c"DELETE")].iter().find(|(m, _)| *m == method) {
            (lib.setopt)(h, CURLOPT_CUSTOMREQUEST, m.1.as_ptr());
        }
        if method != "Get" {
            one_shot(lib, h);
        }
        (lib.setopt)(h, CURLOPT_WRITEFUNCTION, curl_write as extern "C" fn(*const u8, usize, usize, *mut u8) -> usize);
        (lib.setopt)(h, CURLOPT_WRITEDATA, &mut out as *mut Vec<u8> as *mut u8);
        let rc = curl_go(lib, h);
        (lib.getinfo)(h, CURLINFO_RESPONSE_CODE, &mut code as *mut c_long);
        (lib.cleanup)(h);
        (lib.slist_free_all)(list);
        rc
    };
    if rc == CURLE_WRITE_ERROR {
        return fail(&t!("the response is over {} MB", "odpowiedź ma więcej niż {} MB", HTTP_MAX_ANSWER >> 20));
    }
    if rc != 0 {
        let why = unsafe { CStr::from_ptr((lib.strerror)(rc)) }.to_string_lossy().into_owned();
        return fail(&why);
    }
    mk("HttpResponse", vec![("status", V::Int(code as i64)), ("body", s(&String::from_utf8_lossy(&out)))])
}

// ---------- Tcp: połączenie z jednym serwerem ----------
//
// Runtime zna tylko bajty: łączy się, szyfruje i pamięta połączenie między wywołaniami. Protokół, np.
// Postgresa, jest w bibliotece w Sowie. Jeden zasób to jedno połączenie, a w serwerze najwyżej LINES, po jednym na
// rozmowę. Kod zna je tylko przez `dyn`, tak jak okno.
pub trait TcpApi {
    fn call(&self, name: &str, a: V, b: V) -> R;
}

// Adres z [resources]: `postgres://jan@127.0.0.1:5432/sklep`. Dla Tcp liczy się serwer i port, resztę czyta biblioteka.
pub struct TcpUrl<'a> {
    pub user: Option<&'a str>,
    pub host: &'a str,
    pub port: u16,
}
pub fn tcp_url(url: &str) -> Option<TcpUrl<'_>> {
    let (scheme, rest) = url.split_once("://")?;
    let good = |b: u8| b.is_ascii_graphic();
    if scheme.is_empty() || !scheme.bytes().all(|b| b.is_ascii_lowercase()) || !rest.bytes().all(good) {
        return None;
    }
    let rest = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    let (user, at) = match rest.rsplit_once('@') {
        Some((u, a)) => (Some(u), a),
        None => (None, rest),
    };
    let (host, port) = at.rsplit_once(':')?;
    let inner = host.strip_prefix('[').and_then(|h| h.strip_suffix(']'));
    if host.is_empty() || inner.is_none() && host.contains([':', '[', ']']) || !port.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(TcpUrl { user, host: inner.unwrap_or(host), port: port.parse().ok().filter(|p| *p > 0)? })
}

// Adres atrapy, która nie podaje swojego.
const TCP_FAKE: &str = "test://test@localhost:1/test";

pub fn mk_tcp(sp: &Spec) -> R {
    let api: Box<dyn TcpApi> = match (sp.fake, sp.url) {
        (Some(fake), url) => Box::new(FakeTcp { fake, url: url.unwrap_or(TCP_FAKE), open: Cell::new(false), sent: Default::default() }),
        (None, Some(url)) => tcp::new(sp, url)?,
        (None, None) => return terr(tr("Tcp: sowa.toml has neither url nor fake", "Tcp: brak url ani fake w sowa.toml")),
    };
    Ok(V::Cap(Rc::new(Cap::Tcp(api))))
}

fn tcp_fail(url: &str, why: &str) -> R {
    eprintln!("[sowa] {}: {}", url, why);
    Ok(vsing("TcpError"))
}

// Atrapa z [resources.test]: funkcja, która na wysłane bajty daje odpowiedź. Jest czysta, więc nie wie, co
// wysłano wcześniej. Dlatego nic tu nie jest zapamiętane i biblioteka za każdym razem wysyła całość.
struct FakeTcp {
    fake: &'static dyn Fn(V) -> R,
    url: &'static str,
    open: Cell<bool>,
    // Bajty z `push`, które czekają na `ask`.
    sent: RefCell<Vec<u8>>,
}
impl TcpApi for FakeTcp {
    fn call(&self, name: &str, a: V, _: V) -> R {
        match name {
            "url" => Ok(s(self.url)),
            "login" => Ok(s("test:test")),
            "needs_tls" => Ok(V::Bool(false)),
            "open" => Ok(V::Bool(!self.open.replace(true))),
            "push" => {
                self.sent.borrow_mut().extend_from_slice(&bytes_of(&a, "tcp.push")?);
                Ok(V::Unit)
            }
            "ask" => {
                let mut all = std::mem::take(&mut *self.sent.borrow_mut());
                if all.is_empty() {
                    return (self.fake)(a);
                }
                all.extend_from_slice(&bytes_of(&a, "tcp.ask")?);
                (self.fake)(V::Bytes(Rc::new(all)))
            }
            "nonce" => Ok(V::Bytes(Rc::new(vec![7; TCP_NONCE]))),
            "recall" => Ok(V::Bytes(Rc::new(vec![]))),
            "more" => tcp_fail(self.url, tr("the fake has no more data", "atrapa nie ma więcej danych")),
            "start_tls" => tcp_fail(self.url, tr("the fake has no encryption", "atrapa nie ma szyfrowania")),
            "close" => {
                self.open.set(false);
                self.sent.borrow_mut().clear();
                Ok(V::Unit)
            }
            _ => Ok(V::Unit),
        }
    }
}
const TCP_NONCE: usize = 24;

#[cfg(not(all(unix, not(sowa_mini))))]
mod tcp {
    use super::*;
    pub fn new(_: &Spec, _: &'static str) -> Result<Box<dyn TcpApi>, Ctl> {
        Err(Ctl::Type(tr("Tcp works only on macOS and Linux", "Tcp działa tylko na macOS i Linuksie").into()))
    }
    #[cfg(not(sowa_mini))]
    pub fn over(_: usize) {}
}
#[cfg(all(unix, not(sowa_mini)))]
mod tcp {
    use super::*;
    use std::collections::VecDeque;
    use std::net::{TcpStream, ToSocketAddrs};
    use std::os::fd::AsRawFd;
    use std::time::Duration;

    // Tyle najwyżej trwa połączenie i każde czekanie, dopóki biblioteka nie skończy pierwszej rozmowy. Potem czeka
    // bez końca, bo zapytanie może długo liczyć, a zerwane połączenie wykrywa keepalive.
    const WAIT: u64 = 10;
    // Ile rozmów z jednym zasobem prowadzi naraz serwer. Następne żądania czekają w kolejce na wolne połączenie.
    // Baza i tak liczy naraz tylko tyle, ile ma rdzeni, a każde połączenie zajmuje u niej pamięć.
    const LINES: usize = 10;
    const LINUX: bool = cfg!(target_os = "linux");
    const PEEK: c_int = 2;
    const DONTWAIT: c_int = if LINUX { 0x40 } else { 0x80 };
    // Zapis do zerwanego połączenia ma dać błąd, a nie sygnał. Na macOS ustawia to już std.
    const NOSIGNAL: c_int = if LINUX { 0x4000 } else { 0 };
    const POLLIN: i16 = 1;
    const POLLOUT: i16 = 4;
    // Porcja do odczytu: rośnie, gdy serwer wysyła dużo naraz.
    const SMALL: usize = 16 << 10;
    const LARGE: usize = 1 << 20;

    #[repr(C)]
    struct PollFd {
        fd: c_int,
        events: i16,
        got: i16,
    }
    unsafe extern "C" {
        fn recv(fd: c_int, to: *mut u8, n: usize, flags: c_int) -> isize;
        fn send(fd: c_int, from: *const u8, n: usize, flags: c_int) -> isize;
        #[cfg(target_os = "linux")]
        fn poll(fds: *mut PollFd, n: std::ffi::c_ulong, ms: c_int) -> c_int;
        #[cfg(not(target_os = "linux"))]
        fn poll(fds: *mut PollFd, n: u32, ms: c_int) -> c_int;
        fn setsockopt(fd: c_int, level: c_int, name: c_int, v: *const c_int, n: u32) -> c_int;
        fn getentropy(to: *mut [u64; 2], n: usize) -> c_int;
    }

    type Res<T> = Result<T, String>;

    // Szyfrowanie nie dotyka gniazda: `wire.got` to bajty od serwera, a `wire.out` bajty do wysłania.
    #[derive(Default)]
    pub struct Wire {
        pub got: Vec<u8>,
        pub at: usize,
        pub out: Vec<u8>,
    }
    pub trait Tls {
        fn wire(&mut self) -> &mut Wire;
        // true: uzgodnione, false: potrzeba więcej bajtów od serwera.
        fn handshake(&mut self) -> Res<bool>;
        fn write(&mut self, data: &[u8]) -> Res<()>;
        // Dopisuje do `to` wszystko, co da się już odszyfrować. false: serwer skończył rozmowę.
        fn read(&mut self, to: &mut Vec<u8>) -> Res<bool>;
    }

    struct Conn {
        sock: TcpStream,
        tls: Option<Box<dyn Tls>>,
        // Poprzednia odpowiedź jest przeczytana do końca (`done`), więc następna będzie na następne pytanie.
        ready: bool,
        // Pierwsza rozmowa się skończyła.
        settled: bool,
        // Połączenie serwera: gniazdo nigdy nie wstrzymuje wątku, a na dane czeka `pause`.
        serving: bool,
        size: usize,
        // To, co przyszło w czasie `push`, i błąd, o którym powie dopiero `ask` albo `more`.
        early: Vec<u8>,
        broken: Option<String>,
        known: std::collections::HashMap<String, Rc<Vec<u8>>>,
    }

    struct Tcp {
        url: &'static str,
        host: &'static str,
        port: u16,
        login_env: Option<&'static str>,
        ca: Option<&'static str>,
        pool: Rc<Pool>,
    }

    // Połączenia jednego zasobu. Poza serwerem jest najwyżej jedno. W serwerze żądania czekają na odpowiedź równocześnie,
    // więc każde ma na czas rozmowy, od `open` do `done`, własne. Po `done` może je wziąć inne żądanie.
    #[derive(Default)]
    struct Pool {
        lines: RefCell<Vec<Line>>,
        // Żądania, które czekają na wolne połączenie, w kolejności przyjścia.
        queue: RefCell<VecDeque<usize>>,
    }
    struct Line {
        // Żądanie, które używa tego połączenia albo używało go ostatnio.
        owner: usize,
        // Po `done`: może je wziąć inne żądanie.
        free: bool,
        // None: żądanie właśnie się łączy, wysyła albo czeka na odpowiedź.
        conn: Option<Conn>,
    }
    // Żądanie, które miało to połączenie, już się skończyło.
    const NOBODY: usize = usize::MAX - 1;
    thread_local! {
        static POOLS: RefCell<Vec<Rc<Pool>>> = const { RefCell::new(vec![]) };
    }

    impl Pool {
        // Połączenie bieżącego żądania, także po `done`, dopóki nie wzięło go inne.
        fn mine<T>(&self, f: impl FnOnce(&mut Conn) -> T) -> Option<T> {
            let me = crew::me();
            self.lines.borrow_mut().iter_mut().find(|l| l.owner == me)?.conn.as_mut().map(f)
        }
        // Bieżące żądanie bierze połączenie na czas jednego działania, bo w jego trakcie mogą pracować inne. Po błędzie
        // nie wiadomo, co jeszcze przyjdzie, więc połączenie się zamyka. Po `done` rozmowa może trwać dalej bez `open`
        // (postgres robi tak po zalogowaniu), ale tylko, dopóki połączenia nie wzięło inne żądanie.
        fn with<T>(&self, f: impl FnOnce(&mut Conn) -> Res<T>) -> Res<T> {
            let me = crew::me();
            let c = self.lines.borrow_mut().iter_mut().find(|l| l.owner == me).and_then(|l| {
                l.free = false;
                l.conn.take()
            });
            let Some(mut c) = c else { return Err(tr("there is no open connection; first tcp.open()", "nie ma otwartego połączenia; najpierw tcp.open()").into()) };
            let out = f(&mut c);
            if out.is_ok() {
                self.put(me, c);
            } else {
                drop(c);
                self.close(me);
            }
            out
        }
        fn put(&self, me: usize, c: Conn) {
            if let Some(l) = self.lines.borrow_mut().iter_mut().find(|l| l.owner == me) {
                l.conn = Some(c);
            }
        }
        fn close(&self, me: usize) {
            self.lines.borrow_mut().retain(|l| l.owner != me);
            self.call_next();
        }
        // Wolne połączenie, najlepiej to, którego żądanie używało przed chwilą, a potem używane ostatnio.
        fn take(&self, me: usize) -> Option<Conn> {
            let mut all = self.lines.borrow_mut();
            let i = all.iter().position(|l| l.owner == me).or_else(|| all.iter().rposition(|l| l.free))?;
            let mut l = all.remove(i);
            let c = l.conn.take();
            (l.owner, l.free) = (me, false);
            all.push(l);
            c
        }
        // Czy można zacząć następną rozmowę. Żądanie, które samo czeka na inne, się nie liczy: tamto mogłoby czekać
        // właśnie na połączenie i oba stałyby bez końca.
        fn room(&self) -> bool {
            let all = self.lines.borrow();
            all.iter().any(|l| l.free) || all.iter().filter(|l| !crew::stuck(l.owner)).count() < LINES
        }
        fn call_next(&self) {
            if let Some(t) = self.queue.borrow().front().filter(|_| self.room()) {
                crew::stir(*t);
            }
        }
        // Czeka na swoją kolej. Żądanie, któremu nie wolno oddać wątku, zaczyna od razu, także ponad LINES.
        fn turn(&self, me: usize) -> Res<()> {
            if self.queue.borrow().is_empty() && self.room() || !crew::yields() {
                return Ok(());
            }
            self.queue.borrow_mut().push_back(me);
            loop {
                crew::wait_room();
                let late = UNTIL.get().is_some_and(too_late);
                if late || self.queue.borrow().front() == Some(&me) && self.room() {
                    self.queue.borrow_mut().retain(|t| *t != me);
                    if late {
                        self.call_next();
                        return Err(t!("no connection became free: {}", "żadne połączenie się nie zwolniło: {}", overdue()));
                    }
                    return Ok(());
                }
            }
        }
    }

    // Koniec żądania `t`: skończone rozmowy zostawiają połączenia następnym, a przerwanych nikt już nie dokończy.
    pub fn over(t: usize) {
        POOLS.with_borrow(|all| {
            for p in all {
                p.lines.borrow_mut().retain_mut(|l| {
                    let mine = l.owner == t;
                    if mine {
                        (l.owner, l.free) = (NOBODY, true);
                    }
                    !mine || l.conn.as_ref().is_some_and(|c| c.ready)
                });
                p.call_next();
            }
        });
    }
    // Żądanie `t` zaczęło czekać na inne, więc jego połączenia przestały się liczyć.
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    pub fn stuck(t: usize) {
        POOLS.with_borrow(|all| {
            for p in all {
                if p.lines.borrow().iter().any(|l| l.owner == t) {
                    p.call_next();
                }
            }
        });
    }

    pub fn new(sp: &Spec, url: &'static str) -> Result<Box<dyn TcpApi>, Ctl> {
        let Some(u) = tcp_url(url) else { return Err(Ctl::Type(t!("Tcp: {} is not an address with a port", "Tcp: {} nie jest adresem z portem", url))) };
        let pool = Rc::new(Pool::default());
        POOLS.with_borrow_mut(|all| all.push(pool.clone()));
        Ok(Box::new(Tcp { url, host: u.host, port: u.port, login_env: sp.login_env, ca: sp.ca, pool }))
    }

    fn os_error() -> String {
        std::io::Error::last_os_error().to_string()
    }
    fn interrupted() -> bool {
        std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted
    }
    fn would_block() -> bool {
        std::io::Error::last_os_error().kind() == std::io::ErrorKind::WouldBlock
    }

    // Dlaczego czekanie się skończyło: przez limit czasu żądania albo przez WAIT.
    fn overdue() -> String {
        match (UNTIL.get(), limits::request_limit()) {
            (Some(t), Some(l)) if too_late(t) => t!("the request took longer than {} s ({})", "żądanie trwało dłużej niż {} s ({})", l.value, l.from),
            _ => t!("the server did not answer in {} s", "serwer nie odpowiedział w {} s", WAIT),
        }
    }

    // Łączy się i trzyma w tym czasie wątek.
    fn connect(host: &str, port: u16) -> Res<TcpStream> {
        let all = (host, port).to_socket_addrs().map_err(|e| t!("no such server ({})", "nie ma takiego serwera ({})", e))?;
        let mut why = tr("no such server", "nie ma takiego serwera").to_string();
        for a in all {
            match TcpStream::connect_timeout(&a, Duration::from_millis(net_ms(WAIT as c_long * 1000) as u64)) {
                Ok(sock) => return Ok(sock),
                Err(e) => why = t!("no connection ({})", "brak połączenia ({})", e),
            }
        }
        Err(why)
    }
    // W serwerze łączy się osobny wątek systemu, bo na adres z nazwy można czekać tylko, trzymając wątek. Koniec
    // jego pracy widać po zamkniętym gnieździe.
    fn connect_aside(host: &'static str, port: u16) -> Res<TcpStream> {
        if let Some((done, end)) = std::os::unix::net::UnixStream::pair().ok().filter(|_| crew::yields()) {
            let (to, from) = std::sync::mpsc::channel();
            let go = move || {
                let _ = to.send(connect(host, port));
                drop(end);
            };
            if std::thread::Builder::new().stack_size(1 << 20).spawn(go).is_ok() {
                // Czasu każdego połączenia pilnuje `connect`.
                return match crew::wait_fd(done.as_raw_fd(), 1, false) {
                    Some(true) => from.try_recv().unwrap_or_else(|_| Err(tr("no connection", "brak połączenia").into())),
                    _ => Err(overdue()),
                };
            }
        }
        idle(|| connect(host, port))
    }

    impl Conn {
        fn new(sock: TcpStream) -> Conn {
            let _ = sock.set_nodelay(true);
            let _ = sock.set_read_timeout(Some(Duration::from_secs(WAIT)));
            keep_alive(sock.as_raw_fd());
            Conn { sock, tls: None, ready: false, settled: false, serving: false, size: SMALL, early: vec![], broken: None, known: Default::default() }
        }
        // Od teraz używa go serwer. false: połączenie jest zerwane.
        fn serve(&mut self) -> bool {
            self.serving = self.serving || SERVING.get() && self.sock.set_nonblocking(true).is_ok();
            self.serving == SERVING.get()
        }

        // W serwerze czeka na dane (1) albo na miejsce na zapis (2). Inne żądania w tym czasie pracują, chyba że to nie
        // może oddać wątku.
        fn pause(&self, want: c_int) -> Res<()> {
            let fd = self.sock.as_raw_fd();
            let in_time = crew::wait_fd(fd, want, !self.settled).unwrap_or_else(|| {
                let most = if self.settled { c_int::MAX as c_long } else { WAIT as c_long * 1000 };
                let events = (if want & 1 != 0 { POLLIN } else { 0 }) | if want & 2 != 0 { POLLOUT } else { 0 };
                let mut p = PollFd { fd, events, got: 0 };
                // Przerwane przez sygnał: kto czekał, sprawdzi i zacznie od nowa.
                idle(|| unsafe { poll(&mut p, 1, net_ms(most) as c_int) }) != 0
            });
            if in_time { Ok(()) } else { Err(overdue()) }
        }

        // Bezczynne połączenie, na którym nic nie czeka. Serwer mógł je w międzyczasie zamknąć, zwykle z ostatnią
        // wiadomością, a wtedy trzeba połączyć się od nowa.
        fn quiet(&mut self) -> bool {
            let unread = self.tls.as_mut().is_some_and(|t| t.wire().at < t.wire().got.len()) || !self.early.is_empty();
            if unread || self.broken.is_some() {
                return false;
            }
            let mut b = 0u8;
            loop {
                let n = unsafe { recv(self.sock.as_raw_fd(), &mut b, 1, PEEK | DONTWAIT) };
                if n >= 0 {
                    return false;
                }
                if !interrupted() {
                    return would_block();
                }
            }
        }

        // Jeden odczyt. Zwraca liczbę bajtów; 0 tylko bez `wait`, gdy nic nie przyszło.
        fn receive(&mut self, to: &mut Vec<u8>, wait: bool) -> Res<usize> {
            to.reserve(self.size);
            let flags = if wait && !self.serving { 0 } else { DONTWAIT };
            loop {
                // SAFETY: reserve dało co najmniej `size` bajtów za końcem wektora.
                let n = unsafe { recv(self.sock.as_raw_fd(), to.as_mut_ptr().add(to.len()), self.size, flags) };
                if n > 0 {
                    let n = n as usize;
                    unsafe { to.set_len(to.len() + n) };
                    self.size = if n == self.size { (n * 4).min(LARGE) } else if n < self.size / 8 { (self.size / 2).max(SMALL) } else { self.size };
                    return Ok(n);
                }
                if n == 0 {
                    return Err(tr("the server closed the connection", "serwer zamknął połączenie").into());
                }
                if interrupted() {
                    continue;
                }
                if would_block() {
                    match (wait, self.serving) {
                        (false, _) => return Ok(0),
                        (true, false) => return Err(overdue()),
                        (true, true) => self.pause(1)?,
                    }
                    continue;
                }
                return Err(t!("connection lost ({})", "połączenie przerwane ({})", os_error()));
            }
        }

        // Wysyła wszystko. Gdy serwer nie nadąża czytać, bo sam ma już dużo do wysłania, odbiera to w tym czasie:
        // inaczej obie strony czekałyby na siebie bez końca.
        fn push(&mut self, data: &[u8], got: &mut Vec<u8>) -> Res<()> {
            // macOS pomija DONTWAIT przy wysyłaniu, więc gniazdo nie czeka wcale. Małe pytanie zawsze mieści się w buforze.
            let long = data.len() > SMALL && !self.serving;
            if long {
                self.sock.set_nonblocking(true).map_err(|e| t!("connection lost ({})", "połączenie przerwane ({})", e))?;
            }
            let sent = self.push_all(data, got);
            if long {
                self.sock.set_nonblocking(false).map_err(|e| t!("connection lost ({})", "połączenie przerwane ({})", e))?;
            }
            sent
        }

        fn push_all(&mut self, mut data: &[u8], got: &mut Vec<u8>) -> Res<()> {
            let fd = self.sock.as_raw_fd();
            while !data.is_empty() {
                let n = unsafe { send(fd, data.as_ptr(), data.len(), DONTWAIT | NOSIGNAL) };
                if n >= 0 {
                    data = &data[n as usize..];
                } else if would_block() {
                    if self.serving {
                        self.pause(3)?;
                    } else {
                        let mut p = PollFd { fd, events: POLLIN | POLLOUT, got: 0 };
                        if unsafe { poll(&mut p, 1, -1) } < 0 && !interrupted() {
                            return Err(t!("connection lost ({})", "połączenie przerwane ({})", os_error()));
                        }
                    }
                    self.receive(got, false)?;
                } else if !interrupted() {
                    return Err(t!("connection lost ({})", "połączenie przerwane ({})", os_error()));
                }
            }
            Ok(())
        }

        // Wysyła to, co szyfrowanie ma do wysłania.
        fn flush(&mut self, tls: &mut dyn Tls) -> Res<()> {
            let out = std::mem::take(&mut tls.wire().out);
            let mut got = vec![];
            let done = self.push(&out, &mut got);
            tls.wire().got.extend_from_slice(&got);
            done
        }

        // Wysyła i nie czeka na odpowiedź.
        fn send_ahead(&mut self, data: &[u8]) -> Res<()> {
            self.ready = false;
            match self.tls.take() {
                None => {
                    let mut got = std::mem::take(&mut self.early);
                    let sent = self.push(data, &mut got);
                    self.early = got;
                    sent
                }
                Some(mut t) => {
                    t.write(data)?;
                    let sent = self.flush(&mut *t);
                    self.tls = Some(t);
                    sent
                }
            }
        }

        fn ask(&mut self, data: &[u8]) -> Res<Vec<u8>> {
            self.ready = false;
            if let Some(why) = self.broken.take() {
                return Err(why);
            }
            let mut got = std::mem::take(&mut self.early);
            match self.tls.take() {
                None => {
                    self.push(data, &mut got)?;
                    if got.is_empty() {
                        self.receive(&mut got, true)?;
                    }
                }
                Some(mut t) => {
                    if !data.is_empty() {
                        t.write(data)?;
                    }
                    loop {
                        self.flush(&mut *t)?;
                        let open = t.read(&mut got)?;
                        if !got.is_empty() {
                            break;
                        }
                        if !open {
                            return Err(tr("the server closed the connection", "serwer zamknął połączenie").into());
                        }
                        self.receive(&mut t.wire().got, true)?;
                    }
                    self.tls = Some(t);
                }
            }
            Ok(got)
        }

        fn start_tls(&mut self, host: &str, ca: Option<&str>) -> Res<()> {
            self.ready = false;
            let pem = match ca {
                Some(path) => Some(certificates(path)?),
                None => None,
            };
            let mut t = tls(host, pem)?;
            loop {
                let done = t.handshake();
                // Także po błędzie: serwer dowiaduje się, dlaczego połączenia nie będzie.
                let sent = self.flush(&mut *t);
                if done? {
                    sent?;
                    break;
                }
                sent?;
                self.receive(&mut t.wire().got, true)?;
            }
            self.tls = Some(t);
            Ok(())
        }
    }

    // Sprawdza milczące połączenie po 30 s, a potem co 10 s. Po trzech próbach bez odpowiedzi uznaje je za zerwane.
    fn keep_alive(fd: c_int) {
        let (level, on) = if LINUX { (1, 9) } else { (0xffff, 8) };
        let times = if LINUX { [(4, 30), (5, 10), (6, 3)] } else { [(0x10, 30), (0x101, 10), (0x102, 3)] };
        let set = |level: c_int, name: c_int, v: c_int| unsafe { setsockopt(fd, level, name, &v, 4) };
        set(level, on, 1);
        for (name, v) in times {
            set(6, name, v);
        }
    }

    // Certyfikaty z pliku PEM, każdy jako DER.
    fn certificates(path: &str) -> Res<Vec<Vec<u8>>> {
        let text = std::fs::read_to_string(path).map_err(|e| t!("cannot read ca = {:?} ({})", "nie da się przeczytać ca = {:?} ({})", path, e))?;
        let mut out = vec![];
        for part in text.split("-----BEGIN CERTIFICATE-----").skip(1) {
            let body = part.split("-----END CERTIFICATE-----").next().unwrap_or("");
            out.push(unbase64(body).ok_or_else(|| t!("{} has a broken certificate", "{} ma zepsuty certyfikat", path))?);
        }
        if out.is_empty() { Err(t!("{} has no certificate", "w {} nie ma certyfikatu", path)) } else { Ok(out) }
    }
    fn tls(host: &str, ca: Option<Vec<Vec<u8>>>) -> Res<Box<dyn Tls>> {
        #[cfg(all(target_os = "macos", not(sowa_openssl)))]
        return mac_tls::new(host, ca);
        #[cfg(any(not(target_os = "macos"), sowa_openssl))]
        return openssl::new(host, ca);
    }

    // Ten komputer: dane nie wychodzą do sieci, więc nie trzeba ich szyfrować.
    fn local(host: &str) -> bool {
        host == "localhost" || host.parse::<std::net::IpAddr>().is_ok_and(|a| a.is_loopback())
    }

    impl Tcp {
        fn needs_tls(&self) -> bool {
            self.ca.is_some() || !local(self.host)
        }

        fn login(&self) -> Res<String> {
            match self.pool.mine(|c| c.tls.is_some()) {
                None => return Err(tr("first tcp.open(), then tcp.login()", "najpierw tcp.open(), potem tcp.login()").into()),
                Some(false) if self.needs_tls() => return Err(tr("the password can go out only over an encrypted connection", "hasło może wyjść tylko szyfrowanym połączeniem").into()),
                _ => {}
            }
            let Some(name) = self.login_env else { return Ok(String::new()) };
            match std::env::var(name) {
                Ok(v) if v.contains(':') => Ok(v),
                Ok(_) => Err(t!("variable {} must look like user:password", "zmienna {} musi mieć postać użytkownik:hasło", name)),
                Err(_) => Err(t!("variable {} with the login is missing (user:password)", "brak zmiennej {} z loginem (użytkownik:hasło)", name)),
            }
        }

        fn open(&self) -> Res<bool> {
            let me = crew::me();
            // Rozmowa przerwana w połowie: serwer może jeszcze na nią odpowiadać.
            self.pool.lines.borrow_mut().retain(|l| l.owner != me || l.conn.as_ref().is_some_and(|c| c.ready));
            let has = self.pool.lines.borrow().iter().any(|l| l.owner == me && !l.free);
            if SERVING.get() && !has {
                self.pool.turn(me)?;
            }
            while let Some(mut c) = self.pool.take(me) {
                if c.quiet() && c.serve() {
                    self.pool.put(me, c);
                    self.pool.call_next();
                    return Ok(false);
                }
                // Stare połączenie zamyka się przed otwarciem nowego: serwer może mieć limit połączeń.
                self.pool.lines.borrow_mut().retain(|l| l.owner != me);
            }
            self.pool.lines.borrow_mut().push(Line { owner: me, free: false, conn: None });
            self.pool.call_next();
            let sock = if SERVING.get() { connect_aside(self.host, self.port) } else { connect(self.host, self.port) };
            let conn = sock.map(Conn::new).and_then(|mut c| if c.serve() { Ok(c) } else { Err(tr("connection lost", "połączenie przerwane").into()) });
            match conn {
                Ok(c) => self.pool.put(me, c),
                Err(why) => {
                    self.pool.close(me);
                    return Err(why);
                }
            }
            Ok(true)
        }
    }

    impl TcpApi for Tcp {
        fn call(&self, name: &str, a: V, b: V) -> R {
            let bytes = |v: Vec<u8>| V::Bytes(Rc::new(v));
            let out = match name {
                "url" => return Ok(s(self.url)),
                "needs_tls" => return Ok(V::Bool(self.needs_tls())),
                "nonce" => {
                    let mut b = vec![0; TCP_NONCE];
                    // SAFETY: getentropy zapisuje podaną liczbę bajtów.
                    return if unsafe { getentropy(b.as_mut_ptr().cast(), TCP_NONCE) } == 0 { Ok(bytes(b)) } else { terr(tr("the system gave no random bytes", "system nie dał losowych bajtów")) };
                }
                "login" => self.login().map(|t| s(&t)),
                "open" => {
                    out_flush();
                    self.open().map(V::Bool)
                }
                "ask" => {
                    let data = bytes_of(&a, "tcp.ask")?;
                    // To, co program wypisał, ma być widać, zanim zacznie czekać.
                    out_flush();
                    self.pool.with(|c| c.ask(&data)).map(bytes)
                }
                "push" => {
                    let data = bytes_of(&a, "tcp.push")?;
                    // O błędzie, także o braku połączenia, powie dopiero `ask` albo `more`.
                    let _ = self.pool.with(|c| {
                        if c.broken.is_none() {
                            c.broken = c.send_ahead(&data).err();
                        }
                        Ok(())
                    });
                    return Ok(V::Unit);
                }
                "more" => self.pool.with(|c| c.ask(&[])).map(bytes),
                "start_tls" => self.pool.with(|c| c.start_tls(self.host, self.ca)).map(|_| vsing("TlsStarted")),
                "recall" => {
                    let key = st(&a, "tcp.recall")?;
                    let known = self.pool.mine(|c| c.known.get(&*key).cloned()).flatten();
                    return Ok(V::Bytes(known.unwrap_or_default()));
                }
                "remember" => {
                    let (key, value) = (st(&a, "tcp.remember")?, bytes_of(&b, "tcp.remember")?);
                    self.pool.mine(|c| c.known.insert(key.to_string(), value));
                    return Ok(V::Unit);
                }
                "done" => {
                    self.pool.mine(|c| {
                        c.ready = true;
                        if !std::mem::replace(&mut c.settled, true) {
                            let _ = c.sock.set_read_timeout(None);
                        }
                    });
                    self.pool.lines.borrow_mut().iter_mut().filter(|l| l.owner == crew::me()).for_each(|l| l.free = true);
                    self.pool.call_next();
                    return Ok(V::Unit);
                }
                _ => {
                    self.pool.close(crew::me());
                    return Ok(V::Unit);
                }
            };
            match out {
                Ok(v) => Ok(v),
                Err(why) => tcp_fail(self.url, &why),
            }
        }
    }

    // Funkcje z biblioteki systemowej, wczytanej dopiero przy pierwszym szyfrowanym połączeniu.
    macro_rules! library {
        ($name:ident { $($f:ident: $sym:ident($($a:ty),*) $(-> $r:ty)?;)* }) => {
            struct $name { $($f: unsafe extern "C" fn($($a),*) $(-> $r)?,)* }
            impl $name {
                fn load(files: &[&CStr]) -> Option<$name> {
                    unsafe {
                        let h = files.iter().map(|f| dlopen(f.as_ptr(), 2)).find(|h| !h.is_null())?;
                        Some($name { $($f: {
                            let p = dlsym(h, concat!(stringify!($sym), "\0").as_ptr() as *const c_char);
                            if p.is_null() {
                                return None;
                            }
                            std::mem::transmute::<*mut u8, unsafe extern "C" fn($($a),*) $(-> $r)?>(p)
                        },)* })
                    }
                }
            }
        };
    }

    type Ptr = *mut u8;

    // TLS na macOS: Secure Transport z systemu, TLS 1.2. Certyfikat i nazwę serwera sprawdza system.
    #[cfg(all(target_os = "macos", not(sowa_openssl)))]
    mod mac_tls {
        use super::*;

        library!(Security {
            create: SSLCreateContext(Ptr, c_int, c_int) -> Ptr;
            set_io: SSLSetIOFuncs(Ptr, Io, IoOut) -> c_int;
            set_conn: SSLSetConnection(Ptr, *mut Wire) -> c_int;
            set_name: SSLSetPeerDomainName(Ptr, *const u8, usize) -> c_int;
            set_min: SSLSetProtocolVersionMin(Ptr, c_int) -> c_int;
            set_option: SSLSetSessionOption(Ptr, c_int, u8) -> c_int;
            shake: SSLHandshake(Ptr) -> c_int;
            write: SSLWrite(Ptr, *const u8, usize, *mut usize) -> c_int;
            read: SSLRead(Ptr, *mut u8, usize, *mut usize) -> c_int;
            peer: SSLCopyPeerTrust(Ptr, *mut Ptr) -> c_int;
            policy: SecPolicyCreateSSL(u8, Ptr) -> Ptr;
            set_policy: SecTrustSetPolicies(Ptr, Ptr) -> c_int;
            set_anchors: SecTrustSetAnchorCertificates(Ptr, Ptr) -> c_int;
            only_anchors: SecTrustSetAnchorCertificatesOnly(Ptr, u8) -> c_int;
            evaluate: SecTrustEvaluateWithError(Ptr, *mut Ptr) -> bool;
            certificate: SecCertificateCreateWithData(Ptr, Ptr) -> Ptr;
            message: SecCopyErrorMessageString(c_int, Ptr) -> Ptr;
        });
        library!(Core {
            data: CFDataCreate(Ptr, *const u8, isize) -> Ptr;
            string: CFStringCreateWithBytes(Ptr, *const u8, isize, u32, u8) -> Ptr;
            array: CFArrayCreate(Ptr, *const Ptr, isize, Ptr) -> Ptr;
            describe: CFErrorCopyDescription(Ptr) -> Ptr;
            text: CFStringGetCString(Ptr, *mut u8, isize, u32) -> u8;
            release: CFRelease(Ptr);
        });
        type Io = unsafe extern "C" fn(*mut Wire, *mut u8, *mut usize) -> c_int;
        type IoOut = unsafe extern "C" fn(*mut Wire, *const u8, *mut usize) -> c_int;

        const UTF8: u32 = 0x0800_0100;
        const AGAIN: c_int = -9803;
        const CLOSED: [c_int; 2] = [-9805, -9816];
        const SERVER_ASKS: c_int = -9841;
        const TLS12: c_int = 8;

        unsafe extern "C" fn take(w: *mut Wire, to: *mut u8, n: *mut usize) -> c_int {
            let w = &mut *w;
            let have = (w.got.len() - w.at).min(*n);
            std::ptr::copy_nonoverlapping(w.got.as_ptr().add(w.at), to, have);
            w.at += have;
            if w.at == w.got.len() {
                w.got.clear();
                w.at = 0;
            }
            let all = have == *n;
            *n = have;
            if all { 0 } else { AGAIN }
        }
        unsafe extern "C" fn give(w: *mut Wire, from: *const u8, n: *mut usize) -> c_int {
            (*w).out.extend_from_slice(std::slice::from_raw_parts(from, *n));
            0
        }

        // Obiekt systemu, zwalniany razem ze zmienną.
        struct Own(Ptr);
        impl Drop for Own {
            fn drop(&mut self) {
                if let (false, Some((_, c))) = (self.0.is_null(), libs()) {
                    unsafe { (c.release)(self.0) }
                }
            }
        }

        fn libs() -> Option<&'static (Security, Core)> {
            static LIBS: std::sync::OnceLock<Option<(Security, Core)>> = std::sync::OnceLock::new();
            LIBS.get_or_init(|| {
                let s = Security::load(&[c"/System/Library/Frameworks/Security.framework/Security"])?;
                Some((s, Core::load(&[c"/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation"])?))
            })
            .as_ref()
        }

        struct Mac {
            s: &'static Security,
            c: &'static Core,
            ctx: Own,
            // Pod stałym adresem: zna go system.
            wire: Box<Wire>,
            host: String,
            ca: Option<Vec<Vec<u8>>>,
        }

        pub fn new(host: &str, ca: Option<Vec<Vec<u8>>>) -> Res<Box<dyn Tls>> {
            let Some((s, c)) = libs() else { return Err(tr("the system has no Secure Transport", "system nie ma Secure Transport").into()) };
            let mut wire = Box::new(Wire::default());
            let ctx = Own(unsafe { (s.create)(std::ptr::null_mut(), 1, 0) });
            if ctx.0.is_null() {
                return Err(tr("encryption did not start", "szyfrowanie nie wystartowało").into());
            }
            let m = Mac { s, c, ctx, wire, host: host.to_string(), ca };
            let p = m.ctx.0;
            // Opcja 0 (BreakOnServerAuth): uzgadnianie staje po certyfikacie serwera, a sprawdza go `trusted`.
            let set = unsafe {
                [
                    (s.set_io)(p, take, give),
                    (s.set_conn)(p, &*m.wire as *const Wire as *mut Wire),
                    (s.set_name)(p, host.as_ptr(), host.len()),
                    (s.set_min)(p, TLS12),
                    (s.set_option)(p, 0, 1),
                ]
            };
            match set.into_iter().find(|e| *e != 0) {
                Some(e) => Err(m.why(e)),
                None => Ok(Box::new(m)),
            }
        }

        impl Mac {
            fn text(&self, t: Own) -> String {
                let mut b = [0u8; 512];
                if t.0.is_null() || unsafe { (self.c.text)(t.0, b.as_mut_ptr(), b.len() as isize, UTF8) } == 0 {
                    return String::new();
                }
                CStr::from_bytes_until_nul(&b).map(|c| c.to_string_lossy().into_owned()).unwrap_or_default()
            }
            fn why(&self, e: c_int) -> String {
                let t = self.text(Own(unsafe { (self.s.message)(e, std::ptr::null_mut()) }));
                t!("encryption failed ({} {})", "szyfrowanie nieudane ({} {})", t, e)
            }

            // Certyfikat serwera musi być na tę nazwę i od kogoś, komu ufa system albo plik `ca`.
            fn trusted(&self) -> Res<()> {
                let null = std::ptr::null_mut();
                let bad = |e: c_int| if e == 0 { Ok(()) } else { Err(self.why(e)) };
                unsafe {
                    let mut trust = Own(null);
                    bad((self.s.peer)(self.ctx.0, &mut trust.0))?;
                    if trust.0.is_null() {
                        return Err(tr("the server showed no certificate", "serwer nie pokazał certyfikatu").into());
                    }
                    let name = Own((self.c.string)(null, self.host.as_ptr(), self.host.len() as isize, UTF8, 0));
                    let policy = Own((self.s.policy)(1, name.0));
                    if name.0.is_null() || policy.0.is_null() {
                        return Err(tr("cannot check the certificate", "nie da się sprawdzić certyfikatu").into());
                    }
                    bad((self.s.set_policy)(trust.0, policy.0))?;
                    if let Some(ca) = &self.ca {
                        let mut own = vec![];
                        for der in ca {
                            let data = Own((self.c.data)(null, der.as_ptr(), der.len() as isize));
                            let cert = Own((self.s.certificate)(null, data.0));
                            if cert.0.is_null() {
                                return Err(tr("the ca file has a broken certificate", "plik ca ma zepsuty certyfikat").into());
                            }
                            own.push(cert);
                        }
                        // Tablica bez własnych referencji: `own` żyje dłużej niż sprawdzenie.
                        let ptrs: Vec<Ptr> = own.iter().map(|c| c.0).collect();
                        let list = Own((self.c.array)(null, ptrs.as_ptr(), ptrs.len() as isize, null));
                        bad((self.s.set_anchors)(trust.0, list.0))?;
                        bad((self.s.only_anchors)(trust.0, 1))?;
                        return self.evaluate(&trust);
                    }
                    self.evaluate(&trust)
                }
            }
            fn evaluate(&self, trust: &Own) -> Res<()> {
                let mut e = Own(std::ptr::null_mut());
                if unsafe { (self.s.evaluate)(trust.0, &mut e.0) } {
                    return Ok(());
                }
                let t = if e.0.is_null() { String::new() } else { self.text(Own(unsafe { (self.c.describe)(e.0) })) };
                Err(t!("the server certificate was rejected: {}", "certyfikat serwera odrzucony: {}", t))
            }
        }

        impl Tls for Mac {
            fn wire(&mut self) -> &mut Wire {
                &mut self.wire
            }
            fn handshake(&mut self) -> Res<bool> {
                loop {
                    match unsafe { (self.s.shake)(self.ctx.0) } {
                        0 => return Ok(true),
                        AGAIN => return Ok(false),
                        SERVER_ASKS => self.trusted()?,
                        e => return Err(self.why(e)),
                    }
                }
            }
            fn write(&mut self, mut data: &[u8]) -> Res<()> {
                while !data.is_empty() {
                    let mut n = 0;
                    match unsafe { (self.s.write)(self.ctx.0, data.as_ptr(), data.len(), &mut n) } {
                        0 if n > 0 => data = &data[n..],
                        e => return Err(self.why(e)),
                    }
                }
                Ok(())
            }
            fn read(&mut self, to: &mut Vec<u8>) -> Res<bool> {
                loop {
                    let more = (self.wire.got.len() - self.wire.at).max(SMALL);
                    to.reserve(more);
                    let mut n = 0;
                    let e = unsafe { (self.s.read)(self.ctx.0, to.as_mut_ptr().add(to.len()), more, &mut n) };
                    unsafe { to.set_len(to.len() + n) };
                    match e {
                        0 if n > 0 => {}
                        0 | AGAIN => return Ok(true),
                        e if CLOSED.contains(&e) => return Ok(false),
                        e => return Err(self.why(e)),
                    }
                }
            }
        }
    }

    // TLS na Linuksie: OpenSSL z systemu, od wersji 1.1. Certyfikat i nazwę serwera sprawdza OpenSSL.
    // `--cfg sowa_openssl` włącza go też na macOS, żeby dało się go tam przetestować.
    #[cfg(any(not(target_os = "macos"), sowa_openssl))]
    mod openssl {
        use super::*;

        library!(Ssl {
            method: TLS_client_method() -> Ptr;
            ctx_new: SSL_CTX_new(Ptr) -> Ptr;
            ctx_free: SSL_CTX_free(Ptr);
            ctx_ctrl: SSL_CTX_ctrl(Ptr, c_int, c_long, Ptr) -> c_long;
            ctx_paths: SSL_CTX_set_default_verify_paths(Ptr) -> c_int;
            ctx_store: SSL_CTX_get_cert_store(Ptr) -> Ptr;
            ctx_verify: SSL_CTX_set_verify(Ptr, c_int, Ptr);
            new: SSL_new(Ptr) -> Ptr;
            free: SSL_free(Ptr);
            ctrl: SSL_ctrl(Ptr, c_int, c_long, *const c_char) -> c_long;
            set_host: SSL_set1_host(Ptr, *const c_char) -> c_int;
            params: SSL_get0_param(Ptr) -> Ptr;
            set_bio: SSL_set_bio(Ptr, Ptr, Ptr);
            connect: SSL_connect(Ptr) -> c_int;
            read: SSL_read(Ptr, *mut u8, c_int) -> c_int;
            write: SSL_write(Ptr, *const u8, c_int) -> c_int;
            error: SSL_get_error(Ptr, c_int) -> c_int;
            verified: SSL_get_verify_result(Ptr) -> c_long;
            verify_text: X509_verify_cert_error_string(c_long) -> *const c_char;
            set_ip: X509_VERIFY_PARAM_set1_ip_asc(Ptr, *const c_char) -> c_int;
            add_cert: X509_STORE_add_cert(Ptr, Ptr) -> c_int;
            cert: d2i_X509(Ptr, *mut *const u8, c_long) -> Ptr;
            cert_free: X509_free(Ptr);
            mem: BIO_s_mem() -> Ptr;
            bio: BIO_new(Ptr) -> Ptr;
            bio_read: BIO_read(Ptr, *mut u8, c_int) -> c_int;
            bio_write: BIO_write(Ptr, *const u8, c_int) -> c_int;
            bio_ctrl: BIO_ctrl(Ptr, c_int, c_long, Ptr) -> c_long;
            last: ERR_get_error() -> std::ffi::c_ulong;
            last_text: ERR_error_string_n(std::ffi::c_ulong, *mut u8, usize);
        });

        const WANT_READ: c_int = 2;
        const ZERO_RETURN: c_int = 6;
        const MIN_VERSION: c_int = 123;
        const TLS12: c_long = 0x303;
        const SERVER_NAME: c_int = 55;
        const PENDING: c_int = 10;
        const PIECE: usize = 1 << 30;

        #[cfg(not(target_os = "macos"))]
        const FILES: [&CStr; 4] = [c"libssl.so.3", c"libssl.so.4", c"libssl.so.1.1", c"libssl.so"];
        #[cfg(target_os = "macos")]
        const FILES: [&CStr; 1] = [c"/opt/homebrew/opt/openssl@3/lib/libssl.3.dylib"];

        fn lib() -> Option<&'static Ssl> {
            static LIB: std::sync::OnceLock<Option<Ssl>> = std::sync::OnceLock::new();
            LIB.get_or_init(|| Ssl::load(&FILES)).as_ref()
        }

        struct Open {
            l: &'static Ssl,
            ssl: Ptr,
            // Bajty od serwera i do serwera; należą do `ssl`.
            inp: Ptr,
            out: Ptr,
            wire: Wire,
        }
        impl Drop for Open {
            fn drop(&mut self) {
                unsafe { (self.l.free)(self.ssl) }
            }
        }

        pub fn new(host: &str, ca: Option<Vec<Vec<u8>>>) -> Res<Box<dyn Tls>> {
            let Some(l) = lib() else { return Err(tr("the OpenSSL library was not found (libssl.so.3 or libssl.so.1.1)", "nie znaleziono biblioteki OpenSSL (libssl.so.3 albo libssl.so.1.1)").into()) };
            let null = std::ptr::null_mut();
            let Ok(name) = CString::new(host) else { return Err(tr("zero byte in the address", "bajt zerowy w adresie").into()) };
            unsafe {
                let ctx = (l.ctx_new)((l.method)());
                if ctx.is_null() {
                    return Err(why(l));
                }
                let mut ok = (l.ctx_ctrl)(ctx, MIN_VERSION, TLS12, null) == 1;
                match &ca {
                    None => ok &= (l.ctx_paths)(ctx) == 1,
                    Some(ca) => {
                        for der in ca {
                            let mut at = der.as_ptr();
                            let x = (l.cert)(null, &mut at, der.len() as c_long);
                            ok &= !x.is_null() && (l.add_cert)((l.ctx_store)(ctx), x) == 1;
                            if !x.is_null() {
                                (l.cert_free)(x);
                            }
                        }
                    }
                }
                (l.ctx_verify)(ctx, 1, null);
                let ssl = (l.new)(ctx);
                (l.ctx_free)(ctx);
                if ssl.is_null() {
                    return Err(why(l));
                }
                let (inp, out) = ((l.bio)((l.mem)()), (l.bio)((l.mem)()));
                (l.set_bio)(ssl, inp, out);
                let o = Open { l, ssl, inp, out, wire: Wire::default() };
                if host.parse::<std::net::IpAddr>().is_ok() {
                    ok &= (l.set_ip)((l.params)(ssl), name.as_ptr()) == 1;
                } else {
                    ok &= (l.set_host)(ssl, name.as_ptr()) == 1;
                    ok &= (l.ctrl)(ssl, SERVER_NAME, 0, name.as_ptr()) == 1;
                }
                // Bez tego nie byłoby pewne, z kim program rozmawia, więc każdy błąd kończy próbę.
                if ok { Ok(Box::new(o)) } else { Err(why(l)) }
            }
        }

        fn why(l: &Ssl) -> String {
            let mut b = [0u8; 256];
            let mut text = String::new();
            unsafe {
                let e = (l.last)();
                while (l.last)() != 0 {}
                if e != 0 {
                    (l.last_text)(e, b.as_mut_ptr(), b.len());
                    text = CStr::from_bytes_until_nul(&b).map(|c| c.to_string_lossy().into_owned()).unwrap_or_default();
                }
            }
            t!("encryption failed ({})", "szyfrowanie nieudane ({})", text)
        }

        impl Open {
            // Przenosi bajty od serwera do OpenSSL.
            fn feed(&mut self) -> Res<()> {
                while self.wire.at < self.wire.got.len() {
                    let part = &self.wire.got[self.wire.at..];
                    let n = unsafe { (self.l.bio_write)(self.inp, part.as_ptr(), part.len().min(PIECE) as c_int) };
                    if n <= 0 {
                        return Err(why(self.l));
                    }
                    self.wire.at += n as usize;
                }
                self.wire.got.clear();
                self.wire.at = 0;
                Ok(())
            }
            // Zabiera z OpenSSL bajty do wysłania.
            fn drain(&mut self) {
                unsafe {
                    let n = (self.l.bio_ctrl)(self.out, PENDING, 0, std::ptr::null_mut()).max(0) as usize;
                    let at = self.wire.out.len();
                    self.wire.out.resize(at + n, 0);
                    let got = if n == 0 { 0 } else { (self.l.bio_read)(self.out, self.wire.out.as_mut_ptr().add(at), n as c_int).max(0) };
                    self.wire.out.truncate(at + got as usize);
                }
            }
        }

        impl Tls for Open {
            fn wire(&mut self) -> &mut Wire {
                &mut self.wire
            }
            fn handshake(&mut self) -> Res<bool> {
                self.feed()?;
                let n = unsafe { (self.l.connect)(self.ssl) };
                self.drain();
                if n == 1 {
                    return Ok(true);
                }
                if unsafe { (self.l.error)(self.ssl, n) } == WANT_READ {
                    return Ok(false);
                }
                let v = unsafe { (self.l.verified)(self.ssl) };
                if v != 0 {
                    let t = unsafe { CStr::from_ptr((self.l.verify_text)(v)) }.to_string_lossy();
                    return Err(t!("the server certificate was rejected: {}", "certyfikat serwera odrzucony: {}", t));
                }
                Err(why(self.l))
            }
            fn write(&mut self, data: &[u8]) -> Res<()> {
                for part in data.chunks(PIECE / 2) {
                    let n = unsafe { (self.l.write)(self.ssl, part.as_ptr(), part.len() as c_int) };
                    if n != part.len() as c_int {
                        return Err(why(self.l));
                    }
                    self.drain();
                }
                Ok(())
            }
            fn read(&mut self, to: &mut Vec<u8>) -> Res<bool> {
                self.feed()?;
                loop {
                    to.reserve(SMALL);
                    let n = unsafe { (self.l.read)(self.ssl, to.as_mut_ptr().add(to.len()), SMALL as c_int) };
                    if n > 0 {
                        unsafe { to.set_len(to.len() + n as usize) };
                        continue;
                    }
                    self.drain();
                    return match unsafe { (self.l.error)(self.ssl, n) } {
                        WANT_READ => Ok(true),
                        ZERO_RETURN => Ok(false),
                        _ => Err(why(self.l)),
                    };
                }
            }
        }
    }
}

// ---------- threads.map z Http ----------
//
// Zapytania z jednego threads.map trwają naraz, ale program pracuje dalej w jednym wątku systemu. Każde
// zadanie ma swój stos. Gdy czeka na odpowiedź serwera, oddaje wątek zadaniu, które odpowiedź już ma, a na
// wszystkie odpowiedzi czeka libcurl (curl_multi). Zadania nie zmieniają się więc w połowie obliczeń i nie
// potrzebują blokad, a reszta runtime nie musi o nich wiedzieć.

thread_local! {
    // Jak zadanie czeka na odpowiedź. None: zapytanie wysyła zwykły kod i wątek czeka na nie sam.
    static HTTP_WAIT: Cell<Option<unsafe fn(*mut u8) -> c_int>> = const { Cell::new(None) };
    // Kto pilnuje głębokości rekurencji po adresie stosu, zmienia tu jego koniec i oddaje poprzedni.
    pub static LOW: Cell<Option<fn(usize) -> usize>> = const { Cell::new(None) };
}

// f(i) dla i < n, wyniki w kolejności listy. Zadania zaczynają się po kolei. Po błędzie nowe już się nie
// zaczynają, a błędem całości jest ten o najniższym numerze, czyli ten sam co przy liczeniu po kolei.
pub fn threads_http<B>(n: usize, f: impl Fn(usize) -> Result<B, Ctl>) -> Result<Rc<Vec<B>>, Ctl> {
    let out: Vec<Cell<Option<Result<B, Ctl>>>> = (0..n).map(|_| Cell::new(None)).collect();
    let one = |i: usize| {
        let x = f(i);
        let ok = x.is_ok();
        out[i].set(Some(x));
        ok
    };
    if !tasks::run(n, &one) {
        for i in 0..n {
            if !one(i) {
                break;
            }
        }
    }
    Ok(Rc::new(out.into_iter().map_while(|x| x.into_inner()).collect::<Result<Vec<B>, Ctl>>()?))
}

#[cfg(not(all(unix, any(target_arch = "aarch64", target_arch = "x86_64"))))]
mod tasks {
    pub fn run(_: usize, _: &dyn Fn(usize) -> bool) -> bool {
        false
    }
}
#[cfg(all(unix, any(target_arch = "aarch64", target_arch = "x86_64")))]
mod tasks {
    use super::*;

    // Więcej zapytań naraz serwery często odrzucają.
    const MOST: usize = 16;
    // Pamięć stosu zajmuje dopiero to, czego zadanie dotknie. Pod każdym stosem leży strona, której nie wolno dotknąć.
    const STACK: usize = 256 << 20;
    pub const GAP: usize = 64 << 10;

    // Zapisuje rejestry na stosie, a jego adres pod `save`, i przechodzi na stos `to`, zapisany tak samo.
    #[cfg(target_arch = "aarch64")]
    #[unsafe(naked)]
    pub unsafe extern "C" fn switch(save: *mut usize, to: usize) {
        core::arch::naked_asm!(
            "sub sp, sp, #160",
            "stp x19, x20, [sp]",
            "stp x21, x22, [sp, #16]",
            "stp x23, x24, [sp, #32]",
            "stp x25, x26, [sp, #48]",
            "stp x27, x28, [sp, #64]",
            "stp x29, x30, [sp, #80]",
            "stp d8, d9, [sp, #96]",
            "stp d10, d11, [sp, #112]",
            "stp d12, d13, [sp, #128]",
            "stp d14, d15, [sp, #144]",
            "mov x9, sp",
            "str x9, [x0]",
            "mov sp, x1",
            "ldp x19, x20, [sp]",
            "ldp x21, x22, [sp, #16]",
            "ldp x23, x24, [sp, #32]",
            "ldp x25, x26, [sp, #48]",
            "ldp x27, x28, [sp, #64]",
            "ldp x29, x30, [sp, #80]",
            "ldp d8, d9, [sp, #96]",
            "ldp d10, d11, [sp, #112]",
            "ldp d12, d13, [sp, #128]",
            "ldp d14, d15, [sp, #144]",
            "add sp, sp, #160",
            "ret",
        )
    }
    // Rejestry, które `switch` zdejmie ze stosu, i miejsce, w którym leży adres powrotu.
    #[cfg(target_arch = "aarch64")]
    pub const FRAME: (usize, usize) = (20, 11);
    #[cfg(target_arch = "x86_64")]
    #[unsafe(naked)]
    pub unsafe extern "C" fn switch(save: *mut usize, to: usize) {
        core::arch::naked_asm!(
            "push rbp",
            "push rbx",
            "push r12",
            "push r13",
            "push r14",
            "push r15",
            "mov [rdi], rsp",
            "mov rsp, rsi",
            "pop r15",
            "pop r14",
            "pop r13",
            "pop r12",
            "pop rbx",
            "pop rbp",
            "ret",
        )
    }
    // Za adresem powrotu jest jeszcze jedno słowo: funkcja zaczyna się ze stosem przesuniętym o 8 bajtów.
    #[cfg(target_arch = "x86_64")]
    pub const FRAME: (usize, usize) = (8, 6);

    unsafe extern "C" {
        pub fn mmap(x: *mut u8, n: usize, prot: c_int, flags: c_int, file: c_int, at: i64) -> *mut u8;
        pub fn munmap(x: *mut u8, n: usize) -> c_int;
        pub fn mprotect(x: *mut u8, n: usize, prot: c_int) -> c_int;
    }

    pub struct Multi {
        pub init: unsafe extern "C" fn() -> *mut u8,
        pub add: unsafe extern "C" fn(*mut u8, *mut u8) -> c_int,
        pub remove: unsafe extern "C" fn(*mut u8, *mut u8) -> c_int,
        pub perform: unsafe extern "C" fn(*mut u8, *mut c_int) -> c_int,
        pub poll: unsafe extern "C" fn(*mut u8, *mut u8, u32, c_int, *mut c_int) -> c_int,
        pub read: unsafe extern "C" fn(*mut u8, *mut c_int) -> *const Msg,
        pub cleanup: unsafe extern "C" fn(*mut u8) -> c_int,
        #[cfg(not(sowa_mini))]
        pub setopt: CurlSetopt,
        #[cfg(not(sowa_mini))]
        pub action: unsafe extern "C" fn(*mut u8, c_int, c_int, *mut c_int) -> c_int,
    }
    // CURLMsg z curl/multi.h; `result` leży w unii ze wskaźnikiem.
    #[repr(C)]
    pub struct Msg {
        pub what: c_int,
        pub easy: *mut u8,
        pub result: c_int,
    }
    // Biblioteka jest już wczytana, bo szuka jej curl(). curl_multi_poll ma libcurl od wersji 7.66 z 2019 roku.
    pub fn multi() -> Option<Multi> {
        let lib = curl().ok()?;
        let sym = |n: &CStr| unsafe {
            let p = dlsym(lib.handle as *mut u8, n.as_ptr());
            (!p.is_null()).then_some(p)
        };
        // SAFETY: typy są takie jak w curl/multi.h.
        unsafe {
            Some(Multi {
                init: std::mem::transmute(sym(c"curl_multi_init")?),
                add: std::mem::transmute(sym(c"curl_multi_add_handle")?),
                remove: std::mem::transmute(sym(c"curl_multi_remove_handle")?),
                perform: std::mem::transmute(sym(c"curl_multi_perform")?),
                poll: std::mem::transmute(sym(c"curl_multi_poll")?),
                read: std::mem::transmute(sym(c"curl_multi_info_read")?),
                cleanup: std::mem::transmute(sym(c"curl_multi_cleanup")?),
                #[cfg(not(sowa_mini))]
                setopt: std::mem::transmute(sym(c"curl_multi_setopt")?),
                #[cfg(not(sowa_mini))]
                action: std::mem::transmute(sym(c"curl_multi_socket_action")?),
            })
        }
    }

    pub struct Hub<'a> {
        f: &'a dyn Fn(usize) -> bool,
        // Ile jest elementów i który zacznie następne wolne zadanie. Po błędzie next == n.
        n: usize,
        next: Cell<usize>,
        // Stos planisty, gdy pracuje zadanie, i numer tego zadania.
        home: Cell<usize>,
        now: Cell<usize>,
        tasks: Vec<Task>,
        #[cfg(not(sowa_mini))]
        panic: Cell<Option<Box<dyn std::any::Any + Send>>>,
    }
    struct Task {
        #[cfg(not(sowa_mini))]
        low: usize,
        stack: Cell<usize>,
        // Zapytanie, na które czeka. Pusty wskaźnik po powrocie do planisty: zadanie się skończyło.
        easy: Cell<*mut u8>,
        code: Cell<c_int>,
    }
    thread_local! {
        pub static HUB: Cell<*const Hub<'static>> = const { Cell::new(std::ptr::null()) };
    }

    // Zadanie bierze kolejne elementy, dopóki są.
    extern "C" fn enter() -> ! {
        // SAFETY: HUB wskazuje na Hub z `run`, które czeka na wszystkie zadania.
        let hub = unsafe { &*HUB.get() };
        while hub.next.get() < hub.n {
            let i = hub.next.get();
            hub.next.set(i + 1);
            if !one(hub, i) {
                hub.next.set(hub.n);
            }
        }
        let task = &hub.tasks[hub.now.get()];
        task.easy.set(std::ptr::null_mut());
        // SAFETY: do skończonego zadania nikt nie wraca.
        unsafe { switch(task.stack.as_ptr(), hub.home.get()) };
        std::process::exit(101)
    }
    #[cfg(sowa_mini)]
    fn one(hub: &Hub, i: usize) -> bool {
        (hub.f)(i)
    }
    // Panika nie może wyjść poza stos zadania, więc zgłasza ją dopiero `run`.
    #[cfg(not(sowa_mini))]
    fn one(hub: &Hub, i: usize) -> bool {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (hub.f)(i))).unwrap_or_else(|p| {
            let first = hub.panic.take();
            hub.panic.set(first.or(Some(p)));
            false
        })
    }
    // Zamiast curl_easy_perform: oddaje wątek planiście, a wraca z wynikiem zapytania.
    unsafe fn wait(easy: *mut u8) -> c_int {
        // SAFETY: jak w enter.
        unsafe {
            let hub = &*HUB.get();
            let task = &hub.tasks[hub.now.get()];
            task.easy.set(easy);
            switch(task.stack.as_ptr(), hub.home.get());
            task.code.get()
        }
    }

    // false: zadań nie da się uruchomić i nic się nie wykonało.
    pub fn run(n: usize, f: &dyn Fn(usize) -> bool) -> bool {
        // threads.map w zadaniu innego threads.map idzie po kolei.
        if n < 2 || !HUB.get().is_null() || std::env::var("SOWA_THREADS").is_ok_and(|x| x == "1") {
            return false;
        }
        let Some(m) = multi() else { return false };
        // W żądaniu serwera na odpowiedzi czeka pętla serwera, a nie ten threads.map.
        #[cfg(not(sowa_mini))]
        let served = crew::sends();
        #[cfg(sowa_mini)]
        let served = false;
        let count = n.min(MOST);
        let size = count * STACK;
        let flags = if cfg!(target_os = "macos") { 0x1042 } else { 0x4022 };
        // SAFETY: stosy leżą w tej pamięci obok siebie i znikają dopiero, gdy skończą się wszystkie zadania.
        unsafe {
            let area = mmap(std::ptr::null_mut(), size, 3, flags, -1, 0);
            if area as usize == usize::MAX {
                return false;
            }
            let handle = (m.init)();
            let guarded = (0..count).all(|t| mprotect(area.add(t * STACK), GAP, 0) == 0);
            if handle.is_null() || !guarded {
                if !handle.is_null() {
                    (m.cleanup)(handle);
                }
                munmap(area, size);
                return false;
            }
            #[cfg(sowa_mini)]
            std::more_stack(area as usize, size);
            let tasks = (0..count)
                .map(|t| {
                    // Tak wygląda stos po `switch` z początku funkcji enter.
                    let sp = (area.add((t + 1) * STACK) as *mut usize).sub(FRAME.0);
                    sp.add(FRAME.1).write(enter as extern "C" fn() -> ! as usize);
                    Task {
                        #[cfg(not(sowa_mini))]
                        low: area.add(t * STACK) as usize,
                        stack: Cell::new(sp as usize),
                        easy: Cell::new(std::ptr::null_mut()),
                        code: Cell::new(0),
                    }
                })
                .collect();
            let hub = Hub {
                f,
                n,
                next: Cell::new(0),
                home: Cell::new(0),
                now: Cell::new(0),
                tasks,
                #[cfg(not(sowa_mini))]
                panic: Cell::new(None),
            };
            HUB.set(&hub as *const Hub as *const Hub<'static>);
            let before = HTTP_WAIT.replace(Some(wait));
            plan(&hub, &m, handle, served);
            HTTP_WAIT.set(before);
            HUB.set(std::ptr::null());
            #[cfg(sowa_mini)]
            std::more_stack(0, 0);
            (m.cleanup)(handle);
            munmap(area, size);
            #[cfg(not(sowa_mini))]
            if let Some(p) = hub.panic.take() {
                std::panic::resume_unwind(p);
            }
        }
        true
    }
    // SAFETY: wszystko, co dostaje, jest gotowe do pracy.
    unsafe fn plan(hub: &Hub, m: &Multi, handle: *mut u8, served: bool) {
        // Zadania, które mają już odpowiedź, i te, które na nią czekają.
        let (mut ready, mut waiting, mut started) = (std::collections::VecDeque::new(), 0, 0);
        loop {
            let t = match ready.pop_front() {
                Some(t) => t,
                None if started < hub.tasks.len() && hub.next.get() < hub.n => {
                    started += 1;
                    started - 1
                }
                None if waiting == 0 => return,
                #[cfg(not(sowa_mini))]
                None if served => {
                    for (easy, code) in crew::receive() {
                        if let Some(t) = hub.tasks.iter().position(|t| t.easy.get() == easy) {
                            hub.tasks[t].easy.set(std::ptr::null_mut());
                            hub.tasks[t].code.set(code);
                            waiting -= 1;
                            ready.push_back(t);
                        }
                    }
                    continue;
                }
                None => {
                    let mut left = 0;
                    unsafe {
                        let bad = (m.perform)(handle, &mut left) != 0;
                        loop {
                            let msg = (m.read)(handle, &mut left);
                            if msg.is_null() {
                                break;
                            }
                            // 1: CURLMSG_DONE. remove zwalnia msg, więc najpierw odczyt.
                            let (what, easy, code) = ((*msg).what, (*msg).easy, (*msg).result);
                            if let Some(t) = hub.tasks.iter().position(|t| t.easy.get() == easy).filter(|_| what == 1) {
                                (m.remove)(handle, easy);
                                hub.tasks[t].easy.set(std::ptr::null_mut());
                                hub.tasks[t].code.set(code);
                                waiting -= 1;
                                ready.push_back(t);
                            }
                        }
                        if ready.is_empty() && (bad || idle(|| (m.poll)(handle, std::ptr::null_mut(), 0, 1000, &mut left)) != 0) {
                            // libcurl nie może pracować dalej, więc żadne z tych zapytań się nie uda.
                            for (t, task) in hub.tasks.iter().enumerate().filter(|(_, t)| !t.easy.get().is_null()) {
                                (m.remove)(handle, task.easy.replace(std::ptr::null_mut()));
                                task.code.set(FAILED);
                                ready.push_back(t);
                            }
                            waiting = 0;
                        }
                    }
                    continue;
                }
            };
            let task = &hub.tasks[t];
            hub.now.set(t);
            #[cfg(not(sowa_mini))]
            let stack = overflow::stack(task.low);
            unsafe { switch(hub.home.as_ptr(), task.stack.get()) };
            #[cfg(not(sowa_mini))]
            overflow::stack(stack);
            let easy = task.easy.get();
            if !easy.is_null() {
                #[cfg(not(sowa_mini))]
                if served {
                    crew::send(easy);
                    waiting += 1;
                    continue;
                }
                if unsafe { (m.add)(handle, easy) } == 0 {
                    waiting += 1;
                } else {
                    task.easy.set(std::ptr::null_mut());
                    task.code.set(FAILED);
                    ready.push_back(t);
                }
            }
        }
    }
    // CURLE_FAILED_INIT
    pub const FAILED: c_int = 2;
}

// ---------- żądania serwera, które czekają na sieć ----------
//
// W programie, który coś wysyła albo śpi, każde żądanie ma swój stos. Gdy czeka na odpowiedź obcego serwera albo na
// koniec snu, oddaje wątek pętli serwera, a ta obsługuje następne. Wątek systemu jest dalej jeden, a żądanie oddaje go
// tylko w `park`, więc między dwoma wysłaniami nikt mu niczego nie zmienia i program nie potrzebuje blokad.
//
// Zostaje jedno: dane, które żądanie przeczytało przed wysłaniem, a zapisze po nim. Dwa kliknięcia „wyślij” nie mogą
// wysłać dwóch faktur, a zapis nie może skasować cudzej zmiany. Dlatego żądanie, które zostawiło już ślad na zewnątrz
// (`fixed`), trzyma klucze, których dotknęło, aż do swojego końca:
// - Żądanie bez śladu, któremu coś takiego wchodzi w drogę, przepada, a serwer zaczyna je od nowa, gdy tamto się skończy.
//   Sprawdza to zapis i pierwsze wysłanie. Zwykły odczyt na nic nie czeka.
// - Żądanie ze śladem nie może zacząć od nowa, więc czeka w miejscu. Gdy dwa czekałyby na siebie nawzajem, zapis
//   przechodzi, a drugie dowie się o nim, jeśli samo zechce zapisać to samo, i skończy się błędem.
// Pilnowane są tylko kolekcje z `Site::late`, czyli te, które program zapisuje po wysłaniu (late.rs).
//
// Program, który niczego nie wysyła i nie śpi, nic z tego nie ma: `on()` to jeden odczyt.
#[cfg(all(not(sowa_mini), not(all(unix, any(target_arch = "aarch64", target_arch = "x86_64")))))]
mod crew {
    use super::*;
    pub struct Crew;
    pub enum Ran {
        Done(std::thread::Result<R>),
        Parked(usize),
    }
    pub struct Want;
    pub struct Inside;
    impl Inside {
        pub fn new() -> Inside {
            Inside
        }
    }
    impl Drop for Inside {
        fn drop(&mut self) {}
    }
    pub fn on() -> bool {
        false
    }
    pub fn start(_: Option<&'static [&'static str]>, _: c_int) -> Option<&'static Crew> {
        None
    }
    pub fn nap(_: std::time::Duration) -> bool {
        false
    }
    pub fn make_room(c: std::net::TcpStream) -> std::net::TcpStream {
        c
    }
    pub fn fix() -> Result<(), Ctl> {
        Ok(())
    }
    pub fn sending() -> Result<(), Ctl> {
        request_in_time()?;
        outside()
    }
    pub fn touch(_: usize, _: &str, _: Option<&str>, _: bool) -> Result<(), Ctl> {
        Ok(())
    }
    pub fn postponed() -> bool {
        false
    }
    pub fn wait_turn() {}
    pub fn me() -> usize {
        usize::MAX
    }
    pub fn yields() -> bool {
        false
    }
    pub fn wait_fd(_: c_int, _: c_int, _: bool) -> Option<bool> {
        None
    }
    #[cfg(sowa_back)]
    pub fn bell() -> Option<usize> {
        None
    }
    #[cfg(sowa_back)]
    pub fn first_job() -> Option<&'static Cell<u64>> {
        None
    }
    #[cfg(sowa_back)]
    pub fn wait_job() {}
    pub fn wait_room() {}
    pub fn stir(_: usize) {}
    pub fn stuck(_: usize) -> bool {
        false
    }
    impl Crew {
        pub fn until(&self, _: usize) -> Option<std::time::Instant> {
            None
        }
        pub fn remind(&self, _: Option<std::time::Instant>) {}
        pub fn run(&self, h: &V, v: V) -> Ran {
            Ran::Done(Ok(apply(h, v)))
        }
        pub fn resume(&self, t: usize) -> Ran {
            Ran::Parked(t)
        }
        pub fn ready(&self) -> usize {
            0
        }
        pub fn next(&self) -> Option<usize> {
            None
        }
        pub fn busy(&self) -> bool {
            false
        }
        pub fn want(&self) -> Option<Want> {
            None
        }
        pub fn wrote(&self) -> bool {
            false
        }
        pub fn broken(&self) -> bool {
            false
        }
        pub fn freed(&self) -> bool {
            false
        }
        pub fn held(&self, _: &Want) -> bool {
            false
        }
        pub fn event(&self, _: c_int, _: c_int) {}
        pub fn turn(&self) {}
        pub fn away(&self, _: std::time::Instant) {}
        pub fn back(&self, _: std::time::Instant) {}
        pub fn sweep(&self) {}
        pub fn wait_ms(&self, ms: i64) -> i64 {
            ms
        }
    }
}
#[cfg(all(not(sowa_mini), unix, any(target_arch = "aarch64", target_arch = "x86_64")))]
mod crew {
    use super::tasks::{mmap, mprotect, multi, munmap, switch, Multi, FAILED, FRAME, GAP};
    use super::*;
    use std::collections::{HashMap, HashSet, VecDeque};
    use std::time::{Duration, Instant};

    // Ile żądań może naraz czekać na sieć. Następne czekają, zanim coś wyślą, na koniec któregoś z nich.
    const MOST: usize = 4000;
    // Stos taki jak w programie bez Http. Pamięć zajmuje dopiero to, czego żądanie dotknie.
    const STACK: usize = 512 << 20;
    // Ile wolnych stosów zostaje na później i ile pamięci może wtedy trzymać jeden.
    const SPARE: usize = 64;
    const DEEP: usize = 1 << 20;
    const NONE: usize = usize::MAX;
    // CURLE_OPERATION_TIMEDOUT
    const TIMED_OUT: c_int = 28;
    // Ile obcy serwer ma na odpowiedź. Przerwa, w której pętla nie patrzyła na sieć, bo pracował program, nie liczy się,
    // jeśli trwała co najmniej STALL.
    const ANSWER: Duration = Duration::from_secs(10);
    const STALL: Duration = Duration::from_secs(1);
    // Ile zapytań wysyła naraz libcurl, a reszta czeka w `queue`. W macOS systemowy libcurl czeka przez select, więc
    // nie umie użyć deskryptora od LOW_FILES w górę. Dlatego połączenia klientów dostają tam wyższe numery.
    const LINES: usize = if cfg!(target_os = "macos") { 900 } else { MOST };
    #[cfg(target_os = "macos")]
    const LOW_FILES: c_int = 1024;
    #[cfg(target_os = "macos")]
    pub fn make_room(c: std::net::TcpStream) -> std::net::TcpStream {
        use std::os::fd::{AsRawFd, FromRawFd};
        unsafe extern "C" {
            fn fcntl(fd: c_int, what: c_int, ...) -> c_int;
        }
        // SAFETY: 67 to F_DUPFD_CLOEXEC, a nowy deskryptor należy tylko do wyniku.
        match unsafe { fcntl(c.as_raw_fd(), 67, LOW_FILES) } {
            fd if fd >= 0 => unsafe { std::net::TcpStream::from_raw_fd(fd) },
            _ => c,
        }
    }
    #[cfg(not(target_os = "macos"))]
    pub fn make_room(c: std::net::TcpStream) -> std::net::TcpStream {
        c
    }

    pub struct Crew {
        late: &'static [&'static str],
        poll: c_int,
        net: OnceCell<Option<(Multi, *mut u8)>>,
        // Stos pętli serwera, gdy pracuje zadanie, i numer tego zadania.
        home: Cell<usize>,
        now: Cell<usize>,
        // Zadanie ma stały adres. None: numer jest wolny.
        tasks: RefCell<Vec<Option<Box<Task>>>>,
        // Zadania bez żądania.
        free: RefCell<Vec<usize>>,
        // Żądania ze śladem, w kolejności, w jakiej go zostawiły.
        fixed: RefCell<Vec<usize>>,
        // Zadania, które mogą iść dalej.
        ready: RefCell<VecDeque<usize>>,
        // Zapytanie libcurl → zadanie, które na nie czeka, i od kiedy.
        sent: RefCell<HashMap<usize, (usize, Instant)>>,
        // Zapytania ponad LINES, razem z ich zadaniami.
        queue: RefCell<VecDeque<(*mut u8, usize)>>,
        // Koniec, który czyta serwer, i koniec, do którego piszą wątki z threads.map.
        #[cfg(sowa_back)]
        bell: OnceCell<(std::os::unix::net::UnixStream, std::os::unix::net::UnixStream)>,
        // Deskryptory, których pilnuje libcurl, i chwila, w której chce znowu pracować.
        files: RefCell<HashMap<c_int, c_int>>,
        // Połączenia Tcp, na których czekają zadania.
        socks: RefCell<HashMap<c_int, Sock>>,
        until: Cell<Option<Instant>>,
        // Najbliższy koniec czasu wśród zapytań i żądań, które czekają.
        soon: Cell<Option<Instant>>,
        // Kiedy pętla ostatnio dostała zdarzenia z sieci.
        seen: Cell<Instant>,
        // Skończyło się żądanie ze śladem, więc te, które na nie czekały, mogą zacząć od nowa.
        freed: Cell<bool>,
        // Wynik ostatniego żądania bez śladu: na co czeka, czy pisało i czy nie udało się zatwierdzić wspólnego zapisu.
        want: RefCell<Option<Want>>,
        wrote: Cell<bool>,
        broken: Cell<bool>,
    }
    pub struct Task {
        low: usize,
        sp: Cell<usize>,
        job: Cell<Option<(*const V, V)>>,
        done: Cell<Option<std::thread::Result<R>>>,
        // Zapytania do wysłania i te, które mają już wynik.
        send: RefCell<Vec<*mut u8>>,
        got: RefCell<VecDeque<(*mut u8, c_int)>>,
        // Stan wątku na czas czekania: kto czeka na Http i planista threads.map.
        line: Cell<(Option<unsafe fn(*mut u8) -> c_int>, *const tasks::Hub<'static>)>,
        // Limit czasu żądania: UNTIL na czas czekania.
        until: Cell<Option<Instant>>,
        // Zadanie, na którego koniec czeka to.
        waits: Cell<usize>,
        // Do kiedy śpi.
        nap: Cell<Option<Instant>>,
        fixed: Cell<bool>,
        // Ślad zostawił zapis, plik albo ekran, a nie wysłanie: o zapisach po nim nic nie wiadomo.
        strict: Cell<bool>,
        // Ile transakcji jest otwartych i czy w którejś powstał ślad.
        inside: Cell<u32>,
        gone: Cell<bool>,
        // Czeka, aż żadne inne żądanie nie trzyma danych, bo zostawi ślad w środku transakcji.
        calm: Cell<bool>,
        // Czeka na wolne połączenie Tcp.
        room: Cell<bool>,
        // Koniec czekania na połączeniu Tcp: true to dane albo miejsce na zapis, false to koniec czasu. Tak samo
        // kończy się zlecenie dla wątków z threads.map.
        stir: Cell<Option<bool>>,
        // Pierwsze zlecenie tego żądania, 0: jeszcze żadnego nie było.
        #[cfg(sowa_back)]
        first: Cell<u64>,
        seen: RefCell<Vec<Seen>>,
    }
    struct Sock {
        t: usize,
        // Bity z `poll_set`.
        want: c_int,
        from: Instant,
        // Czeka najwyżej ANSWER.
        short: bool,
    }
    // Czego dotknęło żądanie w jednej kolekcji.
    struct Seen {
        file: usize,
        coll: String,
        all: bool,
        keys: HashSet<String>,
        // Klucze, które ktoś zmienił od czasu, gdy to żądanie je czytało.
        stale: HashSet<String>,
    }
    pub enum Ran {
        Done(std::thread::Result<R>),
        Parked(usize),
    }
    // Na co czeka żądanie, które zacznie od nowa.
    pub enum Want {
        Data(usize, String, Option<String>),
        Room,
        // Koniec transakcji, która zostawia ślad.
        Calm,
    }

    impl Seen {
        fn hits(&self, key: Option<&str>) -> bool {
            self.all || key.map_or(!self.keys.is_empty(), |k| self.keys.contains(k))
        }
        // Klucz, który jest w obu. Some(None): cała kolekcja.
        fn common(&self, o: &Seen) -> Option<Option<&str>> {
            if self.file != o.file || self.coll != o.coll {
                return None;
            }
            match (self.all, o.all) {
                (true, _) => Some(None).filter(|_| o.hits(None)),
                (false, true) => self.keys.iter().next().map(|k| Some(&**k)),
                _ => self.keys.iter().find(|k| o.keys.contains(*k)).map(|k| Some(&**k)),
            }
        }
    }

    thread_local! {
        static CREW: Cell<Option<&'static Crew>> = const { Cell::new(None) };
        // Pracuje żądanie, którego trzeba pilnować.
        static ON: Cell<bool> = const { Cell::new(false) };
    }
    #[inline]
    pub fn on() -> bool {
        ON.get()
    }
    fn current() -> Option<(&'static Crew, &'static Task)> {
        let c = CREW.get().filter(|_| on())?;
        Some((c, c.task(c.now.get())))
    }

    // None: program niczego nie wysyła ani nie śpi albo żądania mają iść po kolei.
    pub fn start(late: Option<&'static [&'static str]>, poll: c_int) -> Option<&'static Crew> {
        let late = late.filter(|_| std::env::var("SOWA_THREADS").as_deref() != Ok("1"))?;
        let c = Box::new(Crew {
            late,
            poll,
            net: OnceCell::new(),
            home: Cell::new(0),
            now: Cell::new(NONE),
            tasks: RefCell::default(),
            free: RefCell::default(),
            fixed: RefCell::default(),
            ready: RefCell::default(),
            sent: RefCell::default(),
            queue: RefCell::default(),
            #[cfg(sowa_back)]
            bell: OnceCell::new(),
            files: RefCell::default(),
            socks: RefCell::default(),
            until: Cell::new(None),
            soon: Cell::new(None),
            seen: Cell::new(Instant::now()),
            freed: Cell::new(false),
            want: RefCell::default(),
            wrote: Cell::new(false),
            broken: Cell::new(false),
        });
        let first = c.hire()?;
        c.free.borrow_mut().push(first);
        // Serwer działa do końca programu.
        let c: &'static Crew = Box::leak(c);
        CREW.set(Some(c));
        Some(c)
    }

    // Zadanie obsługuje kolejne żądania. Poza nimi na jego stosie nie ma nic do zwolnienia.
    extern "C" fn enter() -> ! {
        loop {
            let (crew, task) = current().unwrap();
            let (h, v) = task.job.take().unwrap();
            // SAFETY: serwer trzyma handler do końca programu.
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| apply(unsafe { &*h }, v)));
            task.done.set(Some(r));
            // SAFETY: pętla serwera czeka w `go`.
            unsafe { switch(task.sp.as_ptr(), crew.home.get()) };
        }
    }

    // Oddaje wątek pętli serwera, a wraca, gdy jest coś nowego: wynik zapytania albo koniec innego żądania.
    fn park(crew: &Crew, task: &Task) {
        // SAFETY: jak w enter. Zadanie threads.map też może tu wejść, bo zapisany jest stos, na którym akurat jest.
        unsafe { switch(task.sp.as_ptr(), crew.home.get()) };
    }
    // Zamiast curl_easy_perform.
    unsafe fn wait(easy: *mut u8) -> c_int {
        let Some((crew, task)) = current().filter(|_| sends()) else {
            // SAFETY: curl() już się udał, bo jest zapytanie.
            return curl().map_or(FAILED, |lib| unsafe { curl_wait(lib.perform, easy) });
        };
        task.send.borrow_mut().push(easy);
        loop {
            park(crew, task);
            if let Some((_, code)) = task.got.borrow_mut().pop_front() {
                return code;
            }
        }
    }
    // Numer zadania z bieżącym żądaniem; NONE poza serwerem i gdy żądania idą po kolei.
    pub fn me() -> usize {
        current().map_or(NONE, |(crew, _)| crew.now.get())
    }
    // Czy bieżące żądanie może czekać, oddając wątek. W transakcji nie: trzyma ona blokadę całej bazy.
    pub fn yields() -> bool {
        current().is_some_and(|(_, task)| task.inside.get() == 0)
    }
    // To samo dla zapytań przez libcurl.
    pub fn sends() -> bool {
        yields() && current().is_some_and(|(crew, _)| crew.net().is_some())
    }

    // Tcp: czeka na dane (1) albo na miejsce na zapis (2), a inne żądania w tym czasie pracują. Some(false): czas się
    // skończył, None: nie wolno oddać wątku.
    pub fn wait_fd(fd: c_int, want: c_int, short: bool) -> Option<bool> {
        let (crew, task) = current().filter(|_| yields())?;
        let from = Instant::now();
        poll_set(crew.poll, fd, 0, want);
        crew.socks.borrow_mut().insert(fd, Sock { t: crew.now.get(), want, from, short });
        crew.remind(Some(from + ANSWER).filter(|_| short));
        loop {
            park(crew, task);
            if let Some(ok) = task.stir.take() {
                return Some(ok);
            }
        }
    }
    // Zadanie, które może oddać wątek na czas threads.map. None: trzeba czekać razem z całym serwerem.
    #[cfg(sowa_back)]
    pub fn bell() -> Option<usize> {
        use std::os::fd::AsRawFd;
        let (crew, _) = current().filter(|_| yields())?;
        if crew.bell.get().is_none() {
            let (read, write) = std::os::unix::net::UnixStream::pair().ok()?;
            read.set_nonblocking(true).and(write.set_nonblocking(true)).ok()?;
            poll_set(crew.poll, read.as_raw_fd(), 0, 1);
            par::back::bell(write.as_raw_fd());
            let _ = crew.bell.set((read, write));
        }
        Some(crew.now.get())
    }
    #[cfg(sowa_back)]
    pub fn first_job() -> Option<&'static Cell<u64>> {
        current().map(|(_, task)| &task.first)
    }
    // Po `bell`: czeka, aż wątki skończą. Ma na to czas do końca, bo używają one stosu tego żądania, a limitu czasu
    // pilnują same.
    #[cfg(sowa_back)]
    pub fn wait_job() {
        let Some((crew, task)) = current() else { return };
        while task.stir.take().is_none() {
            park(crew, task);
        }
    }
    // Tcp: czeka, aż będzie można sprawdzić, czy zwolniło się połączenie.
    pub fn wait_room() {
        let Some((crew, task)) = current() else { return };
        task.room.set(true);
        park(crew, task);
        task.room.set(false);
    }
    pub fn stir(t: usize) {
        if let Some(crew) = CREW.get() {
            crew.wake(t);
        }
    }
    // Żądanie `t` czeka na inne żądanie, a nie na sieć.
    pub fn stuck(t: usize) -> bool {
        CREW.get().filter(|_| t != NONE).is_some_and(|crew| {
            let t = crew.task(t);
            t.waits.get() != NONE || t.room.get()
        })
    }
    // threads.map w żądaniu: wysyła zapytanie, a potem czeka, aż któreś się skończy.
    pub fn send(easy: *mut u8) {
        if let Some((_, task)) = current() {
            task.send.borrow_mut().push(easy);
        }
    }
    pub fn receive() -> Vec<(*mut u8, c_int)> {
        let Some((crew, task)) = current() else { return vec![] };
        loop {
            let got = std::mem::take(&mut *task.got.borrow_mut());
            if !got.is_empty() {
                return got.into();
            }
            park(crew, task);
        }
    }

    // Bieżące żądanie śpi, a serwer obsługuje inne. false: nie może, bo żądania idą po kolei albo to ma otwartą transakcję.
    pub fn nap(long: Duration) -> bool {
        let Some((crew, task)) = current().filter(|(_, t)| t.inside.get() == 0) else { return false };
        task.nap.set(Some(Instant::now() + long));
        crew.remind(task.nap.get());
        while task.nap.get().is_some() {
            park(crew, task);
        }
        true
    }

    // Transakcja programu w toku.
    pub struct Inside(Option<&'static Task>);
    impl Inside {
        pub fn new() -> Inside {
            let t = current().map(|(_, t)| t);
            if let Some(t) = t {
                t.inside.set(t.inside.get() + 1);
            }
            Inside(t)
        }
    }
    impl Drop for Inside {
        fn drop(&mut self) {
            if let Some(t) = self.0 {
                t.inside.set(t.inside.get() - 1);
                if t.inside.get() == 0 {
                    t.gone.set(false);
                    // Skończyła się bez wysłania. Gdy `waits` jest ustawione, zaraz zacznie się od nowa i dalej czeka.
                    if let Some((crew, _)) = current().filter(|_| t.waits.get() == NONE) {
                        crew.calmed(t);
                    }
                }
            }
        }
    }

    // Przed odczytem albo zapisem klucza albo całej kolekcji (None).
    pub fn touch(file: usize, coll: &str, key: Option<&str>, write: bool) -> Result<(), Ctl> {
        let Some((crew, me)) = current() else { return Ok(()) };
        let fixed = me.fixed.get();
        if write && fixed {
            let seen = me.seen.borrow();
            let old = |s: &Seen| s.file == file && s.coll == coll && key.is_some_and(|k| s.stale.contains(k));
            if seen.iter().any(old) {
                let key = key.unwrap_or_default();
                return terr(t!("{}/{}: the value changed while the request waited for the network; read it again before writing",
                    "{}/{}: wartość zmieniła się, gdy żądanie czekało na odpowiedź z sieci; odczytaj ją jeszcze raz przed zapisem", coll, key));
            }
        }
        while write || fixed {
            let Some(o) = crew.holder(file, coll, key) else { break };
            if !fixed {
                *crew.want.borrow_mut() = Some(Want::Data(file, coll.into(), key.map(String::from)));
                return Err(over_again());
            }
            // Po śladzie w transakcji (`gone`) zostają tylko żądania, które same czekają na to.
            if crew.circle(o) || me.gone.get() {
                let o = crew.task(o);
                for s in o.seen.borrow_mut().iter_mut().filter(|s| write && s.file == file && s.coll == coll) {
                    s.stale.extend(key.map(String::from));
                }
                break;
            }
            me.waits.set(o);
            if me.inside.get() > 0 {
                return Err(over_again());
            }
            while me.waits.get() != NONE {
                park(crew, me);
            }
            request_in_time()?;
        }
        if write && !fixed {
            crew.wrote.set(true);
        }
        let mut seen = me.seen.borrow_mut();
        let i = seen.iter().position(|s| s.file == file && s.coll == coll).unwrap_or_else(|| {
            seen.push(Seen { file, coll: coll.into(), all: false, keys: HashSet::new(), stale: HashSet::new() });
            seen.len() - 1
        });
        let s = &mut seen[i];
        match key {
            None => {
                s.all = true;
                s.stale.clear();
            }
            Some(k) => {
                s.stale.remove(k);
                if !s.all && !s.keys.contains(k) {
                    s.keys.insert(k.into());
                }
            }
        }
        Ok(())
    }

    // Transakcję żądania ze śladem przerwały dane, które trzyma inne.
    pub fn postponed() -> bool {
        current().is_some_and(|(_, me)| me.waits.get() != NONE && me.inside.get() == 0)
    }
    pub fn wait_turn() {
        let Some((crew, me)) = current() else { return };
        while me.waits.get() != NONE {
            park(crew, me);
        }
    }

    // Przed Http, Tcp i clock.sleep. Wszystko, co żądanie zapisze później, jest w `late`.
    pub fn sending() -> Result<(), Ctl> {
        request_in_time()?;
        outside()?;
        if let Some((_, me)) = current() {
            me.strict.set(false);
        }
        Ok(())
    }
    // Przed śladem, którego nie da się cofnąć: wysłaniem, plikiem, ekranem albo zapisem, który zostaje w bazie.
    pub fn fix() -> Result<(), Ctl> {
        let Some((crew, me)) = current() else { return Ok(()) };
        if !me.fixed.get() {
            if crew.busy() {
                if crew.held(&Want::Calm) {
                    *crew.want.borrow_mut() = Some(Want::Calm);
                    return Err(over_again());
                }
                if let Some(w) = crew.clash(me) {
                    *crew.want.borrow_mut() = Some(w);
                    return Err(over_again());
                }
            }
            if GROUP.get() == Group::Open {
                // Otwartej transakcji programu nie da się zatwierdzić w połowie, więc serwer zacznie od nowa, osobno.
                if me.inside.get() > 0 {
                    return Err(over_again());
                }
                // Wspólny zapis z tym, co już w nim jest, także z zapisami innych żądań.
                if !group_end(true) {
                    crew.broken.set(true);
                    return Err(over_again());
                }
            }
            GROUP.set(Group::No);
            me.fixed.set(true);
            me.strict.set(true);
            crew.fixed.borrow_mut().push(crew.now.get());
        }
        // Ślad w środku transakcji: wysłanie albo zapis do innej bazy. Po nim transakcji nie można już zacząć od nowa,
        // gdy trafi na cudze dane, ani czekać z otwartą. Dlatego najpierw czeka ona, aż nikt inny niczego nie trzyma,
        // a potem do jej końca nikt inny nie pracuje. Nowe żądania nie zostawiają w tym czasie śladu, więc kiedyś się doczeka.
        if me.inside.get() > 0 && !me.gone.get() {
            if let Some(o) = crew.other() {
                me.calm.set(true);
                me.waits.set(o);
                return Err(over_again());
            }
            me.gone.set(true);
            crew.calmed(me);
        }
        Ok(())
    }

    impl Crew {
        fn task(&self, t: usize) -> &'static Task {
            let all = self.tasks.borrow();
            let t: *const Task = &**all[t].as_ref().unwrap();
            // SAFETY: zadanie znika dopiero w sweep, gdy nie ma żądania, a wtedy nikt o nie nie pyta.
            unsafe { &*t }
        }
        // Nowe zadanie. None: system nie daje pamięci na stos.
        fn hire(&self) -> Option<usize> {
            let flags = if cfg!(target_os = "macos") { 0x1042 } else { 0x4022 };
            // SAFETY: nowa pamięć, z której korzysta tylko to zadanie.
            let (low, sp) = unsafe {
                let low = mmap(std::ptr::null_mut(), STACK, 3, flags, -1, 0);
                if low as usize == usize::MAX {
                    return None;
                }
                if mprotect(low, GAP, 0) != 0 {
                    munmap(low, STACK);
                    return None;
                }
                // Tak wygląda stos po `switch` z początku funkcji enter.
                let sp = (low.add(STACK) as *mut usize).sub(FRAME.0);
                sp.add(FRAME.1).write(enter as extern "C" fn() -> ! as usize);
                (low as usize, sp as usize)
            };
            let task = Box::new(Task {
                low,
                sp: Cell::new(sp),
                job: Cell::new(None),
                done: Cell::new(None),
                send: RefCell::default(),
                got: RefCell::default(),
                line: Cell::new((Some(wait), std::ptr::null())),
                until: Cell::new(None),
                waits: Cell::new(NONE),
                nap: Cell::new(None),
                fixed: Cell::new(false),
                strict: Cell::new(false),
                inside: Cell::new(0),
                gone: Cell::new(false),
                calm: Cell::new(false),
                room: Cell::new(false),
                stir: Cell::new(None),
                #[cfg(sowa_back)]
                first: Cell::new(0),
                seen: RefCell::default(),
            });
            let mut all = self.tasks.borrow_mut();
            let t = all.iter().position(Option::is_none).unwrap_or_else(|| {
                all.push(None);
                all.len() - 1
            });
            all[t] = Some(task);
            Some(t)
        }

        // Uruchamia handler w osobnym zadaniu.
        pub fn run(&self, h: &V, v: V) -> Ran {
            self.want.take();
            self.wrote.set(false);
            self.broken.set(false);
            let t = self.free.borrow_mut().pop();
            let Some(t) = t.or_else(|| self.hire()) else {
                // Nie ma pamięci na następny stos. Gdy skończy się któreś żądanie, zwolni się jego.
                *self.want.borrow_mut() = Some(Want::Room);
                return Ran::Done(Ok(Err(over_again())));
            };
            self.task(t).job.set(Some((h, v)));
            self.task(t).until.set(UNTIL.get());
            self.go(t)
        }
        pub fn until(&self, t: usize) -> Option<Instant> {
            self.task(t).until.get()
        }
        // Wraca do żądania, które czekało.
        pub fn resume(&self, t: usize) -> Ran {
            self.go(t)
        }
        fn go(&self, t: usize) -> Ran {
            let task = self.task(t);
            self.now.set(t);
            ON.set(true);
            UNTIL.set(task.until.get());
            let stack = overflow::stack(task.low);
            let line = (HTTP_WAIT.replace(task.line.get().0), tasks::HUB.replace(task.line.get().1));
            let low = LOW.get().map(|f| (f, f(task.low)));
            // SAFETY: `sp` zapisał poprzedni switch z tego zadania albo hire.
            unsafe { switch(self.home.as_ptr(), task.sp.get()) };
            overflow::stack(stack);
            if let Some((f, low)) = low {
                f(low);
            }
            task.line.set((HTTP_WAIT.replace(line.0), tasks::HUB.replace(line.1)));
            ON.set(false);
            self.now.set(NONE);
            let Some(r) = task.done.take() else {
                self.remind(task.until.get());
                self.post(t, task);
                if stuck(t) {
                    tcp::stuck(t);
                }
                return Ran::Parked(t);
            };
            if task.fixed.replace(false) {
                self.fixed.borrow_mut().retain(|x| *x != t);
                self.freed.set(true);
                for (i, o) in self.tasks.borrow().iter().enumerate() {
                    if let Some(o) = o.as_ref().filter(|o| o.waits.get() == t) {
                        o.waits.set(NONE);
                        self.wake(i);
                    }
                }
            }
            task.waits.set(NONE);
            self.calmed(task);
            tcp::over(t);
            task.until.set(None);
            #[cfg(sowa_back)]
            task.first.set(0);
            task.seen.borrow_mut().clear();
            self.free.borrow_mut().push(t);
            Ran::Done(r)
        }
        fn wake(&self, t: usize) {
            let mut ready = self.ready.borrow_mut();
            if !ready.contains(&t) {
                ready.push_back(t);
            }
        }
        pub fn ready(&self) -> usize {
            self.ready.borrow().len()
        }
        // Następne żądanie, które może iść dalej.
        pub fn next(&self) -> Option<usize> {
            self.ready.borrow_mut().pop_front()
        }

        // Jakieś żądanie ze śladem jeszcze trwa.
        pub fn busy(&self) -> bool {
            !self.fixed.borrow().is_empty()
        }
        pub fn want(&self) -> Option<Want> {
            self.want.take()
        }
        pub fn wrote(&self) -> bool {
            self.wrote.get()
        }
        pub fn broken(&self) -> bool {
            self.broken.take()
        }
        pub fn freed(&self) -> bool {
            self.freed.take()
        }
        pub fn held(&self, w: &Want) -> bool {
            match w {
                Want::Data(file, coll, key) => self.holder(*file, coll, key.as_deref()).is_some(),
                Want::Room => self.fixed.borrow().len() >= MOST,
                Want::Calm => self.fixed.borrow().iter().any(|t| self.task(*t).calm.get()),
            }
        }
        fn calmed(&self, t: &Task) {
            if t.calm.replace(false) {
                self.freed.set(true);
            }
        }
        // Inne żądanie, które trzyma jakiekolwiek dane, a samo nie czeka na bieżące.
        fn other(&self) -> Option<usize> {
            let now = self.now.get();
            self.fixed.borrow().iter().copied().filter(|o| *o != now && !self.circle(*o)).find(|o| {
                let o = self.task(*o);
                o.seen.borrow().iter().any(|s| self.guards(o, &s.coll))
            })
        }
        fn guards(&self, t: &Task, coll: &str) -> bool {
            t.strict.get() || matches!(self.late, ["*"]) || self.late.contains(&coll)
        }
        // Inne żądanie, które trzyma ten klucz.
        fn holder(&self, file: usize, coll: &str, key: Option<&str>) -> Option<usize> {
            let now = self.now.get();
            self.fixed.borrow().iter().copied().filter(|o| *o != now).find(|o| {
                let o = self.task(*o);
                self.guards(o, coll) && o.seen.borrow().iter().any(|s| s.file == file && s.coll == coll && s.hits(key))
            })
        }
        // Dane, których dotknęło to żądanie, a które trzyma już inne.
        fn clash(&self, me: &Task) -> Option<Want> {
            let fixed = self.fixed.borrow();
            if fixed.len() >= MOST {
                return Some(Want::Room);
            }
            let mine = me.seen.borrow();
            for o in fixed.iter().map(|o| self.task(*o)) {
                for s in o.seen.borrow().iter().filter(|s| self.guards(o, &s.coll)) {
                    if let Some(key) = mine.iter().find_map(|m| m.common(s)) {
                        return Some(Want::Data(s.file, s.coll.clone(), key.map(String::from)));
                    }
                }
            }
            None
        }
        // Zadanie `o` samo czeka, także przez inne, na bieżące.
        fn circle(&self, mut o: usize) -> bool {
            while o != NONE && o != self.now.get() {
                o = self.task(o).waits.get();
            }
            o != NONE
        }

        // libcurl w pętli serwera: mówi, których deskryptorów pilnować, a pętla mówi mu, co się na nich stało.
        fn net(&self) -> Option<&(Multi, *mut u8)> {
            self.net
                .get_or_init(|| {
                    let m = multi()?;
                    let me = self as *const Crew as *mut u8;
                    // SAFETY: typy są takie jak w curl/multi.h, a Crew żyje do końca programu.
                    unsafe {
                        let h = (m.init)();
                        if h.is_null() {
                            return None;
                        }
                        (m.setopt)(h, 20001, on_file as unsafe extern "C" fn(*mut u8, c_int, c_int, *mut u8, *mut u8) -> c_int);
                        (m.setopt)(h, 10002, me);
                        (m.setopt)(h, 20004, on_timer as unsafe extern "C" fn(*mut u8, c_long, *mut u8) -> c_int);
                        (m.setopt)(h, 10005, me);
                        // Otwarte połączenia razem z tymi, które czekają na następne zapytanie.
                        (m.setopt)(h, 13, LINES as c_long);
                        Some((m, h))
                    }
                })
                .as_ref()
        }
        // Bierze zapytania, które zostawiło zadanie, i wysyła te, na które jest miejsce.
        fn post(&self, t: usize, task: &Task) {
            self.queue.borrow_mut().extend(task.send.take().into_iter().map(|easy| (easy, t)));
            self.flow();
        }
        fn flow(&self) {
            while self.sent.borrow().len() < LINES {
                let Some((easy, t)) = self.queue.borrow_mut().pop_front() else { return };
                if self.until(t).is_some_and(too_late) {
                    self.give(t, easy, TIMED_OUT);
                    continue;
                }
                // Czasu pilnuje `expire`. Libcurl liczyłby też przerwy, w których nikt nie odbierał odpowiedzi.
                // SAFETY: easy żyje, dopóki zadanie nie dostanie wyniku.
                _ = curl().map(|lib| unsafe { (lib.setopt)(easy, CURLOPT_TIMEOUT_MS, 0 as c_long) });
                let now = Instant::now();
                self.sent.borrow_mut().insert(easy as usize, (t, now));
                self.remind(Some(now + ANSWER));
                // SAFETY: easy żyje, dopóki zadanie nie dostanie wyniku.
                let added = self.net().is_some_and(|(m, h)| unsafe { (m.add)(*h, easy) } == 0);
                if !added {
                    self.done(easy, FAILED);
                }
            }
        }
        // Przed czekaniem na zdarzenia i zaraz po nim.
        pub fn away(&self, now: Instant) {
            if now.duration_since(self.seen.get()) >= STALL {
                let (mut sent, mut socks) = (self.sent.borrow_mut(), self.socks.borrow_mut());
                for from in sent.values_mut().map(|x| &mut x.1).chain(socks.values_mut().map(|s| &mut s.from)) {
                    *from += now.saturating_duration_since(self.seen.get().max(*from));
                }
            }
        }
        pub fn back(&self, now: Instant) {
            self.seen.set(now);
        }
        fn done(&self, easy: *mut u8, code: c_int) {
            let Some((t, _)) = self.sent.borrow_mut().remove(&(easy as usize)) else { return };
            self.give(t, easy, code);
        }
        fn give(&self, t: usize, easy: *mut u8, code: c_int) {
            self.task(t).got.borrow_mut().push_back((easy, code));
            self.wake(t);
        }
        // Pętla ma się obudzić najpóźniej w tej chwili.
        pub fn remind(&self, at: Option<Instant>) {
            if let Some(at) = at {
                self.soon.set(Some(self.soon.get().map_or(at, |s| s.min(at))));
            }
        }
        // Kończy zapytania i budzi żądania, którym skończył się czas. Czas
        // liczy się do chwili, z której są ostatnie zdarzenia, a nie do teraz: odpowiedź, która przyszła później, trzeba
        // jeszcze odebrać.
        fn expire(&self) {
            let now = self.seen.get();
            if self.soon.get().is_none_or(|s| s > now) {
                return;
            }
            self.soon.set(None);
            let over = |t: usize| self.until(t).is_some_and(|u| u <= now);
            let mut late = vec![];
            for (easy, (t, from)) in self.sent.borrow().iter() {
                if over(*t) || *from + ANSWER <= now {
                    late.push(*easy as *mut u8);
                } else {
                    self.remind(Some(*from + ANSWER));
                }
            }
            for easy in late {
                // SAFETY: zapytanie jest w `sent`, więc libcurl jeszcze je ma, a teraz nie woła żadnej naszej funkcji.
                _ = self.net().map(|(m, h)| unsafe { (m.remove)(*h, easy) });
                self.done(easy, TIMED_OUT);
            }
            let mut out = vec![];
            self.queue.borrow_mut().retain(|x| !over(x.1) || { out.push(*x); false });
            for (easy, t) in out {
                self.give(t, easy, TIMED_OUT);
            }
            let mut out = vec![];
            for (fd, s) in self.socks.borrow().iter() {
                if over(s.t) || s.short && s.from + ANSWER <= now {
                    out.push(*fd);
                } else if s.short {
                    self.remind(Some(s.from + ANSWER));
                }
            }
            for fd in out {
                self.heard(fd, false);
            }
            for (i, t) in self.tasks.borrow().iter().enumerate() {
                let Some(t) = t else { continue };
                let over = t.until.get().is_some_and(|u| u <= now);
                let slept = t.nap.get().is_some_and(|n| over || n <= now);
                if slept {
                    t.nap.set(None);
                }
                if slept || over && (t.waits.replace(NONE) != NONE || t.room.get()) {
                    self.wake(i);
                }
                self.remind(t.nap.get());
                self.remind(t.until.get().filter(|_| !over));
            }
            // Serwer sprawdzi też żądania, które czekają, żeby zacząć od nowa.
            self.freed.set(true);
        }
        // Zdarzenie na deskryptorze, którego nie ma wśród połączeń serwera.
        pub fn event(&self, fd: c_int, what: c_int) {
            use std::os::fd::AsRawFd;
            #[cfg(sowa_back)]
            if let Some((read, _)) = self.bell.get().filter(|b| b.0.as_raw_fd() == fd) {
                // Najpierw dzwonek, potem lista: zlecenie skończone w tej chwili zadzwoni jeszcze raz.
                while matches!(std::io::Read::read(&mut &*read, &mut [0; 64]), Ok(1..)) {}
                return par::back::over(|t| {
                    self.task(t).stir.set(Some(true));
                    self.wake(t);
                });
            }
            if self.heard(fd, true) || !self.files.borrow().contains_key(&fd) {
                return;
            }
            if let Some((m, h)) = self.net() {
                let mut left = 0;
                unsafe { (m.action)(*h, fd, what, &mut left) };
            }
        }
        // Kończy czekanie na połączeniu Tcp. false: nikt na nim nie czeka.
        fn heard(&self, fd: c_int, ok: bool) -> bool {
            let Some(s) = self.socks.borrow_mut().remove(&fd) else { return false };
            poll_set(self.poll, fd, s.want, 0);
            self.task(s.t).stir.set(Some(ok));
            self.wake(s.t);
            true
        }
        // Po zdarzeniach: czas libcurl i skończone zapytania.
        pub fn turn(&self) {
            self.take();
            self.expire();
            self.flow();
        }
        fn take(&self) {
            if self.sent.borrow().is_empty() && self.until.get().is_none() {
                return;
            }
            let Some((m, h)) = self.net() else { return };
            let mut left = 0;
            if self.until.get().is_some_and(|t| t <= Instant::now()) {
                self.until.set(None);
                // CURL_SOCKET_TIMEOUT
                unsafe { (m.action)(*h, -1, 0, &mut left) };
            }
            loop {
                // SAFETY: remove zwalnia msg, więc najpierw odczyt. 1: CURLMSG_DONE.
                unsafe {
                    let msg = (m.read)(*h, &mut left);
                    if msg.is_null() {
                        return;
                    }
                    let (what, easy, code) = ((*msg).what, (*msg).easy, (*msg).result);
                    if what == 1 {
                        (m.remove)(*h, easy);
                        self.done(easy, code);
                    }
                }
            }
        }
        // Ile najwyżej pętla może czekać na zdarzenia.
        pub fn wait_ms(&self, ms: i64) -> i64 {
            if !self.ready.borrow().is_empty() {
                return 0;
            }
            let Some(t) = self.until.get().into_iter().chain(self.soon.get()).min() else { return ms };
            let left = t.saturating_duration_since(Instant::now()).as_micros().div_ceil(1000) as i64;
            if ms < 0 { left } else { ms.min(left) }
        }

        // Oddaje pamięć stosów, których jest na zapas za dużo albo które bardzo urosły.
        pub fn sweep(&self) {
            unsafe extern "C" {
                fn mincore(x: *mut u8, n: usize, out: *mut u8) -> c_int;
            }
            let mut free = self.free.borrow_mut();
            let mut some = 0;
            let mut i = 0;
            while i < free.len() && some < 256 {
                let t = free[i];
                let (low, mut page) = (self.task(t).low, [0u8; 4]);
                // SAFETY: cztery najmniejsze strony wewnątrz stosu, więc wynik mieści się w `page`.
                let deep = unsafe { mincore((low + STACK - DEEP) as *mut u8, 4096, page.as_mut_ptr()) } == 0 && page[0] & 1 != 0;
                if !deep && free.len() <= SPARE {
                    i += 1;
                    continue;
                }
                free.remove(i);
                self.tasks.borrow_mut()[t] = None;
                // SAFETY: wolne zadanie niczego nie trzyma i nikt do niego nie wróci.
                unsafe { munmap(low as *mut u8, STACK) };
                some += 1;
            }
        }
    }

    unsafe extern "C" fn on_file(_: *mut u8, fd: c_int, what: c_int, crew: *mut u8, _: *mut u8) -> c_int {
        // SAFETY: wskaźnik z `net`.
        let crew = unsafe { &*(crew as *const Crew) };
        let mut files = crew.files.borrow_mut();
        // 4: CURL_POLL_REMOVE, a 1, 2 i 3 to bity jak w poll_set.
        let want = if what == 4 { 0 } else { what };
        let had = if want == 0 { files.remove(&fd) } else { files.insert(fd, want) };
        poll_set(crew.poll, fd, had.unwrap_or(0), want);
        0
    }
    unsafe extern "C" fn on_timer(_: *mut u8, ms: c_long, crew: *mut u8) -> c_int {
        // SAFETY: wskaźnik z `net`.
        let crew = unsafe { &*(crew as *const Crew) };
        crew.until.set((ms >= 0).then(|| Instant::now() + Duration::from_millis(ms as u64)));
        0
    }
}

// ---------- File ----------

// Plik z programu, gotowy do wysłania: nazwa bez znaków, które coś psują albo udają, rodzaj treści i to, czy przeglądarka
// może go otworzyć na stronie. Plik bywa od obcej osoby, a strona HTML albo obrazek SVG otwarte pod adresem serwera
// działałyby w imieniu zalogowanego użytkownika, więc przeglądarka tylko je zapisuje.
pub struct OutFile {
    name: String,
    ctype: &'static str,
    shown: bool,
    content: Rc<Vec<u8>>,
}

fn out_file(f: &Obj) -> Result<OutFile, Ctl> {
    let name = file_name(&st(f.get("name").unwrap_or(&V::Unit), "File.name")?);
    let content = bytes_of(f.get("content").unwrap_or(&V::Unit), "File.content")?;
    let (ctype, shown) = match name.rsplit_once('.').map_or("", |(_, x)| x).to_ascii_lowercase().as_str() {
        "pdf" => ("application/pdf", true),
        "png" => ("image/png", true),
        "jpg" | "jpeg" => ("image/jpeg", true),
        "gif" => ("image/gif", true),
        "webp" => ("image/webp", true),
        "avif" => ("image/avif", true),
        "txt" => ("text/plain; charset=utf-8", true),
        "csv" => ("text/csv; charset=utf-8", false),
        "json" => ("application/json", false),
        "zip" => ("application/zip", false),
        "docx" => ("application/vnd.openxmlformats-officedocument.wordprocessingml.document", false),
        "xlsx" => ("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", false),
        _ => ("application/octet-stream", false),
    };
    Ok(OutFile { name, ctype, shown, content })
}

// Nazwa pliku, którą zobaczy odbiorca. Ukośnik zrobiłby z niej ścieżkę, koniec wiersza nowy nagłówek, a znak kierunku
// pisma ukrywa prawdziwe rozszerzenie (`faktura\u{202E}fdp.exe` wygląda jak `fakturaexe.pdf`).
fn file_name(name: &str) -> String {
    const MOST: usize = 200;
    let bad = |c: char| c.is_control() || matches!(c, '/' | '\\' | '"' | '\u{200E}' | '\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2066}'..='\u{2069}');
    let name: String = name.trim().chars().map(|c| if bad(c) { '_' } else { c }).collect();
    if name.is_empty() {
        return "file".into();
    }
    if name.len() <= MOST {
        return name;
    }
    // Za długa nazwa traci koniec, ale nie rozszerzenie.
    let end = name.rfind('.').filter(|&i| name.len() - i <= 20).unwrap_or(name.len());
    let mut cut = MOST - (name.len() - end);
    while !name.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{}{}", &name[..cut], &name[end..])
}

// Nazwa w nagłówku (RFC 6266 i 2231): zwykła w cudzysłowie, a z innymi znakami niż ASCII jako UTF-8 z %XX. `%` w zwykłej
// nazwie część przeglądarek czyta jak początek %XX.
fn plain_name(name: &str) -> bool {
    name.bytes().all(|b| matches!(b, b' '..=b'~') && b != b'%')
}
fn coded_name(name: &str) -> String {
    let mut out = String::from("filename*=UTF-8''");
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') { out.push(b as char) } else { let _ = write!(out, "%{:02X}", b); }
    }
    out
}

// Metody list i uprawnień.
pub fn call(o: V, name: &str, pos: Vec<V>, named: Vec<(&'static str, V)>, targs: Vec<T>, line: usize) -> R {
    let arg = |i: usize, key: &str| -> V {
        named.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone()).or_else(|| pos.get(i).cloned()).unwrap_or(V::Unit)
    };
    // Lista bez innych referencji: map zapisuje wyniki w tej samej tablicy.
    let o = match (o, name) {
        (V::List(mut xs), "map") if Rc::alone(&xs) => {
            let f = arg(0, "");
            let out = Rc::get_mut(&mut xs).unwrap();
            for x in out.iter_mut() {
                let y = apply(&f, std::mem::replace(x, V::Unit))?;
                *x = y;
            }
            return Ok(V::List(xs));
        }
        (o, _) => o,
    };
    let nomethod = || terr(t!("line {}: {} has no method {}", "linia {}: {} nie ma metody {}", line, show(&o), name));
    if let V::Cap(c) = &o {
        match **c {
            Cap::Db(..) | Cap::Clock { .. } | Cap::Random(_) => {}
            #[cfg(not(sowa_mini))]
            Cap::Http { .. } => crew::sending()?,
            // Inne metody Tcp nie czekają i wolno ich użyć także po limicie czasu, np. `close`.
            #[cfg(not(sowa_mini))]
            Cap::Tcp(_) if matches!(name, "open" | "start_tls" | "push" | "ask" | "more") => crew::sending()?,
            _ => outside()?,
        }
    }
    match &o {
        V::List(xs) => match name {
            "map" => {
                let f = arg(0, "");
                let mut out = Vec::with_capacity(xs.len());
                for x in xs.iter() {
                    out.push(apply(&f, x.clone())?);
                }
                Ok(list(out))
            }
            "filter" => {
                let f = arg(0, "");
                let mut out = vec![];
                for x in xs.iter() {
                    if bool_(apply(&f, x.clone())?)? {
                        out.push(x.clone());
                    }
                }
                Ok(list(out))
            }
            "reverse" => Ok(list(xs.iter().rev().cloned().collect())),
            _ => nomethod(),
        },
        V::Cap(c) => match (&**c, name) {
            (Cap::Db(sh, depth), "get" | "all" | "save" | "delete" | "transaction") => sh.clone().call(*depth, name, &arg, &targs),
            (Cap::Clock { now, slept, .. }, "now" | "utc" | "today") => match now.as_ref().map_or_else(if name == "utc" { utc_dt } else { now_dt }, |t| later(t, slept.get() / 1000)) {
                V::DT(y, m, d, ..) if name == "today" => Ok(V::Date(y, m, d)),
                t => Ok(t),
            },
            // Zegar, który stoi, liczy tylko to, co przespał, więc testy dają zawsze to samo.
            (Cap::Clock { now, slept, from, .. }, "elapsed_ms") => Ok(V::Float(match now {
                Some(_) => slept.get() as f64,
                None => from.elapsed().as_nanos() as f64 / 1e6,
            })),
            (Cap::Clock { now, slept, sleep, .. }, "sleep") => {
                let V::Int(ms) = arg(0, "ms") else { return terr(tr("clock.sleep: expected Int", "clock.sleep: oczekiwano Int")) };
                if ms > 0 {
                    #[cfg(not(sowa_mini))]
                    crew::sending()?;
                    match now {
                        Some(_) => slept.set(slept.get().saturating_add(ms)),
                        None => sleep(ms)?,
                    }
                }
                Ok(V::Unit)
            }
            (Cap::Random(g), "int") => {
                let (V::Int(lo), V::Int(hi)) = (arg(0, "min"), arg(1, "max")) else { return terr(tr("random.int: expected Int", "random.int: oczekiwano Int")) };
                if lo > hi {
                    return terr(t!("random.int: empty range {}..{}", "random.int: pusty przedział {}..{}", lo, hi));
                }
                Ok(V::Int(lo + g.borrow_mut().below((hi - lo + 1) as u64) as i64))
            }
            (Cap::Random(g), "choice") => match arg(0, "list") {
                V::List(xs) if !xs.is_empty() => Ok(xs[g.borrow_mut().below(xs.len() as u64) as usize].clone()),
                _ => terr(tr("random.choice: empty list", "random.choice: pusta lista")),
            },
            (Cap::Random(g), "token") => token(&mut g.borrow_mut()),
            (Cap::Terminal(t), "args") => match &t.args {
                Some(a) => Ok(a.clone()),
                None => prog_args(),
            },
            (Cap::Terminal(t), "read") => t.input.borrow_mut().text(),
            (Cap::Terminal(t), "read_line") => t.input.borrow_mut().line(),
            (Cap::Terminal(t), "read_bytes") => Ok(V::Bytes(Rc::new(t.input.borrow_mut().rest("terminal.read_bytes")?))),
            (Cap::Terminal(t), "lines") => t.lines(name).all(),
            (Cap::Terminal(t), "chunks") => t.lines(name).all_chunks(),
            (Cap::Terminal(_), "write") => {
                out_write(&st(&arg(0, "text"), "terminal.write")?);
                Ok(V::Unit)
            }
            (Cap::Terminal(_), "write_bytes") => {
                out_bytes(&bytes_of(&arg(0, "bytes"), "terminal.write_bytes")?);
                Ok(V::Unit)
            }
            (Cap::Terminal(_), "write_error") => {
                use std::io::Write;
                let t = st(&arg(0, "text"), "terminal.write_error")?;
                if TESTS.get() {
                    RUN.with(|r| r.borrow_mut().iter_mut().for_each(|r| r.errors.push_str(&t)));
                } else {
                    out_flush();
                    let _ = std::io::stderr().write_all(t.as_bytes());
                }
                Ok(V::Unit)
            }
            (Cap::Terminal(_), "exit") => {
                let V::Int(code) = arg(0, "code") else { return terr(tr("terminal.exit: expected Int", "terminal.exit: oczekiwano Int")) };
                if !(0..=255).contains(&code) {
                    return terr(t!("terminal.exit: code {} is out of range 0..255", "terminal.exit: kod {} jest poza zakresem 0..255", code));
                }
                if RUN.with(|r| r.borrow().is_some()) {
                    return Err(Ctl::Exit(code));
                }
                if TESTS.get() {
                    return terr(t!("terminal.exit({}) ends the program, and a test must run to the end; run_main(…) runs the whole program in a test",
                        "terminal.exit({}) kończy program, a test ma dojść do końca; cały program uruchamia w teście run_main(…)", code));
                }
                out_flush();
                std::process::exit(code as i32)
            }
            (Cap::Files(d), "read" | "lines" | "chunks" | "read_bytes" | "list" | "remove") => d.call(&o, name, arg(0, "path"), V::Unit),
            (Cap::Files(d), "write" | "append") => d.call(&o, name, arg(0, "path"), arg(1, "text")),
            (Cap::Files(d), "write_bytes") => d.call(&o, name, arg(0, "path"), arg(1, "bytes")),
            (Cap::ExecutableFiles(d), "write") => d.executable(arg(0, "path"), arg(1, "bytes")),
            (Cap::Http { fake, url, token_env, send }, "get" | "post" | "put" | "patch" | "delete") => {
                let (method, sends) = match name {
                    "post" => ("Post", true),
                    "put" => ("Put", true),
                    "patch" => ("Patch", true),
                    "delete" => ("Delete", false),
                    _ => ("Get", false),
                };
                let (path, body) = (arg(0, "path"), if sends { arg(1, "body") } else { s("") });
                // Serwer w adresie ciągnie się aż do `/` albo `?`, więc ścieżka z innym początkiem, np. `@inny.pl/x`,
                // mogłaby go zmienić. Sprawdzenie jest przed atrapą, żeby błąd wyszedł już w testach.
                let p = st(&path, "http.path")?;
                if !matches!(p.chars().next(), None | Some('/' | '?')) {
                    eprintln!("{}", t!("[sowa] Http: path {:?} does not start with / or ?, so it could change the server",
                        "[sowa] Http: ścieżka {:?} nie zaczyna się od / ani ?, więc mogłaby zmienić serwer", no_query(&p)));
                    return Ok(vsing("HttpError"));
                }
                let Some(headers) = http_headers(&arg(usize::MAX, "headers"))? else { return Ok(vsing("HttpError")) };
                match fake {
                    Some(fake) => fake(mk("HttpRequest", vec![("method", vsing(method)), ("path", path), ("body", body)])?),
                    None => send(url, *token_env, method, &p, &st(&body, "http.body")?, headers),
                }
            }
            (Cap::Window(w), "is_open" | "show" | "set_title" | "pressed" | "held" | "touched" | "fingers" | "size" | "language" | "share" | "opened_link") => {
                window_call(&**w, name, arg(0, if name == "show" { "pixels" } else { "text" }), arg(1, "width"))
            }
            (Cap::Tcp(t), "url" | "needs_tls" | "login" | "open" | "push" | "ask" | "more" | "start_tls" | "nonce" | "recall" | "remember" | "done" | "close") => {
                // Nazwy parametrów z env::IO_METHODS.
                t.call(name, arg(0, if matches!(name, "push" | "ask") { "bytes" } else { "key" }), arg(1, "bytes"))
            }
            (Cap::Speaker(sp), "play") => speaker_play(&**sp, &arg(0, "samples")),
            (Cap::Server(site, serve), "serve") => serve(*site, &arg(0, "handler"), &arg(usize::MAX, "background")),
            _ => nomethod(),
        },
        _ => nomethod(),
    }
}

// ---------- testy ----------

pub fn check(v: V, src: &str) -> Result<(), Ctl> {
    match v {
        V::Bool(true) => Ok(()),
        v => Err(Ctl::Fail(t!("{}\n    result: {}", "{}\n    wynik: {}", src, show(&v)))),
    }
}
// Krok testu, który z definicji nic nie zwraca.
pub fn check_done(v: V, src: &str) -> Result<(), Ctl> {
    if let V::Unit = v { Ok(()) } else { check(v, src) }
}
pub fn check_eq(a: V, b: V, src: &str) -> Result<(), Ctl> {
    if eq(&a, &b) {
        return Ok(());
    }
    // Obie strony wyglądają wtedy tak samo, więc bez podpowiedzi nie widać, co się różni.
    let hint = if eq_text(&a, &b) { tr("\n    Money and Float are different types: convert one side with to_float or to_money",
        "\n    Money i Float to różne typy: zamień jedną stronę przez to_float albo to_money") } else { "" };
    Err(Ctl::Fail(t!("{}\n    left side:  {}\n    right side: {}{}", "{}\n    lewa strona:  {}\n    prawa strona: {}{}", src, show(&a), show(&b), hint)))
}
// Równość, w której Money i Float o tym samym zapisie są równe.
fn eq_text(a: &V, b: &V) -> bool {
    match (a, b) {
        (V::Dec(m), V::Float(x)) | (V::Float(x), V::Dec(m)) => dec_text(*m, 0, None) == float_text(*x),
        (V::List(x), V::List(y)) => x.len() == y.len() && x.iter().zip(y.iter()).all(|(p, q)| eq_text(p, q)),
        (V::Map(x), V::Map(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| eq_text(v, w))),
        (V::Rec(x), V::Rec(y)) | (V::Var(x), V::Var(y)) => {
            x.n == y.n && x.f.len() == y.f.len() && x.f.iter().all(|(k, v)| y.get(k).is_some_and(|w| eq_text(v, w)))
        }
        _ => eq(a, b),
    }
}
pub fn check_is(a: V, d: &Ty, negd: bool, src: &str) -> Result<(), Ctl> {
    if is(d, &a) == negd {
        return Err(Ctl::Fail(t!("{}\n    value: {}", "{}\n    wartość: {}", src, show(&a))));
    }
    Ok(())
}

// Losowanie danych do testów (mulberry32). Gdy `same` ma wartość, każde losowanie daje właśnie ją.
pub struct Rng {
    seed: u32,
    same: Option<f64>,
    // Ile elementów może mieć lista, której długość wynika z innej wartości. Gdy wyszło więcej, `huge` każe
    // losować jeszcze raz z `small`, czyli z małymi liczbami Int: tablica ma wtedy np. 3 na 4, a nie 7000 na 100.
    most: i64,
    small: bool,
    huge: bool,
}
const MOST: i64 = 100;
const MOST_SMALL: i64 = 5000;
impl Rng {
    pub(crate) fn new(seed: u32) -> Rng {
        Rng { seed, same: None, most: MOST, small: false, huge: false }
    }
    // Przechodzi na małe liczby. false, gdy już są małe.
    fn shrink(&mut self) -> bool {
        let first = !self.small || self.most < MOST_SMALL;
        (self.small, self.most, self.huge) = (true, MOST_SMALL, false);
        first
    }
    pub(crate) fn f(&mut self) -> f64 {
        if let Some(x) = self.same {
            return x;
        }
        self.seed = self.seed.wrapping_add(0x6d2b79f5);
        let mut t = self.seed;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        (t ^ (t >> 14)) as f64 / 4294967296.0
    }
    pub(crate) fn int(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.f() * (hi - lo + 1) as f64).floor() as i64
    }
    pub(crate) fn pick<'a, X>(&mut self, a: &'a [X]) -> &'a X {
        &a[(self.f() * a.len() as f64).floor() as usize]
    }
}
pub(crate) fn hash(s: &str) -> u32 {
    let mut h: u32 = 2166136261;
    for c in s.chars() {
        h = (h ^ c as u32).wrapping_mul(16777619);
    }
    h
}

const STR_POOL: [&str; 11] = [
    "",
    "a",
    "Usługa",
    "Zażółć gęślą jaźń",
    "<script>alert(1)</script>",
    "a&b",
    "\"cudzysłów\"",
    "'",
    " spacja ",
    "FV/2026/0001",
    "1234563218",
];
const CHARS: &str = "abcXYZ019 ąęłśżź<>&\"'/-.@";

thread_local! {
    static CHARV: Vec<char> = CHARS.chars().collect();
}

fn pool_pick(g: &mut Rng) -> String {
    let i = (g.f() * 12.0).floor() as usize;
    if i < STR_POOL.len() { STR_POOL[i].to_string() } else { "x".repeat(201) }
}
fn rand_str(g: &mut Rng, lo: i64, hi: i64) -> String {
    let n = g.int(lo, hi);
    CHARV.with(|cs| (0..n).map(|_| *g.pick(cs)).collect())
}

// Mały generator tekstu z wyrażenia regularnego: znaki, klasy [...], \d, kwantyfikatory {n}, {n,}, {n,m}, ?, *, +.
fn gen_re(re: &str, g: &mut Rng) -> String {
    let r: Vec<char> = re.chars().collect();
    let mut i = 0;
    let mut out = String::new();
    if r.first() == Some(&'^') {
        i += 1;
    }
    while i < r.len() {
        if r[i] == '$' && i == r.len() - 1 {
            break;
        }
        let chars: Vec<char>;
        if r[i] == '[' {
            let j = (i..r.len()).find(|&j| r[j] == ']').unwrap_or(r.len());
            let body = &r[i + 1..j];
            let mut cs = vec![];
            let mut k = 0;
            while k < body.len() {
                if body.get(k + 1) == Some(&'-') && k + 2 < body.len() {
                    for c in body[k] as u32..=body[k + 2] as u32 {
                        cs.extend(char::from_u32(c));
                    }
                    k += 3;
                } else {
                    cs.push(body[k]);
                    k += 1;
                }
            }
            chars = cs;
            i = j + 1;
        } else if r[i] == '\\' {
            let c = r.get(i + 1).copied().unwrap_or('\\');
            chars = if c == 'd' { "0123456789".chars().collect() } else { vec![c] };
            i += 2;
        } else {
            chars = vec![r[i]];
            i += 1;
        }
        let (mut lo, mut hi) = (1i64, 1i64);
        let mut parsed = false;
        if r.get(i) == Some(&'{') {
            let mut j = i + 1;
            let st = j;
            while j < r.len() && r[j].is_ascii_digit() {
                j += 1;
            }
            if j > st {
                let a: i64 = r[st..j].iter().collect::<String>().parse().unwrap();
                let (mut b, mut ok) = (a, true);
                if r.get(j) == Some(&',') {
                    j += 1;
                    let s2 = j;
                    while j < r.len() && r[j].is_ascii_digit() {
                        j += 1;
                    }
                    b = if j > s2 { r[s2..j].iter().collect::<String>().parse().unwrap() } else { a + 3 };
                }
                if r.get(j) == Some(&'}') && ok {
                    lo = a;
                    hi = b;
                    i = j + 1;
                    parsed = true;
                }
            }
        }
        if !parsed {
            match r.get(i) {
                Some('?') => {
                    (lo, hi) = (0, 1);
                    i += 1;
                }
                Some('*') => {
                    (lo, hi) = (0, 4);
                    i += 1;
                }
                Some('+') => {
                    (lo, hi) = (1, 4);
                    i += 1;
                }
                _ => {}
            }
        }
        let n = g.int(lo, hi);
        for _ in 0..n {
            out.push(*g.pick(&chars));
        }
    }
    out
}

pub(crate) fn resolve(d: &T) -> Result<T, Ctl> {
    let mut d = d.clone();
    for _ in 0..20 {
        let next = match &*d {
            Ty::Ref(n, t) => known(n, t)?.clone(),
            Ty::Named(_, t) => t.clone(),
            _ => break,
        };
        d = next;
    }
    Ok(d)
}

fn is_int_f(x: f64) -> bool {
    x.fract() == 0.0
}

// Losowe kwoty mają pełne grosze. Szukanie kontrprzykładu dla proof potrzebuje też ułamków grosza.
pub(crate) static FINE: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
fn fine(x: V, g: &mut Rng) -> R {
    if !FINE.load(core::sync::atomic::Ordering::Relaxed) || g.f() < 0.3 {
        return Ok(x);
    }
    add(x, div(V::Int(g.int(1, 9)), dec_lit(g.pick(&["1000", "1000", "300", "700"])))?)
}

// Liczba, tekst, bajty albo lista według podpowiedzi. None, gdy żadna nie dotyczy tego typu.
fn hinted(d: &Ty, g: &mut Rng, h: &Hints, depth: usize) -> Result<Option<V>, Ctl> {
    Ok(Some(match d {
        Ty::Prim(P::Int) if h.min.is_some() || h.max.is_some() => {
            let lo = h.min.map(|m| m.ceil() + if h.min_ex && is_int_f(m) { 1.0 } else { 0.0 });
            let hi = h.max.map(|m| m.floor() - if h.max_ex && is_int_f(m) { 1.0 } else { 0.0 });
            let wide = if g.small { 3.0 } else { 1000.0 };
            let lo = lo.unwrap_or_else(|| if g.small && hi >= Some(0.0) { 0.0 } else { hi.unwrap() - wide });
            let hi = if g.small { hi.unwrap_or(lo + wide).min(lo + wide) } else { hi.unwrap_or(lo + wide) };
            if lo > hi {
                return terr(String::new());
            }
            let (lo, hi) = (lo as i64, hi as i64);
            V::Int(if g.f() < 0.2 { *g.pick(&[lo, hi]) } else { g.int(lo, hi) })
        }
        Ty::Prim(P::Int) if g.small => V::Int(g.int(0, 4)),
        Ty::Prim(P::Money) if h.min.is_some() || h.max.is_some() => {
            let lo = h.min.unwrap_or_else(|| h.max.unwrap() - 1000.0);
            let hi = h.max.unwrap_or(lo + 1000.0);
            // Skrajna kwota w groszach. Samo m * 100 nie wystarcza, bo 0.07 * 100 to trochę więcej niż 7.
            let edge = |m: f64, ex: bool, step: f64| {
                let c = (m * 100.0 + 0.5).floor();
                let off = c / 100.0 - m;
                (if off * step < 0.0 || ex && off == 0.0 { c + step } else { c }) as i64
            };
            let (lo, hi) = (edge(lo, h.min_ex, 1.0), edge(hi, h.max_ex, -1.0));
            let cents = if g.f() < 0.2 { *g.pick(&[lo, hi]) } else { g.int(lo, hi) };
            fine(div(V::Int(cents), dec_lit("100"))?, g)?
        }
        Ty::Prim(P::Float) if h.min.is_some() || h.max.is_some() => {
            let lo = h.min.unwrap_or_else(|| h.max.unwrap() - 1000.0);
            let hi = h.max.unwrap_or(lo + 1000.0);
            if g.f() < 0.2 {
                return float(*g.pick(&[lo, hi])).map(Some);
            }
            // Bez hi - lo, bo różnica skrajnych granic nie mieści się w f64.
            let t = g.f();
            let x = lo * (1.0 - t) + hi * t;
            // Połowa z trzema cyframi po kropce, żeby kontrprzykład dało się przeczytać.
            if g.f() < 0.5 { float(x)? } else { fround(x, 3)? }
        }
        Ty::Prim(P::String) => {
            if let Some(re) = h.re {
                return Ok(Some(s(&gen_re(re, g))));
            }
            if h.digits {
                let n = match h.len {
                    Some(n) => n,
                    None => g.int(1, 12),
                };
                let t: String = (0..n).map(|_| char::from(b'0' + g.int(0, 9) as u8)).collect();
                return Ok(Some(s(&t)));
            }
            if h.email {
                let mut local: String = rand_str(g, 1, 6).chars().filter(|c| !is_space(*c) && !"@<>&\"'".contains(*c)).collect();
                if local.is_empty() {
                    local = "a".into();
                }
                return Ok(Some(s(&format!("{}@webid.pl", local))));
            }
            if let Some(p) = h.prefix {
                return Ok(Some(s(&format!("{}{}", p, rand_str(g, 0, 12)))));
            }
            if h.len.is_some() || h.minlen.is_some() || h.maxlen.is_some() {
                let lo = h.len.or(h.minlen).unwrap_or(0);
                let hi = h.len.unwrap_or_else(|| h.maxlen.unwrap_or(lo + 12).min(lo + 30));
                return Ok(Some(s(&if g.f() < 0.3 { pool_pick(g) } else { rand_str(g, lo, hi) })));
            }
            return Ok(None);
        }
        Ty::Prim(P::Bytes) if h.len.is_some() || h.minlen.is_some() || h.maxlen.is_some() => {
            let lo = h.len.or(h.minlen).unwrap_or(0);
            let hi = h.len.unwrap_or_else(|| h.maxlen.unwrap_or(lo + 8).min(lo + 8));
            if lo > hi {
                return terr(String::new());
            }
            let n = g.int(lo, hi);
            V::Bytes(Rc::new((0..n).map(|_| g.int(0, 255) as u8).collect()))
        }
        Ty::List(e) if h.len.is_some() || h.minlen.is_some() || h.maxlen.is_some() => {
            let lo = h.len.or(h.minlen).unwrap_or(0);
            let hi = if depth > DEEP { lo } else { h.len.unwrap_or_else(|| h.maxlen.unwrap_or(lo + 3).min(lo + 3)) };
            if lo > hi {
                return terr(String::new());
            }
            let n = g.int(lo, hi);
            gen_items(e, g, n, depth)?
        }
        _ => return Ok(None),
    }))
}

// Elementy listy. Małe liczby są potrzebne tylko tam, gdzie z liczby wynika długość listy, więc nie w środku.
fn gen_items(e: &T, g: &mut Rng, n: i64, depth: usize) -> R {
    let small = std::mem::replace(&mut g.small, false);
    let out: Result<Vec<V>, Ctl> = (0..n).map(|_| gen_val(e, g, depth + 1)).collect();
    g.small = small;
    Ok(list(out?))
}

// Czego warunek na całej wartości chce od jej części: podpowiedzi, gotowej wartości albo czegoś od pól.
#[derive(Default, Clone)]
struct Want {
    h: Hints,
    is: Option<V>,
    fields: Vec<(&'static str, Want)>,
    // Czy jest tu cokolwiek.
    some: bool,
}
impl Want {
    fn field(&self, f: &str) -> Option<&Want> {
        self.fields.iter().find(|(n, _)| *n == f).map(|(_, w)| w)
    }
    fn at_mut(&mut self, path: &[&'static str]) -> &mut Want {
        self.some = true;
        let Some((f, rest)) = path.split_first() else { return self };
        let i = self.fields.iter().position(|(n, _)| n == f).unwrap_or_else(|| {
            self.fields.push((f, Want::default()));
            self.fields.len() - 1
        });
        self.fields[i].1.at_mut(rest)
    }
    // Dopisuje to, czego chce powiązanie, gdy jego prawa strona to `to`. false: nic z niego nie wynika.
    fn add(&mut self, l: &Link, to: V, g: &mut Rng) -> Result<bool, Ctl> {
        if l.len {
            let V::Int(n) = to else { return Ok(false) };
            let n = match l.op { ">" => n.saturating_add(1), "<" => n.saturating_sub(1), _ => n };
            let least = l.op != "<" && l.op != "<=";
            if least && n > g.most {
                g.huge = true;
            }
            if least && n > g.most || !least && n < 0 || l.op == "==" && n < 0 {
                return terr(String::new());
            }
            self.at_mut(l.path).h.narrow(&match l.op {
                "==" => Hints { len: Some(n), ..Default::default() },
                _ if least => Hints { minlen: Some(n), ..Default::default() },
                _ => Hints { maxlen: Some(n), ..Default::default() },
            });
            return Ok(true);
        }
        if l.op == "==" {
            self.at_mut(l.path).is = Some(to);
            return Ok(true);
        }
        let Ok(V::Float(n)) = b_to_float(to) else { return Ok(false) };
        let h = &mut self.at_mut(l.path).h;
        match l.op {
            ">" | ">=" => h.at_least(Some(n), l.op == ">"),
            _ => h.at_most(Some(n), l.op == "<"),
        }
        Ok(true)
    }
}

// Typ pola `f` w rekordzie albo wariancie `x`.
fn field_ty(x: &V, f: &str) -> Option<T> {
    let of = |fs: &Fields| fs.iter().find(|(n, _)| *n == f).map(|(_, t)| t.clone());
    match x {
        V::Rec(o) => match &*lookup(o.n).ok()? {
            Ty::Rec(_, fs) => of(fs),
            _ => None,
        },
        V::Var(o) => of(&*vfields(o.n)?),
        _ => None,
    }
}
fn field_at<'v>(x: &'v V, f: &str) -> Option<&'v V> {
    match x {
        V::Rec(o) | V::Var(o) => o.get(f),
        _ => None,
    }
}

impl Link {
    // Czy wartość spełnia już tę część warunku. Tego, czego nie da się porównać, nie ma co poprawiać.
    fn holds(&self, x: &V, to: &V) -> bool {
        let Some(at) = self.path.iter().try_fold(x, |x, f| field_at(x, f)) else { return true };
        let len;
        let at = if self.len {
            let Ok(n) = b_len(at.clone()) else { return true };
            len = n;
            &len
        } else {
            at
        };
        if self.op == "==" {
            return eq(at, to);
        }
        cmp(at, to).map_or(true, |c| match self.op { ">" => c > 0, ">=" => c >= 0, "<" => c < 0, _ => c <= 0 })
    }
}

// Losuje na nowo część wartości `x`, na którą wskazuje ścieżka. Gdy to pole pola, najpierw tylko je, a gdy wtedy
// nie zgadza się warunek typu po drodze, całe pierwsze pole. None: w wartości nie ma takiego pola.
fn redraw(d: &T, x: V, path: &[&'static str], g: &mut Rng, w: &Want, depth: usize) -> Result<Option<V>, Ctl> {
    let Some((f, rest)) = path.split_first() else { return gen_want(d, g, w, depth).map(Some) };
    let (Some(t), Some(old)) = (field_ty(&x, f), field_at(&x, f).cloned()) else { return Ok(None) };
    let none = Want::default();
    let w = w.field(f).unwrap_or(&none);
    if !rest.is_empty() {
        match redraw(&t, old, rest, g, w, depth + 1).and_then(|y| y.map(|y| conform_s(&t, y, "")).transpose()) {
            Ok(Some(y)) => return with(x, vec![(f, y)]).map(Some),
            Ok(None) => return Ok(None),
            Err(e) if e.misfit() => {}
            Err(e) => return Err(e),
        }
    }
    let y = gen_want(&t, g, w, depth + 1)?;
    with(x, vec![(f, y)]).map(Some)
}

// Wartość typu z warunkami. Warunki typów zagnieżdżonych, np. `Matrix(value.rows == a.rows)`, zbierają się razem.
fn gen_fit(d: &T, g: &mut Rng, w: &Want, depth: usize) -> R {
    let mut fits: Vec<T> = vec![];
    let mut links: Vec<Rc<Vec<Link>>> = vec![];
    let (mut base, mut want) = (d.clone(), w.clone());
    for _ in 0..64 {
        let next = match &*base {
            Ty::Ref(n, t) => known(n, t)?.clone(),
            Ty::Named(_, t) => t.clone(),
            Ty::Refine(t, _, _, h) => {
                want.h.narrow(h);
                links.extend(h.links.clone());
                fits.push(base.clone());
                t.clone()
            }
            _ => break,
        };
        base = next;
    }
    for l in links.iter().flat_map(|l| l.iter()).filter(|l| !l.own) {
        if let Ok(to) = (l.to)(V::Unit) {
            want.add(l, to, g)?;
        }
    }
    let own: Vec<&Link> = links.iter().flat_map(|l| l.iter()).filter(|l| l.own && !l.path.is_empty()).collect();
    let once = |g: &mut Rng| -> R {
        let mut x = gen_want(&base, g, &want, depth)?;
        // Poprawka jednego pola może zepsuć inne powiązanie, więc do skutku, ale najwyżej tyle razy, ile ich jest.
        for _ in 0..=own.len() {
            let mut done = true;
            for l in &own {
                let Ok(to) = (l.to)(x.clone()) else { continue };
                if l.holds(&x, &to) {
                    continue;
                }
                let mut w = want.clone();
                let mut some = false;
                for m in own.iter().filter(|m| m.path[0] == l.path[0]) {
                    if let Ok(to) = (m.to)(x.clone()) {
                        some |= w.add(m, to, g)?;
                    }
                }
                if some {
                    if let Some(y) = redraw(&base, x.clone(), l.path, g, &w, depth)? {
                        (x, done) = (y, false);
                    }
                }
            }
            if done {
                break;
            }
        }
        let x = conform_s(&base, x, "")?;
        for t in fits.iter().rev() {
            let Ty::Refine(_, c, ..) = &**t else { continue };
            if !matches!(c(x.clone())?, V::Bool(true)) {
                return terr(String::new());
            }
        }
        Ok(x)
    };
    let (same, small, most) = (g.same, g.small, g.most);
    let (mut out, mut huge) = (None, false);
    // Gdy czegoś chce typ na zewnątrz, to on próbuje dalej.
    for _ in 0..if w.some { 20 } else { 2000 } {
        match once(g) {
            Ok(x) => {
                out = Some(x);
                break;
            }
            Err(e) if e.misfit() => {}
            Err(e) => return Err(e),
        }
        huge |= g.huge;
        if g.huge && own.is_empty() && g.most < MOST_SMALL {
            break;
        }
        // Wartość skrajna nie spełnia warunku, więc dalej losowe.
        if !(g.huge && g.shrink()) {
            g.same = None;
        }
        g.huge = false;
    }
    (g.small, g.most) = (small, most);
    if let Some(x) = out {
        g.same = same;
        return Ok(x);
    }
    g.huge = huge;
    terr(t!("property: no random value of type {} was found", "property: nie udało się wylosować wartości typu {}", tname(d)))
}

// Typ, który zawiera sam siebie (drzewo, komentarz z odpowiedziami), mógłby się losować bez końca.
// Poniżej DEEP poziomów lista jest więc pusta, a z wariantów zostają te, które kończą się najszybciej.
const DEEP: usize = 6;

fn gen_len(g: &mut Rng, depth: usize) -> i64 {
    g.int(0, if depth > DEEP { 0 } else if depth > 3 { 1 } else { 4 })
}

fn gen_alt(a: &[T], g: &mut Rng, depth: usize) -> T {
    let near = |k: usize| a.iter().filter(|t| ends_in(t, k)).cloned().collect::<Vec<T>>();
    match (depth > DEEP).then(|| (0..8).map(near).find(|a| !a.is_empty())).flatten() {
        Some(a) => g.pick(&a).clone(),
        None => g.pick(a).clone(),
    }
}

// Czy typ ma wartość, która zagnieżdża się najwyżej k razy.
fn ends_in(d: &T, k: usize) -> bool {
    let all = |fs: &Fields| k > 0 && fs.iter().all(|(_, t)| ends_in(t, k - 1));
    match resolve(d).as_deref() {
        Ok(Ty::Rec(_, fs)) => all(fs),
        Ok(Ty::Var(n)) => vfields(n).is_none_or(|fs| all(&fs)),
        Ok(Ty::Union(a)) => a.iter().any(|t| ends_in(t, k)),
        Ok(Ty::Refine(b, _, _, h)) => match resolve(b).as_deref() {
            Ok(Ty::List(e)) if h.len.or(h.minlen).unwrap_or(0) > 0 => k > 0 && ends_in(e, k - 1),
            _ => ends_in(b, k),
        },
        _ => true,
    }
}

pub fn gen_val(d: &T, g: &mut Rng, depth: usize) -> R {
    gen_want(d, g, &Want::default(), depth)
}

fn gen_want(d: &T, g: &mut Rng, w: &Want, depth: usize) -> R {
    // Typ bez żadnej skończonej wartości, np. rekord z polem tego samego typu.
    if depth > 64 {
        return terr(t!("property: cannot make a random value of type {}", "property: nie da się wylosować wartości typu {}", tname(d)));
    }
    if let Some(x) = &w.is {
        return conform_s(d, x.clone(), "");
    }
    if let Some(x) = hinted(d, g, &w.h, depth)? {
        return Ok(x);
    }
    match &**d {
        Ty::Prim(p) => Ok(match p {
            P::Int => V::Int(if g.f() < 0.3 { *g.pick(&[0, 1, -1, 2, 7, 42, 100, 2026]) } else { g.int(-1000, 10000) }),
            P::Money => {
                let x = if g.f() < 0.3 {
                    dec_lit(g.pick(&["0", "0.01", "-1", "1", "33.33", "-33.33", "100", "999999.99"]))
                } else {
                    div(V::Int(g.int(-10000, 1000000)), dec_lit("100"))?
                };
                fine(x, g)?
            }
            P::Float => {
                if g.f() < 0.3 {
                    float_lit(g.pick(&["0", "0.1", "-1", "0.5", "1", "100", "1e21", "0.0000001"]))
                } else {
                    V::Float(g.int(-1000000, 1000000) as f64 / 1000.0)
                }
            }
            P::Bytes => {
                let n = g.int(0, 8);
                V::Bytes(Rc::new((0..n).map(|_| g.int(0, 255) as u8).collect()))
            }
            P::String => s(&if g.f() < 0.5 { pool_pick(g) } else { rand_str(g, 0, 12) }),
            P::Bool => V::Bool(g.f() < 0.5),
            P::Html => {
                let mut o = String::new();
                esc_into(&mut o, &rand_str(g, 0, 12));
                V::Html(Str::new(&o))
            }
            P::Date => {
                let (y, m) = (g.int(2000, 2030), g.int(1, 12));
                mkdate(y, m, g.int(1, 28))
            }
            P::DateTime => {
                let (y, m) = (g.int(2000, 2030), g.int(1, 12));
                let (d, h, mi) = (g.int(1, 28), g.int(0, 23), g.int(0, 59));
                mkdt(y, m, d, h, mi, g.int(0, 59))
            }
        }),
        Ty::List(e) => {
            let n = gen_len(g, depth);
            gen_items(e, g, n, depth)
        }
        Ty::Map(k, e) => {
            let n = gen_len(g, depth);
            let mut m = MapV::default();
            for _ in 0..n {
                let k = gen_val(k, g, depth + 1)?;
                m.put(k, gen_val(e, g, depth + 1)?);
            }
            Ok(V::Map(Rc::new(m)))
        }
        Ty::Ref(n, t) => gen_want(known(n, t)?, g, w, depth),
        Ty::Named(_, t) => gen_want(t, g, w, depth),
        Ty::Rec(n, fs) => mk(n, gen_fields(fs, g, w, depth)?),
        Ty::Var(n) => match vfields(n) {
            Some(fs) => mkv(n, gen_fields(&fs, g, w, depth)?),
            None => Ok(vsing(n)),
        },
        Ty::Union(a) => gen_want(&gen_alt(a, g, depth), g, w, depth),
        Ty::Refine(..) => gen_fit(d, g, w, depth),
        d => terr(t!("property: cannot make a random value of type {}", "property: nie da się wylosować wartości typu {}", tname(d))),
    }
}

fn gen_fields(fs: &Fields, g: &mut Rng, w: &Want, depth: usize) -> Result<Vec<(&'static str, V)>, Ctl> {
    let none = Want::default();
    fs.iter().map(|(f, t)| Ok((*f, gen_want(t, g, w.field(f).unwrap_or(&none), depth + 1)?))).collect()
}

// Zasoby z sowa.toml. Zasób powstaje, gdy program albo test o niego pyta: otwarcie bazy trwa
// dłużej niż większość testów, a każdy przypadek property dostaje świeże zasoby.
#[derive(Clone)]
pub struct Res {
    spec: Rc<Vec<(&'static str, Spec)>>,
    // Bazy i pliki, które już powstały: program z run_main dostaje te same co kroki testu.
    made: Rc<RefCell<Vec<(&'static str, V)>>>,
}
impl Res {
    pub(crate) fn new(spec: &Rc<Vec<(&'static str, Spec)>>) -> Res {
        Res { spec: spec.clone(), made: Rc::default() }
    }
}

pub fn res(r: &Res, n: &str) -> R {
    let Some((k, sp)) = r.spec.iter().find(|(k, _)| *k == n) else { return Ok(V::Unit) };
    if !matches!(sp.ty, "Db" | "DbRead" | "Files" | "ExecutableFiles") {
        return (sp.mk)(sp);
    }
    if let Some((_, x)) = r.made.borrow().iter().find(|(m, _)| m == k) {
        return Ok(x.clone());
    }
    let x = (sp.mk)(sp)?;
    r.made.borrow_mut().push((k, x.clone()));
    Ok(x)
}

// Nazwa i typ i-tego parametru testu, gdy wcześniejsze mają już wartości. None za ostatnim.
pub type Gens = &'static dyn Fn(usize, &[V]) -> Option<(&'static str, T)>;

// Wartości parametrów jednego przypadku. Dla `hi: Int(value > lo)` pechowe lo może nie zostawić miejsca
// na hi, więc wtedy losujemy od pierwszego parametru.
pub(crate) fn gen_case(gens: Gens, g: &mut Rng, vals: &mut Vec<(&'static str, V)>, p: &mut Vec<V>) -> Result<(), Ctl> {
    let mut tries = 0;
    (g.small, g.most, g.huge) = (false, MOST, false);
    while let Some((n, d)) = gens(p.len(), p) {
        match gen_val(&d, g, 0) {
            Ok(x) => {
                vals.push((n, x.clone()));
                p.push(x);
            }
            // Dla `values: List<Int>(len(value) == rows)` wcześniejsze rows musi być małe.
            Err(_) if g.huge && g.shrink() => {
                vals.clear();
                p.clear();
            }
            Err(_) if !p.is_empty() && tries < 20 => {
                tries += 1;
                g.same = None;
                vals.clear();
                p.clear();
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

// kind: "example", "property", "proof", "test", "result" (warunek wyniku funkcji) albo "doc" (blok sowa z docs/).
// Dla "result" run zwraca to, co hit.
pub struct Test {
    pub kind: &'static str,
    pub fname: &'static str,
    pub file: &'static str,
    pub line: usize,
    pub src: &'static str,
    pub gens: Option<Gens>,
    pub run: &'static dyn Fn(&Res, &[V]) -> R,
}

// Czy wynik funkcji podlega warunkowi. W `-> Nip | InvalidNip` warunek ma tylko Nip.
pub fn hit(t: &T, v: V) -> R {
    fn on(t: &T, v: &V) -> Result<bool, Ctl> {
        Ok(match &*resolve(t)? {
            Ty::Refine(b, ..) => is(b, v),
            Ty::Union(a) => {
                for t in a {
                    if on(t, v)? {
                        return Ok(true);
                    }
                }
                false
            }
            _ => false,
        })
    }
    Ok(V::Bool(on(t, &v)?))
}

pub(crate) fn explain(e: &Ctl) -> String {
    match &e.0.why {
        Why::Fail(m) => m.clone(),
        Why::Ret(v) | Why::Tried(v) => t!("try: the result is the error {}", "try: wynik to błąd {}", show(v)),
        Why::Type(m) => t!("program error: {}", "błąd programu: {}", m),
        Why::Db(m) => t!("error: SQLiteError: {}", "błąd: SQLiteError: {}", m),
        Why::Exit(n) => t!("terminal.exit({}) outside a program", "terminal.exit({}) poza programem", n),
    }
}

// Błąd, który kończy program albo żądanie. Z `sowa run` ma miejsce, dane i drogę do main, w układzie takim
// jak niezdany test.
pub(crate) fn report(e: &Ctl, hide: &Hidden) -> String {
    let m = hide.cut(&explain(e));
    let Some(t) = &e.0.trace else { return if m.starts_with(tr("error", "błąd")) || m.starts_with(tr("program error", "błąd")) { m } else { t!("program error: {}", "błąd programu: {}", m) } };
    let at = t.stops[0].0;
    let place = format!("{}:{}: ", at.file, at.line);
    let mut m = m.as_str();
    // Miejsce jest już na początku.
    for p in [tr("program error: ", "błąd programu: "), tr("error: ", "błąd: "), &place] {
        m = m.strip_prefix(p).unwrap_or(m);
    }
    let mut out = t!("ERROR {}{}", "BŁĄD {}{}", place, m.replace('\n', "\n    "));
    if !at.code.is_empty() {
        let _ = write!(out, "\n    {}", at.code);
    }
    let _ = write!(out, "\n    {}", at.func);
    if let Some(args) = &t.args {
        out.push('(');
        for (i, (name, x)) in args.iter().enumerate() {
            let _ = write!(out, "{}{}", if i > 0 { ", " } else { "" }, name);
            // Uprawnienie nie jest daną, więc ma tylko nazwę.
            if let Some(x) = x {
                out.push_str(" = ");
                let end = out.len() + 300;
                brief(&mut out, end, x, hide);
            }
        }
        out.push(')');
    }
    for (i, (s, n)) in t.stops.iter().enumerate().skip(1) {
        if i == STOPS && t.cut > 0 {
            let _ = write!(out, "{}", t!("\n    … (calls left out: {})", "\n    … (pominięte wywołania: {})", t.cut));
        }
        let _ = write!(out, "{}", t!("\n    from {}, {}:{}", "\n    z {}, {}:{}", s.func, s.file, s.line));
        if *n > 1 {
            let _ = write!(out, "{}", t!(" ({} times)", " ({} razy)", n));
        }
    }
    out
}

// Liczby poza zakresem przerywają program, ale proof o nich nie mówi.
pub(crate) fn too_big(e: &Ctl) -> bool {
    matches!(&e.0.why, Why::Type(m) if m.contains(tr("out of range", "poza zakresem")))
}

// Stała programu, liczona przy pierwszym użyciu. Kod Sowy działa tylko w wątku z on_stack, więc nie
// potrzebuje thread_local!, które dodaje kod do każdego użycia.
pub struct Konst<X: 'static> {
    cell: OnceCell<X>,
    init: fn() -> X,
}
unsafe impl<X> Sync for Konst<X> {}
impl<X> Konst<X> {
    pub const fn new(init: fn() -> X) -> Konst<X> {
        Konst { cell: OnceCell::new(), init }
    }
    #[inline]
    pub fn get(&'static self) -> &'static X {
        match self.cell.get() {
            Some(x) => x,
            None => self.first(),
        }
    }
    #[cold]
    #[inline(never)]
    fn first(&'static self) -> &'static X {
        self.cell.get_or_init(self.init)
    }
}

// Przepełniony stos w programie po rustc: wypisuje to, co czeka w buforze, i ten sam komunikat co `sowa run`. Obsługa
// z `std` tego nie robi, a o stosach zadań i żądań nie wie. W mini robi to samo ministd.rs.
#[cfg(all(not(sowa_mini), unix))]
mod overflow {
    use super::*;
    use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    use std::ffi::c_void;
    #[cfg(target_os = "macos")]
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Action {
        run: usize,
        mask: u32,
        flags: c_int,
    }
    #[cfg(not(target_os = "macos"))]
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Action {
        run: usize,
        mask: [u64; 16],
        flags: c_int,
        restorer: usize,
    }
    // SA_ONSTACK | SA_SIGINFO, sygnały SIGBUS i SIGSEGV i miejsce si_addr w siginfo_t, w słowach.
    #[cfg(target_os = "macos")]
    const HOW: (c_int, [c_int; 2], usize) = (0x41, [10, 11], 3);
    #[cfg(not(target_os = "macos"))]
    const HOW: (c_int, [c_int; 2], usize) = (0x0800_0004, [7, 11], 2);
    unsafe extern "C" {
        fn write(fd: c_int, from: *const c_void, n: usize) -> isize;
        fn _exit(code: c_int) -> !;
        fn sigaction(sig: c_int, new: *const Action, old: *mut Action) -> c_int;
        fn pthread_self() -> *mut c_void;
    }
    // Początek stosu, na którym program teraz pracuje. Strefa ochronna leży tuż pod nim albo tuż nad nim.
    static LOW: AtomicUsize = AtomicUsize::new(0);
    const NEAR: usize = 64 << 10;
    static mut BEFORE: [Option<Action>; 2] = [None; 2];

    // Zmienia stos na czas pracy zadania i oddaje poprzedni.
    pub fn stack(low: usize) -> usize {
        LOW.swap(low, Relaxed)
    }

    extern "C" fn on_fault(sig: c_int, info: *const usize, _: *const u8) {
        // SAFETY: w obsłudze sygnału wolno wołać write, _exit i sigaction, a bufor wyjścia jest cały w pamięci.
        unsafe {
            let (at, low) = (*info.add(HOW.2), LOW.load(Relaxed));
            if low > 0 && at >= low - NEAR && at < low + NEAR {
                out_dump(|b| _ = write(1, b.as_ptr().cast(), b.len()));
                let text = tr("program error: recursion is too deep\n", "błąd programu: zbyt głęboka rekurencja\n");
                write(2, text.as_ptr().cast(), text.len());
                _exit(1);
            }
            // Inny błąd: ta sama instrukcja trafi jeszcze raz na poprzednią obsługę.
            if let Some(a) = &(*(&raw const BEFORE))[(sig == HOW.1[1]) as usize] {
                sigaction(sig, a, std::ptr::null_mut());
            }
        }
    }

    #[cfg(target_os = "macos")]
    fn lowest() -> usize {
        unsafe extern "C" {
            fn pthread_get_stackaddr_np(t: *mut c_void) -> usize;
            fn pthread_get_stacksize_np(t: *mut c_void) -> usize;
        }
        // SAFETY: funkcje systemu, które pytają o ten wątek.
        unsafe { pthread_get_stackaddr_np(pthread_self()) - pthread_get_stacksize_np(pthread_self()) }
    }
    // 0: system nie powiedział, gdzie jest stos, więc zostaje obsługa z `std`.
    #[cfg(not(target_os = "macos"))]
    fn lowest() -> usize {
        unsafe extern "C" {
            fn pthread_getattr_np(t: *mut c_void, a: *mut c_void) -> c_int;
            fn pthread_attr_getstack(a: *const c_void, low: *mut usize, size: *mut usize) -> c_int;
            fn pthread_attr_destroy(a: *mut c_void) -> c_int;
        }
        let (mut a, mut low, mut size) = ([0u64; 16], 0, 0);
        let attr = a.as_mut_ptr() as *mut c_void;
        // SAFETY: pthread_attr_t ma najwyżej 64 bajty, a destroy zwalnia to, co wypełniło getattr.
        unsafe {
            if pthread_getattr_np(pthread_self(), attr) == 0 {
                pthread_attr_getstack(attr, &mut low, &mut size);
                pthread_attr_destroy(attr);
            }
        }
        low
    }

    // Woła to wątek programu, raz, zanim program ruszy. Własny stos na obsługę sygnału dał mu już `std`.
    pub fn catch() {
        stack(lowest());
        // Obsługa sygnału nie może szukać zmiennej SOWA_LANG, więc język musi być znany wcześniej.
        pl();
        // SAFETY: zera to poprawne Action, a BEFORE czyta dopiero obsługa sygnału.
        unsafe {
            for (i, sig) in HOW.1.into_iter().enumerate() {
                let mut a: Action = core::mem::zeroed();
                (a.run, a.flags) = (on_fault as *const () as usize, HOW.0);
                let mut old: Action = core::mem::zeroed();
                if sigaction(sig, &a, &mut old) == 0 {
                    (*(&raw mut BEFORE))[i] = Some(old);
                }
            }
        }
    }
}

// Stos taki jak w `sowa run`: rekurencja, która tam działa, działa też tutaj. System przydziela
// pamięć stosu dopiero przy użyciu. `abort`: program skompilowany bez rozwijania stosu kończyłby się
// przy panice sygnałem, a nie kodem 101. WebAssembly nie ma wątków, a rozmiar stosu podaje linker (rust.rs).
#[cfg(not(sowa_mini))]
pub fn on_stack(abort: bool, go: impl FnOnce() + Send + 'static) {
    if abort {
        std::panic::set_hook(Box::new(|p| {
            eprintln!("{}", p);
            std::process::exit(101)
        }));
    }
    // Element, na którym wątek z par::back spanikował, liczy potem wątek serwera i to on wypisuje komunikat.
    #[cfg(sowa_back)]
    {
        let usual = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |p| {
            if region() == 0 {
                usual(p);
            }
        }));
    }
    #[cfg(target_family = "wasm")]
    go();
    #[cfg(not(target_family = "wasm"))]
    if !on_thread(go) {
        std::process::exit(101);
    }
}
// false: program skończył się paniką.
#[cfg(not(any(sowa_mini, target_family = "wasm")))]
fn on_thread(go: impl FnOnce() + Send + 'static) -> bool {
    let stack = std::thread::Builder::new().stack_size(512 << 20);
    let go = || {
        #[cfg(unix)]
        overflow::catch();
        go()
    };
    // Na iPhonie główny wątek prowadzi system (moduł phone), więc program działa w nim. Duży stos daje mu linker.
    #[cfg(target_os = "macos")]
    if on_iphone() {
        go();
        return true;
    }
    // Okno potrzebuje głównego wątku, więc czeka on w main_thread::serve, a nie od razu w join.
    #[cfg(target_os = "macos")]
    if let Some(work) = main_thread::work() {
        let program = stack.spawn(move || {
            let _work = work;
            go()
        });
        main_thread::serve();
        return program.unwrap().join().is_ok();
    }
    stack.spawn(go).unwrap().join().is_ok()
}
// Z ministd.rs program działa w głównym wątku, a rozmiar stosu podaje linker (rust.rs).
#[cfg(sowa_mini)]
pub fn on_stack(_: bool, go: impl FnOnce()) {
    go()
}

// Program: zasoby z [resources] według nazw parametrów main.
pub fn run_main(main: &dyn Fn(&Res) -> R, spec: Vec<(&'static str, Spec)>) {
    #[cfg(sowa_mini)]
    std::on_overflow(out_rescue);
    limits::start();
    pools_on();
    par::base();
    let r = main(&Res::new(&Rc::new(spec)));
    out_flush();
    limits::done();
    if let Err(e) = r {
        eprintln!("{}", report(&e, &Hidden::default()));
        std::process::exit(1);
    }
}

// run_main programu z zasobem Window.
#[cfg(target_os = "macos")]
pub fn run_window(main: &dyn Fn(&Res) -> R, spec: Vec<(&'static str, Spec)>) {
    let spec = Cell::new(Some(spec));
    mac::launch(&|| run_main(main, spec.take().unwrap_or_default()))
}
#[cfg(not(target_os = "macos"))]
pub use run_main as run_window;

// Funkcje programu wołane z JavaScriptu (codegen_rs/js.rs i load w sowa.js). Argumenty to linie, każda z JSON-em.
#[cfg(target_family = "wasm")]
pub mod js {
    use super::*;

    #[link(wasm_import_module = "sowa")]
    unsafe extern "C" {
        fn answer(text: *const u8, len: usize);
    }

    // Kolejne argumenty i nazwa parametru, do którego argument nie pasuje.
    pub struct Args<'a>(core::str::Lines<'a>, Option<&'static str>);
    impl Args<'_> {
        // Sprawdza też warunki z typu, więc błąd stąd to zawsze argument ze strony, a nie argument, który funkcja
        // podała innej funkcji.
        pub fn next(&mut self, t: &Ty, function: &str, name: &'static str) -> R {
            let x = self.read(t, function, name);
            if x.is_err() {
                self.1 = Some(name);
            }
            x
        }

        // Pusta linia to brak argumentu albo undefined.
        fn read(&mut self, t: &Ty, function: &str, name: &str) -> R {
            let what = t!("{}: parameter {}", "{}: parametr {}", function, name);
            let text = self.0.next().unwrap_or("");
            if text.is_empty() {
                return terr(t!("{}: no value", "{}: brak wartości", what));
            }
            from_text(t, text, JSON_DEPTH).or_else(|e| {
                let m = explain(&e);
                terr(format!("{}: {}", what, m.strip_prefix(tr("program error: ", "błąd programu: ")).unwrap_or(&m)))
            })
        }
    }

    // Liczba w JavaScripcie ma ok. 16 cyfr, więc w większej kwocie zgubiłaby grosze.
    fn exact(x: &V) -> Result<(), Ctl> {
        match x {
            V::Dec(m) if m.unsigned_abs() > MAX_SAFE as u128 * (S as u128 / 100) => {
                terr(t!("the amount {} is too large for JavaScript", "kwota {} jest za duża dla JavaScriptu", show(x)))
            }
            V::List(xs) => xs.iter().try_for_each(exact),
            V::Map(m) => m.iter().try_for_each(|(_, v)| exact(v)),
            V::Rec(r) | V::Var(r) => r.f.iter().try_for_each(|(_, v)| exact(v)),
            _ => Ok(()),
        }
    }

    // Oddaje stronie JSON wyniku (0), treść błędu (1) albo nazwę parametru i w następnej linii treść błędu (2).
    pub fn call(len: usize, types: fn(), f: impl FnOnce(&mut Args) -> R) -> i32 {
        static STARTED: std::sync::Once = std::sync::Once::new();
        STARTED.call_once(|| {
            std::panic::set_hook(Box::new(|p| {
                eprintln!("{}", p);
                std::process::exit(101)
            }));
            pools_on();
            par::base();
            types();
        });
        let text = String::from_utf8(page::taken(len)).unwrap();
        let mut args = Args(text.lines(), None);
        let r = f(&mut args).and_then(|x| {
            exact(&x)?;
            json(&x)
        });
        let (text, code) = match r {
            Ok(text) => (text, 0),
            Err(e) => match args.1 {
                Some(name) => (format!("{}\n{}", name, report(&e, &Hidden::default())), 2),
                None => (report(&e, &Hidden::default()), 1),
            },
        };
        // SAFETY: sowa.js czyta ten kawałek pamięci tylko w czasie wywołania.
        unsafe { answer(text.as_ptr(), text.len()) };
        code
    }
}

// Limity z [program] w sowa.toml; 0: bez limitu. Woła to program przed run_main.
pub fn program_limits(seconds: u32, memory_mb: u32, request_seconds: u32) {
    limits::set(seconds, memory_mb, request_seconds);
}

// `processes` (0: jeden), `log = false` i `max_body_mb` (0: domyślne) z sowa.toml, gdy któreś z nich stoi przy serwerze.
// Program woła to na samym początku, bo stąd wychodzi już kilka procesów, a dzielić się wolno tylko, póki nie ma wątków.
pub fn server_setup(processes: u32, quiet: bool, body_mb: u32) {
    #[cfg(not(any(sowa_mini, target_family = "wasm")))]
    {
        QUIET.store(quiet, std::sync::atomic::Ordering::Relaxed);
        if body_mb > 0 {
            MAX_BODY.store((body_mb as usize) << 20, std::sync::atomic::Ordering::Relaxed);
        }
        processes::start(processes);
    }
    #[cfg(any(sowa_mini, target_family = "wasm"))]
    let _ = (processes, quiet, body_mb);
}

// Czas i pamięć programu (max_seconds i max_memory_mb). Pilnuje ich osobny wątek, który powstaje tylko, gdy
// jest jakiś limit: program nie ma przez to ani jednego dodatkowego sprawdzenia, a alokator jest ten sam.
// Wątek-strażnik niczego nie przydziela i nie dotyka danych programu. W WebAssembly limitów nie ma.
#[cfg(target_family = "wasm")]
pub mod limits {
    #[derive(Clone, Copy)]
    pub struct Limit {
        pub value: u32,
        pub from: &'static str,
    }
    pub fn set(_: u32, _: u32, _: u32) {}
    pub fn start() {}
    pub fn done() {}
    pub fn busy(_: bool) {}
    pub fn request_limit() -> Option<Limit> {
        None
    }
}
#[cfg(not(target_family = "wasm"))]
pub mod limits {
    use super::*;
    use core::ffi::{c_char, c_long, c_void, CStr};
    use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::SeqCst};

    unsafe extern "C" {
        fn getenv(name: *const c_char) -> *const c_char;
        fn write(fd: c_int, from: *const std::ffi::c_void, n: usize) -> isize;
        fn _exit(code: c_int) -> !;
        fn signal(sig: c_int, on: usize) -> usize;
        fn clock_gettime(id: c_int, to: *mut [i64; 2]) -> c_int;
        fn pthread_self() -> *mut c_void;
        // Bezpośrednio, bo say woła to także w obsłudze sygnału, gdzie nie wolno wołać dlsym.
        #[cfg(target_os = "linux")]
        fn poll(fds: *mut Poll, n: std::ffi::c_ulong, ms: c_int) -> c_int;
        #[cfg(not(target_os = "linux"))]
        fn poll(fds: *mut Poll, n: u32, ms: c_int) -> c_int;
    }
    // Funkcje samego strażnika na macOS są szukane dopiero przy wywołaniu. Każdy symbol przywiązany przy
    // ładowaniu programu wydłuża jego start o kilka mikrosekund, także gdy limitów nie ma.
    macro_rules! guard_only {
        ($(fn $name:ident($($a:ident: $t:ty),*) -> $r:ty;)*) => {
            #[cfg(not(target_os = "macos"))]
            unsafe extern "C" {
                $(fn $name($($a: $t),*) -> $r;)*
            }
            $(
                #[cfg(target_os = "macos")]
                unsafe fn $name($($a: $t),*) -> $r {
                    unsafe extern "C" {
                        fn dlsym(handle: *mut u8, name: *const c_char) -> *mut u8;
                    }
                    // SAFETY: funkcja z libSystem o tej nazwie i sygnaturze; -2 to RTLD_DEFAULT.
                    unsafe {
                        let found = dlsym(-2isize as *mut u8, concat!(stringify!($name), "\0").as_ptr().cast());
                        let found: unsafe extern "C" fn($($t),*) -> $r = core::mem::transmute(found);
                        found($($a),*)
                    }
                }
            )*
        };
    }
    guard_only! {
        fn nanosleep(want: *const [i64; 2], left: *mut [i64; 2]) -> c_int;
        fn pthread_create(t: *mut usize, attr: *const c_void, f: extern "C" fn(*mut c_void) -> *mut c_void, x: *mut c_void) -> c_int;
        fn pthread_kill(t: *mut c_void, sig: c_int) -> c_int;
        fn pthread_sigmask(how: c_int, new: *const [u64; 32], old: *mut [u64; 32]) -> c_int;
        fn sigfillset(set: *mut [u64; 32]) -> c_int;
    }
    #[repr(C)]
    struct Poll {
        fd: c_int,
        events: i16,
        got: i16,
    }

    const MAC: bool = cfg!(target_os = "macos");
    // Sygnał SIGUSR2: strażnik prosi nim wątek programu, żeby wypisał to, co ma w buforze, i skończył.
    const STOP: c_int = if MAC { 31 } else { 12 };
    const MB: u64 = 1 << 20;
    const SECOND: u64 = 1_000_000_000;

    // Z [program] w sowa.toml.
    static SECONDS: AtomicU32 = AtomicU32::new(0);
    static MEMORY: AtomicU32 = AtomicU32::new(0);
    static REQUEST: AtomicU32 = AtomicU32::new(0);
    pub fn set(seconds: u32, memory_mb: u32, request_seconds: u32) {
        SECONDS.store(seconds, SeqCst);
        MEMORY.store(memory_mb, SeqCst);
        REQUEST.store(request_seconds, SeqCst);
    }

    // Obowiązujący limit i to, skąd jest: do komunikatu.
    #[derive(Clone, Copy)]
    pub struct Limit {
        pub value: u32,
        pub from: &'static str,
    }

    // Gospodarz podaje limit zmienną środowiska. Obowiązuje mniejsza wartość, więc autor programu nie może
    // limitu podnieść. Zła wartość zmiennej to odmowa startu, a nie brak limitu.
    fn limit(own: &AtomicU32, env: &'static CStr, key: &'static str) -> Option<Limit> {
        let own = own.load(SeqCst);
        let own = (own > 0).then_some(Limit { value: own, from: key });
        // SAFETY: nazwa kończy się zerem, a program nie zmienia zmiennych środowiska.
        let text = unsafe {
            let at = getenv(env.as_ptr());
            if at.is_null() {
                return own;
            }
            CStr::from_ptr(at)
        };
        let env = env.to_str().unwrap_or("");
        let value = text.to_str().ok().filter(|t| t.bytes().all(|b| b.is_ascii_digit())).and_then(|t| t.parse::<u32>().ok());
        let Some(value) = value.filter(|n| (1..=1_000_000_000).contains(n)) else {
            refuse(&t!("{}: expected a whole number from 1 to 1000000000, found {:?}", "{}: oczekiwano liczby całkowitej od 1 do 1000000000, a jest {:?}", env, text.to_string_lossy()))
        };
        match own {
            Some(own) if own.value <= value => Some(own),
            _ => Some(Limit { value, from: env }),
        }
    }

    fn refuse(why: &str) -> ! {
        eprintln!("{}", t!("[sowa] {}; the program did not start", "[sowa] {}; program się nie uruchomił", why));
        std::process::exit(1)
    }

    // Limit jednego żądania w serwerze.
    static mut PER_REQUEST: Option<Limit> = None;
    #[cfg(not(sowa_mini))]
    pub fn request_limit() -> Option<Limit> {
        // SAFETY: pisze tylko start, zanim ruszy kod programu.
        unsafe { *(&raw const PER_REQUEST) }
    }
    // Od kiedy program liczy bez przerwy odpowiedź na żądanie. 0: serwer czeka na żądania albo na sieć.
    static BUSY: AtomicU64 = AtomicU64::new(0);
    // Tylko gdy jest limit żądania.
    #[cfg(not(sowa_mini))]
    pub fn busy(yes: bool) {
        BUSY.store(if yes { now() } else { 0 }, SeqCst);
    }

    struct Watch {
        // Chwila końca w ns (u64::MAX: bez limitu czasu) i komunikat.
        until: u64,
        late: &'static str,
        // Ile ns bez przerwy może liczyć jedno żądanie (0: bez limitu) i komunikat.
        each: u64,
        stuck: &'static str,
        // Bajty (0: bez limitu pamięci) i komunikat.
        most: u64,
        full: &'static str,
        meter: Option<Meter>,
        program: usize,
    }

    static DONE: AtomicBool = AtomicBool::new(false);
    // Komunikat i kod dla tego, kto kończy program: wątek programu w on_stop albo strażnik.
    static WHY: AtomicUsize = AtomicUsize::new(0);
    static CODE: AtomicU32 = AtomicU32::new(0);

    // Zaczyna pilnować. Woła to run_main w wątku, w którym działa program.
    pub fn start() {
        let time = limit(&SECONDS, c"SOWA_MAX_SECONDS", tr("max_seconds in sowa.toml", "max_seconds w sowa.toml"));
        let memory = limit(&MEMORY, c"SOWA_MAX_MEMORY_MB", tr("max_memory_mb in sowa.toml", "max_memory_mb w sowa.toml"));
        let request = limit(&REQUEST, c"SOWA_MAX_REQUEST_SECONDS", tr("max_request_seconds in sowa.toml", "max_request_seconds w sowa.toml"));
        // SAFETY: nic jeszcze tego nie czyta.
        unsafe { *(&raw mut PER_REQUEST) = request };
        if time.is_none() && memory.is_none() && request.is_none() {
            return;
        }
        let mut w = Watch { until: u64::MAX, late: "", each: 0, stuck: "", most: 0, full: "", meter: None, program: 0 };
        if let Some(l) = time {
            w.until = now() + l.value as u64 * SECOND;
            w.late = t!("[sowa] the program ran longer than {} s ({})\n", "[sowa] program działał dłużej niż {} s ({})\n", l.value, l.from).leak();
        }
        if let Some(l) = request {
            w.each = l.value as u64 * SECOND;
            w.stuck = t!("[sowa] a request kept computing longer than {} s ({}); the server stops\n",
                "[sowa] żądanie liczyło bez przerwy dłużej niż {} s ({}); serwer kończy pracę\n", l.value, l.from).leak();
        }
        if let Some(l) = memory {
            w.most = l.value as u64 * MB;
            w.full = t!("[sowa] the program used more than {} MB of memory ({})\n", "[sowa] program zajął więcej niż {} MB pamięci ({})\n", l.value, l.from).leak();
            w.meter = Meter::new();
            if w.meter.as_ref().and_then(|m| m.used()).is_none() {
                refuse(tr("memory cannot be measured, so its limit cannot be enforced", "nie da się zmierzyć pamięci, więc nie da się pilnować jej limitu"));
            }
        }
        // SAFETY: Watch żyje do końca programu. Strażnik dziedziczy maskę sygnałów, więc na czas jego
        // tworzenia są zablokowane i wszystkie trafiają, jak dotąd, do wątków programu.
        unsafe {
            w.program = pthread_self() as usize;
            signal(STOP, on_stop as extern "C" fn(c_int) as usize);
            let (mut all, mut before) = ([0; 32], [0; 32]);
            sigfillset(&mut all);
            let (block, restore) = if MAC { (1, 3) } else { (0, 2) };
            pthread_sigmask(block, &all, &mut before);
            let mut t = 0;
            let w = Box::into_raw(Box::new(w)) as *mut c_void;
            let failed = pthread_create(&mut t, std::ptr::null(), watch, w) != 0;
            pthread_sigmask(restore, &before, std::ptr::null_mut());
            if failed {
                refuse(tr("cannot create the thread that enforces the limits", "nie da się utworzyć wątku, który pilnuje limitów"));
            }
        }
    }

    // Program skończył się sam.
    pub fn done() {
        DONE.store(true, SeqCst);
    }

    extern "C" fn watch(w: *mut c_void) -> *mut c_void {
        // SAFETY: start oddał ten wskaźnik tylko temu wątkowi.
        let w = unsafe { &*(w as *const Watch) };
        loop {
            // Skończony program wychodzi ze swoim kodem, także gdy limit mija właśnie teraz.
            if DONE.load(SeqCst) {
                return std::ptr::null_mut();
            }
            let time = w.until.saturating_sub(now());
            if time == 0 {
                guard_stop(w.program, w.late, 124);
            }
            // Przy samym limicie czasu strażnik budzi się raz na sekundę.
            let mut wait = time.min(SECOND);
            let busy = if w.each > 0 { BUSY.load(SeqCst) } else { 0 };
            if busy > 0 {
                let left = (busy + w.each).saturating_sub(now());
                if left == 0 {
                    guard_stop(w.program, w.stuck, 124);
                }
                wait = wait.min(left);
            }
            #[cfg(sowa_back)]
            if w.each > 0 {
                let left = par::back::overdue(w.each, now());
                if left == 0 {
                    guard_stop(w.program, w.stuck, 124);
                }
                wait = wait.min(left);
            }
            if let Some(m) = &w.meter {
                let Some(used) = m.used().filter(|used| *used <= w.most) else { guard_stop(w.program, w.full, 137) };
                // Im mniej zostało, tym częściej. Przy 20 GB/s (20 bajtów na ns) program nie zdąży zająć więcej.
                wait = wait.min(((w.most - used) / 20).clamp(200_000, 50_000_000));
            }
            sleep(wait);
        }
    }

    fn sleep(ns: u64) {
        let t = [(ns / SECOND) as i64, (ns % SECOND) as i64];
        // SAFETY: timespec to dwie liczby; przerwany sen powtarza pętla w watch.
        unsafe { nanosleep(&t, std::ptr::null_mut()) };
    }

    // Nanosekundy zegara, którego nie da się przestawić.
    pub(super) fn now() -> u64 {
        let mut t = [0i64; 2];
        // SAFETY: CLOCK_MONOTONIC.
        unsafe { clock_gettime(if MAC { 6 } else { 1 }, &mut t) };
        t[0] as u64 * SECOND + t[1] as u64
    }

    // Każde zakończenie programu przez limit przechodzi tędy. `why` to cały wiersz z komunikatem.
    pub fn guard_stop(program: usize, why: &'static str, code: c_int) -> ! {
        if !DONE.load(SeqCst) {
            CODE.store(code as u32, SeqCst);
            WHY.store(Box::into_raw(Box::new(why)) as usize, SeqCst);
            // Bufor wyjścia należy do wątku programu, więc to on go wypisuje. Gdy nie może, np. stoi na
            // pełnym potoku, po chwili kończy strażnik.
            // SAFETY: wątek programu działa, bo nie było done.
            unsafe { pthread_kill(program as *mut c_void, STOP) };
            sleep(SECOND / 10);
        }
        say();
        // SAFETY: kończy proces razem ze wszystkimi wątkami.
        unsafe { _exit(code) }
    }

    // Komunikat wypisuje tylko ten, kto pierwszy go zabierze. Gdy nikt nie czyta stderr, nie czeka.
    fn say() {
        let why = WHY.swap(0, SeqCst) as *const &'static str;
        if why.is_null() {
            return;
        }
        // SAFETY: wskaźnik z guard_stop; 4 to POLLOUT.
        unsafe {
            let mut out = Poll { fd: 2, events: 4, got: 0 };
            if poll(&mut out, 1, 0) == 1 {
                let why = *why;
                write(2, why.as_ptr().cast(), why.len());
            }
        }
    }

    extern "C" fn on_stop(_: c_int) {
        out_dump(|b| {
            // SAFETY: bufor jest cały w pamięci.
            unsafe { write(1, b.as_ptr().cast(), b.len()) };
        });
        say();
        // SAFETY: w obsłudze sygnału wolno wołać _exit.
        unsafe { _exit(CODE.load(SeqCst) as c_int) }
    }

    // Ile pamięci zajmuje ten proces. Pyta o to kompilator, gdy uruchamia testy z mutacjami (guard.rs).
    pub fn memory() -> Option<u64> {
        Meter::new()?.used()
    }

    // Ile pamięci zajmuje program: na macOS phys_footprint (to, co pokazuje Monitor aktywności), na Linuksie RSS.
    #[cfg(target_os = "macos")]
    struct Meter(c_int);
    #[cfg(target_os = "macos")]
    guard_only! {
        fn getpid() -> c_int;
        fn proc_pid_rusage(pid: c_int, flavor: c_int, to: *mut [u64; 12]) -> c_int;
    }
    #[cfg(target_os = "macos")]
    impl Meter {
        fn new() -> Option<Meter> {
            // SAFETY: bez argumentów.
            Some(Meter(unsafe { getpid() }))
        }
        fn used(&self) -> Option<u64> {
            let mut info = [0; 12];
            // SAFETY: rusage_info_v0 ma 96 bajtów, a phys_footprint to jej dziesiąte słowo.
            (unsafe { proc_pid_rusage(self.0, 0, &mut info) } == 0).then_some(info[9])
        }
    }
    // Plik otwarty na początku, żeby serwer, któremu skończą się deskryptory, dalej miał pomiar.
    #[cfg(target_os = "linux")]
    struct Meter(std::fs::File, u64);
    #[cfg(target_os = "linux")]
    impl Meter {
        fn new() -> Option<Meter> {
            unsafe extern "C" {
                fn sysconf(what: c_int) -> c_long;
            }
            // SAFETY: _SC_PAGESIZE.
            let page = unsafe { sysconf(30) } as u64;
            Some(Meter(std::fs::File::open("/proc/self/statm").ok()?, page))
        }
        fn used(&self) -> Option<u64> {
            let mut b = [0; 128];
            let n = std::os::unix::fs::FileExt::read_at(&self.0, &mut b, 0).ok()?;
            let pages: u64 = core::str::from_utf8(&b[..n]).ok()?.split(' ').nth(1)?.parse().ok()?;
            Some(pages * self.1)
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    struct Meter;
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    impl Meter {
        fn new() -> Option<Meter> {
            None
        }
        fn used(&self) -> Option<u64> {
            None
        }
    }
}

// Jak w testach: program niczego nie wypisuje i nie czyta z terminala.
pub(crate) fn testing() {
    TESTS.set(true);
}

pub type Main = &'static dyn Fn(&Res) -> R;

thread_local! {
    // Funkcja main, gdy testy używają run_main, i zasoby bieżącego testu.
    static MAIN: Cell<Option<Main>> = const { Cell::new(None) };
    static NOW: RefCell<Option<Res>> = const { RefCell::new(None) };
}

// run_main(args: ["…"], input: "…"): cały program z zasobami testu. Wynik to wszystko, co wypisał, i kod
// wyjścia. Błąd programu to błąd testu.
pub fn b_run_main(args: V, input: V) -> R {
    let args = conform(&tlist(tp(P::String)), args, &Wh::S("run_main: args"))?;
    let input = st(&input, "run_main: input")?;
    let now = NOW.with(|n| n.borrow().clone());
    let (Some(main), Some(now)) = (MAIN.get(), now) else { return terr(tr("run_main works only in tests", "run_main działa tylko w testach")) };
    // Kroki testu mogły coś wypisać.
    out_flush();
    let input = Box::leak(input.to_string().into_boxed_str()).as_bytes();
    let input = Rc::new(RefCell::new(Lines::new(Box::new(input), "terminal.lines")));
    RUN.with(|x| *x.borrow_mut() = Some(Run { args, input, output: vec![], errors: String::new() }));
    let r = main(&now);
    out_flush();
    let run = RUN.take().unwrap();
    let code = match r {
        Ok(_) => 0,
        Err(e) => match e.0.why {
            Why::Exit(n) => n,
            _ => return Err(e),
        },
    };
    let Ok(output) = std::str::from_utf8(&run.output) else {
        return terr(tr("run_main: the program wrote bytes that are not UTF-8 text", "run_main: program wypisał bajty, które nie są tekstem UTF-8"));
    };
    mk("ProgramResult", vec![("output", s(output)), ("errors", s(&run.errors)), ("code", V::Int(code))])
}

// Losowe dane mogą trafić na przypadek, który liczy się bez końca, np. fib(847). Po SLOW sekundach system
// wysyła wtedy sygnał, a testy kończą się tekstem `late` z danymi tego przypadku, zamiast wisieć bez słowa.
const SLOW: u32 = 5;
fn in_time(late: &mut String, go: impl FnOnce() -> R) -> R {
    use core::sync::atomic::{AtomicPtr, Ordering::SeqCst};
    unsafe extern "C" {
        fn alarm(secs: u32) -> u32;
        fn signal(sig: c_int, on: usize) -> usize;
        fn write(fd: c_int, from: *const std::ffi::c_void, n: usize) -> isize;
        fn _exit(code: c_int) -> !;
    }
    static LATE: AtomicPtr<String> = AtomicPtr::new(std::ptr::null_mut());
    // Sygnał może przyjść w innym wątku i w chwili, gdy przypadek się kończy. Tekst dostaje więc ten, kto
    // pierwszy zabierze wskaźnik: albo obsługa sygnału, która kończy program, albo in_time.
    extern "C" fn stop(_: c_int) {
        let t = LATE.swap(std::ptr::null_mut(), SeqCst);
        if !t.is_null() {
            // SAFETY: in_time czeka z oddaniem tekstu, a w obsłudze sygnału wolno wołać write i _exit.
            unsafe {
                let t = &*t;
                write(1, t.as_ptr().cast(), t.len());
                _exit(1)
            }
        }
    }
    LATE.store(late, SeqCst);
    // SIGALRM ma ten sam numer na macOS i na Linuksie.
    unsafe {
        signal(14, stop as extern "C" fn(c_int) as usize);
        alarm(SLOW);
    }
    let r = go();
    unsafe { alarm(0) };
    while LATE.swap(std::ptr::null_mut(), SeqCst).is_null() {
        core::hint::spin_loop();
    }
    r
}

// Property i proof ktoś napisał, więc mają zawsze co najmniej tyle losowych przypadków, nawet gdy warunki wyniku mają mniej.
const PROPERTY: usize = 100;

// „po 10 przypadków”
fn each(n: usize) -> String {
    if !pl() {
        return format!("{} {} each", n, if n == 1 { "case" } else { "cases" });
    }
    let word = match (n, n % 10, n % 100) {
        (1, ..) => "przypadku",
        (_, 2..=4, x) if !(12..=14).contains(&x) => "przypadki",
        _ => "przypadków",
    };
    format!("po {} {}", n, word)
}

// „z 10”, ale „ze 100”, bo czyta się „ze stu”.
fn of(n: usize) -> String {
    if !pl() {
        return format!("of {}", n);
    }
    let mut lead = n;
    while lead >= 1000 {
        lead /= 1000;
    }
    format!("{} {}", if (100..200).contains(&lead) { "ze" } else { "z" }, n)
}

// Trzy pierwsze przypadki są skrajne, bo wtedy błąd wychodzi najczęściej, a losowych może być mało. Każde
// losowanie daje w nich to samo: 0.0 najmniejszą wartość (0, pustą listę i tekst, dolną granicę), 0.25 kwotę
// i liczbę ujemną (trzecią w gen_val), a prawie 1.0 największą.
const EDGES: [f64; 3] = [0.0, 0.25, 1.0 - f64::EPSILON];

// n przypadków property, proof albo warunku wyniku. Ok: w ilu z nich było co sprawdzić.
fn random(t: &Test, gens: Gens, fresh: &dyn Fn() -> Res, wher: &str, n: usize) -> Result<usize, String> {
    let own = t.kind != "result";
    let mut g = Rng::new(hash(wher));
    let mut hits = 0;
    for i in 1..=n {
        g.same = EDGES.get(i - 1).copied();
        let (mut vals, mut p) = (vec![], vec![]);
        let made = gen_case(gens, &mut g, &mut vals, &mut p);
        // Warunku wyniku ani proof nikt nie kazał sprawdzać na losowych danych, więc ich brak to nie błąd.
        if made.is_err() && t.kind != "property" {
            return Ok(0);
        }
        let shown: String = vals.iter().map(|(k, x)| format!("\n    {} = {}", k, show(x))).collect();
        let report = |why: &str| {
            let (kind, hint) = match own {
                true => (t.kind, ""),
                false => (tr("result condition", "warunek wyniku"), tr("\n    these inputs fit the parameter types: fix the code or narrow the parameter type",
                    "\n    te dane pasują do typów parametrów: popraw kod albo zawęź typ parametru")),
            };
            t!("FAIL {}: {} {}\n    case {} {}:{}\n    {}{}\n", "BŁĄD {}: {} {}\n    przypadek {} {}:{}\n    {}{}\n", wher, kind, t.src, i, of(n), shown, why.replace('\n', "\n    "), hint)
        };
        let mut late = t!("{}\nTests stopped.\n", "{}\nTesty przerwane.\n", report(&t!("takes longer than {} s", "liczy się dłużej niż {} s", SLOW)));
        match made.and_then(|_| in_time(&mut late, || (t.run)(&fresh(), &p))) {
            Ok(V::Bool(false)) => {}
            Ok(_) => hits += 1,
            Err(e) => return Err(report(&explain(&e))),
        }
    }
    Ok(hits)
}

// cases: na ilu losowych danych sprawdzić każdy warunek wyniku ([test] cases w sowa.toml albo --cases).
pub fn run_tests(tests: Vec<Test>, spec: Vec<(&'static str, Spec)>, main: Option<Main>, cases: usize) {
    let wide = cases.max(PROPERTY);
    pools_on();
    TESTS.set(true);
    MAIN.set(main);
    let spec = Rc::new(spec);
    let fresh = || {
        let r = Res::new(&spec);
        NOW.with(|x| *x.borrow_mut() = Some(r.clone()));
        r
    };
    let (mut ex, mut pr, mut sure, mut res, mut doc, mut long, mut bad) = (0, 0, 0, 0, 0, 0, 0);
    // Funkcje, których warunku wyniku losowe dane nie sprawdziły.
    let mut missed = vec![];
    let mutant = std::env::var_os("SOWA_MUTANT").is_some();
    for t in &tests {
        let wher = format!("{}:{}", t.file, t.line);
        let r = match t.gens {
            Some(gens) => random(t, gens, &fresh, &wher, if t.kind == "result" { cases } else { wide }),
            None => (t.run)(&fresh(), &[]).map(|_| 1).map_err(|e| {
                let what = match t.kind {
                    "test" => format!("test {}", t.src),
                    "doc" => tr("sowa block", "blok sowa").into(),
                    _ if t.fname.is_empty() => tr("example", "przykład").into(),
                    _ => t!("example ({})", "przykład ({})", t.fname),
                };
                t!("FAIL {}: {}\n    {}\n", "BŁĄD {}: {}\n    {}\n", wher, what, explain(&e))
            }),
        };
        match (r, t.kind) {
            (Ok(_), "proof") => sure += 1,
            (Ok(0), _) => missed.push(t.fname),
            (Ok(_), "property") => pr += 1,
            (Ok(_), "result") => res += 1,
            (Ok(_), "doc") => doc += 1,
            (Ok(_), "test") => long += 1,
            (Ok(_), _) => ex += 1,
            (Err(m), _) => {
                println!("{}", m);
                // Mutant jest wykryty po pierwszym błędzie, dalszych testów nie trzeba.
                if mutant {
                    std::process::exit(1);
                }
                bad += 1;
            }
        }
    }
    let without = if missed.is_empty() { String::new() } else { t!("; not checked: {}", "; niesprawdzone: {}", missed.join(", ")) };
    let sure = if sure > 0 { format!(", proof: {} ({})", sure, each(wide)) } else { String::new() };
    let mut summary = t!(
        "examples: {}, property: {} ({}){}, result conditions: {} ({}{}), sowa blocks in docs/: {}",
            "przykłady: {}, property: {} ({}){}, warunki wyniku: {} ({}{}), bloki sowa w docs/: {}",
        ex, pr, each(wide), sure, res, each(cases), without, doc
    );
    if tests.iter().any(|t| t.kind == "test") {
        summary.push_str(&t!(", tests: {}", ", testy: {}", long));
    }
    let all = tests.len() - missed.len();
    if bad > 0 {
        println!("{}", t!("{} of {} tests fail. Passing: {}", "{} z {} testów nie przechodzi. Przechodzą: {}", bad, all, summary));
        std::process::exit(1);
    }
    println!("{}", t!("All tests pass ({}): {}", "Wszystkie testy przechodzą ({}): {}", all, summary));
}

// ---------- wartości o typie znanym w kompilacji ----------
// Generator zamienia Int na i64, Bool na bool, String na Str, List<String> na Strs, inne List<T> na Rc<Vec<T>>, a rekord
// użytkownika na struct. Val przenosi je do V i z powrotem tam, gdzie typ nie jest znany.

pub trait Val: Clone + 'static {
    fn tv(self) -> V;
    fn fv(v: V) -> Result<Self, Ctl>;
    fn eqv(&self, o: &Self) -> bool;
    // Ile mniej więcej bajtów kopiuje wątek, który zmienia listy w tej wartości (par::COPIES). `deep`: ile
    // poziomów list w listach sprawdzić, bo rekord może przez listę zawierać sam siebie.
    fn weight(&self, _deep: usize) -> usize {
        0
    }
    // Wartość typu d z JSON-a (zob. Pz::typed). Rekord ma własny kod, a reszta idzie przez V.
    fn read(p: &mut Pz, d: &Ty, deep: usize) -> Result<Self, No> {
        Ok(Self::fv(p.quick(d, deep)?)?)
    }
    // Int, Bool albo String z JSON-a. None, gdy to coś innego.
    fn plain(_: &mut Pz) -> Option<Self> {
        None
    }
    fn list_tv(xs: Rc<Vec<Self>>) -> V {
        V::List(Rc::new(match Rc::try_unwrap(xs) {
            Ok(v) => v.into_iter().map(Val::tv).collect(),
            Err(rc) => rc.iter().cloned().map(Val::tv).collect(),
        }))
    }
    fn list_fv(xs: Rc<Vec<V>>) -> Result<Rc<Vec<Self>>, Ctl> {
        let out: Result<Vec<Self>, Ctl> = match Rc::try_unwrap(xs) {
            Ok(v) => v.into_iter().map(Self::fv).collect(),
            Err(rc) => rc.iter().cloned().map(Self::fv).collect(),
        };
        Ok(Rc::new(out?))
    }
}

pub fn bad<T>(v: &V) -> Result<T, Ctl> {
    terr(t!("internal type error: {}", "wewnętrzny błąd typu: {}", show(v)))
}
#[inline]
pub fn to_v<T: Val>(x: T) -> V {
    x.tv()
}
#[inline]
pub fn from_v<T: Val>(v: V) -> Result<T, Ctl> {
    T::fv(v)
}
// Wartość dynamiczna jako argument typu X. Warunki parametrów sprawdza po kolei sama funkcja,
// więc conform opisuje tu tylko wartość o innym kształcie.
pub fn arg_v<X: Val>(t: &T, v: V, wh: &Wh) -> Result<X, Ctl> {
    match X::fv(v.clone()) {
        Ok(x) => Ok(x),
        Err(_) => X::fv(conform(t, v, wh)?),
    }
}
pub fn fget(o: &Obj, k: &str) -> V {
    o.get(k).cloned().unwrap_or(V::Unit)
}

impl Val for V {
    #[inline]
    fn tv(self) -> V {
        self
    }
    #[inline]
    fn fv(v: V) -> Result<Self, Ctl> {
        Ok(v)
    }
    #[inline]
    fn eqv(&self, o: &Self) -> bool {
        eq(self, o)
    }
    fn weight(&self, _deep: usize) -> usize {
        match self {
            V::List(xs) => xs.len() * size_of::<V>(),
            V::Bytes(b) => b.len(),
            V::Map(m) => m.len() * size_of::<(V, V)>(),
            V::Rec(o) | V::Var(o) => o.f.len() * size_of::<(&str, V)>(),
            _ => 0,
        }
    }
    #[inline]
    fn list_tv(xs: Rc<Vec<V>>) -> V {
        V::List(xs)
    }
    #[inline]
    fn list_fv(xs: Rc<Vec<V>>) -> Result<Rc<Vec<V>>, Ctl> {
        Ok(xs)
    }
}
impl Val for i64 {
    #[inline]
    fn plain(p: &mut Pz) -> Option<i64> {
        p.peek();
        let neg = p.b.get(p.i) == Some(&b'-');
        let st = p.i + neg as usize;
        let (mut i, mut n) = (st, 0);
        while let Some(c @ b'0'..=b'9') = p.b.get(i) {
            n = n * 10 + (c - b'0') as i64;
            i += 1;
            // Dłuższe mogą wyjść poza zakres Int, więc sprawdza je zwykła droga.
            if i - st > 15 {
                return None;
            }
        }
        if i == st || p.b[st] == b'0' && i > st + 1 || matches!(p.b.get(i), Some(b'.' | b'e' | b'E')) {
            return None;
        }
        p.i = i;
        Some(if neg { -n } else { n })
    }
    #[inline]
    fn tv(self) -> V {
        V::Int(self)
    }
    #[inline]
    fn fv(v: V) -> Result<Self, Ctl> {
        match v {
            V::Int(n) => Ok(n),
            v => bad(&v),
        }
    }
    #[inline]
    fn eqv(&self, o: &Self) -> bool {
        self == o
    }
}
impl Val for f64 {
    fn tv(self) -> V {
        V::Float(self)
    }
    // Int tam, gdzie typ to Float, zmienia się w Float.
    fn fv(v: V) -> Result<Self, Ctl> {
        match v {
            V::Float(x) => Ok(x),
            V::Int(n) => Ok(n as f64),
            v => bad(&v),
        }
    }
    fn eqv(&self, o: &Self) -> bool {
        self == o
    }
}
impl Val for bool {
    #[inline]
    fn plain(p: &mut Pz) -> Option<bool> {
        p.peek();
        if p.word("true") {
            Some(true)
        } else if p.word("false") {
            Some(false)
        } else {
            None
        }
    }
    #[inline]
    fn tv(self) -> V {
        V::Bool(self)
    }
    #[inline]
    fn fv(v: V) -> Result<Self, Ctl> {
        match v {
            V::Bool(b) => Ok(b),
            v => bad(&v),
        }
    }
    #[inline]
    fn eqv(&self, o: &Self) -> bool {
        self == o
    }
}
impl Val for Str {
    #[inline]
    fn plain(p: &mut Pz) -> Option<Str> {
        if p.peek() == Some(b'"') { p.str().ok().map(|t| Str::new(&t)) } else { None }
    }
    #[inline]
    fn tv(self) -> V {
        V::Str(self)
    }
    #[inline]
    fn fv(v: V) -> Result<Self, Ctl> {
        match v {
            V::Str(s) => Ok(s),
            v => bad(&v),
        }
    }
    #[inline]
    fn eqv(&self, o: &Self) -> bool {
        self == o
    }
}
impl Val for Rc<Vec<u8>> {
    fn tv(self) -> V {
        V::Bytes(self)
    }
    fn fv(v: V) -> Result<Self, Ctl> {
        match v {
            V::Bytes(b) => Ok(b),
            v => bad(&v),
        }
    }
    fn eqv(&self, o: &Self) -> bool {
        self == o
    }
    fn weight(&self, _deep: usize) -> usize {
        self.len()
    }
}
impl<T: Val> Val for Rc<Vec<T>> {
    fn tv(self) -> V {
        T::list_tv(self)
    }
    fn fv(v: V) -> Result<Self, Ctl> {
        match v {
            V::List(xs) => T::list_fv(xs),
            v => bad(&v),
        }
    }
    fn eqv(&self, o: &Self) -> bool {
        Rc::ptr_eq(self, o) || self.len() == o.len() && self.iter().zip(o.iter()).all(|(a, b)| a.eqv(b))
    }
    fn weight(&self, deep: usize) -> usize {
        let own = self.len() * size_of::<T>();
        if deep == 0 {
            return own;
        }
        // Kilka elementów wystarczy do oszacowania.
        let step = self.len() / 8 + 1;
        own + self.iter().step_by(step).map(|x| x.weight(deep - 1) * step).sum::<usize>()
    }
}

pub fn lconv<A: Val, B: Val>(xs: Rc<Vec<A>>) -> Result<Rc<Vec<B>>, Ctl> {
    match A::list_tv(xs) {
        V::List(l) => B::list_fv(l),
        v => bad(&v),
    }
}

// Błąd z tym samym opisem, jaki dałby conform w runtime.
#[cold]
#[inline(never)]
pub fn fail_conform(v: V, d: &Ty, wh: &Wh) -> Ctl {
    match conform(d, v, wh) {
        Err(e) => e,
        Ok(_) => Ctl::Type(t!("{}: type condition", "{}: warunek typu", wh)),
    }
}

#[inline]
fn int_ok(n: Option<i64>) -> Result<i64, Ctl> {
    match n {
        Some(n) if (-MAX_SAFE..=MAX_SAFE).contains(&n) => Ok(n),
        n => Err(int_err(n)),
    }
}
#[inline(always)]
pub fn iadd(a: i64, b: i64) -> Result<i64, Ctl> {
    // Int ma najwyżej 2⁵³, więc suma i różnica zawsze mieszczą się w i64.
    int_ok(Some(a.wrapping_add(b)))
}
#[inline(always)]
pub fn isub(a: i64, b: i64) -> Result<i64, Ctl> {
    int_ok(Some(a.wrapping_sub(b)))
}
#[inline]
pub fn imul(a: i64, b: i64) -> Result<i64, Ctl> {
    int_ok(a.checked_mul(b))
}
#[inline]
pub fn idiv(a: i64, b: i64) -> Result<i64, Ctl> {
    if b == 0 {
        return terr(tr("division by zero", "dzielenie przez zero"));
    }
    Ok(a / b)
}
#[inline]
pub fn irem(a: i64, b: i64) -> Result<i64, Ctl> {
    if b == 0 {
        return terr(t!("remainder works only on Int: {} % {}", "reszta z dzielenia tylko dla Int: {} % {}", a, b));
    }
    Ok(a % b)
}

// Działania na f64. Argumenty nie są NaN, nieskończonością ani −0, więc suma i różnica nie dają −0.
#[inline(always)]
pub fn fin(x: f64) -> Result<f64, Ctl> {
    if x.is_finite() { Ok(x) } else { Err(fin_err()) }
}
#[cold]
#[inline(never)]
fn fin_err() -> Ctl {
    Ctl::Type(tr("number out of range", "liczba poza zakresem").into())
}
#[inline(always)]
pub fn fadd(a: f64, b: f64) -> Result<f64, Ctl> {
    fin(a + b)
}
#[inline(always)]
pub fn fsub(a: f64, b: f64) -> Result<f64, Ctl> {
    fin(a - b)
}
#[inline(always)]
pub fn fmul(a: f64, b: f64) -> Result<f64, Ctl> {
    fin(a * b + 0.0)
}
// Działania w środku większego działania, którego wynik i tak się sprawdza.
#[inline(always)]
pub fn radd(a: f64, b: f64) -> f64 {
    a + b
}
#[inline(always)]
pub fn rsub(a: f64, b: f64) -> f64 {
    a - b
}
#[inline(always)]
pub fn rmul(a: f64, b: f64) -> f64 {
    a * b + 0.0
}
#[inline(always)]
pub fn rdiv(a: f64, b: f64) -> Result<f64, Ctl> {
    if b == 0.0 {
        return terr(tr("division by zero", "dzielenie przez zero"));
    }
    Ok(a / b + 0.0)
}
#[inline(always)]
pub fn fdiv(a: f64, b: f64) -> Result<f64, Ctl> {
    fin(rdiv(a, b)?)
}
#[inline(always)]
pub fn fsqrt(x: f64) -> Result<f64, Ctl> {
    if x < 0.0 {
        return terr(t!("sqrt of a negative number: {}", "sqrt z liczby ujemnej: {}", float_text(x)));
    }
    Ok(x.sqrt())
}
// Int tam, gdzie typ to Float: `as Float or 1` i `Float f =>` dają Float.
pub fn widen(v: V) -> V {
    match v {
        V::Int(n) => V::Float(n as f64),
        v => v,
    }
}

// Bufor do składania tekstu: po użyciu wraca do wątku, więc wynik to jedyna alokacja.
thread_local! {
    static SCRATCH: RefCell<String> = RefCell::new(String::new());
}
#[inline]
pub fn sbuf() -> String {
    // W ministd bufor jest jeden dla wszystkich wątków.
    if region() != 0 {
        return String::with_capacity(64);
    }
    let mut b = SCRATCH.with(|s| std::mem::take(&mut *s.borrow_mut()));
    b.reserve(64);
    b
}
#[inline]
pub fn sdone(mut b: String) -> Str {
    let r = Str::new(&b);
    if region() != 0 {
        return r;
    }
    b.clear();
    SCRATCH.with(|s| *s.borrow_mut() = b);
    r
}
#[inline]
pub fn set_rc<T: Clone>(d: &mut T, s: &T) {
    *d = s.clone();
}
pub fn lext<T: Clone>(mut a: Rc<Vec<T>>, b: Vec<T>) -> Rc<Vec<T>> {
    Rc::make_mut(&mut a).extend(b);
    a
}
#[inline]
pub fn lpush<T: Clone>(mut a: Rc<Vec<T>>, x: T) -> Rc<Vec<T>> {
    Rc::make_mut(&mut a).push(x);
    a
}
// Bufor na składany tekst: String z sbuf() albo tekst zmiennej, do której program dopisuje.
pub trait Sink {
    fn add(&mut self, s: &str);
}
impl Sink for String {
    #[inline(always)]
    fn add(&mut self, s: &str) {
        push_s(self, s)
    }
}
impl Sink for Str {
    #[inline]
    fn add(&mut self, s: &str) {
        *self = sadd(std::mem::replace(self, Str::lit("")), &[s]);
    }
}
#[inline]
pub fn push_int(b: &mut impl Sink, x: i64) {
    let mut d = [0u8; 20];
    b.add(digits(x, &mut d));
}
pub fn int_str(x: i64) -> Str {
    let mut d = [0u8; 20];
    Str::new(digits(x, &mut d))
}
fn digits(x: i64, d: &mut [u8; 20]) -> &str {
    let mut i = d.len();
    let mut u = x.unsigned_abs();
    loop {
        i -= 1;
        d[i] = b'0' + (u % 10) as u8;
        u /= 10;
        if u == 0 {
            break;
        }
    }
    if x < 0 {
        i -= 1;
        d[i] = b'-';
    }
    // SAFETY: same cyfry ASCII i minus.
    unsafe { std::str::from_utf8_unchecked(&d[i..]) }
}
#[inline]
pub fn push_char(b: &mut impl Sink, n: i64) -> Result<(), Ctl> {
    b.add(&char_(n)?);
    Ok(())
}
pub fn lcat<T: Clone>(mut a: Rc<Vec<T>>, b: Rc<Vec<T>>) -> Rc<Vec<T>> {
    if a.is_empty() {
        return b;
    }
    // `xs + xs`: gdy nikt inny tej listy nie trzyma, rośnie w miejscu, bez drugiej kopii obok.
    if Rc::ptr_eq(&a, &b) {
        drop(b);
        Rc::make_mut(&mut a).extend_from_within(..);
        return a;
    }
    let to = Rc::make_mut(&mut a);
    match Rc::try_unwrap(b) {
        Ok(v) => to.extend(v),
        Err(rc) => to.extend(rc.iter().cloned()),
    }
    a
}
#[inline]
pub fn slen(t: &str) -> i64 {
    if t.len() < 2 { t.len() as i64 } else { chars_in(t) }
}
#[inline(never)]
fn chars_in(t: &str) -> i64 {
    t.chars().count() as i64
}
// Błąd poza gorącą ścieżką, żeby at_ref i at_ dało się wkleić w pętlę.
#[cold]
#[inline(never)]
pub fn at_err(i: i64, n: usize) -> Ctl {
    Ctl::Type(t!("at: index {} is outside a list of length {}", "at: indeks {} poza listą o długości {}", i, n))
}
// Numer elementu. WebAssembly ma adresy 32-bitowe, więc za duża liczba nie może się tam po cichu obciąć.
#[inline(always)]
fn index(i: i64) -> usize {
    if cfg!(target_pointer_width = "64") { i as usize } else { usize::try_from(i).unwrap_or(usize::MAX) }
}
#[inline]
pub fn at_ref<T>(xs: &[T], i: i64) -> Result<&T, Ctl> {
    match xs.get(index(i)) {
        Some(x) if i >= 0 => Ok(x),
        _ => Err(at_err(i, xs.len())),
    }
}
#[inline]
pub fn at_<T: Clone>(xs: &[T], i: i64) -> Result<T, Ctl> {
    match xs.get(index(i)) {
        Some(x) if i >= 0 => Ok(x.clone()),
        _ => Err(at_err(i, xs.len())),
    }
}
// Suma dwóch Int zawsze mieści się w i64. Poza listą błędem jest najpierw za duża suma, a potem numer.
#[inline(always)]
pub fn at_add<T: Copy>(xs: &[T], a: i64, b: i64) -> Result<T, Ctl> {
    match xs.get(index(a.wrapping_add(b))) {
        Some(x) => Ok(*x),
        None => Err(iadd(a, b).map_or_else(|e| e, |i| at_err(i, xs.len()))),
    }
}
#[inline(always)]
pub fn byte_add(xs: &[u8], a: i64, b: i64) -> Result<i64, Ctl> {
    match xs.get(index(a.wrapping_add(b))) {
        Some(x) => Ok(*x as i64),
        None => Err(iadd(a, b).map_or_else(|e| e, |i| byte_err(i, xs.len()))),
    }
}
// Czy w pętli `while from < end`, która co obrót dodaje do from dodatnie `by`, żadna z sum nie wyjdzie poza Int.
// Suma to: początek, krok i czy ma nigdy nie być ujemna.
#[inline(always)]
pub fn steps_ok(from: i64, end: i64, by: i64, sums: &[(i64, i64, bool)]) -> bool {
    let turns = (end - from).max(0) / by + 1;
    sums.iter().all(|(x, step, up)| {
        let far = turns.checked_mul(step.abs()).is_some_and(|n| n <= MAX_SAFE - x.abs());
        far && (!up || *x >= 0 && *step >= 0)
    })
}
// Dodawanie, które sprawdził steps_ok albo warunek pętli.
#[inline(always)]
pub fn step_on(a: i64, b: i64) -> i64 {
    a.wrapping_add(b)
}
#[inline(always)]
pub fn not_neg(a: i64) {
    // Sprawdził to steps_ok; kompilator Rusta może dzięki temu pominąć sprawdzenia w bit_and i shift_right.
    debug_assert!(a >= 0);
    if a < 0 {
        unsafe { std::hint::unreachable_unchecked() }
    }
}
// at(xs, a + b + c). Gdy c nie jest ujemne, a cała suma jest numerem elementu, to a + b mieści się w Int.
// Błąd a + b jest wcześniejszy niż błąd z liczenia c.
#[inline(always)]
pub fn at_add3<T: Copy>(xs: &[T], a: i64, b: i64, c: impl FnOnce() -> Result<i64, Ctl>) -> Result<T, Ctl> {
    let c = c();
    if let Ok(c @ 0..) = c {
        if let Some(x) = xs.get(index(a.wrapping_add(b).wrapping_add(c))) {
            return Ok(*x);
        }
    }
    late_at(a, b, c, |ab, c| at_add(xs, ab, c))
}
#[inline(always)]
pub fn byte_add3(xs: &[u8], a: i64, b: i64, c: impl FnOnce() -> Result<i64, Ctl>) -> Result<i64, Ctl> {
    let c = c();
    if let Ok(c @ 0..) = c {
        if let Some(x) = xs.get(index(a.wrapping_add(b).wrapping_add(c))) {
            return Ok(*x as i64);
        }
    }
    late_at(a, b, c, |ab, c| byte_add(xs, ab, c))
}
#[cold]
#[inline(never)]
fn late_at<T>(a: i64, b: i64, c: Result<i64, Ctl>, at: impl FnOnce(i64, i64) -> Result<T, Ctl>) -> Result<T, Ctl> {
    let ab = iadd(a, b)?;
    at(ab, c?)
}
#[cold]
#[inline(never)]
fn set_err(what: &str, i: i64, n: usize) -> Ctl {
    Ctl::Type(t!("replace_at: index {} is outside {} of length {}", "replace_at: indeks {} poza {} o długości {}", i, what, n))
}
#[inline(always)]
pub fn lset<T: Clone>(mut a: Rc<Vec<T>>, i: i64, x: T) -> Result<Rc<Vec<T>>, Ctl> {
    if i as u64 >= a.len() as u64 {
        return Err(set_err(tr("a list", "listą"), i, a.len()));
    }
    Rc::make_mut(&mut a)[i as usize] = x;
    Ok(a)
}
// Wycinek listy na czas pętli. Lista nie może być dłuższa niż pamięć, a rustc sam tego nie wie. Gdy to wie,
// numer elementu, który jest na liście, plus mała liczba na pewno mieści się w Int i nie wymaga sprawdzania.
#[inline(always)]
pub fn view<T>(a: &[T]) -> &[T] {
    // Adresy na wszystkich komputerach, na które kompiluje rustc, mają mniej niż 2⁵⁰ bajtów na proces.
    if a.len() as u64 > 1 << 50 {
        too_long();
    }
    a
}
#[inline(always)]
pub fn view_mut<T: Clone>(a: &mut Rc<Vec<T>>) -> &mut [T] {
    let a = &mut Rc::make_mut(a)[..];
    if a.len() as u64 > 1 << 50 {
        too_long();
    }
    a
}
// To samo na wycinku listy, którą pętla ma już dla siebie.
#[inline(always)]
pub fn lset_in<T>(a: &mut [T], i: i64, x: T) -> Result<(), Ctl> {
    match a.get_mut(index(i)) {
        Some(p) => *p = x,
        None => return Err(set_err(tr("a list", "listą"), i, a.len())),
    }
    Ok(())
}
#[inline(always)]
pub fn bset_in(a: &mut [u8], i: i64, x: i64) -> Result<(), Ctl> {
    if i as u64 >= a.len() as u64 {
        return Err(set_err(tr("bytes", "bajtami"), i, a.len()));
    }
    let Ok(x) = u8::try_from(x) else { return Err(set_byte(x)) };
    a[i as usize] = x;
    Ok(())
}
// Podmiana elementów od i do end jednym kopiowaniem z xs od j (patrz runs.rs). Oddaje, ile ich było:
// wszystkie albo 0, gdy któryś numer jest poza listą.
#[inline]
pub fn run_copy<T: Copy>(a: &mut [T], i: i64, end: i64, xs: &[T], j: i64) -> i64 {
    let n = end.wrapping_sub(i);
    let to = a.get_mut(index(i)..index(end));
    let from = xs.get(index(j)..index(j.wrapping_add(n)));
    let (Some(to), Some(from), true) = (to, from, n > 0 && i >= 0 && j >= 0) else { return 0 };
    to.copy_from_slice(from);
    n
}
#[inline]
pub fn run_fill<T: Copy>(a: &mut [T], i: i64, end: i64, x: T) -> i64 {
    match a.get_mut(index(i)..index(end)) {
        Some(to) if i >= 0 => {
            to.fill(x);
            end - i
        }
        _ => 0,
    }
}
#[inline]
pub fn run_fill_bytes(a: &mut [u8], i: i64, end: i64, x: i64) -> i64 {
    u8::try_from(x).map_or(0, |x| run_fill(a, i, end, x))
}
#[inline]
pub fn sset(a: Strs, i: i64, x: Str) -> Result<Strs, Ctl> {
    Ok(Strs::L(lset(a.list(), i, x)?))
}
#[inline(always)]
pub fn bset(mut a: Rc<Vec<u8>>, i: i64, x: i64) -> Result<Rc<Vec<u8>>, Ctl> {
    if i as u64 >= a.len() as u64 {
        return Err(set_err(tr("bytes", "bajtami"), i, a.len()));
    }
    let Ok(x) = u8::try_from(x) else { return Err(set_byte(x)) };
    Rc::make_mut(&mut a)[i as usize] = x;
    Ok(a)
}
#[cold]
#[inline(never)]
fn set_byte(x: i64) -> Ctl {
    Ctl::Type(t!("replace_at: {} is not a number from 0 to 255", "replace_at: {} nie jest liczbą od 0 do 255", x))
}
pub fn char_(n: i64) -> Result<Str, Ctl> {
    match u32::try_from(n).ok().and_then(char::from_u32) {
        Some(c) => Ok(Str::of(c)),
        None => terr(t!("char: {} is not a character code", "char: {} nie jest kodem znaku", n)),
    }
}
#[inline]
pub fn trim_(t: &Str) -> Str {
    let (b, space) = (t.as_bytes(), |x: &u8| matches!(x, 9..=13 | 32));
    let from = b.iter().position(|x| !space(x)).unwrap_or(b.len());
    let to = b.iter().rposition(|x| !space(x)).map_or(from, |i| i + 1);
    // Na brzegu znak spoza ASCII: może też być odstępem.
    if from < to && (b[from] > 126 || b[to - 1] > 126) {
        return t.part(t.trim_matches(is_space));
    }
    if to - from == b.len() { t.clone() } else { t.cut(from, to) }
}

// `trim(t) == t` bez tworzenia tekstu.
#[inline]
pub fn trimmed(t: &Str) -> bool {
    let b = t.as_bytes();
    let plain = |x: u8| x > 32 && x < 127;
    match (b.first(), b.last()) {
        (Some(x), Some(y)) if plain(*x) && plain(*y) => true,
        _ => trim_(t).len() == t.len(),
    }
}

// map, filter i reverse na liście bez innych referencji pracują w tej samej tablicy.
// map z tym samym typem elementu zmienia tablicę w miejscu. Lista z innymi referencjami jest najpierw kopiowana.
pub fn lmap_same<A: Clone, F: FnMut(A) -> Result<Option<A>, Ctl>>(mut xs: Rc<Vec<A>>, mut f: F) -> Result<Rc<Vec<A>>, Ctl> {
    // Zmiana w miejscu: element wyjmowany, przekazywany f i wkładany z powrotem, a przy None zostaje.
    // Na czas pętli długość 0, więc panika w f tylko gubi elementy, a nie zwalnia ich dwa razy.
    let v = Rc::make_mut(&mut xs);
    let n = v.len();
    let p = v.as_mut_ptr();
    unsafe {
        v.set_len(0);
        for i in 0..n {
            let x = p.add(i);
            match f(std::ptr::read(x)) {
                Ok(None) => {}
                Ok(Some(y)) => std::ptr::write(x, y),
                Err(e) => {
                    std::ptr::drop_in_place(std::ptr::slice_from_raw_parts_mut(p.add(i + 1), n - i - 1));
                    v.set_len(i);
                    return Err(e);
                }
            }
        }
        v.set_len(n);
    }
    Ok(xs)
}
pub fn lmap<A: Clone, B, F: FnMut(A) -> Result<B, Ctl>>(xs: Rc<Vec<A>>, mut f: F) -> Result<Rc<Vec<B>>, Ctl> {
    let same = std::mem::size_of::<A>() == std::mem::size_of::<B>() && std::mem::align_of::<A>() == std::mem::align_of::<B>();
    match Rc::try_unwrap(xs) {
        Ok(v) if same => Ok(Rc::new(v.into_iter().map(f).collect::<Result<Vec<B>, Ctl>>()?)),
        Ok(v) => {
            let mut out = Vec::with_capacity(v.len());
            for x in v {
                out.push(f(x)?);
            }
            Ok(Rc::new(out))
        }
        Err(rc) => {
            let mut out = Vec::with_capacity(rc.len());
            for x in rc.iter() {
                out.push(f(x.clone())?);
            }
            Ok(Rc::new(out))
        }
    }
}
pub fn lfilter<A: Clone, F: FnMut(&A) -> Result<bool, Ctl>>(xs: Rc<Vec<A>>, mut f: F) -> Result<Rc<Vec<A>>, Ctl> {
    let mut out = Vec::with_capacity(xs.len());
    for x in xs.iter() {
        if f(x)? {
            out.push(x.clone());
        }
    }
    Ok(Rc::new(out))
}
// sort_by: klucz liczony raz na element, a przy równych kluczach zostaje kolejność z listy.
pub fn lsort<A: Clone, K: Ord, F: FnMut(&A) -> Result<K, Ctl>>(xs: Rc<Vec<A>>, mut f: F) -> Result<Rc<Vec<A>>, Ctl> {
    let mut ks = Vec::with_capacity(xs.len());
    for (i, x) in xs.iter().enumerate() {
        ks.push((f(x)?, i));
    }
    ks.sort_unstable();
    Ok(arrange(xs, ks.into_iter().map(|k| k.1).collect()))
}
// Klucz innego typu niż Int i String, np. Money, albo taki, którego nie da się porównać.
pub fn lsort_v<A: Clone, K: Val, F: FnMut(&A) -> Result<K, Ctl>>(xs: Rc<Vec<A>>, mut f: F) -> Result<Rc<Vec<A>>, Ctl> {
    let mut ks = Vec::with_capacity(xs.len());
    for (i, x) in xs.iter().enumerate() {
        ks.push((f(x)?.tv(), i));
    }
    Ok(arrange(xs, order_v(ks)?))
}
fn order_v(mut ks: Vec<(V, usize)>) -> Result<Vec<usize>, Ctl> {
    let ints: Option<Vec<(i64, usize)>> = ks.iter().map(|k| if let V::Int(n) = k.0 { Some((n, k.1)) } else { None }).collect();
    if let Some(mut ks) = ints {
        ks.sort_unstable();
        return Ok(ks.into_iter().map(|k| k.1).collect());
    }
    let mut err = None;
    ks.sort_by(|a, b| match cmp(&a.0, &b.0) {
        Ok(c) => c.cmp(&0),
        Err(e) => {
            err.get_or_insert(e);
            std::cmp::Ordering::Equal
        }
    });
    match err {
        Some(e) => Err(e),
        None => Ok(ks.into_iter().map(|k| k.1).collect()),
    }
}
// `sort_by(xs, x => x)`: równych elementów nie da się odróżnić, więc wystarczy sama lista.
pub fn lsort_same<A: Clone + Ord>(mut xs: Rc<Vec<A>>) -> Rc<Vec<A>> {
    Rc::make_mut(&mut xs).sort_unstable();
    xs
}
// To samo dla napisów. Krótki tekst to liczba (ord), więc krótkie są sortowane jak liczby, a dłuższe osobno.
pub fn ssort(xs: Strs) -> Strs {
    let mut v = Rc::try_unwrap(xs.list()).unwrap_or_else(|v| (*v).clone());
    let (mut short, mut long): (Vec<u128>, Vec<Str>) = (Vec::with_capacity(v.len()), vec![]);
    for t in v.drain(..) {
        if (t.t as u8) < 16 { short.push(t.ord()) } else { long.push(t) }
    }
    short.sort_unstable();
    long.sort_unstable();
    let mut long = long.into_iter().peekable();
    for k in short {
        while let Some(t) = long.next_if(|t| t.ord() < k) {
            v.push(t);
        }
        // SAFETY: k powstało z krótkiego tekstu, a to te same bajty w odwrotnej kolejności.
        v.push(unsafe { std::mem::transmute::<[u8; 16], Str>(k.to_be_bytes()) });
    }
    v.extend(long);
    Strs::L(Rc::new(v))
}
// Lista z elementami w kolejności ord (każdy numer raz). Bez innych referencji elementy zmieniają miejsce w tej samej tablicy.
fn arrange<A: Clone>(mut xs: Rc<Vec<A>>, mut ord: Vec<usize>) -> Rc<Vec<A>> {
    let Some(v) = Rc::get_mut(&mut xs) else { return Rc::new(ord.iter().map(|&k| xs[k].clone()).collect()) };
    let p = v.as_mut_ptr();
    for i in 0..ord.len() {
        if ord[i] == i {
            continue;
        }
        // SAFETY: ord to permutacja numerów z v, a w pętli nic nie może przerwać przestawiania.
        unsafe {
            let first = std::ptr::read(p.add(i));
            let mut to = i;
            loop {
                let from = std::mem::replace(&mut ord[to], to);
                if from == i {
                    std::ptr::write(p.add(to), first);
                    break;
                }
                std::ptr::copy_nonoverlapping(p.add(from), p.add(to), 1);
                to = from;
            }
        }
    }
    xs
}
// `db.all<T>("kolekcja")` dla typu znanego w kompilacji jako X.
pub fn db_all<X: Val>(db: &V, coll: &str, t: &T, line: usize) -> Result<Rc<Vec<X>>, Ctl> {
    match db {
        V::Cap(c) => match &**c {
            Cap::Db(sh, _) => db_list(&**sh, coll, t),
            _ => terr(t!("line {}: {} has no method all", "linia {}: {} nie ma metody all", line, show(db))),
        },
        _ => terr(t!("line {}: {} has no method all", "linia {}: {} nie ma metody all", line, show(db))),
    }
}
pub fn lrev<A: Clone>(mut xs: Rc<Vec<A>>) -> Rc<Vec<A>> {
    Rc::make_mut(&mut xs).reverse();
    xs
}

pub fn rnd_int(c: &V, lo: i64, hi: i64, line: usize) -> Result<i64, Ctl> {
    if let V::Cap(cap) = c {
        if let Cap::Random(g) = &**cap {
            if lo > hi {
                return terr(t!("random.int: empty range {}..{}", "random.int: pusty przedział {}..{}", lo, hi));
            }
            return Ok(lo + g.borrow_mut().below((hi - lo + 1) as u64) as i64);
        }
    }
    from_v(call(c.clone(), "int", vec![V::Int(lo), V::Int(hi)], vec![], vec![], line)?)
}
// Miejsce elementu dla random.choice, o ile losuje prawdziwe Random i lista nie jest pusta.
pub fn rnd_at(c: &V, n: usize) -> Option<usize> {
    match c {
        V::Cap(cap) if n > 0 => match &**cap {
            Cap::Random(g) => Some(g.borrow_mut().below(n as u64) as usize),
            _ => None,
        },
        _ => None,
    }
}
pub fn rnd_choice<T: Val>(c: &V, xs: &Rc<Vec<T>>, line: usize) -> Result<T, Ctl> {
    if let V::Cap(cap) = c {
        if let Cap::Random(g) = &**cap {
            if xs.is_empty() {
                return terr(tr("random.choice: empty list", "random.choice: pusta lista"));
            }
            return Ok(xs[g.borrow_mut().below(xs.len() as u64) as usize].clone());
        }
    }
    from_v(call(c.clone(), "choice", vec![xs.clone().tv()], vec![], vec![], line)?)
}
// Dopisanie krótkiego tekstu bez wołania memcpy: dwa zachodzące na siebie kawałki stałej długości.
#[inline(always)]
pub fn push_s(b: &mut String, s: &str) {
    let n = s.len();
    if n > 32 {
        b.push_str(s);
        return;
    }
    // SAFETY: zapis mieści się w zarezerwowanym miejscu; dopisane bajty to całe s.
    unsafe {
        let v = b.as_mut_vec();
        v.reserve(32);
        put(v.as_mut_ptr().add(v.len()), s.as_ptr(), n);
        v.set_len(v.len() + n);
    }
}

// Bufor stdout do pisania wprost, bez tekstu pośredniego. Wyrażenie pisane do bufora nie widzi
// żadnego uprawnienia, więc nic innego nie pisze w tym czasie na stdout.
pub fn out_take() -> String {
    OUT.with(|o| std::mem::take(&mut *o.borrow_mut()))
}
pub fn term_put(c: &V, mut b: String, st: usize, ok: Result<(), Ctl>, line: usize) -> R {
    let real = matches!(c, V::Cap(cap) if matches!(**cap, Cap::Terminal(_)));
    let ok = ok.and_then(|_| outside());
    let t = if real && ok.is_ok() {
        None
    } else {
        let t = b[st..].to_string();
        b.truncate(st);
        Some(t)
    };
    let full = out_due(b.as_bytes());
    OUT.with(|o| *o.borrow_mut() = b);
    if full {
        out_flush();
    }
    ok?;
    match t {
        None => Ok(V::Unit),
        Some(t) => call(c.clone(), "write", vec![s(&t)], vec![], vec![], line),
    }
}
pub fn term_write(c: &V, t: &str, line: usize) -> R {
    if let V::Cap(cap) = c {
        if let Cap::Terminal(_) = &**cap {
            outside()?;
            out_write(t);
            return Ok(V::Unit);
        }
    }
    call(c.clone(), "write", vec![s(&t)], vec![], vec![], line)
}

// ---------- lista napisów ----------
//
// List<String> w wygenerowanym kodzie. chars() tekstu ASCII to ten sam tekst, czytany po bajcie. Kawałki
// tekstu z chars() i split() to tekst i tablica pozycji. Osobne napisy trzyma dopiero każda inna lista.

#[derive(Clone)]
pub enum Strs {
    A(Str),
    P(Rc<Parts>),
    L(Rc<Vec<Str>>),
}
pub struct Parts {
    t: Str,
    gap: u32,
    // Odstęp 0 mają tylko znaki tekstu z chars(). Kawałek i leży od pos()[i] do pos()[i + 1] - gap. Do FEW pozycji mieści się w samej wartości.
    n: u32,
    few: [u32; FEW],
    many: Vec<u32>,
}
const FEW: usize = 14;
impl Parts {
    fn of(t: Str, gap: usize, pos: &[u32]) -> Strs {
        let mut few = [0; FEW];
        let many = match few.get_mut(..pos.len()) {
            Some(x) => {
                x.copy_from_slice(pos);
                vec![]
            }
            None => pos.to_vec(),
        };
        Strs::P(Rc::new(Parts { t, gap: gap as u32, n: pos.len() as u32, few, many }))
    }
    fn from(t: Str, gap: usize, pos: Vec<u32>) -> Strs {
        if pos.len() <= FEW {
            return Parts::of(t, gap, &pos);
        }
        Strs::P(Rc::new(Parts { t, gap: gap as u32, n: 0, few: [0; FEW], many: pos }))
    }
    #[inline(always)]
    fn pos(&self) -> &[u32] {
        if self.many.is_empty() { &self.few[..self.n as usize] } else { &self.many }
    }
    #[inline(always)]
    fn gap(&self) -> usize {
        self.gap as usize
    }
    #[inline(always)]
    fn at(&self, i: usize) -> (usize, usize) {
        let pos = self.pos();
        (pos[i] as usize, pos[i + 1] as usize - self.gap())
    }
    // Dopisuje kawałek, który leży w buforze tekstu zaraz za ostatnim, po jednym znaku odstępu. Między
    // wszystkimi kawałkami stoi ten sam znak ASCII, tak jak po split. Długość tekstu rośnie razem z listą.
    #[inline]
    fn next(&mut self, x: &Str) -> bool {
        let Some(end) = self.many.last().copied().filter(|_| self.gap == 1 && self.t.t == Tag::Buf) else { return false };
        let (p, n) = x.raw();
        // SAFETY: tekst trzyma bufor, a czytane bajty leżą w jego zajętej części.
        unsafe {
            let b = self.t.buf();
            let from = self.t.at() + end as usize;
            if from + n > (*b).used.get() as usize || from + n >= u32::MAX as usize - 1 {
                return false;
            }
            let q = Buf::data(b).add(from) as *const u8;
            let same = if n < 16 { Str::small(q, n).key() == x.key() } else { p == q || std::slice::from_raw_parts(q, n) == x.outer() };
            if !same || !self.fits(*Buf::data(b).add(from.max(1) - 1)) {
                return false;
            }
        }
        self.many.push(end + n as u32 + 1);
        self.t.n = end + n as u32;
        true
    }
    // Czy po ostatnim kawałku może stać taki odstęp.
    #[inline(always)]
    fn fits(&self, gap: u8) -> bool {
        match self.many.len() {
            1 => true,
            2 => gap < 0x80,
            _ => gap == self.t.as_bytes()[self.many[1] as usize - 1],
        }
    }
    // Dopisuje listy, z których każda zaczyna się w buforze zaraz za poprzednią. Inne zwraca bez zmian.
    fn next_all(&mut self, more: Vec<Strs>) -> Result<(), Vec<Strs>> {
        let near = |t: &Str, pos: &[u32]| {
            let (mut end, mut gap) = (pos.last().copied().unwrap_or(0) as usize, None);
            if pos.len() > 2 {
                gap = Some(t.as_bytes()[pos[1] as usize - 1]);
            }
            for x in &more {
                let Strs::P(x) = x else { return false };
                if x.gap != 1 || x.many.len() < 2 || x.t.t != Tag::Buf {
                    return false;
                }
                // SAFETY: oba teksty trzymają swój bufor, a odstęp leży tuż przed początkiem x, w tym samym.
                let between = unsafe {
                    if x.t.buf() != t.buf() || x.t.at() != t.at() + end {
                        return false;
                    }
                    *x.t.p.sub(1)
                };
                let own = if x.many.len() > 2 { x.t.as_bytes()[x.many[1] as usize - 1] } else { between };
                if between >= 0x80 || own != between || gap.is_some_and(|g| g != between) {
                    return false;
                }
                (end, gap) = (end + x.many[x.many.len() - 1] as usize, Some(between));
            }
            end < u32::MAX as usize - 1
        };
        if self.gap != 1 || self.many.len() < 2 || self.t.t != Tag::Buf || !near(&self.t, &self.many) {
            return Err(more);
        }
        let count: usize = more.iter().map(|x| x.len()).sum();
        self.many.reserve(count);
        let (mut at, mut end) = (self.many.len(), self.many[self.many.len() - 1]);
        let mut from = vec![];
        for x in &more {
            if let Strs::P(x) = x {
                from.push((&x.many[1..], at, end));
                (at, end) = (at + x.many.len() - 1, end + x.many[x.many.len() - 1]);
            }
        }
        let to = self.many.as_mut_ptr() as usize;
        // SAFETY: miejsce jest zarezerwowane, a każda część pisze od swojego.
        let one = |k: usize| unsafe {
            let (pos, at, base) = from[k];
            let to = (to as *mut u32).add(at);
            for (i, x) in pos.iter().enumerate() {
                *to.add(i) = x + base;
            }
        };
        if count > 1 << 18 && par::ready() { par::run(from.len(), 6, &one) } else { (0..from.len()).for_each(one) }
        // SAFETY: wszystkie miejsca do `at` są już zapisane.
        unsafe { self.many.set_len(at) };
        self.t.n = end - 1;
        Ok(())
    }
}
// Przed pętlą, która dopisuje do listy `xs`, a przechodzi po `from` od elementu lo do hi. Kawałki dużego tekstu
// trafiają tam zwykle po kolei, więc zamiast 16 bajtów na każdy wystarczy pozycja.
#[inline]
pub fn near(xs: Strs, from: &Strs, lo: usize, hi: usize) -> Strs {
    match from {
        Strs::P(p) if p.t.len() > 1 << 16 && p.gap == 1 && lo < hi && xs.is_empty() => near_big(xs, p, lo, hi),
        _ => xs,
    }
}
#[cold]
#[inline(never)]
fn near_big(xs: Strs, p: &Parts, lo: usize, hi: usize) -> Strs {
    // SAFETY: jak w Str::cut. Tekst o długości 0 rośnie razem z listą.
    unsafe {
        if p.t.t != Tag::Buf || p.t.at() + p.at(lo).0 >= FAR {
            return xs;
        }
        let b = p.t.buf();
        (*b).rc.up();
        let mut pos = Vec::with_capacity(hi - lo + 1);
        pos.push(0);
        Strs::P(Rc::new(Parts { t: Str::heap(b, p.t.at() + p.at(lo).0, 0), gap: 1, n: 0, few: [0; FEW], many: pos }))
    }
}
// Po takiej pętli: lista, która zajmuje mało z dużego tekstu, nie trzyma go w pamięci.
pub fn kept(xs: Strs) -> Strs {
    match &xs {
        Strs::P(p) if p.t.t == Tag::Buf => {
            // SAFETY: tekst trzyma swój bufor.
            let cap = unsafe { (*p.t.buf()).cap as usize };
            if xs.is_empty() {
                Strs::E
            } else if cap > SHARE && p.t.len() < cap / 64 {
                Strs::L(xs.list())
            } else {
                xs
            }
        }
        _ => xs,
    }
}

impl Strs {
    pub const E: Strs = Strs::A(Str::lit(""));
    pub fn of(v: Vec<Str>) -> Strs {
        Strs::L(Rc::new(v))
    }
    #[inline(always)]
    pub fn len(&self) -> usize {
        match self {
            Strs::A(t) => t.raw().1,
            Strs::P(p) => p.pos().len() - 1,
            Strs::L(v) => v.len(),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    #[inline]
    pub fn get(&self, i: usize) -> Str {
        match self {
            Strs::A(t) => Str::byte(t.as_bytes()[i]),
            Strs::P(p) => {
                let (a, b) = p.at(i);
                p.t.cut(a, b)
            }
            Strs::L(v) => v[i].clone(),
        }
    }
    #[inline]
    fn peek(&self, i: usize) -> &str {
        match self {
            Strs::A(t) => &t[i..i + 1],
            Strs::P(p) => {
                let (a, b) = p.at(i);
                &p.t[a..b]
            }
            Strs::L(v) => &v[i],
        }
    }
    #[inline]
    pub fn iter(&self) -> impl Iterator<Item = Str> + '_ {
        (0..self.len()).map(|i| self.get(i))
    }
    fn texts(&self) -> impl Iterator<Item = &str> + Clone + '_ {
        (0..self.len()).map(|i| self.peek(i))
    }
    // join(xs, "").
    #[inline]
    pub fn text(self) -> Str {
        match self {
            Strs::A(t) => t,
            xs => join_(&xs, ""),
        }
    }
    pub fn list(self) -> Rc<Vec<Str>> {
        match self {
            Strs::L(v) => v,
            Strs::A(t) => Rc::new(t.as_bytes().iter().map(|b| Str::byte(*b)).collect()),
            xs => Rc::new(xs.iter().collect()),
        }
    }
}
// Wyjęcie pola z rekordu (std::mem::take) zostawia pustą listę.
impl Default for Strs {
    fn default() -> Strs {
        Strs::E
    }
}
// `for c in chars(t)`: kolejne znaki tekstu bez tablicy pozycji.
pub struct Each<'a>(&'a str);
pub fn each_(t: &Str) -> Each<'_> {
    Each(t.as_str())
}
#[inline(never)]
fn wide(b: &[u8]) -> u64 {
    b.iter().rev().fold(0, |k, x| k << 8 | *x as u64)
}
impl Iterator for Each<'_> {
    type Item = Str;
    #[inline]
    fn next(&mut self) -> Option<Str> {
        let b = *self.0.as_bytes().first()?;
        // Pierwszy bajt znaku mówi, ile ma bajtów.
        let n = 1 + (b > 0xbf) as usize + (b > 0xdf) as usize + (b > 0xef) as usize;
        // SAFETY: &str to poprawny UTF-8, więc znak ma tu n bajtów i na nich się kończy.
        unsafe {
            let k = if n == 1 { b as u64 } else { wide(self.0.as_bytes().get_unchecked(..n)) };
            self.0 = self.0.get_unchecked(n..);
            Some(std::mem::transmute::<[u64; 2], Str>([k, (n as u64) << 56]))
        }
    }
}
// `for x in split(t, p)`: kolejne kawałki bez tablicy pozycji. Szuka tylko separatora z jednego bajtu,
// inne dzieli split_.
pub struct Pieces<'a> {
    t: &'a Str,
    sep: Option<u8>,
    // Początek następnego kawałka. Bez `sep` numer kawałka w `all`.
    from: usize,
    // Początek i koniec kawałka z ostatniego step().
    now: (usize, usize),
    // Separatory w 64 bajtach od `at`, których jeszcze nie było.
    at: usize,
    hits: u64,
    all: Strs,
}
#[inline]
pub fn pieces_<'a>(t: &'a Str, p: &str) -> Pieces<'a> {
    match p.as_bytes() {
        [x] => Pieces { t, sep: Some(*x), from: 0, now: (0, 0), at: 0, hits: hits_in(t, 0, *x), all: Strs::E },
        _ => Pieces { t, sep: None, from: 0, now: (0, 0), at: 0, hits: 0, all: split_(t, p) },
    }
}
impl Iterator for Pieces<'_> {
    type Item = Str;
    #[inline]
    fn next(&mut self) -> Option<Str> {
        let Some(x) = self.sep else {
            let i = self.from;
            self.from += 1;
            return (i < self.all.len()).then(|| self.all.get(i));
        };
        self.range(x).map(|(a, b)| self.t.cut(a, b))
    }
}
// `for piece in split(t, p)`, gdy pętla sprawdza tylko, czy kawałek jest pusty: zamiast niepustego jest "?".
pub struct Holes<'a>(Pieces<'a>);
pub fn holes_<'a>(t: &'a Str, p: &str) -> Holes<'a> {
    Holes(pieces_(t, p))
}
impl Iterator for Holes<'_> {
    type Item = Str;
    #[inline]
    fn next(&mut self) -> Option<Str> {
        let empty = match self.0.sep {
            Some(x) => self.0.range(x).map(|(a, b)| a == b)?,
            None => self.0.next()?.is_empty(),
        };
        Some(if empty { const { Str::lit("") } } else { const { Str::lit("?") } })
    }
}
impl Pieces<'_> {
    // `for piece in split(t, p)`, gdy pętla czyta kawałek tylko w jednej gałęzi: step() przechodzi dalej,
    // a piece() robi z kawałka tekst.
    #[inline(always)]
    pub fn step(&mut self) -> bool {
        let next = match self.sep {
            Some(x) => self.range(x),
            None => (self.from < self.all.len()).then(|| {
                self.from += 1;
                (self.from - 1, 0)
            }),
        };
        self.now = next.unwrap_or_default();
        next.is_some()
    }
    #[inline(always)]
    pub fn piece(&self) -> Str {
        let (a, b) = self.now;
        if self.sep.is_some() { self.t.cut(a, b) } else { self.all.get(a) }
    }
    // Początek i koniec następnego kawałka tekstu rozdzielonego bajtem x.
    #[inline]
    fn range(&mut self, x: u8) -> Option<(usize, usize)> {
        let n = self.t.len();
        while self.hits == 0 {
            self.at += 64;
            if self.at >= n {
                if self.from > n {
                    return None;
                }
                return Some((std::mem::replace(&mut self.from, n + 1), n));
            }
            self.hits = hits_in(self.t, self.at, x);
        }
        let to = self.at + self.hits.trailing_zeros() as usize;
        self.hits &= self.hits - 1;
        Some((std::mem::replace(&mut self.from, to + 1), to))
    }
}
impl Val for Strs {
    fn tv(self) -> V {
        V::List(Rc::new(self.iter().map(V::Str).collect()))
    }
    fn fv(v: V) -> Result<Self, Ctl> {
        match v {
            V::List(xs) => Ok(Strs::L(Str::list_fv(xs)?)),
            v => bad(&v),
        }
    }
    fn eqv(&self, o: &Self) -> bool {
        match (self, o) {
            (Strs::A(a), Strs::A(b)) => a == b,
            _ => self.len() == o.len() && self.texts().eq(o.texts()),
        }
    }
    // Zmiana elementu robi z niej zwykłą listę tekstów.
    fn weight(&self, _deep: usize) -> usize {
        self.len() * size_of::<Str>()
    }
}

#[inline(always)]
pub fn sat(xs: &Strs, i: i64) -> Result<Str, Ctl> {
    if let Strs::A(t) = xs {
        let b = t.as_bytes();
        if (i as u64) < b.len() as u64 {
            return Ok(Str::byte(b[i as usize]));
        }
    }
    sat_other(xs, i)
}
#[inline(never)]
fn sat_other(xs: &Strs, i: i64) -> Result<Str, Ctl> {
    if (i as u64) < xs.len() as u64 { Ok(xs.get(i as usize)) } else { Err(at_err(i, xs.len())) }
}
// `at(xs, i) == "x"` bez tworzenia napisu.
#[inline(always)]
pub fn sat_is(xs: &Strs, i: i64, lit: &'static str) -> Result<bool, Ctl> {
    if let Strs::A(t) = xs {
        let b = t.as_bytes();
        if (i as u64) < b.len() as u64 {
            return Ok(lit.len() == 1 && b[i as usize] == lit.as_bytes()[0]);
        }
    }
    sat_is_other(xs, i, lit)
}
// `at(xs, i) == x` bez kopii elementu.
#[inline(always)]
pub fn sat_eq(xs: &Strs, i: i64, x: &Str) -> Result<bool, Ctl> {
    match xs {
        Strs::L(v) if (i as u64) < v.len() as u64 => Ok(v[i as usize] == *x),
        _ => sat_is_other(xs, i, x),
    }
}
#[inline(never)]
fn sat_is_other(xs: &Strs, i: i64, lit: &str) -> Result<bool, Ctl> {
    if (i as u64) < xs.len() as u64 { Ok(xs.peek(i as usize) == lit) } else { Err(at_err(i, xs.len())) }
}
#[inline]
pub fn spush(xs: Strs, x: Str) -> Strs {
    match xs {
        Strs::P(p) => spush_part(p, x),
        // Jeden bajt to znak ASCII.
        Strs::A(t) if x.t == Tag::L1 => Strs::A(sone(t, &x)),
        Strs::A(t) if t.is_empty() => {
            let mut v = Vec::with_capacity(8);
            v.push(x);
            Strs::of(v)
        }
        xs => {
            let mut v = xs.list();
            Rc::make_mut(&mut v).push(x);
            Strs::L(v)
        }
    }
}
#[inline(never)]
fn spush_part(mut p: Rc<Parts>, x: Str) -> Strs {
    if Rc::get_mut(&mut p).is_some_and(|p| p.next(&x)) {
        return Strs::P(p);
    }
    let xs = Strs::P(p);
    spush(if xs.is_empty() { Strs::E } else { Strs::L(xs.list()) }, x)
}
pub fn sext(xs: Strs, more: Vec<Str>) -> Strs {
    more.into_iter().fold(xs, spush)
}
#[inline]
pub fn sapp(a: Strs, b: Strs) -> Strs {
    if a.is_empty() { b } else { sapp_long(a, b) }
}
#[inline(never)]
fn sapp_long(a: Strs, b: Strs) -> Strs {
    match (a, b) {
        (a, b) if b.is_empty() => a,
        (Strs::A(a), Strs::A(b)) => Strs::A(sadd(a, &[&b])),
        (a, b) => {
            let mut v = a.list();
            Rc::make_mut(&mut v).extend(b.iter());
            Strs::L(v)
        }
    }
}
pub fn smap<B, F: FnMut(Str) -> Result<B, Ctl>>(xs: Strs, mut f: F) -> Result<Rc<Vec<B>>, Ctl> {
    let mut out = Vec::with_capacity(xs.len());
    for x in xs.iter() {
        out.push(f(x)?);
    }
    Ok(Rc::new(out))
}
pub fn sfilter<F: FnMut(&Str) -> Result<bool, Ctl>>(xs: Strs, mut f: F) -> Result<Strs, Ctl> {
    let mut out = Strs::E;
    for i in 0..xs.len() {
        let one;
        let x = match &xs {
            Strs::L(v) => &v[i],
            xs => {
                one = xs.get(i);
                &one
            }
        };
        if f(x)? {
            out = spush(out, x.clone());
        }
    }
    Ok(out)
}
// Pętla `while i < end`, która bierze po kolei at(xs, i): te elementy jako lista, bez kopiowania tekstu.
// Błąd ten sam: pierwszy indeks poza listą.
#[inline]
pub fn srange(xs: &Strs, i: &mut i64, end: i64) -> Result<Strs, Ctl> {
    match xs {
        Strs::A(t) if *i >= 0 && *i < end && end as usize <= t.len() => {
            Ok(Strs::A(t.cut(std::mem::replace(i, end) as usize, end as usize)))
        }
        _ => srange_other(xs, i, end),
    }
}
#[inline(never)]
fn srange_other(xs: &Strs, i: &mut i64, end: i64) -> Result<Strs, Ctl> {
    if *i >= end {
        return Ok(Strs::E);
    }
    if *i < 0 || end as usize > xs.len() {
        let n = xs.len();
        return Err(at_err(if *i < 0 { *i } else { (*i).max(n as i64) }, n));
    }
    let (a, b) = (*i as usize, end as usize);
    *i = end;
    Ok(match xs {
        Strs::A(t) => Strs::A(t.cut(a, b)),
        Strs::P(p) => {
            let (from, to) = (p.at(a).0, p.at(b - 1).1);
            let pos = p.pos()[a..=b].iter().map(|x| x - from as u32).collect();
            Parts::from(p.t.cut(from, to), p.gap(), pos)
        }
        Strs::L(v) => Strs::of(v[a..b].to_vec()),
    })
}
// `while i < end` z ciałem `out = out + at(xs, i)`. Pusty out to po prostu wycinek.
pub fn scut(out: Str, xs: &Strs, i: &mut i64, end: i64) -> Result<Str, Ctl> {
    match xs {
        Strs::A(t) if !out.is_empty() && *i >= 0 && *i < end && end as usize <= t.len() => {
            let from = std::mem::replace(i, end) as usize;
            Ok(sadd(out, &[&t[from..end as usize]]))
        }
        // Sąsiednie znaki tekstu leżą obok siebie.
        Strs::P(p) if p.gap() == 0 && *i >= 0 && *i < end && (end as usize) < p.pos().len() => {
            let (from, to) = (p.pos()[*i as usize] as usize, p.pos()[end as usize] as usize);
            *i = end;
            Ok(if out.is_empty() { p.t.cut(from, to) } else { sadd(out, &[&p.t[from..to]]) })
        }
        _ => {
            let x = srange(xs, i, end)?.text();
            Ok(if out.is_empty() { x } else { sadd(out, &[&x]) })
        }
    }
}
// `while i < len(b) && at(b, i) < x` z ciałem `i = i + 1`: numer pierwszego bajtu spoza zakresu od `from` do `to`,
// a przy `inside == false` pierwszego z tego zakresu.
#[inline]
pub fn skip_bytes(b: &[u8], i: i64, from: i64, to: i64, inside: bool) -> Result<i64, Ctl> {
    let n = b.len();
    if i >= n as i64 {
        return Ok(i);
    }
    if i < 0 {
        return Err(byte_err(i, n));
    }
    let (from, to) = (from.max(0), to.min(255));
    if from > to {
        return Ok(if inside { i } else { n as i64 });
    }
    // Porównania na u8, bo na i64 w jednej instrukcji mieści się osiem razy mniej bajtów.
    let (low, span) = (from as u8, (to - from) as u8);
    let stays = |x: &u8| (x.wrapping_sub(low) <= span) == inside;
    let rest = &b[i as usize..];
    // Koniec bywa blisko, więc pierwsze bajty idą po jednym.
    let near = rest.len().min(8);
    let mut k = rest[..near].iter().position(|x| !stays(x)).unwrap_or(near);
    if k == near {
        while rest[k..].first_chunk::<64>().is_some_and(|c| c.iter().fold(true, |all, x| all & stays(x))) {
            k += 64;
        }
        k += rest[k..].iter().position(|x| !stays(x)).unwrap_or(rest.len() - k);
    }
    Ok(i + k as i64)
}
// `while i < len(xs) && f(at(xs, i))` z ciałem `i = i + 1`: numer pierwszego elementu, dla którego f daje false.
#[inline]
pub fn skip_(xs: &Strs, mut i: i64, mut f: impl FnMut(Str) -> Result<bool, Ctl>) -> Result<i64, Ctl> {
    if let (Strs::A(t), 0..) = (xs, i) {
        for b in t.as_bytes().get(i as usize..).unwrap_or(&[]) {
            if !f(Str::byte(*b))? {
                break;
            }
            i += 1;
        }
        return Ok(i);
    }
    if let (Strs::P(p), 0..) = (xs, i) {
        // Kawałki po kolei: koniec jednego to początek następnego.
        let pos = p.pos().get(i as usize..).unwrap_or(&[]);
        for w in pos.windows(2) {
            if !f(p.t.cut(w[0] as usize, w[1] as usize - p.gap()))? {
                break;
            }
            i += 1;
        }
        return Ok(i);
    }
    while i < xs.len() as i64 && f(sat_other(xs, i)?)? {
        i += 1;
    }
    Ok(i)
}
// To samo dla f, które zależy tylko od znaku: znaki do dwóch bajtów w UTF-8, dla których f już coś zwróciło,
// są w dwóch zbiorach. Znaki ASCII mają osobne, bo ich zbiór przegląda się po 16 bajtów.
pub struct Table {
    yes: [core::sync::atomic::AtomicU64; 2],
    no: [core::sync::atomic::AtomicU64; 2],
    yes2: [core::sync::atomic::AtomicU64; 32],
    no2: [core::sync::atomic::AtomicU64; 32],
}
pub const fn table() -> Table {
    const NONE: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
    Table { yes: [NONE; 2], no: [NONE; 2], yes2: [NONE; 32], no2: [NONE; 32] }
}
pub fn skip_ascii(xs: &Strs, i: i64, known: &Table, f: fn(Str) -> Result<bool, Ctl>) -> Result<i64, Ctl> {
    use core::sync::atomic::Ordering::Relaxed;
    let test = |c: Str| -> Result<bool, Ctl> {
        let (yes, no, bit) = match c.as_bytes()[..] {
            [b @ 0..=127] => {
                let (word, bit) = spot(b);
                (&known.yes[word], &known.no[word], bit)
            }
            [a @ 0xc0..=0xdf, b @ 0x80..=0xbf] => {
                let word = a as usize & 31;
                (&known.yes2[word], &known.no2[word], 1 << (b & 63))
            }
            _ => return f(c),
        };
        if yes.load(Relaxed) & bit != 0 {
            return Ok(true);
        }
        if no.load(Relaxed) & bit != 0 {
            return Ok(false);
        }
        let ok = f(c)?;
        if ok { yes } else { no }.fetch_or(bit, Relaxed);
        Ok(ok)
    };
    let mut i = match (xs, i) {
        (Strs::A(_), 0..) => i as usize,
        // Znaki tekstu, z których każdy bajt ASCII to osobny znak.
        (Strs::P(p), 0..) if p.gap() == 0 => {
            let pos = p.pos();
            let mut i = i as usize;
            while i + 1 < pos.len() {
                let from = pos[i] as usize;
                let to = scan(&p.t, from, &In([known.yes[0].load(Relaxed), known.yes[1].load(Relaxed)]));
                i += to - from;
                if i + 1 >= pos.len() || !test(p.t.cut(to, pos[i + 1] as usize))? {
                    break;
                }
                i += 1;
            }
            return Ok(i as i64);
        }
        _ => return skip_(xs, i, test),
    };
    let Strs::A(t) = xs else { unreachable!() };
    loop {
        i = scan(t, i, &In([known.yes[0].load(Relaxed), known.yes[1].load(Relaxed)]));
        match t.as_bytes().get(i) {
            Some(b) if test(Str::byte(*b))? => {}
            _ => return Ok(i as i64),
        }
    }
}
// Czy lista ma taki napis.
pub fn shas(xs: &Strs, x: &str) -> bool {
    match xs {
        Strs::A(t) => x.len() == 1 && find_byte(t.as_bytes(), 0, x.as_bytes()[0]) < t.len(),
        Strs::P(p) => {
            let (t, n) = (p.t.as_bytes(), (x.len() + p.gap()) as u32);
            p.pos().windows(2).any(|w| w[1] - w[0] == n && &t[w[0] as usize..][..x.len()] == x.as_bytes())
        }
        Strs::L(v) if x.len() < 16 => some_key(v, [u64::MAX; 2], key_of(x), |_| true),
        Strs::L(v) => some_key(v, LONG, long_key(x), |y| y.as_str() == x),
    }
}
// Tag dłuższego tekstu ma bit 16, a długość leży w młodszej połowie drugiej liczby.
const LONG: [u64; 2] = [0, 16 << 56 | 0xffff_ffff];
fn long_key(x: &str) -> [u64; 2] {
    [0, 16 << 56 | x.len() as u64]
}
// Przed pętlą, która szuka x od i w przód albo w tył: numer pierwszego takiego elementu, a gdy go nie ma,
// numer, na którym pętla się kończy. Gdy i leży poza listą, zostaje: pętla sama zgłosi błąd.
pub fn seek(xs: &Strs, i: i64, back: bool, x: &str) -> i64 {
    let n = xs.len();
    if i < 0 || i as usize >= n {
        return i;
    }
    let i = i as usize;
    let found = match xs {
        Strs::L(v) => {
            let (mask, want) = if x.len() < 16 { ([u64::MAX; 2], key_of(x)) } else { (LONG, long_key(x)) };
            let is = |y: &Str| x.len() < 16 || y.as_str() == x;
            let hit = |y: &Str| ((y.key()[0] & mask[0]) ^ want[0]) | ((y.key()[1] & mask[1]) ^ want[1]) == 0 && is(y);
            // Po 16 elementów naraz, a dokładny numer dopiero w szesnastce, w której coś jest.
            let mut v = if back { &v[..=i] } else { &v[i..] };
            let skipped = |v: &[Str]| n - v.len();
            loop {
                let many = if back { v.last_chunk::<16>() } else { v.first_chunk::<16>() };
                match many {
                    Some(c) if !some_key(c, mask, want, is) => v = if back { &v[..v.len() - 16] } else { &v[16..] },
                    _ if back => break v.iter().rposition(hit),
                    _ => break v.iter().position(hit).map(|k| skipped(v) + k),
                }
                if v.is_empty() {
                    break None;
                }
            }
        }
        _ if back => (0..=i).rev().find(|k| xs.peek(*k) == x),
        _ => (i..n).find(|k| xs.peek(*k) == x),
    };
    found.map_or(if back { -1 } else { n as i64 }, |k| k as i64)
}
// Czy jest napis, którego key() po masce ma tę wartość i który spełnia `is`. Porównuje po 16 naraz, bez
// skoków, więc kompilator robi z tego instrukcje wektorowe.
fn some_key(v: &[Str], mask: [u64; 2], want: [u64; 2], is: impl Fn(&Str) -> bool) -> bool {
    let hit = |y: &Str| ((y.key()[0] & mask[0]) ^ want[0]) | ((y.key()[1] & mask[1]) ^ want[1]) == 0;
    let (many, rest) = v.as_chunks::<16>();
    many.iter().any(|c| c.iter().fold(false, |any, y| any | hit(y)) && c.iter().any(|y| hit(y) && is(y)))
        || rest.iter().any(|y| hit(y) && is(y))
}
#[inline]
pub fn lhas<T: Val>(xs: &[T], x: &T) -> bool {
    xs.iter().any(|y| y.eqv(x))
}

pub fn join_(xs: &Strs, sep: &str) -> Str {
    match xs {
        Strs::A(t) if sep.is_empty() => t.clone(),
        // Kawałki rozdzielone tym samym, czym były w tekście.
        Strs::P(p) if p.pos().len() < 3 || p.gap() == sep.len() && p.t[p.at(0).1..].starts_with(sep) => p.t.cut(0, p.t.len()),
        Strs::P(p) => {
            let k = p.pos().len() - 2;
            join_n(xs.texts(), sep, p.t.len() - p.gap() * k + sep.len() * k)
        }
        Strs::L(v) => packed(v, &Str::new(sep)).unwrap_or_else(|| join_all(xs.texts(), sep)),
        _ => join_all(xs.texts(), sep),
    }
}
// Złączenie z jedną alokacją: najpierw długość, potem kopiowanie.
fn join_all<'a>(xs: impl Iterator<Item = &'a str> + Clone, sep: &str) -> Str {
    let (mut n, mut k) = (0, 0usize);
    for x in xs.clone() {
        n += x.len();
        k += 1;
    }
    join_n(xs, sep, n + sep.len() * k.saturating_sub(1))
}
fn join_n<'a>(xs: impl Iterator<Item = &'a str>, sep: &str, n: usize) -> Str {
    // SAFETY: kawałki i odstępy zajmują razem n bajtów.
    unsafe {
        let mut w = [0u8; 16];
        let b = if n < 16 { std::ptr::null_mut() } else { Buf::new(n) };
        let mut d = if b.is_null() { w.as_mut_ptr() } else { Buf::data(b) };
        for (i, x) in xs.enumerate() {
            if i > 0 {
                put(d, sep.as_ptr(), sep.len());
                d = d.add(sep.len());
            }
            put(d, x.as_ptr(), x.len());
            d = d.add(x.len());
        }
        if b.is_null() {
            return Str::small(w.as_ptr(), n);
        }
        (*b).used.set(n as u32);
        Str::heap(b, 0, n)
    }
}
// Szukanie pierwszego bajtu, który nie spełnia warunku: na aarch64 po 16 bajtów naraz, gdzie indziej po jednym.
trait Kind {
    fn one(&self, b: u8) -> bool;
    #[cfg(target_arch = "aarch64")]
    unsafe fn wide(&self, x: core::arch::aarch64::uint8x16_t) -> core::arch::aarch64::uint8x16_t;
}
// Znaki ze zbioru. Bajt numer l zbioru to znaki, których młodsze 4 bity to l, a jego bit numer h to starsze 3 bity.
struct In([u64; 2]);
struct Not(u8);
struct Low;
fn spot(b: u8) -> (usize, u64) {
    (b as usize >> 3 & 1, 1 << ((b & 7) * 8 + (b >> 4 & 7)))
}
impl Kind for In {
    #[inline(always)]
    fn one(&self, b: u8) -> bool {
        let (word, bit) = spot(b);
        b < 128 && self.0[word] & bit != 0
    }
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    unsafe fn wide(&self, x: core::arch::aarch64::uint8x16_t) -> core::arch::aarch64::uint8x16_t {
        use core::arch::aarch64::*;
        let set = vcombine_u8(vcreate_u8(self.0[0]), vcreate_u8(self.0[1]));
        let bits = vcombine_u8(vcreate_u8(0x8040_2010_0804_0201), vcreate_u8(0));
        vtstq_u8(vqtbl1q_u8(set, vandq_u8(x, vdupq_n_u8(15))), vqtbl1q_u8(bits, vshrq_n_u8::<4>(x)))
    }
}
impl Kind for Not {
    #[inline(always)]
    fn one(&self, b: u8) -> bool {
        b != self.0
    }
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    unsafe fn wide(&self, x: core::arch::aarch64::uint8x16_t) -> core::arch::aarch64::uint8x16_t {
        use core::arch::aarch64::*;
        vmvnq_u8(vceqq_u8(x, vdupq_n_u8(self.0)))
    }
}
impl Kind for Low {
    #[inline(always)]
    fn one(&self, b: u8) -> bool {
        b < 128
    }
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    unsafe fn wide(&self, x: core::arch::aarch64::uint8x16_t) -> core::arch::aarch64::uint8x16_t {
        use core::arch::aarch64::*;
        vcltq_u8(x, vdupq_n_u8(128))
    }
}
// Numer pierwszego od i bajtu tekstu, który nie spełnia warunku, albo długość tekstu.
#[inline(always)]
fn scan(t: &Str, i: usize, k: &impl Kind) -> usize {
    #[cfg(target_arch = "aarch64")]
    if t.t as u8 <= 15 {
        let n = t.t as u8 as usize;
        // SAFETY: krótki tekst leży w samej wartości, która ma 16 bajtów.
        let bad = unsafe { misses(t as *const Str as *const u8, k) } | u64::MAX << (4 * n);
        return if i < n { i + (bad >> (4 * i)).trailing_zeros() as usize / 4 } else { i };
    }
    scan_bytes(t.as_str().as_bytes(), i, k)
}
#[inline(always)]
fn scan_bytes(h: &[u8], mut i: usize, k: &impl Kind) -> usize {
    #[cfg(target_arch = "aarch64")]
    if h.len() >= 16 {
        // Ostatni odczyt zachodzi na poprzedni, więc żaden nie wychodzi za koniec.
        let last = h.len() - 16;
        while i < last {
            // SAFETY: i + 16 <= h.len().
            let bad = unsafe { misses(h.as_ptr().add(i), k) };
            if bad != 0 {
                return i + bad.trailing_zeros() as usize / 4;
            }
            i += 16;
        }
        if i >= h.len() {
            return i;
        }
        // SAFETY: last + 16 == h.len().
        let bad = unsafe { misses(h.as_ptr().add(last), k) } >> (4 * (i - last));
        return if bad != 0 { i + bad.trailing_zeros() as usize / 4 } else { h.len() };
    }
    while i < h.len() && k.one(h[i]) {
        i += 1;
    }
    i
}
// Po 4 bity na każdy z 16 bajtów od p: jedynki, gdy bajt nie spełnia warunku.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn misses(p: *const u8, k: &impl Kind) -> u64 {
    use core::arch::aarch64::*;
    let x = k.wide(vld1q_u8(p));
    !vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(vreinterpretq_u16_u8(x))))
}
// Czy bajty to poprawny UTF-8. Na aarch64 po 16 bajtów, metodą z „Validating UTF-8 In Less Than One
// Instruction Per Byte” (Keiser, Lemire): trzy tablice mówią, jakie błędy dopuszcza para sąsiednich bajtów.
pub fn utf8(b: &[u8]) -> bool {
    #[cfg(target_arch = "aarch64")]
    if b.len() >= 64 {
        // SAFETY: utf8_wide czyta tylko b.
        return unsafe { utf8_wide(b) };
    }
    std::str::from_utf8(b).is_ok()
}
#[cfg(target_arch = "aarch64")]
#[rustfmt::skip]
unsafe fn utf8_wide(b: &[u8]) -> bool {
    use core::arch::aarch64::*;
    const SHORT: u8 = 1;
    const LONG: u8 = 2;
    const OVER_3: u8 = 4;
    const LARGE: u8 = 8;
    const SURROGATE: u8 = 16;
    const OVER_2: u8 = 32;
    // Ten sam bit: za długi zapis czterobajtowy i znak od U+110000 w innym zakresie drugiego bajtu.
    const LARGE_1000: u8 = 64;
    const OVER_4: u8 = 64;
    const TWO: u8 = 128;
    const ANY: u8 = SHORT | LONG | TWO;
    const TOP: u8 = ANY | LARGE | LARGE_1000;
    const NEXT: u8 = LONG | OVER_2 | TWO;
    static HIGH: [u8; 16] = [
        LONG, LONG, LONG, LONG, LONG, LONG, LONG, LONG, TWO, TWO, TWO, TWO,
        SHORT | OVER_2, SHORT, SHORT | OVER_3 | SURROGATE, SHORT | LARGE | LARGE_1000 | OVER_4,
    ];
    static LOW: [u8; 16] = [
        ANY | OVER_3 | OVER_2 | OVER_4, ANY | OVER_2, ANY, ANY, ANY | LARGE, TOP, TOP, TOP,
        TOP, TOP, TOP, TOP, TOP, TOP | SURROGATE, TOP, TOP,
    ];
    static SECOND: [u8; 16] = [
        SHORT, SHORT, SHORT, SHORT, SHORT, SHORT, SHORT, SHORT,
        NEXT | OVER_3 | LARGE_1000 | OVER_4, NEXT | OVER_3 | LARGE, NEXT | SURROGATE | LARGE, NEXT | SURROGATE | LARGE,
        SHORT, SHORT, SHORT, SHORT,
    ];
    // Znak zaczęty w ostatnich trzech bajtach, ale nieskończony.
    static END: [u8; 16] = [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0xef, 0xdf, 0xbf];
    let (high, low, second, end) = (vld1q_u8(HIGH.as_ptr()), vld1q_u8(LOW.as_ptr()), vld1q_u8(SECOND.as_ptr()), vld1q_u8(END.as_ptr()));
    let (four, top) = (vdupq_n_u8(15), vdupq_n_u8(0x80));
    let check = |x: uint8x16_t, was: uint8x16_t| {
        let p1 = vextq_u8::<15>(was, x);
        let two = vandq_u8(
            vandq_u8(vqtbl1q_u8(high, vshrq_n_u8::<4>(p1)), vqtbl1q_u8(low, vandq_u8(p1, four))),
            vqtbl1q_u8(second, vshrq_n_u8::<4>(x)),
        );
        // Trzeci bajt po 1110xxxx i czwarty po 11110xxx muszą być dalszymi bajtami znaku.
        let third = vqsubq_u8(vextq_u8::<14>(was, x), vdupq_n_u8(0xe0 - 0x80));
        let fourth = vqsubq_u8(vextq_u8::<13>(was, x), vdupq_n_u8(0xf0 - 0x80));
        veorq_u8(vandq_u8(vorrq_u8(third, fourth), top), two)
    };
    let (mut was, mut bad, mut i) = (vdupq_n_u8(0), vdupq_n_u8(0), 0);
    while i + 64 <= b.len() {
        let p = b.as_ptr().add(i);
        let (x, y, z, w) = (vld1q_u8(p), vld1q_u8(p.add(16)), vld1q_u8(p.add(32)), vld1q_u8(p.add(48)));
        if vmaxvq_u8(vorrq_u8(vorrq_u8(x, y), vorrq_u8(z, w))) < 128 {
            bad = vorrq_u8(bad, vqsubq_u8(was, end));
        } else {
            bad = vorrq_u8(bad, vorrq_u8(vorrq_u8(check(x, was), check(y, x)), vorrq_u8(check(z, y), check(w, z))));
        }
        (was, i) = (w, i + 64);
    }
    if vmaxvq_u8(bad) != 0 {
        return false;
    }
    // Reszta: od początku ostatniego znaku sprawdzonej części.
    let from = (i - 4..i).rev().find(|k| b[*k] & 0xc0 != 0x80).unwrap_or(i);
    std::str::from_utf8(&b[from..]).is_ok()
}
// Bity 0–15: które z 16 bajtów od p są równe x.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn hits(p: *const u8, n: usize, x: core::arch::aarch64::uint8x16_t) -> u64 {
    use core::arch::aarch64::*;
    let bits = vreinterpretq_u8_u64(vdupq_n_u64(0x8040_2010_0804_0201));
    let at = |k: usize| if k < n { vandq_u8(vceqq_u8(vld1q_u8(p.add(k)), x), bits) } else { vdupq_n_u8(0) };
    let (a, b) = (vpaddq_u8(at(0), at(16)), vpaddq_u8(at(32), at(48)));
    let all = vpaddq_u8(a, b);
    vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(all, all)))
}
// Woła f(i, bity) dla kolejnych 64 bajtów h od i: bit k oznacza, że h[i + k] == x.
#[inline(always)]
fn each_hits(h: &[u8], x: u8, mut f: impl FnMut(usize, u64)) {
    let (n, mut i) = (h.len(), 0);
    #[cfg(target_arch = "aarch64")]
    // SAFETY: odczyty kończą się przed n.
    unsafe {
        let v = core::arch::aarch64::vdupq_n_u8(x);
        while i + 64 <= n {
            f(i, hits(h.as_ptr().add(i), 64, v));
            i += 64;
        }
        let wide = (n - i) & !15;
        if wide > 0 {
            f(i, hits(h.as_ptr().add(i), wide, v));
            i += wide;
        }
        // Reszta: ostatnie 16 bajtów, a w krótszym tekście jego kopia z zerami na końcu.
        if i < n {
            let m = if n >= 16 {
                hits(h.as_ptr().add(n - 16), 16, v) >> (16 - (n - i))
            } else {
                let mut w = [0u8; 16];
                put(w.as_mut_ptr(), h.as_ptr(), n);
                hits(w.as_ptr(), 16, v) & ((1 << n) - 1)
            };
            return f(i, m);
        }
    }
    while i < n {
        let end = n.min(i + 64);
        f(i, h[i..end].iter().rev().fold(0, |m, b| m << 1 | (*b == x) as u64));
        i = end;
    }
}
// Bity bajtów x w najwyżej 64 bajtach h od i.
#[inline]
fn hits_at(h: &[u8], i: usize, x: u8) -> u64 {
    let (mut all, h) = (0, &h[i..h.len().min(i + 64)]);
    each_hits(h, x, |i, m| all |= m << i);
    all
}
// To samo dla tekstu. Zwykle leży w dużym buforze i nie na samym końcu, więc wolno czytać pełne 64 bajty.
#[inline(always)]
fn hits_in(t: &Str, i: usize, x: u8) -> u64 {
    #[cfg(target_arch = "aarch64")]
    if t.t == Tag::Buf {
        // SAFETY: bufor ma used gotowych bajtów, a odczyt kończy się przed nimi.
        unsafe {
            if t.at() + i + 64 <= (*t.buf()).used.get() as usize {
                let m = hits(t.p.add(i), 64, core::arch::aarch64::vdupq_n_u8(x));
                let left = t.n as usize - i;
                return if left < 64 { m & ((1 << left) - 1) } else { m };
            }
        }
    }
    hits_at(t.as_bytes(), i, x)
}
fn count_byte(h: &[u8], x: u8) -> usize {
    let mut n = 0;
    each_hits(h, x, |_, m| n += m.count_ones() as usize);
    n
}
// Zapisuje do `to` pozycje bajtów x w h, każdą powiększoną o base.
// SAFETY: `to` ma miejsce na count_byte(h, x) pozycji.
unsafe fn put_hits(h: &[u8], x: u8, base: u32, mut to: *mut u32) {
    each_hits(h, x, |i, mut m| {
        while m != 0 {
            // SAFETY: jak wyżej.
            unsafe {
                *to = base + i as u32 + m.trailing_zeros();
                to = to.add(1);
            }
            m &= m - 1;
        }
    });
}
// Początki kawałków tekstu rozdzielonego bajtem x: 0, a potem pozycja za każdym x. Na końcu n + 1.
fn cuts(h: &[u8], x: u8) -> Vec<u32> {
    // Duży tekst liczą wątki, każdy swoje kawałki.
    const PART: usize = 1 << 20;
    let parts = if h.len() > 2 * PART && par::ready() { h.len().div_ceil(PART) } else { 1 };
    let part = |k: usize| if parts == 1 { h } else { &h[k * PART..h.len().min((k + 1) * PART)] };
    let count: Vec<core::sync::atomic::AtomicUsize> = (0..parts).map(|_| core::sync::atomic::AtomicUsize::new(0)).collect();
    let all = |f: &dyn Fn(usize)| if parts == 1 { f(0) } else { par::run(parts, 6, f) };
    all(&|k| count[k].store(count_byte(part(k), x), Relaxed));
    let mut n = 1;
    for c in &count {
        n += c.swap(n, Relaxed);
    }
    let mut pos: Vec<u32> = Vec::with_capacity(n + 1);
    let to = pos.as_mut_ptr() as usize;
    // SAFETY: każda część pisze od swojego miejsca tyle pozycji, ile naliczyła.
    unsafe {
        *(to as *mut u32) = 0;
        all(&|k| put_hits(part(k), x, (k * PART + 1) as u32, (to as *mut u32).add(count[k].load(Relaxed))));
        *(to as *mut u32).add(n) = h.len() as u32 + 1;
        pos.set_len(n + 1);
    }
    pos
}
// contains(t, x) dla jednego znaku ASCII.
#[inline]
pub fn has_byte(t: &Str, x: u8) -> bool {
    if t.len() > WIDE { wide_has(t.as_bytes(), x) } else { scan(t, 0, &Not(x)) < t.len() }
}
// Od tylu bajtów jednego znaku szukają wątki.
const WIDE: usize = 2 << 20;
// Znak bywa blisko początku, więc tam szuka najpierw sam wątek programu.
#[cold]
#[inline(never)]
fn wide_has(h: &[u8], x: u8) -> bool {
    const PART: usize = 1 << 18;
    let (first, rest) = h.split_at(PART);
    if find_byte(first, 0, x) < PART {
        return true;
    }
    if !par::ready() {
        return find_byte(rest, 0, x) < rest.len();
    }
    let found = core::sync::atomic::AtomicBool::new(false);
    par::run(rest.len().div_ceil(PART), 6, &|k| {
        let part = &rest[k * PART..rest.len().min((k + 1) * PART)];
        if !found.load(core::sync::atomic::Ordering::Relaxed) && find_byte(part, 0, x) < part.len() {
            found.store(true, core::sync::atomic::Ordering::Relaxed);
        }
    });
    found.into_inner()
}
// Pierwszy bajt x w h od pozycji i albo h.len().
#[inline]
pub fn find_byte(h: &[u8], i: usize, x: u8) -> usize {
    scan_bytes(h, i, &Not(x))
}
// Początek to zwykle jeden znak, a wtedy nie trzeba wołać memcmp.
#[inline(always)]
pub fn starts_(t: &str, p: &str) -> bool {
    match p.as_bytes() {
        [x] => t.as_bytes().first() == Some(x),
        _ => t.starts_with(p),
    }
}
pub fn str_contains(t: &str, part: &str) -> bool {
    match part.as_bytes() {
        [] => true,
        [x] if t.len() > WIDE => wide_has(t.as_bytes(), *x),
        [x] => find_byte(t.as_bytes(), 0, *x) < t.len(),
        // Dwa bajty to częsty przypadek, np. separator i cudzysłów, a wtedy nie trzeba wołać memcmp.
        [x, y] => {
            let h = t.as_bytes();
            let mut i = find_byte(h, 0, *x);
            while i + 1 < h.len() {
                if h[i + 1] == *y {
                    return true;
                }
                i = find_byte(h, i + 1, *x);
            }
            false
        }
        // Kawałek bez swojego pierwszego bajtu w tekście nie wymaga zwykłego szukania.
        [x, ..] => {
            let i = find_byte(t.as_bytes(), 0, *x);
            t.len() - i >= part.len() && t.as_bytes()[i..].len() >= part.len() && t[i..].contains(part)
        }
    }
}
// `join(split(t, a), b)`: każde a w tekście zamienione na b.
pub fn swap_(t: &Str, a: &str, b: &str) -> Str {
    if a.is_empty() {
        return join_(&split_(t, a), b);
    }
    let h = t.as_bytes();
    let next = |i: usize| match a.as_bytes() {
        [x] => scan(t, i, &Not(*x)),
        _ => t[i..].find(a).map_or(h.len(), |k| i + k),
    };
    let first = next(0);
    if first == h.len() || a == b {
        return t.clone();
    }
    let (mut i, mut k) = (first, 0);
    while i < h.len() {
        k += 1;
        i = next(i + a.len());
    }
    let n = h.len() - k * a.len() + k * b.len();
    // SAFETY: wynik ma dokładnie n bajtów.
    unsafe {
        let mut w = [0u8; 16];
        let f = if n < 16 { std::ptr::null_mut() } else { Buf::new(n) };
        let mut d = if f.is_null() { w.as_mut_ptr() } else { Buf::data(f) };
        let (mut from, mut i) = (0, first);
        loop {
            put(d, h.as_ptr().add(from), i - from);
            d = d.add(i - from);
            if i == h.len() {
                break;
            }
            put(d, b.as_ptr(), b.len());
            d = d.add(b.len());
            from = i + a.len();
            i = next(from);
        }
        if f.is_null() {
            return Str::small(w.as_ptr(), n);
        }
        (*f).used.set(n as u32);
        Str::heap(f, 0, n)
    }
}
pub fn split_(t: &Str, p: &str) -> Strs {
    if p.is_empty() {
        if t.is_ascii() {
            return Strs::A(t.clone());
        }
        return Strs::of(t.encode_utf16().map(|u| Str::from(String::from_utf16_lossy(&[u]))).collect());
    }
    if t.len() + p.len() > u32::MAX as usize {
        return Strs::of(t.split(p).map(|x| t.part(x)).collect());
    }
    let pos = if let [x] = p.as_bytes() {
        // Krótki tekst: jedno przejście i pozycje w samej wartości, jeśli się mieszczą.
        if t.len() < 4096 {
            let (mut pos, mut n) = ([0u32; FEW], 1);
            each_hits(t.as_bytes(), *x, |i, mut m| {
                if n + m.count_ones() as usize >= FEW {
                    n = FEW;
                    return;
                }
                while m != 0 {
                    pos[n] = i as u32 + m.trailing_zeros() + 1;
                    (n, m) = (n + 1, m & (m - 1));
                }
            });
            if n < FEW {
                pos[n] = t.len() as u32 + 1;
                return Parts::of(t.clone(), 1, &pos[..n + 1]);
            }
        }
        cuts(t.as_bytes(), *x)
    } else {
        let mut pos = vec![0u32];
        pos.extend(t.match_indices(p).map(|(i, _)| (i + p.len()) as u32));
        pos.push((t.len() + p.len()) as u32);
        pos
    };
    Parts::from(t.clone(), p.len(), pos)
}
// Pozycje pierwszych bajtów znaków, czyli wszystkich poza 10xxxxxx. Zwraca ich liczbę.
// Każda ósemka bajtów zapisuje 8 miejsc, a następna przykrywa zbędne.
unsafe fn starts(b: &[u8], to: *mut u32) -> usize {
    let (mut k, mut i, n) = (0, 0, b.len());
    #[cfg(target_arch = "aarch64")]
    {
        use core::arch::aarch64::*;
        // Numery jedynek w liczbie od 0 do 255, od najmłodszej.
        static ONES: [[u8; 8]; 256] = {
            let mut all = [[0; 8]; 256];
            let mut m = 0;
            while m < 256 {
                let (mut j, mut k) = (0, 0);
                while j < 8 {
                    if m >> j & 1 == 1 {
                        all[m][k] = j as u8;
                        k += 1;
                    }
                    j += 1;
                }
                m += 1;
            }
            all
        };
        let bits = vcreate_u8(0x8040_2010_0804_0201);
        while i + 8 <= n {
            let start = vcgt_s8(vld1_s8(b.as_ptr().add(i) as *const i8), vdup_n_s8(-65));
            let m = vaddv_u8(vand_u8(start, bits)) as usize;
            let at = vmovl_u8(vld1_u8(ONES[m].as_ptr()));
            let from = vdupq_n_u32(i as u32);
            vst1q_u32(to.add(k), vaddw_u16(from, vget_low_u16(at)));
            vst1q_u32(to.add(k + 4), vaddw_u16(from, vget_high_u16(at)));
            (k, i) = (k + m.count_ones() as usize, i + 8);
        }
    }
    while i < n {
        *to.add(k) = i as u32;
        k += (b[i] & 0xc0 != 0x80) as usize;
        i += 1;
    }
    k
}
pub fn chars_(t: &Str) -> Strs {
    if scan(t, 0, &Low) == t.len() {
        return Strs::A(t.clone());
    }
    let mut pos: Vec<u32> = Vec::with_capacity(t.len() + 9);
    // SAFETY: starts zapisuje najwyżej tyle pozycji, ile bajtów ma tekst, i 8 miejsc zapasu.
    unsafe {
        let k = starts(t.as_bytes(), pos.as_mut_ptr());
        *pos.as_mut_ptr().add(k) = t.len() as u32;
        pos.set_len(k + 1);
    }
    Parts::from(t.clone(), 0, pos)
}

// Pomocnicy kodu z własnego generatora (native/).
#[path = "native/help.rs"]
#[cfg(sowa_native)]
pub mod help;
