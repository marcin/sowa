// Baza: usuwanie i transakcja w transakcji, w pamięci i w pliku. Maszyna wirtualna i rustc muszą dać to samo.
// Cofanie transakcji po błędzie programu sprawdza serwer.rs, bo tylko serwer działa po nim dalej.
mod wspolne;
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
    let dir = files("baza", &[("sowa.toml", TOML), ("src/main.sowa", SRC), ("impl/main.sowa", IMPL)]);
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

// Polecenie SQL na pliku bazy, z pominięciem Sowy.
fn sql(dir: &std::path::Path, text: &str) {
    let mut c = std::process::Command::new("sqlite3");
    c.arg(dir.join("dane.db")).arg(text);
    let r = run(c, b"");
    assert_eq!(r.code, Some(0), "{}", r.stderr);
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
    let dir = files("baza-wiersz", &[("sowa.toml", TOML), ("src/main.sowa", src), ("impl/main.sowa", imp)]);
    let built = sowa(&dir, &["build"], b"");
    assert_eq!(built.code, Some(0), "{}", built.stderr);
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
        sql(&dir, &format!("INSERT INTO sowa_kv VALUES ('{}', '1', '{}')", i, row));
        let mut app = std::process::Command::new(dir.join(".sowa/app_rs"));
        app.current_dir(&dir);
        let input = format!("{}\n", i);
        let (fast, built) = (sowa(&dir, &["run"], input.as_bytes()), run(app, input.as_bytes()));
        same(row, &fast, &built);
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
    let dir = files("baza-calosc", &[("sowa.toml", TOML), ("src/main.sowa", src), ("impl/main.sowa", imp)]);
    // Pierwsze uruchomienie zakłada bazę.
    let r = sowa(&dir, &["run"], b"2\n");
    assert_eq!((r.code, r.text().as_str()), (Some(0), "2 2 [1,2,2]\n"), "{}", r.stderr);
    sql(
        &dir,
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
        let dir = files(&format!("baza-{}", i), &[("sowa.toml", TOML), ("src/main.sowa", main), ("impl/main.sowa", &imp)]);
        let r = sowa(&dir, &["check"], b"");
        std::fs::remove_dir_all(dir).unwrap();
        let errs: Vec<&str> = r.stderr.lines().filter(|l| l.starts_with("błąd: ")).collect();
        assert!(errs.len() == 1 && errs[0].starts_with("błąd: impl/main.sowa:5: ") && errs[0].contains(what), "{}: {}", code, r.stderr);
    }
}
