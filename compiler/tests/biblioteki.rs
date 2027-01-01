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
        ("lib/impl/lib.impl.sowa", LIB_IMPL),
        ("app/sowa.toml", APP_TOML),
        ("app/docs/README.md", "# app\n"),
        ("app/src/main.sowa", APP_SRC),
        ("app/impl/main.impl.sowa", APP_IMPL),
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
    let app = repo("warunek", &[("app/src/main.sowa", src), ("app/impl/main.impl.sowa", &body)]).join("app");
    let fast = sowa(&app, &["run"], b"");
    assert_ne!(fast.code, Some(0));
    assert!(fast.stderr.contains("lib.double: parametr n"), "{}", fast.stderr);
    same("sowa run", &fast, &sowa(&app, &["run", "--release"], b""));
}

#[test]
fn zle_wywolania() {
    let body = |expr: &str| APP_IMPL.replace("lib.double(n)", expr);
    for (name, expr, want) in [
        ("wewnetrzna", "lib.helper(n)", "impl/main.impl.sowa:5: helper jest wewnętrzna w bibliotece lib"),
        ("nieznana", "lib.triple(n)", "impl/main.impl.sowa:5: biblioteka lib nie ma funkcji triple (ma: double)"),
        ("bez-nazwy", "double(n)", "double"),
        ("bez-nawiasow", "lib.double", "lib.double to funkcja z biblioteki"),
        ("argumenty", "lib.double(n, n)", "za dużo argumentów dla lib.double"),
        ("typ", "lib.double<Int>(n)", "nie bierze typu"),
    ] {
        fails(name, "app", &[("app/impl/main.impl.sowa", &body(expr))], want);
    }
}

#[test]
fn nazwa_biblioteki_jest_zajeta() {
    let want = "lib to nazwa biblioteki";
    let var = APP_IMPL.replace("  return to_string", "  lib = n\n  return to_string").replace("lib.double(n)", "n");
    fails("zmienna", "app", &[("app/impl/main.impl.sowa", &var)], want);
    let (src, imp) = (APP_SRC.replace("f(n: Int)", "f(lib: Int)"), APP_IMPL.replace("f(n: Int)", "f(lib: Int)").replace("lib.double(n)", "3"));
    fails("parametr", "app", &[("app/src/main.sowa", &src), ("app/impl/main.impl.sowa", &imp)], want);
    let lambda = APP_IMPL.replace("to_string(lib.double(n))", "to_string(sum([n].map(lib => 2)))");
    fails("lambda", "app", &[("app/impl/main.impl.sowa", &lambda)], want);
}

