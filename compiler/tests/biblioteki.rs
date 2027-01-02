// Biblioteki z [libraries] w sowa.toml: wywołania, granica między biblioteką a aplikacją i sowa review.
mod wspolne;
use std::path::{Path, PathBuf};
use wspolne::*;

const LIB_TOML: &str = "[project]\nname = \"lib\"\nsrc = \"src\"\nimpl = \"impl\"\n";
const LIB_SRC: &str = "fn double(n: Int(value >= 0)) -> Int\n  example double(2) == 4\n";
const LIB_IMPL: &str = "fn double(n: Int(value >= 0)) -> Int\n  return helper(n) * 2\n\nfn helper(n: Int) -> Int\n  return n\n";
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

const TYPES_SRC: &str = r#"type Even = Int(value % 2 == 0)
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

// Commity są stare, bo przed wydanym niedawno sowa add ostrzega.
fn git(dir: &Path, args: &[&str]) {
    git_at(dir, args, 1_767_225_600);
}

// Commit albo tag powstaje w sekundzie `at` od 1970.
fn git_at(dir: &Path, args: &[&str], at: u64) {
    let id = ["-c", "user.name=test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"];
    let mut c = std::process::Command::new("git");
    let out = c.arg("-C").arg(dir).args(id).args(args).env("GIT_COMMITTER_DATE", format!("{} +0000", at)).output().unwrap();
    assert!(out.status.success(), "git {:?}: {}", args, String::from_utf8_lossy(&out.stderr));
}

// Sekunda sprzed tylu dni; ujemne dni to data z przyszłości.
fn days_ago(days: i64) -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    now.saturating_add_signed(-days * 86_400 - 60)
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
const CAP_FAKE: &str = "fn net_fake(sent: Bytes) -> Bytes\n  return sent + to_bytes(\"!\")\n";
const CAP_APP: &str = "[project]\nname = \"app\"\n\n[libraries]\nlib = { path = \"../lib\" }\n\n[resources]\nnet = { type = \"Tcp\", url = \"x://127.0.0.1:9\", only = [\"lib\"] }\n\n[resources.test]\nclock = { type = \"Clock\", now = \"2030-01-01T10:00:00\" }\n";

