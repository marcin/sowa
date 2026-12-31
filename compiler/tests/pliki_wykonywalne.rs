// Uprawnienie ExecutableFiles i katalog wbudowany w program (`static` w Files) tam, gdzie nie wystarczają
// programy z natywny/: prawa plików, dowiązania, prawdziwe programy i duże pliki z dowolnymi bajtami.
mod wspolne;
use std::fs;
use std::io::Read;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use wspolne::*;

const TOML: &str = r#"[project]
name = "p"

[resources]
files = { type = "Files", dir = "." }
templates = { type = "Files", static = "impl/templates" }
output = { type = "ExecutableFiles", dir = "out" }
"#;
const MAIN: &str = "fn main(terminal: Terminal, files: Files, templates: Files, output: ExecutableFiles)\n";
// Argumenty: skąd, co, czym i dokąd. Bez argumentów program przedstawia się i czeka na koniec wejścia.
const CODE: &str = r#"  args = terminal.args()
  if len(args) < 4
    terminal.write("działa")
    terminal.write(terminal.read_line())
    return
  if at(args, 0) == "static"
    terminal.write(to_json(copy(templates, at(args, 1), at(args, 2), at(args, 3), files, output)))
  else
    terminal.write(to_json(copy(files, at(args, 1), at(args, 2), at(args, 3), files, output)))

fn copy(from: Files, path: String, how: String, to: String, files: Files, output: ExecutableFiles) -> FileSaved | FileError
  data = try from.read_bytes(path)
  if how == "files"
    return files.write_bytes(to, data)
  return output.write(to, data)
"#;

struct Test {
    p: PathBuf,
    // Interpreter i zbudowane programy.
    how: Vec<Option<PathBuf>>,
}

impl Test {
    fn new() -> Test {
        let code = format!("{}{}", MAIN, CODE);
        let p = files("wykonywalne", &[("sowa.toml", TOML), ("src/main.sowa", MAIN), ("impl/main.impl.sowa", &code), ("docs/README.md", "# P\n")]);
        let mut r = Rng(7);
        fs::create_dir(p.join("impl/templates")).unwrap();
        fs::write(p.join("impl/templates/big.bin"), (0..2 << 20).map(|_| r.next() as u8).collect::<Vec<_>>()).unwrap();
        fs::create_dir(p.join("out")).unwrap();
        let how = [None].into_iter().chain(build(&p).into_iter().map(Some)).collect();
        Test { p, how }
    }

    // Uruchamia z umask 077: prawa zapisanego programu nie zależą od ustawień użytkownika.
    fn run(&self, exe: &Option<PathBuf>, args: &[&str]) -> String {
        let mut c = Command::new("sh");
        c.current_dir(&self.p).args(["-c", "umask 077; exec \"$@\"", "sh"]);
        match exe {
            Some(exe) => c.arg(exe),
            None => c.args([env!("CARGO_BIN_EXE_sowa"), "run", ".", "--"]),
        };
        c.args(args);
        let o = run(c, b"");
        assert_eq!((o.code, o.stderr.as_str()), (Some(0), ""), "{:?} {:?}", exe, args);
        o.text()
    }

    fn out(&self, name: &str) -> PathBuf {
        self.p.join("out").join(name)
    }
}

fn mode(p: &Path) -> u32 {
    p.metadata().unwrap().permissions().mode() & 0o777
}

fn names(p: &Path) -> Vec<String> {
    let mut all: Vec<String> = fs::read_dir(p).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    all.sort();
    all
}

