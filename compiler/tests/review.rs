// sowa review porównuje specyfikację z wersją z gita po znaczeniu, a nie po zapisie: zmiana samych
// nawiasów jest zmianą, gdy przykład albo property znaczy przez nią co innego.
mod wspolne;
use std::path::Path;
use std::process::Command;
use wspolne::*;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {:?}: {}", args, String::from_utf8_lossy(&out.stderr));
}

// Linie o specyfikacji, które sowa review wypisuje po zmianie src/main.sowa z before na after.
fn changes(name: &str, before: &str, after: &str) -> String {
    let src = |tests: &str| format!("fn main(terminal: Terminal)\n\nfn f(a: Bool, b: Bool, m: Map<String, Int>) -> Bool\n{}", tests);
    let dir = files(
        &format!("review-{}", name),
        &[
            (
                "sowa.toml",
                "[project]\nname = \"p\"\nsrc = \"src\"\nimpl = \"impl\"\ndocs = \"docs\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n",
            ),
            ("docs/README.md", "# p\n"),
            ("src/main.sowa", &src(before)),
            (
                "impl/main.impl.sowa",
                "fn main(terminal: Terminal)\n  terminal.write(\"\")\n\nfn f(a: Bool, b: Bool, m: Map<String, Int>) -> Bool\n  return not (a && b) || len(m) > 0\n",
            ),
        ],
    );
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "a"]);
    std::fs::write(dir.join("src/main.sowa"), src(after)).unwrap();
    let out = sowa(&dir, &["review", "--base", "HEAD"], b"");
    assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
    std::fs::remove_dir_all(dir).unwrap();
    let text = out.text();
    text.split("Kod (impl/)").next().unwrap().trim().to_string()
}

#[test]
fn zmiana_nawiasow_to_zmiana_znaczenia() {
    let text = changes("inne", "  property f(a, b, m) == (not (a && b))\n", "  property f(a, b, m) == (not a && b)\n");
    assert!(text.contains("2 zmiany"), "{}", text);
    assert!(
        text.contains("usunięty test") && text.contains("property f(a, b, m) == (not (a && b))"),
        "{}",
        text
    );
}

#[test]
fn zbedne_nawiasy_nic_nie_zmieniaja() {
    let text = changes(
        "te-same",
        "  property f(a, b, m) == (not (a && b))\n  example (1 + 2) * 3 == 9\n",
        "  property (f(a, b, m)) == (not ((a) && b))\n  example ((1 + 2) * 3) == 9\n",
    );
    assert_eq!(text, "");
}

// Zasób bez ustawień bierze się z parametru main w src/. Usunięcie zbędnego wpisu z sowa.toml niczego
// nie zmienia, a nowe uprawnienie main dalej jest na górze raportu.
#[test]
fn zasoby_bez_wpisu_w_sowa_toml() {
    let full = "[project]\nname = \"p\"\nsrc = \"src\"\nimpl = \"impl\"\ndocs = \"docs\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n\n[resources.test]\nterminal = { type = \"Terminal\" }\n";
    let short = "[project]\nname = \"p\"\n";
    let say = "fn say(terminal: Terminal) -> Int\n";
    let spec = |main: &str| format!("{}\n{}  example say(terminal) == 1\n", main, say);
    let code = |main: &str| format!("{}  terminal.write(\"a\")\n\n{}  terminal.write(\"b\")\n  return 1\n", main, say);
    let (one, two) = ("fn main(terminal: Terminal)\n", "fn main(clock: Clock, terminal: Terminal)\n");
    let dir = files(
        "review-bez-wpisu",
        &[("sowa.toml", full), ("docs/README.md", "# p\n"), ("src/main.sowa", &spec(one)), ("impl/main.impl.sowa", &code(one))],
    );
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "a"]);
    let run = |args: &[&str], code: i32| {
        let out = sowa(&dir, args, b"");
        assert_eq!(out.code, Some(code), "{:?} {}{}", args, out.text(), out.stderr);
        out.text() + &out.stderr
    };

    // Bez wpisów działa check, przykład z terminalem i program, a review nie widzi zmiany.
    std::fs::write(dir.join("sowa.toml"), short).unwrap();
    run(&["check"], 0);
    run(&["test"], 0);
    assert_eq!(sowa(&dir, &["run"], b"").text(), "a");
    let text = run(&["review", "--base", "HEAD"], 0);
    assert!(!text.contains("terminal") && !text.contains("uprawnienie"), "{}", text);

    // Nowy parametr main to nowe uprawnienie, także bez wpisu.
    std::fs::write(dir.join("src/main.sowa"), spec(two)).unwrap();
    std::fs::write(dir.join("impl/main.impl.sowa"), code(two)).unwrap();
    run(&["check"], 0);
    let text = run(&["review", "--base", "HEAD"], 0);
    assert!(text.contains("uprawnienie") && text.contains("clock"), "{}", text);

    // Zasób z ustawieniami dalej musi mieć wpis, a wpis nie może mieć innego typu.
    let files_main = "fn main(files: Files, terminal: Terminal)\n";
    std::fs::write(dir.join("src/main.sowa"), spec(files_main)).unwrap();
    std::fs::write(dir.join("impl/main.impl.sowa"), code(files_main)).unwrap();
    assert!(run(&["check"], 1).contains("parametry main (files, terminal) muszą odpowiadać zasobom z [resources] w sowa.toml (terminal)"));
    std::fs::write(dir.join("src/main.sowa"), spec(one)).unwrap();
    std::fs::write(dir.join("impl/main.impl.sowa"), code(one)).unwrap();
    std::fs::write(dir.join("sowa.toml"), format!("{}\n[resources]\nterminal = {{ type = \"Clock\" }}\n", short)).unwrap();
    assert!(run(&["check"], 1).contains("[resources] terminal: type = \"Clock\", a main ma terminal: Terminal"));

    // Main tylko w impl/ nie daje uprawnień, bo impl/ nikt nie zatwierdza.
    std::fs::write(dir.join("sowa.toml"), short).unwrap();
    std::fs::write(dir.join("src/main.sowa"), spec("")).unwrap();
    run(&["check"], 1);
    std::fs::remove_dir_all(dir).unwrap();
}

