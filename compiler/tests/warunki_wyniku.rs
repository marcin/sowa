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
    przypadek 1 z 10:
    n = 3
    błąd programu: half: wynik: 1 nie jest Int(value * 2 == n) (warunek)
    te dane pasują do typów parametrów: popraw kod albo zawęź typ parametru

";
    assert!(text.contains(half), "{}", text);
    let end = "15 z 27 testów nie przechodzi. Przechodzą: przykłady: 2, property: 0 (po 100 przypadków), \
               warunki wyniku: 10 (po 10 przypadków; niesprawdzone: chain, code, known, tiny), bloki sowa w docs/: 0\n";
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
    files(&format!("warunki-{}", name), &[("sowa.toml", TOML), ("src/main.sowa", &src), ("impl/main.impl.sowa", &code)])
}

// Test, który liczy się bez końca, kończy się z danymi przypadku. Trzy projekty naraz, bo każdy czeka na limit czasu.
#[test]
fn przypadek_bez_konca_jest_przerywany() {
    // Dla ujemnej liczby pętla nie ma końca.
    let body = "  var left = n\n  while left != 0\n    left = left - 1\n  return left\n";
    let result = "fn down(n: Int(value >= -3 && value <= -3)) -> Int(value == 0)";
    let property = "fn down(n: Int(value >= -3 && value <= -3)) -> Int";
    std::thread::scope(|s| {
        for (name, sig, spec, args, what, of) in [
            ("petla", result, "", &["test"][..], "3: warunek wyniku down", "z 10"),
            ("petla-rustc", result, "", &["test", "--release"], "3: warunek wyniku down", "z 10"),
            ("petla-property", property, "  property down(n) == 0\n", &["test"], "4: property down(n) == 0", "ze 100"),
        ] {
            s.spawn(move || {
                let dir = one(name, sig, spec, body);
                let out = sowa(&dir, args, b"");
                let start = format!("BŁĄD src/main.sowa:{}\n    przypadek 1 {}:\n    n = -3\n    liczy się dłużej niż 5 s\n", what, of);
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
    let sig = "fn rebate(price: Money(value >= 0), pct: Int(value >= 0 && value <= 100)) -> Money(value <= price)";
    let dir = one("mutanty", sig, "", "  return price - price * pct / 100\n");
    let out = sowa(&dir, &["test", "--mutate"], b"");
    let want = "Wszystkie testy przechodzą (1): przykłady: 0, property: 0 (po 100 przypadków), \
                warunki wyniku: 1 (po 10 przypadków), bloki sowa w docs/: 0
mutacje wykryte przez testy: 2 z 4
  przeżyły, bo żaden test ich nie wykrywa:
    impl/main.impl.sowa:5  rebate: 100 → 101
    impl/main.impl.sowa:5  rebate: / → *
";
    assert_eq!((out.code, out.text().as_str()), (Some(0), want), "{}", out.stderr);
    std::fs::remove_dir_all(dir).unwrap();
}

// Ile danych dostaje warunek wyniku, a ile property: domyślnie, z sowa.toml, z --cases i przy złych ustawieniach.
#[test]
fn liczba_losowych_danych() {
    let sig = "fn twice(n: Int(value >= 0)) -> Int(value >= n)";
    let dir = one("liczba", sig, "  property twice(n) == n + n\n", "  return n * 2\n");
    let toml = |text: &str| std::fs::write(dir.join("sowa.toml"), format!("{}{}", TOML, text)).unwrap();
    let passes = |args: &[&str], property: &str, result: &str| {
        let out = sowa(&dir, args, b"");
        let want = format!(
            "Wszystkie testy przechodzą (2): przykłady: 0, property: 1 (po {}), warunki wyniku: 1 (po {}), bloki sowa w docs/: 0\n",
            property, result
        );
        assert_eq!((out.code, out.text(), out.stderr.as_str()), (Some(0), want, ""), "{:?}", args);
    };
    let fails = |args: &[&str], code: i32, want: &str| {
        let out = sowa(&dir, args, b"");
        assert_eq!((out.code, out.text().as_str()), (Some(code), ""), "{:?}: {}", args, out.stderr);
        assert!(out.stderr.contains(want), "{:?}: {}", args, out.stderr);
    };

    passes(&["test"], "100 przypadków", "10 przypadków");
    passes(&["test", "--cases", "1"], "100 przypadków", "1 przypadku");
    passes(&["test", "--cases=250"], "250 przypadków", "250 przypadków");

    // Wpis w sowa.toml działa bez parametru, także po kompilacji, a parametr jest ważniejszy.
    toml("\n[test]\ncases = 23\n");
    passes(&["test"], "100 przypadków", "23 przypadki");
    passes(&["test", "--release"], "100 przypadków", "23 przypadki");
    passes(&["test", "--cases", "12", "--release"], "100 przypadków", "12 przypadków");
    passes(&["test", "--cases", "104"], "104 przypadki", "104 przypadki");

    for bad in ["0", "-5", "1.5", "dużo", ""] {
        fails(&["test", &format!("--cases={}", bad)], 2, "--cases: oczekiwano: liczba całkowita od 1, np. --cases 100");
    }
    fails(&["test", "--cases"], 2, "--cases: oczekiwano: liczba całkowita od 1");
    for args in [&["check", "--cases", "5"][..], &["run", "--cases", "5"], &["test", "--bun", "--cases", "5"]] {
        fails(args, 2, "--cases działa tylko z sowa test (bez --bun)");
    }
    let number = "[test] cases: oczekiwano: liczba całkowita od 1";
    for (bad, want) in [("0", number), ("-5", number), ("\"dużo\"", number), ("1.5", "nieznana wartość `1.5`")] {
        toml(&format!("\n[test]\ncases = {}\n", bad));
        fails(&["test"], 1, &format!("sowa.toml:5: {}", want));
    }
    toml("\n[test]\ncase = 5\n");
    fails(&["check"], 1, "sowa.toml:5: [test] case: nieznany klucz (cases)");
    std::fs::remove_dir_all(dir).unwrap();
}

// Trzy pierwsze przypadki są skrajne, więc błąd, który wychodzi tylko na skraju, znajdują trzy przypadki.
#[test]
fn skrajne_dane_sa_pierwsze() {
    for (name, sig, body, case, shown) in [
        ("zero", "fn f(n: Int) -> Int(value != 0)", "  return n\n", 1, "n = 0"),
        ("pusta", "fn f(xs: List<Int>) -> Int(value > 0)", "  return len(xs)\n", 1, "xs = []"),
        ("rowne", "fn f(a: Int, b: Int) -> Int(value != 0)", "  return a - b\n", 1, "a = 0\n    b = 0"),
        ("ujemna", "fn f(m: Money) -> Money(value >= 0)", "  return m\n", 2, "m = -1.00"),
        ("gorna", "fn f(n: Int(value >= 1 && value <= 5000)) -> Int(value < 5000)", "  return n\n", 3, "n = 5000"),
    ] {
        let dir = one(&format!("skrajne-{}", name), sig, "", body);
        let out = sowa(&dir, &["test", "--cases", "3"], b"");
        let want = format!("BŁĄD src/main.sowa:3: warunek wyniku f\n    przypadek {} z 3:\n    {}\n", case, shown);
        assert!(out.code == Some(1) && out.text().starts_with(&want), "{}: {}{}", name, out.text(), out.stderr);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

// Warunek, który wiąże kilka pól albo parametrów: losowe dane wyliczają jedno z drugiego, a nie zgadują.
// Każda funkcja ma property, które nie zachodzi dla jednego kształtu danych, więc błąd znaczy, że taki się trafił.
#[test]
fn losowe_dane_pasuja_do_warunku_na_kilku_polach() {
    let types = "type Table
  rows: Int(value > 0)
  cols: Int(value > 0)
  values: List<Float>

type Matrix = Table(len(value.values) == value.rows * value.cols)

type Net
  first: Matrix
  second: Matrix

type Network = Net(value.second.rows == value.first.cols && value.first.rows >= 2)

type Span
  start: Int(value >= 0 && value <= 50)
  end: Int(value >= 0 && value <= 50)

type Range = Span(value.start < value.end)
";
    let fns = [
        // Długość listy z dwóch pól.
        ("area(m: Matrix) -> Int", "m.rows != 3 || m.cols != 2", "m.rows * m.cols"),
        // Drugi parametr pasuje do pierwszego.
        ("product(a: Matrix, b: Matrix(value.rows == a.cols)) -> Int", "a.cols != 3 || b.cols != 2", "a.rows * b.cols"),
        ("fill(rows: Int(value > 0), cols: Int(value > 0), xs: List<Int>(rows * cols == len(value))) -> Int", "len(xs) != 6", "len(xs) + rows + cols"),
        ("pack(n: Int(value >= 0), b: Bytes(len(value) == n)) -> Int", "n != 3", "len(b) + n"),
        // Warunek na polach pól.
        ("deep(net: Network) -> Int", "net.first.cols != 2 || net.second.cols != 3", "net.first.cols + net.second.cols"),
        // Nierówność między polami i znana długość powyżej 100.
        ("span(r: Range) -> Int", "r.end - r.start != 1", "r.end - r.start"),
        ("long(n: Int(value >= 150), xs: List<Int>(len(value) == n)) -> Int", "len(xs) != 151", "len(xs) + n"),
    ];
    let (mut src, mut code) = (format!("{}\n{}", MAIN, types), format!("{}  terminal.write(\"\")\n", MAIN));
    for (sig, property, body) in &fns {
        src += &format!("\nfn {}\n  property {}\n", sig, property);
        code += &format!("\nfn {}\n  return {}\n", sig, body);
    }
    let dir = files("warunki-pola", &[("sowa.toml", TOML), ("src/main.sowa", &src), ("impl/main.impl.sowa", &code)]);
    let fast = sowa(&dir, &["test", "--cases", "1000"], b"");
    let text = fast.text();
    for (_, property, _) in &fns {
        assert!(text.contains(&format!("property {}\n    przypadek ", property)), "{}:\n{}{}", property, text, fast.stderr);
    }
    assert!(!text.contains("nie udało się wylosować") && !text.contains("błąd programu"), "{}", text);
    same("sowa test", &fast, &sowa(&dir, &["test", "--cases", "1000", "--release"], b""));
    std::fs::remove_dir_all(dir).unwrap();
}

// Gdy danych spełniających warunek nie ma, sowa test nie szuka ich bez końca i mówi, czego nie sprawdził.
#[test]
fn warunek_bez_pasujacych_danych_jest_niesprawdzony() {
    let src = format!(
        "{}\ntype Pair\n  a: Int(value >= 0 && value <= 9)\n  b: Int\n\ntype Never = Pair(value.b == value.a + 1 && value.b > 20)\n\nfn never(p: Never) -> Int(value > p.a)\n\nfn short(xs: List<Int>, ys: List<Int>(len(value) == 0 - len(xs) - 1)) -> Int(value > len(xs))\n",
        MAIN
    );
    let code = format!(
        "{}  terminal.write(\"\")\n\nfn never(p: Never) -> Int(value > p.a)\n  return p.b\n\nfn short(xs: List<Int>, ys: List<Int>(len(value) == 0 - len(xs) - 1)) -> Int(value > len(xs))\n  return len(xs) + len(ys) + 1\n",
        MAIN
    );
    let dir = files("warunki-brak", &[("sowa.toml", TOML), ("src/main.sowa", &src), ("impl/main.impl.sowa", &code)]);
    let fast = sowa(&dir, &["test"], b"");
    assert!(fast.text().contains("niesprawdzone: never, short)"), "{}{}", fast.text(), fast.stderr);
    same("sowa test", &fast, &sowa(&dir, &["test", "--release"], b""));
    std::fs::remove_dir_all(dir).unwrap();
}
