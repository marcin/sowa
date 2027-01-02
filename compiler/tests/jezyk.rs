// Język komunikatów: po angielsku, a z `--lang pl` albo SOWA_LANG=pl po polsku. Inne testy mają SOWA_LANG=pl
// z .cargo/config.toml, więc ten ustawia język sam.
mod wspolne;
use std::path::Path;
use std::process::Command;
use wspolne::*;

const TOML: &str = "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n";
const SPEC: &str = "fn main(terminal: Terminal)\n\nfn half(x: Int(value > 0)) -> Int\n  desc Half of x.\n  example half(4) == 3\n  property half(x) > 100\n";
const CODE: &str = "fn main(terminal: Terminal)\n  xs = [1, 2]\n  terminal.write(to_string(at(xs, half(9))) + \"\\n\")\n\nfn half(x: Int(value > 0)) -> Int\n  return x - 2\n";

// `lang`: SOWA_LANG, a bez niego zmiennej nie ma wcale.
fn said(program: &Path, args: &[&str], lang: Option<&str>) -> (Option<i32>, String) {
    let mut c = Command::new(program);
    c.args(args).env_remove("SOWA_LANG");
    if let Some(l) = lang {
        c.env("SOWA_LANG", l);
    }
    let o = run(c, b"");
    (o.code, o.text() + &o.stderr)
}

fn sowa_in(args: &[&str], lang: Option<&str>) -> (Option<i32>, String) {
    said(Path::new(env!("CARGO_BIN_EXE_sowa")), args, lang)
}

// Angielski tekst bez polskich liter. Projekty w tym pliku same ich nie mają.
fn english(text: &str) {
    let line = text.lines().find(|l| l.contains(|c| "ąćęłńóśźżĄĆĘŁŃÓŚŹŻ".contains(c)));
    assert!(line.is_none(), "polski tekst w angielskim komunikacie: {}", line.unwrap());
}

