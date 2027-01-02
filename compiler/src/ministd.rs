// Mała biblioteka standardowa gotowych programów na macOS (rust.rs kompiluje z nią runtime.rs i program).
//
// Prawdziwa `std` dodaje do każdego programu ok. 300 KB, głównie wypisywanie stosu przy panice, i zawsze
// tworzy osobny wątek na duży stos. Tu pod nazwami z `std` jest `core` i `alloc` z rustc oraz tylko te
// funkcje systemu, których używa runtime. Program działa w jednym wątku. Programy z zasobami Server (wątki
// i gniazda), Files i ExecutableFiles (katalogi) oraz wszystkie programy na innych systemach używają prawdziwej `std`.
#![no_std]
#![allow(clippy::new_without_default)]

extern crate alloc as alloc_crate;

pub use alloc_crate::{borrow, boxed, collections, fmt, format, rc, slice, str, string, vec};
pub use core::{any, cell, char, cmp, hash, hint, iter, mem, ops, ptr};

// Instrukcje procesora. Pytanie, czy procesor je ma, rozstrzyga się przy kompilacji: każdy Mac z ARM ma SHA-256,
// a na Intelu zostaje zwykły kod.
pub mod arch {
    pub use crate::is_aarch64_feature_detected;
    pub use core::arch::*;
}
#[macro_export]
macro_rules! is_aarch64_feature_detected {
    ($x:tt) => { cfg!(target_feature = $x) };
}
#[macro_export]
macro_rules! is_x86_feature_detected {
    ($x:tt) => { cfg!(target_feature = $x) };
}

