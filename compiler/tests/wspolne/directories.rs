// Programy z katalogami w src/. Te same projekty sprawdza kompilator w Ruście (katalogi.rs) i porównanie
// obu kompilatorów (kompilator_w_sowie.rs).
#![allow(dead_code)]

pub type Files = Vec<(String, String)>;

pub const TOML: &str = "[project]\nname = \"app\"\n";
pub const MAIN_SRC: &str = r#"type Small = Int(value >= 0 && value <= 100)

fn both(n: Small) -> String
  example both(2) == "4 3"

fn main(terminal: Terminal)
"#;
pub const MAIN_IMPL: &str = r#"fn both(n: Small) -> String
  return to_string(orders.count(n)) + " " + to_string(stock.count(n))

fn main(terminal: Terminal)
  terminal.write(both(4))
"#;
pub const ORDERS_SRC: &str = r#"desc Podwaja przez {count}.

type Status = Open | Closed(at: Small)

fn count(n: Small) -> Int
  desc Zob. {count} i {stock.count}.
  example count(2) == 4

fn close(n: Small) -> Status
  example close(1) == Closed(at: 1)
"#;
pub const ORDERS_IMPL: &str = r#"fn count(n: Small) -> Int
  return helper(n) * 2

fn close(n: Small) -> Status
  return Closed(at: n)

fn helper(n: Int) -> Int
  return n
"#;
pub const STOCK_SRC: &str = r#"type Status = Open | Empty

fn count(n: Small) -> Int
  example count(2) == 3

fn from_order(s: orders.Status) -> Status
  example from_order(orders.Open) == Open
  example from_order(orders.Closed(at: 1)) == Empty
"#;
pub const STOCK_IMPL: &str = r#"fn count(n: Small) -> Int
  return helper(n) + 1

fn from_order(s: orders.Status) -> Status
  match s
    orders.Open => return Open
    orders.Closed => return Empty

fn helper(n: Int) -> Int
  return n
"#;
pub const DOCS: &str = "# app\n\nZob. {orders.count} i {both}.\n\n```sowa\norders.count(5) == 10\n```\n";

// Katalogi w katalogach: każdy liczy się w nazwie. Nazwa z katalogu wyżej też ma przedrostek.
pub const REPORTS_SRC: &str = r#"desc Sumy z {total} i {orders.count}.

type Report = Empty | Sum(of: orders.Status, n: Small)
type Line = orders.Status | Missing

fn total(n: Small) -> Int
  desc Zob. {total}, {orders.reports.total} i {both}.
  example total(2) == 5

fn report(n: Small) -> Report
  example report(0) == Empty
  example report(3) == Sum(of: orders.Closed(at: 3), n: 3)
"#;
pub const REPORTS_IMPL: &str = r#"fn total(n: Small) -> Int
  return helper(orders.count(n))

fn report(n: Small) -> Report
  if n == 0
    return Empty
  match orders.close(n)
    orders.Open => return orders.reports.Empty
    orders.Closed c => return Sum(of: orders.Closed(at: c.at), n: n)

fn helper(n: Int) -> Int
  return n + 1
"#;
pub const YEARLY_SRC: &str = r#"fn total(n: Small) -> Int
  example total(2) == 50

fn best(r: orders.reports.Report) -> Int
  example best(orders.reports.Empty) == 0
  example best(orders.reports.Sum(of: orders.Open, n: 4)) == 4
"#;
pub const YEARLY_IMPL: &str = r#"fn total(n: Small) -> Int
  return orders.reports.total(n) * 10

fn best(r: orders.reports.Report) -> Int
  match r
    orders.reports.Empty => return 0
    orders.reports.Sum s => return s.n
"#;
// W src/shop/ nie ma plików, jest tylko katalog niżej.
pub const SHOP_SRC: &str = r#"fn shown(r: orders.reports.Report) -> String
  example shown(orders.reports.Empty) == "nic"
  example shown(orders.reports.Sum(of: orders.Open, n: 2)) == "2"
"#;
pub const SHOP_IMPL: &str = r#"fn shown(r: orders.reports.Report) -> String
  match r
    orders.reports.Empty => return "nic"
    orders.reports.Sum s => return to_string(s.n)
"#;
pub const NESTED_MAIN: &str = r#"fn both(n: Small) -> String
  return to_string(orders.count(n)) + " " + to_string(stock.count(n))

fn main(terminal: Terminal)
  numbers = [1, 2].map(n => orders.reports.yearly.total(n))
  terminal.write(both(4) + " " + to_string(orders.reports.total(4)) + " " + to_string(numbers))
  terminal.write(" " + shop.pages.shown(orders.reports.report(7)))
