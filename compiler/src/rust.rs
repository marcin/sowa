// Kompilacja wygenerowanego Rusta przez rustc, z cache w .sowa/.
//
// Tą drogą idą `sowa build` i `--release`; `sowa test` i `sowa run` działają bez rustc (vm.rs).
//
// - Runtime to gotowa biblioteka wbudowana w `sowa` (rtlib.rs, build.rs). Gdy rustc jest inny niż ten,
//   który zbudował `sowa`, biblioteka kompiluje się raz do .sowa/.
// - Program to main.rs i osobny moduł w osobnym pliku na każdą funkcję Sowy, w .sowa/<nazwa>.d/.
//   rustc kompiluje moduły równolegle, a z `-C incremental` po zmianie tylko te zmienione.
//
// Gotowy program istnieje tylko obok źródeł, z których powstał: znika przed ich zapisem, a wraca
// przez rename po udanej kompilacji. Flagi, wersja rustc i skrót runtime są w pierwszych liniach main.rs.

use crate::runtime::{pl, tr};
use crate::codegen_rs::Program;
use crate::rtlib;
use crate::rustlib::Built;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::JoinHandle;

// Biblioteki obu rodzajów z rtlib::KINDS. Pusta to taka, której dany rodzaj nie ma.
macro_rules! prebuilt {
    ($kind:literal) => {
        [
            ("libsowa_std.rlib", include_bytes!(concat!(env!("OUT_DIR"), "/", $kind, "/libsowa_std.rlib"))),
            ("libsowa_rt.rlib", include_bytes!(concat!(env!("OUT_DIR"), "/", $kind, "/libsowa_rt.rlib"))),
        ]
    };
}
const PREBUILT: [[(&str, &[u8]); 2]; 4] = [prebuilt!("unwind"), prebuilt!("back"), prebuilt!("abort"), prebuilt!("mini")];
const PREBUILT_BY: &str = include_str!(concat!(env!("OUT_DIR"), "/rustc.txt"));

const FLAGS: [&str; 4] = ["--edition=2021", "-O", "-C", "incremental=inc"];
// Program bez nazw funkcji jest o ok. 20% mniejszy. Linker na macOS pomija je sam, a strip byłby osobnym
// procesem. Nazwy do profilowania zostawia SOWA_SYMBOLS=1.
#[cfg(target_os = "macos")]
const STRIP: [&str; 4] = ["-C", "link-arg=-Wl,-x", "-C", "link-arg=-Wl,-exported_symbol,_main"];
#[cfg(not(target_os = "macos"))]
const STRIP: [&str; 2] = ["-C", "strip=symbols"];

// Z ministd.rs program działa w głównym wątku, więc rozmiar stosu (512 MB, jak w on_stack) podaje linker.
const MINI_FLAGS: [&str; 2] = ["-C", "link-arg=-Wl,-stack_size,0x20000000"];
// Domyślny 1 MB to za mało dla głębszej rekurencji. Drugi limit, stos silnika JavaScriptu, nie zależy od programu.
const WASM_FLAGS: [&str; 6] = ["--target", rtlib::WASM, "-C", "strip=symbols", "-C", "link-arg=-zstack-size=16777216"];
// Uruchamia program w przeglądarce, w Node i w Bunie.
pub const WASM_HOST: &str = include_str!("sowa.js");
// Strona dla programu z oknem.
pub const WASM_PAGE: &str = include_str!("okno.html");
const MINI_HEAD: &str = "#![no_std]
#![no_main]
#[macro_use]
extern crate sowa_std as std;
use std::prelude::v1::*;
std::start!(main);
";
// Początek main.rs i początek każdego pliku. Nazwy z `use` w runtime.rs nie są publiczne.
const HEAD: &str = "extern crate sowa_rt;
use sowa_rt::*;
";
const USES: &str = "use std::cell::{Cell, OnceCell, RefCell};
use std::fmt::Write as _;
use std::rc::Rc as Dc;
";
const ALLOW: &str = "#![allow(unused, unreachable_code, unused_mut, unused_parens, dead_code, non_snake_case, non_camel_case_types, unused_braces, forgetting_copy_types, while_true)]";

pub type Lock = std::io::Result<std::fs::File>;

