// Specyfikacja w src/ ma rozszerzenie .sowa, kod w impl/ .impl.sowa, a testy w tests/ .test.sowa. Plik z rozszerzeniem
// z innego katalogu to błąd z nową nazwą, a nie plik pominięty bez ostrzeżenia.
mod wspolne;
use std::path::Path;
use std::process::Command;
use wspolne::*;

const TOML: &str = "[project]\nname = \"p\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n";
const SRC: &str = "fn main(terminal: Terminal)\n";
const IMPL: &str = "fn main(terminal: Terminal)\n  terminal.write(\"\")\n";
const TEST: &str = "test Pusty wynik\n  run_main().output == \"\"\n";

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
    let want = "impl/main.sowa: pliki w impl/ mają rozszerzenie .impl.sowa; zmień nazwę na impl/main.impl.sowa\n";
    check_fails("impl", "src/main.sowa", "impl/main.sowa", want);
    let want = "impl/main.test.sowa: pliki w impl/ mają rozszerzenie .impl.sowa; zmień nazwę na impl/main.impl.sowa\n";
    check_fails("impl-test", "src/main.sowa", "impl/main.test.sowa", want);
    let want = "src/main.impl.sowa: pliki w src/ mają rozszerzenie .sowa; zmień nazwę na src/main.sowa\n";
    check_fails("src", "src/main.impl.sowa", "impl/main.impl.sowa", want);
    let want = "src/main.test.sowa: pliki w src/ mają rozszerzenie .sowa; zmień nazwę na src/main.sowa\n";
    check_fails("src-test", "src/main.test.sowa", "impl/main.impl.sowa", want);
    for name in ["tests/main.sowa", "tests/main.impl.sowa"] {
        let want = format!("{}: pliki w tests/ mają rozszerzenie .test.sowa; zmień nazwę na tests/main.test.sowa\n", name);
        let dir = files("rozszerzenia-tests", &[("sowa.toml", TOML), ("src/main.sowa", SRC), ("impl/main.impl.sowa", IMPL), (name, TEST)]);
        let out = sowa(&dir, &["check"], b"");
        assert!(out.code == Some(1) && out.stderr.contains(&want), "{}{}", out.text(), out.stderr);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

// Przy src = "." inny projekt leży w src/, ale jego pliki .impl.sowa są na swoim miejscu.
#[test]
fn projekt_w_projekcie() {
    let toml = "[project]\nname = \"p\"\nsrc = \".\"\n";
    let inner = [("w/sowa.toml", TOML), ("w/src/main.sowa", SRC), ("w/impl/main.impl.sowa", IMPL)];
    let dir = files("rozszerzenia-wewnatrz", &[&[("sowa.toml", toml), ("a.impl.sowa", "")], &inner[..]].concat());
    let out = sowa(&dir, &["check"], b"");
    assert_eq!(out.code, Some(1), "{}{}", out.text(), out.stderr);
    assert!(out.stderr.contains("a.impl.sowa: pliki w ./ mają rozszerzenie .sowa") && !out.stderr.contains("w/impl/main.impl.sowa"), "{}", out.stderr);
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
            ("app/impl/main.impl.sowa", IMPL),
        ],
    );
    let out = sowa(&dir.join("app"), &["check"], b"");
    let all = format!("{}{}", out.text(), out.stderr);
    assert_eq!(out.code, Some(1), "{}", all);
    assert!(all.contains("../lib/impl/lib.sowa: pliki w ../lib/impl/ mają rozszerzenie .impl.sowa; zmień nazwę na ../lib/impl/lib.impl.sowa"), "{}", all);
    std::fs::remove_dir_all(dir).unwrap();
}

fn git(dir: &Path, args: &[&str]) {
    let id = ["-c", "user.name=test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false"];
    let out = Command::new("git").arg("-C").arg(dir).args(id).args(args).output().unwrap();
    assert!(out.status.success(), "git {:?}: {}", args, String::from_utf8_lossy(&out.stderr));
}

fn commit(dir: &Path) {
    git(dir, &["init", "-q"]);
    git(dir, &["add", "."]);
    git(dir, &["commit", "-q", "-m", "a"]);
}

// Commit sprzed zmiany rozszerzeń nadal może być bazą dla sowa review, a sama zmiana nazw to nie zmiana kodu ani testów.
#[test]
fn review_ze_starymi_rozszerzeniami_w_bazie() {
    for (i, code) in ["impl/main.sw", "impl/main.sowa"].into_iter().enumerate() {
        let name = format!("rozszerzenia-review-{}", i);
        let dir = files(&name, &[("sowa.toml", TOML), ("src/main.sowa", SRC), (code, IMPL), ("tests/main.sowa", TEST)]);
        commit(&dir);
        std::fs::rename(dir.join(code), dir.join("impl/main.impl.sowa")).unwrap();
        std::fs::rename(dir.join("tests/main.sowa"), dir.join("tests/main.test.sowa")).unwrap();
        let out = sowa(&dir, &["review", "--base", "HEAD"], b"");
        assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
        assert!(!out.text().contains("impl/") && !out.text().contains("test"), "{}", out.text());
        std::fs::write(dir.join("impl/main.impl.sowa"), IMPL.replace("write(\"\")", "write(\"a\")")).unwrap();
        std::fs::remove_file(dir.join("tests/main.test.sowa")).unwrap();
        let out = sowa(&dir, &["review", "--base", "HEAD"], b"");
        assert!(out.text().contains("Kod (impl/): 1 plik, 2 linie") && out.text().contains("Pusty wynik"), "{}", out.text());
        std::fs::remove_dir_all(dir).unwrap();
    }
}

// Zmiana nazwy pliku z testami zachowuje zatwierdzenie, a test zgubiony przy okazji je unieważnia.
#[test]
fn zatwierdzenie_po_zmianie_nazwy_testow() {
    let two = format!("{}\ntest Kod zero\n  run_main().code == 0\n\ntest Bez błędów\n  run_main().errors == \"\"\n", TEST);
    let all = [("sowa.toml", TOML), ("src/main.sowa", SRC), ("impl/main.impl.sowa", IMPL), ("tests/main.sowa", &two)];
    let dir = files("rozszerzenia-zatwierdzenie", &[&all[..], &[("CODEOWNERS", "src/ @a\nsowa.toml @a\n")]].concat());
    commit(&dir);
    std::fs::rename(dir.join("tests/main.sowa"), dir.join("tests/main.test.sowa")).unwrap();
    git(&dir, &["add", "."]);
    let out = sowa(&dir, &["check", "--ci", "--approved-at", "HEAD"], b"");
    assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
    std::fs::write(dir.join("tests/main.test.sowa"), two.replace("test Kod zero\n  run_main().code == 0\n\n", "")).unwrap();
    git(&dir, &["add", "."]);
    let out = sowa(&dir, &["check", "--ci", "--approved-at", "HEAD"], b"");
    let all = format!("{}{}", out.text(), out.stderr);
    assert!(out.code == Some(1) && all.contains("tests/main.sowa: usunięty albo zmieniony test Kod zero"), "{}", all);
    std::fs::remove_dir_all(dir).unwrap();
}
