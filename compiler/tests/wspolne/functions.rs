// Projekt z funkcjami, które woła strona, i wyrażenia z wynikami. Te same wyniki mają dać `--target wasm` (wasm.rs)
// i `--target js` (js_module.rs).
#![allow(dead_code)]
use super::*;

const SPEC: &str = r#"type Percent = Int(value >= 0 && value <= 100)

type Line
  name: String
  net: Money(value >= 0)
  note: String | NoValue

type LineError = NoLine

type Car
  constructor: String | NoValue

type Shape = Circle(r: Float) | Empty

type Tree
  value: Int
  children: List<Tree>

fn discount(price: Money(value >= 0), percent: Percent) -> Money(value >= 0)

fn inner(percent: Int) -> Money

fn countdown(n: Int(value >= 0)) -> Int

fn longest(lines: List<Line>) -> Line | NoLine

fn grow(shape: Shape) -> Shape

fn sum(tree: Tree) -> Int

fn counts(words: List<String>) -> Map<String, Int>

fn later(a: Date, b: Date) -> Date

fn page(name: String) -> Html

fn rich() -> Money

fn deep(n: Int) -> Int

fn div(a: Int, b: Int) -> Int

fn size(data: Bytes) -> Int

fn wrap(inner: Html) -> Html

fn by_id(names: Map<Int, String>) -> Int

fn above(lo: Int, hi: Int(value > lo)) -> Int

fn minus(n: Int) -> Int

fn sorted(words: List<String>) -> List<String>

fn maker(car: Car) -> String | NoValue

fn log(text: String, terminal: Terminal) -> Int

fn main(terminal: Terminal)
"#;

const CODE: &str = r#"fn discount(price: Money(value >= 0), percent: Percent) -> Money(value >= 0)
  return round(price * (100 - percent) / 100, 2)

fn inner(percent: Int) -> Money
  return discount(300, percent)

fn countdown(n: Int(value >= 0)) -> Int
  return countdown(n - 1)

fn longest(lines: List<Line>) -> Line | NoLine
  var most = 0
  for line in lines
    if len(line.name) > most
      most = len(line.name)
  for line in lines
    if len(line.name) == most
      return line
  return NoLine

fn grow(shape: Shape) -> Shape
  match shape
    Circle c => return Circle(r: c.r * 2)
    Empty    => return Circle(r: 0.5)

fn sum(tree: Tree) -> Int
  var all = tree.value
  for child in tree.children
    all = all + sum(child)
  return all

fn counts(words: List<String>) -> Map<String, Int>
  var out = empty_map()
  for word in words
    out = put(out, word, (get(out, word) as Int or 0) + 1)
  return out

fn later(a: Date, b: Date) -> Date
  if a > b
    return a
  return b

fn page(name: String) -> Html
  return html"<b>{name}</b>"

fn rich() -> Money
  return 90071992547409.92

fn deep(n: Int) -> Int
  return deep(n + 1) + 1

fn div(a: Int, b: Int) -> Int
  return a / b

fn size(data: Bytes) -> Int
  return len(data)

fn wrap(inner: Html) -> Html
  return html"<p>{inner}</p>"

fn by_id(names: Map<Int, String>) -> Int
  return len(names)

fn above(lo: Int, hi: Int(value > lo)) -> Int
  return hi - lo

fn minus(n: Int) -> Int
  return -n

fn sorted(words: List<String>) -> List<String>
  return sort_by(words, w => w)

fn maker(car: Car) -> String | NoValue
  return car.constructor

fn log(text: String, terminal: Terminal) -> Int
  terminal.write(text)
  return len(text)

fn main(terminal: Terminal)
  terminal.write("main " + to_string(discount(10, 50)) + to_string(private(1)) + "\n")

fn private(n: Int) -> Int
  return n + 1
"#;

pub fn functions_project(name: &str) -> PathBuf {
    files(
        name,
        &[
            ("sowa.toml", "[project]\nname = \"funkcje\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n"),
            ("src/main.sowa", SPEC),
            ("impl/main.impl.sowa", CODE),
            (
                "src/sales/orders.sowa",
                "type Order\n  total: Money\n\ntype Status = Paid(total: Money) | Open\n\nfn total(orders: List<Order>) -> Money\n\n\
                 fn status(order: Order) -> Status\n\nfn label(status: Status) -> String\n",
            ),
            (
                "impl/sales/orders.impl.sowa",
                "fn total(orders: List<Order>) -> Money\n  var all = 0 as Money\n  for o in orders\n    all = all + o.total\n  return all\n\n\
                 fn status(order: Order) -> Status\n  if order.total > 0\n    return Paid(total: order.total)\n  return Open\n\n\
                 fn label(status: Status) -> String\n  return to_string(status)\n",
            ),
            // W sales/old nie ma plików, jest tylko katalog niżej.
            ("src/sales/old/paid/all.sowa", "fn total(orders: List<sales.orders.Order>) -> Money\n"),
            ("impl/sales/old/paid/all.impl.sowa", "fn total(orders: List<sales.orders.Order>) -> Money\n  return sales.orders.total(orders) * 2\n"),
        ],
    )
}