// Znaleziony rustc i jego wersja. `rustc -vV` trwa kilkanaście ms, więc działa w osobnym wątku, gdy
// `sowa` sprawdza projekt i generuje kod.
pub struct Rustc(JoinHandle<Result<(PathBuf, String), String>>);

impl Rustc {
    pub fn find() -> Rustc {
        Rustc(std::thread::spawn(|| {
            let path = crate::find_tool("SOWA_RUSTC", "rustc", ".cargo/bin/rustc")
                .and_then(|p| std::path::absolute(p).ok())
                .ok_or(tr("rustc was not found: install Rust (https://rustup.rs) or give its path in SOWA_RUSTC",
                    "nie znaleziono rustc: zainstaluj Rusta (https://rustup.rs) albo podaj ścieżkę w SOWA_RUSTC"))?;
            let out = Command::new(&path).arg("-vV").output().map_err(|e| format!("{}: {}", path.display(), e))?;
            Ok((path, String::from_utf8_lossy(&out.stdout).into_owned()))
        }))
    }

    // Ścieżka i wersja.
    pub fn get(self) -> Result<(PathBuf, String), String> {
        self.0.join().map_err(|_| tr("rustc -vV: interrupted", "rustc -vV: przerwane"))?
    }
}

fn write(file: &Path, data: &[u8]) -> Result<(), String> {
    std::fs::write(file, data).map_err(|e| format!("{}: {}", file.display(), e))
}

fn rename(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::rename(from, to).map_err(|e| format!("{}: {}", to.display(), e))
}

fn words(code: &str) -> impl Iterator<Item = &str> {
    code.split(|c: char| !c.is_alphanumeric() && c != '_')
}

// Nazwa z definicji zapisanej od początku wiersza (`pub fn f_x(`, `enum U_1 {`) i czy to `trait`.
fn item(line: &str) -> Option<(&str, bool)> {
    let before = |w: &&str| matches!(*w, "pub" | "unsafe" | "const" | "static" | "type" | "fn" | "struct" | "enum" | "trait" | "mod");
    let kind = words(line).take_while(before).last().filter(|k| !matches!(*k, "pub" | "unsafe"))?;
    Some((words(line).find(|w| !before(w))?, kind == "trait"))
}

// Definicje z runtime, które program widzi zawsze. Te za `#[cfg(…)]` zna tylko main.rs.
fn runtime_items<'a>() -> impl Iterator<Item = (&'a str, bool)> {
    let lines = rtlib::runtime().lines();
    let before = std::iter::once("").chain(rtlib::runtime().lines());
    lines.zip(before).filter(|(l, b)| l.starts_with("pub ") && !b.starts_with("#[cfg(")).filter_map(|(l, _)| item(l))
}

// Nazwy z innych plików, których używa ten plik. `use super::*` dałoby rustc ok. 700 nazw w każdym
// z kilkuset plików, a to ok. 80 ms przy każdym budowaniu. Metody z `trait` nie wymieniają jego nazwy.
fn imports(code: &str, all: &HashMap<&str, bool>) -> String {
    let mut used: BTreeSet<&str> = words(code).filter(|w| all.contains_key(w)).collect();
    used.extend(all.iter().filter(|(_, is_trait)| **is_trait).map(|(name, _)| *name));
    for (own, _) in code.lines().filter_map(item) {
        used.remove(own);
    }
    used.into_iter().collect::<Vec<_>>().join(", ")
}

// Dla czego powstaje program: zwykły, z --panic-abort albo z --target wasm.
#[derive(Clone, Copy, PartialEq)]
pub enum Goal {
    Usual,
    PanicAbort,
    Wasm,
}

// Pierwsza linia serwera, w którym `threads.map` liczy na osobnych wątkach.
pub const MAPS: &str = "// threads.map: back\n";

// Rodzaj runtime z rtlib.rs zależy od zasobów programu.
pub fn kind(root: &str, goal: Goal) -> &'static str {
    if goal == Goal::Wasm {
        return "wasm";
    }
    if root.starts_with(MAPS) {
        return "back";
    }
    // Panika w bibliotece w Ruście to błąd programu z komunikatem, więc musi dać się złapać.
    if root.contains("\nmod rust_glue {") || root.starts_with("mod rust_glue {") {
        return "unwind";
    }
    let has = |mk: &str| root.contains(&format!("mk: {}", mk));
    match has("mk_server") {
        true if goal == Goal::Usual => "unwind",
        false if !has("files_new") && !has("mk_tcp") && rtlib::HAS_MINI => "mini",
        _ => "abort",
    }
}

