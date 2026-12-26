// Kompilacja wygenerowanego Rusta przez rustc, z cache w .sowa/.
//
// Tą drogą idą `sowa build` i `--release`; `sowa test` i `sowa run` działają bez rustc (vm.rs).
//
// - Runtime to gotowa biblioteka wbudowana w `sowa` (build.rs). Gdy rustc jest inny niż ten, który
//   zbudował `sowa`, biblioteka kompiluje się raz do .sowa/.
// - Program to main.rs i osobny moduł w osobnym pliku na każdą funkcję Sowy, w .sowa/<nazwa>.d/.
//   rustc kompiluje moduły równolegle, a z `-C incremental` po zmianie tylko te zmienione.
//
// Gotowy program istnieje tylko obok źródeł, z których powstał: znika przed ich zapisem, a wraca
// przez rename po udanej kompilacji. Flagi, wersja rustc i skrót runtime są w pierwszych liniach main.rs.

use crate::codegen_rs::Program;
use std::collections::HashSet;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::JoinHandle;

const RUNTIME: &str = include_str!("runtime.rs");
const RUNTIME_FLAGS: &str = env!("SOWA_RT_FLAGS");
const PREBUILT: [&[u8]; 2] = [
    include_bytes!(concat!(env!("OUT_DIR"), "/libsowa_rt-unwind.rlib")),
    include_bytes!(concat!(env!("OUT_DIR"), "/libsowa_rt-abort.rlib")),
];
const PREBUILT_BY: &str = include_str!(concat!(env!("OUT_DIR"), "/rustc.txt"));

const FLAGS: [&str; 4] = ["--edition=2021", "-O", "-C", "incremental=inc"];
// Program bez nazw funkcji jest o ok. 20% mniejszy. Linker na macOS pomija je sam, a strip byłby osobnym
// procesem. Nazwy do profilowania zostawia SOWA_SYMBOLS=1.
#[cfg(target_os = "macos")]
const STRIP: [&str; 4] = ["-C", "link-arg=-Wl,-x", "-C", "link-arg=-Wl,-exported_symbol,_main"];
#[cfg(not(target_os = "macos"))]
const STRIP: [&str; 2] = ["-C", "strip=symbols"];

// Początek main.rs. Nazwy z `use` w runtime.rs nie są publiczne.
const HEAD: &str = "#![allow(unused, unreachable_code, unused_mut, unused_parens, dead_code, non_snake_case, non_camel_case_types, unused_braces, forgetting_copy_types, while_true)]
extern crate sowa_rt;
use sowa_rt::*;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::rc::Rc;
";

// Znaleziony rustc i jego wersja. `rustc -vV` trwa kilkanaście ms, więc działa w osobnym wątku, gdy
// `sowa` sprawdza projekt i generuje kod.
pub struct Rustc(JoinHandle<Result<(PathBuf, String), String>>);

impl Rustc {
    pub fn find() -> Rustc {
        Rustc(std::thread::spawn(|| {
            let path = crate::find_tool("SOWA_RUSTC", "rustc", ".cargo/bin/rustc")
                .and_then(|p| std::path::absolute(p).ok())
                .ok_or("nie znaleziono rustc: zainstaluj Rusta (https://rustup.rs) albo podaj ścieżkę w SOWA_RUSTC")?;
            let out = Command::new(&path).arg("-vV").output().map_err(|e| format!("{}: {}", path.display(), e))?;
            Ok((path, String::from_utf8_lossy(&out.stdout).into_owned()))
        }))
    }
}

fn write(file: &Path, data: &[u8]) -> Result<(), String> {
    std::fs::write(file, data).map_err(|e| format!("{}: {}", file.display(), e))
}

fn rename(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::rename(from, to).map_err(|e| format!("{}: {}", to.display(), e))
}

