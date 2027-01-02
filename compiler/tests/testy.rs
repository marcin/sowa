// Katalog tests/: testy funkcji z src/, bloki `test` i run_main, czyli cały program w teście.
mod wspolne;
use std::path::{Path, PathBuf};
use std::process::Command;
use wspolne::*;

const TOML: &str = r#"[project]
name = "kasa"

[resources]
terminal = { type = "Terminal" }
files    = { type = "Files", dir = "." }
db       = { type = "Db", url = "sqlite:kasa.db" }

[resources.test]
terminal = { type = "Terminal", args = ["domyślny"], input = "domyślne\n" }
files    = { type = "Files", dir = "memory" }
db       = { type = "Db", url = "memory" }
"#;
const MAIN_SRC: &str = r#"fn total(items: List<Int>) -> Int
  example total([1, 2]) == 3

fn main(terminal: Terminal, files: Files, db: Db)
"#;
const MAIN_IMPL: &str = r#"fn total(items: List<Int>) -> Int
  return sum(items) + zero()

fn zero() -> Int
  return 0

fn main(terminal: Terminal, files: Files, db: Db)
  args = terminal.args()
  if len(args) == 0
    terminal.write_error("użycie: kasa PLIK\n")
    terminal.exit(2)
  terminal.write("plik: " + (files.read(at(args, 0)) as String or "brak") + "\n")
  for line in terminal.lines()
    db.save("sales", key: line, value: parse_int(line) as Int or 0)
  all = db.all<Int>("sales")
  terminal.write("razem: " + to_string(total(all)) + "\n")
"#;
const TESTS: &str = r#"fn total(items: List<Int>) -> Int
  example total([]) == 0
  example
    a = total([5])
    a == 5
  property total(items) == total(items)

// Zasoby są wspólne dla kroków jednego testu.
test Drugie uruchomienie widzi dane z pierwszego
  files.write("a.txt", "raz") is FileSaved
  a = run_main(args: ["a.txt"], input: "2\n3\n")
  a.output == "plik: raz\nrazem: 5\n"
  a.errors == ""
  a.code == 0
  b = run_main(args: ["b.txt"], input: "10")
  b.output == "plik: brak\nrazem: 15\n"

test Bez argumentów wypisuje, jak go użyć
  r = run_main()
  r.output == ""
  r.errors == "użycie: kasa PLIK\n"
  r.code == 2
"#;

fn repo(name: &str, changed: &[(&str, &str)]) -> PathBuf {
    let mut all = vec![("sowa.toml", TOML), ("src/main.sowa", MAIN_SRC), ("impl/main.impl.sowa", MAIN_IMPL), ("tests/main.test.sowa", TESTS)];
    all.retain(|(p, _)| !changed.iter().any(|(q, _)| p == q));
    all.extend(changed.iter().filter(|(_, t)| !t.is_empty()));
    files(&format!("testy-{}", name), &all)
}

fn fails(name: &str, changed: &[(&str, &str)], want: &str) {
    let out = sowa(&repo(name, changed), &["check"], b"");
    assert_eq!(out.code, Some(1), "{}: {}{}", name, out.text(), out.stderr);
    assert!(out.stderr.contains(want), "{}: brakuje „{}” w:\n{}", name, want, out.stderr);
}

#[test]
fn whole_program() {
    let dir = repo("caly", &[]);
    let out = sowa(&dir, &["check"], b"");
    assert_eq!((out.code, out.stderr.as_str()), (Some(0), ""), "{}", out.text());
    assert!(out.text().contains("(1 plik .sowa, 1 plik .impl.sowa, 1 plik .test.sowa, "), "{}", out.text());
    let fast = sowa(&dir, &["test"], b"");
    assert_eq!(fast.code, Some(0), "{}{}", fast.text(), fast.stderr);
    assert!(fast.text().contains("przykłady: 3, property: 1 (po 100 przypadków), warunki wyniku: 0 (po 10 przypadków), bloki sowa w docs/: 0, testy: 2"), "{}", fast.text());
    same("testy", &fast, &sowa(&dir, &["test", "--release"], b""));
}

