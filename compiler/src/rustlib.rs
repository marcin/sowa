// Biblioteki z kodem w Ruście: zamiast impl/ mają rust/, czyli zwykły pakiet Cargo.
//
// Specyfikacja w src/<nazwa>.sowa jest taka sama jak w każdej bibliotece, więc wczytanie dopisuje każdej
// funkcji ciało `return <wywołanie "rust:funkcja">` (bodies). Dalej to zwykła funkcja Sowy: warunki w typach,
// przykłady i `match` działają bez zmian, a wartość z Rusta zawsze przechodzi pełne sprawdzenie typu wyniku.
//
// Bibliotekę kompiluje cargo, a nakładkę, która zamienia wartości Sowy na typy Rusta, rustc. Ta sama nakładka
// jest wczytywana przez sowa test i sowa run oraz wkompilowana w program z sowa build, więc oba działają tak samo.
//
// Kodu w Ruście kompilator nie sprawdza: może czytać pliki i łączyć się z siecią. Dlatego sowa check
// i sowa review nigdy go nie uruchamiają ani nie kompilują, bo build.rs też jest programem.

use crate::runtime::{pl, tr};
use crate::ast::*;
use crate::codegen::is_cap;
use crate::env::{Env, named};
use crate::project::Project;
use crate::runtime::RustFn;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{CString, c_char, c_int};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;

// Początek nazwy wywołania kodu w Ruście. Dwukropek nie może stać w nazwie z programu.
pub const CALL: &str = "rust:";
pub const MANIFEST: &str = "rust/Cargo.toml";
const LOCK: &str = "rust/Cargo.lock";

// Funkcje biblioteki w Ruście z dopisanym ciałem.
pub fn bodies(p: &Project) -> Option<SourceFile> {
    let spec = p.files.iter().find(|f| !f.is_impl && f.module == p.name)?;
    let has = |n: &str| p.files.iter().filter(|f| f.is_impl).flat_map(|f| &f.items).any(|it| matches!(it, Item::Fn(d) if d.name == n));
    let body = |d: &FnDecl| {
        let e = |kind| Expr { kind, line: d.line };
        let args = d.params.iter().map(|p| Arg { name: None, value: e(ExprKind::Ident(p.name.clone())) }).collect();
        let call = e(ExprKind::Call { name: format!("{}{}", CALL, d.name), args });
        FnDecl {
            body: Some(vec![Stmt::Return { expr: Some(call), line: d.line }]),
            directives: vec![],
            examples: vec![],
            properties: vec![],
            order: vec![],
            ..d.clone()
        }
    };
    let items = spec.items.iter().filter_map(|it| match it {
        Item::Fn(d) if !has(&d.name) => Some(Item::Fn(body(d))),
        _ => None,
    });
    Some(SourceFile { text: spec.text.clone(), items: items.collect(), ..SourceFile::new(&spec.path, &spec.module, true) })
}

// Nazwa funkcji, gdy jej ciało to wywołanie kodu w Ruście.
pub fn called(body: &[Stmt]) -> Option<&str> {
    match body {
        [Stmt::Return { expr: Some(Expr { kind: ExprKind::Call { name, .. }, .. }), .. }] => name.strip_prefix(CALL),
        _ => None,
    }
}

// Typy, które przechodzą między Sową a Rustem: nazwa w Sowie, parametr i wynik w Ruście.
const TYPES: [(&str, &str, &str); 5] =
    [("Int", "i64", "i64"), ("Float", "f64", "f64"), ("Bool", "bool", "bool"), ("String", "&str", "String"), ("Bytes", "&[u8]", "Vec<u8>")];

#[derive(Clone)]
struct Sig {
    // Nazwy parametrów i numery typów w TYPES.
    params: Vec<(String, usize)>,
    ret: usize,
    // Pełne nazwy wariantów błędu, np. obrazy.BadImage.
    errors: Vec<String>,
}