// Funkcja aplikacji nie może zmienić działania biblioteki.
#[test]
fn aplikacja_nie_zaslania_wbudowanych() {
    let lib = LIB_IMPL.replace("return n\n", "return abs(n)\n");
    let app = format!("{}\nfn abs(n: Int) -> Int\n  return 0\n", APP_IMPL);
    let want = "abs zasłania funkcję wbudowaną, której używa biblioteka lib";
    fails("zaslania", "app", &[("lib/impl/lib.impl.sowa", &lib), ("app/impl/main.impl.sowa", &app)], want);
    // Taka sama nazwa jak w bibliotece nie przeszkadza.
    let app = format!("{}\nfn helper(n: Int) -> Int\n  return 0\n", APP_IMPL);
    let out = sowa(&repo("ta-sama", &[("app/impl/main.impl.sowa", &app)]).join("app"), &["test"], b"");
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
        ("bez-konfliktu", "inna = { path = \"../lib\", name = \"lib\" }", "a lib jest wolne; napisz lib = { path = \"../lib\" }"),
        ("zbedne-name", "lib = { path = \"../lib\", name = \"lib\" }", "name jest tu zbędne"),
        ("dwa-razy", "lib = { path = \"../lib\" }\nlib = { path = \"../lib2\" }", "jeśli to inna biblioteka, napisz lib_lib = { path = \"../lib2\", name = \"lib\" }"),
        ("program", "app = { path = \"../app\" }", "../app nie jest biblioteką: ma funkcję main"),
    ] {
        fails(name, "app", &[("app/sowa.toml", &toml(entry))], want);
    }
    let resources = format!("{}\n[resources]\nclock = {{ type = \"Clock\" }}\n", LIB_TOML);
    fails("zasoby", "app", &[("lib/sowa.toml", &resources)], "a biblioteka nie ma zasobów");
    let bad = LIB_IMPL.replace("helper(n) * 2", "nieznana(n)");
    fails("blad-w-bibliotece", "app", &[("lib/impl/lib.impl.sowa", &bad)], "../lib/impl/lib.impl.sowa:2:");
    let cap = ("fn double(n: Int, db: Db) -> Int\n", "fn double(n: Int, db: Db) -> Int\n  return n\n");
    for sub in ["lib", "app"] {
        let changed = [("lib/src/lib.sowa", cap.0), ("lib/impl/lib.impl.sowa", cap.1)];
        fails(&format!("uprawnienie-{}", sub), sub, &changed, "biblioteka może brać tylko Http, Tcp, Clock, a db ma typ Db");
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

const TYPES_SRC: &str = r#"type Even = Int(α % 2 == 0)
type Color = Red | Green | Mix(a: Int, b: Even)
type Failure = Empty | TooLong(max: Int)

type Item
  name: String
  n: Even
  color: Color

fn parse(s: String) -> Item | Failure
  example parse("") == Empty
  example parse("ab") == Item(name: "ab", n: 4, color: Red)

fn show(c: Color) -> String
  example show(Mix(a: 1, b: 2)) == "Mix(a: 1, b: 2) [{\"$v\":\"Mix\",\"a\":1,\"b\":2}]"
"#;
const TYPES_IMPL: &str = r#"type Hidden = Yes | No

fn parse(s: String) -> Item | Failure
  if state(s) is No
    return Empty
  if len(s) > 5
    return TooLong(max: 5)
  return Item(name: s, n: len(s) * 2, color: Red)

fn state(s: String) -> Hidden
  if s == ""
    return No
  return Yes

fn show(c: Color) -> String
  return to_string(c) + " " + to_json([c])
"#;
const TYPES_APP_SRC: &str = r#"type Order
  id: Int
  item: lib.Item
  colors: List<lib.Color>

type Problem = lib.Failure | BadId

fn order(id: Int, s: String) -> Order | Problem
  example order(0, "a") == BadId
  example order(1, "") == lib.Empty
  example order(1, "a") == Order(id: 1, item: lib.Item(name: "a", n: 2, color: lib.Red), colors: [lib.Green])

fn back(o: Order) -> Bool
  property back(o)

fn name(c: lib.Color) -> String
  example name(lib.Red) == "czerwony"

fn main(terminal: Terminal)
"#;
const TYPES_APP_IMPL: &str = r#"fn order(id: Int, s: String) -> Order | Problem
  if id < 1
    return BadId
  item = try lib.parse(s)
  return Order(id: id, item: item, colors: [lib.Green])

fn back(o: Order) -> Bool
  match to_json(o) as Order or return false
    Order x => return x == o

fn name(c: lib.Color) -> String
  match c
    lib.Red => return "czerwony"
    lib.Green => return "zielony"
    lib.Mix m => return lib.show(m)

fn text(r: Order | Problem) -> String
  match r
    BadId => return "id"
    lib.Empty => return "pusty"
    lib.TooLong t => return "najwyżej " + to_string(t.max)
    Order o => return name(o.item.color) + " " + to_json(o) + " " + to_string(o)

fn main(terminal: Terminal)
  for s in ["", "ab", "abcdefgh"]
    terminal.write(text(order(1, s)) + "\n")
"#;

// Pliki z typami w bibliotece; w pliku `path` tekst `from` jest zamieniony na `to`.
fn typed(path: &str, from: &str, to: &str) -> Vec<(&'static str, String)> {
    let all = [
        ("lib/src/lib.sowa", TYPES_SRC),
        ("lib/impl/lib.impl.sowa", TYPES_IMPL),
        ("app/src/main.sowa", TYPES_APP_SRC),
        ("app/impl/main.impl.sowa", TYPES_APP_IMPL),
    ];
    assert!(all.iter().any(|(p, s)| *p == path && s.contains(from)), "{}: nie ma {:?}", path, from);
    all.iter().map(|(p, s)| (*p, if *p == path { s.replace(from, to) } else { s.to_string() })).collect()
}

fn refs<'a>(v: &'a [(&'static str, String)]) -> Vec<(&'a str, &'a str)> {
    v.iter().map(|(p, s)| (*p, s.as_str())).collect()
}

#[test]
fn typy_z_biblioteki() {
    let dir = repo("typy", &refs(&typed("app/src/main.sowa", "BadId", "BadId")));
    for sub in ["lib", "app"] {
        for args in [&["check"][..], &["test"], &["test", "--release"]] {
            let out = sowa(&dir.join(sub), args, b"");
            assert_eq!(out.code, Some(0), "{:?} {}: {}{}", args, sub, out.text(), out.stderr);
        }
    }
    let app = dir.join("app");
    let fast = sowa(&app, &["run"], b"");
    // to_string i JSON są bez nazwy biblioteki.
    let want = concat!(
        "pusty\n",
        r#"czerwony {"id":1,"item":{"name":"ab","n":4,"color":"Red"},"colors":["Green"]} "#,
        "Order(id: 1, item: Item(name: \"ab\", n: 4, color: Red), colors: [Green])\n",
        "najwyżej 5\n"
    );
    assert_eq!(fast.text(), want, "{}", fast.stderr);
    same("sowa run", &fast, &sowa(&app, &["run", "--release"], b""));
}

#[test]
fn warunek_typu_z_biblioteki_obowiazuje_w_aplikacji() {
    let app = repo("typy-warunek", &refs(&typed("app/src/main.sowa", "n: 2,", "n: 3,"))).join("app");
    for args in [&["test"][..], &["test", "--release"]] {
        let out = sowa(&app, args, b"");
        assert_eq!(out.code, Some(1), "{:?}", args);
        let all = out.text() + &out.stderr;
        assert!(all.contains("lib.Item.n: 3 nie jest lib.Even"), "{:?}: {}", args, all);
    }
}

#[test]
fn zle_typy() {
    let (src, imp) = ("app/src/main.sowa", "app/impl/main.impl.sowa");
    for (name, path, from, to, want) in [
        ("t-wewnetrzny", src, "item: lib.Item", "item: lib.Hidden", "src/main.sowa:3: Hidden jest wewnętrzny w bibliotece lib"),
        ("t-wariant-wewnetrzny", imp, "BadId =>", "lib.Yes =>", "Yes jest wewnętrzny w bibliotece lib"),
        ("t-nieznany", src, "item: lib.Item", "item: lib.Itme", "biblioteka lib nie ma typu Itme (ma: Color, Even, Failure, Item)"),
        ("t-inna-biblioteka", src, "item: lib.Item", "item: bil.Item", "nieznany typ bil.Item"),
        ("t-funkcja", src, "item: lib.Item", "item: lib.parse", "lib.parse to funkcja, a nie typ"),
        ("t-jeden-wariant", src, "lib.Failure |", "lib.Empty |", "do własnego typu wpisz cały typ lib.Failure"),
        ("t-match", imp, "    lib.Green => return \"zielony\"\n", "", "match nie obsługuje: lib.Green"),
        ("t-bez-nazwy", imp, "lib.Red =>", "Red =>", "nieznany wariant albo typ Red"),
        ("t-json", src, "type Problem", "type Mine = Red | Blue\n\ntype Both\n  c: Mine | lib.Color\n\ntype Problem", "mają w JSON-ie tę samą nazwę"),
    ] {
        fails(name, "app", &refs(&typed(path, from, to)), want);
    }
    let public = typed("lib/src/lib.sowa", "color: Color", "color: Hidden");
    let var = typed("lib/impl/lib.impl.sowa", "  if len(s) > 5", "  Yes = 3\n  if len(s) > 2 + Yes");
    for sub in ["lib", "app"] {
        let want = "Hidden jest wewnętrzny, a używa go publiczna specyfikacja biblioteki; przenieś go do src/lib.sowa";
        fails(&format!("t-publiczny-{}", sub), sub, &refs(&public), want);
        fails(&format!("t-zmienna-{}", sub), sub, &refs(&var), "Yes to nazwa wariantu; zmień nazwę zmiennej");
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
    let dir = repo("review", &[("app/sowa.toml", &toml), ("app/impl/main.impl.sowa", &imp)]);
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "a"]);
    let app = dir.join("app");
    std::fs::write(app.join("sowa.toml"), APP_TOML).unwrap();
    std::fs::write(app.join("impl/main.impl.sowa"), APP_IMPL).unwrap();
    let out = sowa(&app, &["review", "--base", "HEAD"], b"");
    assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
    let line = out.text().lines().find(|l| l.contains("nowa biblioteka ../lib")).unwrap_or_default().to_string();
    assert!(line.contains("[1] uprawnienie"), "{}", out.text());
    // Inna nazwa w aplikacji stoi obok własnej nazwy biblioteki.
    std::fs::create_dir_all(app.join("src/lib")).unwrap();
    std::fs::write(app.join("src/lib/a.sowa"), "type Local = Int\n").unwrap();
    std::fs::write(app.join("sowa.toml"), APP_TOML.replace("lib = { path = \"../lib\" }", "lib_lib = { path = \"../lib\", name = \"lib\" }")).unwrap();
    std::fs::write(app.join("impl/main.impl.sowa"), APP_IMPL.replace("lib.double", "lib_lib.double")).unwrap();
    let out = sowa(&app, &["review", "--base", "HEAD"], b"");
    assert!(out.text().contains("nowa biblioteka ../lib (lib jako lib_lib)"), "{}{}", out.text(), out.stderr);
    std::fs::remove_dir_all(app.join("src/lib")).unwrap();
    std::fs::write(app.join("sowa.toml"), APP_TOML).unwrap();
    std::fs::write(app.join("impl/main.impl.sowa"), APP_IMPL).unwrap();
    // Baza z biblioteką bierze ją z tego samego commita, choć w katalogu roboczym jej już nie ma.
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "b"]);
    std::fs::write(app.join("sowa.toml"), &toml).unwrap();
    std::fs::write(app.join("impl/main.impl.sowa"), &imp).unwrap();
    std::fs::remove_dir_all(dir.join("lib")).unwrap();
    let out = sowa(&app, &["review", "--base", "HEAD"], b"");
    assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
    assert!(out.text().contains("usunięta biblioteka"), "{}", out.text());
}

