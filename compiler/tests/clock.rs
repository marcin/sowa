// `clock.utc()`: w programie ta sama chwila co `clock.now()`, ale w UTC, także gdy komputer jest w innej strefie.
// W testach oba dają czas z `[resources.test]`. Zegar przestawiany przez `clock.sleep` sprawdza natywny/sen.
// `clock.elapsed_ms()`: milisekundy od startu programu, a w testach tylko to, co przespał `clock.sleep`.
mod wspolne;
use std::process::Command;
use wspolne::*;

const TOML: &str = "[project]\nname = \"clock\"\n\n[resources.test]\nclock = { type = \"Clock\", now = \"2026-09-27T10:00:00\" }\n";
const SPEC: &str = "fn both(clock: Clock) -> String\n  example both(clock) == \"2026-09-27 10:00:00 2026-09-27 10:00:00\"\n\n\
                    fn main(terminal: Terminal, clock: Clock)\n";
const IMPL: &str = "fn both(clock: Clock) -> String\n  return to_string(clock.now()) + \" \" + to_string(clock.utc())\n\n\
                    fn main(terminal: Terminal, clock: Clock)\n  terminal.write(both(clock))\n";

// Czas według systemu. Strefa JST-9 to dziewięć godzin przed UTC, także na komputerze bez bazy stref.
fn system(zone: &str) -> String {
    let mut date = Command::new("date");
    date.env("TZ", zone).arg("+%Y-%m-%d %H:%M:%S");
    run(date, b"").text().trim_end().to_string()
}

#[test]
fn program_reads_utc_in_another_zone() {
    let dir = files("clock-zone", &[("sowa.toml", TOML), ("src/main.sowa", SPEC), ("impl/main.impl.sowa", IMPL)]);
    let mut programs: Vec<(String, Command, &str)> = vec![];
    for exe in build(&dir) {
        programs.push((exe.display().to_string(), Command::new(&exe), "JST-9"));
    }
    for args in RUNS {
        let mut c = Command::new(env!("CARGO_BIN_EXE_sowa"));
        c.args(*args).arg(&dir);
        programs.push((args.join(" "), c, "JST-9"));
    }
    if has_wasm() {
        let o = sowa(&dir, &["build", "--target", "wasm"], b"");
        assert_eq!(o.code, Some(0), "{}{}", o.text(), o.stderr);
        // Program w przeglądarce nie zna strefy komputera, więc `now` też jest tam w UTC.
        programs.push(("wasm".into(), wasm(&dir, &[]), "UTC0"));
    }
    for (name, mut c, local) in programs {
        c.env("TZ", "JST-9");
        let before = (system(local), system("UTC0"));
        let o = run(c, b"");
        let after = (system(local), system("UTC0"));
        assert_eq!(o.code, Some(0), "{name}: {}", o.stderr);
        let text = o.text();
        let (now, utc) = (&text[..19], &text[20..]);
        assert!(before.0.as_str() <= now && now <= after.0.as_str(), "{name}: {before:?} {text} {after:?}");
        assert!(before.1.as_str() <= utc && utc <= after.1.as_str(), "{name}: {before:?} {text} {after:?}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn tests_get_the_same_time_from_both() {
    let dir = files("clock-tests", &[("sowa.toml", TOML), ("src/main.sowa", SPEC), ("impl/main.impl.sowa", IMPL)]);
    for how in [&["test"][..], &["test", "--release"]] {
        let o = sowa(&dir, how, b"");
        assert_eq!(o.code, Some(0), "{}{}", o.text(), o.stderr);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

const TIMER_SPEC: &str = "fn nap(clock: Clock, ms: Int) -> Float\n  example nap(clock, ms: 250) == 250.0\n  example nap(clock, ms: 0) == 0.0\n\n\
                          fn main(terminal: Terminal, clock: Clock)\n";
const TIMER_IMPL: &str = "fn nap(clock: Clock, ms: Int) -> Float\n  start = clock.elapsed_ms()\n  clock.sleep(ms)\n  return clock.elapsed_ms() - start\n\n\
                          fn main(terminal: Terminal, clock: Clock)\n  terminal.write(to_string(clock.elapsed_ms()) + \" \" + to_string(nap(clock, ms: 120)) + \" \" + to_string(nap(clock, ms: 0)))\n";

#[test]
fn program_measures_its_own_time() {
    let dir = files("clock-timer", &[("sowa.toml", TOML), ("src/main.sowa", TIMER_SPEC), ("impl/main.impl.sowa", TIMER_IMPL)]);
    let mut programs: Vec<(String, Command)> = build(&dir).iter().map(|exe| (exe.display().to_string(), Command::new(exe))).collect();
    for args in RUNS {
        let mut c = Command::new(env!("CARGO_BIN_EXE_sowa"));
        c.args(*args).arg(&dir);
        programs.push((args.join(" "), c));
    }
    if has_wasm() {
        let o = sowa(&dir, &["build", "--target", "wasm"], b"");
        assert_eq!(o.code, Some(0), "{}{}", o.text(), o.stderr);
        programs.push(("wasm".into(), wasm(&dir, &[])));
    }
    for (name, c) in programs {
        let from = std::time::Instant::now();
        let o = run(c, b"");
        let whole = from.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(o.code, Some(0), "{name}: {}", o.stderr);
        let text = o.text();
        let t: Vec<f64> = text.split(' ').map(|x| x.parse().unwrap()).collect();
        // Od startu programu, więc od zera, a nie od 1970 roku.
        assert!(t[0] >= 0.0 && t[0] <= whole, "{name}: {text}, całość {whole}");
        assert!(t[1] >= 119.0 && t[1] <= whole, "{name}: {text}, całość {whole}");
        // Ułamek milisekundy: dwa odczyty obok siebie dzieli mniej niż pauza.
        assert!(t[2] >= 0.0 && t[2] < t[1], "{name}: {text}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn in_tests_time_moves_only_with_sleep() {
    let dir = files("clock-timer-tests", &[("sowa.toml", TOML), ("src/main.sowa", TIMER_SPEC), ("impl/main.impl.sowa", TIMER_IMPL)]);
    for how in [&["test"][..], &["test", "--release"]] {
        let o = sowa(&dir, how, b"");
        assert_eq!(o.code, Some(0), "{}{}", o.text(), o.stderr);
    }
    std::fs::remove_dir_all(dir).unwrap();
}