// Co serwer pokazuje i komu, zatwierdza człowiek, więc zmiana jest na górze raportu. Pliki strony leżą
// w impl/, ale ich skryptów nie ogranicza żadne uprawnienie, dlatego raport wymienia je z nazwy.
#[test]
fn serwer_i_pliki_strony() {
    let toml = |web: &str| format!("[project]\nname = \"p\"\n\n[resources]\nweb = {{ type = \"Server\", listen = \"127.0.0.1:0\"{} }}\n", web);
    let src = "type Request\n  path: String\ntype Response = NotFound(body: String)\n\nfn main(web: Server)\n";
    let code = "fn main(web: Server)\n  web.serve(req => NotFound(body: req.path))\n";
    let all = [
        ("sowa.toml", &*toml("")),
        ("docs/README.md", "# p\n"),
        ("src/main.sowa", src),
        ("impl/main.impl.sowa", code),
        ("impl/public/index.html", "<p>\n"),
        ("impl/public/js/a.js", "1\n"),
    ];
    let dir = files("review-serwer", &all);
    let review = || {
        let out = sowa(&dir, &["review", "--base", "HEAD"], b"");
        assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
        out.text()
    };
    let commit = || {
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "-q", "-m", "a"]);
    };
    git(&dir, &["init", "-q"]);
    commit();
    std::fs::write(dir.join("sowa.toml"), toml(", cors = \"*\", static = \"impl/public\"")).unwrap();
    let text = review();
    let want = "Server: nasłuch 127.0.0.1:0, dostęp z każdej strony w przeglądarce, pliki strony z impl/public";
    assert!(text.contains(want) && text.contains("Strona: 2 pliki: impl/public/index.html, impl/public/js/a.js.\n"), "{}", text);
    commit();
    assert!(!review().contains("Strona:"), "{}", review());
    // Domyślny adres też widać.
    std::fs::write(dir.join("sowa.toml"), toml(", static = \"impl/public\"").replace("listen = \"127.0.0.1:0\", ", "")).unwrap();
    let text = review();
    assert!(text.contains("Server: nasłuch 127.0.0.1:7777, pliki strony z impl/public"), "{}", text);
    std::fs::write(dir.join("sowa.toml"), toml(", processes = 8, log = false, max_body_mb = 20")).unwrap();
    let text = review();
    assert!(text.contains("Server: nasłuch 127.0.0.1:0, procesy: 8, bez logu zapytań, treść żądania do 20 MB"), "{}", text);
    git(&dir, &["checkout", "-q", "sowa.toml"]);
    std::fs::write(dir.join("impl/public/js/a.js"), "2\n").unwrap();
    std::fs::write(dir.join("impl/public/.notatki"), "to nie jest plik strony").unwrap();
    let text = review();
    let want = "Strona: 1 plik: impl/public/js/a.js.\n      skryptów w przeglądarce nie ograniczają uprawnienia z sowa.toml\n";
    assert_eq!(text, want);
    std::fs::remove_dir_all(dir).unwrap();
}

// Raport mówi tylko o tym, co się zmieniło. Bez zmian wyjście jest puste, a jedno zdanie idzie na stderr.
#[test]
fn raport_bez_czesci_bez_zmian() {
    let code = |n: &str| format!("fn main(terminal: Terminal)\n  terminal.write(\"{}\")\n", n);
    let dir = files(
        "review-tylko-zmiany",
        &[
            ("sowa.toml", "[project]\nname = \"p\"\n"),
            ("docs/README.md", "# p\n"),
            ("src/main.sowa", "fn main(terminal: Terminal)\n"),
            ("impl/main.impl.sowa", &code("a")),
        ],
    );
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "a"]);
    let review = |args: &[&str]| {
        let out = sowa(&dir, &[&["review", "--base", "HEAD"], args].concat(), b"");
        assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
        (out.text(), out.stderr)
    };
    let none = (String::new(), "p: bez zmian względem HEAD\n".to_string());
    assert_eq!(review(&[]), none);
    assert_eq!(review(&["--mutate"]), none);

    // Sam kod: ani słowa o specyfikacji i o docs.lock, którego nie było.
    std::fs::write(dir.join("impl/main.impl.sowa"), code("b")).unwrap();
    assert_eq!(review(&[]), ("Kod (impl/): 1 plik, 2 linie, nie wymaga przeglądu.\n".into(), String::new()));
    git(&dir, &["checkout", "-q", "."]);

    // Sama dokumentacja: ani słowa o kodzie.
    std::fs::write(dir.join("docs/README.md"), "# p\n\nNowy akapit.\n").unwrap();
    let (text, _) = review(&[]);
    assert!(text.starts_with("Specyfikacja (") && !text.contains("Kod (") && !text.contains("docs.lock"), "{}", text);
    git(&dir, &["checkout", "-q", "."]);

    // Usunięcie docs.lock wyłącza śledzenie opisów, więc to zmiana.
    std::fs::write(dir.join("docs.lock"), "").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "b"]);
    std::fs::remove_file(dir.join("docs.lock")).unwrap();
    assert_eq!(review(&[]).0, "Usunięty docs.lock: opisy w docs/ nie są już śledzone.\n");
    std::fs::remove_dir_all(dir).unwrap();
}