// Biblioteka bierze uprawnienie w parametrze. Zasoby ma tylko w testach, a w aplikacji dostaje jej zasób.
const CAP_TOML: &str = "[project]\nname = \"lib\"\n\n[resources.test]\nclock = { type = \"Clock\", now = \"2026-09-27T10:00:00\" }\nnet = { type = \"Tcp\", fake = \"net_fake\" }\n";
const CAP_SRC: &str = "fn year(clock: Clock) -> Int\n  example year(clock) == 2026\n\nfn hello(net: Tcp) -> String\n  example hello(net) == \"hej!\"\n";
const CAP_IMPL: &str = "fn year(clock: Clock) -> Int\n  return clock.today().year\n\nfn hello(net: Tcp) -> String\n  opened = net.open() as Bool or return \"brak\"\n  return to_text(net.ask(to_bytes(\"hej\")) as Bytes or return \"brak\") as String or \"?\"\n";
const CAP_FAKE: (&str, &str) = ("fn net_fake(sent: Bytes) -> Bytes\n", "fn net_fake(sent: Bytes) -> Bytes\n  return sent + to_bytes(\"!\")\n");
const CAP_APP: &str = "[project]\nname = \"app\"\n\n[libraries]\nlib = { path = \"../lib\" }\n\n[resources]\nnet = { type = \"Tcp\", url = \"x://127.0.0.1:9\", only = [\"lib\"] }\n\n[resources.test]\nclock = { type = \"Clock\", now = \"2030-01-01T10:00:00\" }\n";

