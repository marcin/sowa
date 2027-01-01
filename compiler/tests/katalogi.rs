// Katalogi w src/: nazwa z src/orders/ stoi poza tym katalogiem jako orders.nazwa.
mod wspolne;
use std::path::PathBuf;
use wspolne::*;

const TOML: &str = "[project]\nname = \"app\"\n";
const MAIN_SRC: &str = r#"type Small = Int(value >= 0 && value <= 100)

fn both(n: Small) -> String
  example both(2) == "4 3"

fn main(terminal: Terminal)
"#;
const MAIN_IMPL: &str = r#"fn both(n: Small) -> String
  return to_string(orders.count(n)) + " " + to_string(stock.count(n))

fn main(terminal: Terminal)
  terminal.write(both(4))
"#;
const ORDERS_SRC: &str = r#"desc Podwaja przez {count}.

type Status = Open | Closed(at: Small)

fn count(n: Small) -> Int
  desc Zob. {count} i {stock.count}.
  example count(2) == 4

fn close(n: Small) -> Status
  example close(1) == Closed(at: 1)
"#;
const ORDERS_IMPL: &str = r#"fn count(n: Small) -> Int
  return helper(n) * 2

fn close(n: Small) -> Status
  return Closed(at: n)

fn helper(n: Int) -> Int
  return n
"#;
const STOCK_SRC: &str = r#"type Status = Open | Empty

fn count(n: Small) -> Int
  example count(2) == 3

fn from_order(s: orders.Status) -> Status
  example from_order(orders.Open) == Open
  example from_order(orders.Closed(at: 1)) == Empty
"#;
const STOCK_IMPL: &str = r#"fn count(n: Small) -> Int
  return helper(n) + 1

fn from_order(s: orders.Status) -> Status
  match s
    orders.Open => return Open
    orders.Closed => return Empty

fn helper(n: Int) -> Int
  return n
"#;
const DOCS: &str = "# app\n\nZob. {orders.count} i {both}.\n\n```sowa\norders.count(5) == 10\n```\n";

// Program z katalogami orders i stock, w którym podane pliki zastępują domyślne.
fn repo(name: &str, changed: &[(&str, &str)]) -> PathBuf {
    let mut all = vec![
        ("sowa.toml", TOML),
        ("docs/README.md", DOCS),
        ("src/main.sowa", MAIN_SRC),
        ("impl/main.impl.sowa", MAIN_IMPL),
        ("src/orders/all.sowa", ORDERS_SRC),
        ("impl/orders/all.impl.sowa", ORDERS_IMPL),
        ("src/stock/all.sowa", STOCK_SRC),
        ("impl/stock/all.impl.sowa", STOCK_IMPL),
    ];
    all.retain(|(p, _)| !changed.iter().any(|(q, _)| p == q));
    all.extend(changed);
    files(&format!("katalogi-{}", name), &all)
}

fn fails(name: &str, changed: &[(&str, &str)], want: &str) {
    let out = sowa(&repo(name, changed), &["check"], b"");
    assert_eq!(out.code, Some(1), "{}: {}{}", name, out.text(), out.stderr);
    assert!(out.stderr.contains(want), "{}: brak {:?} w:\n{}", name, want, out.stderr);
}

fn passes(name: &str, changed: &[(&str, &str)]) {
    let out = sowa(&repo(name, changed), &["test"], b"");
    assert_eq!(out.code, Some(0), "{}: {}{}", name, out.text(), out.stderr);
}

#[test]
fn te_same_nazwy_w_dwoch_katalogach() {
    let dir = repo("dziala", &[]);
    for args in [&["check"][..], &["test"], &["test", "--release"]] {
        let out = sowa(&dir, args, b"");
        assert_eq!(out.code, Some(0), "{:?}: {}{}", args, out.text(), out.stderr);
    }
    let fast = sowa(&dir, &["run"], b"");
    assert_eq!(fast.text(), "8 5", "{}", fast.stderr);
    same("sowa run", &fast, &sowa(&dir, &["run", "--release"], b""));
}

#[test]
fn wlasny_katalog_z_przedrostkiem_i_bez() {
    passes("wlasny", &[("impl/orders/all.impl.sowa", &ORDERS_IMPL.replace("return Closed(at: n)", "return orders.Closed(at: n)"))]);
}

// W tekście i w JSON-ie nie ma nazwy katalogu, tak jak przy bibliotekach.
#[test]
fn tekst_i_json_bez_katalogu() {
    let src = MAIN_SRC.replace("example both(2) == \"4 3\"", "example both(2) == \"Closed(at: 2) {\\\"type\\\":\\\"Closed\\\",\\\"at\\\":2}\"");
    let body = MAIN_IMPL.replace("to_string(orders.count(n)) + \" \" + to_string(stock.count(n))", "to_string(orders.close(n)) + \" \" + to_json(orders.close(n))");
    let out = sowa(&repo("json", &[("src/main.sowa", &src), ("impl/main.impl.sowa", &body)]), &["run"], b"");
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(out.text().contains("Closed") && !out.text().contains("orders"), "{}", out.text());
}

