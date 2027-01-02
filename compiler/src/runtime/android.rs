// Okno i dźwięk w aplikacji na Androida. Kompiluje je tylko build.rs, do szablonu dla `sowa build --target android`.
//
// Aplikacja to biblioteka, którą ładuje NativeActivity z systemu, więc nie ma w niej Javy. Działają w niej dwa wątki:
// główny woła system, gdy pojawia się okno albo palec, a program ma własny. Pamięć w ministd.rs jest dla jednego
// wątku, więc funkcje wołane przez system niczego tu nie przydzielają: odkładają zdarzenia do SHARED, a zabiera je show.
use super::sound::{fill, Place, Queue};
use super::*;
use core::sync::atomic::{AtomicBool, AtomicPtr, Ordering::Relaxed};
use std::ffi::c_void;
use std::ptr::null_mut;

type Ptr = *mut c_void;
type Start = extern "C" fn(Ptr) -> Ptr;

#[link(name = "c")]
unsafe extern "C" {
    fn mmap(at: Ptr, size: usize, rights: c_int, flags: c_int, file: c_int, from: i64) -> Ptr;
    fn mprotect(at: Ptr, size: usize, rights: c_int) -> c_int;
    fn pthread_attr_init(attr: *mut Words) -> c_int;
    fn pthread_attr_setstack(attr: *mut Words, at: Ptr, size: usize) -> c_int;
    fn pthread_create(thread: *mut c_long, attr: *const Words, run: Start, with: Ptr) -> c_int;
    fn pthread_join(thread: c_long, out: *mut Ptr) -> c_int;
    fn pthread_mutex_lock(m: *mut Words) -> c_int;
    fn pthread_mutex_unlock(m: *mut Words) -> c_int;
    fn pthread_cond_wait(c: *mut Words, m: *mut Words) -> c_int;
    fn pthread_cond_signal(c: *mut Words) -> c_int;
    fn clock_gettime(clock: c_int, t: *mut [i64; 2]) -> c_int;
    fn _exit(code: c_int) -> !;
    // Początek programu z `std::start!`.
    fn sowa_main() -> c_int;
}
#[link(name = "android")]
unsafe extern "C" {
    fn ALooper_forThread() -> Ptr;
    fn AInputQueue_attachLooper(queue: Ptr, looper: Ptr, id: c_int, run: extern "C" fn(c_int, c_int, Ptr) -> c_int, with: Ptr);
    fn AInputQueue_detachLooper(queue: Ptr);
    fn AInputQueue_getEvent(queue: Ptr, event: *mut Ptr) -> i32;
    fn AInputQueue_preDispatchEvent(queue: Ptr, event: Ptr) -> i32;
    fn AInputQueue_finishEvent(queue: Ptr, event: Ptr, handled: c_int);
    fn AInputEvent_getType(event: Ptr) -> i32;
    fn AMotionEvent_getAction(event: Ptr) -> i32;
    fn AMotionEvent_getPointerCount(event: Ptr) -> usize;
    fn AMotionEvent_getPointerId(event: Ptr, i: usize) -> i32;
    fn AMotionEvent_getX(event: Ptr, i: usize) -> f32;
    fn AMotionEvent_getY(event: Ptr, i: usize) -> f32;
    fn AConfiguration_new() -> Ptr;
    fn AConfiguration_delete(c: Ptr);
    fn AConfiguration_fromAssetManager(c: Ptr, assets: Ptr);
    fn AConfiguration_getLanguage(c: Ptr, out: *mut [u8; 2]);
    fn ANativeActivity_finish(activity: *mut Activity);
    fn ANativeWindow_getWidth(window: Ptr) -> i32;
    fn ANativeWindow_getHeight(window: Ptr) -> i32;
    fn ANativeWindow_setBuffersGeometry(window: Ptr, w: i32, h: i32, format: i32) -> i32;
    fn ANativeWindow_setFrameRate(window: Ptr, rate: f32, kind: i8) -> i32;
    fn ANativeWindow_lock(window: Ptr, out: *mut Screen, part: Ptr) -> i32;
    fn ANativeWindow_unlockAndPost(window: Ptr) -> i32;
}