#[test]
fn biblioteka_z_uprawnieniem() {
    let all = [
        ("lib/sowa.toml", CAP_TOML),
        ("lib/CODEOWNERS", "impl/fakes.impl.sowa @sowa-test\n"),
        ("lib/.gitattributes", "impl/fakes.impl.sowa -linguist-generated\n"),
        ("lib/src/lib.sowa", CAP_SRC),
        ("lib/impl/lib.impl.sowa", CAP_IMPL),
        ("lib/src/fakes.sowa", CAP_FAKE.0),
        ("lib/impl/fakes.impl.sowa", CAP_FAKE.1),
        ("app/sowa.toml", CAP_APP),
        ("app/src/main.sowa", "fn main(terminal: Terminal, clock: Clock, net: Tcp)\n\nfn f(clock: Clock) -> Int\n  example f(clock) == 2031\n"),
        ("app/impl/main.impl.sowa", "fn main(terminal: Terminal, clock: Clock, net: Tcp)\n  terminal.write(lib.hello(net) + \" \" + to_string(f(clock) > 2025))\n\nfn f(clock: Clock) -> Int\n  return lib.year(clock) + 1\n"),
    ];
    let dir = repo("uprawnienia", &all);
    for sub in ["lib", "app"] {
        for args in [&["check"][..], &["test"], &["test", "--release"]] {
            let out = sowa(&dir.join(sub), args, b"");
            assert_eq!(out.code, Some(0), "{sub} {args:?}: {}{}", out.text(), out.stderr);
        }
    }
    let app = dir.join("app");
    let fast = sowa(&app, &["run"], b"");
    assert_eq!(fast.text(), "brak true", "{}", fast.stderr);
    same("sowa run", &fast, &sowa(&app, &["run", "--release"], b""));
    // Ten zasób wolno wołać tylko bibliotece.
    let own = "fn main(terminal: Terminal, clock: Clock, net: Tcp)\n  net.close()\n\nfn f(clock: Clock) -> Int\n  return lib.year(clock) + 1\n";
    let mut changed = all.to_vec();
    changed.last_mut().unwrap().1 = own;
    fails("only", "app", &changed, "only");
    // O właściciela atrapy pyta sowa check w bibliotece, a nie w aplikacji, która jej używa.
    let bare: Vec<_> = all.iter().filter(|(path, _)| !matches!(*path, "lib/CODEOWNERS" | "lib/.gitattributes")).copied().collect();
    fails("bez-wlasciciela", "lib", &bare, "ciało atrapy net_fake musi mieć właściciela w CODEOWNERS");
    let out = sowa(&repo("bez-wlasciciela", &bare).join("app"), &["check"], b"");
    assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
}

