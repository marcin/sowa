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