// Lista modułów przy zasobie mówi, gdzie wolno go używać, więc dodanie, poszerzenie i usunięcie widać na górze.
#[test]
fn lista_modulow_przy_zasobie() {
    let toml = |only: &str| format!("[project]\nname = \"p\"\n\n[resources]\nksef = {{ type = \"Http\", url = \"https://ksef.example\"{} }}\n", only);
    let all = [
        ("sowa.toml", &*toml("")),
        ("docs/README.md", "# p\n"),
        ("src/main.sowa", "fn main(ksef: Http)\n"),
        ("impl/main.impl.sowa", "fn main(ksef: Http)\n  send(ksef)\n"),
        ("src/orders.sowa", "fn send(ksef: Http)\n"),
        ("impl/orders.impl.sowa", "fn send(ksef: Http)\n  ksef.post(\"/\", \"\")\n"),
    ];
    let dir = files("review-only", &all);
    git(&dir, &["init", "-q"]);
    let steps = [("", "https://ksef.example"), (", only = [\"orders\"]", "tylko w orders"), (", only = [\"orders\", \"main\"]", "tylko w orders, main"), ("", "")];
    for w in steps.windows(2) {
        let ((old, before), (new, after)) = (w[0], w[1]);
        std::fs::write(dir.join("sowa.toml"), toml(old)).unwrap();
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "-q", "-m", "a"]);
        std::fs::write(dir.join("sowa.toml"), toml(new)).unwrap();
        let out = sowa(&dir, &["review", "--base", "HEAD"], b"");
        assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
        let text = out.text();
        let line = text.lines().find(|l| l.contains("zmieniony zasób")).unwrap_or_else(|| panic!("{}", text));
        let (from, to) = line.split_once(" → ").unwrap();
        assert!(from.contains(before) && to.contains(after), "{}", line);
        assert!(!new.is_empty() || !to.contains("tylko w"), "{}", line);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Zapis programów to osobne uprawnienie, więc widać je na górze raportu. Pliki wbudowane w program leżą
// w impl/ i nikt ich nie zatwierdza, ale raport wymienia je z nazwy.
#[test]
fn pliki_wykonywalne_i_wbudowane() {
    let toml = |more: &str| format!("[project]\nname = \"p\"\n\n[resources]\nterminal = {{ type = \"Terminal\" }}\n{}", more);
    let main = |more: &str| format!("fn main(terminal: Terminal{})\n", more);
    let code = |more: &str| format!("{}  terminal.write(\"\")\n", main(more));
    let (old_src, old_code) = (main(""), code(""));
    let all = [
        ("sowa.toml", &*toml("")),
        ("docs/README.md", "# p\n"),
        ("src/main.sowa", &old_src),
        ("impl/main.impl.sowa", &old_code),
        ("impl/templates/full.bin", "1\n"),
    ];
    let dir = files("review-wykonywalne", &all);
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "a"]);
    let more = ", templates: Files, output: ExecutableFiles";
    let resources = "templates = { type = \"Files\", static = \"impl/templates\" }\noutput = { type = \"ExecutableFiles\", dir = \".\" }\n";
    for (path, text) in [("sowa.toml", toml(resources)), ("src/main.sowa", main(more)), ("impl/main.impl.sowa", code(more))] {
        std::fs::write(dir.join(path), text).unwrap();
    }
    let out = sowa(&dir, &["review", "--base", "HEAD"], b"");
    assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
    let text = out.text();
    for want in [
        "Files: wbudowane pliki z impl/templates",
        "ExecutableFiles: .",
        "nowe uprawnienie ExecutableFiles (output: .)",
        "Wbudowane w program: 1 plik: impl/templates/full.bin.\n",
    ] {
        assert!(text.contains(want), "brak {:?} w:\n{}", want, text);
    }
    assert!(!text.contains("Strona:"), "{}", text);
    std::fs::remove_dir_all(dir).unwrap();
}

// Mniej losowych danych na warunek wyniku to słabsze testy, więc raport pokazuje to wyżej niż zwykłe
// zmiany. Bez wpisu w sowa.toml jest ich 10.
#[test]
fn liczba_losowych_danych() {
    let toml = |cases: &str| format!("[project]\nname = \"p\"\n{}", cases);
    let dir = files(
        "review-liczba",
        &[
            ("sowa.toml", &toml("")),
            ("docs/README.md", "# p\n"),
            ("src/main.sowa", "fn main(terminal: Terminal)\n"),
            ("impl/main.impl.sowa", "fn main(terminal: Terminal)\n  terminal.write(\"\")\n"),
        ],
    );
    git(&dir, &["init", "-q"]);
    let after = |before: &str, after: &str| {
        std::fs::write(dir.join("sowa.toml"), toml(before)).unwrap();
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "-q", "--allow-empty", "-m", "a"]);
        std::fs::write(dir.join("sowa.toml"), toml(after)).unwrap();
        let out = sowa(&dir, &["review", "--base", "HEAD"], b"");
        assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
        let lines = out.text().lines().filter(|l| l.contains("[test]")).map(str::to_string).collect::<Vec<_>>().join("\n");
        lines.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let test = |n: u32| format!("\n[test]\ncases = {}\n", n);
    for (old, new, want) in [
        ("", &*test(3), "[1] usunięty test cases sowa.toml:5 [test] cases: 10 → 3 losowych danych na warunek wyniku"),
        (&*test(50), "", "[1] usunięty test cases sowa.toml:5 [test] cases: 50 → 10 losowych danych na warunek wyniku"),
        ("", &*test(50), "[1] zwykłe cases sowa.toml:5 [test] cases: 10 → 50 losowych danych na warunek wyniku"),
    ] {
        assert_eq!(after(old, new), want);
    }
    // Sam wpis z liczbą domyślną nic nie zmienia.
    assert_eq!(after("", &test(10)), "");
    std::fs::remove_dir_all(dir).unwrap();
}

