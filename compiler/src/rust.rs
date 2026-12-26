// Kompilacja wygenerowanego Rusta przez rustc, z cache w .sowa/.
//
// - Program (`sowa build`, `sowa run`): runtime.rs i program w jednym pliku, -O i codegen-units=1,
//   więc LLVM widzi całość naraz i program jest najszybszy.
// - Testy: runtime to osobna biblioteka, kompilowana raz z -O, a program testów domyślnie bez
//   optymalizacji. Po zmianie w kodzie rustc kompiluje tylko wygenerowany kod.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;

const RUNTIME: &str = include_str!("runtime.rs");
const LIB: &str = "sowa_rt";

// Początek programu z runtime jako biblioteką. Nazwy z `use` w runtime.rs nie są publiczne.
const HEAD: &str = "#![allow(unused, unreachable_code, unused_mut, unused_parens, dead_code, non_snake_case, non_camel_case_types, unused_braces)]
extern crate sowa_rt;
use sowa_rt::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::rc::Rc;
";

pub fn compile_app(out_dir: &Path, name: &str, program: &str, panic_abort: bool) -> Result<PathBuf, String> {
    let mut flags = vec!["--edition=2021", "-O", "-C", "codegen-units=1"];
    if panic_abort {
        // Usuwa kod rozwijania stosu, bo błędy Sowy idą przez Result, ale panika kończy wtedy cały
        // proces, a nie tylko jeden wątek.
        flags.extend(["-C", "panic=abort"]);
    }
    let src = format!("// rustc {}\n{}\n// ---- program ----\n{}", flags.join(" "), RUNTIME, program);
    compile(out_dir, name, &src, &flags, false)
}

pub fn compile_tests(out_dir: &Path, name: &str, program: &str, optimize: bool, panic_abort: bool) -> Result<PathBuf, String> {
    // Bez debug-assertions, żeby kod bez optymalizacji zachowywał się tak samo jak z nią.
    let mut flags = match optimize {
        true => vec!["--edition=2021", "-O"],
        false => vec!["--edition=2021", "-C", "opt-level=0", "-C", "debug-assertions=off"],
    };
    if panic_abort {
        flags.extend(["-C", "panic=abort"]);
    }
    // Skrót runtime w źródle: po zmianie runtime program też trzeba skompilować od nowa.
    let mut h = DefaultHasher::new();
    RUNTIME.hash(&mut h);
    let src = format!("// rustc {}\n// runtime {:016x}\n{}{}", flags.join(" "), h.finish(), HEAD, program);
    compile(out_dir, name, &src, &flags, true)
}

fn rustc() -> Result<PathBuf, String> {
    crate::find_tool("SOWA_RUSTC", "rustc", ".cargo/bin/rustc")
        .ok_or_else(|| "nie znaleziono rustc: zainstaluj Rusta (https://rustup.rs) albo podaj ścieżkę w SOWA_RUSTC".into())
}

fn write(file: &Path, text: &str) -> Result<(), String> {
    std::fs::write(file, text).map_err(|e| format!("{}: {}", file.display(), e))
}

fn run_rustc(cmd: &mut Command, out: &Path, file: &Path) -> Result<(), String> {
    let status = cmd.arg("-o").arg(out).arg(file).status().map_err(|e| format!("rustc: {}", e))?;
    if !status.success() {
        let _ = std::fs::remove_file(out);
        return Err(format!("rustc nie skompilował {}", file.display()));
    }
    Ok(())
}

// Kompiluje źródło do .sowa/<name>, tylko gdy kod albo flagi się zmieniły.
fn compile(out_dir: &Path, name: &str, src: &str, flags: &[&str], with_lib: bool) -> Result<PathBuf, String> {
    let file = out_dir.join(format!("{}.rs", name));
    let exe = out_dir.join(name);
    if exe.is_file() && std::fs::read_to_string(&file).is_ok_and(|old| old == src) {
        return Ok(exe);
    }
    // Najpierw znika stary wynik: przerwana kompilacja nie zostawi go obok nowego źródła.
    let _ = std::fs::remove_file(&exe);
    let rustc = rustc()?;
    let mut cmd = Command::new(&rustc);
    cmd.args(flags).args(["--crate-name", &format!("sowa_{}", name)]);
    if with_lib {
        let lib = runtime_lib(out_dir, &rustc)?;
        cmd.arg("--extern").arg(format!("{}={}", LIB, lib.display()));
    }
    write(&file, src)?;
    run_rustc(&mut cmd, &exe, &file)?;
    Ok(exe)
}

// Runtime jako biblioteka w .sowa/. Biblioteka działa tylko z tym rustc, który ją skompilował,
// więc jego wersja jest zapisana w źródle razem z flagami.
fn runtime_lib(out_dir: &Path, rustc: &Path) -> Result<PathBuf, String> {
    let flags = ["--edition=2021", "-O", "--crate-type=rlib", "--crate-name", LIB];
    let ver = Command::new(rustc).arg("-vV").output().map_err(|e| format!("{}: {}", rustc.display(), e))?;
    let ver = String::from_utf8_lossy(&ver.stdout).trim().replace('\n', ", ");
    let file = out_dir.join(format!("{}.rs", LIB));
    let lib = out_dir.join(format!("lib{}.rlib", LIB));
    let src = format!("// rustc {} ({})\n{}", flags.join(" "), ver, RUNTIME);
    if lib.is_file() && std::fs::read_to_string(&file).is_ok_and(|old| old == src) {
        return Ok(lib);
    }
    let _ = std::fs::remove_file(&lib);
    write(&file, &src)?;
    run_rustc(Command::new(rustc).args(flags), &lib, &file)?;
    Ok(lib)
}
