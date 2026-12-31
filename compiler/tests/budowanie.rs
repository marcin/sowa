// Cache `sowa build` w .sowa/: gotowy program zawsze odpowiada źródłom, także po przerwanej
// kompilacji, przy dwóch budowaniach naraz i po zmianie rustc albo flag.
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sowa-bud-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::create_dir_all(dir.join("impl")).unwrap();
    std::fs::write(
        dir.join("sowa.toml"),
        "[project]\nname = \"b\"\nsrc = \"src\"\nimpl = \"impl\"\ndocs = \"docs\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n\n[resources.test]\nterminal = { type = \"Terminal\" }\n",
    )
    .unwrap();
    std::fs::write(dir.join("src/main.sowa"), "fn main(terminal: Terminal)\n\nfn label(n: Int) -> String\n").unwrap();
    set(&dir, 1);
    dir
}

// Program wypisuje „wynik <n>”.
fn set(dir: &Path, n: usize) {
    let code = format!(
        "fn main(terminal: Terminal)\n  terminal.write(\"wynik \" + label({n}))\n\nfn label(n: Int) -> String\n  return to_string(n)\n"
    );
    // Najpierw obok: zwykły zapis na chwilę zostawia pusty plik, a budowanie w tle może go wtedy przeczytać.
    let new = dir.join("main.nowy");
    std::fs::write(&new, code).unwrap();
    std::fs::rename(new, dir.join("impl/main.impl.sowa")).unwrap();
}

fn build(dir: &Path, args: &[&str], rustc: Option<&Path>) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_sowa"));
    c.arg("build").args(args).arg(dir).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(r) = rustc {
        c.env("SOWA_RUSTC", r);
    }
    c
}

fn ok(mut c: Command) {
    let o = c.output().unwrap();
    assert!(o.status.success(), "{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
}

fn output(dir: &Path) -> String {
    let o = Command::new(dir.join(".sowa/app_rs")).current_dir(dir).output().unwrap();
    String::from_utf8(o.stdout).unwrap().trim().to_string()
}

fn runtime_libs(dir: &Path) -> Vec<String> {
    let names = std::fs::read_dir(dir.join(".sowa")).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap());
    names.filter(|n| n.starts_with("rt-")).collect()
}

