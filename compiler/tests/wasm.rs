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
    let doc = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/zalozenia.md")).unwrap();
    assert!(same(&bmd, &[], &doc.repeat(20)).stdout.len() > 1_000_000);
    let hello = project("../../examples/hello", "wasm");
    assert_eq!(same(&hello, &[], "Świętopełk\n".as_bytes()).text(), "Jak się nazywasz? Witaj, Świętopełk!\n");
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
                "impl/main.sw",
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

// Tych zasobów program nie miałby skąd wziąć, więc błąd jest od razu, a nie dopiero w przeglądarce.
#[test]
fn zasob_ktorego_nie_ma_w_wasm() {
    let dir = files(
        "wasm-zakaz",
        &[
            (
                "sowa.toml",
                "[project]\nname = \"zakaz\"\n\n[resources]\ndb = { type = \"Db\", path = \"x.db\" }\n\
                 files = { type = \"Files\", dir = \"dane\" }\n",
            ),
            ("src/main.sowa", "fn main(terminal: Terminal, db: Db, files: Files)\n"),
            ("impl/main.sw", "fn main(terminal: Terminal, db: Db, files: Files)\n  terminal.write(\"x\")\n"),
        ],
    );
    let o = build_wasm(&dir);
    assert_eq!(o.code, Some(1));
    assert!(o.stderr.contains("sowa.toml:5: zasób db: Db nie działa w WebAssembly"), "{}", o.stderr);
    assert!(o.stderr.contains("sowa.toml:6: zasób files: Files z dir czyta dysk"), "{}", o.stderr);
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
        (&["build", "--target=wasm", "--bun"], "działa z sowa build"),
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
        let dir = files(&format!("wasm-numer-{n}"), &[("sowa.toml", toml), ("src/main.sowa", main), ("impl/main.sw", &code)]);
        let o = same(&dir, &[], b"");
        assert!(o.code == Some(1) && o.stderr.contains("poza"), "{step}: {:?} {}", o.code, o.stderr);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
