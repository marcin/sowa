// Biblioteki z kodem w Ruście: wywołania w sowa test, run i build, ostrzeżenia, komunikaty i sowa review.
// Biblioteki w testach nie mają zależności, więc cargo nie potrzebuje sieci.
mod wspolne;
use std::path::PathBuf;
use wspolne::*;

const LIB_TOML: &str = "[project]\nname = \"lib\"\n";
const LIB_SRC: &str = "type Failure = Empty | TooLong

fn half(n: Int) -> Int
fn root(x: Float) -> Float
fn both(a: Bool, b: Bool) -> Bool
fn shout(text: String) -> String | Failure
  example shout(\"żółw\") == \"ŻÓŁW!\"
  example shout(\"\") == Empty
fn turn(data: Bytes) -> Bytes
fn number(kind: Int) -> Int | Failure
fn loop(mod: String) -> Int
";
const CARGO: &str = "[package]\nname = \"lib\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
const LOCK: &str = "version = 4\n\n[[package]]\nname = \"lib\"\nversion = \"0.1.0\"\n";
const CODE: &str = r#"pub fn half(n: i64) -> i64 { n / 2 }
pub fn root(x: f64) -> f64 { x.sqrt() }
pub fn both(a: bool, b: bool) -> bool { a && b }
pub fn shout(text: &str) -> Result<String, &'static str> {
    match text.len() {
        0 => Err("Empty"),
        1..=20 => Ok(text.to_uppercase() + "!"),
        _ => Err("Inny"),
    }
}
pub fn turn(data: &[u8]) -> Vec<u8> { data.iter().rev().copied().collect() }
pub fn number(kind: i64) -> Result<i64, String> {
    match kind {
        0 => Err("Empty".into()),
        1 => Ok(-1),
        2 => Ok(i64::MAX),
        3 => panic!("nie umiem {}", kind),
        _ => Ok(kind),
    }
}
pub fn r#loop(r#mod: &str) -> i64 { r#mod.len() as i64 }
"#;
const APP_TOML: &str = "[project]\nname = \"app\"\n\n[libraries]\nlib = { rust = \"../lib\" }\n";
const APP_SRC: &str = "fn main(terminal: Terminal)\n";
const APP_IMPL: &str = "fn main(terminal: Terminal)
  line = terminal.read_line()
  match rust.lib.shout(line)
    rust.lib.Empty => terminal.write(\"pusto\")
    rust.lib.TooLong => terminal.write(\"za długo\")
    String s => terminal.write(s)
  match rust.lib.number(len(line))
    rust.lib.Empty => terminal.write(\" brak\")
    rust.lib.TooLong => terminal.write(\" ?\")
    Int n => terminal.write(\" \" + to_string(n))
  terminal.write(\" \" + to_string(rust.lib.half(9)) + \" \" + to_string(rust.lib.root(2.25)) + \" \" + to_string(rust.lib.both(true, false)))
  terminal.write(\" \" + to_hex(rust.lib.turn(bytes([1, 2, 255]))) + to_hex(rust.lib.turn(bytes([]))))
";
const DANGER: &str = "jest w Ruście, więc jest niebezpieczna: może czytać pliki i łączyć się z siecią, a kompilator tego nie sprawdza";
const ADVICE: &str = "bezpieczniej napisać ją w Sowie: zamiast rust/ zrób impl/lib.impl.sowa, a src/lib.sowa zostaje bez zmian";

fn repo(name: &str, changed: &[(&str, &str)]) -> PathBuf {
    let mut all = vec![
        ("lib/sowa.toml", LIB_TOML),
        ("lib/src/lib.sowa", LIB_SRC),
        ("lib/rust/Cargo.toml", CARGO),
        ("lib/rust/Cargo.lock", LOCK),
        ("lib/rust/src/lib.rs", CODE),
        ("app/sowa.toml", APP_TOML),
        ("app/src/main.sowa", APP_SRC),
        ("app/impl/main.impl.sowa", APP_IMPL),
    ];
    all.retain(|(p, _)| !changed.iter().any(|(q, _)| p == q));
    // Pusta treść: tego pliku ma nie być.
    all.extend(changed.iter().filter(|(_, t)| !t.is_empty()));
    files(&format!("rust-{}", name), &all)
}

fn fails(name: &str, sub: &str, cmd: &str, changed: &[(&str, &str)], want: &[&str]) {
    let out = sowa(&repo(name, changed).join(sub), &[cmd], b"");
    assert_eq!(out.code, Some(1), "{}: {}{}", name, out.text(), out.stderr);
    for w in want {
        assert!(out.stderr.contains(w), "{}: brak {:?} w:\n{}", name, w, out.stderr);
    }
}

#[test]
fn dziala_tak_samo_w_run_i_build() {
    let dir = repo("dziala", &[]);
    let (app, lib) = (dir.join("app"), dir.join("lib"));
    for args in [&["test"][..], &["test", "--release"]] {
        let out = sowa(&lib, args, b"");
        assert_eq!(out.code, Some(0), "{:?}: {}{}", args, out.text(), out.stderr);
        assert!(out.text().contains("przykłady: 2,"), "{}", out.text());
    }
    for (input, want) in [("żółw", Ok("ŻÓŁW! 4 4 1.5 false ff0201")), ("", Ok("pusto brak 4 1.5 false ff0201"))] {
        let fast = sowa(&app, &["run"], input.as_bytes());
        assert_eq!(fast.text(), want.unwrap_or_else(|e: &str| e), "{}", fast.stderr);
        same("sowa run", &fast, &sowa(&app, &["run", "--release"], input.as_bytes()));
    }
    // Zły wynik z Rusta zatrzymuje program, zamiast wejść do niego jako poprawna wartość.
    for (input, want) in [
        ("ab", "poza zakresem"),
        ("abc", "rust.lib.number: panika w Ruście: nie umiem 3 (src/lib.rs:17)"),
        ("aaaaaaaaaaaaaaaaaaaaaaaaaa", "rust.lib.shout: kod w Ruście zwrócił błąd Inny, a typ wyniku go nie ma"),
    ] {
        let fast = sowa(&app, &["run"], input.as_bytes());
        assert_ne!(fast.code, Some(0), "{}", input);
        assert!(fast.stderr.contains(want), "{}: brak {:?} w:\n{}", input, want, fast.stderr);
        same("sowa run", &fast, &sowa(&app, &["run", "--release"], input.as_bytes()));
    }
}

// Kodu w Ruście kompilator nie zna, ale warunku z typu wyniku pilnuje jak w każdej funkcji.
#[test]
fn warunek_wyniku_obowiazuje() {
    let src = LIB_SRC.replace("-> Int | Failure", "-> Int(value >= 0) | Failure");
    let dir = repo("warunek", &[("lib/src/lib.sowa", &src)]);
    let out = sowa(&dir.join("lib"), &["test"], b"");
    assert!(out.text().contains("number: wynik: -1 nie jest Int(value >= 0) | Failure"), "{}{}", out.text(), out.stderr);
    let fast = sowa(&dir.join("app"), &["run"], b"a");
    assert!(fast.stderr.contains("rust.lib.number: wynik: -1 nie jest Int(value >= 0)"), "{}", fast.stderr);
    same("sowa run", &fast, &sowa(&dir.join("app"), &["run", "--release"], b"a"));
}

// `0.5` w warunku to Float także w dopisanym ciele funkcji.
#[test]
fn ulamek_w_warunku() {
    let dir = repo(
        "ulamek",
        &[
            ("lib/src/lib.sowa", "fn half(x: Float(value >= 0.5)) -> Float(value >= 0.25)\n  example half(0.5) == 0.25\n"),
            ("lib/rust/src/lib.rs", "pub fn half(x: f64) -> f64 { x / 2.0 }\n"),
            ("app/impl/main.impl.sowa", "fn main(terminal: Terminal)\n  terminal.write(to_string(rust.lib.half(3.0)))\n"),
        ],
    );
    let out = sowa(&dir.join("lib"), &["test"], b"");
    assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
    for args in [&["run"][..], &["run", "--release"]] {
        let out = sowa(&dir.join("app"), args, b"");
        assert_eq!(out.text(), "1.5", "{}", out.stderr);
    }
}

#[test]
fn ostrzega_i_radzi_napisac_w_sowie() {
    let dir = repo("uwaga", &[]);
    for (sub, at) in [("app", "uwaga: sowa.toml:5: biblioteka lib "), ("lib", "uwaga: rust/Cargo.toml: biblioteka lib ")] {
        for cmd in ["check", "test", "build", "run"] {
            if sub == "lib" && (cmd == "build" || cmd == "run") {
                continue;
            }
            let out = sowa(&dir.join(sub), &[cmd], b"");
            assert_eq!(out.code, Some(0), "{} {}: {}", sub, cmd, out.stderr);
            assert!(out.stderr.contains(&format!("{}{}", at, DANGER)), "{} {}:\n{}", sub, cmd, out.stderr);
            assert!(out.stderr.contains(ADVICE), "{} {}:\n{}", sub, cmd, out.stderr);
        }
    }
}

// build.rs i kod biblioteki to programy, których przed zatwierdzeniem nikt nie przeczytał.
#[test]
fn check_nie_uruchamia_kodu_w_ruscie() {
    let dir = repo("check", &[("lib/rust/src/lib.rs", "to nie jest Rust")]);
    for sub in ["app", "lib"] {
        let out = sowa(&dir.join(sub), &["check"], b"");
        assert_eq!(out.code, Some(0), "{}", out.stderr);
        assert!(!dir.join(sub).join(".sowa/rust").exists());
    }
    fails("nie-rust", "app", "test", &[("lib/rust/src/lib.rs", "to nie jest Rust")], &["biblioteka lib nie kompiluje się w Ruście:", "src/lib.rs:1"]);
}

#[test]
fn zla_biblioteka() {
    let spec = |text: &str| format!("fn f{}\n", text);
    let only = "funkcja w Ruście może mieć na razie tylko Int, Float, Bool, String i Bytes";
    for (name, text, want) in [
        ("lista", "(xs: List<Int>) -> Int", format!("src/lib.sowa:1: {}, a xs ma typ List<Int>", only)),
        ("bez-wyniku", "(n: Int)", "src/lib.sowa:1: f jest w Ruście, więc musi coś zwracać".into()),
        ("dwa-wyniki", "(n: Int) -> Int | String", "src/lib.sowa:1: f jest w Ruście, więc jej wynik to jeden typ i ewentualnie błędy".into()),
    ] {
        fails(name, "lib", "check", &[("lib/src/lib.sowa", &spec(text))], &[&want]);
    }
    fails("bez-lock", "lib", "check", &[("lib/rust/Cargo.lock", "")], &["rust/Cargo.toml: nie ma rust/Cargo.lock; utwórz go: cargo generate-lockfile"]);
    fails("bez-lock-app", "app", "check", &[("lib/rust/Cargo.lock", "")], &["../lib/rust/Cargo.toml: nie ma rust/Cargo.lock"]);
    fails("impl-i-rust", "lib", "check", &[("lib/impl/lib.impl.sowa", "fn half(n: Int) -> Int\n  return n\n")], &["impl/lib.impl.sowa: kod tej biblioteki jest w rust/, więc impl/ musi być puste"]);
    let other = "[package]\nname = \"inna\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
    fails("pakiet", "lib", "test", &[("lib/rust/Cargo.toml", other), ("lib/rust/Cargo.lock", &LOCK.replace("\"lib\"", "\"inna\""))], &["pakiet w rust/Cargo.toml musi nazywać się lib"]);
}

#[test]
fn inna_sygnatura_w_ruscie() {
    let code = CODE.replace("half(n: i64) -> i64", "half(n: i32) -> i32").replace("pub fn both", "fn both");
    fails(
        "sygnatura",
        "lib",
        "test",
        &[("lib/rust/src/lib.rs", &code)],
        &["src/lib.sowa:3: half nie pasuje do kodu w Ruście", "ma być: pub fn half(n: i64) -> i64", "src/lib.sowa:5: both nie pasuje", "pub fn both(a: bool, b: bool) -> bool"],
    );
}

#[test]
fn wpis_mowi_ze_kod_jest_w_ruscie() {
    let toml = APP_TOML.replace("rust =", "path =");
    fails("path", "app", "check", &[("app/sowa.toml", &toml)], &["sowa.toml:5: [libraries] lib: kod tej biblioteki jest w Ruście, a to trzeba napisać: lib = { rust = \"../lib\" }"]);
    let own = [("lib/rust/Cargo.toml", ""), ("lib/rust/Cargo.lock", ""), ("lib/rust/src/lib.rs", ""), ("lib/src/lib.sowa", "fn f() -> Int\n"), ("lib/impl/lib.impl.sowa", "fn f() -> Int\n  return 1\n")];
    fails("rust", "app", "check", &own, &["sowa.toml:5: [libraries] lib: biblioteka w ../lib nie ma rust/Cargo.toml, więc jest w Sowie; napisz lib = { path = \"../lib\" }"]);
}

// Dwie biblioteki nazywają się lib, więc ta w Ruście ma w aplikacji inną nazwę.
#[test]
fn inna_nazwa_w_aplikacji() {
    let toml = APP_TOML.replace("lib = { rust = \"../lib\" }", "lib = { path = \"../sowa\" }\nother = { rust = \"../lib\", name = \"lib\" }");
    let code = APP_IMPL.replace("rust.lib.", "rust.other.").replace("rust.other.half(9)", "rust.other.half(lib.nine())");
    let own = [("sowa/sowa.toml", LIB_TOML), ("sowa/src/lib.sowa", "fn nine() -> Int\n"), ("sowa/impl/lib.impl.sowa", "fn nine() -> Int\n  return 9\n")];
    let app = repo("nazwa", &[&own[..], &[("app/sowa.toml", &toml), ("app/impl/main.impl.sowa", &code)]].concat()).join("app");
    let fast = sowa(&app, &["run"], "żółw".as_bytes());
    assert_eq!(fast.text(), "ŻÓŁW! 4 4 1.5 false ff0201", "{}", fast.stderr);
    same("sowa run", &fast, &sowa(&app, &["run", "--release"], "żółw".as_bytes()));
}

// Biblioteka stoi za `rust.`, więc `lib` jest wolne dla zmiennej i katalogu.
#[test]
fn nazwa_biblioteki_zostaje_wolna() {
    let spec = "type Problem = rust.lib.Failure | Other\n\nfn main(terminal: Terminal)\nfn loud(text: String) -> String | rust.lib.Failure\n  example loud(\"a\") == \"A!\"\n  example loud(\"\") == rust.lib.Empty\n";
    let code = "fn main(terminal: Terminal)
  lib = rust.lib.half(9)
  is_rust = [\"a\", \"\"].map(x => rust.lib.shout(x))
  problem = loud(\"\")
  terminal.write(to_string(lib) + \" \" + to_string(is_rust) + \" \" + to_string(problem is rust.lib.Empty))

fn loud(text: String) -> String | rust.lib.Failure
  return rust.lib.shout(text)
";
    let app = repo("wolna", &[("app/src/main.sowa", spec), ("app/impl/main.impl.sowa", code)]).join("app");
    let test = sowa(&app, &["test"], b"");
    assert_eq!(test.code, Some(0), "{}{}", test.text(), test.stderr);
    let fast = sowa(&app, &["run"], b"");
    assert_eq!(fast.text(), "4 [\"A!\", Empty] true", "{}", fast.stderr);
    same("sowa run", &fast, &sowa(&app, &["run", "--release"], b""));
    let main = "fn main(terminal: Terminal)\n  terminal.write(lib.a.text(rust.lib.half(9)))\n";
    let dir = [("app/src/lib/a.sowa", "fn text(n: Int) -> String\n"), ("app/impl/lib/a.impl.sowa", "fn text(n: Int) -> String\n  return to_string(n)\n"), ("app/impl/main.impl.sowa", main)];
    let fast = sowa(&repo("katalog", &dir).join("app"), &["run"], b"");
    assert_eq!(fast.text(), "4", "{}", fast.stderr);
}

#[test]
fn przedrostek_rust_jest_konieczny() {
    let body = |line: &str| format!("fn main(terminal: Terminal)\n  {}\n", line);
    for (name, line, want) in [
        ("bez-rust", "terminal.write(to_string(lib.half(9)))", "impl/main.impl.sowa:2: nieznana nazwa lib; to biblioteka w Ruście, więc napisz rust.lib"),
        ("bez-rust-typ", "terminal.write(to_string(rust.lib.shout(\"\") is lib.Empty))", "impl/main.impl.sowa:2: nieznany typ lib.Empty; jest rust.lib.Empty"),
        ("nie-ma-takiej", "terminal.write(to_string(rust.nope.half(9)))", "impl/main.impl.sowa:2: nieznana nazwa rust; przedrostek rust. mają tylko biblioteki w Ruście z [libraries]"),
        ("nie-ma-funkcji", "terminal.write(rust.lib.nope(9))", "impl/main.impl.sowa:2: biblioteka rust.lib nie ma funkcji nope (ma: both, half,"),
        ("bez-wywolania", "terminal.write(to_string(rust.lib.half))", "impl/main.impl.sowa:2: rust.lib.half to funkcja z biblioteki"),
        ("zmienna-rust", "rust = 1", "impl/main.impl.sowa:2: rust jest zajęte, bo rust. stoi przed bibliotekami w Ruście; zmień nazwę"),
    ] {
        fails(name, "app", "check", &[("app/impl/main.impl.sowa", &body(line))], &[want]);
    }
    let own = [("sowa/sowa.toml", "[project]\nname = \"rust\"\n"), ("sowa/src/rust.sowa", "fn one() -> Int\n"), ("sowa/impl/rust.impl.sowa", "fn one() -> Int\n  return 1\n")];
    let toml = format!("{}rust = {{ path = \"../sowa\" }}\n", APP_TOML);
    let want = "sowa.toml:6: [libraries] rust: w kodzie rust. stoi przed bibliotekami w Ruście; nazwij tę bibliotekę inaczej: rust_lib = { path = \"../sowa\", name = \"rust\" }";
    fails("biblioteka-rust", "app", "check", &[&own[..], &[("app/sowa.toml", &toml)]].concat(), &[want]);
    // Podana rada działa.
    let toml = format!("{}rust_lib = {{ path = \"../sowa\", name = \"rust\" }}\n", APP_TOML);
    let main = body("terminal.write(to_string(rust.lib.half(rust_lib.one() + 8)))");
    let app = repo("rust-lib", &[&own[..], &[("app/sowa.toml", &toml), ("app/impl/main.impl.sowa", &main)]].concat()).join("app");
    let out = sowa(&app, &["run"], b"");
    assert_eq!(out.text(), "4", "{}", out.stderr);
    fails("katalog-rust", "app", "check", &[("app/src/rust/a.sowa", "type Local = Int\n")], &["src/rust/a.sowa: katalog src/rust musi nazywać się inaczej, bo w kodzie rust. stoi przed bibliotekami w Ruście"]);
}

// Bez biblioteki w Ruście `rust` to zwykła nazwa: zmienna, katalog i biblioteka w Sowie.
#[test]
fn rust_to_zwykla_nazwa_gdzie_indziej() {
    let own = |name: &str, main: &str, more: &[(&str, &str)], toml: &str| {
        let app = repo(name, &[&[("app/sowa.toml", toml), ("app/impl/main.impl.sowa", main)], more].concat()).join("app");
        let out = sowa(&app, &["run"], b"");
        assert_eq!(out.text(), "2", "{}: {}", name, out.stderr);
    };
    let toml = "[project]\nname = \"app\"\n";
    let spec = "type Metal\n  rust: Int\n\nfn main(terminal: Terminal)\n";
    own("zmienna", "fn main(terminal: Terminal)\n  rust = Metal(rust: 2)\n  terminal.write(to_string(rust.rust))\n", &[("app/src/main.sowa", spec)], toml);
    let main = "fn main(terminal: Terminal)\n  terminal.write(to_string(rust.a.one() + 1))\n";
    let one = "fn one() -> Int\n  return 1\n";
    own("katalog-bez", main, &[("app/src/rust/a.sowa", "fn one() -> Int\n"), ("app/impl/rust/a.impl.sowa", one)], toml);
    let lib = [("sowa/sowa.toml", "[project]\nname = \"rust\"\n"), ("sowa/src/rust.sowa", "fn one() -> Int\n"), ("sowa/impl/rust.impl.sowa", one)];
    own("biblioteka-bez", &main.replace("rust.a.", "rust."), &lib, &format!("{}\n[libraries]\nrust = {{ path = \"../sowa\" }}\n", toml));
}

#[test]
fn review_pokazuje_zmiane_kodu_w_ruscie() {
    let dir = repo("review", &[]);
    let git = |args: &[&str]| {
        let ok = std::process::Command::new("git").arg("-C").arg(&dir).args(["-c", "user.name=t", "-c", "user.email=t"]).args(args).output().unwrap().status.success();
        assert!(ok, "git {:?}", args);
    };
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "a"]);
    let lib = dir.join("lib");
    std::fs::write(lib.join("rust/src/lib.rs"), CODE.replace("n / 2", "n >> 1")).unwrap();
    let out = sowa(&lib, &["review", "--base", "HEAD"], b"");
    assert!(out.text().contains("zmieniony kod w Ruście, którego kompilator nie sprawdza: rust/src/lib.rs"), "{}{}", out.text(), out.stderr);
    let app = dir.join("app");
    std::fs::write(app.join("sowa.toml"), APP_TOML.replace("\"../lib\"", "\"../lib/\"")).unwrap();
    let out = sowa(&app, &["review", "--base", "HEAD"], b"");
    assert!(out.text().contains("../lib/, kod w Ruście: może czytać pliki i łączyć się z siecią"), "{}{}", out.text(), out.stderr);
    assert!(!app.join(".sowa/rust").exists() && !lib.join(".sowa/rust").exists());
}
