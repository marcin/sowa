// Testy z mutacjami nie mogą zająć całego komputera. Mutant potrafi wpaść w pętlę bez końca, która dokłada do
// listy, więc każdy proces potomny sam pilnuje swojej pamięci i kończy się, gdy zniknie proces, który go
// uruchomił. Mutantów naraz jest najwyżej tyle, ile rdzeni, razem we wszystkich poleceniach sowa tego
// użytkownika: miejsca to pliki z blokadą, którą system zwalnia także po zabitym procesie.

use crate::runtime::{limits, tr};
use std::ffi::{c_int, c_long};
use std::fs::{File, TryLockError};
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;

unsafe extern "C" {
    fn getppid() -> c_int;
    fn getuid() -> u32;
    fn getrusage(who: c_int, to: *mut [i64; 18]) -> c_int;
    fn sysconf(what: c_int) -> c_long;
    fn _exit(code: c_int) -> !;
}

// Numer procesu, który uruchomił test, i limit pamięci w MB.
const GUARD: &str = "SOWA_TEST_GUARD";
// Kod wyjścia po przekroczeniu limitu, jak w programie z max_memory_mb.
pub const FULL: i32 = 137;
// Najwięcej, ile może zająć jeden test.
const MOST: u64 = 2048;
const MB: u64 = 1 << 20;

pub fn cores() -> usize {
    std::thread::available_parallelism().map_or(4, |n| n.get())
}

// Połowa pamięci komputera w MB: tyle mogą zająć wszystkie testy naraz.
fn half() -> u64 {
    let (size, pages) = if cfg!(target_os = "macos") { (29, 200) } else { (30, 85) };
    // SAFETY: sysconf tylko czyta; to _SC_PAGESIZE i _SC_PHYS_PAGES.
    let all = unsafe { sysconf(size) as i128 * sysconf(pages) as i128 };
    if all > 0 { all as u64 / 2 / MB } else { MOST * cores() as u64 }
}

// Limit pamięci jednego testu w MB: 2 GB, a gdy komputer ma mniej niż 4 GB na rdzeń, odpowiednio mniej.
pub fn memory() -> u64 {
    MOST.min(half() / cores() as u64)
}

// Limit dla mutantów: najmniej dwa razy tyle, ile zajęły testy bez mutacji, które właśnie się skończyły.
pub fn memory_after_tests() -> u64 {
    let mut usage = [0; 18];
    // SAFETY: struct rusage to najwyżej 18 słów. -1 to procesy potomne, a piąte słowo to największy z nich.
    let ok = unsafe { getrusage(-1, &mut usage) } == 0;
    let peak = if ok {
        usage[4] as u64 * if cfg!(target_os = "macos") { 1 } else { 1024 }
    } else {
        0
    };
    memory().max(peak * 2 / MB)
}

// Ile takich testów naraz zmieści się w połowie pamięci.
pub fn at_once(memory: u64) -> usize {
    ((half() / memory.max(1)) as usize).clamp(1, cores())
}

// Każe procesowi potomnemu pilnować limitu.
pub fn limit(c: &mut Command, memory: u64) -> &mut Command {
    c.env(GUARD, format!("{} {}", std::process::id(), memory))
}

// W procesie potomnym: osobny wątek, który kończy ten proces.
pub fn start() {
    let Ok(text) = std::env::var(GUARD) else { return };
    let Some((parent, most)) = text.split_once(' ').and_then(|(p, m)| Some((p.parse::<c_int>().ok()?, m.parse::<u64>().ok()?))) else {
        return;
    };
    std::thread::spawn(move || {
        loop {
            // SAFETY: getppid tylko czyta, a _exit kończy proces razem ze wszystkimi wątkami.
            unsafe {
                if getppid() != parent {
                    _exit(1);
                }
                if limits::memory().is_some_and(|used| used > most * MB) {
                    _exit(FULL);
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    });
}

// Wspólne miejsca na mutanty. None, gdy nie da się założyć plików: wtedy liczą się tylko rdzenie.
pub struct Places(Option<Files>);

struct Files {
    places: Vec<(File, AtomicBool)>,
    // Kto czeka na miejsce, trzyma tę blokadę, więc długi przebieg nie zabiera wszystkich zwolnionych miejsc.
    queue: Mutex<File>,
}

pub struct Place<'a>(Option<&'a (File, AtomicBool)>);

impl Drop for Place<'_> {
    fn drop(&mut self) {
        if let Some((file, mine)) = self.0 {
            let _ = file.unlock();
            mine.store(false, SeqCst);
        }
    }
}

const STEP: Duration = Duration::from_millis(5);
// Po ilu krokach powiedzieć, na co czeka polecenie.
const LONG: u32 = 1000;

impl Places {
    pub fn open() -> Places {
        // Nie w TMPDIR, bo różne sesje mogą mieć różny.
        // SAFETY: bez argumentów.
        let user = unsafe { getuid() };
        let dir = PathBuf::from(format!("/tmp/sowa-tests-{}", user));
        let _ = std::fs::DirBuilder::new().mode(0o700).create(&dir);
        // Katalog o tej nazwie mógł założyć ktoś inny.
        let mine = std::fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir() && m.uid() == user);
        Places(if mine { Files::open(&dir, cores()) } else { None })
    }

    // Czeka na wolne miejsce. Zwalnia je koniec życia wyniku.
    pub fn take(&self) -> Place<'_> {
        Place(self.0.as_ref().and_then(Files::take))
    }
}

