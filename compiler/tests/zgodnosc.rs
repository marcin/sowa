// Program wykonany od razu (vm.rs) i program zbudowany przez rustc muszą dać to samo wyjście
// i ten sam kod wyjścia. Projekt zgodnosc/ używa każdej konstrukcji języka, a część jego
// przykładów celowo nie przechodzi, żeby porównać też komunikaty.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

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

fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sowa-{}-{}", name, std::process::id()));
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/zgodnosc"), &dir);
    dir
}

fn sowa(dir: &Path, args: &[&str], input: &str) -> (Option<i32>, String, String) {
    let mut p = Command::new(env!("CARGO_BIN_EXE_sowa"))
        .args(args)
        .arg(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    p.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    let o = p.wait_with_output().unwrap();
    (o.status.code(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
}

// Przy różnicy pokazuje pierwszą inną linię, a nie dwa całe wyjścia.
fn same(what: &str, fast: &(Option<i32>, String, String), rustc: &(Option<i32>, String, String)) {
    assert_eq!(fast.0, rustc.0, "{}: kod wyjścia", what);
    for (name, a, b) in [("stdout", &fast.1, &rustc.1), ("stderr", &fast.2, &rustc.2)] {
        if a != b {
            let k = a.lines().zip(b.lines()).take_while(|(x, y)| x == y).count();
            panic!("{}: {}, linia {}\n  od razu: {:?}\n  rustc:   {:?}", what, name, k + 1, a.lines().nth(k), b.lines().nth(k));
        }
    }
}

#[test]
fn testy_daja_to_samo_co_przez_rustc() {
    let dir = project("testy");
    let fast = sowa(&dir, &["test"], "");
    assert_eq!(fast.0, Some(1), "{}", fast.2);
    assert!(fast.1.contains("błąd programu: dzielenie przez zero"), "{}", fast.1);
    same("sowa test", &fast, &sowa(&dir, &["test", "--release"], ""));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn program_daje_to_samo_co_przez_rustc() {
    let dir = project("program");
    // 105 kończy przez terminal.exit(3), a 5 dzieli przez zero.
    for (input, code) in [("12", 0), ("/ok", 0), ("abc", 0), ("105", 3), ("5", 1)] {
        let fast = sowa(&dir, &["run", "--fake", "http"], input);
        assert_eq!(fast.0, Some(code), "wejście {}: {}{}", input, fast.1, fast.2);
        same(&format!("sowa run, wejście {}", input), &fast, &sowa(&dir, &["run", "--release", "--fake", "http"], input));
    }
    std::fs::remove_dir_all(dir).unwrap();
}
