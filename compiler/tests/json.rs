// JSON w postaci, w jakiej zapisuje go Sowa, czyta się krótszą drogą, prosto do wartości, a rekordy z db.all
// prosto do struktur. Każdy inny JSON idzie drogą zwykłą. Wynik ma być zawsze ten sam.
mod wspolne;
use wspolne::*;

// Program czyta wartość jako pole każdego z typów dwa razy: z samym polem `v` i z nieznanym polem przed nim,
// czyli drogą krótszą i zwykłą. Różnicę wypisuje słowem RÓŻNICA.
#[test]
fn obie_drogi_czytaja_tak_samo() {
    let dir = project("json", "drogi");
    let fast = sowa(&dir, &["test"], b"");
    assert_eq!(fast.code, Some(0), "{}{}", fast.text(), fast.stderr);
    same("sowa test", &fast, &sowa(&dir, &["test", "--release"], b""));

    let want = std::fs::read_to_string(dir.join("wyniki.txt")).unwrap();
    let input: String = want.lines().filter_map(|l| l.split_once(" →")).map(|(v, _)| format!("{}\n", v)).collect();
    for args in [&["run"][..], &["run", "--release"]] {
        let r = sowa(&dir, args, input.as_bytes());
        assert_eq!(r.code, Some(0), "{:?}: {}", args, r.stderr);
        for (got, want) in r.text().lines().zip(want.lines()) {
            assert_eq!(got, want, "{:?}", args);
        }
        assert_eq!(r.text(), want, "{:?}", args);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// db.all<Item>, gdy w kolekcji leży coś zapisanego innym typem: wynik albo ten sam błąd w obu programach.
#[test]
fn wiersze_innego_typu() {
    const TITLE: &str = "nie jest String(len(value) > 0 && value == trim(value)) (warunek)";
    let dir = project("json", "wiersze");
    let max = r#"{"id":9007199254740991,"title":"x","done":true,"order":-9007199254740991}"#;
    let cases = [
        (r#"{"id":1,"title":"a","done":true,"order":-5}"#, Ok(r#"{"id":1,"title":"a","done":true,"order":-5}"#)),
        (max, Ok(max)),
        (r#"{"order":2,"done":false,"title":"\"c\"","id":2}"#, Ok(r#"{"id":2,"title":"\"c\"","done":false,"order":2}"#)),
        (r#"{"id":3,"title":"x","done":true,"order":1,"more":[1,2]}"#, Ok(r#"{"id":3,"title":"x","done":true,"order":1}"#)),
        (r#"{"id":3,"title":"x","done":true}"#, Err("Item: brak pola order".into())),
        (r#"{}"#, Err("Item: brak pola id".into())),
        (r#"{"id":0,"title":"x","done":true,"order":1}"#, Err("0 nie jest Int(value > 0) (warunek)".into())),
        (r#"{"id":3,"title":"","done":true,"order":1}"#, Err(format!("\"\" {}", TITLE))),
        (r#"{"id":3,"title":" x","done":true,"order":1}"#, Err(format!("\" x\" {}", TITLE))),
        (r#"{"id":"3","title":"x","done":true,"order":1}"#, Err("dane nie pasują do Int: \"3\"".into())),
        (r#"{"id":3,"title":4,"done":true,"order":1}"#, Err("dane nie pasują do String: 4".into())),
        (r#"{"id":3,"title":"x","done":null,"order":1}"#, Err("dane nie pasują do Bool: null".into())),
    ];
    let exes = build(&dir);
    for (row, want) in cases {
        let line = format!("{{\"row\":{}}}\n", row);
        let built = exes.iter().map(|exe| run(std::process::Command::new(exe), line.as_bytes()));
        for r in std::iter::once(sowa(&dir, &["run"], line.as_bytes())).chain(built) {
            match &want {
                Ok(item) => assert_eq!((r.code, r.text()), (Some(0), format!("[{}]\n", item)), "{}: {}", row, r.stderr),
                Err(e) => assert_eq!((r.code, bare(&r.stderr).trim_end()), (Some(1), &*format!("błąd programu: kolekcja items: {}", e)), "{}", row),
            }
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

const TOML: &str = "[project]\nname = \"p\"\n\n[resources]\ndb = { type = \"Db\", url = \"memory\" }\nterminal = { type = \"Terminal\" }\n";

// Dane z zewnątrz mają najwyżej 1000 poziomów, także w polach, których typ nie zna. Bazy to nie dotyczy.
#[test]
fn glebokosc() {
    let src = "type Nest\n  sub: List<Nest>\n\nfn main(db: Db, terminal: Terminal)\n";
    let imp = r#"type Saved
  items: List<Nest>

fn main(db: Db, terminal: Terminal)
  for line in terminal.lines()
    terminal.write(saved(line, db) + "\n")

fn saved(line: String, db: Db) -> String
  nest = line as Nest or return "nie"
  // W bazie ta sama wartość leży głębiej, niż wolno danym z zewnątrz.
  db.save("nests", key: 1, value: Saved(items: [nest]))
  return to_string(len(db.all<Saved>("nests")))
"#;
    let dir = files("json-glebokosc", &[("sowa.toml", TOML), ("src/main.sowa", src), ("impl/main.impl.sowa", imp)]);
    // Każdy rekord to dwa poziomy: obiekt i lista.
    let nest = |n: usize| format!("{}{}", "{\"sub\":[".repeat(n), "]}".repeat(n));
    let other = |n: usize| format!("{{\"sub\":[],\"x\":{}{}}}", "[".repeat(n), "]".repeat(n));
    let input = [nest(500), nest(501), other(999), other(1000)].join("\n") + "\n";
    for args in [&["run"][..], &["run", "--release"]] {
        let r = sowa(&dir, args, input.as_bytes());
        assert_eq!((r.code, r.text().as_str()), (Some(0), "1\nnie\n1\nnie\n"), "{:?}: {}", args, r.stderr);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Tekst, który nie zaczyna się od { ani [, to dane formularza. Tam liczby są tekstem, a w JSON-ie nie.
#[test]
fn formularz() {
    let src = "type Form\n  id: Int | NoField\n  share: Float | NoValue\n  name: String | NoField\n\nfn main(db: Db, terminal: Terminal)\n";
    let imp = r#"fn main(db: Db, terminal: Terminal)
  for line in terminal.lines()
    terminal.write(read(line) + "\n")

fn read(line: String) -> String
  form = line as Form or return "nie"
  return to_json(form)
"#;
    let dir = files("json-formularz", &[("sowa.toml", TOML), ("src/main.sowa", src), ("impl/main.impl.sowa", imp)]);
    let cases = [
        ("id=5&share=0.5&name=a+b%21", r#"{"id":5,"share":0.5,"name":"a b!"}"#),
        ("id=007&utm_source=x&debug", r#"{"id":7,"share":null}"#),
        ("name=", r#"{"share":null,"name":""}"#),
        ("", r#"{"share":null}"#),
        ("id=x", "nie"),
        ("id=1.0", "nie"),
        ("name=%ff", "nie"),
        ("name=%4", "nie"),
        ("name=%+4", "nie"),
        // Bez = to zwykły tekst, a nie formularz, w którym brakuje wszystkich pól.
        ("debug", "nie"),
        ("nie json", "nie"),
        ("\"a\"", "nie"),
        ("5", "nie"),
        (r#"{"id":5,"share":0.5}"#, r#"{"id":5,"share":0.5}"#),
        (r#"{"id":"5"}"#, "nie"),
        (r#"{"share":"0.5"}"#, "nie"),
        ("[]", "nie"),
    ];
    let input: String = cases.iter().map(|(line, _)| format!("{}\n", line)).collect();
    for args in [&["run"][..], &["run", "--release"]] {
        let r = sowa(&dir, args, input.as_bytes());
        assert_eq!(r.code, Some(0), "{:?}: {}", args, r.stderr);
        let got = r.text();
        for ((line, want), got) in cases.iter().zip(got.lines()) {
            assert_eq!(got, *want, "{:?}: {:?}", args, line);
        }
        assert_eq!(got.lines().count(), cases.len(), "{:?}", args);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Typy, które zawierają same siebie. A i B różnią się dopiero ostatnim polem, więc do tego samego obiektu
// prowadzi wiele dróg.
const DEEP: &str = r#"type Line
  name: String
  count: Int | NoField
type Tree
  n: Tree | NoValue
  at: Line | String | NoField
  lines: List<Line>
type A
  n: A | B | NoValue
  x: Int
type B
  n: A | B | NoValue
  y: Int

fn main(db: Db, terminal: Terminal)
"#;

// Nazwy pól z kropkami i nawiasami, np. lines[0].name.
#[test]
fn formularz_zagniezdzony() {
    let imp = r#"fn main(db: Db, terminal: Terminal)
  for line in terminal.lines()
    terminal.write(read(line) + "\n")

fn read(line: String) -> String
  tree = line as Tree or return "nie"
  return to_json(tree)
"#;
    let dir = files("json-zagniezdzony", &[("sowa.toml", TOML), ("src/main.sowa", DEEP), ("impl/main.impl.sowa", imp)]);
    let lines = r#"{"n":null,"lines":[{"name":"a","count":2},{"name":"b"}]}"#;
    let cases = [
        ("lines[0].name=a&lines[1].name=b&lines[0].count=2", lines),
        // O kolejności na liście decydują numery, także z przerwami.
        ("lines[10].name=b&lines[9].name=a&lines[9].count=2", lines),
        ("lines[01].name=b&lines[0].name=a&lines.0.count=2", lines),
        ("lines[0].name=x&lines[0].name=a&lines[0].count=2&lines[1].name=b", lines),
        ("lines[a].name=a", "nie"),
        ("lines[0]=a", "nie"),
        ("n.n.n.n=", "nie"),
        ("n.x=&n.n.x=", r#"{"n":{"n":{"n":null,"lines":[]},"lines":[]},"lines":[]}"#),
        // Ta sama nazwa jako wartość i jako obiekt: liczy się to, co przyszło później.
        ("at=x", r#"{"n":null,"at":"x","lines":[]}"#),
        ("at=x&at.name=y", r#"{"n":null,"at":{"name":"y"},"lines":[]}"#),
        ("at.name=y&at=x", r#"{"n":null,"at":"x","lines":[]}"#),
        ("at.name=y&at=x&at.count=3", "nie"),
        ("at.name=y&at=x&at.name=z&at.count=3", r#"{"n":null,"at":{"name":"z","count":3},"lines":[]}"#),
    ];
    let input: String = cases.iter().map(|(line, _)| format!("{}\n", line)).collect();
    for args in [&["run"][..], &["run", "--release"]] {
        let r = sowa(&dir, args, input.as_bytes());
        assert_eq!(r.code, Some(0), "{:?}: {}", args, r.stderr);
        for ((line, want), got) in cases.iter().zip(r.text().lines()) {
            assert_eq!(got, *want, "{:?}: {:?}", args, line);
        }
        assert_eq!(r.text().lines().count(), cases.len(), "{:?}", args);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// W JSON-ie lista to tylko [...], także w polu rekordu i w unii ze słownikiem. Obiekt z kluczami 0, 1, ... jest listą
// tylko w formularzu, gdzie tak zapisuje się items[0]=5.
#[test]
fn obiekt_to_nie_lista() {
    let src = r#"type Box
  id: Int
  items: List<Int>
type Errors
  found: List<Int> | Map<String, Int>
type Nested
  size: Int
  rows: List<List<Int> | Map<String, Int>>

fn main(db: Db, terminal: Terminal)
"#;
    let imp = r#"fn main(db: Db, terminal: Terminal)
  for line in terminal.lines()
    terminal.write(read(line) + "\n")

fn read(line: String) -> String
  errors = line as Errors or return nested(line)
  return kind(errors.found) + to_json(errors)

fn nested(line: String) -> String
  nested = line as Nested or return box(line)
  var out = ""
  for row in nested.rows
    out = out + kind(row)
  return out + to_json(nested)

fn box(line: String) -> String
  return to_json(line as Box or return "nie")

fn kind(found: List<Int> | Map<String, Int>) -> String
  match found
    List xs => return "lista " + to_string(len(xs)) + " "
    Map m => return "słownik " + to_string(len(m)) + " "
"#;
    let dir = files("json-obiekt", &[("sowa.toml", TOML), ("src/main.sowa", src), ("impl/main.impl.sowa", imp)]);
    let cases = [
        (r#"{"id":1,"items":[]}"#, r#"{"id":1,"items":[]}"#),
        (r#"{"id":1,"items":[5]}"#, r#"{"id":1,"items":[5]}"#),
        (r#"{"id":1,"items":{}}"#, "nie"),
        (r#"{"id":1,"items":{"0":5}}"#, "nie"),
        // Nieznane pole kieruje odczyt na drugą, wolniejszą drogę.
        (r#"{"id":1,"x":1,"items":{}}"#, "nie"),
        (r#"{"found":[]}"#, r#"lista 0 {"found":[]}"#),
        (r#"{"found":{}}"#, r#"słownik 0 {"found":{}}"#),
        (r#"{"x":1,"found":{}}"#, r#"słownik 0 {"found":{}}"#),
        (r#"{"found":{"0":5}}"#, r#"słownik 1 {"found":{"0":5}}"#),
        (r#"{"found":{"a":5}}"#, r#"słownik 1 {"found":{"a":5}}"#),
        (r#"{"found":{"0":"x"}}"#, "nie"),
        (r#"{"size":4,"rows":[{},[],{"1":2},[3]]}"#, r#"słownik 0 lista 0 słownik 1 lista 1 {"size":4,"rows":[{},[],{"1":2},[3]]}"#),
        ("id=1&items[0]=5&items[1]=6", r#"{"id":1,"items":[5,6]}"#),
        ("id=1&items.0=5", r#"{"id":1,"items":[5]}"#),
        ("id=1&items[a]=5", "nie"),
    ];
    let input: String = cases.iter().map(|(line, _)| format!("{}\n", line)).collect();
    let mut ways = vec![&["run"][..], &["run", "--release"]];
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        ways.push(&["run", "--native"]);
    }
    for args in ways {
        let r = sowa(&dir, args, input.as_bytes());
        assert_eq!(r.code, Some(0), "{:?}: {}", args, r.stderr);
        for ((line, want), got) in cases.iter().zip(r.text().lines()) {
            assert_eq!(got, *want, "{:?}: {:?}", args, line);
        }
        assert_eq!(r.text().lines().count(), cases.len(), "{:?}", args);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// W JSON-ie pole z listą musi być, jak każde inne. W formularzu jego brak to pusta lista, jeśli pozwala na to warunek.
#[test]
fn brak_pola_z_lista() {
    let src = r#"type Order
  id: Int
  lines: List<Line>
type Line
  name: String
  tags: List<String>(len(value) > 0)
type Places
  page: Int
  results: List<Int> | NoField
  note: List<Int> | NoValue

fn main(db: Db, terminal: Terminal)
"#;
    let imp = r#"fn main(db: Db, terminal: Terminal)
  for line in terminal.lines()
    terminal.write(read(line) + "\n")

fn read(line: String) -> String
  order = line as Order or return orders(line)
  return to_json(order)

fn orders(line: String) -> String
  orders = line as List<Order> or return tagged(line)
  return to_json(orders)

fn tagged(line: String) -> String
  tagged = line as Line or return named(line)
  return to_json(tagged)

fn named(line: String) -> String
  named = line as Map<String, Line> or return places(line)
  return to_json(named)

fn places(line: String) -> String
  return to_json(line as Places or return "nie")
"#;
    let dir = files("json-brak-listy", &[("sowa.toml", TOML), ("src/main.sowa", src), ("impl/main.impl.sowa", imp)]);
    let cases = [
        (r#"{"id":1,"lines":[]}"#, r#"{"id":1,"lines":[]}"#),
        (r#"{"id":1}"#, "nie"),
        // Nieznane pole kieruje odczyt na drugą, wolniejszą drogę.
        (r#"{"x":1,"id":1}"#, "nie"),
        (r#"{"id":1,"lines":null}"#, "nie"),
        (r#"[{"id":1,"lines":[]},{"id":2}]"#, "nie"),
        ("id=1", r#"{"id":1,"lines":[]}"#),
        (r#"{"name":"a","tags":["x"]}"#, r#"{"name":"a","tags":["x"]}"#),
        (r#"{"name":"a"}"#, "nie"),
        (r#"{"x":1,"name":"a"}"#, "nie"),
        ("name=a", "nie"),
        ("name=a&tags[0]=x", r#"{"name":"a","tags":["x"]}"#),
        ("id=1&lines[0].name=a", "nie"),
        (r#"{"id":1,"lines":[{"name":"a"}]}"#, "nie"),
        (r#"{"k":{"name":"a"}}"#, "nie"),
        (r#"{"k":{"name":"a","tags":["x"]}}"#, r#"{"k":{"name":"a","tags":["x"]}}"#),
        (r#"{"page":1}"#, r#"{"page":1,"note":null}"#),
        (r#"{"x":1,"page":1}"#, r#"{"page":1,"note":null}"#),
        (r#"{"page":1,"results":[],"note":[1]}"#, r#"{"page":1,"results":[],"note":[1]}"#),
    ];
    let input: String = cases.iter().map(|(line, _)| format!("{}\n", line)).collect();
    let mut ways = vec![&["run"][..], &["run", "--release"]];
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        ways.push(&["run", "--native"]);
    }
    for args in ways {
        let r = sowa(&dir, args, input.as_bytes());
        assert_eq!(r.code, Some(0), "{:?}: {}", args, r.stderr);
        for ((line, want), got) in cases.iter().zip(r.text().lines()) {
            assert_eq!(got, *want, "{:?}: {:?}", args, line);
        }
        assert_eq!(r.text().lines().count(), cases.len(), "{:?}", args);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Czas odczytu rośnie razem z długością danych, a nie z jej kwadratem ani z liczbą dróg przez typy. Inaczej jedno
// krótkie zapytanie zatrzymałoby serwer: te dane dawniej czytały się minutami albo bez końca.
#[test]
fn dane_zlosliwe() {
    let imp = r#"fn main(db: Db, terminal: Terminal)
  for line in terminal.lines()
    terminal.write(tree(line) + " " + pair(line) + "\n")

fn tree(line: String) -> String
  match line as Tree or NoValue
    NoValue => return "nie"
    _ => return "tak"

fn pair(line: String) -> String
  match line as A or NoValue
    NoValue => return "nie"
    _ => return "tak"
"#;
    let dir = files("json-zlosliwe", &[("sowa.toml", TOML), ("src/main.sowa", DEEP), ("impl/main.impl.sowa", imp)]);
    let form = |n: usize, end: &str| format!("{}{}", "n.".repeat(n), end);
    let json = |n: usize, end: &str, rest: &str| format!("{}{}{}", "{\"n\":".repeat(n), end, format!("{}}}", rest).repeat(n));
    let keys = |start: &str| (0..100_000).map(|i| format!("{}k{}=", start, i)).collect::<Vec<_>>().join("&");
    let cases = [
        // Pole w rekordzie na 1000. poziomie jeszcze się mieści, a na 1001. już nie.
        (form(999, "x=1"), "tak nie"),
        (form(1000, "x=1"), "nie nie"),
        (form(999, "n=1"), "nie nie"),
        (form(500_000, "n=1"), "nie nie"),
        (keys(""), "tak nie"),
        (keys("n."), "tak nie"),
        (json(998, r#"{"lines":[]}"#, r#","lines":[]"#), "tak nie"),
        (json(999, r#"{"lines":[]}"#, r#","lines":[]"#), "nie nie"),
        (json(999, "1", ""), "nie nie"),
        // Komunikat o błędzie powstaje na każdym poziomie, więc nie może zawierać całego tekstu.
        (json(999, &format!("\"{}\"", "x".repeat(20_000_000)), ""), "nie nie"),
        (json(900, r#"{"y":1,"lines":[]}"#, r#","x":1,"lines":[]"#), "tak tak"),
        (json(900, r#"{"x":1,"lines":[]}"#, r#","x":1,"y":1,"lines":[]"#), "tak tak"),
        (json(900, r#"{"n":7,"x":1,"y":1}"#, r#","x":1,"y":1"#), "nie nie"),
    ];
    let input: String = cases.iter().map(|(line, _)| format!("{}\n", line)).collect();
    let exes = build(&dir);
    // Ostatni przebieg to `.sowa/app` z `--native`, tam gdzie działa.
    let app = exes.iter().find(|e| e.ends_with("app"));
    let mut runs = vec![("sowa run", &["run"][..], None), ("sowa build", &["run", "--release"], None)];
    runs.extend(app.map(|exe| ("sowa build --native", &[][..], Some(exe))));
    for (name, args, exe) in runs {
        let t = std::time::Instant::now();
        let r = match exe {
            Some(exe) => {
                let mut c = std::process::Command::new(exe);
                c.current_dir(&dir);
                run(c, input.as_bytes())
            }
            None => sowa(&dir, args, input.as_bytes()),
        };
        assert_eq!(r.code, Some(0), "{}: {}", name, r.stderr);
        for ((line, want), got) in cases.iter().zip(r.text().lines()) {
            assert_eq!(got, *want, "{}: {}", name, &line[..line.len().min(60)]);
        }
        assert_eq!(r.text().lines().count(), cases.len(), "{}", name);
        assert!(t.elapsed().as_secs() < 10, "{}: {:?}", name, t.elapsed());
    }
    std::fs::remove_dir_all(dir).unwrap();
}