fn sig(env: &Env, d: &FnDecl) -> Result<Sig, (usize, String)> {
    let ty = |t: &TypeExpr| TYPES.iter().position(|x| x.0 == env.flatten(t).0);
    let only = tr("a Rust function can take and return only Int, Float, Bool, String and Bytes for now",
        "funkcja w Ruście może mieć na razie tylko Int, Float, Bool, String i Bytes");
    let mut params = vec![];
    for x in d.params.iter().filter(|x| !is_cap(&x.ty)) {
        let k = ty(&x.ty).ok_or_else(|| (x.line, t!("{}, and {} has type {}", "{}, a {} ma typ {}", only, x.name, x.ty)))?;
        params.push((x.name.clone(), k));
    }
    let Some(ret) = &d.ret else { return Err((d.line, t!("{} is in Rust, so it must return something", "{} jest w Ruście, więc musi coś zwracać", d.name))) };
    let (mut kinds, mut errors) = (vec![], vec![]);
    for t in ret.alts() {
        if let Some(k) = ty(t) {
            kinds.push(k);
            continue;
        }
        for n in env.leaves(t) {
            match ty(&named(&n)) {
                Some(k) => kinds.push(k),
                None if !env.is_type(&n) && env.variant_fields(&n).is_none() => errors.push(n),
                None => return Err((d.line, t!("{} and errors without fields, and {} returns {}", "{} i błędy bez pól, a {} zwraca {}", only, d.name, n))),
            }
        }
    }
    match kinds[..] {
        [ret] => Ok(Sig { params, ret, errors }),
        _ => Err((d.line, t!("{} is in Rust, so its result is one type and possibly errors, and this is {}",
            "{} jest w Ruście, więc jej wynik to jeden typ i ewentualnie błędy, a jest {}", d.name, ret))),
    }
}

// Czego biblioteka w Ruście nie może mieć. Zgłasza to sowa check w bibliotece i w aplikacji.
pub fn rules(p: &Project) -> Vec<Diag> {
    let mut out = vec![];
    if !p.root.join(LOCK).is_file() {
        let m = t!("there is no {}; create it: cargo generate-lockfile --manifest-path {}", "nie ma {}; utwórz go: cargo generate-lockfile --manifest-path {}", LOCK, MANIFEST);
        out.push(Diag::new(MANIFEST, 0, m));
    }
    let env = Env::of(p);
    for f in p.files.iter().filter(|f| !f.is_test) {
        if f.is_impl {
            out.push(Diag::new(&f.path, 0, t!("the code of this library is in rust/, so {}/ must be empty", "kod tej biblioteki jest w rust/, więc {}/ musi być puste", p.impl_dir)));
            continue;
        }
        for d in f.items.iter().filter_map(|it| if let Item::Fn(d) = it { Some(d) } else { None }) {
            if f.module != p.name {
                let m = t!("{} is in Rust, so it must be in {}/{}.sowa", "{} jest w Ruście, więc musi stać w {}/{}.sowa", d.name, p.src_dir, p.name);
                out.push(Diag::new(&f.path, d.line, m));
            } else if let Err((line, m)) = sig(&env, d) {
                out.push(Diag::new(&f.path, line, m));
            }
        }
    }
    out
}

// Ostrzeżenie przy sowa check, test, run i build: w aplikacji przy wpisie w [libraries], a w bibliotece przy jej kodzie.
pub fn warnings(p: &Project) -> Vec<Diag> {
    let warn = |file: &str, line: usize, name: &str, l: &Project| {
        let m = t!(
            "library {} is in Rust, so it is unsafe: it can read files and use the network, and the compiler does not check that\n    \
             it is safer to write it in Sowa: make {}/{}.impl.sowa instead of rust/, and {}/{}.sowa stays the same (docs/libraries.md)",
                "biblioteka {} jest w Ruście, więc jest niebezpieczna: może czytać pliki i łączyć się z siecią, a kompilator tego nie sprawdza\n    \
             bezpieczniej napisać ją w Sowie: zamiast rust/ zrób {}/{}.impl.sowa, a {}/{}.sowa zostaje bez zmian (docs/libraries.md)",
            name, l.impl_dir, l.name, l.src_dir, l.name
        );
        Diag::new(file, line, m)
    };
    let mut out: Vec<Diag> = p.rust.then(|| warn(MANIFEST, 0, &p.name, p)).into_iter().collect();
    for l in p.libs.iter().filter(|l| l.proj.rust) {
        let line = p.toml.get(crate::library::SECTION).into_iter().flatten().find(|e| e.key == l.name).map_or(0, |e| e.line);
        out.push(warn("sowa.toml", line, &l.name, &l.proj));
    }
    out
}

