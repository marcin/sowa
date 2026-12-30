// Uprawnienie Speaker. Te testy grają tylko ciszę: zła próbka kończy program, zanim cokolwiek zabrzmi.
mod wspolne;
use std::fs;
use std::path::{Path, PathBuf};
use wspolne::*;

const TOML: &str = "[project]\nname = \"dzwiek\"\n";
const MAIN: &str = "fn main(speaker: Speaker, terminal: Terminal)\n";

fn project_with(name: &str, toml: &str, body: &str, tests: &str) -> PathBuf {
    let code = format!("{}{}", MAIN, body);
    let mut all = vec![("sowa.toml", toml), ("src/main.sowa", MAIN), ("impl/main.sw", &code), ("docs/README.md", "# D\n")];
    if !tests.is_empty() {
        all.push(("tests/main.sowa", tests));
    }
    files(name, &all)
}

fn check(dir: &Path) -> (Option<i32>, Vec<String>) {
    let out = sowa(dir, &["check"], b"");
    (out.code, out.stderr.lines().filter_map(|l| l.strip_prefix("błąd: ")).map(String::from).collect())
}

// `sowa run` i programy z obu dróg kompilacji dają to samo.
fn runs(dir: &Path, input: &str) -> Vec<Out> {
    let mut all = vec![sowa(dir, &["run"], input.as_bytes())];
    all.extend(build(dir).iter().map(|e| run(std::process::Command::new(e), input.as_bytes())));
    all
}

#[test]
fn play_nie_czeka_na_koniec_dzwieku() {
    // 20 sekund ciszy w dwóch częściach; program kończy się od razu.
    let body = r#"  var quiet = [0]
  while len(quiet) < 441000
    quiet = quiet + quiet
  speaker.play([])
  speaker.play(quiet)
  speaker.play(quiet)
  terminal.write("koniec")
"#;
    let tests = "test Cisza\n  r = run_main()\n  r.code == 0\n  r.output == \"koniec\"\n";
    let dir = project_with("dzwiek-cisza", TOML, body, tests);
    assert_eq!(check(&dir), (Some(0), vec![]));
    for args in [&["test"][..], &["test", "--release"]] {
        let out = sowa(&dir, args, b"");
        assert_eq!(out.code, Some(0), "{:?}: {}{}", args, out.text(), out.stderr);
    }
    if cfg!(target_os = "macos") {
        let start = std::time::Instant::now();
        for out in runs(&dir, "") {
            assert_eq!((out.code, out.text()), (Some(0), "koniec".into()), "{}", out.stderr);
        }
        assert!(start.elapsed().as_secs() < 20, "program czekał na koniec dźwięku");
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn zla_probka_to_blad_programu() {
    let cases = [
        ("[\"a\"]", "próbka 0 to \"a\", a ma być liczbą od -32768 do 32767"),
        ("[0, 32768]", "próbka 1 to 32768, a ma być liczbą od -32768 do 32767"),
        ("[0, 0, -32769]", "próbka 2 to -32769, a ma być liczbą od -32768 do 32767"),
    ];
    let mut body = String::from("  which = terminal.read()\n");
    for (i, (samples, _)) in cases.iter().enumerate() {
        body += &format!("  if which == \"{}\"\n    speaker.play({})\n", i, samples);
    }
    let dir = project_with("dzwiek-probka", TOML, &body, "");
    for (i, (samples, want)) in cases.iter().enumerate() {
        let want = if cfg!(target_os = "macos") { format!("speaker.play: {}", want) } else { "Speaker działa na razie tylko na macOS".into() };
        for out in runs(&dir, &i.to_string()) {
            assert_eq!(bare(&out.stderr), format!("błąd programu: {}\n", want), "play({})", samples);
            assert_eq!(out.code, Some(1), "play({})", samples);
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn speaker_nie_ma_ustawien() {
    let cases: [(&str, &[&str]); 3] = [
        ("\n[resources]\nspeaker = { type = \"Speaker\" }\n", &[]),
        (
            "\n[resources]\nspeaker = { type = \"Speaker\", volume = 1 }\n",
            &["sowa.toml:5: [resources] speaker: volume nie jest polem Speaker (nie ma ustawień)"],
        ),
        (
            "\n[resources.test]\nspeaker = { type = \"Speaker\", volume = 1 }\n",
            &["sowa.toml:5: [resources.test] speaker: volume nie jest polem Speaker (nie ma ustawień)"],
        ),
    ];
    for (i, (section, want)) in cases.iter().enumerate() {
        let dir = project_with(&format!("dzwiek-pola-{}", i), &format!("{}{}", TOML, section), "  speaker.play([0])\n", "");
        let (code, errors) = check(&dir);
        assert_eq!(errors, *want, "{}", section);
        assert_eq!(code, Some(if want.is_empty() { 0 } else { 1 }), "{}", section);
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn w_wasm_nie_ma_glosnika() {
    let dir = project_with("dzwiek-wasm", TOML, "  speaker.play([0])\n", "");
    let out = sowa(&dir, &["build", "--target", "wasm"], b"");
    assert_eq!(out.code, Some(1), "{}", out.stderr);
    assert!(out.stderr.contains("zasób speaker: Speaker nie działa w WebAssembly"), "{}", out.stderr);
    fs::remove_dir_all(dir).unwrap();
}
