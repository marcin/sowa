// `only = [...]` przy zasobie: metodę wolno wywołać tylko w podanych modułach, a przekazać zasób dalej może
// każdy. Te same komunikaty z obu kompilatorów porównuje kompilator_w_sowie.rs na tym samym projekcie.
mod wspolne;
use std::fs;
use wspolne::*;

#[path = "wspolne/only.rs"]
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
fn metoda_tylko_w_podanych_modulach() {
    let got = errors("only-moduly", ONLY);
    let mut want = vec![];
    for (path, text) in ONLY {
        for (i, line) in text.lines().enumerate() {
            if let Some((_, m)) = line.split_once("// błąd: ") {
                want.push((format!("{}:{}: ", path, i + 1), m));
            }
        }
    }
    want.sort_by(|a, b| a.0.split(':').next().cmp(&b.0.split(':').next()));
    assert_eq!(got.len(), want.len(), "{got:#?}");
    for ((at, m), e) in want.iter().zip(&got) {
        assert!(e.starts_with(at.as_str()) && e.contains(m), "ma być {at}{m}, a jest {e}");
    }
}

// Bez `only` ten sam program przechodzi, a z listą wszystkich modułów też.
#[test]
fn bez_only_i_z_pelna_lista() {
    for only in ["", ", only = [\"main\", \"ksef\", \"orders\", \"tax/rate\"]"] {
        let toml = toml(&format!("type = \"Http\", url = \"https://ksef.example\"{only}"), "type = \"Http\", url = \"https://gus.example\"", "type = \"Db\", url = \"memory\"");
        let mut list = vec![("sowa.toml", toml.as_str())];
        list.extend(ONLY.iter().filter(|(p, _)| *p != "sowa.toml").copied());
        assert_eq!(errors("only-wszystko", &list), Vec::<String>::new(), "{only}");
    }
}

#[test]
fn lista_w_sowa_toml() {
    let bad = "[resources] ksef: only musi być listą modułów, np. [\"main\"]";
    let cases = [
        ("only = []", bad),
        ("only = \"ksef\"", bad),
        ("only = [1]", bad),
        ("only = [\"ksfe\"]", "[resources] ksef: only: nie ma modułu ksfe; moduł to ścieżka w src/ bez rozszerzenia"),
        ("onyl = [\"ksef\"]", "[resources] ksef: onyl nie jest polem Http (są url, token_env, fake i only)"),
    ];
    for (field, want) in cases {
        let toml = toml(&format!("type = \"Http\", url = \"https://ksef.example\", {field}"), "type = \"Http\", url = \"https://gus.example\"", "type = \"Db\", url = \"memory\"");
        let mut list = vec![("sowa.toml", toml.as_str())];
        list.extend(ONLY.iter().filter(|(p, _)| *p != "sowa.toml").copied());
        let got = errors("only-lista", &list);
        assert!(got.iter().any(|e| e == &format!("sowa.toml:5: {want}")), "{field}: {got:#?}");
    }
    let test = format!("{}\n[resources.test]\ngus = {{ type = \"Http\", url = \"\", only = [\"main\"] }}\n", ONLY[0].1);
    let mut list = vec![("sowa.toml", test.as_str())];
    list.extend(ONLY.iter().filter(|(p, _)| *p != "sowa.toml").copied());
    let got = errors("only-test", &list);
    assert!(got.iter().any(|e| e.ends_with("[resources.test] gus: only działa tylko w [resources]")), "{got:#?}");
}
