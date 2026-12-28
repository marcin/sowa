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
    const TITLE: &str = "nie jest String(len(α) > 0 && α == trim(α)) (warunek)";
    let dir = project("json", "wiersze");
    let max = r#"{"id":9007199254740991,"title":"x","done":true,"order":-9007199254740991}"#;
    let cases = [
        (r#"{"id":1,"title":"a","done":true,"order":-5}"#, Ok(r#"{"id":1,"title":"a","done":true,"order":-5}"#)),
        (max, Ok(max)),
        (r#"{"order":2,"done":false,"title":"\"c\"","id":2}"#, Ok(r#"{"id":2,"title":"\"c\"","done":false,"order":2}"#)),
        (r#"{"id":3,"title":"x","done":true,"order":1,"more":[1,2]}"#, Ok(r#"{"id":3,"title":"x","done":true,"order":1}"#)),
        (r#"{"id":3,"title":"x","done":true}"#, Err("Item: brak pola order".into())),
        (r#"{}"#, Err("Item: brak pola id".into())),
        (r#"{"id":0,"title":"x","done":true,"order":1}"#, Err("0 nie jest Int(α > 0) (warunek)".into())),
        (r#"{"id":3,"title":"","done":true,"order":1}"#, Err(format!("\"\" {}", TITLE))),
        (r#"{"id":3,"title":" x","done":true,"order":1}"#, Err(format!("\" x\" {}", TITLE))),
        (r#"{"id":"3","title":"x","done":true,"order":1}"#, Err("dane nie pasują do Int: \"3\"".into())),
        (r#"{"id":3,"title":4,"done":true,"order":1}"#, Err("dane nie pasują do String: 4".into())),
        (r#"{"id":3,"title":"x","done":null,"order":1}"#, Err("dane nie pasują do Bool: null".into())),
    ];
    let built = sowa(&dir, &["build"], b"");
    assert_eq!(built.code, Some(0), "{}", built.stderr);
    for (row, want) in cases {
        let line = format!("{{\"row\":{}}}\n", row);
        let app = std::process::Command::new(dir.join(".sowa/app_rs"));
        for r in [sowa(&dir, &["run"], line.as_bytes()), run(app, line.as_bytes())] {
            match &want {
                Ok(item) => assert_eq!((r.code, r.text()), (Some(0), format!("[{}]\n", item)), "{}: {}", row, r.stderr),
                Err(e) => assert_eq!((r.code, r.stderr.trim_end()), (Some(1), &*format!("błąd programu: {}", e)), "{}", row),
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
    let dir = files("json-glebokosc", &[("sowa.toml", TOML), ("src/main.sowa", src), ("impl/main.sowa", imp)]);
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
    let dir = files("json-formularz", &[("sowa.toml", TOML), ("src/main.sowa", src), ("impl/main.sowa", imp)]);
    let cases = [
        ("id=5&share=0.5&name=a+b%21", r#"{"id":5,"share":0.5,"name":"a b!"}"#),
        ("id=007&utm_source=x&debug", r#"{"id":7,"share":null}"#),
        ("name=", r#"{"share":null,"name":""}"#),
        ("", r#"{"share":null}"#),
        ("id=x", "nie"),
        ("id=1.0", "nie"),
        ("name=%ff", "nie"),
        ("name=%4", "nie"),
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