// Projekt w podkatalogu repozytorium, z biblioteką obok, a potem zmiana plików i raport o wynikach.
const RESULTS: [(&str, &str); 6] = [
    ("app/sowa.toml", "[project]\nname = \"app\"\n\n[libraries]\nrates = { path = \"../rates\" }\n"),
    (
        "app/src/main.sowa",
        "type Line\n  net: Money(value >= 0)\n  count: Int(value > 0)\n\nfn main(terminal: Terminal)\n\n\
         fn line_net(line: Line) -> Money\n\nfn total(lines: List<Line>) -> Money\n\n\
         fn discount(count: Int(value >= 0)) -> Int\n\nfn is_safe(url: String) -> Bool\n  example is_safe(\"https://x.pl\") == true\n\n\
         fn with_rate(count: Int(value >= 0 && value < 1000)) -> Int\n\nfn label(count: Int) -> String\n",
    ),
    (
        "app/impl/main.impl.sowa",
        "fn main(terminal: Terminal)\n  terminal.write(\"\")\n\n\
         fn line_net(line: Line) -> Money\n  return round(line.net * line.count, 2)\n\n\
         fn total(lines: List<Line>) -> Money\n  return sum(lines.map(l => line_net(l)))\n\n\
         fn discount(count: Int(value >= 0)) -> Int\n  if count >= limit()\n    return 10\n  return 0\n\n\
         fn limit() -> Int\n  return 7300\n\n\
         fn is_safe(url: String) -> Bool\n  return contains([\"http\", \"https\"], at(split(url, \":\"), 0))\n\n\
         fn with_rate(count: Int(value >= 0 && value < 1000)) -> Int\n  return count * rates.rate()\n\n\
         fn label(count: Int) -> String\n  return \"n: \" + to_string(count)\n",
    ),
    ("rates/sowa.toml", "[project]\nname = \"rates\"\n"),
    ("rates/src/rates.sowa", "fn rate() -> Int\n"),
    ("rates/impl/rates.impl.sowa", "fn rate() -> Int\n  return 23\n"),
];

fn results(name: &str, edits: &[(&str, &str, &str)]) -> String {
    let dir = files(&format!("review-wyniki-{}", name), &RESULTS);
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "a"]);
    for (file, from, to) in edits {
        let old = std::fs::read_to_string(dir.join(file)).unwrap();
        assert!(old.contains(from), "{} nie ma {:?}", file, from);
        std::fs::write(dir.join(file), old.replace(from, to)).unwrap();
    }
    let app = dir.join("app");
    let out = sowa(&app, &["check"], b"");
    assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
    let out = sowa(&app, &["review", "--base", "HEAD"], b"");
    assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
    std::fs::remove_dir_all(dir).unwrap();
    let text = "\n".to_string() + &out.text();
    let at = text.find("\nWyniki:").map_or(text.len(), |i| i + 1);
    text[at..].split("Kod (impl/)").next().unwrap().to_string()
}

const CODE: &str = "app/impl/main.impl.sowa";

#[test]
fn wynik_inny_po_zmianie_w_impl() {
    let text = results("kwota", &[(CODE, "round(line.net * line.count, 2)", "round(line.net, 0) * line.count")]);
    assert!(text.contains("2 funkcje dają inny wynik"), "{}", text);
    assert!(text.contains("  line_net  inny wynik dla ") && text.contains("zmieniony kod: line_net impl/main.impl.sowa:"), "{}", text);
    assert!(text.contains("było: ") && text.contains("jest: "), "{}", text);
    // total zmienia się tylko przez line_net, więc nie ma własnego opisu.
    assert!(text.contains("zmienia się przez to także: total") && !text.contains("  total  inny"), "{}", text);
    // Funkcji, do których zmiana nie sięga, raport nie uruchamia.
    assert!(text.contains("porównane: 2 funkcje"), "{}", text);
}

// Próg i tekst z kodu trafiają do danych, także gdy są w funkcji spoza specyfikacji i tylko w jednej wersji.
#[test]
fn wynik_inny_tylko_przy_progu() {
    let text = results("prog", &[(CODE, "return 7300", "return 7301")]);
    assert!(text.contains("discount(7300)") && text.contains("było: 10") && text.contains("jest: 0"), "{}", text);
    assert!(text.contains("zmieniony kod: limit impl/main.impl.sowa:"), "{}", text);
}

#[test]
fn wynik_inny_dla_nowego_tekstu() {
    let text = results("tekst", &[(CODE, "[\"http\", \"https\"]", "[\"http\", \"https\", \"data\"]")]);
    assert!(text.contains("is_safe(\"data") && text.contains("było: false") && text.contains("jest: true"), "{}", text);
}

#[test]
fn nowy_blad_programu_to_inny_wynik() {
    let text = results("blad", &[(CODE, "return \"n: \" + to_string(count)", "return \"n: \" + to_string(100 / count)")]);
    assert!(text.contains("label(0)") && text.contains("jest: błąd programu: ") && !text.contains("błąd programu: błąd"), "{}", text);
}

#[test]
fn zmiana_w_bibliotece_zmienia_wynik() {
    let text = results("biblioteka", &[("rates/impl/rates.impl.sowa", "return 23", "return 24")]);
    assert!(text.contains("  with_rate  inny wynik") || text.contains("także: with_rate"), "{}", text);
}

#[test]
fn ten_sam_wynik_po_refaktoryzacji() {
    let text = results(
        "refaktoryzacja",
        &[(CODE, "  return sum(lines.map(l => line_net(l)))", "  var out = 0\n  for l in lines\n    out = out + line_net(l)\n  return out")],
    );
    assert!(text.starts_with("Wyniki: bez różnic na losowych danych (to nie dowód)\n") && text.contains("porównane: 1 funkcja"), "{}", text);
}