// pthread_mutex_t (40 B), pthread_cond_t (48 B) i pthread_attr_t (56 B). Dwa pierwsze zaczynają od samych zer.
type Words = [u64; 8];

// ANativeActivity
#[repr(C)]
pub struct Activity {
    calls: *mut Calls,
    vm: Ptr,
    env: Env,
    me: Ptr,
    data: Ptr,
    outside: Ptr,
    version: i32,
    own: Ptr,
    assets: Ptr,
    // Dalszego pola program nie używa.
}
// ANativeActivityCallbacks
#[repr(C)]
struct Calls {
    start: Ptr,
    resume: Ptr,
    save: Ptr,
    pause: Ptr,
    stop: Ptr,
    destroy: extern "C" fn(*mut Activity),
    focus: extern "C" fn(*mut Activity, c_int),
    window_new: extern "C" fn(*mut Activity, Ptr),
    window_resized: extern "C" fn(*mut Activity, Ptr),
    window_redraw: Ptr,
    window_gone: extern "C" fn(*mut Activity, Ptr),
    input_new: extern "C" fn(*mut Activity, Ptr),
    input_gone: extern "C" fn(*mut Activity, Ptr),
    content: Ptr,
    config: Ptr,
    memory: Ptr,
}
// ANativeWindow_Buffer
#[repr(C)]
struct Screen {
    width: i32,
    height: i32,
    // Ile punktów w pamięci zajmuje wiersz.
    stride: i32,
    format: i32,
    dots: *mut u32,
    reserved: [u32; 6],
}

// ---------- to, co dzielą oba wątki ----------

#[derive(Clone, Copy)]
enum Touch {
    Down,
    Move,
    Up,
    // System zabrał palce, np. na gest powrotu.
    Cancel,
}
struct Shared {
    window: Ptr,
    // Ile ekranu zabiera wycięcie: lewo, góra, prawo, dół.
    cut: [i32; 4],
    touches: [(Touch, usize, f32, f32); 256],
    count: usize,
    // Link, którym ktoś otworzył aplikację, albo null. Pamięć dała Java i nikt jej nie zwalnia.
    link: *const c_char,
}
static mut LOCK: Words = [0; 8];
static mut READY: Words = [0; 8];
static mut SHARED: Shared = Shared { window: null_mut(), cut: [0; 4], touches: [(Touch::Cancel, 0, 0.0, 0.0); 256], count: 0, link: null_mut() };

fn shared<T>(f: impl FnOnce(&mut Shared) -> T) -> T {
    // SAFETY: SHARED czyta i zmienia tylko ta funkcja, pod blokadą.
    unsafe {
        pthread_mutex_lock(&raw mut LOCK);
        let out = f(&mut *(&raw mut SHARED));
        pthread_mutex_unlock(&raw mut LOCK);
        out
    }
}
// To samo, gdy okno jest na ekranie. W tle go nie ma, więc program stoi tu, aż człowiek do niego wróci. Dopóki `f`
// działa, system nie zabierze okna, bo window_gone czeka na blokadę.
fn with_window<T>(f: impl FnOnce(&mut Shared) -> T) -> T {
    shared(|s| {
        while s.window.is_null() {
            // SAFETY: blokadę trzyma `shared`.
            unsafe { pthread_cond_wait(&raw mut READY, &raw mut LOCK) };
        }
        f(s)
    })
}

// ---------- główny wątek ----------

static ACTIVITY: AtomicPtr<Activity> = AtomicPtr::new(null_mut());

