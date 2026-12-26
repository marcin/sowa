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
                "impl/main.sowa",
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