// Czy program ma kod w Ruście.
pub fn used(p: &Project) -> bool {
    p.rust || p.libs.iter().any(|l| l.proj.rust)
}

// Wszystkie pliki z rust/ poza wynikami cargo, ze ścieżkami od katalogu biblioteki.
pub fn files(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, rel: &str, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let rel = format!("{}/{}", rel, e.file_name().to_string_lossy());
            match e.file_type() {
                Ok(t) if t.is_dir() && rel != "rust/target" => walk(&e.path(), &rel, out),
                Ok(t) if t.is_dir() => {}
                _ if rel.ends_with("/.DS_Store") => {}
                _ => {
                    out.insert(rel, std::fs::read(e.path()).unwrap_or_default());
                }
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(&root.join("rust"), "rust", &mut out);
    out
}

// ---------- nakładka ----------

struct Fun<'a> {
    // Nazwa w Env: count w samej bibliotece, a rust.obrazy.count w aplikacji.
    name: &'a str,
    line: usize,
    file: &'a str,
    sig: Sig,
}

impl Fun<'_> {
    // Nazwa w bibliotece, czyli też w Ruście.
    fn own(&self) -> &str {
        self.name.rsplit('.').next().unwrap()
    }
    // Tak ma wyglądać funkcja w rust/src/lib.rs.
    fn wanted(&self) -> String {
        let params: Vec<String> = self.sig.params.iter().map(|(n, k)| format!("{}: {}", n, TYPES[*k].1)).collect();
        let ret = TYPES[self.sig.ret].2;
        let ret = if self.sig.errors.is_empty() { ret.to_string() } else { format!("Result<{}, &'static str>", ret) };
        format!("pub fn {}({}) -> {}", self.own(), params.join(", "), ret)
    }
}

// Funkcje w Ruście z tego programu, zawsze w tej samej kolejności.
fn funs<'a>(env: &'a Env) -> Vec<Fun<'a>> {
    let one = |(name, info): (&'a String, &crate::env::FnInfo<'a>)| {
        called(info.body()?)?;
        let (d, f) = info.spec.or(info.imp)?;
        Some(Fun { name, line: d.line, file: &f.path, sig: sig(env, d).ok()? })
    };
    env.fns.iter().filter_map(one).collect()
}

// Wywołanie z programu z sowa build: funkcja nakładki, nazwa do komunikatów i błędy.
pub fn call_rs(env: &Env, name: &str, args: &str) -> Option<String> {
    let k = funs(env).iter().position(|f| f.name == name)?;
    let f = &funs(env)[k];
    Some(format!("rust_call(rust_glue::f{}, {:?}, &{:?}, &[{}])?", k, name, f.sig.errors, args))
}

