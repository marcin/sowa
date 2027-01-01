// Baza: usuwanie i transakcja w transakcji, w pamięci i w pliku. Maszyna wirtualna i rustc muszą dać to samo.
// Cofanie transakcji po błędzie programu sprawdza serwer.rs, bo tylko serwer działa po nim dalej.
mod wspolne;
use std::collections::BTreeMap;
use wspolne::*;

const TOML: &str = r#"[project]
name = "baza"

[resources]
db = { type = "Db", url = "sqlite:dane.db" }
terminal = { type = "Terminal" }

[resources.test]
db = { type = "Db", url = "memory" }
terminal = { type = "Terminal" }
"#;

const SRC: &str = r#"fn deleted(db: Db) -> List<Int>
  example deleted(db) == [2, 3]

fn nested(db: Db) -> List<Int> | DbError
  example nested(db) == [2, 2, 4]

fn main(db: Db, terminal: Terminal)
"#;

const IMPL: &str = r#"// Usunięcie czegoś, czego nie ma, i drugie usunięcie nic nie robią. Inna kolekcja zostaje bez zmian.
fn deleted(db: Db) -> List<Int>
  for n in [1, 2]
    db.save("a", key: n, value: n)
  db.save("b", key: 1, value: 3)
  db.delete("a", key: 1)
  db.delete("a", key: 1)
  db.delete("a", key: "nie ma")
  db.delete("c", key: 1)
  if db.get<Int>("a", key: 1) != NoRow
    return []
  return db.all<Int>("a") + db.all<Int>("b")

fn nested(db: Db) -> List<Int> | DbError
  return db.transaction(tx =>
    tx.save("a", key: 1, value: 1)
    inner = tx.transaction(tx2 =>
      tx2.delete("a", key: 1)
      tx2.save("a", key: 2, value: 2)
      return tx2.all<Int>("a")
    ) as List<Int> or []
    tx.save("a", key: 4, value: 4)
    return inner + tx.all<Int>("a")
  )

fn main(db: Db, terminal: Terminal)
  before = to_json(db.all<Int>("a"))
  now = nested(db) as List<Int> or []
  db.delete("a", key: 2)
  terminal.write(before + " " + to_json(now) + "\n")
"#;

