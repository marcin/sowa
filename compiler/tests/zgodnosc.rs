// Program wykonany od razu (vm.rs) i program zbudowany przez rustc muszą dać to samo wyjście
// i ten sam kod wyjścia. Projekt zgodnosc/ używa każdej konstrukcji języka, a część jego
// przykładów celowo nie przechodzi, żeby porównać też komunikaty.
mod wspolne;
use wspolne::*;

#[test]
fn testy_daja_to_samo_co_przez_rustc() {
    let dir = project("zgodnosc", "testy");
    let fast = sowa(&dir, &["test"], b"");
    assert_eq!(fast.code, Some(1), "{}", fast.stderr);
    assert!(fast.text().contains("błąd programu: dzielenie przez zero"), "{}", fast.text());
    same("sowa test", &fast, &sowa(&dir, &["test", "--release"], b""));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn program_daje_to_samo_co_przez_rustc() {
    let dir = project("zgodnosc", "program");
    // 105 kończy przez terminal.exit(3), a 5 dzieli przez zero.
    for (input, code) in [("12", 0), ("/ok", 0), ("abc", 0), ("105", 3), ("5", 1)] {
        let fast = sowa(&dir, &["run", "--fake", "http"], input.as_bytes());
        assert_eq!(fast.code, Some(code), "wejście {}: {}{}", input, fast.text(), fast.stderr);
        same(&format!("sowa run, wejście {}", input), &fast, &sowa(&dir, &["run", "--release", "--fake", "http"], input.as_bytes()));
    }
    std::fs::remove_dir_all(dir).unwrap();
}