// Woła to system po załadowaniu biblioteki.
#[unsafe(no_mangle)]
pub extern "C" fn ANativeActivity_onCreate(a: *mut Activity, _: Ptr, _: usize) {
    // SAFETY: system trzyma `a` do destroy, a tam kończy się cała aplikacja.
    unsafe {
        let calls = &raw mut *(*a).calls;
        (&raw mut (*calls).destroy).write(destroy);
        (&raw mut (*calls).focus).write(focus);
        (&raw mut (*calls).window_new).write(window_new);
        (&raw mut (*calls).window_resized).write(window_resized);
        (&raw mut (*calls).window_gone).write(window_gone);
        (&raw mut (*calls).input_new).write(input_new);
        (&raw mut (*calls).input_gone).write(input_gone);
        let link = opened_with(a);
        if !link.is_null() {
            shared(|s| s.link = link);
        }
        // Link otwarty, gdy aplikacja już działa, daje jej drugie okno. Program jest jeden i przechodzi do niego,
        // a stare okno znika.
        let old = ACTIVITY.swap(a, Relaxed);
        if !old.is_null() {
            return ANativeActivity_finish(old);
        }
        // Stos taki jak na macOS: rekurencja działa tak samo głęboko. Pamięć zajmuje dopiero to, czego program użyje.
        const STACK: usize = 512 << 20;
        const GUARD: usize = 1 << 20;
        // MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE
        let at = mmap(null_mut(), STACK, 3, 0x4022, -1, 0);
        let mut attr: Words = [0; 8];
        let mut thread = 0;
        if at as isize == -1 || mprotect(at, GUARD, 0) != 0 || pthread_attr_init(&mut attr) != 0 || pthread_attr_setstack(&mut attr, at, STACK) != 0 {
            return leave();
        }
        std::app(at as usize + GUARD, leave);
        if pthread_create(&mut thread, &attr, program, null_mut()) != 0 {
            leave()
        }
    }
}
extern "C" fn program(_: Ptr) -> Ptr {
    // SAFETY: std::start! tworzy tę funkcję, a woła ją tylko ten wątek.
    unsafe { sowa_main() };
    std::process::exit(0)
}
// Koniec programu zamyka aplikację. Sam koniec procesu system uznałby za awarię i mógłby uruchomić ją od nowa.
fn leave() {
    // SAFETY: tę funkcję wolno wołać z każdego wątku.
    unsafe { ANativeActivity_finish(ACTIVITY.load(Relaxed)) }
}
extern "C" fn destroy(a: *mut Activity) {
    if a == ACTIVITY.load(Relaxed) {
        // SAFETY: nic już nie działa dla człowieka. Bez tego wątek programu czekałby w tle na okno.
        unsafe { _exit(0) }
    }
}
extern "C" fn focus(a: *mut Activity, has: c_int) {
    if has != 0 {
        hide_bars(a);
    }
}
extern "C" fn window_new(a: *mut Activity, window: Ptr) {
    let cut = cutout(a);
    // SAFETY: okno żyje do window_gone. 0 na 0 to rozmiar ekranu, a 2 to RGBX po bajcie.
    unsafe {
        ANativeWindow_setBuffersGeometry(window, 0, 0, 2);
        ANativeWindow_setFrameRate(window, 60.0, 0);
    }
    shared(|s| {
        s.window = window;
        s.cut = cut.unwrap_or(s.cut);
        // SAFETY: budzi tylko wątek programu.
        unsafe { pthread_cond_signal(&raw mut READY) };
    });
}
// Także po obróceniu telefonu.
extern "C" fn window_resized(a: *mut Activity, _: Ptr) {
    if let Some(cut) = cutout(a) {
        shared(|s| s.cut = cut);
    }
}
extern "C" fn window_gone(_: *mut Activity, window: Ptr) {
    shared(|s| {
        // Nowe okno pojawia się, zanim zniknie stare.
        if s.window == window {
            s.window = null_mut();
        }
    });
}
extern "C" fn input_new(_: *mut Activity, queue: Ptr) {
    // SAFETY: główny wątek ma pętlę zdarzeń. -2 to ALOOPER_POLL_CALLBACK.
    unsafe { AInputQueue_attachLooper(queue, ALooper_forThread(), -2, input, queue) }
}
extern "C" fn input_gone(_: *mut Activity, queue: Ptr) {
    // SAFETY: kolejkę z input_new system zwalnia dopiero po tej funkcji.
    unsafe { AInputQueue_detachLooper(queue) }
}
extern "C" fn input(_: c_int, _: c_int, queue: Ptr) -> c_int {
    // SAFETY: system woła to tylko między input_new a input_gone.
    unsafe {
        let mut e = null_mut();
        while AInputQueue_getEvent(queue, &mut e) >= 0 {
            if AInputQueue_preDispatchEvent(queue, e) != 0 {
                continue;
            }
            // 2 to dotyk i mysz. Resztę, np. przycisk powrotu, obsługuje system.
            let touch = AInputEvent_getType(e) == 2;
            if touch {
                motion(e);
            }
            AInputQueue_finishEvent(queue, e, touch as c_int);
        }
    }
    1
}
unsafe fn motion(e: Ptr) {
    let action = AMotionEvent_getAction(e);
    // Numer palca, którego dotyczy początek albo koniec dotyku.
    let which = (action >> 8 & 0xff) as usize;
    let (kind, from, to) = match action & 0xff {
        0 | 5 => (Touch::Down, which, which + 1),
        1 | 6 => (Touch::Up, which, which + 1),
        2 => (Touch::Move, 0, AMotionEvent_getPointerCount(e)),
        3 => (Touch::Cancel, 0, 1),
        // Kursor bez wciśniętego przycisku, kółko myszy.
        _ => return,
    };
    shared(|s| {
        for i in from..to {
            if s.count == s.touches.len() {
                // Program długo nie wołał show. Lepiej zgubić stare dotknięcia, niż zostawić palec na zawsze.
                s.touches[0].0 = Touch::Cancel;
                s.count = 1;
            }
            s.touches[s.count] = (kind, AMotionEvent_getPointerId(e, i) as usize, AMotionEvent_getX(e, i), AMotionEvent_getY(e, i));
            s.count += 1;
        }
    });
}