#[test]
fn usuwanie_i_transakcje() {
    let dir = files("baza", &[("sowa.toml", TOML), ("src/main.sowa", SRC), ("impl/main.impl.sowa", IMPL)]);
    let fast = sowa(&dir, &["test"], b"");
    assert_eq!(fast.code, Some(0), "{}{}", fast.text(), fast.stderr);
    same("sowa test", &fast, &sowa(&dir, &["test", "--release"], b""));
    // To, co zostało po jednym programie, czyta następny.
    for (args, want) in [(&["run"][..], "[] [2,2,4]\n"), (&["run", "--release"], "[4] [2,4,2,4]\n"), (&["run"], "[4] [2,4,2,4]\n")] {
        let r = sowa(&dir, args, b"");
        assert_eq!((r.code, r.text().as_str()), (Some(0), want), "{:?}: {}", args, r.stderr);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Wiersz zapisany w pliku bazy innym programem. Zbudowany program czyta pola prosto do struktury i musi odrzucić
// to samo co maszyna wirtualna.
#[test]
fn wiersz_z_innego_programu() {
    let src = "type Item\n  id: Int\n  title: String\n\nfn main(db: Db, terminal: Terminal)\n";
    let imp = r#"fn main(db: Db, terminal: Terminal)
  for name in terminal.lines()
    terminal.write(to_json(db.all<Item>(name)) + "\n")
"#;
    let dir = files("baza-wiersz", &[("sowa.toml", TOML), ("src/main.sowa", src), ("impl/main.impl.sowa", imp)]);
    let exes = build(&dir);
    assert_eq!(sowa(&dir, &["run"], b"pusta\n").text(), "[]\n");
    let ok = "[{\"id\":7,\"title\":\"A\"}]\n";
    let cases = [
        (r#"{"id":7,"title":"A"}"#, ok),
        (r#" { "title" : "\u0041" , "id" : 7 } "#, ok),
        (r#"{"id":007,"title":"A"}"#, ""),
        (r#"{"id":-07,"title":"A"}"#, ""),
        (r#"{"id":7.0,"title":"A"}"#, ""),
        (r#"{"id":"7","title":"A"}"#, ""),
        (r#"{"id":7,"title":"\u+041"}"#, ""),
        (r#"{"id":7,"title":"A"}}"#, ""),
        (r#"{"id":7,"title":"A""#, ""),
        (r#"[7,"A"]"#, ""),
        ("", ""),
    ];
    for (i, (row, want)) in cases.iter().enumerate() {
        sql(&dir.join("dane.db"), &format!("INSERT INTO sowa_kv VALUES ('{}', '1', '{}')", i, row));
        let input = format!("{}\n", i);
        let fast = sowa(&dir, &["run"], input.as_bytes());
        for exe in &exes {
            let mut app = std::process::Command::new(exe);
            app.current_dir(&dir);
            same(row, &fast, &run(app, input.as_bytes()));
        }
        assert_eq!((fast.text().as_str(), fast.code), (*want, Some(want.is_empty() as i32)), "{}: {}", row, fast.stderr);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Po niektórych błędach (np. pełny dysk) SQLite cofa od razu całą transakcję, także zewnętrzną. Program nie może
// wtedy dalej zapisywać tak, jakby trwała. Taki błąd daje tu wyzwalacz założony w pliku bazy.
#[test]
fn baza_cofa_calosc() {
    let src = "fn main(db: Db, terminal: Terminal)\n";
    let imp = r#"fn saved(second: String, db: Db) -> Int | DbError
  return db.transaction(tx =>
    tx.save("a", key: "1", value: 1)
    inner = tx.transaction(tx2 =>
      tx2.save("a", key: second, value: 2)
      return 2
    ) as Int or 0
    tx.save("a", key: "3", value: inner)
    return inner
  )

fn main(db: Db, terminal: Terminal)
  for second in terminal.lines()
    result = to_json(saved(second, db))
    terminal.write(second + " " + result + " " + to_json(db.all<Int>("a")) + "\n")
    for key in ["1", "2", "3"]
      db.delete("a", key: key)
"#;
    let dir = files("baza-calosc", &[("sowa.toml", TOML), ("src/main.sowa", src), ("impl/main.impl.sowa", imp)]);
    // Pierwsze uruchomienie zakłada bazę.
    let r = sowa(&dir, &["run"], b"2\n");
    assert_eq!((r.code, r.text().as_str()), (Some(0), "2 2 [1,2,2]\n"), "{}", r.stderr);
    sql(
        &dir.join("dane.db"),
        "CREATE TRIGGER t BEFORE INSERT ON sowa_kv BEGIN
           SELECT RAISE(ABORT, 'jeden zapis') WHERE NEW.key = 'zapis';
           SELECT RAISE(ROLLBACK, 'całość') WHERE NEW.key = 'całość';
         END",
    );
    for args in [&["run"][..], &["run", "--release"]] {
        let r = sowa(&dir, args, "całość\nzapis\n2\ncałość\n".as_bytes());
        let want = "całość \"DbError\" []\nzapis 0 [1,0]\n2 2 [1,2,2]\ncałość \"DbError\" []\n";
        assert_eq!((r.code, r.text().as_str()), (Some(0), want), "{:?}: {}", args, r.stderr);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// `try` z błędem cofa transakcję, a `return` ją zatwierdza, także gdy zwraca błąd. Po nazwie jest wynik i wszystko,
// co zostało w bazie.
#[test]
fn try_cofa_transakcje() {
    let src = r#"type NoStock
  left: Int

type Failed
  why: String

fn main(db: Db, terminal: Terminal, files: Files)
"#;
    let imp = r#"fn take(n: Int) -> Int | NoStock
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
    let want = r#"przypisanie {"left":2} []
jedna linia {"left":8} []
return {"left":2} [2]
or return {"why":"or"} [2,3]
bez błędu 1 [2,3,4]
funkcja wbudowana "NotANumber" [2,3,4]
lambda w zmiennej {"why":"nie"} [2,3,4]
lambda z map 2 [2,3,4,6]
wewnętrzna 5 [2,3,4,6,7]
obie {"left":8} [2,3,4,6,7]
pętla {"left":2} [2,3,4,6,7]
plik "NoFile" [2,3,4,6,7]
"#;
    let toml = TOML.replacen("\n[resources.test]", "files = { type = \"Files\", dir = \".\" }\n\n[resources.test]", 1);
    let dir = files("baza-try", &[("sowa.toml", &toml), ("src/main.sowa", src), ("impl/main.impl.sowa", imp)]);
    for args in RUNS.iter().copied().chain([&["run", "--release"][..]]) {
        let _ = std::fs::remove_file(dir.join("dane.db"));
        let r = sowa(&dir, args, b"");
        assert_eq!((r.code, r.text().as_str()), (Some(0), want), "{:?}: {}", args, r.stderr);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Kolekcja, którą program czyta kilka razy, zostaje w pamięci. Ma być taka, jak prosto z bazy, więc losowe polecenia
// muszą dać to samo co prosty model: zapisy, usuwanie, transakcje cofnięte w środku i w całości, wyzwalacze, które
// zmieniają inny wiersz albo po cichu odrzucają zapis, odczyt innym typem i lista, którą program trzyma po zapisie.
const MEMO: &str = r#"fn number(text: String) -> Int
  return parse_int(text) as Int or 0

fn both(c: String, key: String, second: String, n: Int, db: Db) -> List<Int> | DbError
  return db.transaction(tx =>
    tx.save(c, key: key, value: n)
    tx.save(c, key: second, value: n + 1)
    return tx.all<Int>(c)
  )

fn inner(c: String, key: String, second: String, n: Int, db: Db) -> List<Int> | DbError
  return db.transaction(tx =>
    tx.save(c, key: key, value: n)
    seen = tx.transaction(tx2 =>
      tx2.delete(c, key: key)
      tx2.save(c, key: second, value: n + 1)
      return tx2.all<Int>(c)
    ) as List<Int> or []
    tx.save(c, key: "po", value: n + 2)
    return seen + tx.all<Int>(c)
  )

// Gdy second nie jest liczbą, `try` cofa oba zapisy.
fn tried(c: String, key: String, second: String, n: Int, db: Db) -> List<Int> | NotANumber | DbError
  return db.transaction(tx =>
    tx.save(c, key: key, value: n)
    seen = tx.all<Int>(c)
    tx.delete(c, key: second)
    _ = try parse_int(second)
    return seen + tx.all<Int>(c)
  )

fn main(db: Db, terminal: Terminal)
  for line in terminal.lines()
    match split(line, " ")
      ["save", c, key, n]          => db.save(c, key: key, value: number(n))
      ["text", c, key]             => db.save(c, key: key, value: "tekst")
      ["item", key, n]             => db.save("items", key: key, value: Item(id: number(n), title: n))
      ["delete", c, key]           => db.delete(c, key: key)
      ["both", c, key, second, n]  => terminal.write(to_json(both(c, key, second, number(n), db)) + "\n")
      ["inner", c, key, second, n] => terminal.write(to_json(inner(c, key, second, number(n), db)) + "\n")
      ["tried", c, key, second, n] => terminal.write(to_json(tried(c, key, second, number(n), db)) + "\n")
      ["all", c]                   => terminal.write(to_json(db.all<Int>(c)) + "\n")
      ["floats", c]                => terminal.write(to_json(db.all<Float>(c).map(x => floor(x))) + "\n")
      ["items"]                    => terminal.write(to_json(db.all<Item>("items")) + "\n")
      ["hold", c, key, n]          =>
        before = db.all<Int>(c)
        db.save(c, key: key, value: number(n))
        after = db.all<Int>(c)
        terminal.write(to_json(before) + to_json(after) + "\n")
      _ => terminal.write("?\n")
"#;

type Rows = BTreeMap<String, i64>;
// Zapis razem z wyzwalaczami. Err(true): baza cofnęła całą transakcję.
fn put(rows: &mut Rows, key: &str, n: i64) -> Result<(), bool> {
    match key {
        "zakaz" => return Err(false),
        "całość" => return Err(true),
        "cicho" => return Ok(()),
        "zamiast" => {}
        _ => {
            rows.insert(key.to_string(), n);
        }
    }
    if let ("echo" | "zamiast", Some(first)) = (key, rows.get_mut("1")) {
        *first = n;
    }
    Ok(())
}
fn list(rows: &Rows) -> String {
    format!("{:?}", rows.values().collect::<Vec<_>>()).replace(' ', "")
}

#[test]
fn kolekcje_w_pamieci() {
    let src = "type Item\n  id: Int\n  title: String\n\nfn main(db: Db, terminal: Terminal)\n";
    let dir = files("baza-pamiec", &[("sowa.toml", TOML), ("src/main.sowa", src), ("impl/main.impl.sowa", MEMO)]);
    let mut g = Rng(0x9e3779b97f4a7c15);
    let (mut input, mut want) = (vec![], vec![]);
    let mut db = [("a", Rows::new()), ("b", Rows::new()), ("items", Rows::new())];
    let keys = ["1", "2", "10", "a", "ą", "ż", "zz", "Z", "echo", "cicho", "zamiast"];
    for _ in 0..800 {
        // Najwyżej 64 zmiany czekają w pamięci na odczyt, więc czasem jest ich więcej.
        for _ in 0..[0, 1, 1, 3, 10, 100][g.below(6) as usize] {
            let (c, rows) = &mut db[g.below(3) as usize];
            let (key, n) = (g.pick(&keys), g.below(1000));
            if *c == "items" && g.below(3) > 0 {
                put(rows, key, n).unwrap();
                input.push(format!("item {} {}", key, n));
                continue;
            }
            if *c == "items" || g.below(3) == 0 {
                rows.remove(key);
                input.push(format!("delete {} {}", c, key));
                continue;
            }
            if g.below(8) > 0 {
                put(rows, key, n).unwrap();
                input.push(format!("save {} {} {}", c, key, n));
                continue;
            }
            let second = g.pick(&["zakaz", "całość", "2", "echo", "nowy"]);
            let before = rows.clone();
            put(rows, key, n).unwrap();
            if g.below(3) == 0 {
                input.push(format!("tried {} {} {} {}", c, key, second, n));
                let seen: Vec<i64> = rows.values().copied().collect();
                rows.remove(second);
                if second.parse::<i64>().is_err() {
                    *rows = before;
                    want.push("\"NotANumber\"".to_string());
                } else {
                    let all: Vec<i64> = seen.into_iter().chain(rows.values().copied()).collect();
                    want.push(format!("{:?}", all).replace(' ', ""));
                }
                continue;
            }
            if g.below(2) == 0 {
                input.push(format!("both {} {} {} {}", c, key, second, n));
                if put(rows, second, n + 1).is_err() {
                    *rows = before;
                    want.push("\"DbError\"".to_string());
                } else {
                    want.push(list(rows));
                }
                continue;
            }
            input.push(format!("inner {} {} {} {}", c, key, second, n));
            let middle = rows.clone();
            rows.remove(key);
            let seen: Vec<i64> = match put(rows, second, n + 1) {
                Ok(()) => rows.values().copied().collect(),
                Err(false) => {
                    *rows = middle;
                    vec![]
                }
                Err(true) => {
                    *rows = before;
                    want.push("\"DbError\"".to_string());
                    continue;
                }
            };
            put(rows, "po", n + 2).unwrap();
            let all: Vec<i64> = seen.into_iter().chain(rows.values().copied()).collect();
            want.push(format!("{:?}", all).replace(' ', ""));
        }
        for _ in 0..1 + g.below(3) {
            let (c, rows) = &mut db[g.below(3) as usize];
            if *c == "items" {
                let item = |n: &i64| format!("{{\"id\":{},\"title\":\"{}\"}}", n, n);
                input.push("items".to_string());
                want.push(format!("[{}]", rows.values().map(item).collect::<Vec<_>>().join(",")));
                continue;
            }
            match g.below(8) {
                0 => {
                    let (key, n, before) = (g.pick(&keys), g.below(1000), list(rows));
                    put(rows, key, n).unwrap();
                    input.push(format!("hold {} {} {}", c, key, n));
                    want.push(before + &list(rows));
                }
                1 => {
                    input.push(format!("floats {}", c));
                    want.push(list(rows));
                }
                _ => {
                    input.push(format!("all {}", c));
                    want.push(list(rows));
                }
            }
        }
    }
    let triggers = "CREATE TRIGGER t BEFORE INSERT ON sowa_kv BEGIN
        SELECT RAISE(ABORT, 'jeden zapis') WHERE NEW.key = 'zakaz';
        SELECT RAISE(ROLLBACK, 'całość') WHERE NEW.key = 'całość';
        UPDATE sowa_kv SET value = NEW.value WHERE NEW.key = 'zamiast' AND collection = NEW.collection AND key = '1';
        SELECT RAISE(IGNORE) WHERE NEW.key IN ('cicho', 'zamiast');
      END;
      CREATE TRIGGER i AFTER INSERT ON sowa_kv WHEN NEW.key = 'echo' BEGIN
        UPDATE sowa_kv SET value = NEW.value WHERE collection = NEW.collection AND key = '1';
      END;
      CREATE TRIGGER u AFTER UPDATE ON sowa_kv WHEN NEW.key = 'echo' BEGIN
        UPDATE sowa_kv SET value = NEW.value WHERE collection = NEW.collection AND key = '1';
      END";
    let text = input.join("\n") + "\n";
    for args in [&["run"][..], &["run", "--release"]] {
        for name in ["dane.db", "dane.db-wal", "dane.db-shm"] {
            let _ = std::fs::remove_file(dir.join(name));
        }
        sql(&dir.join("dane.db"), &format!("{} {}", KV, triggers));
        let r = sowa(&dir, args, text.as_bytes());
        assert_eq!((r.code, r.stderr.as_str()), (Some(0), ""), "{:?}", args);
        // Polecenia, które coś wypisują, w tej samej kolejności co `want`.
        let shown = input.iter().filter(|l| !["save", "item", "delete"].contains(&l.split(' ').next().unwrap()));
        let out = r.text();
        for (i, ((got, want), line)) in out.lines().zip(&want).zip(shown).enumerate() {
            assert_eq!(got, want, "{:?}, odpowiedź {}: {}", args, i, line);
        }
        assert_eq!(out.lines().count(), want.len(), "{:?}", args);
        // Wartość innego typu: ten sam błąd co w programie, który czyta kolekcję pierwszy raz.
        let known = sowa(&dir, args, b"all a\nall a\nall a\ntext a 2\nall a\n");
        let fresh = sowa(&dir, args, b"all a\n");
        assert_eq!((known.code, &known.stderr), (Some(1), &fresh.stderr), "{:?}", args);
        assert_eq!((known.text().lines().count(), fresh.text().as_str()), (3, ""), "{:?}", args);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Usuwać może tylko Db: DbRead w sygnaturze znaczy, że funkcja niczego nie zmieni. Pomyłka w argumentach metody
// bazy nie może skończyć się tym, że program po cichu nic nie zapisze albo nie usunie.
#[test]
fn bledy_kompilacji() {
    let main = "fn main(db: Db, terminal: Terminal)\n";
    let cases = [
        ("fn f(db: DbRead)\n  db.delete(\"a\", key: 1)\n", "db (DbRead) nie ma metody delete; dostępne: get, all"),
        ("fn f(db: Db)\n  x = db.delete(\"a\", key: 1)\n", "Db.delete nie ma wyniku, więc nie ma czego przypisać do x"),
        ("fn f(db: Db)\n  db.delete(\"a\")\n", "Db.delete bierze 2 argumenty, a dostaje 1"),
        ("fn f(db: Db)\n  db.delete(\"a\", id: 1)\n", "Db.delete nie ma parametru id; parametry: collection, key"),
        ("fn f(db: Db)\n  db.delete(7, key: 1)\n", "Db.delete bierze String, a dostaje Int"),
        ("fn f(db: Db)\n  db.save(\"a\", key: 1)\n", "Db.save bierze 3 argumenty, a dostaje 2"),
        ("fn f(db: Db)\n  db.save(\"a\", key: 1, key: 2)\n", "Db.save"),
        ("fn f(db: Db)\n  x = db.save(\"a\", key: 1, value: 2)\n", "Db.save nie ma wyniku"),
        ("fn f(db: DbRead) -> Int\n  return db.get<Int>(\"a\") as Int or 0\n", "DbRead.get bierze 2 argumenty, a dostaje 1"),
        ("fn f(db: Db) -> Int\n  return len(db.all<Int>(\"a\", key: 1))\n", "Db.all bierze 1 argument, a dostaje 2"),
        ("fn f(db: Db) -> Int\n  return db.transaction() as Int or 0\n", "Db.transaction bierze 1 argument, a dostaje 0"),
    ];
    for (i, (code, what)) in cases.iter().enumerate() {
        let imp = format!("{}  terminal.write(\"\")\n\n{}", main, code);
        let dir = files(&format!("baza-{}", i), &[("sowa.toml", TOML), ("src/main.sowa", main), ("impl/main.impl.sowa", &imp)]);
        let r = sowa(&dir, &["check"], b"");
        std::fs::remove_dir_all(dir).unwrap();
        let errs: Vec<&str> = r.stderr.lines().filter(|l| l.starts_with("błąd: ")).collect();
        assert!(errs.len() == 1 && errs[0].starts_with("błąd: impl/main.impl.sowa:5: ") && errs[0].contains(what), "{}: {}", code, r.stderr);
    }
}