#[test]
fn zapis_programu() {
    let t = Test::new();
    let (saved, refused) = ("\"FileSaved\"", "\"FileRefused\"");
    let exes: Vec<String> = EXES.iter().map(|e| format!(".sowa/{}", e)).collect();
    for how in &t.how {
        fs::remove_dir_all(t.p.join("out")).unwrap();
        fs::create_dir_all(t.p.join("out/dir")).unwrap();
        let output = |from: &str, to: &str| t.run(how, &["files", from, "output", to]);

        // Prawdziwy program działa po każdym zapisie pod tą samą nazwą, choć poprzedni jeszcze pracuje.
        // Gdyby zapis zmieniał plik w miejscu, macOS zabiłby tu nowy program (zły podpis).
        let mut old: Option<Child> = None;
        for from in exes.iter().chain(&exes) {
            assert_eq!(output(from, "app"), saved);
            assert_eq!(fs::read(t.out("app")).unwrap(), fs::read(t.p.join(from)).unwrap());
            assert_eq!((mode(&t.out("app")), names(&t.p.join("out"))), (0o755, vec!["app".to_string(), "dir".into()]));
            assert_eq!(t.run(&Some(t.out("app")), &[]), "działa", "{:?}", how);
            let mut new = Command::new(t.out("app")).current_dir(&t.p).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
            new.stdout.as_mut().unwrap().read_exact(&mut [0]).unwrap();
            for done in [old.replace(new)].into_iter().flatten() {
                assert!(done.wait_with_output().unwrap().status.success());
            }
        }
        assert!(old.unwrap().wait_with_output().unwrap().status.success());

        // Files nie nadaje praw wykonywania, ale nadpisany program zachowuje swoje.
        assert_eq!(t.run(how, &["files", "sowa.toml", "files", "out/new"]), saved);
        assert_eq!(t.run(how, &["files", "sowa.toml", "files", "out/app"]), saved);
        assert_eq!((mode(&t.out("new")), mode(&t.out("app"))), (0o600, 0o755));
        assert_eq!(output("sowa.toml", "new"), saved);
        assert_eq!(mode(&t.out("new")), 0o755);

        // Dowiązanie działa tylko wtedy, gdy prowadzi do środka katalogu, i zostaje dowiązaniem.
        let _ = fs::remove_dir_all(t.p.join("outside"));
        fs::create_dir(t.p.join("outside")).unwrap();
        fs::write(t.p.join("outside/old"), "old").unwrap();
        for (link, to) in [("inside", "dir/app"), ("file", "../outside/old"), ("folder", "../outside"), ("nowhere", "../outside/new")] {
            symlink(to, t.out(link)).unwrap();
        }
        fs::write(t.out("dir/app"), "").unwrap();
        assert_eq!(output("sowa.toml", "inside"), saved);
        assert!(t.out("inside").symlink_metadata().unwrap().is_symlink());
        assert_eq!(fs::read_to_string(t.out("dir/app")).unwrap(), TOML);
        for to in ["file", "folder/new", "folder", "nowhere", "../outside/new", "../app", "", "."] {
            assert_eq!(output("sowa.toml", to), refused, "{:?}: {}", how, to);
        }
        assert_eq!((names(&t.p.join("outside")), fs::read_to_string(t.p.join("outside/old")).unwrap()), (vec!["old".into()], "old".into()));

        // Nieudany zapis nie zostawia pliku tymczasowego ani nie zmienia starego programu.
        if cfg!(target_os = "macos") {
            let lock = |flag: &str| assert!(Command::new("chflags").arg(flag).arg(t.out("app")).status().unwrap().success());
            let before = names(&t.p.join("out"));
            lock("uchg");
            assert_eq!(output(&exes[0], "app"), refused);
            lock("nouchg");
            assert_eq!(names(&t.p.join("out")), before);
            assert_eq!(fs::read_to_string(t.out("app")).unwrap(), TOML);
        }

        // Zbudowany program ma pliki ze `static` w sobie, więc działa bez katalogu projektu.
        let big = t.p.join("impl/templates/big.bin");
        let want = fs::read(&big).unwrap();
        if how.is_some() {
            fs::rename(&big, t.p.join("big.bin")).unwrap();
        }
        assert_eq!(t.run(how, &["static", "big.bin", "output", "big"]), saved);
        if how.is_some() {
            fs::rename(t.p.join("big.bin"), &big).unwrap();
        }
        assert!(fs::read(t.out("big")).unwrap() == want, "{:?}: inne bajty", how);
    }
    fs::remove_dir_all(&t.p).unwrap();
}

// W testach katalog z `static` jest ten sam co w programie, a zapisany program zostaje w pamięci.
#[test]
fn w_sowa_test() {
    let test = "\n[resources.test]\ntemplates = { type = \"Files\", static = \"impl/templates\" }\noutput = { type = \"ExecutableFiles\", dir = \"memory\" }\n";
    let toml = format!("[project]\nname = \"p\"\n\n[resources]\ntemplates = {{ type = \"Files\", static = \"impl/templates\" }}\noutput = {{ type = \"ExecutableFiles\", dir = \"out\" }}\n{}", test);
    let src = "fn main(templates: Files, output: ExecutableFiles)\n\nfn install(name: String, templates: Files, output: ExecutableFiles) -> FileSaved | FileError\n  example\n    install(\"app\", templates, output) == FileSaved\n    install(\"../app\", templates, output) == FileRefused\n    templates.read(\"app\") == \"kod\"\n    templates.write(\"app\", \"x\") == FileRefused\n";
    let code = "fn main(templates: Files, output: ExecutableFiles)\n  match install(\"app\", templates, output)\n    _ => return\n\nfn install(name: String, templates: Files, output: ExecutableFiles) -> FileSaved | FileError\n  return output.write(name, try templates.read_bytes(\"app\"))\n";
    let all = [("sowa.toml", &*toml), ("src/main.sowa", src), ("impl/main.impl.sowa", code), ("impl/templates/app", "kod"), ("docs/README.md", "# P\n")];
    let p = files("wykonywalne-test", &all);
    for args in [&["test"][..], &["test", "--release"]] {
        let o = sowa(&p, args, b"");
        assert_eq!(o.code, Some(0), "{:?}: {}{}", args, o.text(), o.stderr);
        assert!(!p.join("out").exists() && !p.join("memory").exists());
    }
    fs::remove_dir_all(p).unwrap();
}