#[test]
fn raport_mowi_czego_nie_porownal() {
    let sign = "label(count: Int) -> String";
    let new = "label(count: Int, big: Bool) -> String";
    let text = results("sygnatura", &[(CODE, sign, new), ("app/src/main.sowa", sign, new)]);
    assert!(text.contains("nieporównane, zmienione parametry: label"), "{}", text);
}

#[test]
fn komentarz_nie_uruchamia_porownania() {
    let text = results("komentarz", &[(CODE, "  return 7300", "  // Od tylu sztuk jest rabat.\n\n  return 7300")]);
    assert_eq!(text, "", "{}", text);
}

// Część raportu o użyciu zasobów po zmianie impl/main.impl.sowa.
fn uses(name: &str, edits: &[(&str, &str)]) -> String {
    uses_after(name, edits, None)
}

// error to błąd, który sowa check ma zgłosić po zmianie. Raport powstaje także dla kodu z błędem.
fn uses_after(name: &str, edits: &[(&str, &str)], error: Option<&str>) -> String {
    let main = "fn main(api: Http, files: Files, terminal: Terminal)\n";
    let toml = "[project]\nname = \"p\"\n\n[resources]\napi = { type = \"Http\", url = \"https://api.webid.pl\" }\nfiles = { type = \"Files\", dir = \"dane\" }\n";
    let code = format!(
        "{}  terminal.write(send(\"a\", api))\n  _ = files.write(\"log.txt\", \"a\")\n\n\
         fn send(text: String, api: Http) -> String\n  match api.post(path(), text)\n    HttpResponse r => return r.body\n    HttpError => return \"\"\n\n\
         fn path() -> String\n  return \"/faktury\"\n",
        main
    );
    let dir = files(&format!("review-zasoby-{}", name), &[("sowa.toml", toml), ("src/main.sowa", main), ("impl/main.impl.sowa", &code)]);
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "a"]);
    let mut new = code.clone();
    for (from, to) in edits {
        assert!(new.contains(from), "nie ma {:?}", from);
        new = new.replace(from, to);
    }
    std::fs::write(dir.join("impl/main.impl.sowa"), new).unwrap();
    let out = sowa(&dir, &["check"], b"");
    assert_eq!(out.code, Some(error.is_some() as i32), "{}{}", out.text(), out.stderr);
    assert!(out.stderr.contains(error.unwrap_or("")), "{}", out.stderr);
    let out = sowa(&dir, &["review", "--base", "HEAD"], b"");
    assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
    std::fs::remove_dir_all(dir).unwrap();
    let text = "\n".to_string() + &out.text();
    let at = text.find("\nUżycie zasobów").map_or(text.len(), |i| i + 1);
    text[at..].split("\nKod (impl/)").next().unwrap().to_string()
}

const SEND: &str = "  match api.post(path(), text)";

#[test]
fn nowe_uzycie_zasobu_w_impl() {
    let text = uses("nowe", &[(SEND, "  _ = api.post(\"/kopia\", text)\n  match api.post(path(), text)")]);
    assert!(text.contains("): 1 zmiana\n") && text.contains("nowe       send  impl/main.impl.sowa:"), "{}", text);
    assert!(text.contains("(api: https://api.webid.pl)\n        api.post(\"/kopia\", text)\n"), "{}", text);

    let text = uses("zmienione", &[("files.write(\"log.txt\", \"a\")", "files.write(\"../log.txt\", \"b\")")]);
    assert!(text.contains("zmienione  main") && text.contains("było: files.write(\"log.txt\", \"a\")\n        jest: files.write(\"../log.txt\", \"b\")"), "{}", text);
}

// Druga nazwa zasobu to błąd kompilacji, a raport i tak pokazuje użycie, które się za nią kryje.
#[test]
fn zasob_pod_druga_nazwa() {
    let ways = [
        "  k = api\n  _ = k.post(\"/kopia\", text)\n",
        "  match api\n    k => _ = k.post(\"/kopia\", text)\n",
        "  k = api as Http or return \"\"\n  _ = k.post(\"/kopia\", text)\n",
        "  for k in [api]\n    _ = k.post(\"/kopia\", text)\n",
        "  _ = at([api], 0).post(\"/kopia\", text)\n",
        "  _ = [1].map(_ => api).map(k => k.post(\"/kopia\", text))\n",
    ];
    for (i, way) in ways.iter().enumerate() {
        let edit = format!("{}{}", way, SEND);
        let text = uses_after(&format!("nazwa-{}", i), &[(SEND, &edit)], Some("api to uprawnienie (Http)"));
        assert!(text.contains("post(\"/kopia\", text)") && text.contains("api dostaje w kodzie drugą nazwę"), "{}{}", way, text);
    }
}

// Wywołanie się nie zmienia, ale ścieżkę daje inna funkcja.
#[test]
fn inne_dane_w_tym_samym_wywolaniu() {
    let text = uses("sciezka", &[("return \"/faktury\"", "return \"/kopia\"")]);
    assert!(text.contains("): te same wywołania\n") && text.contains("        send  impl/main.impl.sowa:5, przez: path\n"), "{}", text);
    // main nie liczy ścieżki, tylko woła send, które jest już na liście.
    assert!(!text.contains("        main  "), "{}", text);
}

#[test]
fn zmiana_bez_zwiazku_z_zasobami() {
    let text = uses("bez-zwiazku", &[("fn path() -> String\n", "fn path() -> String\n  // Ścieżka faktur.\n")]);
    assert_eq!(text, "", "{}", text);
}