// ---------- biblioteki z gita ----------

const URL: &str = "https://przyklad.invalid/lib";

// Repozytorium lib z wersją 1.0.0 pod adresem URL i aplikacja, która jeszcze nie ma biblioteki.
fn remote(name: &str, changed: &[(&str, &str)]) -> PathBuf {
    let toml = APP_TOML.replace("\n[libraries]\nlib = { path = \"../lib\" }\n", "");
    let mut all = vec![("app/sowa.toml", &toml[..])];
    all.extend(changed);
    let dir = repo(&format!("git-{}", name), &all);
    for d in ["lib", "app"] {
        git(&dir.join(d), &["init", "-q"]);
        commit(&dir.join(d));
    }
    git(&dir.join("lib"), &["tag", "v1.0.0"]);
    dir
}

fn commit(dir: &Path) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", "a"]);
}

// sowa ARGS w aplikacji; git zamiast z URL pobiera z katalogu lib obok niej.
fn online(dir: &Path, args: &[&str]) -> Out {
    let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_sowa"));
    c.args(args).arg(dir.join("app")).env("GIT_ALLOW_PROTOCOL", "file").env("GIT_CONFIG_COUNT", "1");
    c.env("GIT_CONFIG_KEY_0", format!("url.file://{}.insteadOf", dir.join("lib").display())).env("GIT_CONFIG_VALUE_0", URL);
    run(c, b"")
}

fn good(dir: &Path, args: &[&str]) -> String {
    let out = online(dir, args);
    assert_eq!(out.code, Some(0), "{:?}: {}{}", args, out.text(), out.stderr);
    out.text()
}

fn bad(dir: &Path, args: &[&str], want: &str) {
    let out = online(dir, args);
    assert!(out.code != Some(0) && out.stderr.contains(want), "{:?}: brak {:?} w:\n{}{}", args, want, out.text(), out.stderr);
}

fn toml(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("app/sowa.toml")).unwrap()
}