pub mod alloc {
    pub use crate::System;
    pub use alloc_crate::alloc::*;
}
pub mod ffi {
    pub use alloc_crate::ffi::CString;
    pub use core::ffi::*;
    pub struct OsString(pub &'static CStr);
    impl OsString {
        pub fn to_str(&self) -> Option<&str> {
            self.0.to_str().ok()
        }
    }
}
pub mod prelude {
    // Resztę v1 rustc sam dodaje do każdego modułu programu `no_std`.
    pub mod own {
        pub use crate::Float;
        pub use alloc_crate::{borrow::ToOwned, boxed::Box, string::String, string::ToString, vec::Vec};
    }
    pub mod v1 {
        pub use super::own::*;
        pub use core::prelude::rust_2021::*;
    }
}

use core::cell::{Cell, OnceCell, RefCell};
use core::ffi::{c_char, c_int, c_void, CStr};
use prelude::v1::*;

#[link(name = "System")]
unsafe extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn calloc(n: usize, size: usize) -> *mut c_void;
    fn realloc(p: *mut c_void, n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn posix_memalign(to: *mut *mut c_void, align: usize, n: usize) -> c_int;
    fn write(fd: c_int, from: *const c_void, n: usize) -> isize;
    fn exit(code: c_int) -> !;
    fn _exit(code: c_int) -> !;
    fn getenv(name: *const c_char) -> *const c_char;
    fn _NSGetArgc() -> *mut c_int;
    fn _NSGetArgv() -> *mut *const *const c_char;
    fn isatty(fd: c_int) -> c_int;
    fn read(fd: c_int, to: *mut c_void, n: usize) -> isize;
    fn clock_gettime(id: c_int, to: *mut [i64; 2]) -> c_int;
    fn nanosleep(long: *const [i64; 2], rest: *mut [i64; 2]) -> c_int;
    fn strerror(code: c_int) -> *const c_char;
    fn __error() -> *mut c_int;
    fn floor(x: f64) -> f64;
    fn ceil(x: f64) -> f64;
    fn trunc(x: f64) -> f64;
    fn sqrt(x: f64) -> f64;
    fn fcntl(fd: c_int, what: c_int, ...) -> c_int;
    fn open(file: *const c_char, how: c_int, ...) -> c_int;
    fn signal(sig: c_int, on: usize) -> usize;
    fn sigaction(sig: c_int, new: *const Action, old: *mut Action) -> c_int;
    fn sigaltstack(new: *const AltStack, old: *mut AltStack) -> c_int;
    fn pthread_self() -> *mut c_void;
    fn pthread_get_stackaddr_np(t: *mut c_void) -> usize;
    fn pthread_get_stacksize_np(t: *mut c_void) -> usize;
}

// ---------- pamięć ----------

// Program wybiera go przez #[global_allocator] (runtime.rs). malloc wyrównuje do 16 bajtów.
pub struct System;
unsafe impl core::alloc::GlobalAlloc for System {
    #[inline]
    unsafe fn alloc(&self, l: core::alloc::Layout) -> *mut u8 {
        unsafe {
            if l.align() <= 16 {
                return malloc(l.size()) as *mut u8;
            }
            let mut p = ptr::null_mut();
            if posix_memalign(&mut p, l.align(), l.size()) == 0 { p as *mut u8 } else { ptr::null_mut() }
        }
    }
    #[inline]
    unsafe fn dealloc(&self, p: *mut u8, _: core::alloc::Layout) {
        unsafe { free(p as *mut c_void) }
    }
    #[inline]
    unsafe fn alloc_zeroed(&self, l: core::alloc::Layout) -> *mut u8 {
        unsafe {
            if l.align() <= 16 {
                return calloc(1, l.size()) as *mut u8;
            }
            let p = self.alloc(l);
            if !p.is_null() {
                ptr::write_bytes(p, 0, l.size());
            }
            p
        }
    }
    #[inline]
    unsafe fn realloc(&self, p: *mut u8, l: core::alloc::Layout, n: usize) -> *mut u8 {
        unsafe {
            if l.align() <= 16 {
                return realloc(p as *mut c_void, n) as *mut u8;
            }
            let new = self.alloc(core::alloc::Layout::from_size_align_unchecked(n, l.align()));
            if !new.is_null() {
                ptr::copy_nonoverlapping(p, new, n.min(l.size()));
                self.dealloc(p, l);
            }
            new
        }
    }
}

// ---------- jeden wątek ----------

// Wartość liczona przy pierwszym użyciu. Program nie tworzy wątków, więc może leżeć w zwykłym `static`.
pub struct Lazy<T: 'static> {
    cell: OnceCell<T>,
    init: fn() -> T,
}
unsafe impl<T> Sync for Lazy<T> {}
impl<T> Lazy<T> {
    pub const fn new(init: fn() -> T) -> Lazy<T> {
        Lazy { cell: OnceCell::new(), init }
    }
    #[inline]
    pub fn with<R>(&'static self, f: impl FnOnce(&T) -> R) -> R {
        f(self.cell.get_or_init(self.init))
    }
}
// Wartość ze stałej (`const { … }`) nie potrzebuje sprawdzania przy każdym użyciu.
pub struct Plain<T: 'static>(pub T);
unsafe impl<T> Sync for Plain<T> {}
impl<T> Plain<T> {
    #[inline]
    pub fn with<R>(&'static self, f: impl FnOnce(&T) -> R) -> R {
        f(&self.0)
    }
}
macro_rules! shortcuts {
    ($($s:ident)*) => {$(
        impl<T: Copy> $s<Cell<T>> {
            #[inline]
            pub fn get(&'static self) -> T {
                self.with(|x| x.get())
            }
            #[inline]
            pub fn set(&'static self, to: T) {
                self.with(|x| x.set(to))
            }
            #[inline]
            pub fn replace(&'static self, to: T) -> T {
                self.with(|x| x.replace(to))
            }
        }
        impl<T: Default> $s<RefCell<T>> {
            pub fn take(&'static self) -> T {
                self.with(|x| x.take())
            }
        }
    )*};
}
shortcuts!(Lazy Plain);
#[macro_export]
macro_rules! thread_local {
    ($($v:vis static $n:ident: $t:ty = $(const $c:block)? $($e:expr)?;)*) => {
        $($crate::local!($v $n: $t = $(const $c)? $($e)?);)*
    };
}
#[macro_export]
macro_rules! local {
    ($v:vis $n:ident: $t:ty = const $c:block) => {
        $v static $n: $crate::Plain<$t> = $crate::Plain($c);
    };
    ($v:vis $n:ident: $t:ty = $e:expr) => {
        $v static $n: $crate::Lazy<$t> = $crate::Lazy::new(|| $e);
    };
}
pub mod sync {
    pub use core::sync::atomic;
    pub struct OnceLock<T>(core::cell::OnceCell<T>);
    unsafe impl<T> Sync for OnceLock<T> {}
    impl<T> OnceLock<T> {
        pub const fn new() -> OnceLock<T> {
            OnceLock(core::cell::OnceCell::new())
        }
        pub fn get_or_init(&self, f: impl FnOnce() -> T) -> &T {
            self.0.get_or_init(f)
        }
        pub fn get(&self) -> Option<&T> {
            self.0.get()
        }
        pub fn set(&self, x: T) -> Result<(), T> {
            self.0.set(x)
        }
    }
}

