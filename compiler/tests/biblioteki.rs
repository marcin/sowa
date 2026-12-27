// Biblioteki z [libraries] w sowa.toml: wywołania, granica między biblioteką a aplikacją i sowa review.
mod wspolne;
use std::path::{Path, PathBuf};
use wspolne::*;

const LIB_TOML: &str = "[project]\nname = \"lib\"\nsrc = \"src\"\nimpl = \"impl\"\n";
const LIB_SRC: &str = "fn double(n: Int(α >= 0)) -> Int\n  example double(2) == 4\n";
const LIB_IMPL: &str = "fn double(n: Int(α >= 0)) -> Int\n  return helper(n) * 2\n\nfn helper(n: Int) -> Int\n  return n\n";
const APP_TOML: &str = "[project]\nname = \"app\"\nsrc = \"src\"\nimpl = \"impl\"\ndocs = \"docs\"\n\n[libraries]\nlib = { path = \"../lib\" }\n\n[resources]\nterminal = { type = \"Terminal\" }\n";
const APP_SRC: &str = "fn main(terminal: Terminal)\n\nfn f(n: Int) -> String\n  example f(3) == \"6\"\n";
const APP_IMPL: &str =
    "fn main(terminal: Terminal)\n  terminal.write(f(4))\n\nfn f(n: Int) -> String\n  return to_string(lib.double(n))\n";

// Biblioteka lib i aplikacja app, w której podane pliki zastępują domyślne.
fn repo(name: &str, changed: &[(&str, &str)]) -> PathBuf {
    let mut all = vec![
        ("lib/sowa.toml", LIB_TOML),
        ("lib/src/lib.sowa", LIB_SRC),
        ("lib/impl/lib.sowa", LIB_IMPL),
        ("app/sowa.toml", APP_TOML),
        ("app/docs/README.md", "# app\n"),
        ("app/src/main.sowa", APP_SRC),
        ("app/impl/main.sowa", APP_IMPL),
    ];
    all.retain(|(p, _)| !changed.iter().any(|(q, _)| p == q));
    all.extend(changed);
    files(&format!("biblioteki-{}", name), &all)
}

// Pierwszy błąd sowa check w katalogu `sub`; reszta wyjścia trafia do komunikatu testu.
fn fails(name: &str, sub: &str, changed: &[(&str, &str)], want: &str) {
    let out = sowa(&repo(name, changed).join(sub), &["check"], b"");
    assert_eq!(out.code, Some(1), "{}: {}{}", name, out.text(), out.stderr);
    assert!(out.stderr.contains(want), "{}: brak {:?} w:\n{}", name, want, out.stderr);
}

#[test]
fn aplikacja_wola_biblioteke() {
    let dir = repo("dziala", &[("app/docs/README.md", "# app\n\n```sowa\nlib.double(5) == 10\n```\n")]);
    let (app, lib) = (dir.join("app"), dir.join("lib"));
    for args in [&["check"][..], &["test"], &["test", "--release"]] {
        for d in [&app, &lib] {
            let out = sowa(d, args, b"");
            assert_eq!(out.code, Some(0), "{:?} {}: {}{}", args, d.display(), out.text(), out.stderr);
        }
    }
    // Przykłady biblioteki uruchamia tylko sowa test w jej katalogu.
    assert!(sowa(&app, &["test"], b"").text().contains("przykłady: 1,"));
    let fast = sowa(&app, &["run"], b"");
    assert_eq!(fast.text(), "8", "{}", fast.stderr);
    same("sowa run", &fast, &sowa(&app, &["run", "--release"], b""));
}

#[test]
fn warunek_parametru_obowiazuje_na_granicy() {
    let src = "fn main(terminal: Terminal)\n\nfn f(n: Int) -> String\n";
    let body = APP_IMPL.replace("f(4)", "f(0 - 4)");
    let app = repo("warunek", &[("app/src/main.sowa", src), ("app/impl/main.sowa", &body)]).join("app");
    let fast = sowa(&app, &["run"], b"");
    assert_ne!(fast.code, Some(0));
    assert!(fast.stderr.contains("lib.double: parametr n"), "{}", fast.stderr);
    same("sowa run", &fast, &sowa(&app, &["run", "--release"], b""));
}

#[test]
fn zle_wywolania() {
    let body = |expr: &str| APP_IMPL.replace("lib.double(n)", expr);
    for (name, expr, want) in [
        ("wewnetrzna", "lib.helper(n)", "impl/main.sowa:5: helper jest wewnętrzna w bibliotece lib"),
        ("nieznana", "lib.triple(n)", "impl/main.sowa:5: biblioteka lib nie ma funkcji triple (ma: double)"),
        ("bez-nazwy", "double(n)", "double"),
        ("bez-nawiasow", "lib.double", "lib.double to funkcja z biblioteki"),
        ("argumenty", "lib.double(n, n)", "za dużo argumentów dla lib.double"),
        ("typ", "lib.double<Int>(n)", "nie bierze typu"),
    ] {
        fails(name, "app", &[("app/impl/main.sowa", &body(expr))], want);
    }
}

#[test]
fn nazwa_biblioteki_jest_zajeta() {
    let want = "lib to nazwa biblioteki";
    let var = APP_IMPL.replace("  return to_string", "  lib = n\n  return to_string").replace("lib.double(n)", "n");
    fails("zmienna", "app", &[("app/impl/main.sowa", &var)], want);
    let (src, imp) = (APP_SRC.replace("f(n: Int)", "f(lib: Int)"), APP_IMPL.replace("f(n: Int)", "f(lib: Int)").replace("lib.double(n)", "3"));
    fails("parametr", "app", &[("app/src/main.sowa", &src), ("app/impl/main.sowa", &imp)], want);
    let lambda = APP_IMPL.replace("to_string(lib.double(n))", "to_string(sum([n].map(lib => 2)))");
    fails("lambda", "app", &[("app/impl/main.sowa", &lambda)], want);
}