// Nakładka: moduł z funkcją o jednej sygnaturze C na każdą funkcję z bibliotek. Każda funkcja zajmuje jedną
// linię, żeby z błędu rustc dało się odczytać, o którą chodzi.
const GLUE: &str = r##"mod rust_glue {
    use super::{RustArg, RustPut};
    use std::cell::{Cell, RefCell};
    use std::ffi::c_void;
    use std::panic::{catch_unwind, set_hook, take_hook, AssertUnwindSafe};
    use std::sync::Once;
    thread_local! {
        static INSIDE: Cell<bool> = const { Cell::new(false) };
        static WHERE: RefCell<String> = const { RefCell::new(String::new()) };
    }
    static HOOK: Once = Once::new();
    trait Out { fn put(self, to: *mut c_void, put: RustPut); }
    impl Out for i64 { fn put(self, to: *mut c_void, put: RustPut) { put(to, 0, self, std::ptr::null(), 0) } }
    impl Out for f64 { fn put(self, to: *mut c_void, put: RustPut) { put(to, 1, self.to_bits() as i64, std::ptr::null(), 0) } }
    impl Out for bool { fn put(self, to: *mut c_void, put: RustPut) { put(to, 2, self as i64, std::ptr::null(), 0) } }
    impl Out for String { fn put(self, to: *mut c_void, put: RustPut) { put(to, 3, 0, self.as_ptr(), self.len()) } }
    impl Out for Vec<u8> { fn put(self, to: *mut c_void, put: RustPut) { put(to, 4, 0, self.as_ptr(), self.len()) } }
    impl<T: Out, E: AsRef<str>> Out for Result<T, E> {
        fn put(self, to: *mut c_void, put: RustPut) {
            match self {
                Ok(x) => x.put(to, put),
                Err(e) => put(to, 5, 0, e.as_ref().as_ptr(), e.as_ref().len()),
            }
        }
    }
    unsafe fn bytes<'a>(a: &RustArg) -> &'a [u8] { std::slice::from_raw_parts(a.ptr, a.len) }
    unsafe fn text<'a>(a: &RustArg) -> &'a str { std::str::from_utf8_unchecked(bytes(a)) }
    fn run<T: Out>(to: *mut c_void, put: RustPut, f: impl FnOnce() -> T) {
        HOOK.call_once(|| {
            let old = take_hook();
            set_hook(Box::new(move |p| match (INSIDE.with(|x| x.get()), p.location()) {
                (true, Some(l)) => WHERE.with(|w| *w.borrow_mut() = format!(" ({}:{})", l.file(), l.line())),
                (true, None) => {}
                _ => old(p),
            }));
        });
        INSIDE.with(|x| x.set(true));
        let got = catch_unwind(AssertUnwindSafe(f));
        INSIDE.with(|x| x.set(false));
        match got {
            Ok(x) => x.put(to, put),
            Err(p) => {
                let m = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_default();
                let m = m + &WHERE.with(|w| w.take());
                put(to, 6, 0, m.as_ptr(), m.len())
            }
        }
    }
"##;

// Te same definicje co w runtime.rs: osobno skompilowana nakładka go nie widzi.
const ALONE: &str = "#[repr(C)] pub struct RustArg { pub num: i64, pub ptr: *const u8, pub len: usize }
pub type RustPut = extern \"C\" fn(*mut std::ffi::c_void, u32, i64, *const u8, usize);
type RustFn = unsafe extern \"C\" fn(*const RustArg, *mut std::ffi::c_void, RustPut);
";

pub fn glue(env: &Env) -> String {
    let mut out = GLUE.to_string();
    for (k, f) in funs(env).iter().enumerate() {
        let args: Vec<String> = f.sig.params.iter().enumerate().map(|(i, (_, t))| arg(&format!("(*a.add({}))", i), *t)).collect();
        let ret = TYPES[f.sig.ret].2;
        let ret = if f.sig.errors.is_empty() { ret.to_string() } else { format!("Result<{}, _>", ret) };
        let call = format!("rust_{}::r#{}({})", key(f, env), f.own(), args.join(", "));
        out += &format!("    pub unsafe extern \"C\" fn f{}(a: *const RustArg, to: *mut c_void, put: RustPut) {{ run(to, put, || {{ let x: {} = {}; x }}) }}\n", k, ret, call);
    }
    out + "}\n"
}