impl Files {
    fn open(dir: &Path, n: usize) -> Option<Files> {
        let file = |name: String| File::options().create(true).write(true).truncate(false).open(dir.join(name)).ok();
        let places = (0..n).map(|i| Some((file(i.to_string())?, AtomicBool::new(false)))).collect::<Option<_>>()?;
        Some(Files {
            places,
            queue: Mutex::new(file("queue".into())?),
        })
    }

    fn take(&self) -> Option<&(File, AtomicBool)> {
        let queue = self.queue.lock().unwrap();
        let (mut first, mut steps) = (false, 0);
        let free = loop {
            first = first
                || match queue.try_lock() {
                    Ok(()) => true,
                    Err(TryLockError::WouldBlock) => false,
                    // System plików bez blokad.
                    Err(TryLockError::Error(_)) => return None,
                };
            if first && let Some(p) = self.places.iter().find(|p| free(p)) {
                break p;
            }
            steps += 1;
            if steps == LONG && !self.places.iter().any(|p| p.1.load(SeqCst)) {
                eprintln!(
                    "{}",
                    tr(
                        "waiting for mutation tests of other sowa commands",
                        "czekam na testy mutacyjne innych poleceń sowa"
                    )
                );
            }
            std::thread::sleep(STEP);
        };
        let _ = queue.unlock();
        // Gdy ktoś jeszcze czeka, teraz jego kolej.
        if steps > 0 {
            std::thread::sleep(STEP * 2);
        }
        Some(free)
    }
}

// Blokada dotyczy otwartego pliku, więc drugi raz udałaby się też temu samemu procesowi.
fn free((file, mine): &(File, AtomicBool)) -> bool {
    if mine.swap(true, SeqCst) {
        return false;
    }
    let ok = file.try_lock().is_ok();
    if !ok {
        mine.store(false, SeqCst);
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::time::Instant;

    // Dwa razy otwarte pliki są jak dwa procesy.
    #[test]
    fn two_runs_share_places() {
        let dir = std::env::temp_dir().join(format!("sowa-places-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let runs = [0, 1].map(|_| Files::open(&dir, 3).unwrap());
        let (now, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let done = [0, 1].map(|_| AtomicUsize::new(0));
        let end = Instant::now() + Duration::from_millis(1500);
        std::thread::scope(|s| {
            for (run, done) in runs.iter().zip(&done) {
                for _ in 0..3 {
                    s.spawn(|| {
                        while Instant::now() < end {
                            let place = Place(run.take());
                            most.fetch_max(now.fetch_add(1, SeqCst) + 1, SeqCst);
                            std::thread::sleep(Duration::from_millis(10));
                            now.fetch_sub(1, SeqCst);
                            drop(place);
                            done.fetch_add(1, SeqCst);
                        }
                    });
                }
            }
        });
        assert_eq!(most.load(SeqCst), 3);
        // Żaden przebieg nie czeka, aż drugi się skończy.
        let [a, b] = done.map(|d| d.into_inner());
        assert!(a.min(b) * 4 > a.max(b), "{a} {b}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn memory_fits_in_half() {
        assert!((1..=MOST).contains(&memory()));
        assert_eq!(at_once(memory()), cores());
        assert_eq!(at_once(u64::MAX), 1);
    }
}
