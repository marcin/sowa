// Lambda w miejscu zwykłej wartości i zwykła wartość w miejscu lambdy. Linia z błędem kończy się komentarzem
// `// błąd: fragment & fragment`. Korzystają z tego bledy.rs i kompilator_w_sowie.rs.

// Program bez `main`, bo bledy.rs dopisuje własne.
#[allow(dead_code)]
pub fn without_main(code: &str) -> &str {
    code.split_once("\n\n").unwrap().1
}

pub const WRONG: &str = r#"fn main(terminal: Terminal)
  terminal.write("")

type Box
  n: Int

fn twice(n: Int) -> Int
  return n * 2

fn either(n: Int | String) -> Int
  return 1

fn in_argument() -> Int
  return twice(x => x + 1) // błąd: twice ma parametr n: Int, a dostaje lambda

fn with_try() -> Int
  return twice(x => try parse_int("1")) // błąd: try

fn from_variable() -> Int
  f = x => x + 1
  return twice(f) // błąd: twice ma parametr n: Int, a dostaje lambda

fn in_union() -> Int
  return either(x => x) // błąd: either ma parametr n: Int | String, a dostaje lambda

fn in_field(b: Box) -> Box
  c = Box(n: x => x) // błąd: pole Box.n ma typ Int, a dostaje lambda
  return b with n: x => c.n // błąd: pole Box.n ma typ Int, a dostaje lambda

fn in_sum() -> Int
  return 1 + (x => x) // błąd: + nie działa na Int i lambda

fn in_condition() -> Int
  f = x => x
  if f // błąd: warunek if musi być Bool, a jest lambda
    return 1
  return len(f) // błąd: len bierze & a dostaje lambda

fn in_loop() -> Int
  f = x => x
  var sum = 0
  for x in f // błąd: for działa na liście, a dostaje lambda
    sum = sum + 1
  return sum

fn in_var() -> Int
  var k = 1
  k = x => x // błąd: k ma typ Int, a dostaje lambda
  return k

fn in_list() -> List<Int>
  return [x => x] // błąd: in_list zwraca List<Int>, a return daje List<lambda>

fn in_result() -> Int
  return x => x // błąd: in_result zwraca Int, a return daje lambda

fn field_of() -> Int
  f = x => x
  return f.n // błąd: lambda nie ma pola n

fn as_text() -> String
  f = x => x
  return to_string(f) + to_json(f) // błąd: to_string bierze wartość, a dostaje lambdę & to_json bierze wartość, a dostaje lambdę

fn as_html() -> Html
  f = x => x
  return html"<p>{f}</p>" // błąd: html bierze wartość, a dostaje lambdę

fn in_tag() -> Html
  f = x => x
  return html"<p {f}></p>" // błąd: w tagu można wstawić tylko Html z atrybutami & a jest lambda

fn in_store(db: Db) -> Int
  db.save("a", key: "b", value: x => x) // błąd: Db.save bierze wartość, a dostaje lambdę
  db.save("a", key: x => x, value: 1) // błąd: Db.save bierze wartość, a dostaje lambdę
  return 1

fn mapped() -> List<Int>
  n = 1
  big = [1, 2].filter(n) // błąd: filter bierze lambdę, a dostaje Int
  return big.map(3) // błąd: map bierze lambdę, a dostaje Int

fn stored(db: Db) -> Int | DbError
  return db.transaction(3) // błąd: Db.transaction bierze lambdę, a dostaje Int

fn served(web: Server)
  web.serve("a") // błąd: Server.serve bierze lambdę, a dostaje String
"#;

pub const RIGHT: &str = r#"fn main(terminal: Terminal)
  double = x => x * 2
  var step = x => x + 1
  step = x => x + 10
  steps = [double, step]
  terminal.write(join([1, 2].map(double).map(step).map(x => to_string(x)), ",") + "\n")
  terminal.write(join([1, 2].map(at(steps, 0)).filter(x => x > 2).map(x => to_string(x)), ",") + "\n")

fn same() -> Bool
  f = x => x
  return f == f

fn chosen(n: Int) -> List<Int>
  for f in [x => x + n, x => x - n]
    return [n].map(f)
  return []

fn saved(n: Int, db: Db) -> Int | DbError
  work = tx =>
    tx.save("a", key: "b", value: n)
    return n
  return db.transaction(work)
"#;