#[test]
fn zle_nazwy() {
    let main = |from: &str, to: &str| MAIN_IMPL.replace(from, to);
    for (name, body, want) in [
        ("bez-katalogu", main("orders.count", "count"), "impl/main.impl.sowa:2: nieznana funkcja count; jest orders.count i stock.count"),
        ("nieznana", main("orders.count", "orders.sum"), "w src/orders nie ma funkcji sum (są: close, count"),
        ("prywatna", main("orders.count", "orders.helper"), "orders.helper jest prywatna w impl/orders/all.impl.sowa"),
        ("zmienna", main("  return to_string", "  orders = n\n  return to_string"), "orders to nazwa katalogu w src/"),
        ("bez-nawiasow", main("orders.count(n)", "orders.count"), "orders.count to funkcja: wywołaj ją"),
    ] {
        fails(name, &[("impl/main.impl.sowa", &body)], want);
    }
    let body = STOCK_IMPL.replace("orders.Closed =>", "Closed =>");
    fails("wariant", &[("impl/stock/all.impl.sowa", &body)], "nieznany wariant albo typ Closed; jest orders.Closed");
    let src = STOCK_SRC.replace("Open | Empty", "Open | Empty | orders.Closed");
    fails("cudzy-wariant", &[("src/stock/all.sowa", &src)], "do własnego typu wpisz cały typ orders.Status");
    fails("opis", &[("docs/README.md", "# app\n\n{orders.sum}\n")], "orders.sum");
}

// Nazwa ze src/ jest widoczna wszędzie, więc katalog nie może nadać jej innego znaczenia.
#[test]
fn katalog_nie_zaslania_nazw_ze_src() {
    let (src, body) = (format!("{}\nfn both(n: Int) -> Int\n", ORDERS_SRC), format!("{}\nfn both(n: Int) -> Int\n  return n\n", ORDERS_IMPL));
    let want = "both jest już wprost w src/, więc w katalogu orders musi nazywać się inaczej";
    fails("zaslania", &[("src/orders/all.sowa", &src), ("impl/orders/all.impl.sowa", &body)], want);
    // Funkcji pomocniczej z impl/ poza jej plikiem nie widać, więc nazwa może się powtórzyć.
    passes("pomocnicza", &[("impl/main.impl.sowa", &format!("{}\nfn helper(n: Int) -> Int\n  return n\n", MAIN_IMPL.replace("return to_string(orders", "return to_string(helper(0) + orders")))]);
}

#[test]
fn zle_katalogi() {
    fails("glebiej", &[("src/orders/old/all.sowa", "type Old = Int\n")], "w src/ jest tylko jeden poziom katalogów; przenieś plik do src/orders/");
    fails("nazwa", &[("src/Old-orders/all.sowa", "type Old = Int\n")], "nazwa katalogu \"Old-orders\" musi składać się z małych liter");
    fails("slowo", &[("src/match/all.sowa", "type Old = Int\n")], "nazwa katalogu \"match\"");
    let toml = format!("{}\n[libraries]\norders = {{ path = \"../lib\" }}\n", TOML);
    fails("biblioteka", &[("sowa.toml", &toml)], "sowa.toml:5: orders to także katalog src/orders; nazwij bibliotekę inaczej: orders_lib = { path = \"../lib\", name = \"orders\" }");
}

