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
                "impl/main.sw",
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
    assert!(text.ends_with("bez zmian"), "{}", text);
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
        &[("sowa.toml", full), ("docs/README.md", "# p\n"), ("src/main.sowa", &spec(one)), ("impl/main.sw", &code(one))],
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
    std::fs::write(dir.join("impl/main.sw"), code(two)).unwrap();
    run(&["check"], 0);
    let text = run(&["review", "--base", "HEAD"], 0);
    assert!(text.contains("uprawnienie") && text.contains("clock"), "{}", text);

    // Zasób z ustawieniami dalej musi mieć wpis, a wpis nie może mieć innego typu.
    let files_main = "fn main(files: Files, terminal: Terminal)\n";
    std::fs::write(dir.join("src/main.sowa"), spec(files_main)).unwrap();
    std::fs::write(dir.join("impl/main.sw"), code(files_main)).unwrap();
    assert!(run(&["check"], 1).contains("parametry main (files, terminal) muszą odpowiadać zasobom z [resources] w sowa.toml (terminal)"));
    std::fs::write(dir.join("src/main.sowa"), spec(one)).unwrap();
    std::fs::write(dir.join("impl/main.sw"), code(one)).unwrap();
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
        ("impl/main.sw", code),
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
    std::fs::write(dir.join("impl/public/js/a.js"), "2\n").unwrap();
    std::fs::write(dir.join("impl/public/.notatki"), "to nie jest plik strony").unwrap();
    let text = review();
    let want = "Kod (impl/): bez zmian.\nStrona: 1 plik: impl/public/js/a.js.\n      skryptów w przeglądarce nie ograniczają uprawnienia z sowa.toml\n";
    assert!(text.contains("sowa.toml): bez zmian") && text.contains(want), "{}", text);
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
        ("impl/main.sw", "fn main(ksef: Http)\n  send(ksef)\n"),
        ("src/orders.sowa", "fn send(ksef: Http)\n"),
        ("impl/orders.sw", "fn send(ksef: Http)\n  ksef.post(\"/\", \"\")\n"),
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
        ("impl/main.sw", &old_code),
        ("impl/templates/full.bin", "1\n"),
    ];
    let dir = files("review-wykonywalne", &all);
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "a"]);
    let more = ", templates: Files, output: ExecutableFiles";
    let resources = "templates = { type = \"Files\", static = \"impl/templates\" }\noutput = { type = \"ExecutableFiles\", dir = \".\" }\n";
    for (path, text) in [("sowa.toml", toml(resources)), ("src/main.sowa", main(more)), ("impl/main.sw", code(more))] {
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
            ("impl/main.sw", "fn main(terminal: Terminal)\n  terminal.write(\"\")\n"),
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