fn arg(a: &str, ty: usize) -> String {
    match TYPES[ty].0 {
        "Int" => format!("{}.num", a),
        "Float" => format!("f64::from_bits({}.num as u64)", a),
        "Bool" => format!("{}.num != 0", a),
        "String" => format!("text(&{})", a),
        _ => format!("bytes(&{})", a),
    }
}

// Klucz biblioteki z [libraries]. W samej bibliotece to nazwa jej głównego pliku.
fn key(f: &Fun, env: &Env) -> String {
    f.name.rsplit_once('.').map_or_else(|| env.fns[f.name].module().to_string(), |(lib, _)| lib.strip_prefix("rust.").unwrap_or(lib).to_string())
}

// ---------- kompilacja ----------

// Skompilowane biblioteki: parametry rustc, żeby ich użyć, i skrót ich zawartości.
pub struct Built {
    pub flags: Vec<String>,
    pub hash: u64,
    glue: PathBuf,
}

// Kompiluje biblioteki w Ruście i nakładkę do .sowa/rust/. Bez nich oddaje None.
pub fn build(p: &Project, env: &Env, rustc: &Path, ver: &str) -> Result<Option<Built>, String> {
    let fs = funs(env);
    if fs.is_empty() {
        return Ok(None);
    }
    let dir = p.root.join(".sowa/rust");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
    let libs: Vec<(&str, &Project)> =
        p.rust.then_some((p.name.as_str(), p)).into_iter().chain(p.libs.iter().filter(|l| l.proj.rust).map(|l| (l.name.as_str(), &*l.proj))).collect();
    let mut h = std::hash::DefaultHasher::new();
    ver.hash(&mut h);
    let mut flags = vec![];
    for (key, l) in libs {
        let target = dir.join(key);
        let (rlib, dirs) = cargo(key, l, &target, rustc)?;
        std::fs::read(&rlib).map_err(|e| format!("{}: {}", rlib.display(), e))?.hash(&mut h);
        flags.extend(["--extern".into(), format!("rust_{}={}", key, rlib.display())]);
        flags.extend(dirs.into_iter().flat_map(|d| ["-L".into(), d]));
    }
    let names: Vec<String> = (0..fs.len()).map(|k| format!("rust_glue::f{}", k)).collect();
    let code = format!(
        "#![allow(unused, unsafe_op_in_unsafe_fn)]\n{}{}#[no_mangle] pub extern \"C\" fn sowa_rust(k: usize) -> RustFn {{ [{}][k] }}\n",
        ALONE,
        glue(env),
        names.iter().map(|n| format!("{} as RustFn", n)).collect::<Vec<_>>().join(", ")
    );
    let hash = h.finish();
    code.hash(&mut h);
    let lib = dir.join(format!("glue-{:016x}.{}", h.finish(), std::env::consts::DLL_EXTENSION));
    if !lib.is_file() {
        compile_glue(&dir, &lib, &code, &flags, rustc, &fs)?;
    }
    Ok(Some(Built { flags, hash, glue: lib }))
}