#[test]
fn biblioteka_z_uprawnieniem() {
    let all = [
        ("lib/sowa.toml", CAP_TOML),
        ("lib/src/lib.sowa", CAP_SRC),
        ("lib/impl/lib.impl.sowa", CAP_IMPL),
        ("lib/tests/fakes.test.sowa", CAP_FAKE),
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
    // Atrapa biblioteki też jest tylko do testów, więc aplikacja jej nie widzi.
    let mut borrowed = all.to_vec();
    borrowed.last_mut().unwrap().1 = "fn main(terminal: Terminal, clock: Clock, net: Tcp)\n  terminal.write(lib.hello(net) + to_string(len(lib.net_fake(to_bytes(\"a\")))))\n\nfn f(clock: Clock) -> Int\n  return lib.year(clock) + 1\n";
    fails("cudza-atrapa", "app", &borrowed, "net_fake");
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
    online_in(dir, "app", args)
}

fn online_in(dir: &Path, project: &str, args: &[&str]) -> Out {
    let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_sowa"));
    c.args(args).arg(dir.join(project)).env("GIT_ALLOW_PROTOCOL", "file").env("GIT_CONFIG_COUNT", "1");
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

// Miejsce na źródła biblioteki lib 1.0.0 w aplikacji.
const LIB: &str = ".sowa/libs/lib-1.0.0";

fn lines(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git").current_dir(dir).args(args).output().unwrap();
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

// Najnowszy commit biblioteki.
fn head(dir: &Path) -> String {
    lines(&dir.join("lib"), &["rev-parse", "HEAD"])
}

// Nowa wersja biblioteki: inna treść i tag.
fn release(dir: &Path, version: &str, src: &str) {
    let lib = dir.join("lib");
    std::fs::write(lib.join("src/lib.sowa"), src).unwrap();
    commit(&lib);
    git(&lib, &["tag", version]);
}

#[test]
fn add_pobiera_biblioteke_i_zapisuje_commit_i_hash() {
    // Pliki od kropki nie są częścią biblioteki.
    let dir = remote("add", &[("lib/.github/x.yml", "x\n"), ("lib/docs/opis.md", "# opis\n")]);
    let said = good(&dir, &["add", URL]);
    assert!(said.contains("lib 1.0.0 z https://przyklad.invalid/lib") && said.contains(".sowa/libs/lib-1.0.0/src/lib.sowa"), "{}", said);
    let line = toml(&dir).lines().find(|l| l.starts_with("lib = ")).unwrap().to_string();
    let want = format!("lib = {{ git = \"{}\", version = \"1.0.0\", commit = \"{}\", hash = \"sha384-", URL, head(&dir));
    assert!(line.starts_with(&want), "{}", line);
    let libs = dir.join("app").join(LIB);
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
    // W repozytorium aplikacji jest tylko wpis, także bez .gitignore.
    commit(&app);
    assert_eq!(lines(&app, &["ls-files", "*lib*", ".sowa"]), "");
}

#[test]
fn brakujaca_biblioteka_pobiera_sie_z_commita() {
    let dir = remote("brak", &[]);
    good(&dir, &["add", URL]);
    let app = dir.join("app");
    let forget = || drop(std::fs::remove_dir_all(app.join(".sowa")));
    // Tag przesunięty na inną treść niczego tu nie zmienia, bo liczy się commit.
    let was = head(&dir);
    release(&dir, "v1.0.1", &LIB_SRC.replace("  example", "  desc Dwa razy.\n  example"));
    git(&dir.join("lib"), &["tag", "-f", "v1.0.0"]);
    forget();
    let out = online(&dir, &["run"]);
    assert_eq!((out.text().as_str(), out.stderr.trim()), ("8", "pobieram lib 1.0.0 z https://przyklad.invalid/lib"));
    // Drugi raz wystarczą pliki z dysku, bez sieci.
    let out = sowa(&app, &["check"], b"");
    assert!(out.code == Some(0) && !out.stderr.contains("pobieram"), "{}{}", out.text(), out.stderr);

    // Commit z inną treścią niż hash i commit, którego nie ma, niczego nie zapisują.
    let text = toml(&dir);
    for (commit, want) in [(head(&dir), "ma inne pliki, niż mówi hash w sowa.toml"), ("1".repeat(40), "nie da się pobrać wersji 1.0.0 (commit 1111")] {
        forget();
        std::fs::write(app.join("sowa.toml"), text.replace(&was, &commit)).unwrap();
        bad(&dir, &["check"], want);
        assert!(!app.join(LIB).exists());
    }
}

// Aplikacje sprzed pola commit miały źródła w swoim repozytorium, w libs/.
#[test]
fn stary_wpis_bez_commita() {
    let dir = remote("stary", &[]);
    good(&dir, &["add", URL]);
    let (app, new) = (dir.join("app"), toml(&dir));
    let old = new.replace(&format!("commit = \"{}\", ", head(&dir)), "");
    std::fs::create_dir_all(app.join("libs")).unwrap();
    std::fs::rename(app.join(LIB), app.join("libs/lib")).unwrap();
    std::fs::write(app.join("sowa.toml"), &old).unwrap();
    commit(&app);
    bad(&dir, &["check"], "wpis nie ma pola commit; dopisze je sowa add https://przyklad.invalid/lib 1.0.0");
    let said = good(&dir, &["add", URL, "1.0.0"]);
    assert!(said.contains("źródła w libs/lib/ nie są już potrzebne: git rm -r libs/lib"), "{}", said);
    assert_eq!(toml(&dir), new);
    // review czyta starą bazę, a te same pliki pod nowym wpisem to zwykła zmiana.
    let said = good(&dir, &["review", "--base", "HEAD"]);
    assert!(said.contains("1.0.0, ta sama treść z commita ") && !said.contains("inną treścią"), "{}", said);
}

#[test]
fn add_zmienia_wersje() {
    let dir = remote("wersje", &[]);
    release(&dir, "v1.9.0", &LIB_SRC.replace("  example", "  desc Dwa razy.\n  example"));
    release(&dir, "v1.10.0", &LIB_SRC.replace("value >= 0", "value >= 1").replace("fn double", "// nowe\nfn double"));
    good(&dir, &["add", URL, "1.9.0"]);
    commit(&dir.join("app"));
    // Bez podanej wersji najnowsza to 1.10.0, a nie 1.9.0. Zła nowa wersja niczego nie zmienia.
    let before = toml(&dir);
    bad(&dir, &["add", URL], "https://przyklad.invalid/lib 1.10.0 ma błędy:\n  impl/lib.impl.sowa:");
    assert_eq!(toml(&dir), before);
    good(&dir, &["check"]);
    std::fs::write(dir.join("lib/impl/lib.impl.sowa"), LIB_IMPL.replace("value >= 0", "value >= 1")).unwrap();
    release(&dir, "v1.11.0", &LIB_SRC.replace("value >= 0", "value >= 1"));
    let said = good(&dir, &["add", URL]);
    assert!(said.contains("lib 1.9.0 → 1.11.0") && said.contains("sowa review --base HEAD .sowa/libs/lib-1.11.0"), "{}", said);
    assert_eq!(toml(&dir).matches("lib = ").count(), 1);
    let said = good(&dir, &["review", "--base", "HEAD"]);
    assert!(said.contains("zmieniona biblioteka: https://przyklad.invalid/lib 1.9.0  →  https://przyklad.invalid/lib 1.11.0"), "{}", said);
    // Zmiany w samej bibliotece: poprzednią wersję mówi wpis z REF. Nie ma jej na dysku, więc się pobiera.
    std::fs::remove_dir_all(dir.join("app/.sowa/libs/lib-1.9.0")).unwrap();
    let out = online_in(&dir, "app/.sowa/libs/lib-1.11.0", &["review", "--base", "HEAD"]);
    assert!(out.text().contains("double") && out.stderr.contains("pobieram lib 1.9.0"), "{}{}", out.text(), out.stderr);
    // Nowa wersja, której kod nie spełnia przykładu z poprzedniej.
    commit(&dir.join("app"));
    std::fs::write(dir.join("lib/impl/lib.impl.sowa"), LIB_IMPL.replace("value >= 0", "value >= 1").replace("* 2", "* 3")).unwrap();
    release(&dir, "v1.11.1", &LIB_SRC.replace("value >= 0", "value >= 1").replace("== 4", "== 6"));
    good(&dir, &["add", URL]);
    let out = online_in(&dir, "app/.sowa/libs/lib-1.11.1", &["review", "--base", "HEAD"]);
    assert!(out.text().contains("example double(2) == 4\n") && out.text().contains("nowa wersja go nie spełnia\n"), "{}{}", out.text(), out.stderr);
}

#[test]
fn add_ostrzega_przed_nowa_wersja() {
    let dir = remote("niedawno", &[]);
    let lib = dir.join("lib");
    assert!(!good(&dir, &["add", URL]).contains("uwaga"));
    let next = |version: &str, commit: i64, tag: Option<i64>| {
        std::fs::write(lib.join("src/lib.sowa"), LIB_SRC.replace("  example", &format!("  desc Wersja {}.\n  example", version))).unwrap();
        git(&lib, &["add", "-A"]);
        git_at(&lib, &["commit", "-q", "-m", "a\n\ncommitter x <x> 1 +0000"], days_ago(commit));
        match tag {
            Some(days) => git_at(&lib, &["tag", "-a", "-m", "b", version], days_ago(days)),
            None => git(&lib, &["tag", version]),
        }
    };
    let end = "; złośliwą wersję wykrywa się zwykle w ciągu tygodnia, więc jeśli możesz, poczekaj\n";
    // Dni od commita i od tagu z opisem. Liczy się późniejsza data.
    for (version, commit, tag, want) in [
        ("1.0.1", 2, None, Some("2 dni temu")),
        ("1.0.2", 0, None, Some("mniej niż dzień temu")),
        ("1.0.3", 6, None, Some("6 dni temu")),
        ("1.0.4", 7, None, None),
        ("1.0.5", 30, Some(1), Some("1 dzień temu")),
        ("1.0.6", 3, Some(30), Some("3 dni temu")),
        ("1.0.7", -30, None, Some("mniej niż dzień temu")),
    ] {
        next(&format!("v{}", version), commit, tag);
        let said = good(&dir, &["add", URL]);
        let all: Vec<&str> = said.split_inclusive('\n').filter(|l| l.contains("uwaga")).collect();
        let want: Vec<String> = want.iter().map(|w| format!("uwaga: wydane niedawno: lib {} ({}){}", version, w, end)).collect();
        assert_eq!(all, want, "{}", said);
    }
    // Ta sama wersja drugi raz niczego nie zmienia, więc nie ma przed czym ostrzegać.
    assert!(!good(&dir, &["add", URL]).contains("uwaga"));
    next("v1.0.8", 2, None);
    let said = good(&dir, &["add", "--lang", "en", URL]);
    let want = "warning: released recently: lib 1.0.8 (2 days ago); a malicious version is usually found within a week, so wait if you can\n";
    assert!(said.contains(want), "{}", said);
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
    assert!(toml(&dir) == before && !dir.join("app/.sowa/libs").exists());
    // Zmiany zrobione ręcznie w źródłach nie znikają.
    good(&dir, &["add", URL, "1.0.0"]);
    std::fs::write(dir.join("app").join(LIB).join("a.md"), "moje\n").unwrap();
    bad(&dir, &["add", URL, "1.0.0"], ".sowa/libs/lib-1.0.0 już istnieje i ma inne pliki niż wersja z sowa.toml");
    assert_eq!(std::fs::read_to_string(dir.join("app").join(LIB).join("a.md")).unwrap(), "moje\n");
}

// Repozytorium lib, w którym po wersji 1.0.0 na gałęzi main jest jeszcze niewydany commit.
fn with_main(name: &str) -> PathBuf {
    let dir = remote(name, &[]);
    git(&dir.join("lib"), &["branch", "-M", "main"]);
    push(&dir, "Niewydane");
    dir
}

// Nowy commit w bibliotece, bez tagu.
fn push(dir: &Path, desc: &str) {
    std::fs::write(dir.join("lib/src/lib.sowa"), LIB_SRC.replace("  example", &format!("  desc {}.\n  example", desc))).unwrap();
    commit(&dir.join("lib"));
}

const MAIN: [&str; 4] = ["add", URL, "--branch", "main"];

#[test]
fn branch_gives_newer_code_without_changing_the_entry() {
    let dir = with_main("branch");
    let (app, first) = (dir.join("app"), head(&dir));
    let said = good(&dir, &MAIN);
    assert!(said.contains(&format!("lib main z {}\ncommit: {}, źródła: .sowa/libs/lib-main/", URL, &first[..7])), "{}", said);
    assert!(said.contains(&format!("tylko na czas pracy: nowszy kod pobierze to samo polecenie, a sowa build wymaga wydanej wersji: sowa add {}", URL)), "{}", said);
    let entry = toml(&dir);
    assert!(entry.contains(&format!("\nlib = {{ git = \"{}\", branch = \"main\" }}\n", URL)), "{}", entry);

    // Dalej bez sieci, z ostrzeżeniem. Nowy commit w bibliotece niczego tu nie zmienia, dopóki ktoś go nie pobierze.
    push(&dir, "Nowsze");
    let second = head(&dir);
    let from = |commit: &str| format!("uwaga: sowa.toml:11: [libraries] lib: kod z gałęzi main (commit {}), tylko na czas pracy; sowa build wymaga wydanej wersji\n", &commit[..7]);
    for args in [&["check"][..], &["test"], &["run"]] {
        let out = sowa(&app, args, b"");
        assert!(out.code == Some(0) && format!("{}{}", out.text(), out.stderr).contains(&from(&first)), "{:?}: {}{}", args, out.text(), out.stderr);
    }
    let said = good(&dir, &MAIN);
    assert!(said.contains(&format!("commit: {} → {}", &first[..7], &second[..7])), "{}", said);
    assert!(good(&dir, &MAIN).contains(&format!("commit: {}, ten sam co dotąd", &second[..7])));
    assert_eq!(toml(&dir), entry);
    let out = sowa(&app, &["check"], b"");
    assert!(format!("{}{}", out.text(), out.stderr).contains(&from(&second)), "{}{}", out.text(), out.stderr);

    // Świeży klon dostaje najnowszy commit gałęzi.
    push(&dir, "Najnowsze");
    std::fs::remove_dir_all(app.join(".sowa")).unwrap();
    let out = online(&dir, &["check"]);
    assert!(out.code == Some(0) && out.stderr.contains(&format!("pobieram lib main z {}", URL)), "{}{}", out.text(), out.stderr);
    assert!(format!("{}{}", out.text(), out.stderr).contains(&from(&head(&dir))), "{}{}", out.text(), out.stderr);
}

#[test]
fn branch_is_only_for_development() {
    let dir = with_main("branch-dev");
    good(&dir, &MAIN);
    let said = good(&dir, &["review", "--base", "HEAD"]);
    assert!(said.contains(&format!("nowa biblioteka {} z gałęzi main (niewydany kod)", URL)), "{}", said);
    commit(&dir.join("app"));
    let want = format!("błąd: sowa.toml:11: [libraries] lib: gałąź main jest tylko na czas pracy, bo jej kod może się w każdej chwili zmienić; wpisz wydaną wersję: sowa add {}\n", URL);
    let ci = ["check", "--ci", "--approved-at", "HEAD"];
    bad(&dir, &["build"], &want);
    // Gdzie indziej --native odmawia, zanim ktoś zajrzy do sowa.toml.
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        bad(&dir, &["build", "--native"], &want);
    }
    bad(&dir, &ci, &want);
    assert!(!dir.join("app/.sowa/app").exists());
    // Bez --branch wraca najnowsze wydanie.
    let said = good(&dir, &["add", URL]);
    assert!(said.contains("lib main → 1.0.0 z ") && !toml(&dir).contains("branch"), "{}{}", said, toml(&dir));
    commit(&dir.join("app"));
    good(&dir, &ci);
}

#[test]
fn branch_with_changed_files_or_a_wrong_name() {
    let dir = with_main("branch-bad");
    let before = toml(&dir);
    let add = |name| ["add", URL, "--branch", name];
    for name in ["1.0.0", "a b", "żółw", ""] {
        bad(&dir, &add(name), &format!("zła nazwa gałęzi \"{}\"; może mieć tylko litery a-z, cyfry i _ . / -, a nie może być numerem wersji", name));
    }
    bad(&dir, &add("inna"), &format!("nie da się pobrać gałęzi inna z {}:", URL));
    for args in [&["add", URL, "--brunch", "main"][..], &["add", URL, "1.0.0", "--branch", "main"]] {
        let out = online(&dir, args);
        assert!(out.code == Some(2) && out.stderr.contains("użycie: sowa add ADRES [WERSJA | --branch NAZWA] [KATALOG]"), "{:?}: {}{}", args, out.text(), out.stderr);
    }
    assert!(toml(&dir) == before && !dir.join("app/.sowa/libs").exists());
    git(&dir.join("lib"), &["branch", "fix/x-1"]);
    good(&dir, &add("fix/x-1"));
    assert!(dir.join("app/.sowa/libs/lib-fix~x-1/src/lib.sowa").is_file());
    good(&dir, &["check"]);

    // Zmiany zrobione ręcznie nie znikają, także przy pobieraniu nowszego kodu.
    good(&dir, &MAIN);
    let file = dir.join("app/.sowa/libs/lib-main/impl/lib.impl.sowa");
    std::fs::write(&file, LIB_IMPL.replace("* 2", "+ n")).unwrap();
    push(&dir, "Nowsze");
    for args in [&["check"][..], &MAIN] {
        bad(&dir, args, "ktoś zmienił pliki w .sowa/libs/lib-main; usuń ten katalog, a sowa pobierze je od nowa");
    }
    assert!(std::fs::read_to_string(&file).unwrap().contains("+ n"));
    std::fs::write(&file, LIB_IMPL).unwrap();
    good(&dir, &["check"]);

    // Inny zapis tego samego adresu nie przeszkadza, a pod innym adresem jest inny kod.
    let entry = toml(&dir);
    let at = |url: &str| std::fs::write(dir.join("app/sowa.toml"), entry.replace(URL, url)).unwrap();
    at(&format!("{}.git", URL));
    good(&dir, &["check"]);
    at("https://przyklad.invalid/fork");
    bad(&dir, &["check"], "w .sowa/libs/lib-main jest kod z innego adresu; uruchom sowa add https://przyklad.invalid/fork --branch main");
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
    let (file, was) = (dir.join("app").join(LIB).join("impl/lib.impl.sowa"), toml(&dir));

    // Zmieniony, dodany i usunięty plik.
    std::fs::write(&file, LIB_IMPL.replace("* 2", "* 3")).unwrap();
    bad(&dir, &["check"], "pliki w .sowa/libs/lib-1.0.0 nie zgadzają się z hashem wersji 1.0.0; usuń ten katalog");
    std::fs::write(&file, LIB_IMPL).unwrap();
    good(&dir, &["check"]);
    let extra = dir.join("app").join(LIB).join("impl/extra.impl.sowa");
    std::fs::write(&extra, "").unwrap();
    bad(&dir, &["check"], "pliki w .sowa/libs/lib-1.0.0 nie zgadzają się z hashem wersji 1.0.0; usuń ten katalog");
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
    bad(&dir, &ci, "lib to nie jest wersja 1.0.0 z https://przyklad.invalid/lib");

    // Autor przesunął tag: projekt ma nadal starą treść, a check --ci mówi, że pod adresem jest inna.
    git(&dir.join("app"), &["checkout", "-q", "."]);
    std::fs::remove_dir_all(dir.join("app").join(LIB)).unwrap();
    good(&dir, &ci);
    git(&dir.join("lib"), &["tag", "-f", "v1.0.0", "HEAD"]);
    good(&dir, &["check"]);
    bad(&dir, &ci, "albo przesunął tag");
}

// ---------- numer wersji ----------

const API_SRC: &str = r#"type Even = Int(value % 2 == 0)
type Small = Int(value <= 10)
type Failure = Empty | TooLong(max: Int)

type Item
  name: String
  n: Even

fn parse(s: String) -> Item | Failure
  example parse("") == Empty

fn size(n: Int(value >= 0), m: Int) -> Int(value >= 0)
  example size(2, 1) == 2

fn limit(n: Small) -> Int
"#;
const API_IMPL: &str = r#"fn parse(s: String) -> Item | Failure
  if s == ""
    return Empty
  return Item(name: s, n: 2)

fn size(n: Int(value >= 0), m: Int) -> Int(value >= 0)
  return n

fn limit(n: Small) -> Int
  return n
"#;

// Raport z `sowa review --base HEAD` w bibliotece wydanej jako 1.0.1, po zamianie tekstów w src/ i impl/.
fn next(name: &str, changes: &[(&str, &str)]) -> String {
    let dir = repo(&format!("wersja-{}", name), &[("lib/src/lib.sowa", API_SRC), ("lib/impl/lib.impl.sowa", API_IMPL)]);
    let lib = dir.join("lib");
    git(&lib, &["init", "-q"]);
    commit(&lib);
    for tag in ["v1.0.0", "v1.0.1", "v0.9.0", "v2", "nightly"] {
        git(&lib, &["tag", tag]);
    }
    for file in ["src/lib.sowa", "impl/lib.impl.sowa"] {
        let mut text = std::fs::read_to_string(lib.join(file)).unwrap();
        for (a, b) in changes {
            text = text.replace(a, b);
        }
        std::fs::write(lib.join(file), text).unwrap();
    }
    let text = review_lib(&lib);
    std::fs::remove_dir_all(dir).unwrap();
    text
}

fn review_lib(lib: &Path) -> String {
    let out = sowa(lib, &["review", "--base", "HEAD"], b"");
    assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
    out.text()
}

// Numer z raportu i zmiana, przez którą taki wyszedł.
#[track_caller]
fn expect(name: &str, changes: &[(&str, &str)], want: &[&str]) {
    let text = next(name, changes);
    for w in want {
        assert!(text.contains(w), "{}: brak {:?} w:\n{}", name, w, text);
    }
}

#[test]
fn wersja_gdy_aplikacje_moga_przestac_dzialac() {
    let major = "Wersja: 2.0.0 (ostatnia to 1.0.1), bo może zepsuć aplikacje: ";
    let all: &[(&str, &[(&str, &str)], &str, &str)] = &[
        ("usunieta", &[("fn limit(n: Small) -> Int\n", ""), ("  return n\n\n  return n\n", "  return n\n")], "psuje aplikacje  limit", "limit"),
        ("parametr", &[("m: Int)", "m: Int, k: Int)"), ("size(2, 1)", "size(2, 1, 0)")], "nowy parametr k: Int", "size"),
        ("nazwa-parametru", &[("m: Int)", "k: Int)")], "usunięty parametr m", "size"),
        ("kolejnosc", &[("n: Int(value >= 0), m: Int", "m: Int, n: Int(value >= 0)"), ("size(2, 1)", "size(1, 2)")], "kolejność parametrów: n, m  →  m, n", "size"),
        ("ostrzejszy-parametr", &[("n: Int(value >= 0)", "n: Int(value >= 1)")], "parametr n: value >= 0  →  value >= 1", "size"),
        ("luzniejszy-wynik", &[("-> Int(value >= 0)", "-> Int")], "osłabienie", "size"),
        ("ostrzejszy-typ-parametru", &[("value <= 10", "value <= 9")], "psuje aplikacje  Small", "Small"),
        ("luzniejszy-typ-wyniku", &[("type Even = Int(value % 2 == 0)", "type Even = Int")], "osłabienie", "Even"),
        ("wariant", &[("type Failure = Empty", "type Failure = Empty | Bad")], "nowy wariant Bad", "Failure"),
        ("pole", &[("  n: Even\n", "  n: Even\n  m: Int\n"), ("n: 2)", "n: 2, m: 1)")], "nowe pole m: Int", "Item"),
        ("przyklad", &[("size(2, 1) == 2", "size(3, 1) == 3")], "usunięty test", "size"),
        ("bez-bledow", &[("-> Item | Failure", "-> Item"), ("  example parse(\"\") == Empty\n", ""), ("    return Empty\n", "    return Item(name: s, n: 4)\n")], "psuje aplikacje  parse", "parse"),
    ];
    std::thread::scope(|s| {
        for (name, changes, line, sym) in all {
            s.spawn(move || expect(name, changes, &[line, &format!("{}{}\n", major, sym)]));
        }
    });
}

#[test]
fn wersja_gdy_aplikacje_dzialaja_dalej() {
    let minor = "Wersja: 1.0.2 (ostatnia to 1.0.1), bo daje aplikacjom więcej: ";
    let patch = "Wersja: 1.0.2 (ostatnia to 1.0.1), bo nie zmienia tego, co biblioteka obiecuje aplikacjom\n";
    let all: &[(&str, &[(&str, &str)], &str, &str)] = &[
        ("nowa", &[("== Empty\n", "== Empty\n\nfn twice(n: Int) -> Int\n"), ("n: 2)\n", "n: 2)\n\nfn twice(n: Int) -> Int\n  return n * 2\n")], "nowa funkcja", "twice"),
        ("szerszy-parametr", &[("n: Int(value >= 0), m", "n: Int(value >= -5), m"), ("  return n\n\nfn limit", "  return 2\n\nfn limit")], "rozszerzenie", "size"),
        ("szerszy-typ-parametru", &[("value <= 10", "value <= 11")], "osłabienie", "Small"),
        ("ostrzejszy-wynik", &[("-> Int(value >= 0)", "-> Int(value >= 1)"), ("  return n\n\nfn limit", "  return 2\n\nfn limit")], "ostrzejszy warunek", "size"),
    ];
    std::thread::scope(|s| {
        for (name, changes, line, sym) in all {
            s.spawn(move || expect(name, changes, &[line, &format!("{}{}\n", minor, sym)]));
        }
        s.spawn(|| expect("opis", &[("fn limit(n: Small) -> Int\n", "fn limit(n: Small) -> Int\n  desc Do dziesięciu.\n")], &[patch]));
        s.spawn(|| expect("kod", &[("  return n\n\nfn limit", "  return n + 0\n\nfn limit")], &["Kod (impl/)", patch]));
    });
}

// Przykład ze starej wersji, którego nowy kod nie spełnia, psuje aplikacje także wtedy, gdy go już nie ma albo
// stoi gdzie indziej.
#[test]
fn stary_przyklad_nie_przechodzi() {
    const SIZE: &str = "size(2, 1) == 2";
    let wrong = ("  return n\n\nfn limit", "  return n + 1\n\nfn limit");
    let major = "Wersja: 2.0.0 (ostatnia to 1.0.1), bo może zepsuć aplikacje: size\n";
    let patch = "Wersja: 1.0.2 (ostatnia to 1.0.1), bo nie zmienia tego, co biblioteka obiecuje aplikacjom\n";
    std::thread::scope(|s| {
        // Przykład został, a kod daje co innego.
        s.spawn(|| {
            let line = format!("psuje aplikacje  size  src/lib.sowa:13   już nie przechodzi: example {}\n", SIZE);
            let text = next("stary-zostal", &[wrong]);
            assert!(text.contains(&line) && text.contains(major), "{}", text);
            let why = text.lines().skip_while(|l| !l.contains("już nie")).skip(1).take(2).map(str::trim_start).collect::<Vec<_>>();
            assert_eq!(why, ["lewa strona:  3", "prawa strona: 2"], "{}", text);
        });
        // Zmieniony razem z kodem: powód stoi przy usuniętym.
        s.spawn(|| {
            let text = next("stary-zmieniony", &[wrong, (SIZE, "size(2, 1) == 3")]);
            let note = text.lines().skip_while(|l| !l.contains(&format!("example {}", SIZE))).skip(1).take(3).map(str::trim_start).collect::<Vec<_>>();
            assert_eq!(note, ["nowa wersja go nie spełnia", "lewa strona:  3", "prawa strona: 2"], "{}", text);
            assert!(!text.contains("już nie przechodzi") && text.contains(major), "{}", text);
        });
        // Zamieniony na inny, ale nadal spełniony.
        s.spawn(|| {
            let text = next("stary-spelniony", &[(SIZE, "size(3, 1) == 3")]);
            assert!(text.contains("usunięty test") && !text.contains("nie spełnia") && !text.contains("nie przechodzi"), "{}", text);
        });
        // Nie pasuje do nowych parametrów: to mówi już nowy parametr.
        s.spawn(|| {
            let text = next("stary-nie-pasuje", &[wrong, ("m: Int)", "m: Int, k: Int)"), (SIZE, "size(2, 1, 0) == 3")]);
            assert!(text.contains("nowy parametr k: Int") && !text.contains("nie spełnia") && !text.contains("nie przechodzi"), "{}", text);
        });
        // Przykład funkcji, której aplikacja nie widzi, nie jest obietnicą.
        s.spawn(|| {
            let dir = repo("wersja-stary-wewnetrzny", &[("lib/src/other.sowa", "fn inner(n: Int) -> Int\n  example inner(1) == 1\n"), ("lib/impl/other.impl.sowa", "fn inner(n: Int) -> Int\n  return n\n")]);
            let lib = released(&dir);
            std::fs::write(lib.join("impl/other.impl.sowa"), "fn inner(n: Int) -> Int\n  return n + 1\n").unwrap();
            let text = review_lib(&lib);
            assert!(text.contains(patch) && !text.contains("nie przechodzi"), "{}", text);
        });
        // Przeniesiony do tests/, po angielsku.
        s.spawn(|| {
            let dir = repo("wersja-stary-przeniesiony", &[]);
            let lib = released(&dir);
            std::fs::create_dir(lib.join("tests")).unwrap();
            std::fs::write(lib.join("src/lib.sowa"), LIB_SRC.replace("  example double(2) == 4\n", "")).unwrap();
            std::fs::write(lib.join("tests/lib.test.sowa"), LIB_SRC).unwrap();
            assert!(!review_lib(&lib).contains("przechodzi:"));
            std::fs::write(lib.join("impl/lib.impl.sowa"), LIB_IMPL.replace("* 2", "* 3")).unwrap();
            let text = sowa(&lib, &["review", "--base", "HEAD", "--lang", "en"], b"").text();
            for want in ["breaks apps      double  tests/lib.test.sowa:2   no longer passes: example double(2) == 4\n", "left side:  6\n", "because it can break apps: double\n"] {
                assert!(text.contains(want), "{:?} w:\n{}", want, text);
            }
            std::fs::write(lib.join("tests/lib.test.sowa"), LIB_SRC.replace("== 4", "== 6")).unwrap();
            let text = sowa(&lib, &["review", "--base", "HEAD", "--lang", "en"], b"").text();
            assert!(text.contains("the new version does not satisfy it\n"), "{}", text);
        });
        // Nowy kod nie kończy się na starym przykładzie.
        s.spawn(|| {
            let text = next("stary-petla", &[("  return n\n\nfn limit", "  var i = n\n  while i > 0\n    i = i + n - n\n  return n\n\nfn limit")]);
            assert!(text.contains(&format!("już nie przechodzi: example {}\n", SIZE)) && text.contains("nie kończy się w 5 s\n"), "{}", text);
        });
    });
}

// Biblioteka z `dir` wydana jako 1.0.1.
fn released(dir: &Path) -> PathBuf {
    let lib = dir.join("lib");
    git(&lib, &["init", "-q"]);
    commit(&lib);
    git(&lib, &["tag", "v1.0.1"]);
    lib
}

// Biblioteka zapisuje w bazie aplikacji wartości własnego typu, którego aplikacja nie widzi.
#[test]
fn wersja_gdy_stare_dane_w_bazie_nie_pasuja() {
    let src = "fn add(name: String, db: Db)\n\nfn names(db: DbRead) -> List<String>\n";
    let code = "type Entry\n  name: String\n\nfn add(name: String, db: Db)\n  db.save(\"entries\", key: name, value: Entry(name: name))\n\n\
                fn names(db: DbRead) -> List<String>\n  return map(db.all<Entry>(\"entries\"), e => e.name)\n";
    let dir = repo("wersja-dane", &[]);
    let lib = dir.join("lib");
    git(&lib, &["init", "-q"]);
    std::fs::write(lib.join("src/lib.sowa"), src).unwrap();
    std::fs::write(lib.join("impl/lib.impl.sowa"), code).unwrap();
    commit(&lib);
    git(&lib, &["tag", "v1.0.1"]);
    for (field, value, want) in [
        ("size: Int", "size: 1", ["stare wartości nie pasują: nowe pole size", "Wersja: 2.0.0 (ostatnia to 1.0.1), bo może zepsuć aplikacje: entries\n"]),
        ("tags: List<String>", "tags: []", ["Kod (impl/)", "Wersja: 1.0.2 (ostatnia to 1.0.1), bo nie zmienia"]),
    ] {
        let new = code.replace("  name: String\n\n", &format!("  name: String\n  {}\n\n", field)).replace("Entry(name: name)", &format!("Entry(name: name, {})", value));
        std::fs::write(lib.join("impl/lib.impl.sowa"), new).unwrap();
        let text = review_lib(&lib);
        assert!(want.iter().all(|w| text.contains(w)), "{:?} w:\n{}", want, text);
        assert_eq!(text.contains("dane w bazie"), field == "size: Int", "{}", text);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn wersja_liczy_sie_od_ostatniego_wydania() {
    let dir = repo("wersja-tag", &[]);
    let lib = dir.join("lib");
    git(&lib, &["init", "-q"]);
    commit(&lib);
    std::fs::write(lib.join("src/lib.sowa"), LIB_SRC.replace("  example", "  desc Dwa razy.\n  example")).unwrap();
    // Bez wydania nie ma od czego liczyć.
    assert!(!review_lib(&lib).contains("Wersja"));
    git(&lib, &["tag", "v1.9.0"]);
    git(&lib, &["tag", "v1.10.0"]);
    assert!(review_lib(&lib).contains("Wersja: 1.10.1 (ostatnia to 1.10.0)"));
    // Zmiana, która psuje aplikacje, jest już w HEAD, ale nikt jej nie wydał.
    std::fs::write(lib.join("src/lib.sowa"), LIB_SRC.replace("value >= 0", "value >= 1")).unwrap();
    std::fs::write(lib.join("impl/lib.impl.sowa"), LIB_IMPL.replace("value >= 0", "value >= 1")).unwrap();
    commit(&lib);
    std::fs::write(lib.join("impl/lib.impl.sowa"), LIB_IMPL.replace("value >= 0", "value >= 1").replace("* 2", "+ n")).unwrap();
    let text = review_lib(&lib);
    assert!(!text.contains("psuje aplikacje  ") && text.contains("Wersja: 2.0.0 (ostatnia to 1.10.0), bo może zepsuć aplikacje: double\n"), "{}", text);
    // Tag z innej gałęzi nie jest ostatnim wydaniem, ale numer jest zajęty.
    git(&lib, &["stash", "-q"]);
    git(&lib, &["checkout", "-q", "-b", "inna"]);
    git(&lib, &["commit", "-q", "--allow-empty", "-m", "b"]);
    git(&lib, &["tag", "v2.0.0"]);
    git(&lib, &["checkout", "-q", "-"]);
    git(&lib, &["stash", "pop", "-q"]);
    let text = review_lib(&lib);
    assert!(text.contains("Wersja: 2.0.0 (ostatnia to 1.10.0)") && text.contains("uwaga: tag v2.0.0 już jest, ale poza tą gałęzią"), "{}", text);
    let text = sowa(&lib, &["review", "--base", "v1.10.0", "--lang", "en"], b"").text();
    for want in ["[1] breaks apps      double", "Version: 2.0.0 (the last one is 1.10.0), because it can break apps: double\n  note: tag v2.0.0 already exists, but not on this branch\n  a person decides on this release: AI does not release a breaking change on its own\n"] {
        assert!(text.contains(want), "{:?} w:\n{}", want, text);
    }
    // Po wydaniu, bez zmian względem niego, raport jest pusty.
    git(&lib, &["checkout", "-q", "."]);
    assert_eq!(review_lib(&lib), "");
}

#[test]
fn wersja_probna_nie_przechodzi_sama_na_1_0_0() {
    let dir = repo("wersja-0", &[]);
    let lib = dir.join("lib");
    git(&lib, &["init", "-q"]);
    commit(&lib);
    git(&lib, &["tag", "v0.1.1"]);
    let with = |src: &str, code: &str| {
        std::fs::write(lib.join("src/lib.sowa"), src).unwrap();
        std::fs::write(lib.join("impl/lib.impl.sowa"), code).unwrap();
        review_lib(&lib)
    };
    let twice = "\n\nfn twice(n: Int) -> Int\n";
    for (text, want) in [
        (with(&LIB_SRC.replace("value >= 0", "value >= 1"), &LIB_IMPL.replace("value >= 0", "value >= 1")), "0.1.2 (ostatnia to 0.1.1), bo może zepsuć aplikacje: double\n  o tym wydaniu decyduje człowiek: AI samo nie wydaje zmiany, która może zepsuć aplikacje\n"),
        (with(&format!("{}{}", LIB_SRC.trim_end(), twice), &format!("{}{}  return n * 2\n", LIB_IMPL.trim_end(), twice)), "0.1.2 (ostatnia to 0.1.1), bo daje aplikacjom więcej: twice\n"),
        (with(LIB_SRC, &LIB_IMPL.replace("* 2", "+ n")), "0.1.2 (ostatnia to 0.1.1), bo nie zmienia"),
    ] {
        assert!(text.contains(&format!("Wersja: {}", want)), "{:?} w:\n{}", want, text);
        assert_eq!(text.contains("decyduje człowiek"), want.contains("zepsuć"), "{}", text);
    }
}

// Po dziewiątce rośnie środkowa liczba, a pierwsza nigdy sama.
#[test]
fn wersja_po_dziewiatce() {
    let dir = repo("wersja-9", &[]);
    let lib = dir.join("lib");
    git(&lib, &["init", "-q"]);
    commit(&lib);
    let with = |src: &str, code: &str| {
        std::fs::write(lib.join("src/lib.sowa"), src).unwrap();
        std::fs::write(lib.join("impl/lib.impl.sowa"), code).unwrap();
        review_lib(&lib)
    };
    let breaks = (LIB_SRC.replace("value >= 0", "value >= 1"), LIB_IMPL.replace("value >= 0", "value >= 1"));
    for (last, fix, breaking) in [("0.0.1", "0.0.2", "0.0.2"), ("0.0.9", "0.1.0", "0.1.0"), ("0.9.9", "0.10.0", "0.10.0"), ("0.10.12", "0.11.0", "0.11.0"), ("1.9.9", "1.10.0", "2.0.0")] {
        git(&lib, &["tag", &format!("v{}", last)]);
        for (text, next) in [(with(LIB_SRC, &LIB_IMPL.replace("* 2", "+ n")), fix), (with(&breaks.0, &breaks.1), breaking)] {
            assert!(text.contains(&format!("Wersja: {} (ostatnia to {}), bo ", next, last)), "{}", text);
        }
    }
}

#[test]
fn wersja_tylko_w_repozytorium_biblioteki() {
    // Tagi repozytorium, w którym biblioteka jest jednym z katalogów, nie są jej wersjami.
    let dir = repo("wersja-katalog", &[]);
    git(&dir, &["init", "-q"]);
    commit(&dir);
    git(&dir, &["tag", "v1.0.0"]);
    std::fs::write(dir.join("lib/src/lib.sowa"), LIB_SRC.replace("value >= 0", "value >= 1")).unwrap();
    std::fs::write(dir.join("lib/impl/lib.impl.sowa"), LIB_IMPL.replace("value >= 0", "value >= 1")).unwrap();
    let text = review_lib(&dir.join("lib"));
    assert!(text.contains("[1] psuje aplikacje  double") && !text.contains("Wersja"), "{}", text);
    // Ta sama zmiana w aplikacji jest zwykła, bo wszystkie wywołania sprawdza sowa check.
    let app = dir.join("app");
    std::fs::write(app.join("src/main.sowa"), APP_SRC.replace("f(n: Int)", "f(n: Int(value >= 0))")).unwrap();
    std::fs::write(app.join("impl/main.impl.sowa"), APP_IMPL.replace("f(n: Int)", "f(n: Int(value >= 0))")).unwrap();
    let out = sowa(&app, &["review", "--base", "HEAD"], b"").text();
    assert!(out.contains("zwykłe") && !out.contains("psuje aplikacje"), "{}", out);
}

#[test]
fn wersja_po_zmianie_nazwy_i_miejsca() {
    let dir = repo("wersja-nazwa", &[("lib/src/other.sowa", "fn inner(n: Int) -> Int\n"), ("lib/impl/other.impl.sowa", "fn inner(n: Int) -> Int\n  return n\n")]);
    let lib = dir.join("lib");
    git(&lib, &["init", "-q"]);
    commit(&lib);
    git(&lib, &["tag", "v1.0.0"]);
    // inner przechodzi do publicznego pliku, a double z niego wychodzi.
    std::fs::write(lib.join("src/lib.sowa"), "fn inner(n: Int) -> Int\n").unwrap();
    std::fs::write(lib.join("src/other.sowa"), LIB_SRC).unwrap();
    std::fs::write(lib.join("impl/lib.impl.sowa"), "fn inner(n: Int) -> Int\n  return n\n").unwrap();
    std::fs::write(lib.join("impl/other.impl.sowa"), LIB_IMPL).unwrap();
    let text = review_lib(&lib);
    for want in ["już nie w src/lib.sowa, więc aplikacja tego nie widzi", "teraz w src/lib.sowa, więc widzi to aplikacja", "Wersja: 2.0.0 (ostatnia to 1.0.0), bo może zepsuć aplikacje: double\n"] {
        assert!(text.contains(want), "{:?} w:\n{}", want, text);
    }
    git(&lib, &["checkout", "-q", "."]);
    for d in ["src/lib.sowa", "impl/lib.impl.sowa"] {
        std::fs::rename(lib.join(d), lib.join(d.replace("lib.", "twice."))).unwrap();
    }
    std::fs::write(lib.join("sowa.toml"), LIB_TOML.replace("\"lib\"", "\"twice\"")).unwrap();
    let text = review_lib(&lib);
    assert!(text.contains("nazwa biblioteki: lib  →  twice") && text.contains("Wersja: 2.0.0 (ostatnia to 1.0.0), bo może zepsuć aplikacje: twice\n"), "{}", text);
}