#[test]
fn failures() {
    let tests = "test Zły wynik\n  r = run_main(args: [\"a\"])\n  r.code == 0\n  r.output == \"x\"\n\ntest Program pada\n  r = run_main(args: [\"a\"], input: \"0\")\n  r.code == 0\n\ntest Po awarii następny test działa\n  run_main().code == 2\n\ntest Błąd po try kończy test\n  n = try parse_int(\"7\")\n  n == 7\n  try parse_int(\"x\")\n";
    let main = MAIN_IMPL.replace("  terminal.write(\"razem", "  if len(all) > 0\n    terminal.write(to_string(1 / total(all)))\n  terminal.write(\"razem");
    let dir = repo("bledy", &[("tests/main.test.sowa", tests), ("impl/main.impl.sowa", &main)]);
    let fast = sowa(&dir, &["test"], b"");
    assert_eq!(fast.code, Some(1), "{}{}", fast.text(), fast.stderr);
    let text = fast.text();
    assert!(text.contains("BŁĄD tests/main.test.sowa:1: test Zły wynik\n    r.output == \"x\"\n    lewa strona:  \"plik: brak\\nrazem: 0\\n\""), "{}", text);
    assert!(text.contains("BŁĄD tests/main.test.sowa:6: test Program pada\n"), "{}", text);
    assert!(text.contains("test Błąd po try kończy test\n    try: wynik to błąd NotANumber"), "{}", text);
    assert!(text.contains("testy: 1"), "{}", text);
    same("błędy", &fast, &sowa(&dir, &["test", "--release"], b""));
}

// Porównanie w środku bloku też jest sprawdzeniem. Każdy z tych testów kończy się porażką.
const NESTED: &str = r#"test Pętla for
  for x in [1, 2]
    total([x]) == 1

test Pętla while
  var i = 0
  while i < 2
    i = i + 1
    total([i]) < 2

test Warunek if
  if total([1]) == 1
    total([2]) == 3

test Gałąź else
  if total([1]) == 2
    1 == 1
  else
    total([3]) is NotANumber

test Gałąź match
  match parse_int("4")
    Int n =>
      total([n]) == 5
    NotANumber => 1 == 1

test Krótka gałąź match
  match parse_int("4")
    Int n => total([n]) == 6
    NotANumber => 1 == 1

test Blok po or
  n = parse_int("x") as Int or
    total([1]) == 7
    return
  n == 1

test Lambda
  all = [1, 2].map(x =>
    total([x]) == 1
    return x
  )
  len(all) == 2

test Pętla w pętli
  for x in [1, 2]
    for y in [1, 2]
      if x == y
        total([x, y]) == 2

test Wynik z bazy to nie krok
  for key in ["a", "b"]
    db.get<Int>("sales", key)
"#;

#[test]
fn nested_checks() {
    let dir = repo("zagniezdzone", &[("tests/main.test.sowa", NESTED)]);
    let fast = sowa(&dir, &["test"], b"");
    let text = fast.text();
    for (name, why) in [
        ("Pętla for", "total([x]) == 1\n    lewa strona:  2\n    prawa strona: 1\n"),
        ("Pętla while", "total([i]) < 2\n    wynik: false\n"),
        ("Warunek if", "total([2]) == 3\n    lewa strona:  2\n"),
        ("Gałąź else", "total([3]) is NotANumber\n    wartość: 3\n"),
        ("Gałąź match", "total([n]) == 5\n    lewa strona:  4\n"),
        ("Krótka gałąź match", "total([n]) == 6\n    lewa strona:  4\n"),
        ("Blok po or", "total([1]) == 7\n    lewa strona:  1\n"),
        ("Lambda", "total([x]) == 1\n    lewa strona:  2\n"),
        ("Pętla w pętli", "total([x, y]) == 2\n    lewa strona:  4\n"),
        ("Wynik z bazy to nie krok", "db.get<Int>(\"sales\", key)\n    wynik: NoRow\n"),
    ] {
        assert!(text.contains(&format!("test {name}\n    {why}")), "{name}:\n{text}");
    }
    assert!(text.contains("10 z 11 testów nie przechodzi"), "{text}");
    same("zagnieżdżone", &fast, &sowa(&dir, &["test", "--release"], b""));
}

