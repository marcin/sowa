// Limity czasu i pamięci programu: [program] w sowa.toml i zmienne SOWA_MAX_*.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

const SPEC: &str = "fn main(terminal: Terminal)\n";
const LOOP: &str = "fn main(terminal: Terminal)\n  terminal.write(\"start\\n\")\n  var n = 0\n  while n >= 0\n    n = (n + 1) % 1000\n";
const HOG: &str =
    "fn main(terminal: Terminal)\n  terminal.write(\"start\\n\")\n  var xs = [0]\n  var n = 0\n  while n >= 0\n    xs = xs + [n]\n    n = (n + 1) % 1000000\n";
const HELLO: &str = "fn main(terminal: Terminal)\n  terminal.write(\"wynik 7\\n\")\n";

const NATIVE: bool = cfg!(all(target_os = "macos", target_arch = "aarch64"));

fn project(name: &str, program: &str, code: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sowa-limity-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::create_dir_all(dir.join("impl")).unwrap();
    toml(&dir, program);
    std::fs::write(dir.join("src/main.sowa"), SPEC).unwrap();
    std::fs::write(dir.join("impl/main.impl.sowa"), code).unwrap();
    dir
}

fn toml(dir: &Path, program: &str) {
    let text = format!(
        "[project]\nname = \"l\"\n\n[resources]\nterminal = {{ type = \"Terminal\" }}\n\n[resources.test]\nterminal = {{ type = \"Terminal\" }}\n\n{program}"
    );
    std::fs::write(dir.join("sowa.toml"), text).unwrap();
}

fn command(program: &Path, args: &[&str], dir: &Path, env: &[(&str, &str)]) -> Command {
    let mut c = Command::new(program);
    c.args(args).current_dir(dir).stdin(Stdio::null());
    for name in ["SOWA_MAX_SECONDS", "SOWA_MAX_MEMORY_MB", "SOWA_MAX_REQUEST_SECONDS"] {
        c.env_remove(name);
    }
    c.envs(env.iter().copied());
    c
}

