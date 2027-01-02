// Wspólne dla testów z tests/: kopia projektu testowego, uruchomienie sowa i porównanie wyjść.
#![allow(dead_code)]
pub mod far;
pub mod functions;
pub mod serwer;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

pub struct Out {
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: String,
}

impl Out {
    // Wyjście jako tekst; bajty spoza UTF-8 zamienia na U+FFFD.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.stdout).into_owned()
    }
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        // .sowa to wyniki poprzednich uruchomień w tym samym katalogu.
        if e.file_name() == ".sowa" {
            continue;
        }
        let dst = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy(&e.path(), &dst);
        } else {
            std::fs::copy(e.path(), dst).unwrap();
        }
    }
}

static TEMPORARY: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

unsafe extern "C" {
    fn atexit(f: extern "C" fn()) -> i32;
}

extern "C" fn remove_temporary() {
    for dir in TEMPORARY.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
        let _ = std::fs::remove_dir_all(dir);
    }
}

// Pusta ścieżka sowa-<name>-<pid> w katalogu tymczasowym. Katalog znika na końcu programu z testami, także po nieudanym
// teście, więc test nie musi go usuwać. Jeden przebieg wszystkich testów zostawiał bez tego ponad 1 GB.
pub fn temporary(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sowa-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut all = TEMPORARY.lock().unwrap_or_else(|e| e.into_inner());
    if all.is_empty() {
        unsafe { atexit(remove_temporary) };
    }
    all.push(dir.clone());
    dir
}

// Kopia tests/<from> w katalogu tymczasowym; `name` odróżnia kopie z różnych testów.
pub fn project(from: &str, name: &str) -> PathBuf {
    let dir = temporary(&format!("{}-{}", from.replace('/', "-"), name));
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(from), &dir);
    dir
}

// Projekt z podanych plików (ścieżka, treść), bez katalogu w tests/.
pub fn files(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = temporary(&format!("pliki-{}", name));
    std::fs::create_dir_all(&dir).unwrap();
    for (path, text) in files {
        let p = dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    dir
}

pub fn sowa(dir: &Path, args: &[&str], input: &[u8]) -> Out {
    sowa_args(dir, args, &[], input)
}

// sowa ARGS KATALOG -- PROG; bez PROG nie ma też `--`.
pub fn sowa_args(dir: &Path, args: &[&str], prog: &[&str], input: &[u8]) -> Out {
    let mut c = Command::new(env!("CARGO_BIN_EXE_sowa"));
    c.args(args).arg(dir);
    if !prog.is_empty() {
        c.arg("--").args(prog);
    }
    let out = run(c, input);
    // Gdy w `use` pliku brakuje nazwy, rust.rs kompiluje drugi raz z `use super::*`. Tutaj to błąd.
    for d in ["app_rs.d", "test_rs.d"] {
        for e in std::fs::read_dir(dir.join(".sowa").join(d)).into_iter().flatten().flatten() {
            let text = std::fs::read_to_string(e.path()).unwrap_or_default();
            assert!(!text.contains("use super::*;"), "{}: w `use` brakuje nazwy", e.path().display());
        }
    }
    out
}

// Programy, które powstają z projektu: z `--native` (.sowa/app, tylko tam, gdzie działa) i przez rustc
// (.sowa/app_rs).
pub const EXES: &[&str] = if cfg!(sowa_native) { &["app", "app_rs"] } else { &["app_rs"] };

// Opcje `sowa run` bez rustc: interpreter i, tam gdzie działa, własny kompilator.
pub const RUNS: &[&[&str]] = if cfg!(sowa_native) { &[&["run"], &["run", "--native"]] } else { &[&["run"]] };

// Buduje oba i podaje ich ścieżki w kolejności z EXES.
pub fn build(dir: &Path) -> Vec<PathBuf> {
    let o = sowa(dir, &["build"], b"");
    assert_eq!(o.code, Some(0), "{}{}", o.text(), o.stderr);
    if cfg!(sowa_native) {
        let o = sowa(dir, &["build", "--native"], b"");
        assert_eq!(o.code, Some(0), "{}{}", o.text(), o.stderr);
        // Gdy własny kompilator czegoś nie umie, `sowa build --native` idzie przez rustc i nie zapisuje .sowa/app.
        assert!(!o.stderr.contains("kompiluję przez rustc"), "{}", o.stderr);
    }
    EXES.iter().map(|n| dir.join(".sowa").join(n)).collect()
}

// Czy da się sprawdzić `--target wasm`: rustc musi mieć bibliotekę dla WebAssembly (Rust z Homebrew jej nie ma),
// a program uruchamia Node. W CI brak jednego z nich to błąd, żeby testy nie zniknęły po cichu.
pub fn has_wasm() -> bool {
    let rustc = std::env::var("SOWA_RUSTC").unwrap_or("rustc".into());
    let lib = Command::new(&rustc).args(["--print", "target-libdir", "--target", "wasm32-wasip1"]).output();
    let lib = lib.is_ok_and(|o| Path::new(String::from_utf8_lossy(&o.stdout).trim()).is_dir());
    let node = Command::new("node").arg("--version").output().is_ok_and(|o| o.status.success());
    let ok = lib && node;
    assert!(ok || std::env::var_os("CI").is_none(), "biblioteka dla wasm32-wasip1: {lib}, node: {node}");
    if !ok {
        eprintln!("pominięte: {rustc} nie ma wasm32-wasip1 albo nie ma node");
    }
    ok
}

// Program z `sowa build --target wasm` uruchomiony w Node przez .sowa/sowa.js.
pub fn wasm(dir: &Path, args: &[String]) -> Command {
    let mut c = Command::new("node");
    c.arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/wspolne/wasm.mjs")).arg(dir).args(args);
    c
}

// Node albo Bun, który umie wstrzymać program na czas jednej klatki (JSPI); Node umie to od wersji 25.
// W CI brak obu to błąd.
pub fn has_jspi() -> Option<&'static str> {
    let ok = |c: &&str| Command::new(c).args(["-e", "process.exit(WebAssembly.Suspending ? 0 : 1)"]).output().is_ok_and(|o| o.status.success());
    let found = ["node", "bun"].into_iter().find(ok);
    assert!(found.is_some() || std::env::var_os("CI").is_none(), "ani node, ani bun nie ma WebAssembly.Suspending");
    if found.is_none() {
        eprintln!("pominięte: ani node, ani bun nie ma WebAssembly.Suspending");
    }
    found
}