// Nowa wersja biblioteki: inna treść i tag.
fn release(dir: &Path, version: &str, src: &str) {
    let lib = dir.join("lib");
    std::fs::write(lib.join("src/lib.sowa"), src).unwrap();
    commit(&lib);
    git(&lib, &["tag", version]);
}

#[test]
fn add_pobiera_biblioteke_i_zapisuje_hash() {
    // Pliki od kropki nie są częścią biblioteki.
    let dir = remote("add", &[("lib/.github/x.yml", "x\n"), ("lib/docs/opis.md", "# opis\n")]);
    let said = good(&dir, &["add", URL]);
    assert!(said.contains("lib 1.0.0 z https://przyklad.invalid/lib") && said.contains("libs/lib/src/lib.sowa"), "{}", said);
    let line = toml(&dir).lines().find(|l| l.starts_with("lib = ")).unwrap().to_string();
    assert!(line.starts_with("lib = { git = \"https://przyklad.invalid/lib\", version = \"1.0.0\", hash = \"sha384-"), "{}", line);
    let libs = dir.join("app/libs/lib");
    assert!(libs.join("docs/opis.md").is_file() && !libs.join(".github").exists());
    // Dalej sieć nie jest potrzebna.
    let app = dir.join("app");
    for args in [&["check"][..], &["test"]] {
        let out = sowa(&app, args, b"");
        assert_eq!(out.code, Some(0), "{:?}: {}{}", args, out.text(), out.stderr);
    }
    assert_eq!(sowa(&app, &["run"], b"").text(), "8");
    // Ten sam hash da się policzyć bez Sowy.
    let sum = "find . -type f | sed 's|^\\./||' | LC_ALL=C sort | xargs shasum -a 384 | shasum -a 384";
    let out = std::process::Command::new("sh").args(["-c", sum]).current_dir(&libs).output().unwrap();
    let out = String::from_utf8_lossy(&out.stdout).into_owned();
    let hash = out.split(' ').next().unwrap();
    assert!(hash.len() == 96 && line.contains(&format!("\"sha384-{}\"", hash)), "{}\n{}", out, line);
    // Drugi raz nic się nie zmienia.
    let before = toml(&dir);
    good(&dir, &["add", URL, "1.0.0"]);
    assert_eq!(toml(&dir), before);
}

#[test]
fn add_zmienia_wersje() {
    let dir = remote("wersje", &[]);
    release(&dir, "v1.9.0", &LIB_SRC.replace("  example", "  desc Dwa razy.\n  example"));
    release(&dir, "v1.10.0", &LIB_SRC.replace("α >= 0", "α >= 1").replace("fn double", "// nowe\nfn double"));
    good(&dir, &["add", URL, "1.9.0"]);
    commit(&dir.join("app"));
    // Bez podanej wersji najnowsza to 1.10.0, a nie 1.9.0. Zła nowa wersja niczego nie zmienia.
    let before = toml(&dir);
    bad(&dir, &["add", URL], "https://przyklad.invalid/lib 1.10.0 ma błędy:\n  impl/lib.impl.sowa:");
    assert_eq!(toml(&dir), before);
    good(&dir, &["check"]);
    std::fs::write(dir.join("lib/impl/lib.impl.sowa"), LIB_IMPL.replace("α >= 0", "α >= 1")).unwrap();
    release(&dir, "v1.11.0", &LIB_SRC.replace("α >= 0", "α >= 1"));
    let said = good(&dir, &["add", URL]);
    assert!(said.contains("lib 1.9.0 → 1.11.0") && said.contains("sowa review --base HEAD libs/lib"), "{}", said);
    assert_eq!(toml(&dir).matches("lib = ").count(), 1);
    let said = good(&dir, &["review", "--base", "HEAD"]);
    assert!(said.contains("zmieniona biblioteka: https://przyklad.invalid/lib 1.9.0  →  https://przyklad.invalid/lib 1.11.0"), "{}", said);
}

