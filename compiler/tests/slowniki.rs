// Słowniki: ten sam wynik w VM i przez rustc oraz zmiana w miejscu, bez kopiowania całego słownika.
mod wspolne;
use wspolne::*;

#[test]
fn testy_daja_to_samo_co_przez_rustc() {
    let dir = project("slowniki", "testy");
    let fast = sowa(&dir, &["test"], b"");
    let text = fast.text();
    assert_eq!(fast.code, Some(1), "{}", fast.stderr);
    // Celowo nie przechodzą tylko przykłady funkcji bad i shown.
    for line in text.lines().filter(|l| l.starts_with("BŁĄD")) {
        assert!(line.ends_with("(bad)") || line.ends_with("(shown)"), "{}", text);
    }
    for part in [
        "błąd programu: w JSON kluczem słownika może być tylko String, a jest Green",
        "błąd programu: refined: parametr m, klucz: \"\" nie jest Word",
        "błąd programu: refined: parametr m[\"b\"]: -1 nie jest Count",
        "błąd programu: deep: parametr m[\"x\"][\"y\"]: -1 nie jest Count",
        "lewa strona:  Map(\"b \\\"c\\\"0\": Red, \"b \\\"c\\\"1\": Blue)",
        "prawa strona: Map()",
    ] {
        assert!(text.contains(part), "brak: {}\n{}", part, text);
    }
    same("sowa test", &fast, &sowa(&dir, &["test", "--release"], b""));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn program_daje_to_samo_co_przez_rustc() {
    let dir = project("slowniki", "program");
    for (input, code) in [("ala ma kota ala ma psa", 0), ("", 0), ("błąd", 0), ("błąd b c d", 1), ("błąd 1 2 3 4", 1)] {
        let fast = sowa(&dir, &["run"], input.as_bytes());
        assert_eq!(fast.code, Some(code), "wejście {}: {}{}", input, fast.text(), fast.stderr);
        same(&format!("sowa run, wejście {}", input), &fast, &sowa(&dir, &["run", "--release"], input.as_bytes()));
    }
    std::fs::remove_dir_all(dir).unwrap();
}
