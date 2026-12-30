// Uprawnienie Window. Prawdziwego okna te testy nie otwierają: `sowa test` ma okno, którego nie widać,
// a program kończy się błędem, zanim cokolwiek pokaże.
mod wspolne;
use std::fs;
use std::path::{Path, PathBuf};
use wspolne::*;

const TOML: &str = "[project]\nname = \"okno\"\n";
const MAIN: &str = "fn main(window: Window, terminal: Terminal)\n";

fn project_with(name: &str, toml: &str, body: &str, tests: &str) -> PathBuf {
    let code = format!("{}{}", MAIN, body);
    let mut all = vec![("sowa.toml", toml), ("src/main.sowa", MAIN), ("impl/main.sw", &code), ("docs/README.md", "# O\n")];
    if !tests.is_empty() {
        all.push(("tests/main.sowa", tests));
    }
    files(name, &all)
}

fn check(dir: &Path) -> (Option<i32>, Vec<String>) {
    let out = sowa(dir, &["check"], b"");
    (out.code, out.stderr.lines().filter_map(|l| l.strip_prefix("błąd: ")).map(String::from).collect())
}

#[test]
fn w_testach_petla_przechodzi_raz() {
    let body = r#"  window.set_title("Próba")
  var frames = 0
  while window.is_open()
    window.show([255, 0, 16777215, 1, 2, 3], 3)
    frames = frames + 1
    terminal.write(join(window.pressed() + window.held(), ",") + to_string(frames))
  terminal.write(" koniec")
"#;
    let tests = "test Jedna klatka\n  r = run_main()\n  r.code == 0\n  r.output == \"1 koniec\"\n";
    let dir = project_with("okno-testy", TOML, body, tests);
    assert_eq!(check(&dir), (Some(0), vec![]));
    for args in [&["test"][..], &["test", "--release"]] {
        let out = sowa(&dir, args, b"");
        assert_eq!(out.code, Some(0), "{:?}: {}{}", args, out.text(), out.stderr);
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn zly_obraz_to_blad_programu() {
    let cases = [
        ("[\"a\"], 1", "kolor 0 to \"a\", a ma być liczbą od 0 do 16777215"),
        ("[], 1", "0 kolorów nie da się ułożyć w pełne wiersze o szerokości 1"),
        ("[1, 2, 3], 2", "3 kolorów nie da się ułożyć w pełne wiersze o szerokości 2"),
        ("[1], 0", "1 kolorów nie da się ułożyć w pełne wiersze o szerokości 0"),
        ("[1, 2], -1", "2 kolorów nie da się ułożyć w pełne wiersze o szerokości -1"),
        ("[0, 16777216], 1", "kolor 1 to 16777216, a ma być liczbą od 0 do 16777215"),
        ("[-1], 1", "kolor 0 to -1, a ma być liczbą od 0 do 16777215"),
    ];
    let mut body = String::from("  which = terminal.read()\n");
    for (i, (args, _)) in cases.iter().enumerate() {
        body += &format!("  if which == \"{}\"\n    window.show({})\n", i, args);
    }
    let dir = project_with("okno-obraz", TOML, &body, "");
    let exes = build(&dir);
    for (i, (args, want)) in cases.iter().enumerate() {
        let input = i.to_string();
        let mut all = vec![sowa(&dir, &["run"], input.as_bytes())];
        all.extend(exes.iter().map(|e| run(std::process::Command::new(e), input.as_bytes())));
        let want = if cfg!(target_os = "macos") { format!("window.show: {}", want) } else { "Window działa na razie tylko na macOS".into() };
        for out in all {
            assert_eq!(bare(&out.stderr), format!("błąd programu: {}\n", want), "show({})", args);
            assert_eq!(out.code, Some(1), "show({})", args);
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

// Tytuł ustawia główny wątek, a okna nie ma, dopóki program niczego nie pokaże.
#[test]
fn okno_dziala_w_kazdym_trybie() {
    let dir = project_with("okno-tryby", TOML, "  window.set_title(\"Próba\")\n  terminal.write(\"po\")\n", "");
    let mut all: Vec<Out> = RUNS.iter().map(|args| sowa(&dir, args, b"")).collect();
    all.extend(build(&dir).iter().map(|e| run(std::process::Command::new(e), b"")));
    for out in all {
        if cfg!(target_os = "macos") {
            assert_eq!((out.code, out.text(), out.stderr.as_str()), (Some(0), "po".into(), ""));
        } else {
            assert_eq!(bare(&out.stderr), "błąd programu: Window działa na razie tylko na macOS\n");
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn window_nie_ma_ustawien() {
    let cases: [(&str, &[&str]); 4] = [
        ("\n[resources]\nwindow = { type = \"Window\" }\n", &[]),
        ("\n[resources.test]\nwindow = { type = \"Window\" }\n", &[]),
        (
            "\n[resources]\nwindow = { type = \"Window\", title = \"Gra\" }\n",
            &["sowa.toml:5: [resources] window: title nie jest polem Window (jest tylko only)"],
        ),
        (
            "\n[resources.test]\nwindow = { type = \"Window\", width = 1 }\n",
            &["sowa.toml:5: [resources.test] window: width nie jest polem Window (jest tylko only)"],
        ),
    ];
    for (i, (section, want)) in cases.iter().enumerate() {
        let dir = project_with(&format!("okno-pola-{}", i), &format!("{}{}", TOML, section), "  window.set_title(\"a\")\n", "");
        let (code, errors) = check(&dir);
        assert_eq!(errors, *want, "{}", section);
        assert_eq!(code, Some(if want.is_empty() { 0 } else { 1 }), "{}", section);
        fs::remove_dir_all(dir).unwrap();
    }
}

// Window nie musi stać w sowa.toml, a i tak błąd jest przy budowaniu, a nie dopiero w przeglądarce.
#[test]
fn w_wasm_nie_ma_okna() {
    let dir = project_with("okno-wasm", TOML, "  window.set_title(\"a\")\n", "");
    let out = sowa(&dir, &["build", "--target", "wasm"], b"");
    assert_eq!(out.code, Some(1), "{}", out.stderr);
    assert!(out.stderr.contains("zasób window: Window nie działa w WebAssembly"), "{}", out.stderr);
    fs::remove_dir_all(dir).unwrap();
}