// ---------- to, co umie tylko Java ----------

// Funkcje JNI po ich miejscach w tablicy JNINativeInterface.
type Env = *const *const [*const c_void; 229];
struct Java(Env);
impl Java {
    unsafe fn class(&self, name: &CStr) -> Ptr {
        let f: unsafe extern "C" fn(Env, *const c_char) -> Ptr = core::mem::transmute((**self.0)[6]);
        f(self.0, name.as_ptr())
    }
    // Wołanie metody: null albo zero, gdy się nie udało. Metody statyczne mają w tablicy osobne funkcje.
    unsafe fn call(&self, on: Ptr, fixed: bool, name: &CStr, types: &CStr, args: &[i64]) -> u64 {
        if on.is_null() {
            return 0;
        }
        let of: unsafe extern "C" fn(Env, Ptr) -> Ptr = core::mem::transmute((**self.0)[31]);
        let class = if fixed { on } else { of(self.0, on) };
        let find: unsafe extern "C" fn(Env, Ptr, *const c_char, *const c_char) -> Ptr = core::mem::transmute((**self.0)[if fixed { 113 } else { 33 }]);
        let method = find(self.0, class, name.as_ptr(), types.as_ptr());
        let mut out = 0;
        if !method.is_null() {
            // Object, int albo void, każda z listą argumentów w tablicy.
            let at = match (types.to_bytes().last(), fixed) {
                (Some(b';'), false) => 36,
                (Some(b';'), true) => 116,
                (Some(b'I'), true) => 131,
                _ => 63,
            };
            let run: unsafe extern "C" fn(Env, Ptr, Ptr, *const i64) -> u64 = core::mem::transmute((**self.0)[at]);
            out = run(self.0, on, method, args.as_ptr());
        }
        let failed: unsafe extern "C" fn(Env) -> u8 = core::mem::transmute((**self.0)[228]);
        if failed(self.0) != 0 {
            let clear: unsafe extern "C" fn(Env) = core::mem::transmute((**self.0)[17]);
            clear(self.0);
            return 0;
        }
        out
    }
    unsafe fn object(&self, on: Ptr, name: &CStr, types: &CStr, args: &[i64]) -> Ptr {
        self.call(on, false, name, types, args) as Ptr
    }
    // Nowy obiekt, bez argumentów.
    unsafe fn new(&self, class: Ptr) -> Ptr {
        let find: unsafe extern "C" fn(Env, Ptr, *const c_char, *const c_char) -> Ptr = core::mem::transmute((**self.0)[33]);
        let make: unsafe extern "C" fn(Env, Ptr, Ptr, *const i64) -> Ptr = core::mem::transmute((**self.0)[30]);
        make(self.0, class, find(self.0, class, c"<init>".as_ptr(), c"()V".as_ptr()), null_mut())
    }
    // Tekst w Javie jest w UTF-16.
    unsafe fn text(&self, t: &[u16]) -> i64 {
        let f: unsafe extern "C" fn(Env, *const u16, i32) -> Ptr = core::mem::transmute((**self.0)[163]);
        f(self.0, t.as_ptr(), t.len() as i32) as i64
    }
    unsafe fn field(&self, of: Ptr, name: &CStr) -> i32 {
        let class: unsafe extern "C" fn(Env, Ptr) -> Ptr = core::mem::transmute((**self.0)[31]);
        let find: unsafe extern "C" fn(Env, Ptr, *const c_char, *const c_char) -> Ptr = core::mem::transmute((**self.0)[94]);
        let read: unsafe extern "C" fn(Env, Ptr, Ptr) -> i32 = core::mem::transmute((**self.0)[100]);
        read(self.0, of, find(self.0, class(self.0, of), name.as_ptr(), c"I".as_ptr()))
    }
}
// Widok całego okna i rodzaj odstępów z WindowInsets.Type.
unsafe fn view(a: *mut Activity, kind: &CStr) -> (Java, Ptr, i64) {
    let j = Java((*a).env);
    let window = j.object((*a).me, c"getWindow", c"()Landroid/view/Window;", &[]);
    let view = j.object(window, c"getDecorView", c"()Landroid/view/View;", &[]);
    let kind = j.call(j.class(c"android/view/WindowInsets$Type"), true, kind, c"()I", &[]) as i32;
    (j, view, kind as i64)
}
// Obraz pod wycięciem byłby zasłonięty. None: okno nie ma jeszcze odstępów.
fn cutout(a: *mut Activity) -> Option<[i32; 4]> {
    // SAFETY: główny wątek, więc `env` jest jego, a obiekty żyją do powrotu do systemu.
    unsafe {
        let (j, view, kind) = view(a, c"displayCutout");
        let all = j.object(view, c"getRootWindowInsets", c"()Landroid/view/WindowInsets;", &[]);
        let cut = j.object(all, c"getInsets", c"(I)Landroid/graphics/Insets;", &[kind]);
        (!cut.is_null()).then(|| [c"left", c"top", c"right", c"bottom"].map(|side| j.field(cut, side)))
    }
}
// Paski z zegarem i z powrotem. Wysuwa je ruch palcem od brzegu, a potem same znikają.
fn hide_bars(a: *mut Activity) {
    // SAFETY: jak w cutout.
    unsafe {
        let (j, view, kind) = view(a, c"systemBars");
        let bars = j.object(view, c"getWindowInsetsController", c"()Landroid/view/WindowInsetsController;", &[]);
        // BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        j.call(bars, false, c"setSystemBarsBehavior", c"(I)V", &[2]);
        j.call(bars, false, c"hide", c"(I)V", &[kind]);
    }
}