#[test]
fn domyslnie_po_angielsku() {
    let dir = files("jezyk", &[("sowa.toml", TOML), ("src/main.sowa", SPEC), ("impl/main.impl.sowa", CODE)]);
    let d = dir.to_str().unwrap();
    let cases: &[(&str, i32, &[&str], &[&str])] = &[
        ("check", 0, &["app: OK (1 .sowa file, 1 .impl.sowa file, 0 .test.sowa files, 0 files in docs/)\n"], &["app: w porządku (1 plik .sowa, "]),
        (
            "test",
            1,
            &["FAIL src/main.sowa:5: example (half)\n    half(4) == 3\n    left side:  2\n    right side: 3\n", "    case 1 of 100:\n", "2 of 2 tests fail. Passing: examples: 0, "],
            &["BŁĄD src/main.sowa:5: przykład (half)\n    half(4) == 3\n    lewa strona:  2\n    prawa strona: 3\n", "    przypadek 1 ze 100:\n", "2 z 2 testów nie przechodzi. Przechodzą: przykłady: 0, "],
        ),
        ("run", 1, &["ERROR impl/main.impl.sowa:3: at: index 7 is outside a list of length 2\n"], &["BŁĄD impl/main.impl.sowa:3: at: indeks 7 poza listą o długości 2\n"]),
        ("bogus", 2, &["unknown command bogus\n"], &["nieznane polecenie bogus\n"]),
    ];
    for (command, code, en, pl) in cases {
        for (args, lang, want) in [
            (vec![*command, d], None, en),
            (vec![*command, d], Some("en"), en),
            (vec![*command, "--lang", "en", d], Some("pl"), en),
            (vec![*command, d], Some("pl"), pl),
            (vec![*command, "--lang", "pl", d], None, pl),
            (vec!["--lang=pl", *command, d], Some("en"), pl),
        ] {
            let (got, text) = sowa_in(&args, lang);
            assert_eq!(got, Some(*code), "{args:?} {lang:?}: {text}");
            for w in *want {
                assert!(text.contains(w), "{args:?} {lang:?}: nie ma {w:?} w:\n{text}");
            }
            if std::ptr::eq(want, en) {
                english(&text);
            }
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn warunki_w_typach() {
    let spec = "type Percent = Int(value >= 0 && value <= 100)\n\ntype Offer\n  pct: Percent\n\nfn main(terminal: Terminal)\n";
    let code = |low: &str| {
        format!(
            "fn main(terminal: Terminal)\n  n = len(terminal.args())\n  offer = Offer(pct: n)\n  terminal.write(to_string(cut(offer.pct, n)))\n  \
             terminal.write(to_string(cut(150, 1)))\n\nfn cut(pct: Percent, low: Int({low} > 0)) -> Int(value >= 0)\n  return 0 - pct - low\n"
        )
    };
    let cases: [(&str, &[&str], &[&str]); 3] = [
        (
            "value",
            &[
                "warning: impl/main.impl.sowa:3: Offer has field pct: Percent, and it is not known whether n fits\n",
                "warning: impl/main.impl.sowa:4: cut has parameter low: Int(value > 0), and it is not known whether n fits\n",
                "error: impl/main.impl.sowa:5: cut has parameter pct: Percent, but 150 never fits\n",
                "error: impl/main.impl.sowa:8: cut has result Int(value >= 0), but what it returns here never fits\n",
                "app: 2 errors\n",
            ],
            &[
                "uwaga: impl/main.impl.sowa:3: Offer ma pole pct: Percent, a nie wiadomo, czy n pasuje\n",
                "uwaga: impl/main.impl.sowa:4: cut ma parametr low: Int(value > 0), a nie wiadomo, czy n pasuje\n",
                "błąd: impl/main.impl.sowa:5: cut ma parametr pct: Percent, a 150 nigdy nie pasuje\n",
                "błąd: impl/main.impl.sowa:8: cut ma wynik Int(value >= 0), a to, co tu zwraca, nigdy nie pasuje\n",
                "app: 2 błędy\n",
            ],
        ),
        ("low", &["unknown name low; in the type of a parameter its value is called `value`\n"], &["nieznana nazwa low; w typie parametru jego wartość nazywa się `value`\n"]),
        (
            "value > 0), value: Int, more: Int(value",
            &["error: impl/main.impl.sowa:7: in a type condition `value` is the value being checked; give the other `value` a different name\n"],
            &["błąd: impl/main.impl.sowa:7: w warunku typu `value` to sprawdzana wartość; drugie `value` nazwij inaczej\n"],
        ),
    ];
    for (i, (low, en, pl)) in cases.into_iter().enumerate() {
        let dir = files(&format!("jezyk-warunki-{i}"), &[("sowa.toml", TOML), ("src/main.sowa", spec), ("impl/main.impl.sowa", &code(low))]);
        for (lang, want) in [(None, en), (Some("pl"), pl)] {
            let (got, text) = sowa_in(&["check", dir.to_str().unwrap()], lang);
            assert_eq!(got, Some(1), "{low} {lang:?}: {text}");
            for w in want {
                assert!(text.contains(w), "{low} {lang:?}: nie ma {w:?} w:\n{text}");
            }
            if lang.is_none() {
                english(&text);
            }
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn modul_javascriptu() {
    let spec = "fn half(x: Int) -> Int\n\nfn mean(x: Int) -> Float\n";
    let code = "fn half(x: Int) -> Int\n  return x / 2\n\nfn mean(x: Int) -> Float\n  return to_float(x)\n";
    let dir = files("jezyk-js", &[("sowa.toml", "[project]\nname = \"app\"\n"), ("src/app.sowa", spec), ("impl/app.impl.sowa", code)]);
    let d = dir.to_str().unwrap();
    let cases: [(&[&str], i32, &[&str], &[&str]); 7] = [
        (&["--only", "half"], 0, &["app: saved ", "app: functions for JavaScript: half\n"], &["app: zapisano ", "app: funkcje dla JavaScriptu: half\n"]),
        (
            &[],
            1,
            &["error: impl/app.impl.sowa:5: --target js does not support to_float yet\n", "--only total,discount picks functions that do without it"],
            &["błąd: impl/app.impl.sowa:5: --target js nie zna jeszcze to_float\n", "--only total,discount wybiera funkcje, które się bez tego obejdą"],
        ),
        (&["--only", "other"], 1, &["--only: other is not a function for JavaScript"], &["--only: other nie jest funkcją dla JavaScriptu"]),
        (&["--only="], 2, &["--only: expected function names"], &["--only: oczekiwano: nazwy funkcji"]),
        (&["--native"], 2, &["--target works with sowa build"], &["--target działa z sowa build"]),
        (&["--target", "arm"], 2, &["--target: expected wasm, js, ios, ios-simulator or android"], &["--target: oczekiwano: wasm, js, ios, ios-simulator albo android"]),
        (&["--target", "wasm", "--only", "half"], 2, &["--only works with sowa build --target js"], &["--only działa z sowa build --target js"]),
    ];
    for (more, code, en, pl) in cases {
        let target: &[&str] = if more.contains(&"wasm") { &[] } else { &["--target", "js"] };
        let args: Vec<&str> = ["build"].iter().chain(target).chain(more).copied().chain([d]).collect();
        for (lang, want) in [(None, en), (Some("pl"), pl)] {
            let (got, text) = sowa_in(&args, lang);
            assert_eq!(got, Some(code), "{args:?} {lang:?}: {text}");
            for w in want {
                assert!(text.contains(w), "{args:?} {lang:?}: nie ma {w:?} w:\n{text}");
            }
            if lang.is_none() {
                english(&text);
            }
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn pomoc_i_nieznany_jezyk() {
    let (code, en) = sowa_in(&["--help"], None);
    assert!(code == Some(0) && en.starts_with("usage: sowa <command> [DIRECTORY]\n"), "{en}");
    english(&en);
    let (code, pl) = sowa_in(&["--help"], Some("pl"));
    assert!(code == Some(0) && pl.starts_with("użycie: sowa <polecenie> [KATALOG]\n"), "{pl}");
    // Obie pomoce opisują te same polecenia i opcje.
    let names = |text: &str| -> Vec<String> {
        let mut all: Vec<String> = text.lines().filter_map(|l| l.strip_prefix("  ").filter(|l| !l.starts_with(' '))?.split(' ').next().map(str::to_string)).collect();
        all.sort();
        all
    };
    let commands = |text: &str| names(text).into_iter().filter(|n| ["ask", "add", "build", "check", "review", "run", "test"].contains(&n.as_str())).count();
    assert!(commands(&en) >= 7 && commands(&en) == commands(&pl), "{:?}\n{:?}", names(&en), names(&pl));

    let version = format!("sowa {}\n", env!("CARGO_PKG_VERSION"));
    assert_eq!(sowa_in(&["--version"], None), (Some(0), version.clone()));
    assert_eq!(sowa_in(&["--version"], Some("pl")), (Some(0), version));

    for (args, lang) in [(vec!["check", "--lang", "de"], None), (vec!["check"], Some("de"))] {
        let (code, text) = sowa_in(&args, lang);
        assert_eq!((code, text.contains("unknown language de: --lang and SOWA_LANG take en or pl")), (Some(2), true), "{args:?}: {text}");
    }
}

// Język komunikatów wybiera się przy uruchomieniu programu, więc zbudowany program jest ten sam.
// Backend dla Buna usunięto, więc jego opcja jest taka sama jak każda nieistniejąca.
#[test]
fn nieznana_opcja() {
    for command in ["check", "build", "run", "test"] {
        for option in ["--bun", "--bogus"] {
            for (lang, want) in [("en", "unknown option"), ("pl", "nieznana opcja")] {
                let (code, text) = sowa_in(&[command, option, "brak-takiego-katalogu"], Some(lang));
                assert_eq!(code, Some(2), "{command} {option}: {text}");
                assert!(text.starts_with(&format!("{want} {option}\n\n")), "{command} {option}: {text}");
                assert_eq!(text.matches("--bun").count(), usize::from(option == "--bun"), "{text}");
            }
        }
    }
}

#[test]
fn program_jest_ten_sam_w_obu_jezykach() {
    let dir = files("jezyk-program", &[("sowa.toml", TOML), ("src/main.sowa", SPEC), ("impl/main.impl.sowa", CODE)]);
    let d = dir.to_str().unwrap();
    for (name, native) in [("app_rs", false), ("app", true)] {
        if !EXES.contains(&name) {
            continue;
        }
        let app = dir.join(".sowa").join(name);
        let made = ["en", "pl"].map(|lang| {
            let _ = std::fs::remove_file(&app);
            let args = if native { vec!["build", "--native", "--lang", lang, d] } else { vec!["build", "--lang", lang, d] };
            let (code, text) = sowa_in(&args, None);
            assert_eq!(code, Some(0), "{args:?}: {text}");
            std::fs::read(&app).unwrap()
        });
        assert!(made[0] == made[1], "{name}: inny program po angielsku i po polsku");
        assert_eq!(said(&app, &[], None), (Some(1), "program error: at: index 7 is outside a list of length 2\n".into()), "{name}");
        assert_eq!(said(&app, &[], Some("pl")), (Some(1), "błąd programu: at: indeks 7 poza listą o długości 2\n".into()), "{name}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// W każdej parze t!(…) i tr(…) pierwszy tekst jest po angielsku.
#[test]
fn pierwszy_tekst_pary_jest_angielski() {
    fn sources(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
            if e.is_dir() {
                sources(&e, out);
            } else if e.extension().is_some_and(|x| x == "rs") {
                out.push(e);
            }
        }
    }
    let mut all = Vec::new();
    sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all);
    let mut pairs = 0;
    for file in all {
        let text = std::fs::read_to_string(&file).unwrap();
        for start in ["t!(", "tr("] {
            // Bez format!( i innych nazw, które tak się kończą.
            for (at, _) in text.match_indices(start).filter(|(at, _)| !text[..*at].ends_with(|c: char| c.is_alphanumeric() || c == '_')) {
                let Some(rest) = text[at + start.len()..].trim_start().strip_prefix('"') else { continue };
                let mut end = 0;
                while !rest[end..].starts_with('"') {
                    let c = rest[end..].chars().next().unwrap();
                    end += c.len_utf8();
                    if c == '\\' {
                        end += rest[end..].chars().next().unwrap().len_utf8();
                    }
                }
                let line = text[..at].matches('\n').count() + 1;
                let polish = rest[..end].contains(|c| "ąćęłńóśźżĄĆĘŁŃÓŚŹŻ".contains(c));
                assert!(!polish, "{}:{line}: {}", file.display(), &rest[..end]);
                pairs += 1;
            }
        }
    }
    assert!(pairs > 1000, "test nie znalazł komunikatów: {pairs}");
}
