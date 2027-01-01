// Proces z testami mutanta pilnuje swojej pamięci i nie zostaje sam, gdy zniknie proces, który go uruchomił.
mod wspolne;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use wspolne::{files, run, sowa};

// Zmiana `n - 1` na `n + 1` daje pętlę bez końca, która dokłada do listy.
const SPEC: &str = "fn down(from: Int) -> List<Int>\n  example\n    down(3) == [3, 2, 1]\n\nfn main(terminal: Terminal)\n";
const MAIN: &str = "\nfn main(terminal: Terminal)\n  terminal.write(\"\")\n";

fn project(name: &str, step: &str) -> PathBuf {
    let body = format!(
        "fn down(from: Int) -> List<Int>\n  var xs = []\n  var n = from\n  while n > 0\n    {}\n  return xs\n{}",
        step.replace("; ", "\n    "),
        MAIN
    );
    let toml = "[project]\nname = \"mutanty\"\n";
    files(
        name,
        &[
            ("sowa.toml", toml),
            ("src/a.sowa", SPEC),
            ("impl/a.impl.sowa", &body),
            ("docs/README.md", "# M\n"),
        ],
    )
}

// Testy bez końca z limitem pamięci. Gdyby limit nie zadziałał, po 20 s kończy je alarm.
fn endless(dir: &Path, guard: String) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_sowa"));
    c.arg("test").arg(dir).env("SOWA_TEST_GUARD", guard).stdin(Stdio::null());
    unsafe extern "C" {
        fn alarm(seconds: u32) -> u32;
    }
    // SAFETY: alarm wolno wołać między fork i exec.
    unsafe {
        c.pre_exec(|| {
            alarm(20);
            Ok(())
        })
    };
    c
}

#[test]
fn mutant_bez_konca_jest_wykryty() {
    let dir = project("mutant-rosnie", "xs = xs + [n]; n = n - 1");
    let o = sowa(&dir, &["test", "--mutate"], b"");
    assert_eq!(o.code, Some(0), "{}{}", o.text(), o.stderr);
    assert!(o.text().contains("mutacje wykryte przez testy: 4 z 4"), "{}", o.text());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn limit_pamieci() {
    let dir = project("mutant-pamiec", "xs = xs + [n]; n = n + 1");
    let o = run(endless(&dir, format!("{} 100", std::process::id())), b"");
    assert_eq!(o.code, Some(137), "{}{}", o.text(), o.stderr);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn bez_rodzica_konczy() {
    let dir = project("mutant-sam", "xs = [n]; n = n + 0");
    // Powłoka uruchamia testy w tle i znika po pół sekundy, gdy testy jeszcze działają.
    let pid = dir.join("pid");
    let script = "SOWA_TEST_GUARD=\"$$ 1000\" \"$0\" test \"$1\" >/dev/null 2>&1 & echo $! > \"$2\"; sleep 0.5; kill -0 $!";
    let o = Command::new("sh")
        .args(["-c", script, env!("CARGO_BIN_EXE_sowa")])
        .arg(&dir)
        .arg(&pid)
        .status()
        .unwrap();
    assert!(o.success(), "testy skończyły się za wcześnie");
    let pid = std::fs::read_to_string(pid).unwrap();
    let alive = || Command::new("kill").args(["-0", pid.trim()]).stderr(Stdio::null()).status().unwrap().success();
    let end = Instant::now() + Duration::from_secs(10);
    while alive() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    let left = alive();
    if left {
        let _ = Command::new("kill").args(["-9", pid.trim()]).status();
    }
    assert!(!left, "testy działają dalej bez procesu, który je uruchomił");
    std::fs::remove_dir_all(dir).unwrap();
}