// Skrypt w miejscu rustc. `$R` to prawdziwy rustc.
fn fake_rustc(dir: &Path, body: &str) -> PathBuf {
    let real = std::env::var("SOWA_RUSTC").or_else(|_| std::env::var("RUSTC")).unwrap_or("rustc".into());
    let p = dir.join("rustc.sh");
    std::fs::write(&p, format!("#!/bin/sh\nR='{}'\n{}\n", real, body)).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

fn wait_for(what: &str, f: impl Fn() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(60), "za długo: {}", what);
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn po_zmianie_jednej_funkcji_zmienia_sie_tylko_jej_modul() {
    let dir = project("modul");
    ok(build(&dir, &[], None));
    assert_eq!(output(&dir), "wynik 1");
    let read = |f: &str| std::fs::read_to_string(dir.join(".sowa/app_rs.d").join(f)).unwrap();
    let before = (read("main.rs"), read("f_label.rs"), read("f_main.rs"));
    // Nowa stała w main nie zmienia ani label, ani wspólnej części programu.
    let code = std::fs::read_to_string(dir.join("impl/main.impl.sowa")).unwrap();
    std::fs::write(dir.join("impl/main.impl.sowa"), code.replace("wynik", "nowy")).unwrap();
    ok(build(&dir, &[], None));
    assert_eq!(output(&dir), "nowy 1");
    assert_eq!(read("main.rs"), before.0);
    assert_eq!(read("f_label.rs"), before.1);
    assert_ne!(read("f_main.rs"), before.2);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn przerwana_kompilacja_nie_zostawia_starego_programu() {
    let dir = project("przerwana");
    ok(build(&dir, &[], None));
    let exe = dir.join(".sowa/app_rs");
    // rustc, który nie kończy pracy, a przedtem zostawia śmieci w swoim katalogu cache.
    let slow = fake_rustc(&dir, "[ \"$1\" = -vV ] && exec \"$R\" -vV\nfor f in $(find inc -type f); do echo x > $f; done\necho x > out\ntouch started\nexec sleep 60");
    set(&dir, 2);
    let mut p = build(&dir, &[], Some(&slow)).spawn().unwrap();
    wait_for("start rustc", || dir.join(".sowa/app_rs.d/started").exists());
    p.kill().unwrap();
    p.wait().unwrap();
    assert!(!exe.exists(), "stary program został obok nowych źródeł");
    // Blokada nie zostaje po zabitym procesie, a uszkodzony cache nie przeszkadza.
    ok(build(&dir, &[], None));
    assert_eq!(output(&dir), "wynik 2");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn brak_nazwy_w_use_nie_zatrzymuje_budowania() {
    let dir = project("nazwy");
    // rustc, który nie przyjmuje plików z wymienionymi nazwami, tak jakby jednej brakowało.
    let strict = fake_rustc(&dir, "grep -q '^use super::{' f_main.rs 2>/dev/null && exit 1\nexec \"$R\" \"$@\"");
    ok(build(&dir, &[], Some(&strict)));
    assert_eq!(output(&dir), "wynik 1");
    set(&dir, 2);
    ok(build(&dir, &[], None));
    assert_eq!(output(&dir), "wynik 2");
    let main = std::fs::read_to_string(dir.join(".sowa/app_rs.d/f_main.rs")).unwrap();
    assert!(main.contains("use super::{"), "{}", main);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rownolegle_budowania_nie_psuja_programu() {
    let dir = project("rownolegle");
    for n in 1..4 {
        let old: Vec<_> = (0..2).map(|_| build(&dir, &[], None).spawn().unwrap()).collect();
        set(&dir, n + 10);
        let new: Vec<_> = (0..2).map(|_| build(&dir, &[], None).spawn().unwrap()).collect();
        for p in old.into_iter().chain(new) {
            let o = p.wait_with_output().unwrap();
            assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        }
        // Budowania zaczęte przed zmianą mogły skończyć jako ostatnie, więc jeszcze jedno po wszystkich.
        ok(build(&dir, &[], None));
        assert_eq!(output(&dir), format!("wynik {}", n + 10));
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn inny_rustc_i_inne_flagi_buduja_od_nowa() {
    let dir = project("rustc");
    ok(build(&dir, &[], None));
    let exe = dir.join(".sowa/app_rs");
    let first = (std::fs::read(&exe).unwrap(), runtime_libs(&dir), std::fs::metadata(&exe).unwrap().modified().unwrap());
    ok(build(&dir, &[], None));
    assert_eq!(std::fs::metadata(&exe).unwrap().modified().unwrap(), first.2, "bez zmian nie ma czego budować");

    let mut symbols = build(&dir, &[], None);
    symbols.env("SOWA_SYMBOLS", "1");
    ok(symbols);
    assert_ne!(std::fs::read(&exe).unwrap(), first.0, "inne flagi rustc nie zmieniły programu");
    assert_eq!(output(&dir), "wynik 1");

    // Ten sam rustc, który przedstawia się inną wersją: runtime nie może pochodzić z binarki sowa.
    let other = fake_rustc(&dir, "[ \"$1\" = -vV ] && { \"$R\" -vV; echo inny; exit; }\nexec \"$R\" \"$@\"");
    ok(build(&dir, &[], Some(&other)));
    let libs = runtime_libs(&dir);
    assert_eq!(libs.len(), 1, "{:?}", libs);
    assert_ne!(libs, first.1);
    assert_eq!(output(&dir), "wynik 1");
    std::fs::remove_dir_all(dir).unwrap();
}
