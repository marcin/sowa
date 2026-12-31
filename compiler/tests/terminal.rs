// Uprawnienie Terminal i argumenty programu: od razu (vm.rs) i przez rustc to samo wyjście, te same
// komunikaty i ten sam kod wyjścia. Oczekiwane wyjścia są tu wpisane, bo wspólny błąd w runtime.rs
// dawałby w obu wykonaniach to samo.
mod wspolne;
use std::io::{Read, Write};
use std::os::fd::FromRawFd;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;
use wspolne::*;

const EXE: &str = env!("CARGO_BIN_EXE_sowa");

// Kopia projektu terminal/ i zbudowane z niej programy.
fn built(name: &str) -> (PathBuf, Vec<PathBuf>) {
    let dir = project("terminal", name);
    let exes = build(&dir);
    (dir, exes)
}

// Polecenia, które mają zrobić to samo: `sowa run KATALOG -- PROG` (pierwsze), to samo z `--native` i zbudowane programy.
fn both(dir: &Path, exes: &[PathBuf], prog: &[&str]) -> Vec<Command> {
    let mut all = vec![];
    for args in RUNS {
        let mut c = Command::new(EXE);
        c.args(*args).arg(dir).arg("--").args(prog);
        all.push(c);
    }
    for exe in exes {
        let mut c = Command::new(exe);
        c.args(prog).current_dir(dir);
        all.push(c);
    }
    all
}

fn check(dir: &Path, exes: &[PathBuf], prog: &[&str], input: &[u8], code: i32, stdout: &[u8], stderr: &str) {
    let what = format!("{:?}, wejście {:?}", prog, String::from_utf8_lossy(&input[..input.len().min(60)]));
    let mut all = both(dir, exes, prog).into_iter().map(|c| run(c, input));
    let vm = all.next().unwrap();
    for built in all {
        same(&what, &vm, &built);
    }
    assert_eq!(bare(&vm.stderr), stderr, "{}: stderr", what);
    assert!(vm.stdout == stdout, "{}: stdout {:?}", what, vm.text().chars().take(300).collect::<String>());
    assert_eq!(vm.code, Some(code), "{}: kod", what);
}

