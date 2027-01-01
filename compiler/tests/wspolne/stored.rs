// `try` w lambdzie, która nie stoi wprost w db.transaction. Linia z błędem kończy się komentarzem
// `// błąd: fragment & fragment`. Korzystają z tego bledy.rs i kompilator_w_sowie.rs.

pub const WRONG: &str = r#"type NoStock
  left: Int

type Holder
  f: Int

fn take(n: Int) -> Int | NoStock
  if n > 1
    return NoStock(left: n)
  return n

fn same(f: Int) -> Int
  return f

fn from_variable(xs: List<Int>) -> List<Int> | NoStock
  f = x => try take(x) // błąd: `try` w lambdzie działa tylko wprost w db.transaction(tx => …) & obsłuż błąd albo napisz pętlę for
  return xs.map(f)

fn from_block(xs: List<Int>) -> List<Int> | NoStock
  f = x =>
    n = try take(x) // błąd: `try` w lambdzie działa tylko wprost
    return n + 1
  return xs.map(f)

fn to_filter(xs: List<Int>) -> List<Int> | NoStock
  f = x => try take(x) > 0 // błąd: `try` w lambdzie działa tylko wprost
  return xs.filter(f)

fn from_alias(xs: List<Int>) -> List<Int> | NoStock
  f = x => try take(x) // błąd: `try` w lambdzie działa tylko wprost
  g = f
  return xs.map(g)

fn from_var(xs: List<Int>) -> List<Int> | NoStock
  var f = x => x
  f = x => try take(x) // błąd: `try` w lambdzie działa tylko wprost
  return xs.map(f)

fn from_list(xs: List<Int>) -> List<Int> | NoStock
  fs = [x => try take(x)] // błąd: `try` w lambdzie działa tylko wprost
  return xs.map(at(fs, 0))

fn built_in(texts: List<String>) -> List<Int> | NotANumber
  f = t => try parse_int(t) // błąd: `try` w lambdzie działa tylko wprost
  return texts.map(f)

fn in_argument(n: Int) -> Int | NoStock
  return same(x => try take(n)) // błąd: `try` w lambdzie działa tylko wprost

fn in_field(n: Int) -> Holder | NoStock
  return Holder(f: x => try take(n)) // błąd: `try` w lambdzie działa tylko wprost

fn to_transaction(db: Db) -> Int | NoStock | DbError
  later = tx => try take(5) // błąd: `try` w lambdzie działa tylko wprost
  return db.transaction(later)

// Ta lambda stoi w transakcji, ale należy do zmiennej, a stamtąd do map.
fn inside_transaction(xs: List<Int>, db: Db) -> Int | NoStock | DbError
  return db.transaction(tx =>
    f = x => try take(x) // błąd: `try` w lambdzie działa tylko wprost
    return len(xs.map(f))
  )

// Odpowiedź z błędem byłaby kodem 500.
type Page = Ok(body: String) | NotFound

fn page(n: Int) -> Page | NoStock
  return Ok(body: to_string(try take(n)))

fn in_server(web: Server) -> Int | NoStock
  web.serve(req => try page(len(req.path))) // błąd: `try` w lambdzie działa tylko wprost
  return 1

// Podpowiedź nie radzi `try` tam, gdzie nie działa.
fn hints(texts: List<String>) -> List<Int>
  f = t =>
    parse_int(t) // błąd: parse_int może się nie udać, a wynik ginie: obsłuż NotANumber
    return parse_int(t) + 1 // błąd: obsłuż NotANumber: `as Int or …` albo `match`
  return texts.map(f)

fn hints_in_map(texts: List<String>) -> List<Int>
  return texts.map(t =>
    parse_int(t) // błąd: parse_int może się nie udać, a wynik ginie: obsłuż NotANumber
    return 1
  )

fn hints_in_transaction(db: Db) -> Int | NotANumber | DbError
  return db.transaction(tx =>
    tx.save("a", key: "1", value: 1)
    parse_int("2") // błąd: wynik ginie: napisz `try` przed wywołaniem albo obsłuż NotANumber
    return parse_int("3") + 1 // błąd: obsłuż NotANumber: `try` przed wywołaniem, `as Int or …` albo `match`
  )
"#;

pub const RIGHT: &str = r#"type NoStock
  left: Int

fn take(n: Int) -> Int | NoStock
  if n > 1
    return NoStock(left: n)
  return n

fn in_transaction(db: Db) -> Int | NoStock | DbError
  return db.transaction(tx => try take(5))

// Lambda ze zmiennej może mieć w środku transakcję. Jej `try` kończy tylko tę transakcję.
fn transaction_in_variable(xs: List<Int>, db: Db) -> Int | NoStock
  f = x =>
    r = db.transaction(tx => try take(x))
    return r as Int or 0
  return len(xs.map(f))

fn handled(xs: List<Int>) -> List<Int>
  f = x => take(x) as Int or 0
  return xs.map(f)

fn in_loop(xs: List<Int>) -> List<Int> | NoStock
  var out = []
  for x in xs
    out = out + [try take(x)]
  return out
"#;
