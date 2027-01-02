// `sowa build --target js`: moduł .sowa/app.js z funkcjami z src/ bez uprawnień daje to samo co program.
mod wspolne;
use std::path::Path;
use std::process::Command;
use wspolne::*;

fn build_js(dir: &Path, only: &str) -> Out {
    if only.is_empty() { sowa(dir, &["build", "--target", "js"], b"") } else { sowa(dir, &["build", "--target", "js", "--only", only], b"") }
}

// Lista wyrażeń z wynikami jest ta sama co dla `--target wasm`. Map, Float i Bytes zna na razie tylko wasm.
#[test]
fn funkcje_daja_to_samo_co_w_wasm() {
    let dir = functions::functions_project("js-funkcje");
    let o = build_js(&dir, "");
    assert_eq!(o.code, Some(1), "{}", o.text());
    for e in [
        "błąd: src/main.sowa:13: --target js nie zna jeszcze Float\n",
        "błąd: impl/main.impl.sowa:31: --target js nie zna jeszcze Map\n",
        "błąd: impl/main.impl.sowa:32: --target js nie zna jeszcze empty_map\n",
        "--only total,discount wybiera funkcje",
    ] {
        assert!(o.stderr.contains(e), "{e}\n{}", o.stderr);
    }
    assert!(!dir.join(".sowa/app.js").exists());

    let all = "above,countdown,deep,discount,div,inner,later,longest,maker,minus,page,rich,sales.old.paid.all.total,sales.orders.label,sales.orders.status,sales.orders.total,sorted,sum";
    let o = build_js(&dir, all);
    assert_eq!(o.code, Some(0), "{}{}", o.text(), o.stderr);
    assert!(o.text().contains(&format!("funkcje dla JavaScriptu: {}\n", all.replace(',', ", "))), "{}", o.text());
    functions::calls(&dir, "app.js", "pl", functions::PL);
    functions::calls(&dir, "app.js", "en", functions::EN);
    functions::calls(&dir, "app.js", "pl", &[("Object.keys(app).join()", "\"above,countdown,deep,discount,div,inner,later,longest,maker,minus,page,rich,sales,sorted,sum\"")]);

    // Moduł ma tylko wybrane funkcje i to, do czego one dochodzą.
    let o = build_js(&dir, "inner");
    assert_eq!(o.code, Some(0), "{}{}", o.text(), o.stderr);
    let js = std::fs::read_to_string(dir.join(".sowa/app.js")).unwrap();
    assert!(js.contains("function f_discount(") && !js.contains("f_longest") && !js.contains("async"), "{}", js);
    functions::calls(&dir, "app.js", "pl", &[("[Object.keys(app), app.inner(50)]", r#"[["inner"],150]"#)]);
    std::fs::remove_dir_all(dir).unwrap();
}

// Każda konstrukcja, którą zna `--target js`, w jednej funkcji z listą wierszy. main wypisuje te same wiersze.
#[test]
fn wyniki_jak_w_programie() {
    let dir = project("js_module", "wyniki");
    let usual = sowa(&dir, &["run"], b"");
    assert_eq!(usual.code, Some(0), "{}{}", usual.text(), usual.stderr);
    let o = build_js(&dir, "results");
    assert_eq!(o.code, Some(0), "{}{}", o.text(), o.stderr);
    let mut c = Command::new("node");
    c.env("SOWA_LANG", "pl").args(["--input-type=module", "-e"]);
    c.arg("const app = await import('file://' + process.argv[1]); for (const line of app.results()) console.log(line);");
    c.arg(dir.join(".sowa/app.js"));
    let got = run(c, b"");
    assert_eq!(got.code, Some(0), "{}", got.stderr);
    let (got, usual) = (got.text(), usual.text());
    for (n, (a, b)) in got.lines().zip(usual.lines()).enumerate() {
        assert_eq!(a, b, "wiersz {}", n + 1);
    }
    assert_eq!(got, usual);
    assert!(usual.lines().count() > 65, "{}", usual);
    std::fs::remove_dir_all(dir).unwrap();
}

// NoValue jest wbudowane, więc typ, który też je wymienia (np. Json z biblioteki), nie trafia przez to do app.js.
#[test]
fn brak_wartosci_nie_ciagnie_innych_typow() {
    let code = "fn label(day: Int | NoValue) -> String\n  if day is NoValue\n    return \"brak\"\n  return to_string(day)\n\nfn main(terminal: Terminal)\n  terminal.write(label(NoValue))\n";
    let dir = files("js-no-value", &[
        ("sowa.toml", "[project]\nname = \"no_value\"\n"),
        ("src/main.sowa", "type Json = NoValue | Float | Map<String, Json>\n\nfn label(day: Int | NoValue) -> String\n\nfn main(terminal: Terminal)\n"),
        ("impl/main.impl.sowa", code),
    ]);
    let o = build_js(&dir, "label");
    assert_eq!(o.code, Some(0), "{}{}", o.text(), o.stderr);
    functions::calls(&dir, "app.js", "pl", &[("[app.label(null), app.label(3)]", r#"["brak","3"]"#)]);
    std::fs::remove_dir_all(dir).unwrap();
}

// Formularz i link dają stronie ten sam tekst, który dostaje serwer.
#[test]
fn tekst_formularza_jako_rekord() {
    let dir = files(
        "js-formularz",
        &[
            ("sowa.toml", "[project]\nname = \"formularz\"\n"),
            (
                "src/formularz.sowa",
                "type Query\n  text: String(len(value) <= 5)\n  page: Int | NoField\n  tags: List<String>\n\n\
                 type Screen\n  text: String\n  tags: Int\n\ntype Answer = Screen | AskServer\n\nfn change(query: String) -> Answer\n",
            ),
            (
                "impl/formularz.impl.sowa",
                "fn change(query: String) -> Answer\n  match query as Query or AskServer\n    Query q => return Screen(text: q.text, tags: len(q.tags))\n    _ => return AskServer\n",
            ),
        ],
    );
    let o = build_js(&dir, "");
    assert_eq!(o.code, Some(0), "{}{}", o.text(), o.stderr);
    functions::calls(
        &dir,
        "app.js",
        "pl",
        &[
            ("app.change('text=%C5%BC%C3%B3%C5%82w&tags[0]=a&tags[1]=b')", r#"{"text":"żółw","tags":2}"#),
            // W formularzu bez zaznaczonych pól lista jest pusta, a w JSON-ie musi być podana.
            ("app.change('text=a+b')", r#"{"text":"a b","tags":0}"#),
            (r#"app.change('{"text":"a"}')"#, "\"AskServer\""),
            (r#"app.change('{"text":"a","tags":["x"]}')"#, r#"{"text":"a","tags":1}"#),
            ("app.change('text=abcdef')", "\"AskServer\""),
        ],
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn zle_opcje_i_brak_funkcji() {
    let dir = project("../../examples/hello", "js-opcje");
    for (args, code, text) in [
        (&["build", "--target=js", "--only", "main"][..], 1, "--only: main nie jest funkcją dla JavaScriptu"),
        (&["build", "--target=js", "--only=ukryta"], 1, "--only: ukryta nie jest funkcją dla JavaScriptu"),
        (&["build", "--target=js", "--only="], 2, "--only: oczekiwano: nazwy funkcji"),
        (&["build", "--target=wasm", "--only", "main"], 2, "--only działa z sowa build --target js"),
        (&["run", "--only", "main"], 2, "--only działa z sowa build --target js"),
        (&["run", "--target=js"], 2, "--target działa z sowa build"),
        (&["build", "--target=js", "--native"], 2, "--target działa z sowa build"),
    ] {
        let o = sowa(&dir, args, b"");
        assert!(o.code == Some(code) && o.stderr.contains(text), "{:?}: {:?} {}", args, o.code, o.stderr);
    }
    std::fs::remove_dir_all(dir).unwrap();

    let dir = files(
        "js-bez-funkcji",
        &[
            ("sowa.toml", "[project]\nname = \"cicho\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n"),
            ("src/main.sowa", "fn main(terminal: Terminal)\n"),
            ("impl/main.impl.sowa", "fn main(terminal: Terminal)\n  terminal.write(\"a\")\n"),
        ],
    );
    let o = build_js(&dir, "");
    assert!(o.code == Some(1) && o.stderr.contains("cicho: żadna funkcja z src/ nie jest dla JavaScriptu"), "{:?} {}", o.code, o.stderr);
    std::fs::remove_dir_all(dir).unwrap();
}
