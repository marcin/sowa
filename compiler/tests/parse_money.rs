// Liczba za duża na Money to NotANumber, jak w parse_int i parse_float, a nie błąd programu.
mod wspolne;
use wspolne::*;

const TOML: &str = "[project]\nname = \"kwota\"\n";
const SRC: &str = "fn read(text: String) -> String\n  desc Kwota z tekstu albo słowo brak.\n\nfn main(terminal: Terminal)\n  desc Każdy wiersz jako kwota.\n";
const IMPL: &str = "fn read(text: String) -> String\n  match parse_money(text)\n    NotANumber => return \"brak\"\n    m => return to_string(m)\n\nfn main(terminal: Terminal)\n  for line in terminal.lines()\n    terminal.write(read(line) + \"\\n\")\n";

const CASES: [(&str, &str); 14] = [
    ("4177812114578843656", "brak"),
    ("-4177812114578843656", "brak"),
    ("4177812114578843656,50", "brak"),
    ("1701411834604692317", "brak"),
    ("-1701411834604692317", "brak"),
    ("99999999999999999999999999999999999999999999999999", "brak"),
    ("1701411834604692316", "1701411834604692316.00"),
    ("-1701411834604692316.99", "-1701411834604692316.99"),
    ("0000000000000000000000000000000000000000000000012.50", "12.50"),
    (" 12,5 ", "12.50"),
    ("0", "0.00"),
    ("abc", "brak"),
    ("1.2.3", "brak"),
    ("", "brak"),
];

#[test]
fn za_duza_kwota_to_not_a_number() {
    let dir = files("parse-money", &[("sowa.toml", TOML), ("src/main.sowa", SRC), ("impl/main.impl.sowa", IMPL)]);
    let input: String = CASES.iter().map(|(t, _)| format!("{}\n", t)).collect();
    let fast = sowa(&dir, &["run"], input.as_bytes());
    assert_eq!((fast.code, fast.stderr.as_str()), (Some(0), ""));
    let text = fast.text();
    let got: Vec<&str> = text.lines().collect();
    assert_eq!(got.len(), CASES.len(), "{}", text);
    for ((t, want), got) in CASES.iter().zip(got) {
        assert_eq!(got, *want, "parse_money({:?})", t);
    }
    same("sowa run", &fast, &sowa(&dir, &["run", "--release"], input.as_bytes()));
    std::fs::remove_dir_all(dir).unwrap();
}
