// Program z `try` w db.transaction: w lambdzie z blokiem, w jednej linii i ze zmiennej, w transakcji wewnętrznej
// i w pętli po liniach pliku. Korzystają z niego baza.rs i kompilator_w_sowie.rs.
pub const PROJECT: &[(&str, &str)] = &[("sowa.toml", TOML), ("src/main.sowa", SPEC), ("impl/main.impl.sowa", CODE)];

const TOML: &str = r#"[project]
name = "baza"

[resources]
db = { type = "Db", url = "sqlite:dane.db" }
terminal = { type = "Terminal" }
files = { type = "Files", dir = "." }
"#;

const SPEC: &str = r#"type NoStock
  left: Int

type Failed
  why: String

fn main(db: Db, terminal: Terminal, files: Files)
"#;

const CODE: &str = r#"fn take(n: Int) -> Int | NoStock
  if n > 1
    return NoStock(left: n)
  return n

fn plain(n: Int) -> Int | Failed
  if n > 1
    return Failed(why: "nie")
  return n

fn show(name: String, r: Int | NoStock | Failed | NotANumber | DbError | FileError, db: Db, terminal: Terminal)
  terminal.write(name + " " + to_json(r) + " " + to_json(db.all<Int>("a")) + "\n")

fn inner(db: Db) -> Int | NoStock | DbError
  return db.transaction(tx =>
    tx.save("a", key: "inner", value: 0)
    return try take(8)
  )

fn main(db: Db, terminal: Terminal, files: Files)
  _ = all(db, terminal, files)

// `try` może stać tylko w funkcji, która ma w wyniku miejsce na jego błędy, także wtedy, gdy stoi w lambdzie.
fn all(db: Db, terminal: Terminal, files: Files) -> Bool | NoStock | Failed | NotANumber | DbError | FileError
  show("przypisanie", db.transaction(tx =>
    tx.save("a", key: "1", value: 1)
    n = try take(2)
    return n
  ), db, terminal)
  show("jedna linia", db.transaction(tx => try inner(tx)), db, terminal)
  show("return", db.transaction(tx =>
    tx.save("a", key: "2", value: 2)
    return take(2)
  ), db, terminal)
  show("or return", db.transaction(tx =>
    tx.save("a", key: "3", value: 3)
    return parse_int("x") as Int or return Failed(why: "or")
  ), db, terminal)
  show("bez błędu", db.transaction(tx =>
    tx.save("a", key: "4", value: 4)
    return try take(1)
  ), db, terminal)
  show("funkcja wbudowana", db.transaction(tx =>
    tx.save("a", key: "5", value: 5)
    return try parse_int("x")
  ), db, terminal)
  later = tx =>
    tx.delete("a", key: "2")
    return try plain(5)
  show("lambda w zmiennej", db.transaction(later), db, terminal)
  // Ta lambda należy do map, więc jej `try` nie kończy transakcji.
  f = x => try take(x)
  show("lambda z map", db.transaction(tx =>
    tx.save("a", key: "6", value: 6)
    return len([1, 2].map(f))
  ), db, terminal)
  // Cofa się tylko transakcja wewnętrzna, chyba że jej błąd też przekaże `try`.
  show("wewnętrzna", db.transaction(tx =>
    tx.save("a", key: "7", value: 7)
    _ = inner(tx)
    return len(tx.all<Int>("a"))
  ), db, terminal)
  show("obie", db.transaction(tx =>
    tx.save("a", key: "8", value: 8)
    return try inner(tx)
  ), db, terminal)
  show("pętla", db.transaction(tx =>
    for n in [1, 2, 3]
      tx.save("a", key: "p" + to_string(n), value: n)
      _ = try take(n)
    return 1
  ), db, terminal)
  show("plik", db.transaction(tx =>
    tx.save("a", key: "9", value: 9)
    for line in try files.lines("nie ma.txt")
      tx.save("a", key: line, value: 10)
    return 1
  ), db, terminal)
  return true
"#;