// Prawdziwe porównania w blokach i wywołania, które nic nie zwracają. Tak samo w `example` na kilka linii.
#[test]
fn nested_steps() {
    let tests = r#"fn total(items: List<Int>) -> Int
  example
    for x in [1, 2]
      total([x]) == x

test Zapisy na górze
  db.save("sales", key: "a", value: 1)
  db.save("sales", key: "b", value: 2)
  db.delete("sales", key: "a")
  terminal.write("x")
  db.all<Int>("sales") == [2]

test Zapisy w pętli
  for x in [1, 2, 3]
    db.save("sales", key: to_string(x), value: x)
    if x > 1
      total([x]) > 1
  total(db.all<Int>("sales")) == 6

test Zapisy w transakcji
  db.transaction(tx => tx.save("sales", key: "a", value: 1))
  db.transaction(tx =>
    tx.save("sales", key: "b", value: 2)
  )
  total(db.all<Int>("sales")) == 3
"#;
    let dir = repo("kroki", &[("tests/main.test.sowa", tests)]);
    let fast = sowa(&dir, &["test"], b"");
    assert_eq!(fast.code, Some(0), "{}{}", fast.text(), fast.stderr);
    assert!(fast.text().contains("testy: 3"), "{}", fast.text());
    same("kroki", &fast, &sowa(&dir, &["test", "--release"], b""));
    let bad = tests.replace("total([x]) == x\n", "total([x]) == 1\n");
    let out = sowa(&repo("kroki-zle", &[("tests/main.test.sowa", &bad)]), &["test"], b"");
    assert!(out.text().contains("total([x]) == 1\n    lewa strona:  2\n"), "{}", out.text());
}

#[test]
fn errors() {
    let t = |s: &'static str| [("tests/main.test.sowa", s)];
    fails("warunek", &t("fn same(x: Int) -> Int\n  total([x]) == 5\n  return x\n\ntest Suma\n  same(1) == 1\n"), "tests/main.test.sowa:2: wynik tego warunku ginie");
    fails("pominiety", &t("fn number(s: String) -> Int\n  parse_int(s)\n  return 1\n\ntest Liczba\n  number(\"x\") == 1\n"), "tests/main.test.sowa:2: parse_int może się nie udać, a wynik ginie");
    fails("nieznana", &t("fn totl(items: List<Int>) -> Int\n  example totl([]) == 0\n"), "w src/ nie ma funkcji totl");
    fails("prywatna", &t("fn zero() -> Int\n  example zero() == 0\n"), "zero jest prywatna w impl/main.impl.sowa, więc jej testy należą właśnie tam");
    fails("sygnatura", &t("fn total(items: List<Int>) -> Money\n  example total([]) == 0\n"), "sygnatura różni się od specyfikacji (src/main.sowa:1)");
    fails("cialo", &t("fn total(items: List<Int>) -> Int\n  example total([]) == 0\n  return 0\n"), "ciało total należy do impl/main.impl.sowa");
    fails("opis", &t("fn total(items: List<Int>) -> Int\n  desc Suma.\n  example total([]) == 0\n"), "`desc` należy do src/main.sowa");
    fails("pusta", &t("fn total(items: List<Int>) -> Int\n"), "pod total nie ma żadnego testu");
    fails("typ", &t("type A = Int\n"), "typy stoją w specyfikacji");
    fails("bez-opisu", &t("test\n  1 == 1\n"), "po `test` stoi krótki opis");
    fails("bez-krokow", &t("test Nic\n"), "pod `test` brakuje wciętych kroków");
    fails("powtorka", &t("test A\n  1 == 1\n\ntest A\n  2 == 2\n"), "test o tym opisie stoi już w linii 1");
    fails("modul", &[("tests/main.test.sowa", ""), ("tests/inny.test.sowa", "fn total(items: List<Int>) -> Int\n  example total([]) == 0\n")], "total jest w src/main.sowa, więc jej testy należą do tests/main.test.sowa");
    fails("argument", &t("test A\n  run_main([\"a\"]).code == 0\n"), "run_main bierze najwyżej args i input, z nazwami");
    fails("typ-argumentu", &t("test A\n  run_main(input: 5).code == 0\n"), "run_main ma parametr input: String, a dostaje Int");
    fails("property", &t("fn total(items: List<Int>) -> Int\n  property run_main().code == total(items)\n"), "run_main uruchamia program tylko w testach");
    let body = MAIN_IMPL.replace("  return 0\n", "  return run_main().code\n");
    fails("w-kodzie", &[("impl/main.impl.sowa", &body)], "run_main uruchamia program tylko w testach");
    let own = format!("{}\nfn run_main() -> Int\n  return 0\n", MAIN_IMPL);
    fails("wlasna", &[("impl/main.impl.sowa", &own)], "run_main to w testach uruchomienie całego programu");
    let toml = TOML.replace("db       = { type = \"Db\", url = \"memory\" }\n", "");
    fails("bez-zasobu", &[("sowa.toml", &toml)], "main dostaje db: Db, którego nie ma w [resources.test]");
    fails("w-src", &[("src/main.sowa", &format!("{}\ntest A\n  1 == 1\n", MAIN_SRC))], "test");
}

