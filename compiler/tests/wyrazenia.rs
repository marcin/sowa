// matches(tekst, wyrażenie): te same odpowiedzi w `sowa run`, przez rustc i natywnie, a czas rośnie
// liniowo z tekstem, bo tekst przychodzi często od obcego klienta.
mod wspolne;
use std::time::{Duration, Instant};
use wspolne::{Out, build, files, run, sowa};

// Odpowiedzi jak w RegExp z JavaScriptu.
const CASES: &[(&str, &str, bool)] = &[
    ("^[A-Z]{2}-[0-9]+$", "AB-12", true),
    ("^[A-Z]{2}-[0-9]+$", "AB-12 ", false),
    ("ab", "xxabxx", true),
    ("ab", "xaxb", false),
    ("", "", true),
    ("", "x", true),
    ("^$", "", true),
    ("^$", "x", false),
    ("x|^$", "", true),
    ("^a|b$", "ax", true),
    ("^a|b$", "xb", true),
    ("^a|b$", "xax", false),
    ("^a|$", "xx", true),
    ("a^b", "ab", false),
    ("a$b", "ab", false),
    ("(^|,)b(,|$)", "a,b", true),
    ("(^|,)b(,|$)", "a,bc", false),
    ("^(ab?){2,3}$", "aab", true),
    ("^(ab?){2,3}$", "aaaa", false),
    ("^(ab?){2,}$", "ababaaab", true),
    ("^(a|){3}$", "aa", true),
    ("^(a*)*$", "aaab", false),
    ("^(a*)+b$", "aaab", true),
    ("^(a|b){0}$", "a", false),
    ("^a{2}$", "aaa", false),
    ("^a+?b$", "aab", true),
    ("^a{x$", "a{x", true),
    ("^[^a-c]$", "b", false),
    ("^[^a-c]$", "ż", true),
    ("^[a-ż]+$", "zażółć", true),
    ("^.$", "😀", true),
    ("^.$", "\\n", false),
    ("^\\\\w+\\\\s\\\\d\\\\D\\\\W\\\\S$", "ab_ 1x-z", true),
    ("^\\\\w$", "ż", false),
    ("^(?:a\\\\.b)$", "a.b", true),
    ("^(?:a\\\\.b)$", "axb", false),
];

fn program(name: &str, body: &str) -> std::path::PathBuf {
    let toml = format!("[project]\nname = \"{name}\"\n");
    let code = format!("fn check(text: String, pattern: String) -> Bool\n  return matches(text, pattern)\n\nfn main(terminal: Terminal)\n{body}");
    files(name, &[("sowa.toml", &toml), ("src/main.sowa", "fn main(terminal: Terminal)\n"), ("impl/main.impl.sowa", &code)])
}

// Wynik w `sowa run` i w każdym zbudowanym programie.
fn everywhere(dir: &std::path::Path) -> Vec<Out> {
    let mut outs = vec![sowa(dir, &["run"], b"")];
    for app in build(dir) {
        outs.push(run(std::process::Command::new(app), b""));
    }
    outs
}

#[test]
fn answers() {
    let mut body = String::new();
    for (i, (re, text, _)) in CASES.iter().enumerate() {
        body += &format!("  a{i} = matches(\"{text}\", \"{re}\")\n  b{i} = check(\"{text}\", \"{re}\")\n  terminal.write(to_string(a{i}) + \" \" + to_string(b{i}) + \"\\n\")\n");
    }
    let want: String = CASES.iter().map(|(_, _, ok)| format!("{ok} {ok}\n")).collect();
    for out in everywhere(&program("wyrazenia", &body)) {
        for ((re, text, _), (got, want)) in CASES.iter().zip(out.text().lines().zip(want.lines())) {
            assert_eq!(got, want, "{re} na {text}");
        }
        assert_eq!(out.text(), want, "{}", out.stderr);
    }
}

// Silnik z nawrotami liczył pierwsze dwa wyrażenia latami, a na trzecim kończył mu się stos.
#[test]
fn long_text() {
    let body = r#"  hard = pad_left("!", 5000, "a")
  a = matches(hard, "^(a+)+$")
  b = check(hard, "^([a-z0-9]+[.-]?)+@[a-z]+$")
  long = pad_left("", 1000000, "a")
  c = matches(long, "^(a|b)*$")
  d = check(long, "^([^%]|%[0-9])*$")
  terminal.write(to_string(a) + " " + to_string(b) + " " + to_string(c) + " " + to_string(d) + "\n")
"#;
    let dir = program("wyrazenia-dlugie", body);
    let start = Instant::now();
    for out in everywhere(&dir) {
        assert_eq!((out.text().as_str(), out.code), ("false false true true\n", Some(0)), "{}", out.stderr);
    }
    assert!(start.elapsed() < Duration::from_secs(60), "{:?}", start.elapsed());
}

#[test]
fn too_long_pattern() {
    let deep = format!("{}a{}", "(".repeat(300), ")".repeat(300));
    for (name, re, error) in [
        ("powtorzenia", "(((a{100}){100}){100}){100}", "po rozpisaniu powtórzeń ma ponad 10000 znaków"),
        ("nawiasy", deep.as_str(), "ma ponad 200 nawiasów jeden w drugim"),
    ] {
        let body = format!("  a = matches(\"a\", \"{re}\")\n  terminal.write(to_string(a) + \"\\n\")\n");
        for out in everywhere(&program(&format!("wyrazenia-{name}"), &body)) {
            assert!(out.stderr.contains(error) && out.code == Some(1), "{name}: {} {}", out.text(), out.stderr);
        }
    }
}

// Program pamięta wyrażenia, a te od obcego klienta mogą być co chwilę inne. Zbiór w nawiasach kopiował się przy
// każdym powtórzeniu i nie liczył do limitu, więc te 60 wyrażeń zajmowało 2 GB.
#[test]
fn many_patterns_use_little_memory() {
    let dir = program(
        "wyrazenia-pamiec",
        r#"  set = "[" + pad_left("", 7000, "a") + "]{900}"
  var found = 0
  var i = 0
  while i < 60
    if check(pad_left(to_string(i), 901, "a"), set + to_string(i))
      found = found + 1
    i = i + 1
  terminal.write(to_string(found) + "\n")
"#,
    );
    let toml = "[project]\nname = \"wyrazenia-pamiec\"\n\n[program]\nmax_memory_mb = 300\nmax_seconds = 60\n";
    std::fs::write(dir.join("sowa.toml"), toml).unwrap();
    for out in everywhere(&dir) {
        assert_eq!((out.text().as_str(), out.code), ("10\n", Some(0)), "{}", out.stderr);
    }
}
