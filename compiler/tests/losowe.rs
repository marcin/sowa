// Przypadki znalezione losowymi programami: VM i rustc muszą dać to samo wyjście, ten sam błąd
// programu, ten sam losowy przypadek property i ten sam kod wyjścia.
mod wspolne;
use std::process::Command;
use wspolne::*;

#[test]
fn testy_daja_to_samo_co_przez_rustc() {
    let dir = project("losowe", "testy");
    let fast = sowa(&dir, &["test"], b"");
    let text = fast.text();
    assert_eq!(fast.code, Some(1), "{}", fast.stderr);
    for line in text.lines().filter(|l| l.starts_with("BŁĄD")) {
        let celowo = ["(churn)", "(stored)", "(bad)", "% 11 != 3"];
        assert!(celowo.iter().any(|x| line.ends_with(x)), "{}", text);
    }
    same("sowa test", &fast, &sowa(&dir, &["test", "--release"], b""));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn program_daje_to_samo_co_przez_rustc() {
    let dir = project("losowe", "program");
    let build = sowa(&dir, &["build"], b"");
    assert_eq!(build.code, Some(0), "{}", build.stderr);
    for (n, code, err) in [
        ("-1", 0, ""),
        ("0", 1, "Deep.p: 1.5 nie jest Prob"),
        ("1", 1, "dzielenie przez zero"),
        ("2", 1, "at: indeks 7 poza listą o długości 2"),
        ("3", 1, "digest: parametr s: Map(\"a\": 1, \"b\": 2, \"c\": 3) nie jest Small"),
        ("4", 1, "bytes: 256 nie jest liczbą od 0 do 255"),
        ("7", 1, "sqrt z liczby ujemnej: -7"),
    ] {
        let fast = sowa_args(&dir, &["run"], &[n], b"");
        assert_eq!(fast.code, Some(code), "argument {}: {}{}", n, fast.text(), fast.stderr);
        assert!(fast.stderr.contains(err), "argument {}: {}", n, fast.stderr);
        // Przed błędem program wypisuje dziewięć wierszy z churn i jeden ze stored.
        assert_eq!(fast.text().lines().count(), if code == 0 { 11 } else { 10 }, "argument {}", n);
        let mut c = Command::new(dir.join(".sowa/app_rs"));
        c.arg(n);
        same(&format!("argument {}", n), &fast, &run(c, b""));
    }
    std::fs::remove_dir_all(dir).unwrap();
}