// Kompiluje program do .sowa/<name>, tylko gdy kod, runtime, flagi albo rustc się zmieniły. Oddaje też
// blokadę: dopóki istnieje, drugie `sowa` nie podmieni programu, którego to jeszcze nie uruchomiło.
// `libs` to biblioteki z kodem w Ruście.
pub fn compile(out_dir: &Path, name: &str, p: &Program, goal: Goal, (rustc, ver): (PathBuf, String), libs: Option<Built>) -> Result<(PathBuf, Lock), String> {
    let mut flags = FLAGS.to_vec();
    let kind = kind(&p.root, goal);
    flags.extend(["-C", if rtlib::unwinds(kind) { "panic=unwind" } else { "panic=abort" }]);
    if kind == "wasm" {
        flags.extend(WASM_FLAGS);
    } else if std::env::var_os("SOWA_SYMBOLS").is_none() {
        flags.extend(STRIP);
    }
    let (mut head, mut uses) = (String::new(), USES.to_string());
    if kind == "mini" {
        flags.extend(MINI_FLAGS);
        head += MINI_HEAD;
        uses += "use std::prelude::own::*;\n";
    }
    let mut h = DefaultHasher::new();
    (rtlib::crates(kind), &ver).hash(&mut h);
    let lib = format!("rt-{}-{:016x}", kind, h.finish());

    let ver_line = ver.trim().replace('\n', ", ");
    let mut main = format!("// rustc {}\n// {}\n// {}\n{}\n{}{}{}\n", flags.join(" "), ver_line, lib, ALLOW, head + HEAD, USES, p.root);
    if let Some(b) = &libs {
        main.insert_str(0, &format!("// biblioteki w Ruście: {:016x}\n", b.hash));
    }
    let mut files: Vec<(String, String)> = vec![];
    let program = p.units.iter().map(|(_, code)| code).chain([&p.root]).flat_map(|code| code.lines());
    let all: HashMap<&str, bool> = runtime_items().chain(program.filter_map(item)).collect();
    for (f, code) in &p.units {
        let file = file_name(f);
        let names = if f == "consts" { "*" } else { f };
        main.push_str(&format!("#[path = \"{}\"]\nmod m_{};\nuse m_{}::{};\n", file, f, f, names));
        files.push((file, format!("{}use super::{{{}}};\n\n{}", uses, imports(code, &all), code)));
    }
    files.push(("main.rs".into(), main));

    let dir = out_dir.join(format!("{}.d", name));
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
    // Dwa `sowa build` naraz: drugi czeka, a potem sprawdza, czy jest coś do zrobienia. System zwalnia
    // blokadę także po przerwanym procesie.
    let lock = std::fs::File::create(dir.join("lock"));
    let _ = lock.as_ref().map(|f| f.lock());

    let exe = out_dir.join(name);
    let changed: Vec<&(String, String)> =
        files.iter().filter(|(f, text)| !std::fs::read(dir.join(f)).is_ok_and(|old| old == text.as_bytes())).collect();
    if exe.is_file() && changed.is_empty() {
        return Ok((exe, lock));
    }
    let _ = std::fs::remove_file(&exe);
    if kind == "wasm" {
        has_wasm(&rustc)?;
    }
    runtime_lib(out_dir, &lib, kind, &rustc, &ver)?;
    for (f, text) in changed {
        write(&dir.join(f), text.as_bytes())?;
    }
    let keep: HashSet<&str> = files.iter().map(|(f, _)| f.as_str()).collect();
    for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let f = e.file_name().to_string_lossy().into_owned();
        if f.ends_with(".rs") && !keep.contains(f.as_str()) {
            let _ = std::fs::remove_file(e.path());
        }
    }

    // Nazwy względem katalogu: program nie zawiera ścieżek z dysku, a cache przetrwa przeniesienie projektu.
    let mut cmd = Command::new(&rustc);
    cmd.current_dir(&dir).args(&flags).args(["--crate-name", &format!("sowa_{}", name.replace('.', "_"))]);
    cmd.args(["-L", &format!("../{}", lib), "-o", "out", "main.rs"]);
    cmd.args(libs.iter().flat_map(|b| &b.flags));
    let first = cmd.output().map_err(|e| format!("rustc: {}", e))?;
    if !first.status.success() {
        // Druga próba nie zależy od tego, co mogło zawieść: cache rustc jest pusty, a pliki widzą wszystkie nazwy.
        let _ = std::fs::remove_dir_all(dir.join("inc"));
        for (f, code) in &p.units {
            write(&dir.join(file_name(f)), format!("{}use super::*;\n\n{}", uses, code).as_bytes())?;
        }
        if !cmd.status().map_err(|e| format!("rustc: {}", e))?.success() {
            return Err(t!("rustc did not compile {}", "rustc nie skompilował {}", dir.join("main.rs").display()));
        }
    }
    rename(&dir.join("out"), &exe)?;
    Ok((exe, lock))
}

