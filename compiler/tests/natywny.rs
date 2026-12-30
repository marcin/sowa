// Programy z natywny/ z zapisanym wyjściem (układ katalogu opisuje natywny/run.py): przez `sowa run --native`
// i jako programy z `sowa build`, z `--native` i bez. To samo robi ręcznie run.py, który mierzy też pamięć.
mod wspolne;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use wspolne::*;

const SOWA: &str = env!("CARGO_BIN_EXE_sowa");
const GROUP: &str = "natywny";
const LIMIT: Duration = Duration::from_secs(60);

fn tests() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

struct Case {
    name: String,
    stdin: Vec<u8>,
    args: Vec<String>,
    fakes: Vec<String>,
    stdout: Vec<u8>,
    stderr: String,
    code: i32,
    // Bez pliku nie_release.txt (na Linuksie też nie_release_linux.txt) program ma działać także przez rustc.
    release: bool,
}

fn cases() -> Vec<Case> {
    let mut names: Vec<String> = fs::read_dir(tests().join(GROUP))
        .unwrap()
        .map(|e| e.unwrap())
        .filter(|e| e.path().join("sowa.toml").is_file())
        .map(|e| e.file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert!(!names.is_empty(), "{}: brak programów", GROUP);
    names
        .into_iter()
        .map(|name| {
            let at = tests().join(GROUP).join(&name);
            let bytes = |f: &str| fs::read(at.join(f)).unwrap_or_default();
            let text = |f: &str| String::from_utf8(bytes(f)).unwrap();
            Case {
                stdin: bytes("wejscie.txt"),
                args: text("argumenty.txt").split('\n').filter(|a| !a.is_empty()).map(String::from).collect(),
                fakes: text("fake.txt").split_whitespace().map(String::from).collect(),
                stdout: bytes("oczekiwane.txt"),
                stderr: text("blad.txt"),
                code: text("kod.txt").trim().parse().unwrap_or(0),
                release: !at.join("nie_release.txt").is_file() && !(cfg!(target_os = "linux") && at.join("nie_release_linux.txt").is_file()),
                name,
            }
        })
        .collect()
}

// Uruchamia z limitem czasu. Wyjścia idą do plików obok katalogu, więc program nie czeka na czytającego.
fn execute(mut c: Command, dir: &Path, stdin: &[u8]) -> Out {
    let file = |ext: &str| dir.with_extension(ext);
    fs::write(file("in"), stdin).unwrap();
    let to = |ext: &str| Stdio::from(File::create(file(ext)).unwrap());
    let mut p = c.current_dir(dir).stdin(File::open(file("in")).unwrap()).stdout(to("out")).stderr(to("err")).spawn().unwrap();
    let start = Instant::now();
    let status = loop {
        if let Some(s) = p.try_wait().unwrap() {
            break Some(s);
        }
        if start.elapsed() > LIMIT {
            let _ = p.kill();
            p.wait().unwrap();
            break None;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let stderr = String::from_utf8_lossy(&fs::read(file("err")).unwrap()).into_owned();
    let out = Out { code: status.and_then(|s| s.code()), stdout: fs::read(file("out")).unwrap(), stderr };
    for ext in ["in", "out", "err"] {
        fs::remove_file(file(ext)).unwrap();
    }
    out
}

// `sowa run` z opcją `how` na świeżej kopii projektu.
fn sowa_run(case: &Case, how: &str) -> Out {
    let dir = project(&format!("{}/{}", GROUP, case.name), how);
    let mut c = Command::new(SOWA);
    c.args(["run", how]);
    for f in &case.fakes {
        c.args(["--fake", f]);
    }
    c.arg(".").arg("--").args(&case.args);
    let out = execute(c, &dir, &case.stdin);
    fs::remove_dir_all(dir).unwrap();
    out
}

// Programy z obu `sowa build` (z nie_release.txt tylko z `--native`), każdy na świeżej kopii, bo poprzedni
// mógł zmienić pliki.
fn built(case: &Case) -> Vec<(&'static str, Out)> {
    let from = format!("{}/{}", GROUP, case.name);
    let home = project(&from, "build");
    let exes = if case.release {
        build(&home)
    } else if cfg!(sowa_native) {
        let o = sowa(&home, &["build", "--native"], b"");
        assert_eq!(o.code, Some(0), "{}: {}{}", case.name, o.text(), o.stderr);
        assert!(!o.stderr.contains("kompiluję przez rustc"), "{}: {}", case.name, o.stderr);
        vec![home.join(".sowa/app")]
    } else {
        vec![]
    };
    let all = exes
        .iter()
        .map(|exe| {
            let dir = project(&from, "praca");
            let mut c = Command::new(exe);
            c.args(&case.args);
            let out = execute(c, &dir, &case.stdin);
            fs::remove_dir_all(dir).unwrap();
            (if exe.ends_with("app_rs") { "sowa build" } else { "sowa build --native" }, out)
        })
        .collect();
    fs::remove_dir_all(home).unwrap();
    all
}

fn diff(case: &Case, how: &str, o: &Out) -> Option<String> {
    // Starsze wersje curl piszą „Couldn't”, nowsze „Could not”.
    let stderr = o.stderr.replace("Could not connect to server", "Couldn't connect to server");
    let same = o.code == Some(case.code) && o.stdout == case.stdout && stderr == case.stderr;
    let cut = |s: &str| s.chars().take(600).collect::<String>();
    (!same).then(|| {
        format!(
            "=== {} ({})\nkod: {:?}, oczekiwany {}\nstdout: {:?}\noczekiwany: {:?}\nstderr: {:?}\noczekiwany: {:?}",
            case.name,
            how,
            o.code,
            case.code,
            cut(&o.text()),
            cut(&String::from_utf8_lossy(&case.stdout)),
            cut(&o.stderr),
            cut(&case.stderr),
        )
    })
}

// Programy po kilka naraz; na końcu wszystkie różnice razem.
fn all(cases: &[Case], one: impl Fn(&Case) -> Vec<String> + Sync) {
    let (next, failed) = (AtomicUsize::new(0), Mutex::new(vec![]));
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some(case) = cases.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| one(case)));
                    let got = got.unwrap_or_else(|_| vec![format!("=== {}: panika testu (wyżej)", case.name)]);
                    failed.lock().unwrap().extend(got);
                }
            });
        }
    });
    let failed = failed.into_inner().unwrap();
    assert!(failed.is_empty(), "{} niezgodnych z {} programów:\n{}", failed.len(), cases.len(), failed.join("\n"));
}

