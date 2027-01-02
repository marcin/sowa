// Krótkie nazwy typów: `type Form = ui.Form` w src/ daje typowi z biblioteki albo z katalogu drugą nazwę, a w publicznym
// pliku biblioteki nazwę, pod którą widzi go aplikacja.
mod wspolne;
use std::path::PathBuf;
use wspolne::*;
#[path = "wspolne/short_names.rs"]
mod short_names;
use short_names::{right, wrong};

fn repo(name: &str, all: &short_names::Files) -> PathBuf {
    let all: Vec<(&str, &str)> = all.iter().map(|(p, text)| (&p[..], &text[..])).collect();
    files(&format!("short-{}", name), &all)
}

#[test]
fn works_everywhere() {
    for (name, all, want) in right() {
        let dir = repo(name, &all);
        for args in [&["check"][..], &["test"], &["test", "--release"]] {
            let out = sowa(&dir, args, b"");
            assert_eq!(out.code, Some(0), "{} {:?}: {}{}", name, args, out.text(), out.stderr);
        }
        let fast = sowa(&dir, &["run"], b"");
        assert_eq!(fast.text(), want, "{}: {}", name, fast.stderr);
        same("sowa run", &fast, &sowa(&dir, &["run", "--release"], b""));
    }
}

#[test]
fn errors() {
    for (name, all, want) in wrong() {
        let out = sowa(&repo(name, &all), &["check"], b"");
        assert_eq!(out.code, Some(1), "{}: {}", name, out.stderr);
        assert!(out.stderr.contains(want), "{}: nie ma {}\n{}", name, want, out.stderr);
    }
}
