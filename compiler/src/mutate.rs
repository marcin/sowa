// Testy mutacyjne: sowa test --mutate i sowa review --base REF --mutate.
//
// Mutant to drobna zmiana w ciele funkcji z impl/: + na -, < na <=, == na !=, && na ||, liczba n
// na n+1, true na false, !x na x. Listę mutantów daje generator Rusta, a każdy mutant działa bez
// rustc (vm.rs) w osobnym procesie sowa test z SOWA_MUTANT=K. Osobnym, bo może się zapętlić albo
// przepełnić stos. Mutant jest wykryty, gdy któryś test nie przechodzi albo program przekracza
// czas albo pamięć (guard.rs). Mutant, który przeżył, wskazuje kod, którego zmiany żaden przykład ani
// property nie zauważa.

use crate::runtime::{pl, tr};
use crate::codegen_rs::{Gen, Mutant};
use crate::env::Env;
use crate::guard::{self, Places};
use crate::project::Project;
use std::collections::HashSet;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

pub struct Outcome {
    pub total: usize,
    pub survived: Vec<Mutant>,
    // Wyjście testów bez mutacji.
    pub baseline: String,
    // Limit pamięci mutanta w MB.
    pub memory: u64,
}

pub const MUTANT: &str = "SOWA_MUTANT";
pub const ONLY: &str = "SOWA_MUTANT_ONLY";

fn list(p: &Project, env: &Env, only: HashSet<String>) -> Vec<Mutant> {
    let mut g = Gen::new(env);
    g.mutate = Some(only);
    g.tests_program(p, &crate::check::resource_names(p, "resources.test"));
    g.mutants
}

// Mutant, którego ma uruchomić ten proces.
pub fn current(p: &Project, env: &Env) -> Option<Mutant> {
    let k: usize = std::env::var(MUTANT).ok()?.parse().ok()?;
    let only = std::env::var(ONLY).unwrap_or_default();
    let mut all = list(p, env, only.split(',').filter(|n| !n.is_empty()).map(String::from).collect());
    (k < all.len()).then(|| all.swap_remove(k))
}

// Mutanty w funkcjach z `only` (pusty zbiór = wszystkie poza main i atrapami).
pub fn run(p: &Project, env: &Env, only: HashSet<String>) -> Result<Outcome, String> {
    let names = only.iter().cloned().collect::<Vec<_>>().join(",");
    let mutants = list(p, env, only);
    let exe = std::env::current_exe().map_err(|e| format!("sowa: {}", e))?;
    // Bez SOWA_MUTANT to zwykłe testy: muszą przechodzić, inaczej wynik mutacji nic nie znaczy.
    let t0 = Instant::now();
    let base = tests(&exe, p)
        .env_remove(MUTANT)
        .output()
        .map_err(|e| format!("{}: {}", exe.display(), e))?;
    let baseline = String::from_utf8_lossy(&base.stdout).into_owned();
    if !base.status.success() {
        return Err(t!("{}mutation tests: the tests fail even without a mutation", "{}testy mutacyjne: testy nie przechodzą bez mutacji", baseline));
    }
    let limit = (t0.elapsed() * 10).max(Duration::from_secs(2));
    let memory = guard::memory_after_tests();
    let n = mutants.len();
    let killed = mutants_at_once(guard::at_once(memory), n, |k| run_one(&exe, p, k, &names, limit, memory));
    if killed.iter().any(|k| k.is_none()) {
        return Err(t!("mutation tests: cannot run {}", "testy mutacyjne: nie da się uruchomić {}", exe.display()));
    }
    let survived = mutants.into_iter().zip(killed).enumerate().filter(|(_, (_, x))| *x == Some(false));
    let mut survived: Vec<Mutant> = survived.map(|(k, (m, _))| Mutant { k, ..m }).collect();
    survived.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    Ok(Outcome { total: n, survived, baseline, memory })
}

// sowa test z tyloma losowymi danymi, ile ma ten proces.
fn tests(exe: &Path, p: &Project) -> Command {
    let mut c = Command::new(exe);
    c.arg("test").arg(&p.root).arg(format!("--cases={}", p.cases));
    c
}

// Czy mutant k jest wykryty: błąd testu, panika albo przekroczony czas lub pamięć.
fn run_one(exe: &Path, p: &Project, k: usize, names: &str, limit: Duration, memory: u64) -> Option<bool> {
    let mut ch = guard::limit(&mut tests(exe, p), memory)
        .env(MUTANT, k.to_string())
        .env(ONLY, names)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    Some(wait(&mut ch, limit).is_none_or(|st| !st.success()))
}

// Czeka na koniec procesu, a po czasie `limit` go przerywa (None).
pub fn wait(ch: &mut Child, limit: Duration) -> Option<ExitStatus> {
    let end = Instant::now() + limit;
    loop {
        match ch.try_wait() {
            Ok(Some(st)) => return Some(st),
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = ch.kill();
                let _ = ch.wait();
                return None;
            }
        }
    }
}

// go(0), …, go(n - 1) równolegle, tyle naraz, ile jest rdzeni.
pub fn parallel<X: Send>(n: usize, go: impl Fn(usize) -> X + Sync) -> Vec<X> {
    at_once(guard::cores(), n, go)
}

// To samo dla mutantów: wszystkie polecenia sowa na tym komputerze dzielą się rdzeniami.
pub fn mutants_at_once<X: Send>(threads: usize, n: usize, go: impl Fn(usize) -> X + Sync) -> Vec<X> {
    let places = Places::open();
    at_once(threads, n, |k| {
        let _place = places.take();
        go(k)
    })
}

fn at_once<X: Send>(threads: usize, n: usize, go: impl Fn(usize) -> X + Sync) -> Vec<X> {
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<(usize, X)>> = Mutex::new(Vec::with_capacity(n));
    std::thread::scope(|s| {
        for _ in 0..threads.min(n) {
            s.spawn(|| {
                loop {
                    let k = next.fetch_add(1, Ordering::Relaxed);
                    if k >= n {
                        break;
                    }
                    let x = go(k);
                    done.lock().unwrap().push((k, x));
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|(k, _)| *k);
    done.into_iter().map(|(_, x)| x).collect()
}

// `mutacje wykryte przez testy: X z Y` i mutanty, które przeżyły, z miejscem w kodzie.
pub fn text(o: &Outcome, indent: &str) -> String {
    if o.total == 0 {
        return tr("mutations: the changed code has nothing to mutate\n", "mutacje: w zmienionym kodzie nie ma czego mutować\n").into();
    }
    let mut s = t!("mutations caught by tests: {} of {}\n", "mutacje wykryte przez testy: {} z {}\n", o.total - o.survived.len(), o.total);
    if o.survived.is_empty() {
        return s;
    }
    s.push_str(&t!("{}survived, because no test catches them:\n", "{}przeżyły, bo żaden test ich nie wykrywa:\n", indent));
    let locs: Vec<String> = o.survived.iter().map(|m| format!("{}:{}", m.file, m.line)).collect();
    let w = locs.iter().map(|l| l.chars().count()).max().unwrap_or(0) + 2;
    for (m, l) in o.survived.iter().zip(&locs) {
        s.push_str(&format!("{}  {:w$}{}: {}\n", indent, l, m.fname, m.desc, w = w));
    }
    s
}