// Katalog i biblioteka o tej samej nazwie: biblioteka dostaje w aplikacji inną.
#[test]
fn biblioteka_o_nazwie_katalogu() {
    let all = |name: &str, libs: &str, call: &str| {
        let toml = format!("{}\n[libraries]\n{}\n", TOML, libs);
        let body = MAIN_IMPL.replace("terminal.write(both(4))", call);
        let mut all = vec![
            ("lib/sowa.toml", "[project]\nname = \"orders\"\n"),
            ("lib/src/orders.sowa", "type Status = Open | Lost\n\nfn count(n: Int(value >= 0)) -> Int\n  example count(1) == 101\n\nfn first() -> Status\n  example first() == Open\n"),
            ("lib/impl/orders.impl.sowa", "fn count(n: Int(value >= 0)) -> Int\n  return helper(n) + 100\n\nfn first() -> Status\n  return Open\n\nfn helper(n: Int) -> Int\n  return n\n"),
            ("app/sowa.toml", &toml),
            ("app/impl/main.impl.sowa", &body),
        ];
        all.extend([("app/src/main.sowa", MAIN_SRC), ("app/src/orders/all.sowa", ORDERS_SRC), ("app/impl/orders/all.impl.sowa", ORDERS_IMPL)]);
        all.extend([("app/src/stock/all.sowa", STOCK_SRC), ("app/impl/stock/all.impl.sowa", STOCK_IMPL)]);
        // Druga biblioteka o tej samej nazwie.
        all.extend([("other/sowa.toml", "[project]\nname = \"orders\"\n"), ("other/src/orders.sowa", "fn count(n: Int) -> Int\n  example count(1) == 1001\n")]);
        all.push(("other/impl/orders.impl.sowa", "fn count(n: Int) -> Int\n  return n + 1000\n"));
        files(&format!("katalogi-nazwa-{}", name), &all).join("app")
    };
    let renamed = "orders_lib = { path = \"../lib\", name = \"orders\" }";
    let two = format!("{}\nold_orders = {{ path = \"../other\", name = \"orders\" }}", renamed);
    let call = r#"match orders_lib.first()
    orders_lib.Open => terminal.write(to_string([orders.count(1), orders_lib.count(1), old_orders.count(1)]))
    orders_lib.Lost => terminal.write("")"#;
    let app = all("dziala", &two, call);
    for args in [&["check"][..], &["test"], &["test", "--release"]] {
        let out = sowa(&app, args, b"");
        assert_eq!(out.code, Some(0), "{:?}: {}{}", args, out.text(), out.stderr);
    }
    let fast = sowa(&app, &["run"], b"");
    assert_eq!(fast.text(), "[2, 101, 1001]", "{}", fast.stderr);
    same("sowa run", &fast, &sowa(&app, &["run", "--release"], b""));

    for (name, libs, call, want) in [
        ("bez-name", "orders = { path = \"../lib\" }", "", format!("sowa.toml:5: orders to także katalog src/orders; nazwij bibliotekę inaczej: {}", renamed)),
        ("sam-klucz", "orders_lib = { path = \"../lib\" }", "", format!("orders jest już zajęte, więc napisz {}", renamed)),
        ("zle-name", "orders_lib = { path = \"../lib\", name = \"sales\" }", "", "nazywa się orders, a nie sales".into()),
        ("zly-klucz", "Orders = { path = \"../lib\", name = \"orders\" }", "", "nazwa biblioteki \"Orders\" musi składać się".into()),
        ("dwa-razy", &format!("{}\nold_orders = {{ path = \"../lib/\", name = \"orders\" }}", renamed), "", "old_orders: to ta sama biblioteka co orders_lib".into()),
        ("prywatna", renamed, "terminal.write(to_string(orders_lib.helper(1)))", "helper jest wewnętrzna w bibliotece orders_lib; publiczne są tylko funkcje z jej src/orders.sowa".into()),
        ("zmienna", renamed, "orders_lib = 1\n  terminal.write(to_string(orders_lib))", "orders_lib to nazwa biblioteki".into()),
    ] {
        let call = if call.is_empty() { "terminal.write(both(4))" } else { call };
        let out = sowa(&all(name, libs, call), &["check"], b"");
        assert_eq!(out.code, Some(1), "{}: {}{}", name, out.text(), out.stderr);
        assert!(out.stderr.contains(&want), "{}: brak {:?} w:\n{}", name, want, out.stderr);
    }
}

// Biblioteka też może mieć katalogi; aplikacja widzi dalej tylko src/<nazwa>.sowa.
#[test]
fn katalogi_w_bibliotece() {
    let all = |body: &str| {
        files(
            "katalogi-w-bibliotece",
            &[
                ("lib/sowa.toml", "[project]\nname = \"lib\"\n"),
                ("lib/src/lib.sowa", "type Shape = Dot | Line(n: Int)\n\nfn double(n: Int) -> Int\n  example double(2) == 4\n"),
                ("lib/impl/lib.impl.sowa", "fn double(n: Int) -> Int\n  match parts.of(n)\n    parts.Whole w => return w.n * 2\n"),
                ("lib/src/parts/all.sowa", "type Part = Whole(n: Int)\n\nfn of(n: Int) -> Part\n  example of(1) == Whole(n: 1)\n"),
                ("lib/impl/parts/all.impl.sowa", "fn of(n: Int) -> Part\n  return Whole(n: n)\n"),
                ("app/sowa.toml", "[project]\nname = \"app\"\n\n[libraries]\nlib = { path = \"../lib\" }\n"),
                ("app/src/main.sowa", "fn main(terminal: Terminal)\n"),
                ("app/impl/main.impl.sowa", body),
            ],
        )
    };
    let dir = all("fn main(terminal: Terminal)\n  terminal.write(to_string(lib.double(4)))\n");
    let out = sowa(&dir.join("lib"), &["test"], b"");
    assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
    let fast = sowa(&dir.join("app"), &["run"], b"");
    assert_eq!(fast.text(), "8", "{}", fast.stderr);
    same("sowa run", &fast, &sowa(&dir.join("app"), &["run", "--release"], b""));
}