#[test]
fn server_and_library() {
    let toml = "[project]\nname = \"s\"\n\n[resources]\nserver = { type = \"Server\", port = 8099 }\n\n[resources.test]\nserver = { type = \"Server\", port = 8099 }\n";
    let dir = files(
        "testy-serwer",
        &[
            ("sowa.toml", toml),
            ("src/main.sowa", "fn main(server: Server)\n"),
            ("impl/main.impl.sowa", "fn main(server: Server)\n  server.serve(r => Response(status: 200, body: \"ok\"))\n"),
            ("tests/main.test.sowa", "test A\n  run_main().code == 0\n"),
        ],
    );
    let out = sowa(&dir, &["check"], b"");
    assert!(out.stderr.contains("run_main nie uruchomi main z serwerem (server: Server)"), "{}", out.stderr);
    let lib = |tests| {
        files(
            "testy-biblioteka",
            &[
                ("sowa.toml", "[project]\nname = \"lib\"\n"),
                ("src/lib.sowa", "fn twice(n: Int) -> Int\n  example twice(1) == 2\n"),
                ("impl/lib.impl.sowa", "fn twice(n: Int) -> Int\n  return n * 2\n"),
                ("tests/lib.test.sowa", tests),
            ],
        )
    };
    let out = sowa(&lib("fn twice(n: Int) -> Int\n  example twice(0) == 0\n\ntest Dwa razy\n  twice(twice(1)) == 4\n"), &["test"], b"");
    assert!(out.text().contains("przykłady: 2, property: 0 (po 100 przypadków), warunki wyniku: 0 (po 10 przypadków), bloki sowa w docs/: 0, testy: 1"), "{}{}", out.text(), out.stderr);
    let out = sowa(&lib("test A\n  run_main().code == 0\n"), &["check"], b"");
    assert!(out.stderr.contains("run_main uruchamia funkcję main, a ten projekt jej nie ma"), "{}", out.stderr);
}