pub fn run(mut c: Command, input: &[u8]) -> Out {
    let mut p = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    // Osobny wątek, bo duże wejście i duże wyjście naraz zablokowałyby oba potoki. Program może też nie czytać wejścia.
    let mut stdin = p.stdin.take().unwrap();
    let input = input.to_vec();
    let w = std::thread::spawn(move || {
        let _ = stdin.write_all(&input);
    });
    let o = p.wait_with_output().unwrap();
    w.join().unwrap();
    Out { code: o.status.code(), stdout: o.stdout, stderr: String::from_utf8_lossy(&o.stderr).into_owned() }
}

// Porty są wspólne dla całego komputera, a zamknięte połączenie trzyma swój jeszcze pół minuty. Gdy inne programy
// zużyją wszystkie, libcurl nie połączy się nawet z działającym serwerem i program słusznie dostaje HttpError.
// `once` oddaje wynik i stderr programu. Próba idzie od nowa najwyżej przez minutę, więc prawdziwy błąd i tak wyjdzie.
pub fn with_ports<T>(mut once: impl FnMut() -> (T, String)) -> T {
    let start = std::time::Instant::now();
    loop {
        let (got, err) = once();
        // „Couldn't connect to server”, a w nowszym libcurl „Could not connect to server”.
        if !err.contains("connect to server") || start.elapsed().as_secs() >= 60 {
            return got;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
}

// Błąd z `sowa run` ma miejsce, dane i drogę do main (to sprawdza slad.rs), a gotowy program podaje samą
// treść. Zamienia pierwszy zapis na drugi, a reszty tekstu nie zmienia.
pub fn bare(err: &str) -> String {
    let (mut out, mut inside) = (String::new(), false);
    for line in err.split_inclusive('\n') {
        if inside && line.starts_with("    ") {
            continue;
        }
        let parts = line.split_once("BŁĄD ").and_then(|(before, rest)| Some((before, rest.split_once(": ")?)));
        let place = |p: &str| p.split_once(".impl.sowa:").or(p.split_once(".sowa:")).is_some_and(|(_, n)| n.parse::<usize>().is_ok());
        inside = false;
        match parts {
            Some((before, (at, what))) if place(at) => {
                out += &format!("{}błąd programu: {}", before, what);
                inside = true;
            }
            _ => out += line,
        }
    }
    out
}

// Linia o tym, na co czeka sowa, pojawia się tylko wtedy, gdy cargo trwa dłużej niż 1 s, więc zależy od obciążenia komputera.
fn without_progress(err: &str) -> String {
    err.split_inclusive('\n').filter(|l| !(l.starts_with("kompiluję bibliotekę ") && l.trim_end().ends_with(" w Ruście (cargo build)"))).collect()
}

// `fast` pochodzi z `sowa run`. Przy różnicy pokazuje pierwszą inną linię, a nie dwa całe wyjścia.
pub fn same(what: &str, fast: &Out, other: &Out) {
    for (name, a, b) in [("stdout", fast.text(), other.text()), ("stderr", without_progress(&bare(&fast.stderr)), without_progress(&other.stderr))] {
        if a != b {
            let k = a.lines().zip(b.lines()).take_while(|(x, y)| x == y).count();
            panic!("{}: {}, linia {}\n  od razu: {:?}\n  drugie:  {:?}", what, name, k + 1, a.lines().nth(k), b.lines().nth(k));
        }
    }
    assert!(fast.stdout == other.stdout, "{}: stdout różni się bajtami", what);
    assert_eq!(fast.code, other.code, "{}: kod wyjścia", what);
}

// Te same „losowe” liczby w każdym uruchomieniu.
pub struct Rng(pub u64);
impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    pub fn below(&mut self, n: u64) -> i64 {
        (self.next() >> 11) as i64 % n as i64
    }
    pub fn pick<'a, X: ?Sized>(&mut self, all: &[&'a X]) -> &'a X {
        all[self.below(all.len() as u64) as usize]
    }
}

// Tabela, którą Sowa zakłada w pliku bazy. Test, który chce dodać wyzwalacze, zakłada ją sam.
pub const KV: &str =
    "CREATE TABLE sowa_kv (collection TEXT NOT NULL, key TEXT NOT NULL, value TEXT NOT NULL, PRIMARY KEY (collection, key));";

// Polecenia SQL na pliku bazy, z pominięciem Sowy. Na inny zapis czeka najwyżej 5 s.
pub fn sql(db: &Path, text: &str) -> String {
    let mut c = Command::new("sqlite3");
    c.args(["-cmd", ".timeout 5000"]).arg(db).arg(text);
    let r = run(c, b"");
    assert_eq!((r.code, r.stderr.as_str()), (Some(0), ""), "{}", text);
    r.text()
}