// Gdy własny kompilator czegoś nie umie, wypisuje uwagę na stderr, więc wynik się nie zgadza.
#[cfg(sowa_native)]
#[test]
fn programy_przez_sowa_run() {
    all(&cases(), |c| diff(c, "sowa run --native", &sowa_run(c, "--native")).into_iter().collect());
}

// `sowa build` nie ma `--fake`, więc program z atrapą idzie przez `run --release`, tak jak w run.py.
#[test]
fn programy_przez_sowa_build() {
    all(&cases(), |c| {
        let runs = if c.fakes.is_empty() {
            built(c)
        } else if c.release {
            vec![("sowa run --release", sowa_run(c, "--release"))]
        } else {
            vec![]
        };
        runs.iter().filter_map(|(how, o)| diff(c, how, o)).collect()
    });
}

// WebAssembly ma 32-bitowe adresy, a runtime powstał dla 64-bitowych. Bez programów z atrapą i z zasobami,
// których tam nie ma. Programy z TOO_DEEP wchodzą w rekurencję głębiej, niż pozwala stos silnika JavaScriptu.
const TOO_DEEP: [&str; 2] = ["rekurencja_prawie_za_gleboka", "unie_dlugi_lancuch"];

#[test]
fn programy_przez_wasm() {
    if !has_wasm() {
        return;
    }
    // Runtime kompiluje się kilka sekund, więc robi to raz, a potem każdy projekt dostaje jego kopię.
    let first = project(&format!("{}/bajty", GROUP), "wasm-runtime");
    let o = sowa(&first, &["build", "--target", "wasm"], b"");
    assert_eq!(o.code, Some(0), "{}{}", o.text(), o.stderr);
    let lib = fs::read_dir(first.join(".sowa")).unwrap().map(|e| e.unwrap());
    let lib = lib.map(|e| e.file_name().into_string().unwrap()).find(|n| n.starts_with("rt-wasm-")).unwrap();
    let count = AtomicUsize::new(0);
    all(&cases(), |c| {
        if !c.release || !c.fakes.is_empty() || TOO_DEEP.contains(&c.name.as_str()) {
            return vec![];
        }
        let dir = project(&format!("{}/{}", GROUP, c.name), "wasm");
        let [from, to] = [&first, &dir].map(|d| d.join(".sowa").join(&lib));
        fs::create_dir_all(&to).unwrap();
        fs::copy(from.join("libsowa_rt.rlib"), to.join("libsowa_rt.rlib")).unwrap();
        let o = sowa(&dir, &["build", "--target", "wasm"], b"");
        let r = if o.code == Some(0) {
            count.fetch_add(1, Ordering::Relaxed);
            diff(c, "wasm", &execute(wasm(&dir, &c.args), &dir, &c.stdin)).into_iter().collect()
        } else if o.stderr.contains("WebAssembly") {
            vec![]
        } else {
            vec![format!("=== {}: {}", c.name, o.stderr)]
        };
        fs::remove_dir_all(dir).unwrap();
        r
    });
    fs::remove_dir_all(first).unwrap();
    assert!(count.into_inner() > 140);
}

// Gdy zmienna w lambdzie traci rodzaj znany z listy, każdy odczyt przepisuje całą listę: tu 20 s zamiast kilku milisekund.
#[cfg(sowa_native)]
#[test]
fn lista_z_map_nie_jest_przepisywana_przy_odczycie() {
    let case = cases().into_iter().find(|c| c.name == "listy_typ_po_map").unwrap();
    let dir = project(&format!("{}/{}", GROUP, case.name), "czas");
    let mut c = Command::new(SOWA);
    c.args(["run", "--native", "."]);
    let start = Instant::now();
    let out = execute(c, &dir, b"");
    let time = start.elapsed();
    fs::remove_dir_all(dir).unwrap();
    assert_eq!(diff(&case, "sowa run --native", &out), None);
    assert!(time < Duration::from_secs(5), "trwało {:?}", time);
}