"#;


fn replaced(mut all: Vec<(&str, &str)>, changed: &[(&str, &str)]) -> Files {
    all.retain(|(p, _)| !changed.iter().any(|(q, _)| p == q));
    all.iter().chain(changed).map(|(p, text)| (p.to_string(), text.to_string())).collect()
}

const FLAT: [(&str, &str); 8] = [
    ("sowa.toml", TOML),
    ("docs/README.md", DOCS),
    ("src/main.sowa", MAIN_SRC),
    ("impl/main.impl.sowa", MAIN_IMPL),
    ("src/orders/all.sowa", ORDERS_SRC),
    ("impl/orders/all.impl.sowa", ORDERS_IMPL),
    ("src/stock/all.sowa", STOCK_SRC),
    ("impl/stock/all.impl.sowa", STOCK_IMPL),
];

// Program z katalogami orders i stock, w którym podane pliki zastępują domyślne.
pub fn flat(changed: &[(&str, &str)]) -> Files {
    replaced(FLAT.to_vec(), changed)
}

// To samo z katalogami orders/reports, orders/reports/yearly i shop/pages.
pub fn nested(changed: &[(&str, &str)]) -> Files {
    let mut all = FLAT.to_vec();
    all.retain(|(p, _)| *p != "impl/main.impl.sowa");
    all.extend([
        ("impl/main.impl.sowa", NESTED_MAIN),
        ("src/orders/reports/all.sowa", REPORTS_SRC),
        ("impl/orders/reports/all.impl.sowa", REPORTS_IMPL),
        ("src/orders/reports/yearly/all.sowa", YEARLY_SRC),
        ("impl/orders/reports/yearly/all.impl.sowa", YEARLY_IMPL),
        ("src/shop/pages/all.sowa", SHOP_SRC),
        ("impl/shop/pages/all.impl.sowa", SHOP_IMPL),
    ]);
    replaced(all, changed)
}

fn change(text: &str, from: &str, to: &str) -> String {
    let out = text.replace(from, to);
    assert_ne!(out, text, "nie ma {from}");
    out
}

// Biblioteka z katalogami w katalogach. Aplikacja widzi dalej tylko jej src/lib.sowa.
fn with_library(call: &str) -> Files {
    let main = format!("fn main(terminal: Terminal)\n  terminal.write(to_string({call}))\n");
    let all = [
        ("sowa.toml", "[project]\nname = \"app\"\n\n[libraries]\nlib = { path = \"lib\" }\n"),
        ("src/main.sowa", "fn main(terminal: Terminal)\n"),
        ("impl/main.impl.sowa", &*main),
        ("lib/sowa.toml", "[project]\nname = \"lib\"\n"),
        ("lib/src/lib.sowa", "type Shape = Dot | Line(n: Int)\n\nfn double(n: Int) -> Int\n  example double(2) == 4\n"),
        ("lib/impl/lib.impl.sowa", "fn double(n: Int) -> Int\n  match parts.old.of(n)\n    parts.old.Whole w => return w.n * 2\n    parts.Nothing => return 0\n"),
        ("lib/src/parts/all.sowa", "type Lack = Nothing\n"),
        ("lib/src/parts/old/all.sowa", "type Part = Whole(n: Int)\n\nfn of(n: Int) -> Part | parts.Lack\n  example of(1) == Whole(n: 1)\n  example of(0) == parts.Nothing\n"),
        ("lib/impl/parts/old/all.impl.sowa", "fn of(n: Int) -> Part | parts.Lack\n  if n == 0\n    return parts.Nothing\n  return Whole(n: n)\n"),
    ];
    replaced(all.to_vec(), &[])
}