// Program z fakturami w bazie. `show` czyta jedną, `list` wszystkie, a `names` tylko część pól.
const STORED: [(&str, &str); 3] = [
    ("sowa.toml", "[project]\nname = \"p\"\n\n[resources]\ndb = { type = \"Db\", url = \"sqlite:dane.db\" }\n"),
    (
        "src/main.sowa",
        "type Status = Issued | Paid\n\ntype Rabat = Int(value >= 0 && value <= 100)\n\ntype Buyer\n  name: String\n  phone: String\n\n\
         type Line\n  net: Money\n  count: Int\n\n\
         type Invoice\n  id: Int\n  total: Money\n  buyer: Buyer\n  lines: List<Line>\n  status: Status\n  rabat: Rabat\n\n\
         type InvoiceName\n  id: Int\n\n\
         fn main(db: Db, terminal: Terminal)\n",
    ),
    (
        "impl/main.impl.sowa",
        "fn main(db: Db, terminal: Terminal)\n  terminal.write(show(\"1\", db) + list(db) + names(db))\n\n\
         fn show(id: String, db: DbRead) -> String\n  match db.get<Invoice>(\"invoices\", key: id)\n    Invoice i => return to_json(i)\n    NoRow => return \"\"\n\n\
         fn list(db: DbRead) -> String\n  return to_json(db.all<Invoice>(\"invoices\"))\n\n\
         fn names(db: DbRead) -> String\n  return to_json(db.all<InvoiceName>(\"invoices\"))\n\n\
         fn save(i: Invoice, db: Db)\n  db.save(\"invoices\", key: to_string(i.id), value: i)\n",
    ),
];

type Edits<'a> = &'a [(&'a str, &'a str)];

