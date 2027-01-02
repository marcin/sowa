// Warunki w typach przy wywołaniach, polach rekordów i wynikach. Gdy wartość na pewno nie spełnia warunku,
// sowa check zgłasza błąd, a gdy tego nie wiadomo, uwagę. Oznacza je koniec linii: `// błąd: fragment`
// i `// uwaga: fragment`, a linia bez oznaczenia nie może mieć ani jednego, ani drugiego. Uwag o nieużywanych
// nazwach test nie liczy. Za złamanym warunkiem program się kończy, więc każdy błąd ma tu osobną funkcję.
mod wspolne;
use wspolne::*;

const TOML: &str = "[project]\nname = \"warunki\"\n\n[resources]\nterminal = { type = \"Terminal\" }\nrandom = { type = \"Random\" }\n";
const MAIN: &str = "fn main(terminal: Terminal, random: Random)\n";
const TYPES: &str = "
type Percent = Int(value >= 0 && value <= 100)
type Status = Issued | Paid
type Line
  quantity: Int(value > 0)
  name: String
type Invoice
  status: Status
  number: Int

fn discount(price: Money(value >= 0), pct: Percent) -> Money(value >= 0 && value <= price)
  return price * (100 - pct) / 100

fn pay(invoice: Invoice(value.status == Issued)) -> Invoice(value.status == Paid)
  return invoice with status: Paid

fn first(xs: List<Int>(len(value) > 0)) -> Int
  return at(xs, 0)

