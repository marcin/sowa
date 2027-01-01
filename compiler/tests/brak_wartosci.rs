// NoValue: w JSON-ie `null` albo brak pola, ale tylko tam, gdzie typ go dopuszcza. NoField: tylko brak pola.
// Maszyna wirtualna i program zbudowany przez rustc muszą dać to samo.
mod wspolne;
use wspolne::*;

const TOML: &str = r#"[project]
name = "brak"
src  = "src"
impl = "impl"

[resources]
db = { type = "Db", url = "memory" }
terminal = { type = "Terminal" }

[resources.test]
db = { type = "Db", url = "memory" }
terminal = { type = "Terminal" }
"#;

const SRC: &str = r#"type Deadline = String | NoValue
type Hours = Int(value >= 0) | NoValue
type Person
  name: String
type Mark = Plain | Colored(color: String | NoValue)
type Task
  title: String
  deadline: Deadline
  hours: Hours
  owner: Person | NoValue
  labels: List<String> | NoValue
type ReadError = BadJson
type Mixed
  items: List<Int | NoValue>
  notes: Map<String, NoValue | String>
  mark: Mark

fn deadline_of(body: String) -> String
  example deadline_of("{\"title\":\"a\",\"deadline\":\"jutro\"}") == "jutro"
  example deadline_of("{\"title\":\"a\",\"deadline\":null}") == "bez terminu"
  example deadline_of("{\"title\":\"a\"}") == "bez terminu"
  example deadline_of("{\"title\":\"a\",\"deadline\":\"\"}") == ""
  example deadline_of("{\"title\":\"a\",\"deadline\":\"NoValue\"}") == "NoValue"
  example deadline_of("title=a&deadline=jutro") == "jutro"
  example deadline_of("title=a") == "bez terminu"
  example deadline_of("{\"title\":\"a\",\"deadline\":5}") == "zły JSON"
  example deadline_of("{\"title\":null}") == "zły JSON"
  example deadline_of("{\"deadline\":\"jutro\"}") == "zły JSON"
  example deadline_of("{\"title\":\"a\",\"hours\":-1}") == "zły JSON"

fn default_deadline(t: Task) -> String
  example default_deadline(Task(title: "a", deadline: NoValue, hours: 1, owner: NoValue, labels: [])) == "brak"
  example default_deadline(Task(title: "a", deadline: "dziś", hours: 1, owner: NoValue, labels: [])) == "dziś"

fn again(body: String) -> String
  example again("{\"title\":\"a\"}") == "{\"title\":\"a\",\"deadline\":null,\"hours\":null,\"owner\":null,\"labels\":null}"
  example again("{\"title\":\"a\",\"hours\":0,\"owner\":{\"name\":\"Ala\"},\"labels\":[]}") == "{\"title\":\"a\",\"deadline\":null,\"hours\":0,\"owner\":{\"name\":\"Ala\"},\"labels\":[]}"

fn mixed_again(body: String) -> String
  example mixed_again("{\"items\":[1,null],\"notes\":{\"x\":null,\"y\":\"z\"},\"mark\":{\"$v\":\"Colored\"}}") == "{\"items\":[1,null],\"notes\":{\"x\":null,\"y\":\"z\"},\"mark\":{\"$v\":\"Colored\",\"color\":null}}"
  example mixed_again("{\"items\":[],\"notes\":{},\"mark\":null}") == "zły JSON"

fn read_back(t: Task) -> Task | BadJson
  property read_back(t) == t

type Change
  note: String | NoValue | NoField
  hours: Int(value >= 0) | NoField
  at: Place | NoField
type Place = Home | Office(room: Int | NoField, floor: Int | NoValue | NoField)

fn change_of(body: String) -> String
  example change_of("{}") == "bez zmian, bez zmian"
  example change_of("{\"note\":null}") == "usuń, bez zmian"
  example change_of("{\"note\":\"\",\"hours\":0}") == ", 0"
  example change_of("{\"hours\":null}") == "zły JSON"
  example change_of("{\"hours\":-1}") == "zły JSON"
  example change_of("{\"at\":null}") == "zły JSON"
  example change_of("note=NoField&hours=3") == "NoField, 3"