pub const PL: &[(&str, &str)] = &[
    ("app.discount(200, 25)", "150"),
    ("app.discount(19.99, 10)", "17.99"),
    ("app.discount(200, 120)", "Error: błąd programu: discount: parametr percent: 120 nie jest Int(value >= 0 && value <= 100) (warunek) [percent]"),
    ("app.discount(200)", "Error: błąd programu: discount: parametr percent: brak wartości [percent]"),
    ("app.discount('dużo', 1)", "Error: błąd programu: discount: parametr price: to nie jest kwota: \"dużo\" [price]"),
    // Zły argument, który funkcja podała innej funkcji, także sobie, to błąd programu, więc bez nazwy parametru.
    ("app.inner(50)", "150"),
    ("app.inner(200)", "Error: błąd programu: discount: parametr percent: 200 nie jest Percent"),
    ("app.countdown(3)", "Error: błąd programu: countdown: parametr n: -1 nie jest Int(value >= 0) (warunek)"),
    ("app.countdown(-1)", "Error: błąd programu: countdown: parametr n: -1 nie jest Int(value >= 0) (warunek) [n]"),
    ("app.longest([{ name: 'a', net: -1 }])", "Error: błąd programu: longest: parametr lines: -1.00 nie jest Money(value >= 0) (warunek) [lines]"),
    ("app.longest([{ name: 'a', net: 1, note: null }, { name: 'żółw\\r\\n', net: 2.5, note: 'x' }])", r#"{"name":"żółw\r\n","net":2.5,"note":"x"}"#),
    ("app.longest([{ name: 'a', net: 1 }])", r#"{"name":"a","net":1,"note":null}"#),
    ("app.longest([])", "\"NoLine\""),
    ("app.sum({ value: 1, children: [{ value: 2, children: [] }, { value: 3, children: [] }] })", "6"),
    ("app.later('2027-01-01', '2026-12-31')", "\"2027-01-01\""),
    ("app.page('<i>')", "\"<b>&lt;i&gt;</b>\""),
    ("app.sales.orders.total([{ total: 1.1 }, { total: 2.2 }])", "3.3"),
    ("[app.sales.old.paid.all.total([{ total: 1.1 }]), Object.keys(app.sales).join(), Object.keys(app.sales.orders).join()]", r#"[2.2,"old,orders","label,status,total"]"#),
    ("app.rich()", "Error: błąd programu: kwota 90071992547409.92 jest za duża dla JavaScriptu"),
    // Po przerwanym programie następne wywołanie działa.
    ("app.deep(0)", "Error: błąd programu: zbyt głęboka rekurencja"),
    ("app.div(7, 2)", "3"),
    ("app.div(7, 0)", "Error: błąd programu: dzielenie przez zero"),
    ("app.div(7, 2)", "3"),
    ("[app.above(1, 3), Object.is(app.minus(0), 0)]", "[2,true]"),
    ("app.above(3, 3)", "Error: błąd programu: above: parametr hi: 3 nie jest Int(value > lo) (warunek) [hi]"),
    // Kolejność znaków, a nie ich zapisu w JavaScripcie, gdzie 🦉 to D83E DD89.
    ("app.sorted(['🦉', '\\uE000', 'ż', 'z', 'zz', ''])", "[\"\",\"z\",\"zz\",\"ż\",\"\u{e000}\",\"🦉\"]"),
    // Pole o nazwie, którą ma każdy obiekt w JavaScripcie.
    ("[app.maker({}), app.maker({ constructor: 'Syrena' })]", "[null,\"Syrena\"]"),
    ("app.sum({ value: 1 })", "Error: błąd programu: sum: parametr tree: Tree: brak pola children [tree]"),
    ("[app.sales.orders.status({ total: 1.1 }), app.sales.orders.status({ total: 0 })]", r#"[{"$v":"Paid","total":1.1},"Open"]"#),
    ("[app.sales.orders.label({ $v: 'Paid', total: 2 }), app.sales.orders.label('Open')]", r#"["Paid(total: 2.00)","Open"]"#),
];

pub const EN: &[(&str, &str)] = &[
    ("app.discount(200, 120)", "Error: program error: discount: parameter percent: 120 is not Int(value >= 0 && value <= 100) (condition) [percent]"),
    ("app.discount(200)", "Error: program error: discount: parameter percent: no value [percent]"),
    ("app.rich()", "Error: program error: the amount 90071992547409.92 is too large for JavaScript"),
    ("app.deep(0)", "Error: program error: recursion is too deep"),
    ("app.div(7, 0)", "Error: program error: division by zero"),
];

// Wyrażenia w JavaScripcie, w których `app` to program albo moduł z `file` z katalogu .sowa. Linia to wynik
// w JSON-ie albo wyjątek.
pub fn calls(dir: &Path, file: &str, lang: &str, all: &[(&str, &str)]) {
    let mut c = Command::new("node");
    c.env("SOWA_LANG", lang);
    c.arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/wspolne/funkcje.mjs")).arg(dir.join(".sowa").join(file)).args(all.iter().map(|x| x.0));
    let o = run(c, b"");
    assert_eq!(o.code, Some(0), "{}{}", o.text(), o.stderr);
    let text = o.text();
    let got: Vec<&str> = text.lines().collect();
    assert_eq!(got, all.iter().map(|x| x.1).collect::<Vec<_>>());
}