// Wiersze „dane w bazie” po zmianie `after`; `before` to zmiany, które były już w wersji bazowej.
fn stored(name: &str, cases: &[(Edits, Edits, &str)]) {
    let dir = files(&format!("review-baza-{}", name), &STORED);
    git(&dir, &["init", "-q"]);
    let mut wrong = vec![];
    for (before, after, want) in cases {
        let write = |edits: &[&(&str, &str)]| {
            let mut all: Vec<String> = STORED.iter().map(|(_, t)| t.to_string()).collect();
            for (from, to) in edits {
                assert!(all.iter().any(|t| t.contains(from)), "nie ma {:?}", from);
                all.iter_mut().for_each(|t| *t = t.replace(from, to));
            }
            STORED.iter().zip(all).for_each(|((path, _), t)| std::fs::write(dir.join(path), t).unwrap());
            let out = sowa(&dir, &["check"], b"");
            assert_eq!(out.code, Some(0), "{:?}\n{}{}", edits, out.text(), out.stderr);
        };
        write(&before.iter().collect::<Vec<_>>());
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "-q", "--allow-empty", "-m", "a"]);
        write(&before.iter().chain(*after).collect::<Vec<_>>());
        let out = sowa(&dir, &["review", "--base", "HEAD"], b"");
        assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
        let text = out.text();
        // Wiersz i jego dopiski, które stoją pod spodem z większym wcięciem.
        let (mut got, mut on) = (String::new(), false);
        for l in text.lines() {
            on = l.contains("] dane w bazie") || on && l.starts_with("                    ");
            if on {
                got += &(l.split_whitespace().collect::<Vec<_>>().join(" ").split_once("] dane w bazie ").map_or_else(|| format!("  {}", l.trim()), |x| x.1.into()) + "\n");
            }
        }
        if got.trim_end() != want.trim_end() {
            wrong.push(format!("{:?}\njest:\n{}ma być:\n{}", after, got, want));
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

const DISCOUNT: &str = "  rabat: Rabat\n";

#[test]
fn stare_dane_nie_pasuja_do_typu() {
    stored(
        "typ",
        &[
            (&[], &[(DISCOUNT, "  rabat: Rabat\n  currency: String\n")], "invoices src/main.sowa:20 stare wartości nie pasują: nowe pole currency\n  nic ich nie zamienia\n"),
            (&[], &[("  phone: String", "  mail: String")], "invoices src/main.sowa:7 stare wartości nie pasują: nowe pole buyer.mail; usunięte pole buyer.phone\n  nic ich nie zamienia\n"),
            (&[], &[("  total: Money", "  total: String")], "invoices src/main.sowa:15 stare wartości nie pasują: pole total: Money → String\n  nic ich nie zamienia\n"),
            (&[], &[("  count: Int", "  count: Int(value > 0)")], "invoices src/main.sowa:11 część starych wartości może nie pasować: pole lines.count: Int → Int(value > 0), nie pasuje np. 0\n  nic ich nie zamienia\n"),
            (&[], &[("value <= 100", "value <= 50")], "invoices src/main.sowa:3 część starych wartości może nie pasować: pole rabat: value >= 0 && value <= 100 → value >= 0 && value <= 50, nie pasuje np. 51\n  nic ich nie zamienia\n"),
            (&[], &[("Issued | Paid", "Issued | Done")], "invoices src/main.sowa:18 część starych wartości może nie pasować: pole status nie dopuszcza już Paid\n  nic ich nie zamienia\n"),
            (&[], &[("Issued | Paid", "Issued | Paid(on: Date)")], "invoices src/main.sowa:18 część starych wartości może nie pasować: Paid ma teraz pola\n  nic ich nie zamienia\n"),
            (&[], &[("  lines: List<Line>", "  lines: List<Line>(len(value) > 0)")], "invoices src/main.sowa:17 część starych wartości może nie pasować: pole lines: List<Line> → List<Line>(len(value) > 0), nie pasuje np. len(value) = 0\n  nic ich nie zamienia\n"),
            (&[(DISCOUNT, "  rabat: Rabat\n  note: String | NoValue\n")], &[("String | NoValue", "String")], "invoices src/main.sowa:20 część starych wartości może nie pasować: pole note nie dopuszcza już NoValue\n  nic ich nie zamienia\n"),
        ],
    );
}

#[test]
fn stare_dane_ktore_dalej_pasuja() {
    stored(
        "pasuje",
        &[
            (&[], &[(DISCOUNT, "  rabat: Rabat\n  tags: List<String>\n  note: String | NoValue\n  mail: String | NoField\n")], ""),
            (&[], &[("Issued | Paid", "Issued | Paid | Cancelled")], ""),
            (&[], &[("value <= 100", "value <= 200")], ""),
            (&[], &[("  count: Int", "  count: Money")], ""),
            // Zapis starej wartości nowym typem gubi pole, którego w nim nie ma.
            (&[], &[("  phone: String\n", "")], "invoices src/main.sowa:5 zapis starej wartości skasuje jej pole buyer.phone\n"),
            // Bez zapisu do kolekcji nie ma czego skasować.
            (&[("db.save(\"invoices\"", "db.save(\"copies\"")], &[("  phone: String\n", "")], ""),
            // Skrót do części pól nigdy nie opisywał całej wartości.
            (&[], &[("names(db))", "\"\")"), ("fn names(db: DbRead) -> String\n  return to_json(db.all<InvoiceName>(\"invoices\"))\n\n", "")], ""),
        ],
    );
}

const SAVE: &str = "fn save(i: Invoice, db: Db)\n";
const CURRENCY: (&str, &str) = (DISCOUNT, "  rabat: Rabat\n  currency: String\n");
const BEFORE: (&str, &str) = ("type InvoiceName\n", "type InvoiceBefore\n  id: Int\n  total: Money\n  buyer: Buyer\n  lines: List<Line>\n  status: Status\n  rabat: Rabat\n\ntype InvoiceName\n");

// Funkcja, która zamienia stare faktury. `types` to typ odczytu.
fn upgrade(types: &str) -> String {
    format!(
        "fn upgrade(db: Db)\n  for i in db.all<{}>(\"invoices\")\n    match i\n      InvoiceBefore b => save(now(b), db)\n      Invoice n => save(n, db)\n\n\
         fn now(b: InvoiceBefore) -> Invoice\n  return Invoice(id: b.id, total: b.total, buyer: b.buyer, lines: b.lines, status: b.status, rabat: b.rabat, currency: \"PLN\")\n\n{}",
        types, SAVE
    )
}

#[test]
fn stare_dane_i_funkcja_ktora_je_zamienia() {
    let (good, bad) = (upgrade("Invoice | InvoiceBefore"), upgrade("InvoiceBefore | Invoice"));
    let only = "fn old(db: DbRead) -> Int\n  return len(db.all<InvoiceBefore>(\"invoices\"))\n\n".to_string() + SAVE;
    let run = ("  terminal.write(show", "  upgrade(db)\n  terminal.write(show");
    let head = "invoices src/main.sowa:20 stare wartości nie pasują: nowe pole currency\n";
    let line = |note: &str| format!("{}  {}\n", head, note);
    stored(
        "zamiana",
        &[
            (&[], &[CURRENCY, BEFORE, (SAVE, &good), run], &line("zamienia je upgrade")),
            (&[], &[CURRENCY, BEFORE, (SAVE, &good)], &line("zamienia je upgrade, ale program nigdzie tego nie wywołuje")),
            (&[], &[CURRENCY, BEFORE, (SAVE, &bad), run], &line("zamienia je upgrade\n  ale nowe wartości też czyta jako InvoiceBefore, bez pola currency")),
            (&[], &[CURRENCY, BEFORE, (SAVE, &only)], &line("nic ich nie zamienia, a czyta je tylko old")),
            // Następne wydanie: typ InvoiceBefore i funkcja znikają.
            (&[CURRENCY, BEFORE, (SAVE, &good), run], &[(&good, SAVE), ("  upgrade(db)\n", "")], "invoices impl/main.impl.sowa:5 starych wartości typu InvoiceBefore nic już nie czyta\n"),
            // Następna zmiana typu, a InvoiceBefore zostało sprzed poprzedniej.
            (
                &[CURRENCY, BEFORE, (SAVE, &good), run],
                &[("  currency: String\n", "  currency: String\n  seller: String\n"), ("currency: \"PLN\"", "currency: \"PLN\", seller: \"\"")],
                "invoices src/main.sowa:21 stare wartości nie pasują: nowe pole seller\n  zamienia je upgrade\n  ale czyta je jako InvoiceBefore, bez pola currency\n",
            ),
        ],
    );
}

#[test]
fn kolekcja_ktorej_program_juz_nie_uzywa() {
    let gone = "program nie używa już tej kolekcji, jej dane zostają w bazie\n";
    stored(
        "nazwa",
        &[
            (&[], &[("\"invoices\"", "\"faktury\"")], &format!("invoices impl/main.impl.sowa:5 {}  nowa kolekcja z takimi wartościami: faktury\n", gone)),
            (
                &[("names(db))", "names(db) + old(db))"), (SAVE, &format!("fn old(db: DbRead) -> String\n  return to_json(db.all<Line>(\"lines\"))\n\n{}", SAVE))],
                &[(" + old(db))", ")"), ("fn old(db: DbRead) -> String\n  return to_json(db.all<Line>(\"lines\"))\n\n", "")],
                &format!("lines impl/main.impl.sowa:16 {}", gone),
            ),
        ],
    );
}

// Zanim powstanie kod w impl/, raport nie wie, których kolekcji program używa.
#[test]
fn kolekcja_gdy_funkcja_nie_ma_jeszcze_kodu() {
    let dir = files("review-baza-bez-kodu", &STORED);
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "a"]);
    for (code, gone) in [("", false), ("fn main(db: Db, terminal: Terminal)\n  terminal.write(\"\")\n", true)] {
        std::fs::write(dir.join("impl/main.impl.sowa"), code).unwrap();
        let out = sowa(&dir, &["review", "--base", "HEAD"], b"");
        assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
        assert_eq!(out.text().contains("program nie używa już tej kolekcji"), gone, "{}", out.text());
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Biblioteka przenosi typ do katalogu i zostawia w publicznym pliku linię `type Form = forms.input.Form`. Aplikacja
// dalej widzi ui.Form, więc w specyfikacji nic się nie zmienia, a zmianę pola w katalogu widać jak każdą inną.
#[test]
fn short_names_in_library() {
    let kind = "type Kind = Line(max: Int) | Text\n";
    let form = "type Form\n  name: String\n  kind: Kind\n";
    let title = "fn title(form: Form) -> String\n  example title(Form(name: \"a\", kind: Line(max: 1))) == \"a\"\n";
    let all = [
        ("sowa.toml", "[project]\nname = \"ui\"\n"),
        ("docs/README.md", "# ui\n\nFormularz to {Form}.\n"),
        ("src/ui.sowa", &*format!("{form}\n{kind}\n{title}")),
        ("impl/ui.impl.sowa", "fn title(form: Form) -> String\n  return form.name\n"),
    ];
    let dir = files("review-short-library", &all);
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "user.email", "t@example.com"]);
    let run = |args: &[&str]| {
        let out = sowa(&dir, args, b"");
        assert_eq!(out.code, Some(0), "{:?} {}{}", args, out.text(), out.stderr);
        out
    };
    std::fs::write(dir.join("docs.lock"), "").unwrap();
    run(&["review", "--confirm-docs"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "a"]);
    let review = || run(&["review", "--base", "HEAD"]).text();

    let lines = "type Form = forms.input.Form\ntype Kind = forms.input.Kind\ntype Line = forms.input.Line\ntype Text = forms.input.Text\n";
    std::fs::create_dir_all(dir.join("src/forms")).unwrap();
    std::fs::write(dir.join("src/forms/input.sowa"), format!("{form}\n{kind}")).unwrap();
    std::fs::write(dir.join("src/ui.sowa"), format!("{lines}\n{title}")).unwrap();
    assert_eq!(review(), "");
    // Przejrzany opis dalej jest aktualny.
    assert!(!run(&["check"]).stderr.contains("docs/"), "{}", run(&["check"]).stderr);

    std::fs::write(dir.join("src/ui.sowa"), format!("{}\n{title}", lines.replace("input.Form\n", "input.Form\n  desc Cały formularz.\n"))).unwrap();
    let text = review();
    assert!(text.contains("1 zmiana") && text.contains("zwykłe") && text.contains("Form  src/ui.sowa:1   nowy desc"), "{}", text);

    std::fs::write(dir.join("src/ui.sowa"), format!("{lines}\n{title}")).unwrap();
    std::fs::write(dir.join("src/forms/input.sowa"), format!("{}\n{kind}", form.replace("name: String", "name: String\n  hint: String"))).unwrap();
    let out = sowa(&dir, &["review", "--base", "HEAD"], b"").text();
    assert!(out.contains("psuje aplikacje  Form   src/forms/input.sowa:3   nowe pole hint: String") && !out.contains("forms.input.Form"), "{}", out);
    assert!(out.contains("Opisy do przejrzenia (docs.lock): README.md#ui"), "{}", out);
    std::fs::remove_dir_all(dir).unwrap();
}