fn change_json(c: Change) -> String
  example change_json(Change(note: NoField, hours: NoField, at: NoField)) == "{}"
  example change_json(Change(note: NoValue, hours: 1, at: NoField)) == "{\"note\":null,\"hours\":1}"
  example change_json(Change(note: NoField, hours: NoField, at: Home)) == "{\"at\":\"Home\"}"
  example change_json(Change(note: NoField, hours: 1, at: Office(room: NoField, floor: NoValue))) == "{\"hours\":1,\"at\":{\"$v\":\"Office\",\"floor\":null}}"

fn change_back(c: Change, db: Db) -> Bool
  property change_back(c, db)

fn stored(t: Task, db: Db) -> Task | NoRow | DbError
  property stored(t, db) == t

fn main(db: Db, terminal: Terminal)
"#;

const IMPL: &str = r#"fn deadline_of(body: String) -> String
  t = body as Task or return "zły JSON"
  match t.deadline
    String d => return d
    NoValue => return "bez terminu"

fn default_deadline(t: Task) -> String
  return t.deadline as String or "brak"

fn again(body: String) -> String
  t = body as Task or return "zły JSON"
  return to_json(t)

fn mixed_again(body: String) -> String
  m = body as Mixed or return "zły JSON"
  return to_json(m)

fn read_back(t: Task) -> Task | BadJson
  return to_json(t) as Task or return BadJson

fn change_of(body: String) -> String
  c = body as Change or return "zły JSON"
  hours = c.hours as Int or return note_of(c) + ", bez zmian"
  return note_of(c) + ", " + to_string(hours)

fn note_of(c: Change) -> String
  match c.note
    String note => return note
    NoValue => return "usuń"
    NoField => return "bez zmian"

fn change_json(c: Change) -> String
  return to_json(c)

fn change_back(c: Change, db: Db) -> Bool
  db.save("changes", key: 1, value: c)
  return to_json(c) as Change == c && db.all<Change>("changes") == [c]

fn stored(t: Task, db: Db) -> Task | NoRow | DbError
  db.save("tasks", key: 1, value: t)
  return db.get<Task>("tasks", key: 1)

fn main(db: Db, terminal: Terminal)
  db.save("raw", key: 1, value: terminal.read())
  raw = db.get<String>("raw", key: 1) as String or ""
  terminal.write(again(raw) + "\n" + to_string(NoValue) + "\n")
"#;

