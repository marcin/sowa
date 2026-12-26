// Wspólne dla testów z tests/: kopia projektu testowego, uruchomienie sowa i porównanie wyjść.
#![allow(dead_code)]
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub struct Out {
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: String,
}

impl Out {
    // Wyjście jako tekst; bajty spoza UTF-8 zamienia na U+FFFD.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.stdout).into_owned()
    }
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        // .sowa to wyniki poprzednich uruchomień w tym samym katalogu.
        if e.file_name() == ".sowa" {
            continue;
        }
        let dst = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy(&e.path(), &dst);
        } else {
            std::fs::copy(e.path(), dst).unwrap();
        }
    }
}

// Kopia tests/<from> w katalogu tymczasowym; `name` odróżnia kopie z różnych testów.
pub fn project(from: &str, name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sowa-{}-{}-{}", from, name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(from), &dir);
    dir
}

// Projekt z podanych plików (ścieżka, treść), bez katalogu w tests/.
pub fn files(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sowa-pliki-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (path, text) in files {
        let p = dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    dir
}

pub fn sowa(dir: &Path, args: &[&str], input: &[u8]) -> Out {
    sowa_args(dir, args, &[], input)
}

// sowa ARGS KATALOG -- PROG; bez PROG nie ma też `--`.
pub fn sowa_args(dir: &Path, args: &[&str], prog: &[&str], input: &[u8]) -> Out {
    let mut c = Command::new(env!("CARGO_BIN_EXE_sowa"));
    c.args(args).arg(dir);
    if !prog.is_empty() {
        c.arg("--").args(prog);
    }
    let out = run(c, input);
    // Gdy w `use` pliku brakuje nazwy, rust.rs kompiluje drugi raz z `use super::*`. Tutaj to błąd.
    for d in ["app_rs.d", "test_rs.d"] {
        for e in std::fs::read_dir(dir.join(".sowa").join(d)).into_iter().flatten().flatten() {
            let text = std::fs::read_to_string(e.path()).unwrap_or_default();
            assert!(!text.contains("use super::*;"), "{}: w `use` brakuje nazwy", e.path().display());
        }
    }
    out
}

pub fn run(mut c: Command, input: &[u8]) -> Out {
    let mut p = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    // Osobny wątek, bo duże wejście i duże wyjście naraz zablokowałyby oba potoki. Program może też nie czytać wejścia.
    let mut stdin = p.stdin.take().unwrap();
    let input = input.to_vec();
    let w = std::thread::spawn(move || {
        let _ = stdin.write_all(&input);
    });
    let o = p.wait_with_output().unwrap();
    w.join().unwrap();
    Out { code: o.status.code(), stdout: o.stdout, stderr: String::from_utf8_lossy(&o.stderr).into_owned() }
}

// Przy różnicy pokazuje pierwszą inną linię, a nie dwa całe wyjścia.
pub fn same(what: &str, fast: &Out, other: &Out) {
    for (name, a, b) in [("stdout", fast.text(), other.text()), ("stderr", fast.stderr.clone(), other.stderr.clone())] {
        if a != b {
            let k = a.lines().zip(b.lines()).take_while(|(x, y)| x == y).count();
            panic!("{}: {}, linia {}\n  od razu: {:?}\n  drugie:  {:?}", what, name, k + 1, a.lines().nth(k), b.lines().nth(k));
        }
    }
    assert!(fast.stdout == other.stdout, "{}: stdout różni się bajtami", what);
    assert_eq!(fast.code, other.code, "{}: kod wyjścia", what);
}
