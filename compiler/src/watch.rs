// --watch: po każdej zmianie plików projektu uruchamia to samo polecenie jeszcze raz.
//
// Polecenie działa jako osobny proces tej samej binarki: pętla bez końca w testowanym kodzie albo
// działający serwer nie blokują obserwowania, bo przy zmianie proces jest zatrzymywany. Zmiany
// wykrywa odpytywanie dat i rozmiarów co 50 ms. Nie wymaga to bibliotek i na każdym systemie działa
// tak samo, a przy setkach plików trwa ułamek milisekundy.

use crate::runtime::{pl, tr};
use crate::{gitlib, project};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant, SystemTime};

const POLL: Duration = Duration::from_millis(50);

type Stamp = BTreeMap<PathBuf, (Option<SystemTime>, u64)>;

fn stamp(root: &Path) -> Stamp {
    let mut paths: Vec<PathBuf> =
        ["sowa.toml", "docs.lock", "CODEOWNERS"].iter().map(|f| root.join(f)).collect();
    // Biblioteki z gita pilnuje hash. Pobranie ich przy pierwszym uruchomieniu nie jest zmianą w projekcie.
    let fetched = root.join(gitlib::DIR);
    for (dir, ext) in project::dirs(root).into_iter().filter(|(d, _)| !d.starts_with(&fetched)) {
        if dir.is_file() {
            paths.push(dir);
        } else {
            project::walk(&dir, ext, &mut paths);
        }
    }
    paths.into_iter().filter_map(|p| p.metadata().ok().map(|m| (p, (m.modified().ok(), m.len())))).collect()
}

// Edytor zapisuje plik w kilku krokach, a agent kilka plików naraz: czeka, aż zmiany ustaną.
fn settled(root: &Path, mut now: Stamp) -> Stamp {
    loop {
        std::thread::sleep(Duration::from_millis(10));
        let next = stamp(root);
        if next == now {
            return now;
        }
        now = next;
    }
}

fn stop(c: &mut Child) {
    let _ = c.kill();
    let _ = c.wait();
    CHILD.store(0, Ordering::SeqCst);
}

// Działające polecenie. Zero: żadne nie działa.
static CHILD: AtomicI32 = AtomicI32::new(0);

unsafe extern "C" {
    fn signal(sig: i32, on: usize) -> usize;
    fn kill(pid: i32, sig: i32) -> i32;
    fn raise(sig: i32) -> i32;
}

// Sygnał, który kończy `--watch`, kończy też polecenie: bez tego serwer działałby dalej i trzymał port.
extern "C" fn quit(sig: i32) {
    unsafe {
        let pid = CHILD.load(Ordering::SeqCst);
        if pid > 0 {
            kill(pid, sig);
        }
        signal(sig, 0);
        raise(sig);
    }
}

// SIGHUP, SIGINT i SIGTERM. Sygnał, który ktoś kazał pominąć (np. `nohup`), dalej jest pomijany.
fn quit_together() {
    for sig in [1, 2, 15] {
        unsafe {
            if signal(sig, quit as *const () as usize) == 1 {
                signal(sig, 1);
            }
        }
    }
}

pub fn run(root: &Path, args: &[OsString]) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("--watch: {}", e))?;
    let mut seen = stamp(root);
    quit_together();
    loop {
        if std::io::stdout().is_terminal() {
            print!("\x1b[2J\x1b[3J\x1b[H");
            let _ = std::io::Write::flush(&mut std::io::stdout());
        }
        let start = Instant::now();
        let mut child = Command::new(&exe).args(args).spawn().map_err(|e| format!("{}: {}", exe.display(), e))?;
        CHILD.store(child.id() as i32, Ordering::SeqCst);
        let mut running = true;
        loop {
            // Krótkie polecenie kończy się między odpytaniami, więc na początku pyta częściej.
            let pause = if running && start.elapsed() < Duration::from_millis(500) { POLL / 10 } else { POLL };
            std::thread::sleep(pause);
            if running && let Some(st) = child.try_wait().map_err(|e| format!("--watch: {}", e))? {
                running = false;
                CHILD.store(0, Ordering::SeqCst);
                let secs = format!("{:.2}", start.elapsed().as_secs_f64()).replace('.', tr(".", ","));
                let how = if st.success() { tr("done", "gotowe") } else { tr("there are errors", "są błędy") };
                eprintln!("{}", t!("\n--- {} after {} s, waiting for changes (Ctrl+C to stop) ---", "\n--- {} po {} s, czekam na zmiany (Ctrl+C kończy) ---", how, secs));
            }
            let now = stamp(root);
            if now != seen {
                if running {
                    stop(&mut child);
                }
                seen = settled(root, now);
                break;
            }
        }
    }
}