#[test]
fn program_daje_to_samo_co_przez_rustc() {
    let (dir, exes) = built("program");
    let ok = |prog: &[&str], input: &[u8], stdout: &str| check(&dir, &exes, prog, input, 0, stdout.as_bytes(), "");
    let err = |prog: &[&str], input: &[u8], stdout: &str, msg: &str| {
        check(&dir, &exes, prog, input, 1, stdout.as_bytes(), &format!("błąd programu: {}\n", msg))
    };

    // Argumenty: spacje, pusty, cudzysłowy i opcje sowa po `--` dochodzą bez zmian.
    ok(&["args"], b"", "[\"args\"]\n");
    ok(&["args", "dwa słowa", "", "--release", "--watch", "--", "-x", "#\"\\"], b"", "[\"args\",\"dwa słowa\",\"\",\"--release\",\"--watch\",\"--\",\"-x\",\"#\\\"\\\\\"]\n");
    ok(&["--fake"], b"", "nie znam: --fake\n");

    // Wiersze: bez \r\n na końcu, bez dodatkowego pustego wiersza, ostatni może nie mieć \n.
    for (input, lines) in [
        ("", vec![]),
        ("\n", vec![""]),
        ("\n\n", vec!["", ""]),
        ("a", vec!["a"]),
        ("a\n", vec!["a"]),
        ("a\r\nb\r\n", vec!["a", "b"]),
        ("a\r\nb", vec!["a", "b"]),
        ("a\rb\r\r\n", vec!["a\rb\r"]),
        ("a\r\nb\r", vec!["a", "b\r"]),
        ("ż ó\n\n\u{1f600}\t\n", vec!["ż ó", "", "\u{1f600}\t"]),
    ] {
        let copy: String = lines.iter().enumerate().map(|(i, l)| format!("{}:{}|\n", i + 1, l)).collect();
        ok(&["copy"], input.as_bytes(), &(copy + "koniec\n"));
        let list: Vec<String> = lines.iter().map(|l| format!("\"{}\"", l.replace('\r', "\\r").replace('\t', "\\t"))).collect();
        ok(&["all"], input.as_bytes(), &format!("[{}]\n", list.join(",")));
    }
    ok(&["text"], b"a\r\nb", "\"a\\r\\nb\"\n");
    ok(&["text"], b"", "\"\"\n");

    // Pętla po wierszach zabiera całe wejście, tak jak lista, a wszystkie Terminal mają jedno wejście.
    ok(&["used"], b"1\n2\n3\n4", "[\"1\",\"2\",\"0\",\"\"]\n");
    ok(&["used"], b"1\n", "[\"1\",\"\",\"0\",\"\"]\n");
    ok(&["shared"], b"q\nw", "[\"q\",\"w\"]\"\"[\"shared\"]\n");

    // read_line: jeden wiersz, a po końcu wejścia pusty tekst. Reszta zostaje dla lines.
    for (input, out) in [
        ("", "[\"\",\"\",\"\"]\n"),
        ("a", "[\"a\",\"\",\"\"]\n"),
        ("a\r\n\nb\nc", "[\"a\",\"\",\"b\",\"c\",\"\"]\n"),
        ("a\rb\r\nż\r", "[\"a\\rb\",\"ż\\r\",\"\"]\n"),
    ] {
        ok(&["head"], input.as_bytes(), out);
    }

    // return i try w środku pętli.
    ok(&["sum"], b"1\n2\n3", "6\n");
    ok(&["sum"], b"1\nx\n3", "to nie liczba\n");

    // Bajty przechodzą w obie strony bez zmian; tekst spoza UTF-8 to błąd programu.
    let bytes: Vec<u8> = (0..=255).chain([b'\r', b'\n', 0xff]).collect();
    check(&dir, &exes, &["echo"], &bytes, 0, &bytes, "");
    ok(&["hex"], b"x\xff\0y", "78ff0079\n");
    ok(&["hex"], b"", "\n");
    let hint = "nie jest tekstem UTF-8 (surowe bajty daje read_bytes)";
    err(&["text"], b"x\xff", "", &format!("terminal.read: wejście {}", hint));
    err(&["all"], b"a\nb\nx\xff\n", "", &format!("terminal.lines: wiersz 3 {}", hint));
    err(&["copy"], b"a\n\xc5\nb\n", "1:a|\n", &format!("terminal.lines: wiersz 2 {}", hint));

    err(&["head"], b"a\n\xff\n", "", &format!("terminal.read_line: wiersz 2 {}", hint));
    err(&["head"], b"a\nb\n\xff\n", "", &format!("terminal.lines: wiersz 3 {}", hint));

    // Tekst, bajty i wyjście błędów na przemian.
    check(&dir, &exes, &["mix"], b"", 0, &[b"a\xff\0\nb", "żc\nd".as_bytes()].concat(), "błąd 1\nbłąd 2");
    let mut many = vec![];
    for i in 0..20000 {
        many.extend(format!("{},", i).bytes());
        if i % 7 == 0 {
            many.extend([(i % 256) as u8, b'\n']);
        }
    }
    check(&dir, &exes, &["many"], b"", 0, &many, "");

    // exit wypisuje to, co program zapisał wcześniej, i niczego po nim nie robi.
    check(&dir, &exes, &["exit", "0"], b"", 0, b"przed", "");
    check(&dir, &exes, &["exit", "255"], b"", 255, b"przed", "");
    err(&["exit", "256"], b"", "przed", "terminal.exit: kod 256 jest poza zakresem 0..255");
    err(&["exit", "-1"], b"", "przed", "terminal.exit: kod -1 jest poza zakresem 0..255");
    err(&["crash"], b"", "przed", "dzielenie przez zero");

    // Bez argumentów (`sowa run KATALOG`), a --release przekazuje je dalej tak samo.
    let none = sowa(&dir, &["run"], b"");
    assert_eq!((none.code, none.text().as_str()), (Some(0), "bez argumentów\n"));
    same("bez argumentów", &none, &sowa(&dir, &["run", "--release"], b""));
    let prog = ["args", "a b", "", "--release"];
    same("--release z argumentami", &sowa_args(&dir, &["run"], &prog, b""), &sowa_args(&dir, &["run", "--release"], &prog, b""));
    same("--release: kod wyjścia", &sowa_args(&dir, &["run"], &["exit", "7"], b""), &sowa_args(&dir, &["run", "--release"], &["exit", "7"], b""));

    // --fake bierze argumenty i wejście z [resources.test].
    let fake = sowa_args(&dir, &["run", "--fake", "terminal"], &["args"], b"x");
    assert_eq!((fake.code, fake.text().as_str()), (Some(0), "nie znam: dane.txt\n"), "{}", fake.stderr);
    same("--fake terminal", &fake, &sowa_args(&dir, &["run", "--release", "--fake", "terminal"], &["args"], b"x"));
    std::fs::remove_dir_all(dir).unwrap();
}