// Link, którym system otworzył to okno, albo null. Zwykłe uruchomienie go nie ma.
unsafe fn opened_with(a: *mut Activity) -> *const c_char {
    let j = Java((*a).env);
    let intent = j.object((*a).me, c"getIntent", c"()Landroid/content/Intent;", &[]);
    let link = j.object(intent, c"getDataString", c"()Ljava/lang/String;", &[]);
    if link.is_null() {
        return null_mut();
    }
    let f: unsafe extern "C" fn(Env, Ptr, Ptr) -> *const c_char = core::mem::transmute((**j.0)[169]);
    f(j.0, link, null_mut())
}
// Otwiera „Udostępnij”. Javę może wołać tylko wątek, który się u niej zgłosił, a wątek programu ma własny stos,
// więc robi to krótki osobny wątek.
fn share(text: &[u16]) {
    extern "C" fn run(text: Ptr) -> Ptr {
        // SAFETY: tekst żyje, bo `share` czeka na koniec tego wątku, a okno żyje do destroy. Liczby to miejsca
        // funkcji AttachCurrentThread i DetachCurrentThread w tablicy JNIInvokeInterface.
        unsafe {
            let a = ACTIVITY.load(Relaxed);
            let vm = (*a).vm as *const *const [*const c_void; 8];
            let join: unsafe extern "C" fn(Ptr, *mut Env, Ptr) -> c_int = core::mem::transmute((**vm)[4]);
            let leave: unsafe extern "C" fn(Ptr) -> c_int = core::mem::transmute((**vm)[5]);
            let mut env: Env = null_mut();
            if join((*a).vm, &mut env, null_mut()) != 0 {
                return null_mut();
            }
            let j = Java(env);
            let word = |t: &str| {
                let mut out = [0; 32];
                let count = t.encode_utf16().zip(&mut out).map(|(from, to)| *to = from).count();
                j.text(&out[..count])
            };
            let text = j.text(*(text as *const &[u16]));
            let class = j.class(c"android/content/Intent");
            let send = j.new(class);
            let same = |name, types, args: &[i64]| j.call(send, false, name, types, args);
            same(c"setAction", c"(Ljava/lang/String;)Landroid/content/Intent;", &[word("android.intent.action.SEND")]);
            same(c"setType", c"(Ljava/lang/String;)Landroid/content/Intent;", &[word("text/plain")]);
            same(c"putExtra", c"(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;", &[word("android.intent.extra.TEXT"), text]);
            // Bez createChooser system pytałby, czy zawsze wysyłać tą samą aplikacją.
            let list = j.call(class, true, c"createChooser", c"(Landroid/content/Intent;Ljava/lang/CharSequence;)Landroid/content/Intent;", &[send as i64, 0]);
            j.call((*a).me, false, c"startActivity", c"(Landroid/content/Intent;)V", &[list as i64]);
            leave((*a).vm);
        }
        null_mut()
    }
    let mut thread = 0;
    // SAFETY: `text` żyje do pthread_join.
    unsafe {
        if pthread_create(&mut thread, null_mut(), run, &raw const text as Ptr) == 0 {
            pthread_join(thread, null_mut());
        }
    }
}

