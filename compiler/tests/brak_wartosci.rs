// NoValue: w JSON-ie `null` albo brak pola, ale tylko tam, gdzie typ go dopuszcza. Maszyna
// wirtualna i program zbudowany przez rustc muszą dać to samo.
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
type Hours = Int(α >= 0) | NoValue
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
    let dir = files("brak-wartosci", &[("sowa.toml", TOML), ("src/main.sowa", SRC), ("impl/main.sowa", IMPL)]);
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
        let dir = files(name, &[("sowa.toml", TOML), ("src/main.sowa", main), ("impl/main.sowa", &imp)]);
        let r = sowa(&dir, args, b"");
        std::fs::remove_dir_all(dir).unwrap();
        r
    };
    const T: &str = "type D = NoValue | String\ntype T\n  a: D\n  n: Int(α > 0) | NoValue\n\n";
    let bad = [
        ("match", "fn f(t: T) -> String\n  match t.a\n    String s => return s\n", 10, "match nie obsługuje: NoValue"),
        ("return", "fn f(t: T) -> String\n  return t.a\n", 10, "return dostaje NoValue | String z t.a; obsłuż NoValue: `as String or …` albo `match`"),
        ("argument", "fn f(t: T) -> Int\n  return len(t.a)\n", 10, "len dostaje"),
        ("dzialanie", "fn f(t: T) -> Int\n  return t.n + 1\n", 10, "`as Int or …`"),
        ("wlasny", "type Brak = NoValue(powod: String) | Inny\n", 9, "NoValue"),
    ];
    for (name, imp, at, what) in bad {
        let r = check(&format!("brak-{}", name), &format!("{}{}", T, imp), &["check"]);
        let at = format!("błąd: impl/main.sowa:{}: ", at);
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
    ];
    for (name, imp) in good {
        let r = check(&format!("brak-{}", name), &format!("{}{}", T, imp), &["check"]);
        assert_eq!(r.code, Some(0), "{}: {}", name, r.stderr);
    }
    let r = check("brak-bun", "type T\n  a: String | NoValue\n\nfn f() -> T\n  return T(a: NoValue)\n", &["check", "--bun"]);
    assert!(r.code == Some(1) && r.stderr.contains("nie zna NoValue"), "{}", r.stderr);
}