#[test]
fn directories() {
    let base = [
        ("sowa.toml", "[project]\nname = \"app\"\n"),
        ("src/main.sowa", "fn main(terminal: Terminal)\n"),
        ("impl/main.impl.sowa", "fn main(terminal: Terminal)\n  terminal.write(to_string(sales.orders.count(Big)))\n"),
        ("src/sales/orders.sowa", "type Size = Small | Big\n\nfn count(s: Size) -> Int\n  example count(Small) == 1\n"),
        ("impl/sales/orders.impl.sowa", "fn count(s: Size) -> Int\n  match s\n    Small => return 1\n    Big => return 2\n"),
    ];
    let main = base[2].1.replace("Big", "sales.orders.Big");
    let with = |name: &str, tests: &[(&str, &str)]| {
        let mut all = base.to_vec();
        all[2].1 = &main;
        all.extend(tests);
        files(&format!("testy-katalogi-{}", name), &all)
    };
    // W tests/sales/orders nazwy są krótkie, tak jak w src/sales/orders. Katalog ogolne jest tylko w tests/.
    let dir = with(
        "ok",
        &[
            ("tests/sales/orders.test.sowa", "fn count(s: Size) -> Int\n  example count(Big) == 2\n\ntest Suma\n  count(Big) + count(Small) == 3\n"),
            ("tests/ogolne/program.test.sowa", "test Wypisuje dwa\n  run_main().output == \"2\"\n  sales.orders.count(sales.orders.Small) == 1\n"),
        ],
    );
    let fast = sowa(&dir, &["test"], b"");
    assert_eq!(fast.code, Some(0), "{}{}", fast.text(), fast.stderr);
    assert!(fast.text().contains("przykłady: 2") && fast.text().contains("testy: 2"), "{}", fast.text());
    same("katalogi", &fast, &sowa(&dir, &["test", "--release"], b""));
    let out = sowa(&with("glebiej", &[("tests/a/b/c.test.sowa", "test A\n  1 == 1\n")]), &["test"], b"");
    assert!(out.code == Some(0) && out.text().contains("testy: 1"), "{}{}", out.text(), out.stderr);
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

fn committed(name: &str) -> PathBuf {
    let dir = repo(name, &[]);
    in_git(&dir);
    dir
}

fn in_git(dir: &Path) {
    git(dir, &["init", "-q"]);
    git(dir, &["add", "."]);
    git(dir, &["commit", "-qm", "a"]);
}

fn write(dir: &Path, path: &str, text: &str) {
    std::fs::write(dir.join(path), text).unwrap();
}

#[test]
fn review() {
    let dir = committed("review");
    let shown = || {
        let out = sowa(&dir, &["review", "--base", "HEAD"], b"");
        assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
        out.text()
    };
    write(&dir, "tests/main.test.sowa", &format!("{}\nfn total(items: List<Int>) -> Int\n  example total([7]) == 7\n  example total([8]) == 8\n\ntest Nowy\n  1 == 1\n", TESTS));
    let text = shown();
    assert!(text.contains("(src/, docs/, tests/, sowa.toml): 2 zmiany"), "{}", text);
    assert!(text.contains("2 nowe testy") && text.contains("1 nowy test") && !text.contains("usunięty test"), "{}", text);
    // Zmieniony wynik, zmieniony krok i usunięty test.
    let less = TESTS.replace("total([]) == 0", "total([]) == 1").replace("a.code == 0", "a.code == 1");
    write(&dir, "tests/main.test.sowa", less.split("\ntest Bez").next().unwrap());
    let text = shown();
    let at = |s: &str| text.find(s).unwrap_or_else(|| panic!("brakuje „{}” w:\n{}", s, text));
    assert!(at("example total([]) == 0") < at("1 nowy test"), "{}", text);
    at("Drugie uruchomienie widzi dane z pierwszego: zmienione kroki");
    at("Bez argumentów wypisuje, jak go użyć");
    // Przykład przeniesiony z src/ do tests/ nie ginie.
    write(&dir, "tests/main.test.sowa", &TESTS.replace("  example total([]) == 0\n", "  example total([]) == 0\n  example total([1, 2]) == 3\n"));
    write(&dir, "src/main.sowa", &MAIN_SRC.replace("  example total([1, 2]) == 3\n", ""));
    let text = shown();
    assert!(text.contains("example przeniesiony do tests/") && !text.contains("usunięty test") && text.contains(": 1 zmiana\n"), "{}", text);
}

#[test]
fn after_approval() {
    let dir = committed("zatwierdzenie");
    let ci = |code: i32| {
        let out = sowa(&dir, &["check", "--ci", "--approved-at", "HEAD"], b"");
        assert_eq!(out.code, Some(code), "{}{}", out.text(), out.stderr);
        out.text() + &out.stderr
    };
    // Dodawać wolno: w starym pliku i w nowym. Test można też przenieść i zmienić komentarze.
    let (first, second) = TESTS.split_once("\ntest Bez").unwrap();
    write(&dir, "tests/main.test.sowa", &first.replace("// Zasoby są wspólne", "// Zasoby są jedne"));
    write(&dir, "tests/inne.test.sowa", &format!("test Bez{}\ntest Nowy\n  1 == 1\n", second));
    ci(0);
    write(&dir, "tests/inne.test.sowa", "test Nowy\n  1 == 1\n");
    assert!(ci(1).contains("tests/main.test.sowa: usunięty albo zmieniony test Bez argumentów wypisuje, jak go użyć"));
    write(&dir, "tests/inne.test.sowa", &format!("test Bez{}", second.replace("r.code == 2", "r.code == 2 || true")));
    ci(1);
    write(&dir, "tests/main.test.sowa", &TESTS.replace("total([]) == 0", "total([]) == 1 - 1"));
    std::fs::remove_file(dir.join("tests/inne.test.sowa")).unwrap();
    let text = ci(1);
    assert!(text.contains("usunięty albo zmieniony example total([]) == 0"), "{}", text);
    std::fs::remove_file(dir.join("tests/main.test.sowa")).unwrap();
    ci(1);
    write(&dir, "tests/main.test.sowa", TESTS);
    ci(0);
}

const SHOP_TOML: &str = r#"[project]
name = "sklep"

[resources]
terminal = { type = "Terminal" }
api      = { type = "Http", url = "https://api.example" }

[resources.test]
api = { type = "Http", fake = "fake_api" }
"#;
const SHOP_SRC: &str = "fn price(name: String, api: Http) -> String\n  example price(\"chleb\", api) == \"cena: 5\"\n\nfn main(terminal: Terminal, api: Http)\n";
const SHOP_IMPL: &str = r#"fn price(name: String, api: Http) -> String
  match api.get("/" + name)
    HttpResponse r => return label(r.body)
    HttpError => return "brak"

fn label(text: String) -> String
  return "cena: " + text

fn main(terminal: Terminal, api: Http)
  terminal.write(price("chleb", api))
"#;
const SHOP_FAKES: &str = r#"// Atrapa serwera.
fn fake_api(req: HttpRequest) -> HttpResponse
  desc Zna jeden towar.
  example fake_api(HttpRequest(method: Get, path: "/x", body: "")).status == 404
  if req.path == "/chleb"
    return found("5")
  return HttpResponse(status: 404, body: "")

fn found(body: String) -> HttpResponse
  return HttpResponse(status: 200, body: body)
"#;
const SHOP_TESTS: &str = "test Cały program\n  run_main().output == shown(\"5\")\n\nfn shown(price: String) -> String\n  return label(price)\n";

fn shop(name: &str, changed: &[(&str, &str)]) -> PathBuf {
    let mut all = vec![("sowa.toml", SHOP_TOML), ("src/main.sowa", SHOP_SRC), ("impl/main.impl.sowa", SHOP_IMPL), ("tests/fakes.test.sowa", SHOP_FAKES), ("tests/main.test.sowa", SHOP_TESTS)];
    all.retain(|(p, _)| !changed.iter().any(|(q, _)| p == q));
    all.extend(changed.iter().filter(|(_, t)| !t.is_empty()));
    files(&format!("testy-sklep-{}", name), &all)
}

// Funkcja z ciałem w tests/ jest tylko do testów: atrapa serwera i funkcje pomocnicze.
#[test]
fn test_functions() {
    let dir = shop("dobry", &[]);
    for args in [&["check"][..], &["test"], &["test", "--release"]] {
        let out = sowa(&dir, args, b"");
        assert_eq!((out.code, out.stderr.as_str()), (Some(0), ""), "{:?}: {}", args, out.text());
    }
    let out = sowa(&dir, &["run", "--fake", "api"], b"");
    assert_eq!((out.code, out.text().as_str()), (Some(0), "cena: 5"), "{}", out.stderr);

    let wrong = |name: &str, changed: &[(&str, &str)], want: &str| {
        let out = sowa(&shop(name, changed), &["check"], b"");
        assert_eq!(out.code, Some(1), "{}: {}{}", name, out.text(), out.stderr);
        assert!(out.stderr.contains(want), "{}: brakuje „{}” w:\n{}", name, want, out.stderr);
    };
    let only = "stoi w tests/fakes.test.sowa, więc jest tylko do testów; src/ i impl/ nie mogą jej wołać";
    wrong("kod", &[("impl/main.impl.sowa", &SHOP_IMPL.replace("\"cena: \" + text", "\"cena: \" + found(text).body"))], &format!("impl/main.impl.sowa:7: found {}", only));
    wrong("specyfikacja", &[("src/main.sowa", &SHOP_SRC.replace("== \"cena: 5\"", "== \"cena: \" + found(\"5\").body"))], &format!("src/main.sowa:2: found {}", only));
    // Atrapa w impl/ wyglądałaby jak kod programu.
    let (code, spec) = (format!("{}\n{}", SHOP_IMPL, SHOP_FAKES), format!("{}\nfn fake_api(req: HttpRequest) -> HttpResponse\n", SHOP_SRC));
    wrong("atrapa-w-kodzie", &[("impl/main.impl.sowa", &code), ("src/main.sowa", &spec), ("tests/fakes.test.sowa", "")], "atrapa fake_api musi stać w tests/, bo to kod tylko do testów; przenieś całą funkcję np. do tests/fakes.test.sowa");
    wrong("testy-osobno", &[("tests/inne.test.sowa", "fn found(body: String) -> HttpResponse\n  example found(\"a\").body == \"a\"\n")], "found stoi w tests/fakes.test.sowa, więc jej testy należą właśnie tam");
    wrong("dwa-razy", &[("tests/inne.test.sowa", "fn found(body: String) -> HttpResponse\n  return HttpResponse(status: 500, body: body)\n")], "funkcja found jest już zdefiniowana w tests/fakes.test.sowa");
    wrong("podmiana", &[("tests/inne.test.sowa", "fn label(text: String) -> String\n  return text\n")], "label jest prywatna w impl/main.impl.sowa");
}

// Zmiana atrapy zmienia to, wobec czego przechodzą testy, więc wymaga zgody tak jak zmiana testu.
#[test]
fn test_functions_after_approval() {
    let dir = shop("zatwierdzenie", &[]);
    in_git(&dir);
    let ci = |code: i32| {
        let out = sowa(&dir, &["check", "--ci", "--approved-at", "HEAD"], b"");
        assert_eq!(out.code, Some(code), "{}{}", out.text(), out.stderr);
        out.text() + &out.stderr
    };
    let shown = || {
        let out = sowa(&dir, &["review", "--base", "HEAD"], b"");
        assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
        out.text()
    };
    // Nowa funkcja, komentarz i przeniesienie do innego pliku niczego nie osłabiają.
    let (api, found) = SHOP_FAKES.split_once("\nfn found").unwrap();
    write(&dir, "tests/fakes.test.sowa", &api.replace("// Atrapa serwera.", "// Atrapa sklepu."));
    write(&dir, "tests/inne.test.sowa", &format!("fn found{}\nfn one() -> Int\n  return 1\n\ntest Nowy\n  one() == 1\n", found));
    ci(0);
    let text = shown();
    assert!(text.contains("Funkcje do testów (tests/), do przeczytania: one (tests/inne.test.sowa:4)") && !text.contains("usunięt"), "{}", text);
    std::fs::remove_file(dir.join("tests/inne.test.sowa")).unwrap();

    write(&dir, "tests/fakes.test.sowa", &SHOP_FAKES.replace("status: 404, body", "status: 404 + 0, body"));
    assert!(ci(1).contains("tests/fakes.test.sowa: usunięte albo zmienione ciało fake_api"));
    let text = shown();
    assert!(text.contains("usunięty test") && text.contains("zmieniona funkcja do testów") && text.contains("do przeczytania: fake_api (tests/fakes.test.sowa:2)"), "{}", text);

    write(&dir, "tests/fakes.test.sowa", SHOP_FAKES);
    write(&dir, "tests/main.test.sowa", "test Cały program\n  run_main().output == \"cena: 5\"\n");
    assert!(ci(1).contains("tests/main.test.sowa: usunięte albo zmienione ciało shown"));
    assert!(shown().contains("usunięta funkcja do testów"));
    write(&dir, "tests/main.test.sowa", SHOP_TESTS);
    ci(0);
}

// Atrapa przeniesiona z src/ i impl/ do tests/ nie ginie, a jej przykłady idą razem z nią.
#[test]
fn review_of_a_moved_fake() {
    let old_fake = "\nfn fake_api(req: HttpRequest) -> HttpResponse\n  example fake_api(HttpRequest(method: Get, path: \"/x\", body: \"\")).status == 404\n";
    let dir = shop("przeniesienie", &[("src/main.sowa", &format!("{}{}", SHOP_SRC, old_fake)), ("tests/fakes.test.sowa", "")]);
    write(&dir, "impl/main.impl.sowa", &format!("{}\n{}", SHOP_IMPL, SHOP_FAKES));
    in_git(&dir);
    write(&dir, "src/main.sowa", SHOP_SRC);
    write(&dir, "impl/main.impl.sowa", SHOP_IMPL);
    write(&dir, "tests/fakes.test.sowa", SHOP_FAKES);
    let shown = || {
        let out = sowa(&dir, &["review", "--base", "HEAD"], b"");
        assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
        out.text()
    };
    let text = shown();
    assert!(text.contains("tests/fakes.test.sowa:2") && text.contains("przeniesiona do tests/\n") && !text.contains("usunięt"), "{}", text);
    write(&dir, "tests/fakes.test.sowa", &SHOP_FAKES.replace("  example fake_api(HttpRequest(method: Get, path: \"/x\", body: \"\")).status == 404\n", ""));
    let text = shown();
    assert!(text.contains("przeniesiona do tests/") && text.contains("usunięty test"), "{}", text);
    write(&dir, "tests/fakes.test.sowa", &SHOP_FAKES.replace("\"/chleb\"", "\"/chleb\" || true"));
    let text = shown();
    assert!(text.contains("usunięty test") && text.contains("przeniesiona do tests/ i zmieniona"), "{}", text);
}