// ---------- system ----------

pub mod process {
    pub fn exit(code: i32) -> ! {
        unsafe { super::exit(code) }
    }
}
pub mod env {
    use super::prelude::v1::*;
    pub fn var(name: &str) -> Result<String, ()> {
        let name = super::ffi::CString::new(name).map_err(|_| ())?;
        let p = unsafe { super::getenv(name.as_ptr()) };
        if p.is_null() {
            return Err(());
        }
        unsafe { super::CStr::from_ptr(p) }.to_str().map(String::from).map_err(|_| ())
    }
    pub fn var_os(name: &str) -> Option<String> {
        var(name).ok()
    }
    pub fn args_os() -> impl Iterator<Item = super::ffi::OsString> {
        unsafe {
            let (n, all) = (*super::_NSGetArgc() as usize, *super::_NSGetArgv());
            (0..n).map(move |i| super::ffi::OsString(super::CStr::from_ptr(*all.add(i))))
        }
    }
}
pub mod thread {
    pub fn sleep(long: super::time::Duration) {
        let mut t = [long.as_secs() as i64, long.subsec_nanos() as i64];
        // Sygnał przerywa sen, a w `t` zostaje reszta.
        while unsafe { super::nanosleep(&t, &mut t) } != 0 && super::io::Error::last_os_error().kind() == super::io::ErrorKind::Interrupted {}
    }
}
pub mod time {
    pub use core::time::Duration;
    pub struct SystemTime(Duration);
    pub const UNIX_EPOCH: SystemTime = SystemTime(Duration::ZERO);
    impl SystemTime {
        pub fn now() -> SystemTime {
            let mut t = [0i64; 2];
            unsafe { super::clock_gettime(0, &mut t) };
            SystemTime(Duration::new(t[0] as u64, t[1] as u32))
        }
        pub fn duration_since(&self, t: SystemTime) -> Result<Duration, ()> {
            self.0.checked_sub(t.0).ok_or(())
        }
    }
}
pub mod io {
    use super::prelude::v1::*;
    pub type Result<T> = core::result::Result<T, Error>;
    #[derive(Clone, Copy, PartialEq)]
    pub enum ErrorKind {
        Interrupted,
        BrokenPipe,
        InvalidData,
        Other,
    }
    pub struct Error {
        kind: ErrorKind,
        text: String,
        code: Option<i32>,
    }
    impl Error {
        pub fn new(kind: ErrorKind, text: &str) -> Error {
            Error { kind, text: text.into(), code: None }
        }
        pub fn last_os_error() -> Error {
            let code = unsafe { *super::__error() };
            let text = unsafe { super::CStr::from_ptr(super::strerror(code)) }.to_string_lossy();
            let kind = match code {
                4 => ErrorKind::Interrupted,
                32 => ErrorKind::BrokenPipe,
                _ => ErrorKind::Other,
            };
            Error { kind, text: super::format!("{} (os error {})", text, code), code: Some(code) }
        }
        pub fn kind(&self) -> ErrorKind {
            self.kind
        }
        pub fn raw_os_error(&self) -> Option<i32> {
            self.code
        }
    }
    impl core::fmt::Display for Error {
        fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
            f.write_str(&self.text)
        }
    }
    // Wynik funkcji systemu: liczba bajtów albo błąd.
    fn count(n: isize) -> Result<usize> {
        if n < 0 { Err(Error::last_os_error()) } else { Ok(n as usize) }
    }

    pub trait Read {
        fn read(&mut self, b: &mut [u8]) -> Result<usize>;
        fn read_to_end(&mut self, to: &mut Vec<u8>) -> Result<usize> {
            let start = to.len();
            loop {
                let have = to.len();
                to.resize(have + have.max(1 << 14), 0);
                let r = self.read(&mut to[have..]);
                to.truncate(have + *r.as_ref().unwrap_or(&0));
                match r {
                    Ok(0) => return Ok(have - start),
                    Err(e) if e.kind != ErrorKind::Interrupted => return Err(e),
                    _ => {}
                }
            }
        }
    }
    impl Read for &[u8] {
        fn read(&mut self, b: &mut [u8]) -> Result<usize> {
            let (now, rest) = self.split_at(self.len().min(b.len()));
            b[..now.len()].copy_from_slice(now);
            *self = rest;
            Ok(now.len())
        }
    }
    pub fn empty() -> &'static [u8] {
        &[]
    }

    pub trait Write {
        fn write_all(&mut self, b: &[u8]) -> Result<()>;
        fn flush(&mut self) -> Result<()> {
            Ok(())
        }
    }
    pub trait IsTerminal {
        fn is_terminal(&self) -> bool;
    }
    // Wejście albo wyjście programu, bez bufora.
    pub struct Fd(i32);
    pub fn stdin() -> Fd {
        Fd(0)
    }
    pub fn stdout() -> Fd {
        Fd(1)
    }
    pub fn stderr() -> Fd {
        Fd(2)
    }
    impl Fd {
        pub fn lock(self) -> Fd {
            self
        }
    }
    // Dłuższego odczytu i zapisu niż i32::MAX macOS nie przyjmuje.
    impl Read for Fd {
        fn read(&mut self, b: &mut [u8]) -> Result<usize> {
            count(unsafe { super::read(self.0, b.as_mut_ptr() as *mut _, b.len().min(1 << 30)) })
        }
    }
    impl Write for Fd {
        fn write_all(&mut self, mut b: &[u8]) -> Result<()> {
            while !b.is_empty() {
                match count(unsafe { super::write(self.0, b.as_ptr() as *const _, b.len().min(1 << 30)) }) {
                    Ok(n) => b = &b[n..],
                    Err(e) if e.kind != ErrorKind::Interrupted => return Err(e),
                    Err(_) => {}
                }
            }
            Ok(())
        }
    }
    impl IsTerminal for Fd {
        fn is_terminal(&self) -> bool {
            unsafe { super::isatty(self.0) == 1 }
        }
    }
}
#[macro_export]
macro_rules! println {
    ($($a:tt)*) => { $crate::line($crate::io::stdout(), $crate::format!($($a)*)) };
}
#[macro_export]
macro_rules! eprintln {
    ($($a:tt)*) => { $crate::line($crate::io::stderr(), $crate::format!($($a)*)) };
}
pub fn line(mut to: io::Fd, mut text: String) {
    text.push('\n');
    let _ = io::Write::write_all(&mut to, text.as_bytes());
}

