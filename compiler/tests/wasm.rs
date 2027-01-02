// `sowa build --target wasm`: program działa w Node przez .sowa/sowa.js tak samo jak zwykły, a czego nie da się
// zbudować, o tym mówi zrozumiały błąd. Małe programy z tests/natywny/ sprawdza tak samo natywny.rs.
mod wspolne;
use std::path::Path;
use std::process::Command;
use wspolne::*;

fn build_wasm(dir: &Path) -> Out {
    sowa(dir, &["build", "--target", "wasm"], b"")
}

// Program po `sowa build` i po `--target wasm` z tym samym wejściem.
fn same(dir: &Path, args: &[&str], input: &[u8]) -> Out {
    let o = build_wasm(dir);
    assert_eq!(o.code, Some(0), "{}{}", o.text(), o.stderr);
    let o = sowa(dir, &["build"], b"");
    assert_eq!(o.code, Some(0), "{}{}", o.text(), o.stderr);
    let mut c = Command::new(dir.join(".sowa/app_rs"));
    c.args(args);
    let usual = run(c, input);
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    let got = run(wasm(dir, &args), input);
    assert_eq!((got.code, &got.stderr), (usual.code, &usual.stderr));
    assert!(got.stdout == usual.stdout, "{}\n---\n{}", got.text(), usual.text());
    got
}

#[test]
fn przyklady_daja_to_samo() {
    if !has_wasm() {
        return;
    }
    let bmd = project("../../examples/bmd", "wasm");
    // Własna dokumentacja: polskie litery, tabele, bloki kodu i odnośniki. Kilka kopii, żeby pamięć musiała urosnąć.
    let doc = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/design.md")).unwrap();
    assert!(same(&bmd, &[], &doc.repeat(20)).stdout.len() > 1_000_000);
    let hello = project("../../examples/hello", "wasm");
    assert_eq!(same(&hello, &[], "Świętopełk\n".as_bytes()).text(), "What's your name? Hello, Świętopełk!\n");
    for d in [bmd, hello] {
        std::fs::remove_dir_all(d).unwrap();
    }
}

#[test]
fn argumenty_pliki_wbudowane_zegar_i_losowanie() {
    if !has_wasm() {
        return;
    }
    let dir = files(
        "wasm-zasoby",
        &[
            (
                "sowa.toml",
                "[project]\nname = \"zasoby\"\n\n[resources]\nclock = { type = \"Clock\" }\nrandom = { type = \"Random\" }\n\
                 texts = { type = \"Files\", static = \"impl/texts\" }\n",
            ),
            ("src/main.sowa", "fn main(terminal: Terminal, clock: Clock, random: Random, texts: Files)\n"),
            (
                "impl/main.impl.sowa",
                r#"fn main(terminal: Terminal, clock: Clock, random: Random, texts: Files)
  for a in terminal.args()
    terminal.write("[" + a + "]\n")
  match texts.read("powitanie.txt")
    String text => terminal.write(text)
    _ => terminal.write("brak pliku\n")
  match texts.read("nie_ma.txt")
    String text => terminal.write(text)
    _ => terminal.write("brak pliku\n")
  n = random.int(1, 6)
  terminal.write(to_string(n >= 1 && n <= 6) + "\n")
  terminal.write(to_string(to_string(clock.today()) >= "2026-01-01") + "\n")
  terminal.write_error("koniec\n")
  terminal.exit(3)
"#,
            ),
            ("impl/texts/powitanie.txt", "Zażółć gęślą jaźń\n"),
        ],
    );
    let o = same(&dir, &["raz", "dwa trzy", "ż"], b"");
    assert_eq!(o.text(), "[raz]\n[dwa trzy]\n[ż]\nZażółć gęślą jaźń\nbrak pliku\ntrue\ntrue\n");
    assert_eq!((o.code, o.stderr.as_str()), (Some(3), "koniec\n"));
    std::fs::remove_dir_all(dir).unwrap();
}

// Jak w js_module.rs, ale z programem z load.
fn calls(dir: &Path, lang: &str, all: &[(&str, &str)]) {
    functions::calls(dir, "app.wasm", lang, all);
}