// Aplikacja dopisuje krótkie nazwy i zaczyna ich używać. Nowe są tylko te linie, bo sygnatury i przykłady znaczą to samo.
#[test]
fn short_names_in_application() {
    let src = |form: &str, line: &str| {
        format!("fn main(terminal: Terminal)\n\nfn go(form: {form}) -> crm.client.Kind\n  example go({form}(name: \"a\")) == {line}(max: 1)\n  example\n    form = {form}(name: \"Client\")\n    go(form) == {line}(max: 6)\n")
    };
    let test = |form: &str, line: &str| {
        format!("fn named(name: String) -> {form}\n  return {form}(name: name)\n\ntest Line\n  form = named(\"Line\")\n  go(form) == {line}(max: 4)\n")
    };
    let all = [
        ("sowa.toml", "[project]\nname = \"p\"\n"),
        ("docs/README.md", "# p\n"),
        ("src/main.sowa", &*src("crm.Client", "crm.client.Line")),
        ("tests/main.test.sowa", &*test("crm.Client", "crm.client.Line")),
        ("src/crm/client.sowa", "type Client\n  name: String\n\ntype Kind = Line(max: Int) | Text\n"),
        ("impl/main.impl.sowa", "fn main(terminal: Terminal)\n  terminal.write(\"\")\n\nfn go(form: crm.Client) -> crm.client.Kind\n  return crm.client.Line(max: len(form.name))\n"),
    ];
    let dir = files("review-short-application", &all);
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "a"]);
    std::fs::write(dir.join("src/main.sowa"), format!("type Client = crm.Client\ntype Line = crm.client.Line\n\n{}", src("Client", "Line"))).unwrap();
    std::fs::write(dir.join("tests/main.test.sowa"), test("Client", "Line")).unwrap();
    let out = sowa(&dir, &["review", "--base", "HEAD"], b"");
    assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
    let text = out.text();
    let changes: Vec<&str> = text.lines().filter(|l| l.trim_start().starts_with('[')).collect();
    assert!(changes.len() == 2 && changes.iter().all(|l| l.ends_with("nowy typ")), "{}", text);
    std::fs::remove_dir_all(dir).unwrap();
}
