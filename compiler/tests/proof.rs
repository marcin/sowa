// Słowo proof: co sowa check udowadnia, co odrzuca i jak zmianę widać w sowa review i check --ci.
mod wspolne;
use std::path::Path;
use std::process::Command;
use wspolne::*;

#[test]
fn prawdziwe_twierdzenia_maja_dowod() {
    let all = project("proof", "proof-dobre");
    let dir = all.join("dobre");
    let out = sowa(&dir, &["check"], b"");
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    // sowa test liczy je też na losowych danych, więc fałszywy dowód ma jeszcze jedną okazję wyjść na jaw.
    let fast = sowa(&dir, &["test"], b"");
    assert!(fast.code == Some(0) && fast.text().contains("proof: 63 (po 100 przypadków)"), "{}", fast.text());
    same("sowa test", &fast, &sowa(&dir, &["test", "--release"], b""));
    // Mała liczba przypadków osłabia tylko warunki wyniku.
    for (n, want) in [("3", "proof: 63 (po 100 przypadków)"), ("200", "proof: 63 (po 200 przypadków)")] {
        let out = sowa(&dir, &["test", "--cases", n], b"");
        assert!(out.code == Some(0) && out.text().contains(want), "{}{}", out.text(), out.stderr);
    }
    std::fs::remove_dir_all(all).unwrap();
}

// Każda linia proof w tych projektach jest błędem i nic poza nimi. W typy błąd widać bez szukania dowodu.
#[test]
fn falszywe_twierdzenia_sa_bledem() {
    let all = project("proof", "proof-zle");
    for name in ["zle", "typy"] {
        let dir = all.join(name);
        let mut want = vec![];
        for file in [format!("impl/{}.impl.sowa", name), format!("src/{}.sowa", name)] {
            let text = std::fs::read_to_string(dir.join(&file)).unwrap();
            want.extend(text.lines().enumerate().filter(|(_, l)| l.starts_with("  proof ")).map(|(i, _)| format!("{}:{}", file, i + 1)));
        }
        let out = sowa(&dir, &["check"], b"");
        let errors = out.stderr.lines().filter_map(|l| l.strip_prefix("błąd: "));
        let got: Vec<String> = errors.map(|l| l.split(':').take(2).collect::<Vec<_>>().join(":")).collect();
        assert_eq!((out.code, got), (Some(1), want), "{}", out.stderr);
    }
    std::fs::remove_dir_all(all).unwrap();
}

const TOML: &str = "[project]\nname = \"app\"\n";
const ADD: &str = "fn add(a: Int, b: Int) -> Int\n";

// Dane w komunikacie są znane, bo typ parametru ma jedną wartość. Pętla w down nie ma dla nich końca.
#[test]
fn komunikaty() {
    let src = "fn three(n: Int(value >= 3 && value <= 3)) -> Int
  desc Trzy.
  proof three(n) == 4
  proof 6 / (n - 3) == 2
  proof three(n) == down(-n)

fn down(n: Int(value >= -3 && value <= -3)) -> Int
  desc Odejmuje bez końca.
  proof down(n) == 0

FLAGS
  desc Liczy zaznaczone pola.
  proof count(ARGS) <= 12
";
    let body = "fn three(n: Int(value >= 3 && value <= 3)) -> Int
  return n

fn down(n: Int(value >= -3 && value <= -3)) -> Int
  var left = n
  while left != 0
    left = left - 1
  return left

FLAGS
  var sum = 0
IFS
  return sum
";
    // Każde if to dwie drogi przez kod, więc 12 pól daje ich 4096.
    let each = |f: &dyn Fn(usize) -> String, sep: &str| (1..13).map(f).collect::<Vec<_>>().join(sep);
    let flags = format!("fn count({}) -> Int", each(&|i| format!("f{}: Bool", i), ", "));
    let args = each(&|i| format!("f{}", i), ", ");
    let ifs = each(&|i| format!("  if f{}\n    sum = sum + 1", i), "\n");
    let [src, body] = [src, body].map(|s| s.replace("FLAGS", &flags).replace("ARGS", &args).replace("IFS", &ifs));
    let dir = files("proof-komunikaty", &[("sowa.toml", TOML), ("src/app.sowa", &src), ("impl/app.impl.sowa", &body)]);
    let out = sowa(&dir, &["check"], b"");
    let hint = "    popraw kod, zawęź typ parametru albo zamień proof na property\n";
    let loops = "o wyniku down wiadomo tylko to, co mówi jego typ, bo funkcja ma pętlę";
    let want = format!(
        "błąd: src/app.sowa:3: proof nie zachodzi
    n = 3
    three(n) == 4
        lewa strona:  3
        prawa strona: 4
błąd: src/app.sowa:4: proof nie zachodzi
    n = 3
    błąd programu: dzielenie przez zero
błąd: src/app.sowa:5: nie umiem udowodnić, że zawsze three(n) == down(-n); {loops}
{hint}błąd: src/app.sowa:9: nie umiem udowodnić, że zawsze down(n) == 0; {loops}
{hint}błąd: src/app.sowa:13: nie umiem udowodnić, że zawsze count({args}) <= 12; za dużo przypadków do sprawdzenia
{hint}app: 5 błędów
"
    );
    assert_eq!((out.code, out.stderr.as_str()), (Some(1), want.as_str()));
    std::fs::remove_dir_all(dir).unwrap();
}