// Kompiluje program do .sowa/<name>, tylko gdy kod, runtime, flagi albo rustc się zmieniły.
pub fn compile(out_dir: &Path, name: &str, p: &Program, panic_abort: bool, rustc: Rustc) -> Result<PathBuf, String> {
    let (rustc, ver) = rustc.0.join().map_err(|_| "rustc -vV: przerwane")??;
    let mut flags = FLAGS.to_vec();
    // Panika w obsłudze żądania nie zatrzymuje serwera, więc serwer potrzebuje kodu rozwijania stosu
    // (mk_server to zasób Server). Inny program panika i tak kończy.
    let abort = panic_abort || !p.root.contains("mk: mk_server");
    let panic = if abort { "panic=abort" } else { "panic=unwind" };
    flags.extend(["-C", panic]);
    if std::env::var_os("SOWA_SYMBOLS").is_none() {
        flags.extend(STRIP);
    }
    let mut h = DefaultHasher::new();
    (RUNTIME, RUNTIME_FLAGS, &ver).hash(&mut h);
    let lib = format!("libsowa_rt-{}-{:016x}.rlib", &panic[6..], h.finish());

    let mut main = format!("// rustc {}\n// {}\n// {}\n{}{}\n", flags.join(" "), ver.trim().replace('\n', ", "), lib, HEAD, p.root);
    let mut files: Vec<(String, String)> = vec![];
    for (f, code) in &p.units {
        let file = file_name(f);
        let names = if f == "consts" { "*" } else { f };
        main.push_str(&format!("#[path = \"{}\"]\nmod m_{};\nuse m_{}::{};\n", file, f, f, names));
        files.push((file, format!("use super::*;\n\n{}", code)));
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
        return Ok(exe);
    }
    let _ = std::fs::remove_file(&exe);
    runtime_lib(out_dir, &lib, abort, &rustc, &ver)?;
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
    cmd.current_dir(&dir).args(&flags).args(["--crate-name", &format!("sowa_{}", name)]);
    cmd.args(["--extern", &format!("sowa_rt=../{}", lib), "-o", "out", "main.rs"]);
    let first = cmd.output().map_err(|e| format!("rustc: {}", e))?;
    if !first.status.success() {
        // Uszkodzony katalog cache rustc nie może zatrzymać budowania, więc druga próba jest od zera.
        let _ = std::fs::remove_dir_all(dir.join("inc"));
        if !cmd.status().map_err(|e| format!("rustc: {}", e))?.success() {
            return Err(format!("rustc nie skompilował {}", dir.join("main.rs").display()));
        }
    }
    rename(&dir.join("out"), &exe)?;
    Ok(exe)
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

// Runtime jako biblioteka w .sowa/. Nazwa zawiera skrót kodu runtime, flag i wersji rustc.
fn runtime_lib(out_dir: &Path, name: &str, abort: bool, rustc: &Path, ver: &str) -> Result<(), String> {
    let lib = out_dir.join(name);
    if lib.is_file() {
        return Ok(());
    }
    // Osobny katalog na proces, bo program i testy mogą kompilować się naraz.
    let tmp = out_dir.join(format!("rt-{}.tmp", std::process::id()));
    std::fs::create_dir_all(&tmp).map_err(|e| format!("{}: {}", tmp.display(), e))?;
    let new = tmp.join("libsowa_rt.rlib");
    if ver == PREBUILT_BY {
        write(&new, PREBUILT[abort as usize])?;
    } else {
        write(&tmp.join("sowa_rt.rs"), RUNTIME.as_bytes())?;
        let mut cmd = Command::new(rustc);
        cmd.current_dir(&tmp).args(RUNTIME_FLAGS.split(' '));
        cmd.args(["-C", if abort { "panic=abort" } else { "panic=unwind" }, "-o", "libsowa_rt.rlib", "sowa_rt.rs"]);
        if !cmd.status().map_err(|e| format!("rustc: {}", e))?.success() {
            return Err(format!("rustc nie skompilował {}", tmp.join("sowa_rt.rs").display()));
        }
    }
    // Biblioteki poprzednich wersji nie są już potrzebne. Program i testy mogą mieć różny rodzaj biblioteki.
    for e in std::fs::read_dir(out_dir).into_iter().flatten().flatten() {
        let f = e.file_name().to_string_lossy().into_owned();
        if f.starts_with(&name[..name.len() - 21]) {
            let _ = std::fs::remove_file(e.path());
        }
    }
    rename(&new, &lib)?;
    let _ = std::fs::remove_dir_all(&tmp);
    Ok(())
}
