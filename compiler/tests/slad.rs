// Błąd w `sowa run`: gdzie, co, z jakimi danymi i jaką drogą. Gotowy program podaje samą treść.
mod wspolne;
use std::path::PathBuf;
use std::process::Command;
use wspolne::serwer::*;
use wspolne::*;

const SRC: &str = "type Price = Money(value >= 0)
type Item
  name: String
  price: Price
  count: Int
type Kind = Small | Large(size: Int)

fn main(terminal: Terminal)
fn half(n: Int(value > 0)) -> Int
fn after_discount(price: Price, off: Money) -> Money(value >= 0)
fn total(item: Item) -> Money
";

const IMPL: &str = r#"fn half(n: Int(value > 0)) -> Int
  return n / 2

fn div(a: Int, b: Int) -> Int
  return a % b

fn down(n: Int, d: Int) -> Int
  if n == 0
    return 1 % d
  return down(n - 1, d) + 1

fn even(n: Int, d: Int) -> Int
  if n == 0
    return div(1, d)
  return odd(n - 1, d) + 1

fn odd(n: Int, d: Int) -> Int
  return even(n - 1, d) + 1

fn pick(kind: Kind, d: Int) -> Int
  match kind
    Small => return 1
    Large l =>
      return l.size % d

fn first(xs: List<Int>, d: Int) -> Int
  for x in xs
    if x > 2
      y = x % d
      return y
  return 0

fn halves(xs: List<Int>, d: Int) -> List<Int>
  return xs.map(x => (x + 1) % d)

fn long(xs: List<Int>, t: String) -> Int
  return len(xs) % (len(t) - len(t))

fn after_discount(price: Price, off: Money) -> Money(value >= 0)
  return price - off

fn total(item: Item) -> Money
  name = item.name
  return item.price / (item.count - len(name))

fn read(terminal: Terminal, d: Int) -> Int
  text = terminal.read()
  return len(text) % d

fn main(terminal: Terminal)
  match terminal.args()
    ["param"] => terminal.write(to_string(half(0 - 4)))
    ["result"] => terminal.write(to_string(after_discount(10, 12.50)))
    ["down"] => terminal.write(to_string(down(100, 0)))
    ["odd"] => terminal.write(to_string(odd(21, 0)))
    ["deep"] => terminal.write(to_string(down(100000000, 1)))
    ["pick"] => terminal.write(to_string(pick(Large(size: 3), 0)))
    ["first"] => terminal.write(to_string(first([1, 2, 3], 0)))
    ["halves"] => terminal.write(to_string(len(halves([1, 2, 3], 0))))
    ["total"] => terminal.write(to_string(total(Item(name: "a", price: 2.50, count: 1))))
    ["or"] => terminal.write(to_string(parse_int("x") as Int or div(1, 0)))
    ["read"] => terminal.write(to_string(read(terminal, 0)))
    ["long"] =>
      var xs = [1]
      var t = "ąę"
      while len(xs) < 4000
        xs = xs + xs
        t = t + t
      terminal.write(to_string(long(xs, t)))
    _ => terminal.write("?\n")
"#;

const TOML: &str = "[project]\nname = \"slad\"\n";

fn program(name: &str) -> PathBuf {
    files(name, &[("sowa.toml", TOML), ("src/main.sowa", SRC), ("impl/main.impl.sowa", IMPL)])
}

// Numer wiersza w impl/main.impl.sowa, w którym jest `code`.
fn line(code: &str) -> usize {
    let all: Vec<usize> = IMPL.lines().enumerate().filter(|(_, l)| l.contains(code)).map(|(i, _)| i + 1).collect();
    assert_eq!(all.len(), 1, "{}: {:?}", code, all);
    all[0]
}

fn err(dir: &PathBuf, arg: &str) -> String {
    let o = sowa_args(dir, &["run"], &[arg], b"abc");
    assert_eq!((o.code, o.text().as_str()), (Some(1), ""), "{}: {}", arg, o.stderr);
    o.stderr
}