#[test]
fn null_i_brak_pola() {
    let dir = files("brak-wartosci", &[("sowa.toml", TOML), ("src/main.sowa", SRC), ("impl/main.impl.sowa", IMPL)]);
    let fast = sowa(&dir, &["test"], b"");
    assert_eq!(fast.code, Some(0), "{}{}", fast.text(), fast.stderr);
    let slow = sowa(&dir, &["test", "--release"], b"");
    assert_eq!((slow.code, slow.text()), (fast.code, fast.text()), "{}", slow.stderr);
    for args in [&["run"][..], &["run", "--release"]] {
        let r = sowa(&dir, args, b"{\"title\":\"a\",\"hours\":null}");
        let want = "{\"title\":\"a\",\"deadline\":null,\"hours\":null,\"owner\":null,\"labels\":null}\nNoValue\n";
        assert_eq!((r.code, r.text().as_str()), (Some(0), want), "{:?}: {}", args, r.stderr);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Braku wartości nie da się przeoczyć, a nazwy NoValue nie można zdefiniować po swojemu.
#[test]
fn bledy_kompilacji() {
    let main = "fn main(db: Db, terminal: Terminal)\n";
    let check = |name: &str, imp: &str, args: &[&str]| {
        let imp = format!("{}  terminal.write(\"\")\n\n{}", main, imp);
        let dir = files(name, &[("sowa.toml", TOML), ("src/main.sowa", main), ("impl/main.impl.sowa", &imp)]);
        let r = sowa(&dir, args, b"");
        std::fs::remove_dir_all(dir).unwrap();
        r
    };
    const T: &str = "type D = NoValue | String\ntype T\n  a: D\n  n: Int(value > 0) | NoValue\ntype P\n  a: D | NoField\n  n: Int | NoField\n\n";
    let bad = [
        ("match", "fn f(t: T) -> String\n  match t.a\n    String s => return s\n", 13, "match nie obsługuje: NoValue"),
        ("return", "fn f(t: T) -> String\n  return t.a\n", 13, "return dostaje NoValue | String z t.a; obsłuż NoValue: `as String or …` albo `match`"),
        ("argument", "fn f(t: T) -> Int\n  return len(t.a)\n", 13, "len dostaje"),
        ("dzialanie", "fn f(t: T) -> Int\n  return t.n + 1\n", 13, "`as Int or …`"),
        ("wlasny", "type Brak = NoValue(powod: String) | Inny\n", 12, "NoValue"),
        ("pole-match", "fn f(p: P) -> String\n  match p.a\n    String s => return s\n    NoValue => return \"\"\n", 13, "match nie obsługuje: NoField"),
        ("pole-return", "fn f(p: P) -> Int\n  return p.n\n", 13, "return dostaje Int | NoField z p.n; obsłuż NoField: `as Int or …` albo `match`"),
        ("pole-dzialanie", "fn f(p: P) -> Int\n  return p.n + 1\n", 13, "+ dostaje Int | NoField z p.n"),
        // Bez pola to nie to samo co bez wartości: zadanie nie może dostać NoField.
        ("pole-with", "fn f(t: T) -> T\n  return t with a: NoField\n", 13, "pole T.a ma typ"),
        ("pole-rekord", "fn f(p: P) -> T\n  return T(a: p.a, n: 1)\n", 13, "pole T.a dostaje NoValue | String | NoField z p.a; obsłuż NoField: "),
        ("pole-brak", "fn f() -> P\n  return P(n: 1)\n", 13, "P: brak pól a"),
        ("pole-wlasny", "type Brak = NoField(powod: String) | Inny\n", 12, "NoField"),
    ];
    for (name, imp, at, what) in bad {
        let r = check(&format!("brak-{}", name), &format!("{}{}", T, imp), &["check"]);
        let at = format!("błąd: impl/main.impl.sowa:{}: ", at);
        let errs: Vec<&str> = r.stderr.lines().filter(|l| l.starts_with("błąd: ")).collect();
        assert!(errs.len() == 1 && errs[0].starts_with(&at) && errs[0].contains(what), "{}: {}", name, r.stderr);
    }
    let good = [
        ("is", "fn f(t: T) -> String\n  if t.a is NoValue\n    return \"\"\n  return t.a\n"),
        ("rowne", "fn f(t: T) -> String\n  if t.a == NoValue\n    return \"\"\n  return t.a\n"),
        ("galaz", "fn f(t: T) -> String\n  match t.a\n    String => return t.a\n    NoValue => return \"\"\n"),
        ("po-match", "fn f(t: T) -> String\n  var n = 0\n  match t.a\n    String s => n = len(s)\n    NoValue => return \"\"\n  return t.a + to_string(n)\n"),
        ("dalej", "fn f(t: T) -> D\n  return t.a\n\nfn g(t: T) -> T\n  return T(a: t.a, n: t.n)\n"),
        ("or", "fn f(t: T) -> Int\n  return len(t.a as String or \"\") + (t.n as Int or 0)\n"),
        ("pole-is", "fn f(p: P) -> Int\n  if p.n is NoField\n    return 0\n  return p.n\n"),
        ("pole-trzy", "fn f(p: P, t: T) -> T\n  match p.a\n    String s => return t with a: s\n    NoValue => return t with a: NoValue\n    NoField => return t\n"),
        ("pole-or", "fn f(p: P, t: T) -> T\n  return t with n: p.n as Int(value > 0) or t.n\n"),
    ];
    for (name, imp) in good {
        let r = check(&format!("brak-{}", name), &format!("{}{}", T, imp), &["check"]);
        assert_eq!(r.code, Some(0), "{}: {}", name, r.stderr);
    }
    for none in ["NoValue", "NoField"] {
        let imp = format!("type T\n  a: String | {none}\n\nfn f() -> T\n  return T(a: {none})\n");
        let r = check("brak-bun", &imp, &["check", "--bun"]);
        assert!(r.code == Some(1) && r.stderr.contains(&format!("nie zna {none}")), "{}", r.stderr);
    }
}