// Granice wierszy w każdym miejscu bufora czytnika i wiersze dłuższe od niego.
#[test]
fn dlugie_wejscie_dzieli_sie_na_te_same_wiersze() {
    let (dir, exes) = built("dlugie");
    let mut x: u64 = 7;
    let mut rnd = |n: u64| {
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (x >> 33) % n
    };
    for (count, longest) in [(60000, 12), (3000, 700), (12, 400_000), (1, 1_000_000)] {
        let (mut input, mut copy) = (String::new(), String::new());
        for i in 1..=count {
            let line: String = (0..rnd(longest)).map(|_| ["a", "ż", " ", "\r", "\u{1f600}"][rnd(5) as usize]).collect();
            let line = line.trim_end_matches('\r');
            input += line;
            input += ["\n", "\r\n"][rnd(2) as usize];
            copy += &format!("{}:{}|\n", i, line);
        }
        check(&dir, &exes, &["copy"], input.as_bytes(), 0, (copy + "koniec\n").as_bytes(), "");
        check(&dir, &exes, &["echo"], input.as_bytes(), 0, input.as_bytes(), "");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Zabija program, gdy test się nie uda, żeby nie został w tle.
struct Kill(Child);
impl Drop for Kill {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

// Czyta z programu dokładnie tyle bajtów, ile ma `want`; program, który czeka na koniec wejścia, nic by nie dał.
fn expect<R: Read + Send + 'static>(out: R, want: &str) -> R {
    let (tx, rx) = std::sync::mpsc::channel();
    let n = want.len();
    std::thread::spawn(move || {
        let (mut out, mut got) = (out, vec![0; n]);
        let r = out.read_exact(&mut got);
        let _ = tx.send((out, got, r.is_ok()));
    });
    let (out, got, ok) = rx.recv_timeout(Duration::from_secs(120)).expect("program nie odpowiedział");
    assert!(ok && got == want.as_bytes(), "oczekiwano {:?}, jest {:?}", want, String::from_utf8_lossy(&got));
    out
}

// Projekt wiersze/: pętla czytająca plik po jednym wierszu daje to samo co pętla po gotowej liście
// (zagnieżdżona, z return, try, match, w lambdzie, z plikiem zmienianym i usuwanym w środku).
#[test]
fn petla_po_wierszach_daje_to_samo_co_po_liscie() {
    let dir = project("wiersze", "petla");
    for (name, text) in [
        ("a.txt", "a\nbb\nccc\na\n".as_bytes()),
        ("b.txt", "a\r\nzażółć\n\nstop\nb".as_bytes()),
        ("pusty.txt", b""),
        ("zly.txt", b"x\ny\n\xff\nz\n"),
    ] {
        std::fs::create_dir_all(dir.join("dane")).unwrap();
        std::fs::write(dir.join("dane").join(name), text).unwrap();
    }
    let exes = build(&dir);
    let names = ["a.txt", "b.txt", "pusty.txt", "nie-ma.txt", "../x"];
    let mut all = both(&dir, &exes, &names).into_iter().map(|c| run(c, b""));
    let vm = all.next().unwrap();
    for built in all {
        same("wiersze", &vm, &built);
    }
    assert_eq!((vm.code, vm.stderr.as_str()), (Some(0), ""));
    let text = vm.text();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2 * names.len(), "{}", text);
    for (pair, name) in lines.chunks(2).zip(names) {
        assert_eq!(pair[0], pair[1], "{}: pętla po wierszach i po liście", name);
    }
    assert!(lines[0].starts_with("[1,2,3,1] ; 6 ; [\"1abbccca\",\"2abbccca\"] ; "), "{}", lines[0]);
    check(&dir, &exes, &["zly.txt"], b"", 1, b"", "błąd programu: files.lines(zly.txt): wiersz 3 nie jest tekstem UTF-8 (surowe bajty daje read_bytes)\n");
    std::fs::remove_dir_all(dir).unwrap();
}

// Rozmowa z programem: odpowiedź na wiersz przychodzi, zanim pojawi się następny.
#[test]
fn petla_po_wierszach_nie_czeka_na_koniec_wejscia() {
    let (dir, exes) = built("rozmowa");
    for mut c in both(&dir, &exes, &["copy"]) {
        let mut p = Kill(c.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap());
        let (mut to, mut from) = (p.0.stdin.take().unwrap(), p.0.stdout.take().unwrap());
        for (send, want) in [("raz\n", "1:raz|\n"), ("dwa\r\ntrzy\r", "2:dwa|\n"), ("\n\n", "3:trzy|\n4:|\n"), ("cz", ""), ("tery\npi", "5:cztery|\n")] {
            to.write_all(send.as_bytes()).unwrap();
            to.flush().unwrap();
            from = expect(from, want);
        }
        drop(to);
        expect(from, "6:pi|\nkoniec\n");
        assert_eq!(p.0.wait().unwrap().code(), Some(0));
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Pytanie widać przed odpowiedzią, a program idzie dalej po jednym wierszu, bez końca wejścia.
#[test]
fn read_line_czeka_na_jeden_wiersz() {
    let (dir, exes) = built("pytanie");
    for mut c in both(&dir, &exes, &["ask"]) {
        let mut p = Kill(c.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap());
        let (mut to, mut from) = (p.0.stdin.take().unwrap(), p.0.stdout.take().unwrap());
        for (send, want) in [("", "Imię? "), ("An", ""), ("na\r\n", "Miasto? "), ("Łódź\n", "Anna z Łódź\n")] {
            to.write_all(send.as_bytes()).unwrap();
            to.flush().unwrap();
            from = expect(from, want);
        }
        assert_eq!(p.0.wait().unwrap().code(), Some(0));
        drop(to);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// `sowa run … | head -1`: program kończy się po cichu, a nie pisze dalej ani nie zgłasza błędu.
#[test]
fn zamkniete_wyjscie_konczy_program_po_cichu() {
    let (dir, exes) = built("zamkniete");
    let mut all = both(&dir, &exes, &["endless"]);
    let mut release = Command::new(EXE);
    release.args(["run", "--release"]).arg(&dir).args(["--", "endless"]);
    all.push(release);
    for mut c in all {
        let mut p = Kill(c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap());
        drop(expect(p.0.stdout.take().unwrap(), "w kółko\n"));
        let mut err = String::new();
        p.0.stderr.take().unwrap().read_to_string(&mut err).unwrap();
        assert_eq!((p.0.wait().unwrap().code(), err.as_str()), (Some(141), ""));
    }
    std::fs::remove_dir_all(dir).unwrap();
}

unsafe extern "C" {
    fn posix_openpt(flags: i32) -> i32;
    fn grantpt(fd: i32) -> i32;
    fn unlockpt(fd: i32) -> i32;
    fn ptsname(fd: i32) -> *const std::ffi::c_char;
}

// W oknie terminala wiersz widać od razu, choć program dalej liczy.
#[test]
fn w_oknie_terminala_wiersz_widac_od_razu() {
    let (dir, exes) = built("okno");
    for mut c in both(&dir, &exes, &["busy"]) {
        // Pseudoterminal: program pisze do `window`, a test czyta z `from`. Stała 2 to O_RDWR.
        let (from, window) = unsafe {
            let fd = posix_openpt(2);
            assert!(fd >= 0 && grantpt(fd) == 0 && unlockpt(fd) == 0);
            let path = std::ffi::CStr::from_ptr(ptsname(fd)).to_str().unwrap();
            (std::fs::File::from_raw_fd(fd), std::fs::File::options().read(true).write(true).open(path).unwrap())
        };
        let _p = Kill(c.stdin(Stdio::null()).stdout(window).spawn().unwrap());
        expect(from, "raz\r\ndwa 1\r\ntrzy\r\n");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Tekst z terminal.write stoi przed komunikatami serwera, choć wyjście ma bufor.
#[test]
fn serwer_wypisuje_tekst_programu_od_razu() {
    let dir = files(
        "terminal-serwer",
        &[
            ("sowa.toml", "[project]\nname = \"serwer\"\nsrc = \"src\"\nimpl = \"impl\"\ndocs = \"docs\"\n\n[resources]\nterm = { type = \"Terminal\" }\nweb = { type = \"Server\", listen = \"127.0.0.1:0\" }\n"),
            ("docs/README.md", "# Serwer\n"),
            ("src/main.sowa", "fn main(term: Terminal, web: Server)\n\ntype Response = Ok(body: String) | NotFound(body: String)\n\nfn answer(term: Terminal, req: HttpRequest) -> Response\n"),
            ("impl/main.impl.sowa", "fn main(term: Terminal, web: Server)\n  term.write(\"start\\n\")\n  web.serve(req => answer(term, req))\n\nfn answer(term: Terminal, req: HttpRequest) -> Response\n  term.write(\"pytanie \" + req.path + \"\\n\")\n  return Ok(body: \"tak\")\n"),
        ],
    );
    let exes = build(&dir);
    for mut c in both(&dir, &exes, &[]) {
        let mut p = Kill(c.stdin(Stdio::null()).stdout(Stdio::piped()).spawn().unwrap());
        let mut from = expect(p.0.stdout.take().unwrap(), "start\nSowa: serwer na http://127.0.0.1:");
        let port: String = from.by_ref().bytes().map(|b| b.unwrap() as char).take_while(|c| *c != '\n').collect();
        for path in ["/a", "/b"] {
            let mut web = std::net::TcpStream::connect(format!("127.0.0.1:{}", port)).unwrap();
            write!(web, "GET {} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n", path).unwrap();
            from = expect(from, &format!("pytanie {}\nGET {} → 200 (", path, path));
            let rest: String = from.by_ref().bytes().map(|b| b.unwrap() as char).take_while(|c| *c != '\n').collect();
            assert!(rest.ends_with(" ms)"), "{}", rest);
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Katalog zamiast pliku na wejściu: błąd odczytu bez treści z systemu, bo ta zależy od systemu.
#[test]
fn blad_odczytu_wejscia() {
    let (dir, exes) = built("odczyt");
    for (cmd, method) in [("text", "read"), ("hex", "read_bytes"), ("all", "lines"), ("copy", "lines")] {
        for mut c in both(&dir, &exes, &[cmd]) {
            let o = c.stdin(std::fs::File::open(&dir).unwrap()).output().unwrap();
            assert_eq!(bare(&String::from_utf8_lossy(&o.stderr)), format!("błąd programu: terminal.{}: błąd odczytu\n", method));
            assert_eq!((o.status.code(), o.stdout.as_slice()), (Some(1), &b""[..]));
        }
    }
    // Argument spoza UTF-8 po `--` psuje dopiero terminal.args(), a przed `--` to błąd wywołania sowa.
    let bad = std::ffi::OsStr::from_bytes(b"x\xff");
    for mut c in both(&dir, &exes, &["args"]) {
        let o = c.arg(bad).output().unwrap();
        assert_eq!(bare(&String::from_utf8_lossy(&o.stderr)), "błąd programu: terminal.args: argument 2 nie jest tekstem UTF-8\n");
        assert_eq!(o.status.code(), Some(1));
    }
    let o = Command::new(EXE).arg("run").arg(bad).output().unwrap();
    assert_eq!((o.status.code(), String::from_utf8_lossy(&o.stderr).as_ref()), (Some(2), "argument x\u{fffd} nie jest tekstem UTF-8\n"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn przyklady_z_args_i_input() {
    let dir = project("terminal", "testy");
    let fast = sowa(&dir, &["test"], b"wejscie prawdziwe");
    assert_eq!(fast.code, Some(0), "{}{}", fast.text(), fast.stderr);
    same("sowa test", &fast, &sowa(&dir, &["test", "--release"], b""));
    std::fs::remove_dir_all(dir).unwrap();
}

// W teście program niczego nie wypisuje, a exit nie kończy sowa test.
#[test]
fn wypisywanie_i_exit_w_tescie() {
    let dir = files(
        "terminal-exit",
        &[
            ("sowa.toml", "[project]\nname = \"wyjscie\"\nsrc = \"src\"\nimpl = \"impl\"\ndocs = \"docs\"\n\n[resources]\nterm = { type = \"Terminal\" }\n\n[resources.test]\nterm = { type = \"Terminal\", args = [\"3\"] }\n"),
            ("docs/README.md", "# Wyjście\n"),
            ("src/main.sowa", "fn main(term: Terminal)\n\nfn say(term: Terminal, s: String) -> Int\n  example say(term, \"cześć\") == 7\n\nfn leave(term: Terminal, code: Int) -> Int\n  example leave(term, 0) == 0\n  example leave(term, 300) == 300\n"),
            ("impl/main.impl.sowa", "fn main(term: Terminal)\n  term.write(to_string(say(term, \"x\")) + \"\\n\")\n  term.exit(leave(term, len(term.args())))\n\nfn say(term: Terminal, s: String) -> Int\n  term.write(s)\n  term.write_error(s)\n  term.write_bytes(to_bytes(s))\n  return len(to_bytes(s))\n\nfn leave(term: Terminal, code: Int) -> Int\n  term.exit(code)\n  return code\n"),
        ],
    );
    let fast = sowa(&dir, &["test"], b"");
    let out = fast.text();
    assert_eq!((fast.code, fast.stderr.as_str()), (Some(1), ""), "{}", out);
    assert!(!out.contains("cześć\n"), "{}", out);
    assert!(out.contains("terminal.exit(0) kończy program, a test ma dojść do końca"), "{}", out);
    assert!(out.contains("terminal.exit: kod 300 jest poza zakresem 0..255"), "{}", out);
    assert!(out.contains("2 z 3 testów nie przechodzi"), "{}", out);
    same("exit w teście", &fast, &sowa(&dir, &["test", "--release"], b""));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn bledne_wywolania_sowa() {
    let dir = project("terminal", "wywolania");
    let d = dir.to_str().unwrap();
    for (args, msg) in [
        (vec!["test", d, "--", "x"], "argumenty programu po -- działają tylko z sowa run"),
        (vec!["check", d, "--"], "argumenty programu po -- działają tylko z sowa run"),
        (vec!["run", d, "dane.txt"], "nieoczekiwany argument dane.txt (katalog projektu jest już podany; argumenty programu stoją po --: sowa run KATALOG -- dane.txt)"),
        (vec!["run", "--nie-ma", d], "--nie-ma"),
        (vec!["test", "--native", d], "--native działa z sowa run i sowa build"),
        (vec!["run", "--native", "--release", d], "--native działa z sowa run i sowa build"),
        (vec!["build", "--native", "--panic-abort", d], "--native działa z sowa run i sowa build"),
        #[cfg(not(sowa_native))]
        (vec!["run", "--native", d], "--native działa na razie tylko na macOS"),
    ] {
        let o = Command::new(EXE).args(&args).output().unwrap();
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(o.status.code() == Some(2) && err.contains(msg), "{:?}: {:?} {}", args, o.status.code(), err);
    }
    // Samo `--` to program bez argumentów, a katalog domyślny działa też z argumentami.
    let o = Command::new(EXE).current_dir(&dir).args(["run", "--"]).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&o.stdout), "bez argumentów\n");
    let o = Command::new(EXE).current_dir(&dir).args(["run", "--", "args", "."]).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&o.stdout), "[\"args\",\".\"]\n");
    std::fs::remove_dir_all(dir).unwrap();
}

// Pomyłka w args albo input nie może po cichu dać testu z pustym wejściem.
#[test]
fn pola_terminal_w_sowa_toml() {
    let dir = project("terminal", "pola");
    let toml = std::fs::read_to_string(dir.join("sowa.toml")).unwrap();
    let (real, test) = ("[resources]\nterminal = { type = \"Terminal\" }", "silent   = { type = \"Terminal\" }\nnumbers  = { type = \"Terminal\", input");
    assert!(toml.contains(real) && toml.contains(test));
    for (from, to, msg) in [
        (test, "silent = { type = \"Terminal\", args = \"a\" }\nnumbers  = { type = \"Terminal\", input", "silent: args musi być listą tekstów"),
        (test, "silent = { type = \"Terminal\", args = [\"a\", 1] }\nnumbers  = { type = \"Terminal\", input", "silent: args musi być listą tekstów"),
        (test, "silent = { type = \"Terminal\", input = 3 }\nnumbers  = { type = \"Terminal\", input", "silent: input musi być tekstem"),
        (test, "silent = { type = \"Terminal\", stdin = \"a\" }\nnumbers  = { type = \"Terminal\", input", "silent: stdin nie jest polem Terminal"),
        (real, "[resources]\nterminal = { type = \"Terminal\", args = [\"a\"] }", "[resources] terminal: args działa tylko w [resources.test]"),
        (real, "[resources]\nterminal = { type = \"Terminal\", input = \"a\" }", "[resources] terminal: input działa tylko w [resources.test]"),
    ] {
        std::fs::write(dir.join("sowa.toml"), toml.replace(from, to)).unwrap();
        let o = sowa(&dir, &["check"], b"");
        let all = o.text() + &o.stderr;
        assert!(o.code == Some(1) && all.contains(msg) && all.contains("1 błąd"), "{}: {:?} {}", to, o.code, all);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn bledne_wywolania_metod() {
    let dir = files(
        "terminal-metody",
        &[
            ("sowa.toml", "[project]\nname = \"metody\"\nsrc = \"src\"\nimpl = \"impl\"\ndocs = \"docs\"\n\n[resources]\nterm = { type = \"Terminal\" }\n"),
            ("docs/README.md", "# Metody\n"),
            ("src/main.sowa", "fn main(term: Terminal)\n"),
        ],
    );
    for (line, msg) in [
        ("a = term.args", "args to metoda Terminal, a wywołanie ma nawiasy: term.args()"),
        ("a = term.argv", "term (Terminal) nie ma pola argv"),
        ("term.println(\"a\")", "term (Terminal) nie ma metody println; dostępne: args, read, read_line, lines, read_bytes, chunks, write, write_bytes, write_error, exit"),
        ("a = term.lines(1)", "Terminal.lines bierze 0 argumentów, a dostaje 1"),
        ("a = term.read_line(\"imię\")", "Terminal.read_line bierze 0 argumentów, a dostaje 1"),
        ("term.exit()", "Terminal.exit bierze 1 argument, a dostaje 0"),
        ("term.exit(\"1\")", "Terminal.exit bierze Int, a dostaje String"),
        ("term.write(1)", "Terminal.write bierze String, a dostaje Int"),
        ("term.write_error([\"a\"])", "Terminal.write_error bierze String, a dostaje List"),
        ("term.write_bytes(\"a\")", "Terminal.write_bytes bierze Bytes, a dostaje String"),
        ("term.write(s: \"a\")", "Terminal.write nie ma parametru s; parametry: text"),
        ("a = term.write(\"a\")", "Terminal.write nie ma wyniku, więc nie ma czego przypisać do a"),
    ] {
        let text = format!("fn main(term: Terminal)\n  {}\n", line);
        std::fs::create_dir_all(dir.join("impl")).unwrap();
        std::fs::write(dir.join("impl/main.impl.sowa"), text).unwrap();
        let o = sowa(&dir, &["check"], b"");
        let all = o.text() + &o.stderr;
        assert!(o.code == Some(1) && all.contains(&format!("błąd: impl/main.impl.sowa:2: {}\n", msg)) && all.contains("metody: 1 błąd\n"), "{}: {:?} {}", line, o.code, all);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// `--watch` przed `--` włącza śledzenie, a po nim jest argumentem programu.
#[test]
fn watch_przekazuje_argumenty() {
    let dir = project("terminal", "watch");
    let mut c = Command::new(EXE);
    c.args(["run", "--watch"]).arg(&dir).args(["--", "args", "--watch", "a b", ""]);
    let mut p = Kill(c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap());
    let from = expect(p.0.stdout.take().unwrap(), "[\"args\",\"--watch\",\"a b\",\"\"]\n");
    drop((p, from));
    std::fs::remove_dir_all(dir).unwrap();
}