// ---------- okno, wątek programu ----------

#[derive(Default)]
struct State {
    touch: Fingers,
    // Gdzie na ekranie leży ostatni obraz: lewy górny róg i rozmiar.
    place: [usize; 4],
    last: f64,
}
struct Android(RefCell<State>);
pub fn window() -> Box<dyn WindowApi> {
    Box::new(Android(RefCell::default()))
}

// Ekran bez wycięcia: lewy górny róg i rozmiar.
fn room(s: &Shared, wide: i32, high: i32) -> [usize; 4] {
    let [left, top, right, bottom] = s.cut;
    [left, top, (wide - left - right).max(1), (high - top - bottom).max(1)].map(|x| x.max(0) as usize)
}
// Obraz wypełnia całą szerokość albo wysokość, więc powiększenie bywa ułamkowe, tak jak na iPhonie.
fn place([left, top, w, h]: [usize; 4], (wide, high): (usize, usize)) -> [usize; 4] {
    let (w2, h2) = if w * high < h * wide { (w, (w * high / wide).max(1)) } else { ((h * wide / high).max(1), h) };
    [left + (w - w2) / 2, top + (h - h2) / 2, w2, h2]
}
fn now() -> f64 {
    let mut t = [0; 2];
    // SAFETY: 1 to CLOCK_MONOTONIC.
    unsafe { clock_gettime(1, &mut t) };
    t[0] as f64 + t[1] as f64 / 1e9
}

// Obraz w pamięci ekranu, a wokół czarno. Zwraca jego miejsce.
unsafe fn draw(s: &Shared, pixels: &[u32], (wide, high): (usize, usize)) -> Option<[usize; 4]> {
    let mut to = core::mem::zeroed::<Screen>();
    if ANativeWindow_lock(s.window, &mut to, null_mut()) != 0 {
        return None;
    }
    let stride = to.stride as usize;
    let all = std::slice::from_raw_parts_mut(to.dots, stride * to.height as usize);
    let at = place(room(s, to.width, to.height), (wide, high));
    let [left, top, w, h] = at;
    // Wycięcie większe od okna nie zdarza się, ale podaje je inny wątek niż rozmiar.
    if left + w > to.width as usize || top + h > to.height as usize {
        all.fill(0);
        ANativeWindow_unlockAndPost(s.window);
        return None;
    }
    all[..top * stride].fill(0);
    all[(top + h) * stride..].fill(0);
    let mut before = usize::MAX;
    for y in 0..h {
        let (from, row) = (y * high / h, (top + y) * stride);
        if from == before {
            // Ten sam wiersz obrazu co wyżej.
            all.copy_within(row - stride..row, row);
            continue;
        }
        before = from;
        let line = &pixels[from * wide..(from + 1) * wide];
        let (out, rest) = all[row..row + stride].split_at_mut(left + w);
        rest.fill(0);
        let (edge, out) = out.split_at_mut(left);
        edge.fill(0);
        // W pamięci ekranu pierwszy jest czerwony, a w naszych kolorach niebieski.
        let color = |c: u32| c.swap_bytes() >> 8;
        if w == wide {
            for (to, c) in out.iter_mut().zip(line) {
                *to = color(*c);
            }
        } else if w > wide {
            let mut from = 0;
            for (x, c) in line.iter().enumerate() {
                let to = (x + 1) * w / wide;
                out[from..to].fill(color(*c));
                from = to;
            }
        } else {
            for (x, to) in out.iter_mut().enumerate() {
                *to = color(line[x * wide / w]);
            }
        }
    }
    ANativeWindow_unlockAndPost(s.window);
    Some(at)
}