#[test]
fn funkcje_z_javascriptu() {
    if !has_wasm() {
        return;
    }
    let dir = functions::functions_project("wasm-funkcje");
    let o = build_wasm(&dir);
    assert_eq!(o.code, Some(0), "{}{}", o.text(), o.stderr);
    // Bez main, funkcji prywatnych i z uprawnieniami i bez danych, których nie da się zapisać w JSON-ie.
    let names = "funkcje dla JavaScriptu: above, countdown, counts, deep, discount, div, grow, inner, later, longest, maker, minus, page, rich, \
        sales.old.paid.all.total, sales.orders.label, sales.orders.status, sales.orders.total, sorted, sum\n";
    assert!(o.text().contains(names), "{}", o.text());
    calls(&dir, "pl", functions::PL);
    calls(&dir, "en", functions::EN);
    calls(
        &dir,
        "pl",
        &[
            ("[app.grow({ $v: 'Circle', r: 1.25 }), app.grow('Empty')]", r#"[{"$v":"Circle","r":2.5},{"$v":"Circle","r":0.5}]"#),
            ("app.counts(['a', 'b', 'a'])", r#"{"a":2,"b":1}"#),
            ("[app.size, app.wrap, app.by_id, app.log, app.main, app.private].every((f) => f === undefined)", "true"),
            ("run(app)", r#"{"code":0,"output":"main 5.002\n","errors":""}"#),
        ],
    );
    std::fs::remove_dir_all(dir).unwrap();
}

// Biblioteka nie ma main, ale strona może wołać to, co ona udostępnia.
#[test]
fn biblioteka_z_javascriptu() {
    if !has_wasm() {
        return;
    }
    let dir = files(
        "wasm-biblioteka",
        &[
            ("sowa.toml", "[project]\nname = \"vat\"\n"),
            ("src/vat.sowa", "fn gross(net: Money) -> Money\n"),
            ("impl/vat.impl.sowa", "fn gross(net: Money) -> Money\n  return round(net * 1.23, 2)\n"),
        ],
    );
    let o = build_wasm(&dir);
    assert_eq!(o.code, Some(0), "{}{}", o.text(), o.stderr);
    calls(&dir, "pl", &[("app.gross(100)", "123"), ("run(app)", r#"{"code":0,"output":"","errors":""}"#)]);
    let o = sowa(&dir, &["build"], b"");
    assert!(o.code == Some(1) && o.stderr.contains("to biblioteka"), "{:?} {}", o.code, o.stderr);
    std::fs::remove_dir_all(dir).unwrap();

    let dir = files(
        "wasm-biblioteka-bajty",
        &[
            ("sowa.toml", "[project]\nname = \"crc\"\n"),
            ("src/crc.sowa", "fn size(data: Bytes) -> Int\n"),
            ("impl/crc.impl.sowa", "fn size(data: Bytes) -> Int\n  return len(data)\n"),
        ],
    );
    let o = build_wasm(&dir);
    assert!(o.code == Some(1) && o.stderr.contains("strona nie ma czego wołać"), "{:?} {}", o.code, o.stderr);
    std::fs::remove_dir_all(dir).unwrap();
}

// Program z oknem na udawanej stronie z tests/wspolne/strona.mjs: klawisze, tempo, dźwięk i pliki.
#[test]
fn okno_dzwiek_i_pliki_na_stronie() {
    if !has_wasm() {
        return;
    }
    let Some(js) = has_jspi() else { return };
    let main = "fn main(window: Window, speaker: Speaker, own: Files, terminal: Terminal)\n";
    let code = format!(
        r#"{}  window.set_title("Próba")
  match own.read_bytes("a/zapis")
    Bytes old => terminal.write("było " + to_string(len(old)) + "\n")
    _ => terminal.write("nie było\n")
  terminal.write(join(own.list("") as List<String> or ["?"], ",") + "\n")
  terminal.write(saved(own.write_bytes("a/zapis", bytes([0, 255, 197]))))
  terminal.write(saved(own.write("b", "ż")) + saved(own.append("b", "ó")))
  terminal.write(saved(own.write("c", "c")) + saved(own.remove("c")) + "\n")
  var big = "x"
  while len(big) < 1001
    big = big + big
  terminal.write(saved(own.write("b", big)) + saved(own.write("d", big)) + "\n")
  terminal.write((own.read("b") as String or "?") + (own.read("d") as String or "?") + "\n")
  speaker.play([0, 16384, -32768])
  speaker.play([])
  speaker.play([32767])
  while window.is_open()
    window.show([16711680, 65280, 255, 1193046, 0, 16777215], 3)
    terminal.write(join(window.pressed(), "+") + "|" + join(window.held(), "+") + "\n")
    for point in window.touched()
      terminal.write("dotyk " + to_string(point) + "\n")
      window.share("punkt " + to_string(point))
    link = window.opened_link()
    if link != ""
      terminal.write("link " + link + "\n")
    for point in window.fingers()
      terminal.write("palec " + to_string(point) + "\n")
  size = window.size()
  terminal.write("rozmiar " + to_string(size.width) + "x" + to_string(size.height) + " " + window.language() + "\n")

fn saved(result: FileSaved | FileError) -> String
  match result
    FileSaved => return "+"
    _ => return "-"
"#,
        main
    );
    let dir = files(
        "wasm-okno",
        &[
            ("sowa.toml", "[project]\nname = \"okno\"\n\n[resources]\nown = { type = \"Files\", dir = \"dane\" }\n"),
            ("src/main.sowa", main),
            ("impl/main.impl.sowa", &code),
        ],
    );
    let o = build_wasm(&dir);
    assert_eq!(o.code, Some(0), "{}{}", o.text(), o.stderr);
    assert!(dir.join(".sowa/index.html").exists());
    let page_in = |lang: &str, given: &[&str]| {
        let mut c = Command::new(js);
        c.arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/wspolne/strona.mjs")).arg(&dir).args(given).env("SOWA_LANG", lang);
        let o = run(c, b"");
        assert_eq!(o.code, Some(0), "{}{}", o.text(), o.stderr);
        o.text()
    };
    let page = |given: &[&str]| page_in("pl", given);
    let rest = "+++++\n--\nżó?\n\
                left|left\n\
                link https://webid.pl/graj#abc\n\
                a+ż|left+a+ż\n\
                |a+ż\n\
                space|a+ż\n\
                |\nlink https://webid.pl/graj#def\n|\ndotyk 2\ndotyk 3\npalec 2\n|\npalec 4\n|\nrozmiar 200x102 pl\n\
                kod 0\n\
                dźwięk 46305 0,0.5,-1\n\
                dźwięk 46308 0.999969482421875\n\
                obraz 3x2 76.5px 255,0,0,255,0,255,0,255,0,0,255,255,18,52,86,255,0,0,0,255,255,255,255,255\n\
                fokus\n\
                fokus\n\
                fokus\n\
                schowek punkt 3\n\
                dźwięk zamknięty\n\
                obrazy 8, klatki 12, tytuł Próba, zatrzymane klawisze 5\n";
    let files = r#"[["inne/plik","x"],["dane/a/zapis","\u0000ÿÅ"],["dane/b","Å¼Ã³"]]"#;
    assert_eq!(page(&["canvas", "sound", "files"]), format!("nie było\n\n{rest}było 3\na/,b\n{}{files}\n", rest.replace("76.5px", "100px").replace("200x102", "300x300").replace("schowek", "udostępnione")));
    // Program dostaje tylko to, co da mu strona.
    for (given, want) in [
        (&["sound", "files"][..], "Window: strona nie dała programowi miejsca na obraz (canvas w run z sowa.js)"),
        (&["canvas", "files"], "Speaker: strona nie pozwoliła programowi grać (sound w run z sowa.js)"),
        (&["canvas", "sound"], "Files: strona nie dała programowi miejsca na pliki z katalogu dane (files w run z sowa.js)"),
    ] {
        let got = page(given);
        assert!(got.starts_with(&format!("błąd programu: {}\nkod 1\n", want)), "{:?}: {}", given, got);
    }
    let got = page_in("en", &["sound", "files"]);
    assert!(got.starts_with("program error: Window: the page gave the program no place for the image (canvas in run from sowa.js)\nkod 1\n"), "{}", got);
    std::fs::remove_dir_all(dir).unwrap();
}

// Tych zasobów program nie miałby skąd wziąć, więc błąd jest od razu, a nie dopiero w przeglądarce.
#[test]
fn zasob_ktorego_nie_ma_w_wasm() {
    let dir = files(
        "wasm-zakaz",
        &[
            (
                "sowa.toml",
                "[project]\nname = \"zakaz\"\n\n[resources]\ndb = { type = \"Db\", url = \"x.db\" }\n\
                 programs = { type = \"ExecutableFiles\", dir = \"dane\" }\n",
            ),
            ("src/main.sowa", "fn main(terminal: Terminal, db: Db, programs: ExecutableFiles)\n"),
            ("impl/main.impl.sowa", "fn main(terminal: Terminal, db: Db, programs: ExecutableFiles)\n  terminal.write(\"x\")\n"),
        ],
    );
    let o = build_wasm(&dir);
    assert_eq!(o.code, Some(1));
    assert!(o.stderr.contains("sowa.toml:5: zasób db: Db nie działa w WebAssembly"), "{}", o.stderr);
    assert!(o.stderr.contains("sowa.toml:6: zasób programs: ExecutableFiles nie działa w WebAssembly"), "{}", o.stderr);
    assert!(!dir.join(".sowa/app.wasm").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn opcja_target() {
    let dir = project("../../examples/hello", "wasm-opcje");
    for (args, text) in [
        (&["build", "--target", "arm"][..], "oczekiwano: wasm"),
        (&["run", "--target", "wasm"], "działa z sowa build"),
        (&["test", "--target=wasm"], "działa z sowa build"),
        (&["build", "--target=wasm", "--native"], "działa z sowa build"),
        (&["build", "--target=wasm", "--panic-abort"], "działa z sowa build"),
    ] {
        let o = sowa(&dir, args, b"");
        assert!(o.code == Some(2) && o.stderr.contains(text), "{:?}: {:?} {}", args, o.code, o.stderr);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Rust z Homebrew nie ma biblioteki standardowej dla WebAssembly. Udaje go skrypt z katalogiem, którego nie ma.
#[test]
fn rustc_bez_biblioteki_dla_wasm() {
    use std::os::unix::fs::PermissionsExt;
    let dir = project("../../examples/hello", "wasm-brak");
    let rustc = dir.join("rustc");
    std::fs::write(&rustc, "#!/bin/sh\necho /nie/ma/takiego/katalogu\n").unwrap();
    std::fs::set_permissions(&rustc, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut c = Command::new(env!("CARGO_BIN_EXE_sowa"));
    c.args(["build", "--target", "wasm"]).arg(&dir).env("SOWA_RUSTC", &rustc);
    let o = run(c, b"");
    assert_eq!(o.code, Some(1));
    assert!(o.stderr.contains("rustup target add wasm32-wasip1") && o.stderr.contains("SOWA_RUSTC"), "{}", o.stderr);
    std::fs::remove_dir_all(dir).unwrap();
}

// Adresy w WebAssembly mają 32 bity. Numer elementu większy niż 2³² nie może się po cichu obciąć do małego.
#[test]
fn numer_elementu_wiekszy_niz_adres() {
    if !has_wasm() {
        return;
    }
    let toml = "[project]\nname = \"numer\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n";
    let main = "fn main(terminal: Terminal)\n";
    let steps = [
        "sum = sum + at(xs, i + far)",
        "sum = sum + at(xs, i * far)",
        "sum = sum + at(b, i + far)",
        "xs = replace_at(xs, i + far, 1)",
        "b = replace_at(b, i + far, 1)",
        "sum = sum + len(at(words, i + far))",
    ];
    for (n, step) in steps.iter().enumerate() {
        let code = format!(
            "fn main(terminal: Terminal)\n  far = 4294967296\n  words = [\"a\", \"b\"]\n  var xs = [1, 2, 3]\n  var b = bytes(xs)\n  var sum = 0\n  var i = 0\n  \
             while i < 2\n    {step}\n    i = i + 1\n  terminal.write(to_string(sum + len(xs) + len(b) + len(words)) + \"\\n\")\n"
        );
        let dir = files(&format!("wasm-numer-{n}"), &[("sowa.toml", toml), ("src/main.sowa", main), ("impl/main.impl.sowa", &code)]);
        let o = same(&dir, &[], b"");
        assert!(o.code == Some(1) && o.stderr.contains("poza"), "{step}: {:?} {}", o.code, o.stderr);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