#[test]
fn miejsce_dane_i_droga() {
    let dir = program("slad-program");
    let zero = |n: usize| format!("reszta z dzielenia tylko dla Int: {} % 0", n);
    // (argument, treść, wiersz z błędem, funkcja z danymi, droga przed main).
    for (arg, what, code, call, way) in [
        ("result", "after_discount: wynik: -2.50 nie jest Money(value >= 0) (warunek)".into(), "fn after_discount", "after_discount(price = 10.00, off = 12.50)", ""),
        ("down", zero(1), "return 1 % d", "down(n = 0, d = 0)", "down return_down 100"),
        ("pick", zero(3), "return l.size % d", "pick(kind = Large(size: 3), d = 0)", ""),
        ("first", zero(3), "y = x % d", "first(xs = [1, 2, 3], d = 0)", ""),
        ("total", "dzielenie przez zero".into(), "return item.price", "total(item = Item(name: \"a\", price: 2.50, count: 1))", ""),
        ("or", zero(1), "return a % b", "div(a = 1, b = 0)", ""),
        // Uprawnienie nie jest daną.
        ("read", zero(3), "return len(text) % d", "read(terminal, d = 0)", ""),
        // Lista poszła dalej do map, więc już jej nie ma.
        ("halves", zero(2), "return xs.map", "halves(xs = (wartość już zużyta), d = 0)", ""),
    ] {
        let at = line(code);
        let mut want = format!("BŁĄD impl/main.impl.sowa:{}: {}\n    {}\n    {}\n", at, what, IMPL.lines().nth(at - 1).unwrap().trim(), call);
        if !way.is_empty() {
            want += &format!("    z down, impl/main.impl.sowa:{} (100 razy)\n", line("return down(n - 1, d) + 1"));
        }
        want += &format!("    z main, impl/main.impl.sowa:{}\n", line(&format!("[\"{}\"]", arg)));
        assert_eq!(err(&dir, arg), want, "{}", arg);
    }
    // Zły argument to błąd wołającego, więc miejscem jest wywołanie.
    let at = line("[\"param\"]");
    let want = format!(
        "BŁĄD impl/main.impl.sowa:{}: half: parametr n: -4 nie jest Int(value > 0) (warunek)\n    {}\n    main(terminal)\n",
        at,
        IMPL.lines().nth(at - 1).unwrap().trim()
    );
    assert_eq!(err(&dir, "param"), want);
    std::fs::remove_dir_all(dir).unwrap();
}

// Długa droga i długie dane nie zalewają ekranu.
#[test]
fn opis_jest_krotki() {
    let dir = program("slad-krotki");
    // even i odd na zmianę, więc wywołania się nie sklejają: zostaje początek drogi i jej koniec z main.
    let odd = err(&dir, "odd");
    let lines: Vec<&str> = odd.lines().collect();
    assert_eq!(lines[2], "    div(a = 1, b = 0)", "{}", odd);
    assert!(lines.len() == 19 && odd.contains("    … (pominięte wywołania: "), "{}", odd);
    assert_eq!(lines[lines.len() - 1], format!("    z main, impl/main.impl.sowa:{}", line("[\"odd\"]")), "{}", odd);
    // Głębokość stosu zależy od komputera, ale jest jeden wiersz na wszystkie wywołania.
    let deep = err(&dir, "deep");
    let at = line("return down(n - 1, d) + 1");
    assert!(deep.starts_with(&format!("BŁĄD impl/main.impl.sowa:{}: zbyt głęboka rekurencja\n", at)), "{}", deep);
    assert!(deep.lines().count() == 5 && deep.contains(&format!("    z down, impl/main.impl.sowa:{} (", at)), "{}", deep);
    let long = err(&dir, "long");
    let call = long.lines().nth(2).unwrap();
    assert!(call.starts_with("    long(xs = [1, 1, 1, ") && call.contains("…") && call.contains(", t = \"ąęąę"), "{}", long);
    assert!(call.chars().count() < 700, "{}", long);
    std::fs::remove_dir_all(dir).unwrap();
}

