// Warunki wyniku na losowych danych: co sowa test sprawdza, czego nie i jak pokazuje błąd.
mod wspolne;
use std::path::PathBuf;
use wspolne::*;

#[test]
fn losowe_dane_znajduja_zly_warunek() {
    let all = project("warunki", "zle");
    let dir = all.join("app");
    let fast = sowa(&dir, &["test"], b"");
    let text = fast.text();
    assert_eq!((fast.code, fast.stderr.as_str()), (Some(1), ""), "{}", text);
    let mut bad: Vec<&str> = text.lines().filter_map(|l| l.strip_prefix("BŁĄD ")).collect();
    bad.sort_by_key(|l| l.split(':').nth(1).unwrap().parse::<u32>().unwrap());
    let bad: Vec<&str> = bad.iter().map(|l| l.split_once("warunek wyniku ").unwrap_or_else(|| panic!("{}", l)).1).collect();
    let mut want = vec!["shop.left", "discount", "half", "share", "capped", "found", "wrong_totals"];
    want.extend(["lowest", "highest", "above", "below", "half_cent", "half_cent_top", "negative", "nonnegative"]);
    assert_eq!(bad, want, "{}", text);
    // Typ parametru n ma tylko jedną wartość, więc cały raport jest znany.
    let half = "warunek wyniku half
    przypadek 1 ze 100:
    n = 3
    błąd programu: half: wynik: 1 nie jest Int(α * 2 == n) (warunek)
    te dane pasują do typów parametrów: popraw kod albo zawęź typ parametru

";
    assert!(text.contains(half), "{}", text);
    let end = "15 z 27 testów nie przechodzi. Przechodzą: przykłady: 2, property: 0 (po 100 przypadków), \
               warunki wyniku: 10 (po 100 przypadków; niesprawdzone: chain, code, known, tiny), bloki sowa w docs/: 0\n";
    assert!(text.ends_with(end), "{}", text);
    same("sowa test", &fast, &sowa(&dir, &["test", "--release"], b""));
    std::fs::remove_dir_all(all).unwrap();
}

const TOML: &str = "[project]\nname = \"app\"\n";
const MAIN: &str = "fn main(terminal: Terminal)\n";

// Projekt z jedną funkcją: w src/ sygnatura i linie pod nią, w impl/ ciało.
fn one(name: &str, sig: &str, spec: &str, body: &str) -> PathBuf {
    let src = format!("{}\n{}\n{}", MAIN, sig, spec);
    let code = format!("{}  terminal.write(\"\")\n\n{}\n{}", MAIN, sig, body);
    files(&format!("warunki-{}", name), &[("sowa.toml", TOML), ("src/main.sowa", &src), ("impl/main.sowa", &code)])
}

// Test, który liczy się bez końca, kończy się z danymi przypadku. Trzy projekty naraz, bo każdy czeka na limit czasu.
#[test]
fn przypadek_bez_konca_jest_przerywany() {
    // Dla ujemnej liczby pętla nie ma końca.
    let body = "  var left = n\n  while left != 0\n    left = left - 1\n  return left\n";
    let result = "fn down(n: Int(α >= -3 && α <= -3)) -> Int(α == 0)";
    let property = "fn down(n: Int(α >= -3 && α <= -3)) -> Int";
    std::thread::scope(|s| {
        for (name, sig, spec, args, what) in [
            ("petla", result, "", &["test"][..], "3: warunek wyniku down"),
            ("petla-rustc", result, "", &["test", "--release"], "3: warunek wyniku down"),
            ("petla-property", property, "  property down(n) == 0\n", &["test"], "4: property down(n) == 0"),
        ] {
            s.spawn(move || {
                let dir = one(name, sig, spec, body);
                let out = sowa(&dir, args, b"");
                let start = format!("BŁĄD src/main.sowa:{}\n    przypadek 1 ze 100:\n    n = -3\n    liczy się dłużej niż 5 s\n", what);
                assert_eq!((out.code, out.stderr.as_str()), (Some(1), ""), "{}: {}", name, out.text());
                assert!(out.text().starts_with(&start) && out.text().ends_with("\nTesty przerwane.\n"), "{}: {}", name, out.text());
                std::fs::remove_dir_all(dir).unwrap();
            });
        }
    });
}

// Mutanty wykrywa sam warunek wyniku, bez example. Wywołania z testów nie są mutowane.
#[test]
fn warunek_wyniku_wykrywa_mutanty() {
    let sig = "fn rebate(price: Money(α >= 0), pct: Int(α >= 0 && α <= 100)) -> Money(α <= price)";
    let dir = one("mutanty", sig, "", "  return price - price * pct / 100\n");
    let out = sowa(&dir, &["test", "--mutate"], b"");
    let want = "Wszystkie testy przechodzą (1): przykłady: 0, property: 0 (po 100 przypadków), \
                warunki wyniku: 1 (po 100 przypadków), bloki sowa w docs/: 0
mutacje wykryte przez testy: 2 z 4
  przeżyły, bo żaden test ich nie wykrywa:
    impl/main.sowa:5  rebate: 100 → 101
    impl/main.sowa:5  rebate: / → *
";
    assert_eq!((out.code, out.text().as_str()), (Some(0), want), "{}", out.stderr);
    std::fs::remove_dir_all(dir).unwrap();
}