// Nazwa, pliki i to, co program wypisuje.
pub fn right() -> Vec<(&'static str, Files, &'static str)> {
    let docs = format!("{DOCS}\n{{orders.reports.yearly.total}} i {{orders.reports.Sum}}\n\n```sowa\norders.reports.total(5) == 11\n```\n");
    let tests = [
        ("docs/README.md", &*docs),
        ("tests/orders/reports/all.test.sowa", "fn total(n: Small) -> Int\n  example total(0) == 1\n\ntest Suma\n  total(1) + orders.count(1) == 5\n  orders.reports.yearly.best(Empty) == 0\n"),
        // Tego katalogu nie ma w src/, ale ten nad nim jest.
        ("tests/orders/reports/extra/all.test.sowa", "test Wyżej\n  orders.reports.total(1) + orders.count(1) == 5\n  is_open(orders.Open)\n\nfn is_open(s: orders.Status) -> Bool\n  return s is orders.Open\n"),
    ];
    // Nazwa z katalogu wyżej może się powtórzyć, zajęte są tylko nazwy wprost z src/.
    let again = format!("{YEARLY_SRC}\ntype Mine = Empty | Full\n");
    // Zmienną zajmuje tylko katalog wprost w src/, więc `reports` jest wolne.
    let variable = change(NESTED_MAIN, "numbers", "reports");
    // Funkcja może nazywać się jak katalog obok niej, tak jak dziś wprost w src/.
    let src = format!("{ORDERS_SRC}\nfn reports(n: Int) -> Int\n  example reports(1) == 2\n");
    let body = format!("{ORDERS_IMPL}\nfn reports(n: Int) -> Int\n  return n + 1\n");
    let main = change(NESTED_MAIN, "orders.reports.total(4)", "orders.reports(orders.reports.total(4))");
    vec![
        ("nested-dirs", nested(&tests), "8 5 9 [30, 50] 7"),
        ("nested-again", nested(&[("src/orders/reports/yearly/all.sowa", &again), ("impl/main.impl.sowa", &variable)]), "8 5 9 [30, 50] 7"),
        ("nested-fn", nested(&[("src/orders/all.sowa", &src), ("impl/orders/all.impl.sowa", &body), ("impl/main.impl.sowa", &main)]), "8 5 10 [30, 50] 7"),
        ("nested-lib", with_library("lib.double(4)"), "8"),
    ]
}

