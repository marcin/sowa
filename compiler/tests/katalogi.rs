// Katalogi w src/: nazwa z src/orders/status.sowa stoi poza tym plikiem jako orders.status.nazwa, a typ Status jako orders.Status.
mod wspolne;
use std::path::PathBuf;
use wspolne::*;
#[path = "wspolne/directories.rs"]
mod directories;
use directories::*;

fn project(name: &str, all: &directories::Files) -> PathBuf {
    let all: Vec<(&str, &str)> = all.iter().map(|(p, text)| (&p[..], &text[..])).collect();
    files(&format!("katalogi-{}", name), &all)
}

fn repo(name: &str, changed: &[(&str, &str)]) -> PathBuf {
    project(name, &flat(changed))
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
    passes("wlasny", &[("impl/orders/status.impl.sowa", &ORDERS_IMPL.replace("return Closed(at: n)", "return orders.status.Closed(at: n)"))]);
}

// W tekście i w JSON-ie nie ma nazwy katalogu, tak jak przy bibliotekach.
#[test]
fn tekst_i_json_bez_katalogu() {
    let src = MAIN_SRC.replace("example both(2) == \"4 3\"", "example both(2) == \"Closed(at: 2) {\\\"type\\\":\\\"Closed\\\",\\\"at\\\":2}\"");
    let body = MAIN_IMPL.replace("to_string(orders.status.count(n)) + \" \" + to_string(stock.status.count(n))", "to_string(orders.status.close(n)) + \" \" + to_json(orders.status.close(n))");
    let out = sowa(&repo("json", &[("src/main.sowa", &src), ("impl/main.impl.sowa", &body)]), &["run"], b"");
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(out.text().contains("Closed") && !out.text().contains("orders"), "{}", out.text());
}

// Funkcji pomocniczej z impl/ poza jej plikiem nie widać, więc nazwa może się powtórzyć.
#[test]
fn pomocnicza_o_nazwie_z_katalogu() {
    passes("pomocnicza", &[("impl/main.impl.sowa", &format!("{}\nfn helper(n: Int) -> Int\n  return n\n", MAIN_IMPL.replace("return to_string(orders", "return to_string(helper(0) + orders")))]);
}

// Każdy katalog liczy się w nazwie, a nazwa z katalogu wyżej też ma przedrostek.
#[test]
fn katalogi_w_katalogach() {
    for (name, all, want) in right() {
        let dir = project(name, &all);
        for args in [&["check"][..], &["test"], &["test", "--release"]] {
            let out = sowa(&dir, args, b"");
            assert_eq!(out.code, Some(0), "{} {:?}: {}{}", name, args, out.text(), out.stderr);
        }
        let fast = sowa(&dir, &["run"], b"");
        assert_eq!(fast.text(), want, "{}: {}", name, fast.stderr);
        same("sowa run", &fast, &sowa(&dir, &["run", "--release"], b""));
    }
}

#[test]
fn zle_nazwy_i_katalogi() {
    for (name, all, want) in wrong() {
        let out = sowa(&project(name, &all), &["check"], b"");
        assert_eq!(out.code, Some(1), "{}: {}{}", name, out.text(), out.stderr);
        assert!(out.stderr.contains(want), "{}: brak {:?} w:\n{}", name, want, out.stderr);
    }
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
        all.extend([("app/src/main.sowa", MAIN_SRC), ("app/src/orders/status.sowa", ORDERS_SRC), ("app/impl/orders/status.impl.sowa", ORDERS_IMPL)]);
        all.extend([("app/src/stock/status.sowa", STOCK_SRC), ("app/impl/stock/status.impl.sowa", STOCK_IMPL)]);
        // Druga biblioteka o tej samej nazwie.
        all.extend([("other/sowa.toml", "[project]\nname = \"orders\"\n"), ("other/src/orders.sowa", "fn count(n: Int) -> Int\n  example count(1) == 1001\n")]);
        all.push(("other/impl/orders.impl.sowa", "fn count(n: Int) -> Int\n  return n + 1000\n"));
        files(&format!("katalogi-nazwa-{}", name), &all).join("app")
    };
    let renamed = "orders_lib = { path = \"../lib\", name = \"orders\" }";
    let two = format!("{}\nold_orders = {{ path = \"../other\", name = \"orders\" }}", renamed);
    let call = r#"match orders_lib.first()
    orders_lib.Open => terminal.write(to_string([orders.status.count(1), orders_lib.count(1), old_orders.count(1)]))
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
                ("lib/impl/lib.impl.sowa", "fn double(n: Int) -> Int\n  match parts.all.of(n)\n    parts.all.Whole w => return w.n * 2\n"),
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