// Uprawnienie za każdym razem może dać co innego, a w impl/ i tests/ dowód działa tak samo jak w src/.
#[test]
fn uprawnienia_impl_i_tests() {
    let toml = "[project]\nname = \"app\"\n\n[resources]\nclock = { type = \"Clock\" }\nterminal = { type = \"Terminal\" }\n
[resources.test]\nclock = { type = \"Clock\", now = \"2026-09-27T10:00:00\" }\n";
    let main = "fn main(clock: Clock, terminal: Terminal)\n";
    let year = "\nfn year(clock: Clock, n: Int) -> Int\n";
    let src = format!("{main}{year}  desc Rok.\n  proof year(clock, n) == year(clock, n)\n  proof n + n == 2 * n\n\n{ADD}  desc Suma.\n");
    let body = format!(
        "{main}  terminal.write(to_string(year(clock, 1)))\n{year}  return clock.today().year + n\n
{ADD}  return a + b\n\nfn twice(n: Int) -> Int\n  proof twice(n) == n + n\n  proof twice(n) != 7\n  return add(n, n)\n"
    );
    let tests = format!("{ADD}  proof add(a, b) == add(b, a)\n  proof add(a, b) > a\n");
    let dir = files("proof-miejsca", &[("sowa.toml", toml), ("src/main.sowa", &src), ("impl/main.impl.sowa", &body), ("tests/main.test.sowa", &tests)]);
    let out = sowa(&dir, &["check"], b"");
    let errors: Vec<&str> = out.stderr.lines().filter_map(|l| l.strip_prefix("błąd: ")).collect();
    let year = "src/main.sowa:5: nie umiem udowodnić, że zawsze year(clock, n) == year(clock, n); \
                o wyniku year wiadomo tylko to, co mówi jego typ, bo funkcja używa uprawnień";
    assert_eq!(errors, [year, "tests/main.test.sowa:3: proof nie zachodzi"], "{}", out.stderr);
    // Zły typ to w tests/ ten sam błąd co w kodzie.
    std::fs::write(dir.join("tests/main.test.sowa"), format!("{ADD}  proof len(a) == 1\n")).unwrap();
    let out = sowa(&dir, &["check"], b"");
    assert!(out.stderr.contains("błąd: tests/main.test.sowa:2: len bierze String albo List albo Map albo Bytes, a dostaje Int\n"), "{}", out.stderr);
    std::fs::remove_dir_all(dir).unwrap();
}

fn git(dir: &Path, args: &[&str]) {
    let who = ["-c", "user.name=test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false"];
    let out = Command::new("git").arg("-C").arg(dir).args(who).args(args).output().unwrap();
    assert!(out.status.success(), "git {:?}: {}", args, String::from_utf8_lossy(&out.stderr));
}

// Zamiana proof na property to osłabienie, a w drugą stronę zwykła zmiana.
#[test]
fn zmiany_w_review_i_po_zatwierdzeniu() {
    let (proof, property) = ("  proof add(a, b) == add(b, a)\n", "  property add(a, b) == add(b, a)\n");
    let zero = |line: &str| line.replace("add(a, b) == add(b, a)", "add(a, 0) == a");
    let spec = |lines: &str| format!("{ADD}  desc Suma.\n{lines}");
    let test = |lines: &str| format!("{ADD}  example add(1, 2) == 3\n{}", zero(lines));
    let project = |name: &str, line: &str| {
        let body = format!("{ADD}  return a + b\n");
        let dir = files(name, &[("sowa.toml", TOML), ("src/app.sowa", &spec(line)), ("impl/app.impl.sowa", &body), ("tests/app.test.sowa", &test(line))]);
        git(&dir, &["init", "-q"]);
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "-q", "-m", "a"]);
        dir
    };
    let put = |dir: &Path, path: &str, text: String| std::fs::write(dir.join(path), text).unwrap();
    let review = |dir: &Path| sowa(dir, &["review", "--base", "HEAD"], b"").text();
    let ci = |dir: &Path| {
        let out = sowa(dir, &["check", "--ci", "--approved-at", "HEAD"], b"");
        (out.code, out.text() + &out.stderr)
    };

    let dir = project("proof-oslabienie", proof);
    put(&dir, "src/app.sowa", spec(property));
    let text = review(&dir);
    assert!(text.contains("[1] osłabienie") && text.contains("proof  →  property: add(a, b) == add(b, a)"), "{}", text);
    put(&dir, "src/app.sowa", spec(""));
    let text = review(&dir);
    assert!(text.contains("[1] usunięty test") && text.contains("proof add(a, b) == add(b, a)"), "{}", text);
    put(&dir, "src/app.sowa", spec(proof));
    for lines in [property, ""] {
        put(&dir, "tests/app.test.sowa", test(lines));
        let (code, text) = ci(&dir);
        assert!(code == Some(1) && text.contains("usunięty albo zmieniony proof add(a, 0) == a"), "{}", text);
    }
    std::fs::remove_dir_all(dir).unwrap();

    let dir = project("proof-wzmocnienie", property);
    put(&dir, "src/app.sowa", spec(proof));
    let text = review(&dir);
    assert!(text.contains("[1] zwykłe") && text.contains("property  →  proof: add(a, b) == add(b, a)"), "{}", text);
    put(&dir, "src/app.sowa", spec(property));
    put(&dir, "tests/app.test.sowa", test(proof));
    let (code, text) = ci(&dir);
    assert_eq!(code, Some(0), "{}", text);
    std::fs::remove_dir_all(dir).unwrap();
}