// Nazwa, pliki i fragment komunikatu.
pub fn wrong() -> Vec<(&'static str, Files, &'static str)> {
    let mut out = Vec::new();
    for (name, from, to, want) in [
        ("bez-katalogu", "orders.count", "count", "impl/main.impl.sowa:2: nieznana funkcja count; jest orders.count i stock.count"),
        ("nieznana", "orders.count", "orders.sum", "w src/orders nie ma funkcji sum (są: close, count"),
        ("prywatna", "orders.count", "orders.helper", "orders.helper jest prywatna w impl/orders/all.impl.sowa"),
        ("zmienna", "  return to_string", "  orders = n\n  return to_string", "orders to nazwa katalogu w src/"),
        ("bez-nawiasow", "orders.count(n)", "orders.count", "orders.count to funkcja: wywołaj ją"),
    ] {
        out.push((name, flat(&[("impl/main.impl.sowa", &change(MAIN_IMPL, from, to))]), want));
    }
    let body = change(STOCK_IMPL, "orders.Closed =>", "Closed =>");
    out.push(("wariant", flat(&[("impl/stock/all.impl.sowa", &body)]), "nieznany wariant albo typ Closed; jest orders.Closed"));
    let src = change(STOCK_SRC, "Open | Empty", "Open | Empty | orders.Closed");
    out.push(("cudzy-wariant", flat(&[("src/stock/all.sowa", &src)]), "do własnego typu wpisz cały typ orders.Status"));
    out.push(("opis", flat(&[("docs/README.md", "# app\n\n{orders.sum}\n")]), "orders.sum"));
    // Nazwa ze src/ jest widoczna wszędzie, więc katalog nie może nadać jej innego znaczenia.
    let (src, body) = (format!("{ORDERS_SRC}\nfn both(n: Int) -> Int\n"), format!("{ORDERS_IMPL}\nfn both(n: Int) -> Int\n  return n\n"));
    let want = "both jest już wprost w src/, więc w katalogu orders musi nazywać się inaczej";
    out.push(("zaslania", flat(&[("src/orders/all.sowa", &src), ("impl/orders/all.impl.sowa", &body)]), want));

    for (name, path, want) in [
        ("glebiej", "src/orders/Old/all.sowa", "src/orders/Old/all.sowa: nazwa katalogu \"Old\" musi składać się z małych liter"),
        ("nazwa", "src/Old-orders/all.sowa", "nazwa katalogu \"Old-orders\" musi składać się z małych liter"),
        ("slowo", "src/match/all.sowa", "nazwa katalogu \"match\""),
    ] {
        out.push((name, flat(&[(path, "type Old = Int\n")]), want));
    }
    let want = "sowa.toml:5: orders to także katalog src/orders; nazwij bibliotekę inaczej: orders_lib = { path = \"../lib\", name = \"orders\" }";
    out.push(("biblioteka", flat(&[("sowa.toml", &format!("{TOML}\n[libraries]\norders = {{ path = \"../lib\" }}\n"))]), want));
    // Katalog shop nie ma własnych plików, a i tak zajmuje nazwę.
    let want = "sowa.toml:5: shop to także katalog src/shop; nazwij bibliotekę inaczej";
    out.push(("g-biblioteka", nested(&[("sowa.toml", &format!("{TOML}\n[libraries]\nshop = {{ path = \"../lib\" }}\n"))]), want));

    for (name, from, to, want) in [
        ("g-bez-poczatku", "orders.reports.total", "reports.total", "impl/main.impl.sowa:6: nieznana nazwa reports"),
        ("g-bez-katalogu", "orders.reports.total(4)", "total(4)", "nieznana funkcja total; jest orders.reports.total i orders.reports.yearly.total"),
        ("g-zly-srodek", "orders.reports.total", "orders.raports.total", "w src/orders nie ma funkcji raports (są: close, count"),
        ("g-nieznana", "orders.reports.total", "orders.reports.sum", "w src/orders/reports nie ma funkcji sum (są: helper, report, total)"),
        ("g-pusty", "shop.pages.shown", "shop.shown", "w src/shop nie ma funkcji shown (nie ma tam żadnych)"),
        ("g-prywatna", "orders.reports.total(4)", "orders.reports.helper(4)", "orders.reports.helper jest prywatna w impl/orders/reports/all.impl.sowa"),
        ("g-zmienna", "  numbers", "  shop = 1\n  numbers", "shop to nazwa katalogu w src/"),
        ("g-sam-katalog", "orders.reports.total(4)", "orders.reports", "impl/main.impl.sowa:6: nieznana nazwa orders.reports"),
        ("g-bez-nawiasow", "orders.reports.total(4)", "orders.reports.total", "orders.reports.total to funkcja: wywołaj ją"),
        ("g-typ-w-wywolaniu", "orders.reports.total(4)", "orders.reports.total<Int>(4)", "orders.reports.total nie bierze typu w < >"),
        ("g-pole", "orders.reports.total(4)", "orders.reports.Empty.size", "impl/main.impl.sowa:6:"),
    ] {
        out.push((name, nested(&[("impl/main.impl.sowa", &change(NESTED_MAIN, from, to))]), want));
    }
    // Typ i wzorzec to od razu cała nazwa.
    for (name, to, want) in [
        ("g-typ", "r: orders.reports.Raport", "w src/orders/reports nie ma typu Raport (są: Line, Report"),
        ("g-typ-srodek", "r: orders.raports.Report", "w src/orders nie ma typu raports.Report (są: Status"),
    ] {
        out.push((name, nested(&[("src/shop/pages/all.sowa", &change(SHOP_SRC, "r: orders.reports.Report", to))]), want));
    }
    let body = change(SHOP_IMPL, "orders.reports.Empty =>", "orders.Empty =>");
    out.push(("g-wzorzec", nested(&[("impl/shop/pages/all.impl.sowa", &body)]), "w src/orders nie ma typu Empty"));
    let src = change(SHOP_SRC, "fn shown", "type Mine = orders.reports.Empty | Other\n\nfn shown");
    out.push(("g-cudzy-wariant", nested(&[("src/shop/pages/all.sowa", &src)]), "do własnego typu wpisz cały typ orders.reports.Report"));
    // Nazwa z katalogu wyżej nie jest widoczna bez przedrostka.
    let body = change(REPORTS_IMPL, "orders.count(n)", "count(n)");
    let want = "impl/orders/reports/all.impl.sowa:2: nieznana funkcja count; jest orders.count i stock.count";
    out.push(("g-wyzej", nested(&[("impl/orders/reports/all.impl.sowa", &body)]), want));
    out.push(("g-opis", nested(&[("docs/README.md", "# app\n\n{orders.reports.sum}\n")]), "orders.reports.sum"));
    for (name, more, want) in [
        ("g-src", "fn both(n: Int) -> Int\n", "both jest już wprost w src/, więc w katalogu orders/reports/yearly musi nazywać się inaczej"),
        ("g-wariant", "type Mine = Small | Other\ntype Small = Int\n", "Small jest już wprost w src/, więc w katalogu orders/reports/yearly musi nazywać się inaczej"),
    ] {
        out.push((name, nested(&[("src/orders/reports/yearly/all.sowa", &format!("{YEARLY_SRC}\n{more}"))]), want));
    }
    out.push(("g-z-biblioteki", with_library("lib.parts.old.of(1)"), "impl/main.impl.sowa:2:"));
    out
}