impl WindowApi for Android {
    // Aplikację zamyka system, razem z programem.
    fn is_open(&self) -> bool {
        true
    }
    fn show(&self, pixels: Vec<u32>, width: usize) -> Result<(), Ctl> {
        out_flush();
        let s = &mut *self.0.borrow_mut();
        let size = (width, pixels.len() / width);
        s.touch.size = size;
        with_window(|all| {
            // SAFETY: okno jest na ekranie i zostanie do końca tej funkcji.
            if let Some(at) = unsafe { draw(all, &pixels, size) } {
                s.place = at;
            }
        });
        // Stałe tempo, jak na macOS: następny obraz 1/60 s po poprzednim, bez nadrabiania zaległych.
        const FRAME: f64 = 1.0 / 60.0;
        let t = now();
        let next = s.last + FRAME;
        s.last = if next < t || next > t + FRAME { t } else { next };
        std::thread::sleep(std::time::Duration::from_secs_f64((s.last - t).max(0.0)));
        let [left, top, w, h] = s.place.map(|x| x as f64);
        shared(|all| {
            for (kind, id, x, y) in &all.touches[..all.count] {
                let mut at = |new| s.touch.at(*id, new, (*x as f64 - left, *y as f64 - top), (w, h));
                match kind {
                    Touch::Down => at(true),
                    Touch::Move => at(false),
                    Touch::Up => s.touch.down.retain(|f| f.0 != *id),
                    Touch::Cancel => s.touch.down.clear(),
                }
            }
            all.count = 0;
        });
        Ok(())
    }
    // Okno nie ma paska z tytułem.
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
        std::mem::take(&mut self.0.borrow_mut().touch.touched)
    }
    fn fingers(&self) -> Vec<i64> {
        self.0.borrow().touch.points()
    }
    fn size(&self) -> Result<(i64, i64), Ctl> {
        // SAFETY: okno jest na ekranie.
        let [_, _, w, h] = with_window(|s| unsafe { room(s, ANativeWindow_getWidth(s.window), ANativeWindow_getHeight(s.window)) });
        Ok((w as i64, h as i64))
    }
    fn language(&self) -> String {
        let mut two = [0; 2];
        // SAFETY: aplikacja żyje do końca programu, a ustawienia są tylko na czas pytania.
        unsafe {
            let c = AConfiguration_new();
            AConfiguration_fromAssetManager(c, (*ACTIVITY.load(Relaxed)).assets);
            AConfiguration_getLanguage(c, &mut two);
            AConfiguration_delete(c);
        }
        String::from_utf8_lossy(&two).into_owned()
    }
    fn share(&self, text: &str) -> Result<(), Ctl> {
        share(&text.encode_utf16().collect::<Vec<_>>());
        Ok(())
    }
    fn opened_link(&self) -> String {
        let link = shared(|s| std::mem::replace(&mut s.link, null_mut()));
        // SAFETY: tekst z opened_with kończy się zerem i nikt go nie zwalnia.
        if link.is_null() { String::new() } else { unsafe { CStr::from_ptr(link) }.to_string_lossy().into_owned() }
    }
}

// ---------- dźwięk (AAudio) ----------

