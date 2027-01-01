// W `db.transaction` nie wolno czekać na sieć, także w funkcji, którą transakcja woła. Te same komunikaty z obu
// kompilatorów porównuje kompilator_w_sowie.rs na tym samym projekcie.
mod wspolne;
use std::fs;
use wspolne::*;

#[path = "wspolne/transakcje.rs"]
mod projekt;
use projekt::*;

fn errors(name: &str, list: &[(&str, &str)]) -> Vec<String> {
    let dir = files(name, list);
    let out = sowa(&dir, &["check"], b"");
    fs::remove_dir_all(dir).unwrap();
    out.stderr.lines().filter_map(|l| l.strip_prefix("błąd: ")).map(String::from).collect()
}

// Każda linia z `// błąd` ma jeden błąd, a reszta programu żadnego.
#[test]
fn czekanie_w_transakcji() {
    let mut got = errors("transakcje", WAITS);
    let mut want = vec![];
    for (path, text) in WAITS {
        for (i, line) in text.lines().enumerate() {
            if let Some((_, m)) = line.split_once("// błąd: ") {
                want.push((format!("{}:{}: ", path, i + 1), m));
            }
        }
    }
    let place = |e: &String| e.splitn(3, ':').take(2).collect::<Vec<_>>().join(":");
    got.sort_by_key(place);
    want.sort_by_key(|(at, _)| place(at));
    assert_eq!(got.len(), want.len(), "{got:#?}");
    for ((at, m), e) in want.iter().zip(&got) {
        assert!(e.starts_with(at.as_str()) && e.contains(m), "ma być {at}{m}, a jest {e}");
    }
}
