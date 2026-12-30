// Specyfikacja w src/ i testy w tests/ mają rozszerzenie .sowa, a kod w impl/ .sw. Plik z rozszerzeniem
// z innego katalogu to błąd z nową nazwą, a nie plik pominięty bez ostrzeżenia.
mod wspolne;
use std::path::Path;
use std::process::Command;
use wspolne::*;

const TOML: &str = "[project]\nname = \"p\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n";
const SRC: &str = "fn main(terminal: Terminal)\n";
const IMPL: &str = "fn main(terminal: Terminal)\n  terminal.write(\"\")\n";

fn check_fails(name: &str, src: &str, code: &str, want: &str) {
    let dir = files(&format!("rozszerzenia-{}", name), &[("sowa.toml", TOML), (src, SRC), (code, IMPL)]);
    let out = sowa(&dir, &["check"], b"");
    let all = format!("{}{}", out.text(), out.stderr);
    assert_eq!(out.code, Some(1), "{}", all);
    assert!(all.contains(want), "{}", all);
    assert!(!all.contains("nie ma ciała"), "{}", all);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn zle_rozszerzenie_to_blad() {
    let want = "impl/main.sowa: pliki w impl/ mają rozszerzenie .sw; zmień nazwę na impl/main.sw";
    check_fails("impl", "src/main.sowa", "impl/main.sowa", want);
    let want = "src/main.sw: pliki w src/ mają rozszerzenie .sowa; zmień nazwę na src/main.sowa";
    check_fails("src", "src/main.sw", "impl/main.sw", want);
    let want = "tests/main.sw: pliki w tests/ mają rozszerzenie .sowa; zmień nazwę na tests/main.sowa";
    let test = ("tests/main.sw", "test Pusty wynik\n  run_main().output == \"\"\n");
    let dir = files("rozszerzenia-tests", &[("sowa.toml", TOML), ("src/main.sowa", SRC), ("impl/main.sw", IMPL), test]);
    let out = sowa(&dir, &["check"], b"");
    assert!(out.code == Some(1) && out.stderr.contains(want), "{}{}", out.text(), out.stderr);
    std::fs::remove_dir_all(dir).unwrap();
}

// Przy src = "." inny projekt leży w src/, ale jego pliki .sw są na swoim miejscu.
#[test]
fn projekt_w_projekcie() {
    let toml = "[project]\nname = \"p\"\nsrc = \".\"\n";
    let inner = [("w/sowa.toml", TOML), ("w/src/main.sowa", SRC), ("w/impl/main.sw", IMPL)];
    let dir = files("rozszerzenia-wewnatrz", &[&[("sowa.toml", toml), ("a.sw", "")], &inner[..]].concat());
    let out = sowa(&dir, &["check"], b"");
    assert_eq!(out.code, Some(1), "{}{}", out.text(), out.stderr);
    assert!(out.stderr.contains("a.sw: pliki w ./ mają rozszerzenie .sowa") && !out.stderr.contains("w/impl/main.sw"), "{}", out.stderr);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn zle_rozszerzenie_w_bibliotece() {
    let app = format!("{}\n[libraries]\nlib = {{ path = \"../lib\" }}\n", TOML);
    let f = "fn double(n: Int) -> Int\n";
    let body = format!("{}  return n * 2\n", f);
    let dir = files(
        "rozszerzenia-biblioteka",
        &[
            ("lib/sowa.toml", "[project]\nname = \"lib\"\n"),
            ("lib/src/lib.sowa", f),
            ("lib/impl/lib.sowa", &body),
            ("app/sowa.toml", &app),
            ("app/src/main.sowa", SRC),
            ("app/impl/main.sw", IMPL),
        ],
    );
    let out = sowa(&dir.join("app"), &["check"], b"");
    let all = format!("{}{}", out.text(), out.stderr);
    assert_eq!(out.code, Some(1), "{}", all);
    assert!(all.contains("../lib/impl/lib.sowa: pliki w ../lib/impl/ mają rozszerzenie .sw; zmień nazwę na ../lib/impl/lib.sw"), "{}", all);
    std::fs::remove_dir_all(dir).unwrap();
}

fn git(dir: &Path, args: &[&str]) {
    let id = ["-c", "user.name=test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false"];
    let out = Command::new("git").arg("-C").arg(dir).args(id).args(args).output().unwrap();
    assert!(out.status.success(), "git {:?}: {}", args, String::from_utf8_lossy(&out.stderr));
}

// Commit sprzed zmiany rozszerzenia nadal może być bazą dla sowa review.
#[test]
fn review_ze_starym_rozszerzeniem_w_bazie() {
    let dir = files("rozszerzenia-review", &[("sowa.toml", TOML), ("src/main.sowa", SRC), ("impl/main.sowa", IMPL)]);
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "a"]);
    std::fs::rename(dir.join("impl/main.sowa"), dir.join("impl/main.sw")).unwrap();
    let out = sowa(&dir, &["review", "--base", "HEAD"], b"");
    assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
    assert!(out.text().contains("Kod (impl/)"), "{}", out.text());
    std::fs::remove_dir_all(dir).unwrap();
}