// `cargo build`, a gdy trwa dłużej, linia o tym, na co czeka sowa. Wyjście cargo widać tylko przy błędzie.
// Oddaje bibliotekę i katalogi z jej zależnościami w zapisie dla `rustc -L`.
fn cargo(key: &str, l: &Project, target: &Path, rustc: &Path) -> Result<(PathBuf, BTreeSet<String>), String> {
    let cargo = crate::find_tool("SOWA_CARGO", "cargo", ".cargo/bin/cargo")
        .ok_or(tr("cargo was not found: install Rust (https://rustup.rs) or give its path in SOWA_CARGO",
            "nie znaleziono cargo: zainstaluj Rusta (https://rustup.rs) albo podaj ścieżkę w SOWA_CARGO"))?;
    let mut c = Command::new(&cargo);
    // Ustawienia z .cargo/ mają zależeć od biblioteki, a nie od tego, skąd ktoś uruchomił sowę.
    c.current_dir(l.root.join("rust")).args(["build", "--release", "--lib", "--locked", "--message-format=json-render-diagnostics", "--manifest-path"]).arg(l.root.join(MANIFEST)).arg("--target-dir").arg(target);
    // Bez `unwind` panika w bibliotece zabijałaby program bez komunikatu.
    c.env("RUSTC", rustc).env("CARGO_PROFILE_RELEASE_PANIC", "unwind").env("CARGO_TERM_COLOR", "never");
    let out = std::thread::scope(|s| {
        let (done, wait) = std::sync::mpsc::channel();
        let work = s.spawn(move || {
            let out = c.output();
            let _ = done.send(());
            out
        });
        if wait.recv_timeout(std::time::Duration::from_secs(1)).is_err() {
            eprintln!("{}", t!("compiling library {} in Rust (cargo build)", "kompiluję bibliotekę {} w Ruście (cargo build)", key));
        }
        work.join().unwrap()
    });
    let out: Output = out.map_err(|e| format!("{}: {}", cargo.display(), e))?;
    if !out.status.success() {
        return Err(t!("library {} does not compile in Rust:\n{}", "biblioteka {} nie kompiluje się w Ruście:\n{}", key, indent(&out.stderr)));
    }
    let rlib = target.join(format!("release/lib{}.rlib", l.name));
    if !rlib.is_file() {
        return Err(t!("library {}: the package in {} must be named {} and be a regular library (without crate-type)",
            "biblioteka {}: pakiet w {} musi nazywać się {} i być zwykłą biblioteką (bez crate-type)", key, MANIFEST, l.name));
    }
    // Gdzie leżą zależności, zależy od wersji cargo, więc mówi o tym ono samo.
    let mut dirs = BTreeSet::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        for f in strings(line, "filenames").iter().filter(|f| f.ends_with(".rlib") || f.ends_with(".rmeta")) {
            dirs.extend(Path::new(f).parent().map(|d| format!("dependency={}", d.display())));
        }
        dirs.extend(strings(line, "linked_paths"));
    }
    Ok((rlib, dirs))
}

// Lista napisów z pola w jednej linii JSON-a od cargo.
fn strings(line: &str, key: &str) -> Vec<String> {
    let mut out = vec![];
    let Some((_, list)) = line.split_once(&format!("\"{}\":[", key)) else { return out };
    let (mut now, mut chars) = (None::<String>, list.chars());
    while let Some(c) = chars.next() {
        match (c, &mut now) {
            (']', None) => break,
            ('"', None) => now = Some(String::new()),
            ('"', Some(_)) => out.extend(now.take()),
            ('\\', Some(s)) => s.extend(chars.next()),
            (c, Some(s)) => s.push(c),
            _ => {}
        }
    }
    out
}

fn indent(text: &[u8]) -> String {
    String::from_utf8_lossy(text).trim_end().lines().map(|l| format!("    {}\n", l)).collect::<String>().trim_end().to_string()
}

fn compile_glue(dir: &Path, lib: &Path, code: &str, flags: &[String], rustc: &Path, fs: &[Fun]) -> Result<(), String> {
    // Osobny katalog na proces: testy mutacyjne uruchamiają kilka naraz.
    let tmp = dir.join(format!("glue-{}.tmp", std::process::id()));
    let err = |e: std::io::Error| format!("{}: {}", tmp.display(), e);
    std::fs::create_dir_all(&tmp).map_err(err)?;
    std::fs::write(tmp.join("glue.rs"), code).map_err(err)?;
    let mut c = Command::new(rustc);
    c.current_dir(&tmp).args(["--edition=2021", "-O", "--crate-type=cdylib", "--crate-name=sowa_glue", "--error-format=short", "-o", "glue.lib"]);
    let out = c.args(flags).arg("glue.rs").output().map_err(|e| format!("rustc: {}", e))?;
    let result = if out.status.success() {
        // Nakładki z poprzednich wersji nie są już potrzebne.
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let f = e.file_name().to_string_lossy().into_owned();
            if f.starts_with("glue-") && !f.ends_with(".tmp") && e.path() != lib {
                let _ = std::fs::remove_file(e.path());
            }
        }
        std::fs::rename(tmp.join("glue.lib"), lib).map_err(err)
    } else {
        Err(mismatch(code, &String::from_utf8_lossy(&out.stderr), fs))
    };
    let _ = std::fs::remove_dir_all(&tmp);
    result
}