#[link(name = "aaudio")]
unsafe extern "C" {
    fn AAudio_createStreamBuilder(out: *mut Ptr) -> i32;
    fn AAudioStreamBuilder_setFormat(b: Ptr, format: i32);
    fn AAudioStreamBuilder_setChannelCount(b: Ptr, count: i32);
    fn AAudioStreamBuilder_setSampleRate(b: Ptr, rate: i32);
    fn AAudioStreamBuilder_setPerformanceMode(b: Ptr, mode: i32);
    fn AAudioStreamBuilder_setUsage(b: Ptr, usage: i32);
    fn AAudioStreamBuilder_setDataCallback(b: Ptr, run: extern "C" fn(Ptr, Ptr, *mut i16, i32) -> i32, with: Ptr);
    fn AAudioStreamBuilder_setErrorCallback(b: Ptr, run: extern "C" fn(Ptr, Ptr, i32), with: Ptr);
    fn AAudioStreamBuilder_openStream(b: Ptr, out: *mut Ptr) -> i32;
    fn AAudioStreamBuilder_delete(b: Ptr) -> i32;
    fn AAudioStream_requestStart(stream: Ptr) -> i32;
    fn AAudioStream_close(stream: Ptr) -> i32;
}

extern "C" fn render(_: Ptr, place: Ptr, out: *mut i16, count: i32) -> i32 {
    // SAFETY: to Place z `open`, a system daje miejsce na `count` próbek.
    unsafe { fill(&*(place as *const Place), std::slice::from_raw_parts_mut(out, count as usize)) };
    0
}
// Wyjście zniknęło, np. ktoś odłączył słuchawki. Zamknąć go stąd nie wolno, więc robi to następne play.
static LOST: AtomicBool = AtomicBool::new(false);
extern "C" fn lost(_: Ptr, _: Ptr, _: i32) {
    LOST.store(true, Relaxed);
}
// None: nie ma na czym grać.
fn open(place: &'static Place) -> Option<Ptr> {
    LOST.store(false, Relaxed);
    // SAFETY: wszystkie funkcje są w systemie od Androida 9, a aplikacja wymaga 11.
    unsafe {
        let (mut b, mut stream) = (null_mut(), null_mut());
        if AAudio_createStreamBuilder(&mut b) != 0 {
            return None;
        }
        // Liczby 16-bitowe, mała zwłoka, dźwięk z gry.
        AAudioStreamBuilder_setFormat(b, 1);
        AAudioStreamBuilder_setChannelCount(b, 1);
        AAudioStreamBuilder_setSampleRate(b, 44100);
        AAudioStreamBuilder_setPerformanceMode(b, 12);
        AAudioStreamBuilder_setUsage(b, 14);
        AAudioStreamBuilder_setDataCallback(b, render, &raw const *place as Ptr);
        AAudioStreamBuilder_setErrorCallback(b, lost, null_mut());
        let opened = AAudioStreamBuilder_openStream(b, &mut stream) == 0;
        AAudioStreamBuilder_delete(b);
        if opened && AAudioStream_requestStart(stream) != 0 {
            AAudioStream_close(stream);
            return None;
        }
        opened.then_some(stream)
    }
}

// Kolejka i wyjście, które z niej gra. Bez wyjścia program działa dalej, tylko po cichu.
struct Sound(RefCell<Option<(Queue, Option<Ptr>)>>);
pub fn speaker() -> Box<dyn SpeakerApi> {
    Box::new(Sound(RefCell::new(None)))
}
impl SpeakerApi for Sound {
    fn play(&self, samples: &[i16]) -> Result<(), Ctl> {
        let mut sound = self.0.borrow_mut();
        match &mut *sound {
            None => {
                let queue = Queue::new(samples);
                let stream = open(queue.place);
                *sound = Some((queue, stream));
            }
            Some((queue, Some(stream))) => {
                queue.push(samples);
                if LOST.load(Relaxed) {
                    // SAFETY: close czeka, aż `render` skończy, więc z kolejki czyta zawsze jeden wątek.
                    unsafe { AAudioStream_close(*stream) };
                    let new = open(queue.place);
                    sound.as_mut().unwrap().1 = new;
                }
            }
            Some((_, None)) => {}
        }
        Ok(())
    }
}