// W `core` tych działań nie ma.
pub trait Float {
    fn floor(self) -> Self;
    fn ceil(self) -> Self;
    fn fract(self) -> Self;
    fn sqrt(self) -> Self;
}
impl Float for f64 {
    #[inline]
    fn floor(self) -> f64 {
        unsafe { floor(self) }
    }
    #[inline]
    fn ceil(self) -> f64 {
        unsafe { ceil(self) }
    }
    #[inline]
    fn fract(self) -> f64 {
        self - unsafe { trunc(self) }
    }
    #[inline]
    fn sqrt(self) -> f64 {
        unsafe { sqrt(self) }
    }
}

// ---------- początek i koniec ----------

#[panic_handler]
fn panic(p: &core::panic::PanicInfo) -> ! {
    eprintln!("{}", p);
    process::exit(101)
}
// Wołają to `core` i `alloc` skompilowane z rozwijaniem stosu. Ten program go nie ma.
#[unsafe(no_mangle)]
extern "C" fn rust_eh_personality() -> ! {
    process::exit(101)
}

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
static mut ALT: [u8; 1 << 16] = [0; 1 << 16];

static mut RESCUE: fn() = || {};
// Co zrobić po przepełnieniu stosu, zanim program się skończy.
pub fn on_overflow(f: fn()) {
    // SAFETY: program ma jeden wątek.
    unsafe { RESCUE = f }
}