fn sowa(args: &[&str], dir: &Path, env: &[(&str, &str)]) -> Output {
    command(Path::new(env!("CARGO_BIN_EXE_sowa")), args, dir, env).output().unwrap()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

// Buduje na oba sposoby, jakie są na tej maszynie, i oddaje gotowe programy.
fn programs(dir: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    let mut ways = vec![(vec!["build", "."], ".sowa/app_rs")];
    if NATIVE {
        ways.push((vec!["build", "--native", "."], ".sowa/app"));
    }
    for (args, file) in ways {
        let o = sowa(&args, dir, &[]);
        assert!(o.status.success(), "{}", err(&o));
        out.push(dir.join(file));
    }
    out
}

fn stopped(o: &Output, code: i32, message: &str) {
    assert_eq!((o.status.code(), err(o).as_str()), (Some(code), format!("[sowa] {message}\n").as_str()));
    // Wypisane przed zatrzymaniem nie ginie, także gdy stało jeszcze w buforze.
    assert_eq!(String::from_utf8_lossy(&o.stdout), "start\n");
}

#[test]
fn czas() {
    let dir = project("czas", "[program]\nmax_seconds = 1\n", LOOP);
    for app in programs(&dir) {
        let run = || {
            stopped(
                &command(&app, &[], &dir, &[]).output().unwrap(),
                124,
                "program działał dłużej niż 1 s (max_seconds w sowa.toml)",
            )
        };
        // Przy pierwszym uruchomieniu nowego pliku macOS najpierw go sprawdza, czasem przez kilka sekund.
        run();
        let start = Instant::now();
        run();
        assert!(
            start.elapsed() >= Duration::from_secs(1) && start.elapsed() < Duration::from_secs(3),
            "{:?}",
            start.elapsed()
        );
    }
    let mut ways = vec![vec!["run", "."]];
    if NATIVE {
        ways.push(vec!["run", "--native", "."]);
    }
    for args in ways {
        stopped(&sowa(&args, &dir, &[]), 124, "program działał dłużej niż 1 s (max_seconds w sowa.toml)");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

// Uruchamia i oddaje, ile pamięci najwięcej zajmował proces.
fn with_peak(mut c: Command) -> (Output, u64) {
    unsafe extern "C" {
        fn wait4(pid: i32, status: *mut i32, options: i32, usage: *mut [i64; 18]) -> i32;
    }
    use std::io::Read;
    use std::os::unix::process::ExitStatusExt;
    let mut child = c.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let (mut stdout, mut stderr) = (vec![], vec![]);
    child.stdout.take().unwrap().read_to_end(&mut stdout).unwrap();
    child.stderr.take().unwrap().read_to_end(&mut stderr).unwrap();
    let (mut status, mut usage) = (0, [0; 18]);
    assert!(unsafe { wait4(child.id() as i32, &mut status, 0, &mut usage) } > 0);
    let unit = if cfg!(target_os = "macos") { 1 } else { 1024 };
    (
        Output {
            status: std::process::ExitStatus::from_raw(status),
            stdout,
            stderr,
        },
        usage[4] as u64 * unit,
    )
}

#[test]
fn pamiec() {
    // Limit czasu na wypadek, gdyby limit pamięci nie zadziałał: test nie zje wtedy całego komputera.
    let dir = project("pamiec", "[program]\nmax_memory_mb = 200\nmax_seconds = 20\n", HOG);
    for app in programs(&dir) {
        let (o, peak) = with_peak(command(&app, &[], &dir, &[]));
        stopped(&o, 137, "program zajął więcej niż 200 MB pamięci (max_memory_mb w sowa.toml)");
        assert!(peak < 320 << 20, "{} MB", peak >> 20);
        let (o, peak) = with_peak(command(&app, &[], &dir, &[("SOWA_MAX_MEMORY_MB", "60")]));
        stopped(&o, 137, "program zajął więcej niż 60 MB pamięci (SOWA_MAX_MEMORY_MB)");
        assert!(peak < 130 << 20, "{} MB", peak >> 20);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn zwykly_program_i_zmienne() {
    let dir = project("zwykly", "[program]\nmax_seconds = 30\nmax_memory_mb = 256\n", HELLO);
    for app in programs(&dir) {
        let run = |env: &[(&str, &str)]| command(&app, &[], &dir, env).output().unwrap();
        // Zmienna większa niż w sowa.toml niczego nie zmienia.
        for env in [
            &[][..],
            &[("SOWA_MAX_SECONDS", "999"), ("SOWA_MAX_MEMORY_MB", "999999"), ("SOWA_MAX_REQUEST_SECONDS", "5")],
        ] {
            let o = run(env);
            assert_eq!(
                (o.status.code(), String::from_utf8_lossy(&o.stdout).as_ref(), err(&o).as_str()),
                (Some(0), "wynik 7\n", "")
            );
        }
        for (name, value) in [
            ("SOWA_MAX_SECONDS", "abc"),
            ("SOWA_MAX_MEMORY_MB", "0"),
            ("SOWA_MAX_REQUEST_SECONDS", ""),
            ("SOWA_MAX_SECONDS", "1.5"),
        ] {
            let o = run(&[(name, value)]);
            let want = format!("[sowa] {name}: oczekiwano liczby całkowitej od 1 do 1000000000, a jest \"{value}\"; program się nie uruchomił\n");
            assert_eq!((o.status.code(), err(&o), o.stdout.len()), (Some(1), want, 0));
        }
    }
    // Zmienna działa też na program bez [program], a czas liczy się od startu.
    toml(&dir, "");
    std::fs::write(dir.join("impl/main.impl.sowa"), LOOP).unwrap();
    for app in programs(&dir) {
        stopped(
            &command(&app, &[], &dir, &[("SOWA_MAX_SECONDS", "1")]).output().unwrap(),
            124,
            "program działał dłużej niż 1 s (SOWA_MAX_SECONDS)",
        );
    }
    // A limit z sowa.toml nie daje się podnieść.
    toml(&dir, "[program]\nmax_seconds = 1\n");
    stopped(
        &sowa(&["run", "."], &dir, &[("SOWA_MAX_SECONDS", "60")]),
        124,
        "program działał dłużej niż 1 s (max_seconds w sowa.toml)",
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn bledy_w_sowa_toml() {
    let dir = project(
        "bledy",
        "[program]\nmax_second = 1\nmax_seconds = 0\nmax_memory_mb = \"256\"\nmax_request_seconds = 2\n",
        HELLO,
    );
    let o = sowa(&["check", "."], &dir, &[]);
    assert!(!o.status.success());
    let said = format!("{}{}", String::from_utf8_lossy(&o.stdout), err(&o));
    for want in [
        "[program] max_second: nieznany klucz (max_seconds, max_memory_mb, max_request_seconds)",
        "[program] max_seconds: oczekiwano: liczba całkowita od 1 do 1000000000",
        "[program] max_memory_mb: oczekiwano: liczba całkowita od 1 do 1000000000",
        "[program] max_request_seconds: wymaga zasobu Server w [resources]",
    ] {
        assert!(said.contains(want), "{said}");
    }
    // sowa check i sowa test nie stosują limitów do siebie.
    toml(&dir, "[program]\nmax_seconds = 1\nmax_memory_mb = 1\n");
    for command in ["check", "test"] {
        let o = sowa(&[command, "."], &dir, &[("SOWA_MAX_MEMORY_MB", "1"), ("SOWA_MAX_SECONDS", "x")]);
        assert!(o.status.success(), "{}", err(&o));
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn review_pokazuje_podniesienie_i_usuniecie() {
    let dir = project("review", "[program]\nmax_seconds = 10\nmax_memory_mb = 256\n", HELLO);
    let git = |args: &[&str]| {
        let o = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(&dir)
            .output()
            .unwrap();
        assert!(o.status.success(), "{}", err(&o));
    };
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "a"]);
    let review = |program: &str| {
        toml(&dir, program);
        let o = sowa(&["review", "--base", "HEAD", "."], &dir, &[]);
        format!("{}{}", String::from_utf8_lossy(&o.stdout), err(&o))
    };
    let looser = review("[program]\nmax_seconds = 60\n");
    assert!(looser.contains("OSŁABIENIE") || looser.to_lowercase().contains("osłabi"), "{looser}");
    assert!(looser.contains("[program] max_seconds: 10") && looser.contains("60"), "{looser}");
    assert!(looser.contains("usunięty limit [program] max_memory_mb (było 256)"), "{looser}");
    let tighter = review("[program]\nmax_seconds = 5\nmax_memory_mb = 256\n");
    assert!(
        tighter.contains("[program] max_seconds: 10") && !tighter.to_lowercase().contains("osłabi"),
        "{tighter}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