// Bez biblioteki standardowej dla WebAssembly rustc wypisałby kilkaset błędów.
fn has_wasm(rustc: &Path) -> Result<(), String> {
    let out = Command::new(rustc).args(["--print", "target-libdir", "--target", rtlib::WASM]).output();
    let out = out.map_err(|e| format!("{}: {}", rustc.display(), e))?;
    if out.status.success() && Path::new(String::from_utf8_lossy(&out.stdout).trim()).is_dir() {
        return Ok(());
    }
    Err(t!(
        "{} has no standard library for WebAssembly. Install it: rustup target add {}. Rust from Homebrew \
         does not have it: install Rust from https://rustup.rs and give its rustc in SOWA_RUSTC, e.g. SOWA_RUSTC=~/.cargo/bin/rustc",
            "{} nie ma biblioteki standardowej dla WebAssembly. Zainstaluj ją: rustup target add {}. Rust z Homebrew \
         jej nie ma: zainstaluj Rusta z https://rustup.rs i podaj jego rustc w SOWA_RUSTC, np. SOWA_RUSTC=~/.cargo/bin/rustc",
        rustc.display(),
        rtlib::WASM
    ))
}

// Nazwa pliku modułu. Wielka litera dostaje `+`, bo system plików może nie odróżniać wielkości liter.
fn file_name(f: &str) -> String {
    let mut out = String::new();
    for c in f.chars() {
        out.push(c);
        if c.is_ascii_uppercase() {
            out.push('+');
        }
    }
    out + ".rs"
}

// Runtime jako katalog z biblioteką w .sowa/. Nazwa zawiera skrót kodu runtime, flag i wersji rustc.
fn runtime_lib(out_dir: &Path, name: &str, kind: &str, rustc: &Path, ver: &str) -> Result<(), String> {
    let lib = out_dir.join(name);
    if lib.is_dir() {
        return Ok(());
    }
    // Osobny katalog na proces, bo program i testy mogą kompilować się naraz.
    let tmp = out_dir.join(format!("rt-{}.tmp", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let built = rtlib::KINDS.iter().position(|k| *k == kind).filter(|_| ver == PREBUILT_BY);
    if let Some(i) = built {
        std::fs::create_dir_all(&tmp).map_err(|e| format!("{}: {}", tmp.display(), e))?;
        for (f, data) in PREBUILT[i].iter().filter(|(_, data)| !data.is_empty()) {
            write(&tmp.join(f), data)?;
        }
    } else {
        rtlib::build(rustc, &tmp, kind)?;
    }
    // Biblioteki poprzednich wersji nie są już potrzebne. Program i testy mogą mieć różny rodzaj biblioteki.
    for e in std::fs::read_dir(out_dir).into_iter().flatten().flatten() {
        let f = e.file_name().to_string_lossy().into_owned();
        if f != name && f.starts_with(&name[..name.len() - 16]) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
    // Drugi proces mógł skończyć wcześniej z tą samą biblioteką.
    let done = rename(&tmp, &lib);
    let _ = std::fs::remove_dir_all(&tmp);
    if lib.is_dir() { Ok(()) } else { done }
}