// Błędy rustc w nakładce to funkcje, które w Ruście wyglądają inaczej niż w specyfikacji.
fn mismatch(code: &str, errors: &str, fs: &[Fun]) -> String {
    let mut out: Vec<String> = vec![];
    for (k, f) in fs.iter().enumerate() {
        let line = code.lines().position(|l| l.contains(&format!(" fn f{}(", k))).unwrap() + 1;
        // glue.rs:12:3: error[E0425]: cannot find function …
        let why = errors.lines().find(|l| l.starts_with(&format!("glue.rs:{}:", line)) && l.contains(": error"));
        if let Some(why) = why {
            let why = why.splitn(3, ": ").nth(2).unwrap_or(why);
            out.push(t!("{}:{}: {} does not match the Rust code: {}\n    rust/src/lib.rs needs: {}",
                "{}:{}: {} nie pasuje do kodu w Ruście: {}\n    w rust/src/lib.rs ma być: {}", f.file, f.line, f.own(), why, f.wanted()));
        }
    }
    if out.is_empty() { t!("rustc did not compile the wrapper for Rust libraries:\n{}", "rustc nie skompilował nakładki na biblioteki w Ruście:\n{}", indent(errors.as_bytes())) } else { out.join("\n") }
}

// ---------- sowa test i sowa run ----------

struct Loaded(BTreeMap<String, (RustFn, Vec<&'static str>)>);

static LOADED: OnceLock<Loaded> = OnceLock::new();

unsafe extern "C" {
    fn dlopen(file: *const c_char, mode: c_int) -> *mut u8;
    fn dlsym(handle: *mut u8, name: *const c_char) -> *mut u8;
    fn dlerror() -> *const c_char;
}
const RTLD_NOW: c_int = 2;

// Kompiluje i wczytuje kod w Ruście dla maszyny wirtualnej. Wołane tylko tam, gdzie program ma działać.
pub fn load(p: &Project, env: &Env) -> Result<(), String> {
    if !used(p) {
        return Ok(());
    }
    crate::ci::built_in_git(&p.root)?;
    let (rustc, ver) = crate::rust::Rustc::find().get()?;
    let Some(built) = build(p, env, &rustc, &ver)? else { return Ok(()) };
    let path = CString::new(built.glue.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
    // SAFETY: nakładkę skompilowała sowa, więc sowa_rust ma ten typ i zna numery funkcji z funs.
    let table: extern "C" fn(usize) -> RustFn = unsafe {
        let h = dlopen(path.as_ptr(), RTLD_NOW);
        let f = if h.is_null() { h } else { dlsym(h, c"sowa_rust".as_ptr()) };
        if f.is_null() {
            let why = dlerror();
            let why = if why.is_null() { tr("sowa_rust is missing", "brak sowa_rust").into() } else { std::ffi::CStr::from_ptr(why).to_string_lossy() };
            return Err(format!("{}: {}", built.glue.display(), why));
        }
        std::mem::transmute(f)
    };
    let one = |(k, f): (usize, Fun)| {
        let errors = f.sig.errors.into_iter().map(|e| &*e.leak()).collect();
        (f.name.to_string(), (table(k), errors))
    };
    let _ = LOADED.set(Loaded(funs(env).into_iter().enumerate().map(one).collect()));
    Ok(())
}

// Funkcja w Ruście i jej błędy; None, gdy tego kodu nie wolno teraz uruchamiać (sowa check i sowa review).
pub fn loaded(name: &str) -> Option<(RustFn, &'static [&'static str])> {
    LOADED.get()?.0.get(name).map(|(f, e)| (*f, &e[..]))
}