static mut MORE: (usize, usize) = (0, 0);
// Pamięć z innymi stosami programu. Nie wolno w niej dotknąć tylko stron między stosami.
pub fn more_stack(at: usize, size: usize) {
    // SAFETY: jak w on_overflow.
    unsafe { MORE = (at, size) }
}

// Czy komunikaty są po polsku (SOWA_LANG=pl). Ustawia to prepare, bo obsługa sygnału nie może szukać zmiennej.
static mut POLISH: bool = false;

// Przepełniony stos: system wysyła sygnał, a jego obsługa ma własny stos.
extern "C" fn on_fault(sig: c_int, info: *const usize, _: *const c_void) {
    unsafe {
        let t = pthread_self();
        let end = pthread_get_stackaddr_np(t) - pthread_get_stacksize_np(t);
        // si_addr leży 24 bajty od początku siginfo_t.
        let at = *info.add(3);
        let (more, size) = MORE;
        if at < end + (1 << 16) && at + (1 << 20) > end || at >= more && at < more + size {
            RESCUE();
            let text = if POLISH { "błąd programu: zbyt głęboka rekurencja\n" } else { "program error: recursion is too deep\n" };
            write(2, text.as_ptr() as *const c_void, text.len());
            _exit(1);
        }
        signal(sig, 0);
    }
}

// Początek programu: `std::start!(f)` tworzy `main` dla systemu.
#[macro_export]
macro_rules! start {
    ($f:path) => {
        #[unsafe(export_name = "main")]
        extern "C" fn c_main() -> i32 {
            $crate::prepare();
            $f();
            0
        }
    };
}
// To samo co `std` przed main: zamknięte wejście i wyjścia zastępuje /dev/null, bo inaczej ich numer
// dostałby pierwszy otwarty plik, a zapis do zamkniętego potoku ma zwrócić błąd, a nie zakończyć program.
pub fn prepare() {
    unsafe {
        for fd in 0..3 {
            if fcntl(fd, 1) == -1 && open(c"/dev/null".as_ptr(), 2) == -1 {
                _exit(134);
            }
        }
        signal(13, 1);
        let lang = getenv(c"SOWA_LANG".as_ptr());
        POLISH = !lang.is_null() && CStr::from_ptr(lang) == c"pl";
        let alt = AltStack { at: &raw mut ALT as *mut u8, size: 1 << 16, flags: 0 };
        sigaltstack(&alt, ptr::null_mut());
        // SA_ONSTACK | SA_SIGINFO
        let a = Action { run: on_fault as *const () as usize, mask: 0, flags: 0x41 };
        sigaction(10, &a, ptr::null_mut());
        sigaction(11, &a, ptr::null_mut());
    }
}