// Program z `sowa build` i z `--release` działa u innych, więc nie pokazuje danych.
#[test]
fn gotowy_program_podaje_sama_tresc() {
    let dir = program("slad-gotowy");
    let exes = build(&dir);
    for arg in ["param", "result", "down", "odd", "pick", "first", "total", "or", "read"] {
        let fast = sowa_args(&dir, &["run"], &[arg], b"abc");
        assert!(fast.stderr.starts_with("BŁĄD impl/main.impl.sowa:"), "{}: {}", arg, fast.stderr);
        for exe in &exes {
            let mut c = Command::new(exe);
            c.arg(arg);
            let o = run(c, b"abc");
            assert!(o.stderr.starts_with("błąd programu: ") && o.stderr.lines().count() == 1, "{}: {}", arg, o.stderr);
            same(arg, &fast, &o);
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Serwer odpowiada 500 i działa dalej, a opis trafia na stderr. Części adresu po `?` w nim nie ma, bo bywają tam
// hasła i kody.
#[test]
fn blad_w_serwerze() {
    let toml = "[project]\nname = \"slad\"\n\n[resources]\nweb = { type = \"Server\", listen = \"127.0.0.1:0\" }\n";
    let src = "type Request
  method: Method
  path: String
  query: String
  body: String

type Order
  name: String
  prices: List<Money>

type Response = Ok(body: String) | BadRequest(body: String)

fn main(web: Server)
fn average(order: Order) -> Money
";
    let code = "fn average(order: Order) -> Money
  var sum = to_money(0, 2)
  for p in order.prices
    sum = sum + p
  return sum / len(order.prices)

fn check(req: Request, n: Int) -> Int
  return len(req.query) % n

fn handle(req: Request) -> Response
  if req.path == \"/check\"
    return Ok(body: to_string(check(req, 0)))
  order = req.body as Order or return BadRequest(body: \"źle\")
  return Ok(body: to_string(average(order)))

fn main(web: Server)
  web.serve(req => handle(req))
";
    let dir = files("slad-serwer", &[("sowa.toml", toml), ("src/main.sowa", src), ("impl/main.impl.sowa", code)]);
    let mut c = Command::new(env!("CARGO_BIN_EXE_sowa"));
    c.arg("run").arg(&dir);
    let srv = Server::start(c);
    assert_eq!(srv.ask("POST /orders?token=tajne", r#"{"name":"B","prices":[]}"#).code, 500);
    assert_eq!(srv.ask("POST /check?token=tajne", "x").code, 500);
    let good = srv.ask("POST /orders", r#"{"name":"A","prices":[1,2]}"#);
    assert_eq!((good.code, good.body.as_str()), (200, "1.50"));
    let (log, err) = srv.stop();
    assert!(!log.contains("tajne") && !err.contains("tajne"), "{}{}", log, err);
    let first = "BŁĄD impl/main.impl.sowa:5: dzielenie przez zero
    return sum / len(order.prices)
    average(order = Order(name: \"B\", prices: []))
    z handle, impl/main.impl.sowa:14
    z main, impl/main.impl.sowa:17
";
    assert!(err.starts_with(first), "{}", err);
    let second = &err[first.len()..];
    assert!(second.starts_with("BŁĄD impl/main.impl.sowa:8: reszta z dzielenia tylko dla Int: 11 % 0\n    return len(req.query) % n\n    check(req = Request("), "{}", err);
    assert!(second.contains("path: \"/check\", query: …, body: \"x\"") && second.ends_with("\n    z handle, impl/main.impl.sowa:12\n    z main, impl/main.impl.sowa:17\n"), "{}", err);
    std::fs::remove_dir_all(dir).unwrap();
}