#[test]
fn add_odmawia() {
    let dir = remote("odmawia", &[("lib/a.md", "a\n")]);
    let before = toml(&dir);
    bad(&dir, &["add", "http://przyklad.invalid/lib"], "adres biblioteki musi zaczynać się od https://");
    bad(&dir, &["add", "git@przyklad.invalid:lib"], "adres biblioteki musi zaczynać się od https://");
    bad(&dir, &["add", "https://token@przyklad.invalid/lib"], "adres z hasłem albo tokenem");
    bad(&dir, &["add", URL, "2.0.0"], "nie da się pobrać wersji 2.0.0 (tag v2.0.0)");
    // Dowiązanie mogłoby wskazywać plik spoza biblioteki.
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("/etc/hosts", dir.join("lib/hosts")).unwrap();
        commit(&dir.join("lib"));
        git(&dir.join("lib"), &["tag", "v1.0.1"]);
        bad(&dir, &["add", URL], "hosts to dowiązanie albo inne repozytorium");
    }
    assert!(toml(&dir) == before && !dir.join("app/libs").exists());
    // Zmiany zrobione ręcznie w libs/ nie znikają.
    good(&dir, &["add", URL, "1.0.0"]);
    std::fs::write(dir.join("app/libs/lib/a.md"), "moje\n").unwrap();
    bad(&dir, &["add", URL, "1.0.0"], "libs/lib już istnieje i ma inne pliki niż wersja z sowa.toml");
    assert_eq!(std::fs::read_to_string(dir.join("app/libs/lib/a.md")).unwrap(), "moje\n");
}

#[test]
fn add_przy_zajetej_nazwie() {
    let dir = remote("zajeta", &[("app/src/lib/a.sowa", "type Local = Int\n"), ("app/impl/main.impl.sowa", &APP_IMPL.replace("lib.double", "lib_lib.double"))]);
    good(&dir, &["add", URL]);
    assert!(toml(&dir).contains("lib_lib = { git = ") && toml(&dir).contains(", name = \"lib\" }"), "{}", toml(&dir));
    good(&dir, &["check"]);
}

#[test]
fn podmiana_biblioteki_jest_widoczna() {
    let dir = remote("podmiana", &[]);
    good(&dir, &["add", URL]);
    commit(&dir.join("app"));
    let ci = ["check", "--ci", "--approved-at", "HEAD"];
    good(&dir, &ci);
    let (file, was) = (dir.join("app/libs/lib/impl/lib.impl.sowa"), toml(&dir));

    // Zmieniony, dodany i usunięty plik.
    std::fs::write(&file, LIB_IMPL.replace("* 2", "* 3")).unwrap();
    bad(&dir, &["check"], "pliki w libs/lib nie zgadzają się z hashem wersji 1.0.0");
    std::fs::write(&file, LIB_IMPL).unwrap();
    good(&dir, &["check"]);
    let extra = dir.join("app/libs/lib/impl/extra.impl.sowa");
    std::fs::write(&extra, "").unwrap();
    bad(&dir, &["check"], "pliki w libs/lib nie zgadzają się z hashem wersji 1.0.0");
    std::fs::remove_file(&extra).unwrap();

    // Ktoś zmienił pliki i policzył hash od nowa: zwykły check tego nie wie, a review i check --ci tak.
    git(&dir.join("lib"), &["tag", "ok"]);
    std::fs::write(dir.join("lib/impl/lib.impl.sowa"), LIB_IMPL.replace("return n\n", "return n + 0\n")).unwrap();
    commit(&dir.join("lib"));
    git(&dir.join("lib"), &["tag", "-f", "v1.0.0"]);
    good(&dir, &["add", URL, "1.0.0"]);
    assert_ne!(toml(&dir), was);
    git(&dir.join("lib"), &["tag", "-f", "v1.0.0", "ok"]);
    good(&dir, &["check"]);
    let said = good(&dir, &["review", "--base", "HEAD"]);
    assert!(said.contains("ale z inną treścią niż dotąd"), "{}", said);
    bad(&dir, &ci, "libs/lib to nie jest wersja 1.0.0 z https://przyklad.invalid/lib");

    // Autor przesunął tag: projekt ma nadal starą treść, a check --ci mówi, że pod adresem jest inna.
    git(&dir.join("app"), &["checkout", "-q", "."]);
    good(&dir, &ci);
    git(&dir.join("lib"), &["tag", "-f", "v1.0.0", "HEAD"]);
    good(&dir, &["check"]);
    bad(&dir, &ci, "przesunął tag v1.0.0");
}