// Funkcja aplikacji nie może zmienić działania biblioteki.
#[test]
fn aplikacja_nie_zaslania_wbudowanych() {
    let lib = LIB_IMPL.replace("return n\n", "return abs(n)\n");
    let app = format!("{}\nfn abs(n: Int) -> Int\n  return 0\n", APP_IMPL);
    let want = "abs zasłania funkcję wbudowaną, której używa biblioteka lib";
    fails("zaslania", "app", &[("lib/impl/lib.sowa", &lib), ("app/impl/main.sowa", &app)], want);
    // Taka sama nazwa jak w bibliotece nie przeszkadza.
    let app = format!("{}\nfn helper(n: Int) -> Int\n  return 0\n", APP_IMPL);
    let out = sowa(&repo("ta-sama", &[("app/impl/main.sowa", &app)]).join("app"), &["test"], b"");
    assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
}

#[test]
fn zly_wpis_albo_biblioteka() {
    let toml = |entry: &str| APP_TOML.replace("lib = { path = \"../lib\" }", entry);
    for (name, entry, want) in [
        ("bez-path", "lib = \"../lib\"", "sowa.toml:8: [libraries] lib: podaj katalog biblioteki"),
        ("inny-klucz", "lib = { path = \"../lib\", version = \"1\" }", "podaj katalog biblioteki"),
        ("brak", "lib = { path = \"../nie_ma\" }", "nie ma ../nie_ma/sowa.toml"),
        ("inna-nazwa", "inna = { path = \"../lib\" }", "nazywa się lib"),
        ("program", "app = { path = \"../app\" }", "../app nie jest biblioteką: ma funkcję main"),
    ] {
        fails(name, "app", &[("app/sowa.toml", &toml(entry))], want);
    }
    let resources = format!("{}\n[resources]\nclock = {{ type = \"Clock\" }}\n", LIB_TOML);
    fails("zasoby", "app", &[("lib/sowa.toml", &resources)], "a biblioteka nie ma zasobów");
    let bad = LIB_IMPL.replace("helper(n) * 2", "nieznana(n)");
    fails("blad-w-bibliotece", "app", &[("lib/impl/lib.sowa", &bad)], "../lib/impl/lib.sowa:2:");
    let cap = ("fn double(n: Int, clock: Clock) -> Int\n", "fn double(n: Int, clock: Clock) -> Int\n  return n\n");
    for sub in ["lib", "app"] {
        let changed = [("lib/src/lib.sowa", cap.0), ("lib/impl/lib.sowa", cap.1)];
        fails(&format!("uprawnienie-{}", sub), sub, &changed, "biblioteka nie może jeszcze brać uprawnień");
        let types = [("lib/src/types.sowa", "type Even = Int(α % 2 == 0)\n")];
        fails(&format!("typy-{}", sub), sub, &types, "biblioteka nie może jeszcze definiować typów");
        let nested = format!("{}\n[libraries]\ninna = {{ path = \"../inna\" }}\n", LIB_TOML);
        fails(&format!("zagniezdzona-{}", sub), sub, &[("lib/sowa.toml", &nested)], "nie może jeszcze używać innych bibliotek");
    }
}

#[test]
fn biblioteki_nie_da_sie_uruchomic() {
    let lib = repo("run", &[]).join("lib");
    for cmd in ["run", "build"] {
        let out = sowa(&lib, &[cmd], b"");
        assert_ne!(out.code, Some(0));
        assert!(out.stderr.contains("to biblioteka, więc nie ma programu"), "{}", out.stderr);
    }
}

fn git(dir: &Path, args: &[&str]) {
    let id = ["-c", "user.name=test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false"];
    let out = std::process::Command::new("git").arg("-C").arg(dir).args(id).args(args).output().unwrap();
    assert!(out.status.success(), "git {:?}: {}", args, String::from_utf8_lossy(&out.stderr));
}

#[test]
fn review_pokazuje_nowa_biblioteke() {
    let toml = APP_TOML.replace("\n[libraries]\nlib = { path = \"../lib\" }\n", "");
    let imp = APP_IMPL.replace("lib.double(n)", "n * 2");
    let dir = repo("review", &[("app/sowa.toml", &toml), ("app/impl/main.sowa", &imp)]);
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "a"]);
    let app = dir.join("app");
    std::fs::write(app.join("sowa.toml"), APP_TOML).unwrap();
    std::fs::write(app.join("impl/main.sowa"), APP_IMPL).unwrap();
    let out = sowa(&app, &["review", "--base", "HEAD"], b"");
    assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
    let line = out.text().lines().find(|l| l.contains("nowa biblioteka ../lib")).unwrap_or_default().to_string();
    assert!(line.contains("[1] uprawnienie"), "{}", out.text());
    // Baza z biblioteką bierze ją z tego samego commita, choć w katalogu roboczym jej już nie ma.
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "b"]);
    std::fs::write(app.join("sowa.toml"), &toml).unwrap();
    std::fs::write(app.join("impl/main.sowa"), &imp).unwrap();
    std::fs::remove_dir_all(dir.join("lib")).unwrap();
    let out = sowa(&app, &["review", "--base", "HEAD"], b"");
    assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
    assert!(out.text().contains("usunięta biblioteka"), "{}", out.text());
}