type Half = Float(value >= 0.5)
type Code = String(matches(value, \"[0-9]+\"))

fn above(x: Half) -> Float
  return x

fn code(c: Code) -> String
  return c

fn between(low: Int, high: Int(value >= low)) -> Int
  return high - low

fn naturals(xs: List<Int(value >= 0)>(len(value) > 0)) -> Int
  return len(xs)
";

fn check(name: &str, program: &str) {
    let text = format!("{}  terminal.write(\"\")\n{}{}", MAIN, TYPES, program);
    let dir = files(name, &[("sowa.toml", TOML), ("src/main.sowa", MAIN), ("impl/main.impl.sowa", &text)]);
    let out = sowa(&dir, &["check"], b"");
    let mut wrong = vec![];
    for (i, line) in text.lines().enumerate() {
        for kind in ["błąd", "uwaga"] {
            let want = line.split_once(&format!("// {}: ", kind)).map(|(_, mark)| mark);
            let head = format!("{}: impl/main.impl.sowa:{}: ", kind, i + 1);
            let got: Vec<&str> = out.stderr.lines().filter_map(|l| l.strip_prefix(&head)).filter(|m| !m.ends_with(" nie jest używane")).collect();
            if got.len() != want.iter().count() || want.is_some_and(|w| !got[0].contains(w)) {
                wrong.push(format!("{}: {}\n    jest {}: {:?}", i + 1, line.trim(), kind, got));
            }
        }
    }
    assert!(wrong.is_empty(), "{}:\n{}\n{}", name, wrong.join("\n"), out.stderr);
    let code = program.contains("// błąd: ") as i32;
    assert_eq!(out.code, Some(code), "{}: {}", name, out.stderr);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn zlamany_warunek_to_blad() {
    check(
        "warunki-bledy",
        "
fn number() -> Money
  return discount(200, 150)  // błąd: discount ma parametr pct: Percent, a 150 nigdy nie pasuje

fn named() -> Money
  return discount(pct: 5, price: -1)  // błąd: discount ma parametr price: Money(value >= 0), a -1 nigdy nie pasuje

fn earlier() -> Int
  return between(5, 4)  // błąd: between ma parametr high: Int(value >= low), a 4 nigdy nie pasuje

fn in_lambda(xs: List<Money(value >= 0)>) -> List<Money>
  return xs.map(x => discount(x, 101))  // błąd: discount ma parametr pct: Percent, a 101 nigdy nie pasuje

fn constant() -> Float
  return above(-0.5)  // błąd: above ma parametr x: Half, a -0.5 nigdy nie pasuje

fn letters() -> String
  return code(\"abc\")  // błąd: code ma parametr c: Code, a \"abc\" nigdy nie pasuje

fn in_variable(xs: List<Money(value >= 0)>) -> List<Money>
  cut = x => discount(1, 200)  // błąd: discount ma parametr pct: Percent, a 200 nigdy nie pasuje
  return xs.map(cut)

fn in_loop(xs: List<Money(value >= 0)>) -> Money
  var sum = discount(0, 0)
  for x in xs
    sum = sum + discount(x, 0 - 1)  // błąd: discount ma parametr pct: Percent, a 0 - 1 nigdy nie pasuje
  return sum

fn narrowed(n: Int) -> Money
  if n > 100
    return discount(1, n)  // błąd: a n nigdy nie pasuje
  return 0

fn counted(xs: List<Int>) -> Int
  var i = 101
  for x in xs
    a = discount(1, i)  // błąd: a i nigdy nie pasuje
    i = i + 1
  return i

fn field() -> Line
  return Line(quantity: 0, name: \"a\")  // błąd: Line ma pole quantity: Int(value > 0), a 0 nigdy nie pasuje

fn changed(line: Line) -> Line
  return line with quantity: -2  // błąd: Line ma pole quantity: Int(value > 0), a -2 nigdy nie pasuje

fn paid(invoice: Invoice(value.status == Paid)) -> Invoice
  return pay(invoice)  // błąd: pay ma parametr invoice: Invoice(value.status == Issued), a invoice nigdy nie pasuje

fn empty() -> Int
  return first([])  // błąd: first ma parametr xs: List<Int>(len(value) > 0), a [] nigdy nie pasuje

fn result(price: Money(value >= 0)) -> Money(value <= price)
  return price + 1  // błąd: result ma wynik Money(value <= price), a to, co tu zwraca, nigdy nie pasuje
",
    );
}

#[test]
fn brak_pewnosci_to_uwaga() {
    check(
        "warunki-uwagi",
        "
fn calls(n: Int, xs: List<Int>, invoice: Invoice) -> Money
  a = discount(200, n)  // uwaga: discount ma parametr pct: Percent, a nie wiadomo, czy n pasuje
  b = first(xs)  // uwaga: a nie wiadomo, czy xs pasuje
  c = pay(invoice)  // uwaga: a nie wiadomo, czy invoice pasuje
  d = Line(quantity: n, name: \"a\")  // uwaga: Line ma pole quantity: Int(value > 0), a nie wiadomo, czy n pasuje
  return a

// 0.1 + 0.2 to trochę więcej niż 0.3, ale tego solver nie liczy.
fn floats(x: Float, s: String) -> String
  a = above(x)  // uwaga: above ma parametr x: Half, a nie wiadomo, czy x pasuje
  b = above(0.1 + 0.2)  // uwaga: a nie wiadomo, czy 0.1 + 0.2 pasuje
  return code(s)  // uwaga: code ma parametr c: Code, a nie wiadomo, czy s pasuje

fn in_variable(xs: List<Int>) -> List<Money>
  cut = x => discount(1, x)  // uwaga: a nie wiadomo, czy x pasuje
  return xs.map(cut)

fn half(n: Int) -> Money
  if n <= 100
    return discount(200, n)  // uwaga: a nie wiadomo, czy n pasuje
  return 0

// Zależy od n, więc nie jest to błąd na pewno.
fn depends(n: Int) -> Money
  var pct = 150
  if n > 0
    pct = 5
  return discount(1, pct)  // uwaga: a nie wiadomo, czy pct pasuje

fn grows(xs: List<Int>) -> Int
  var i = 0
  for x in xs
    a = discount(1, i)  // uwaga: a nie wiadomo, czy i pasuje
    i = i + 1
  return i

fn wider(xs: List<Int(value >= -1)>(len(value) > 0), ys: List<Int(value >= 0)>) -> Int
  a = naturals(xs)  // uwaga: naturals ma parametr xs: List<Int(value >= 0)>(len(value) > 0), a nie wiadomo, czy xs pasuje
  return naturals(ys)  // uwaga: a nie wiadomo, czy ys pasuje
",
    );
}

#[test]
fn spelniony_warunek_nic_nie_zglasza() {
    check(
        "warunki-dobre",
        "
fn checked(n: Int, invoice: Invoice) -> Money | Paid
  pct = n as Percent or return Paid
  a = discount(200, pct)
  if n >= 0 && n <= 100
    b = discount(200, n)
  unpaid = invoice as Invoice(value.status == Issued) or return Paid
  c = pay(unpaid)
  d = pay(invoice with status: Issued)
  return a

fn constants(x: Float, s: String) -> String
  a = above(0.7) + above(1) + above(0.5) + above(1500.25)
  if x >= 0.5
    b = above(x)
  if matches(s, \"[0-9]+\")
    return code(s)
  return code(\"123\")

fn counted(low: Int, xs: List<Int>) -> Money
  var sum = discount(1, 0)
  var i = 0
  while i < 100
    sum = sum + discount(1, i)
    i = i + 1
  var left = 100
  while left > 0
    sum = sum + discount(1, left)
    left = left - 1
  a = between(low, low + 1)
  b = first([1] + xs)
  return sum

// Typ pustego słownika i pustej listy jest znany od pierwszej wartości, a replace_at nie zmienia długości.
fn collected(xs: List<Int>) -> Int
  var counts = empty_map()
  var big = []
  for x in xs
    counts = counted_in(counts, x)
    if x > 5
      big = big + [x]
  var three = [1, 2, 3]
  for x in xs
    if x >= 0 && x < 3
      three = replace_at(three, x, 0)
  return first(three) + all_big(big) + len(counts)

fn counted_in(counts: Map<Int, Int(value > 0)>, x: Int) -> Map<Int, Int(value > 0)>
  return put(counts, x, 1)

fn all_big(xs: List<Int>) -> Int
  return len(xs)

fn drawn(random: Random) -> Money
  return discount(1, random.int(1, 100)) + discount(1, random.int(max: 7, min: 3))

// Każdy element pasuje do szerszego warunku, a długość jest ta sama.
fn narrower(n: Int, xs: List<Int(value >= 0 && value < n)>(len(value) > 0), ys: List<Int(value > 5)>(len(value) > 1)) -> Int
  return naturals(xs) + naturals(ys)

// Do tego miejsca program nie dochodzi.
fn never(n: Int(value > 0)) -> Money
  if n < 0
    return discount(1, 150)
  return 0
",
    );
}

// Wariant ma te same reguły co rekord. Przy kilku wariantach liczy się każdy, który ma to pole.
#[test]
fn with_na_wariancie() {
    check(
        "warunki-warianty",
        "
type Payment = Free | Card(amount: Int(value > 0), note: String) | Refund(amount: Int(value < 0))
type Mixed = First(v: Int(value > 0)) | Second(v: String) | Third(v: Int)
type Mixed3 = A(v: Int(value > 0)) | B(v: Int(value > 1)) | C(v: Int)

fn one(x: Card) -> Card
  return x with amount: -1  // błąd: Card ma pole amount: Int(value > 0), a -1 nigdy nie pasuje

fn made() -> Card
  return Card(amount: 5, note: \"a\") with amount: 0  // błąd: Card ma pole amount: Int(value > 0), a 0 nigdy nie pasuje

fn matched(x: Payment) -> Payment
  match x
    Card c => return c with amount: -1  // błąd: Card ma pole amount: Int(value > 0), a -1 nigdy nie pasuje
    _ => return x

fn after_as(x: Payment) -> Payment
  c = x as Card or return x
  return c with amount: 0  // błąd: Card ma pole amount: Int(value > 0), a 0 nigdy nie pasuje

fn after_is(x: Payment) -> Payment
  if x is Refund
    return x with amount: 1  // błąd: Refund ma pole amount: Int(value < 0), a 1 nigdy nie pasuje
  return x

fn none_fits(x: Payment) -> Payment
  return x with amount: 0  // błąd: Card ma pole amount: Int(value > 0), a 0 nigdy nie pasuje

fn in_lambda(xs: List<Payment>) -> List<Payment>
  return xs.map(x => x with amount: 0)  // błąd: Card ma pole amount: Int(value > 0), a 0 nigdy nie pasuje

// Oba pola ma tylko Card.
fn both_fields(x: Payment) -> Payment
  return x with amount: -1, note: \"a\"  // błąd: Card ma pole amount: Int(value > 0), a -1 nigdy nie pasuje

fn other_type(x: First | Second) -> Mixed
  return x with v: -1  // błąd: First ma pole v: Int(value > 0), a -1 nigdy nie pasuje

fn record(x: Line | NoValue) -> Line | NoValue
  return x with quantity: 0  // błąd: Line ma pole quantity: Int(value > 0), a 0 nigdy nie pasuje

fn some_fit(x: Payment, n: Int) -> Payment
  a = x with amount: 5  // uwaga: Refund ma pole amount: Int(value < 0), a nie wiadomo, czy 5 pasuje
  return x with amount: n  // uwaga: Card ma pole amount: Int(value > 0), a nie wiadomo, czy n pasuje

// Second i Third nie mają warunku, więc ta sama wartość może być dobra.
fn free_text(x: Mixed) -> Mixed
  return x with v: \"a\"  // uwaga: First ma pole v: Int(value > 0), a nie wiadomo, czy \"a\" pasuje

fn free_number(x: Mixed) -> Mixed
  return x with v: -1  // uwaga: First ma pole v: Int(value > 0), a nie wiadomo, czy -1 pasuje

fn only_first(x: Mixed) -> Mixed
  if x is Second || x is Third
    return x
  return x with v: -1  // błąd: First ma pole v: Int(value > 0), a -1 nigdy nie pasuje

fn paths(c: Bool) -> Mixed
  var x = First(v: 1) as Mixed
  if c
    x = Third(v: 1)
  return x with v: -1  // uwaga: First ma pole v: Int(value > 0), a nie wiadomo, czy -1 pasuje

// Po `if` zostają A i B, a -1 nie pasuje do żadnego.
fn excluded(x: Mixed3) -> Mixed3
  if x is C
    return x
  return x with v: -1  // błąd: A ma pole v: Int(value > 0), a -1 nigdy nie pasuje

// Uwaga mówi o wariancie, do którego wynik funkcji nie pasuje.
fn five() -> Int
  return 5

fn from_call(x: Payment) -> Payment
  return x with amount: five()  // uwaga: Refund ma pole amount: Int(value < 0), a nie wiadomo, czy five() pasuje

// O wartości po with na kilku wariantach nie wiadomo, którym jest wariantem.
fn unknown_path(x: Payment, c: Bool) -> Payment
  var y = Refund(amount: -1) as Payment
  if c
    y = x with note: \"a\"
  return y with amount: 5  // uwaga: Refund ma pole amount: Int(value < 0), a nie wiadomo, czy 5 pasuje

fn fine(x: Payment, n: Int) -> Payment
  a = x with note: \"b\"
  b = x with amount: 5, note: \"a\"
  if x is Card
    return x with amount: 7
  if x is Free || n >= 0
    return x
  return x with amount: n
",
    );
}

// Gdy ścieżek jest za dużo, uwaga jest jedna na funkcję, a warunku pilnuje program.
#[test]
fn za_duzo_sciezek() {
    let ifs: String = (2..16).map(|i| format!("  if n % {} == 0\n    s = s * 2 + {}\n", i, i)).collect();
    let head = "fn many(n: Int) -> Money  // uwaga: many: za dużo przypadków do sprawdzenia, więc warunków w typach pilnuje tu dopiero program";
    check("warunki-sciezki", &format!("\n{}\n  var s = 0\n{}  return discount(1, s)\n", head, ifs));
}

// Funkcję z biblioteki sprawdza wywołanie w aplikacji, a kod biblioteki dopiero sowa check w jej katalogu.
// Testów w tests/ check nie ocenia: mogą wołać funkcję ze złą wartością celowo.
#[test]
fn biblioteka_i_testy() {
    const SPEC: &str = "type Percent = Int(value >= 0 && value <= 100)\n\nfn cut(pct: Percent) -> Int\nfn bad() -> Int\n";
    const IMPL: &str = "fn cut(pct: Percent) -> Int\n  return 100 - pct\n\nfn bad() -> Int\n  return cut(150)\n";
    let app = "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n\n[libraries]\nlib = { path = \"../lib\" }\n";
    let dir = files(
        "warunki-biblioteka",
        &[
            ("lib/sowa.toml", "[project]\nname = \"lib\"\n"),
            ("lib/src/lib.sowa", SPEC),
            ("lib/impl/lib.impl.sowa", IMPL),
            ("app/sowa.toml", app),
            ("app/src/main.sowa", "fn main(terminal: Terminal)\n"),
            ("app/impl/main.impl.sowa", "fn main(terminal: Terminal)\n  n = len(terminal.args())\n  terminal.write(to_string(lib.cut(n)))\n"),
            ("app/tests/main.test.sowa", "fn wrong() -> Int\n  return lib.cut(150)\n"),
        ],
    );
    let out = sowa(&dir.join("lib"), &["check"], b"");
    let want = "błąd: impl/lib.impl.sowa:5: cut ma parametr pct: Percent, a 150 nigdy nie pasuje\nlib: 1 błąd\n";
    assert_eq!((out.code, &out.stderr[..]), (Some(1), want));
    let out = sowa(&dir.join("app"), &["check"], b"");
    let want = "uwaga: impl/main.impl.sowa:3: lib.cut ma parametr pct: lib.Percent, a nie wiadomo, czy n pasuje\n";
    assert_eq!((out.code, &out.stderr[..]), (Some(0), want));
    std::fs::remove_dir_all(dir).unwrap();
}

// Warunek w typie parametru widzi tylko wcześniejsze parametry, a wartość swojego to value.
#[test]
fn nazwa_parametru_w_jego_warunku() {
    check(
        "warunki-nazwa",
        "
fn own(pct: Int(pct >= 0)) -> Int  // błąd: nieznana nazwa pct; w typie parametru jego wartość nazywa się `value`
  return pct

fn later(low: Int(value <= high), high: Int) -> Int  // błąd: nieznana nazwa high
  return high - low

fn other(pct: Int(value >= 0), more: Int(value >= pct)) -> Int
  return more - pct
",
    );
}

// Gdy w warunku widać też parametr albo zmienną value, nie wiadomo, o którą wartość chodzi.
// Nie ma tego problemu z polem, z typem samego parametru i z typem, który stoi w przypisaniu zmiennej.
#[test]
fn druga_nazwa_value() {
    check(
        "warunki-value",
        "
type Small = Int(value <= 9)
type Span
  value: Int(value >= 0)
  top: Int(value > 3)

fn own(value: Int(value >= 0), n: Small) -> Small
  return 1

fn result(value: Int) -> Int(value >= 0)  // błąd: w warunku typu `value` to sprawdzana wartość; drugie `value` nazwij inaczej
  return 1

fn second(value: Int, x: Int(value <= 9)) -> Int  // błąd: w warunku typu `value` to sprawdzana wartość
  return x

fn local(n: Int) -> Int
  value = n + 1
  small = n as Int(value > 2) or 3  // błąd: w warunku typu `value` to sprawdzana wartość
  return small + value

fn fine(n: Int) -> Int
  value = n as Int(value > 2) or 3
  return value

fn type_name(value: Int) -> Small | NoValue
  return value as Small or return NoValue
",
    );
}

// Sprawdzana wartość nazywa się tylko value, więc warunek z własną nazwą to błąd z gotową poprawką.
#[test]
fn wlasna_nazwa_w_warunku() {
    let spec = format!("{}\ntype Even = Int(\n  n => n % 2 == 0)\n", MAIN);
    let dir = files("warunki-wlasna-nazwa", &[("sowa.toml", TOML), ("src/main.sowa", &spec), ("impl/main.impl.sowa", &format!("{}  terminal.write(\"\")\n", MAIN))]);
    for (lang, want) in [
        ("en", "error: src/main.sowa:4: a type condition has no name of its own: remove `n =>` and call the checked value `value`\n"),
        ("pl", "błąd: src/main.sowa:4: warunek typu nie ma własnej nazwy: usuń `n =>`, a sprawdzaną wartość nazwij `value`\n"),
    ] {
        let out = sowa(&dir, &["check", "--lang", lang], b"");
        assert_eq!(out.code, Some(1), "{}", out.stderr);
        assert!(out.stderr.contains(want), "{}", out.stderr);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Sprawdzana wartość nazywała się kiedyś α. W tekście i w komentarzu to zwykła litera.
#[test]
fn alfa_to_blad() {
    let code = format!("{}  // α\n  terminal.write(\"α\")\n", MAIN);
    let dir = files("warunki-alfa", &[("sowa.toml", TOML), ("src/main.sowa", MAIN), ("impl/main.impl.sowa", &code)]);
    let out = sowa(&dir, &["run"], b"");
    assert!(out.code == Some(0) && out.stdout == "α".as_bytes(), "{}", out.stderr);
    std::fs::write(dir.join("src/main.sowa"), format!("type Percent = Int(α >= 0 && α <= 100)\n\n{}", MAIN)).unwrap();
    for (lang, want) in [("en", "error: src/main.sowa:1: write `value` instead of `α`\n"), ("pl", "błąd: src/main.sowa:1: zamiast `α` napisz `value`\n")] {
        let out = sowa(&dir, &["check", "--lang", lang], b"");
        assert_eq!(out.code, Some(1), "{}", out.stderr);
        assert!(out.stderr.contains(want), "{}", out.stderr);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Błędu w miejscu, do którego program może dojść, pilnuje też sam program.
#[test]
fn program_tez_pilnuje_warunku() {
    let text = format!("{}  terminal.write(to_string(discount(200, len(terminal.args()) + 150)))\n{}", MAIN, TYPES);
    let dir = files("warunki-run", &[("sowa.toml", TOML), ("src/main.sowa", MAIN), ("impl/main.impl.sowa", &text)]);
    let out = sowa(&dir, &["check"], b"");
    assert!(out.code == Some(1) && out.stderr.contains("warunki: 1 błąd"), "{}", out.stderr);
    let out = sowa(&dir, &["run"], b"");
    assert!(out.code != Some(0) && out.stderr.contains("discount: parametr pct"), "{}", out.stderr);
    std::fs::remove_dir_all(dir).unwrap();
}

// Typ może zawierać sam siebie: przez listę, przez mapę, przez inny typ i jako pole rekordu.
#[test]
fn typ_zawiera_sam_siebie() {
    check(
        "warunki-rekurencja",
        "
type Tree = Int | List<Tree>
type Bush = Int | List<Bush>
type Sized = Int(value >= 0) | List<Sized>
type Data = String | Map<String, Data> | List<Rows>
type Rows = List<Data> | Int(value > 0)
type Json = NoValue | Bool | Int | Money | String | Map<String, Json> | List<Json>
type Even = Int | List<Odd>
type Odd = String | List<Even>
type Node
  size: Int(value >= 0)
  children: List<Node>
  next: Node | NoValue

fn same(t: Tree) -> Tree
  return t

fn other(t: Tree) -> Bush
  return t

fn deep(t: List<Tree>) -> List<Bush>
  return t

fn total(t: Tree) -> Int
  match t
    Int n => return n
    List xs =>
      var sum = 0
      for x in xs
        sum = sum + total(x)
      return sum

fn kept(t: Sized) -> Sized
  return t

fn leaf(n: Int(value >= 0)) -> Sized
  return n

fn list(n: Int(value >= 0)) -> Sized
  return [n, [n, 1]]

fn negative() -> Sized
  return -1  // błąd: negative ma wynik Sized, a to, co tu zwraca, nigdy nie pasuje

fn unknown(n: Int) -> Sized
  return kept(n)  // uwaga: kept ma parametr t: Sized, a nie wiadomo, czy n pasuje

fn broken() -> Sized
  return kept(-2)  // błąd: kept ma parametr t: Sized, a -2 nigdy nie pasuje

fn inside(n: Int) -> Sized
  return kept([n])  // uwaga: kept ma parametr t: Sized, a nie wiadomo, czy [n] pasuje

fn rows(d: Data) -> List<Rows>
  return [[d]]

fn json(x: Json) -> Json
  match x
    List xs => return xs + [x]
    Map m => return put(m, \"b\", x)
    _ => return [x, 1, [x, \"a\"], put(empty_map(), \"b\", x)]

fn even(x: Even) -> Odd
  return [x, [\"a\", [x]]]

fn added(a: List<Json>, b: List<Json>, c: List<Even>) -> Int
  return len(a + b) + len(c + c)

fn size(n: Node) -> Int
  var sum = n.size
  for c in n.children
    sum = sum + size(c)
  return sum

fn node(size: Int(value >= 0)) -> Node
  return Node(size: size, children: [Node(size: 1, children: [], next: NoValue)], next: NoValue)

fn wrong(n: Node) -> Node
  return n with size: -1  // błąd: Node ma pole size: Int(value >= 0), a -1 nigdy nie pasuje
",
    );
}
