// `tekst as List<T>` i `tekst as Map<String, V>`: lista i słownik na najwyższym poziomie JSON-a. Maszyna wirtualna i program zbudowany
// przez rustc muszą dać to samo.
mod wspolne;
use wspolne::*;

const TOML: &str = r#"[project]
name = "lista"

[resources]
terminal = { type = "Terminal" }

[resources.test]
terminal = { type = "Terminal" }
"#;

const SRC: &str = r#"type Task
  id: Int
  title: String(len(value) > 0)
  deadline: String | NoValue

type Tasks = List<Task>
type Few = List<Task>(len(value) < 3)
type Rate
  code: String
  mid: Money
type RateTable
  effectiveDate: Date
  rates: List<Rate>
type Answer = NotList | Titles(titles: List<String>)

fn titles(body: String) -> Answer
  example titles("[{\"id\":1,\"title\":\"a\",\"deadline\":null},{\"id\":2,\"title\":\"b\",\"x\":[]}]") == Titles(titles: ["a", "b"])
  example titles(" \n[]") == Titles(titles: [])
  example titles("[{\"id\":1,\"title\":\"\"}]") == NotList
  example titles("[{\"id\":1}]") == NotList
  example titles("{\"id\":1,\"title\":\"a\"}") == NotList
  example titles("{}") == NotList
  example titles("{\"0\":{\"id\":1,\"title\":\"a\"}}") == NotList
  example titles("null") == NotList
  example titles("") == NotList
  example titles("id=1&title=a") == NotList
  example titles("[{\"id\":1,\"title\":\"a\"}") == NotList

fn few(body: String) -> Int
  example few("[{\"id\":1,\"title\":\"a\"}]") == 1
  example few("[{\"id\":1,\"title\":\"a\"},{\"id\":2,\"title\":\"b\"},{\"id\":3,\"title\":\"c\"}]") == -1

fn round_trip(tasks: Tasks) -> Bool
  example round_trip([Task(id: 1, title: "a", deadline: NoValue), Task(id: 2, title: "b", deadline: "jutro")])

fn sum(body: String) -> Int
  example sum("[1, 2, 3]") == 6
  example sum("[1, \"x\"]") == -1
  example sum("[1, \"2\"]") == -1

fn narrow(x: String | List<Int>) -> Int
  example narrow([1, 2]) == 2
  example narrow("[1, 2, 3]") == 3
  example narrow("a") == -1

fn usd_rate(body: String) -> Money
  desc Kurs dolara z tabeli NBP, która przychodzi jako lista z jedną tabelą.
  example usd_rate("[{\"table\":\"A\",\"no\":\"252/A/NBP/2026\",\"effectiveDate\":\"2026-12-30\",\"rates\":[{\"currency\":\"bat (Tajlandia)\",\"code\":\"THB\",\"mid\":0.1231},{\"currency\":\"dolar amerykański\",\"code\":\"USD\",\"mid\":4.1821}]}]") == 4.1821
  example usd_rate("404 NotFound") == 0

fn first_error(body: String) -> String
  example first_error("{\"title\":[\"nie może być puste\"],\"x\":[]}") == "title: nie może być puste"
  example first_error("{}") == "?"
  example first_error("[]") == "?"
  example first_error("") == "?"
  example first_error("title=a") == "?"
  example first_error("{\"title\":\"a\"}") == "?"

fn main(terminal: Terminal)
"#;

const IMPL: &str = r#"fn titles(body: String) -> Answer
  tasks = body as List<Task> or return NotList
  return Titles(titles: tasks.map(t => t.title))

fn few(body: String) -> Int
  tasks = body as Few or return -1
  return len(tasks)

fn round_trip(tasks: Tasks) -> Bool
  return (to_json(tasks) as Tasks or []) == tasks

fn sum(body: String) -> Int
  numbers = body as List<Int> or return -1
  var out = 0
  for n in numbers
    out = out + n
  return out

fn narrow(x: String | List<Int>) -> Int
  return len(x as List<Int> or return -1)

fn usd_rate(body: String) -> Money
  tables = body as List<RateTable> or return 0
  for table in tables
    for rate in table.rates
      if rate.code == "USD"
        return rate.mid
  return 0

fn first_error(body: String) -> String
  errors = body as Map<String, List<String>> or return "?"
  for k in keys(errors)
    for text in get(errors, k) as List<String> or []
      return k + ": " + text
  return "?"

fn main(terminal: Terminal)
  terminal.write(to_string(titles(terminal.read())) + "\n")
"#;

#[test]
fn lista_z_tekstu() {
    let dir = files("json-lista", &[("sowa.toml", TOML), ("src/main.sowa", SRC), ("impl/main.impl.sowa", IMPL)]);
    for args in [&["check"][..], &["test"], &["test", "--release"]] {
        let r = sowa(&dir, args, b"");
        assert_eq!(r.code, Some(0), "{:?}: {}{}", args, r.text(), r.stderr);
    }
    let r = sowa(&dir, &["check", "--bun"], b"");
    assert!(r.code == Some(1) && r.stderr.contains("nie zna zamiany tekstu na listę"), "{}", r.stderr);
    std::fs::remove_dir_all(dir).unwrap();
}
