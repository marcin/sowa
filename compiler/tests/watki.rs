// threads.map: wyniki w kolejności listy, takie same w każdym silniku i przy każdej liczbie wątków. Lambda, która
// tylko liczy, pracuje w kilku wątkach, a lambda z Http wysyła kilka zapytań naraz.
mod wspolne;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Barrier};
use wspolne::*;

#[path = "wspolne/watki.rs"]
mod projekt;
use projekt::*;

const THREADS: [&str; 5] = ["1", "2", "7", "20", "test"];

// Wynik z `sowa run`; takie same mają dać `--native` i program z rustc przy każdej liczbie wątków.
fn same(dir: &Path) -> Out {
    let plain = sowa(dir, &["run"], b"");
    for (exe, name) in build(dir).iter().zip(EXES) {
        for n in if *name == "app_rs" { &THREADS[..] } else { &["0"] } {
            let mut c = Command::new(exe);
            c.env("SOWA_THREADS", n);
            wspolne::same(&format!("{name}, SOWA_THREADS={n}"), &plain, &run(c, b""));
        }
    }
    plain
}

fn code(dir: &Path) -> String {
    let all = fs::read_dir(dir.join(".sowa/app_rs.d")).unwrap().map(|e| e.unwrap().path());
    all.filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("f_")).map(|p| fs::read_to_string(p).unwrap()).collect()
}

fn program(name: &str, body: &str) -> std::path::PathBuf {
    const MAIN: &str = "fn main(terminal: Terminal, threads: Threads)\n";
    const POINT: &str = "type Point\n  name: String\n  size: Int\n\n";
    let toml = format!("[project]\nname = \"{name}\"\n");
    files(name, &[("sowa.toml", &toml), ("src/main.sowa", &format!("{POINT}{MAIN}")), ("impl/main.impl.sowa", &format!("{MAIN}{body}"))])
}

#[test]
fn liczenie_w_kilku_watkach() {
    let dir = program(
        "watki-liczenie",
        r#"  factor = 3
  terminal.write(join(threads.map(upto(5000), n => to_string(steps(n) * factor)), " ") + "\n")
  // Lista tekstów, lista rekordów, lista list, pusta lista i jeden element.
  words = threads.map(upto(300), n => "nr " + to_string(n))
  terminal.write(join(threads.map(words, w => upper(w) + "!"), ",") + "\n")
  points = threads.map(words, w => Point(name: w, size: len(w)))
  terminal.write(join(threads.map(points, p => p.name + ":" + to_string(p.size)), ",") + "\n")
  rows = threads.map(upto(40), n => upto(n))
  terminal.write(to_string(sum(threads.map(rows, r => sum(r)))) + "\n")
  terminal.write(to_string(len(threads.map(upto(0), n => n))) + "\n")
  terminal.write(to_string(threads.map(upto(1), n => n + 1)) + "\n")
  terminal.write(to_string(sum(twice(upto(1000), threads))) + "\n")

fn twice(list: List<Int>, threads: Threads) -> List<Int>
  half = threads.map(list, n => n * 2)
  return threads.map(half, n => steps(n + 1))

fn steps(n: Int) -> Int
  if n == 1
    return 0
  if n % 2 == 0
    return steps(floor(n / 2)) + 1
  return steps(3 * n + 1) + 1

fn upto(n: Int) -> List<Int>
  var out = []
  var i = 1
  while i <= n
    out = out + [i]
    i = i + 1
  return out
"#,
    );
    let out = same(&dir);
    assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
    assert!(out.text().starts_with("0 3 21 6 15 "), "{}", out.text());
    // Bez tego test mógłby przechodzić, choć nic nie liczy się w wątkach.
    assert!(code(&dir).contains("par::map("));
    fs::remove_dir_all(dir).unwrap();
}

// Błąd ma być ten z najwcześniejszego elementu, choć inne wątki trafiają na swoje wcześniej. Rekurencja głębsza
// niż stos wątku liczy się w wątku programu.
#[test]
fn blad_i_gleboka_rekurencja() {
    const REST: &str = r#"
fn deep(n: Int) -> Int
  if n == 0
    return 0
  return 1 + deep(n - 1)

fn part(n: Int) -> Int
  if n > 700
    return at([1, 2], n)
  return n

fn upto(n: Int) -> List<Int>
  var out = []
  var i = 1
  while i <= n
    out = out + [i]
    i = i + 1
  return out
"#;
    let dir = program("watki-gleboko", &format!("  terminal.write(to_string(sum(threads.map(upto(64), n => deep((n * 7919) % 60000)))) + \"\\n\")\n{REST}"));
    assert_eq!(same(&dir).code, Some(0));
    fs::remove_dir_all(dir).unwrap();
    let dir = program("watki-blad", &format!("  terminal.write(\"start\\n\")\n  terminal.write(to_string(sum(threads.map(upto(1000), n => part(n)))) + \"\\n\")\n{REST}"));
    let out = same(&dir);
    assert_eq!((out.code, out.text()), (Some(1), "start\n".into()));
    assert!(out.stderr.contains("701"), "{}", out.stderr);
    fs::remove_dir_all(dir).unwrap();
}

const UPTO: &str = r#"
fn upto(n: Int) -> List<Int>
  var out = []
  var i = 1
  while i <= n
    out = out + [i]
    i = i + 1
  return out
"#;

// Gdy elementów jest mniej niż wątków, dzielą się pętle w lambdzie: w funkcji, którą woła, i napisane wprost.
#[test]
fn malo_elementow_z_dlugimi_petlami() {
    let code_of = |name: &str, body: &str, failing: bool| {
        let dir = program(name, &format!("{body}{UPTO}"));
        let out = same(&dir);
        assert_eq!(out.code == Some(0), !failing, "{}{}", out.text(), out.stderr);
        let code = code(&dir);
        fs::remove_dir_all(dir).unwrap();
        code
    };
    const FNS: &str = r#"
fn odd(n: Int, most: Int) -> Int
  var sum = 0
  var i = 0
  while i < most
    if steps(i + n) > 8
      sum = sum + 1
    i = i + 1
  return sum

fn steps(n: Int) -> Int
  if n > 20100
    return at([1, 2], n)
  var left = n
  var count = 0
  while left > 1
    left = floor(left / 2)
    count = count + 1
  return count
"#;
    let direct = r#"  sums = threads.map([1, 2, 3], k =>
    var sum = 0
    var i = 0
    while i < 20000
      if steps(i + k) > 8
        sum = sum + 1
      i = i + 1
    if sum == 7
      return 0
    return sum
  )
  terminal.write(to_string(sums) + "\n")
"#;
    for (name, body, failing) in [
        ("watki-malo", "  terminal.write(to_string(threads.map([1, 2, 3], n => odd(n, 20000))) + \"\\n\")\n", false),
        ("watki-malo-blad", "  terminal.write(to_string(threads.map([1, 200, 300], n => odd(n, 20000))) + \"\\n\")\n", true),
        ("watki-malo-wprost", direct, false),
    ] {
        let code = code_of(name, &format!("{body}{FNS}"), failing);
        assert!(code.contains(".len(), true, "), "{name}");
        assert!(code.contains("par::each("), "{name}");
    }
    // Bez pętli w lambdzie od razu pracują wątki.
    let code = code_of("watki-malo-bez-petli", "  terminal.write(to_string(threads.map([1, 2, 3], n => n * 2)) + \"\\n\")\n", false);
    assert!(code.contains(".len(), false, "));
}

// sqrt i floor działają w wątkach, także gdy kończą się błędem.
#[test]
fn pierwiastek_w_watkach() {
    let body = |least: i64| {
        format!("  terminal.write(join(threads.map(upto(400), n => to_string(floor(sqrt(to_float(n - {least})) * 1000.0))), \" \") + \"\\n\")\n{UPTO}")
    };
    for (name, least, code_want) in [("watki-sqrt", 1, 0), ("watki-sqrt-blad", 50, 1)] {
        let dir = program(name, &body(least));
        assert_eq!(same(&dir).code, Some(code_want));
        assert!(code(&dir).contains("par::map("));
        fs::remove_dir_all(dir).unwrap();
    }
}

// O wątki poprosił program, więc gdy ich nie będzie, `sowa build` mówi to sam, z miejscem i powodem.
#[test]
fn ostrzezenie_o_liczeniu_po_kolei() {
    let body = r#"  xs = upto(20)
  a = threads.map(xs, n => rank(n))
  b = threads.map(xs, n => len(to_hex(to_bytes(to_string(n)))))
  c = threads.map(xs, n => count(n))
  d = threads.map(xs, n => n + 1)
  terminal.write(to_string(sum(a) + sum(b) + sum(c) + sum(d)) + "\n")

fn rank(n: Int) -> Int
  return at(sort_by([n, 3, 5], x => 0 - x), 0)

fn count(n: Int) -> Int
  m = put(empty_map(), n, n)
  return len(keys(m))
"#;
    let dir = program("watki-uwagi", &format!("{body}{UPTO}"));
    let out = sowa(&dir, &["build"], b"");
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    let want = [(3, "sort_by (w funkcji rank)"), (4, "to_hex"), (5, "Map (w funkcji count)")];
    let want: Vec<String> =
        want.iter().map(|(l, w)| format!("uwaga: impl/main.impl.sowa:{l}: threads.map liczy tu po kolei, bo w wątkach nie działa jeszcze: {w}")).collect();
    assert_eq!(out.stderr.lines().collect::<Vec<_>>(), want);
    // `sowa run` zawsze liczy po kolei, więc nie ma o czym ostrzegać.
    assert_eq!(sowa(&dir, &["run"], b"").stderr, "");
    same(&dir);
    fs::remove_dir_all(dir).unwrap();
}

// Serwer, który na pierwsze zapytania odpowiada dopiero, gdy ma ich naraz `together`. Bez tego test nie
// odróżniłby zapytań wysłanych naraz od wysłanych po kolei. Drugi wynik to liczba wszystkich zapytań.
fn server(together: usize) -> (u16, Arc<AtomicUsize>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let (seen, gate) = (Arc::new(AtomicUsize::new(0)), Arc::new(Barrier::new(together)));
    let all = seen.clone();
    std::thread::spawn(move || {
        for c in l.incoming() {
            let (all, gate) = (all.clone(), gate.clone());
            std::thread::spawn(move || {
                let mut c = c.unwrap();
                let mut from = BufReader::new(c.try_clone().unwrap());
                let (mut head, mut line) = (String::new(), String::new());
                from.read_line(&mut head).unwrap();
                while from.read_line(&mut line).unwrap() > 2 {
                    line.clear();
                }
                if all.fetch_add(1, SeqCst) < together {
                    gate.wait();
                }
                let body = head.split(' ').nth(1).unwrap().repeat(2000);
                let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            });
        }
    });
    (port, seen)
}

const HTTP: &str = r#"fn main(terminal: Terminal, api: Http, threads: Threads)
  bad = len(terminal.args()) * 32
  pages = threads.map(upto(48), n => load(n, bad, api))
  terminal.write(join(pages, " ") + "\n")
  // Drugi raz, i jedno zapytanie po powrocie.
  terminal.write(join(threads.map(["a", "b"], w => text(api.get("/" + w))), " ") + "\n")
  terminal.write(text(api.get("/po")) + "\n")

fn load(n: Int, bad: Int, api: Http) -> String
  if n == bad
    return to_string(at([1, 2], n))
  if n % 5 == 0
    return "bez zapytania"
  body = text(api.get("/" + to_string(n)))
  return to_string(deep(n * 500)) + ":" + to_string(len(body))

fn text(answer: HttpResponse | HttpError) -> String
  match answer
    HttpResponse r => return r.body
    HttpError => return "błąd"

fn deep(n: Int) -> Int
  if n == 0
    return 0
  return 1 + deep(n - 1)

fn upto(n: Int) -> List<Int>
  var out = []
  var i = 1
  while i <= n
    out = out + [i]
    i = i + 1
  return out
"#;

fn http(name: &str, port: u16) -> std::path::PathBuf {
    let toml = format!("[project]\nname = \"{name}\"\n\n[resources]\napi = {{ type = \"Http\", url = \"http://127.0.0.1:{port}\" }}\n");
    files(name, &[("sowa.toml", &toml), ("src/main.sowa", HTTP.lines().next().unwrap()), ("impl/main.impl.sowa", HTTP)])
}

#[test]
fn zapytania_naraz() {
    // Interpreter i własny kompilator pytają po kolei, a program z rustc wysyła 16 zapytań naraz.
    let mut results = vec![];
    let ways: &[(&str, &str, usize)] = &[("run", "", 1), ("app", "", 1), ("app_rs", "1", 1), ("app_rs", "", 16)];
    for (way, threads, together) in ways.iter().filter(|w| w.0 == "run" || EXES.contains(&w.0)) {
        for prog in [&[][..], &["x"]] {
            let (out, seen) = with_ports(|| {
                let (port, seen) = server(*together);
                let dir = http(&format!("watki-http-{way}{threads}-{}", prog.len()), port);
                let out = if *way == "run" {
                    sowa_args(&dir, &["run"], prog, b"")
                } else {
                    build(&dir);
                    let mut c = Command::new(dir.join(".sowa").join(way));
                    c.args(prog);
                    if !threads.is_empty() {
                        c.env("SOWA_THREADS", threads);
                    }
                    run(c, b"")
                };
                fs::remove_dir_all(dir).unwrap();
                let err = out.stderr.clone();
                ((out, seen), err)
            });
            if prog.is_empty() {
                assert_eq!(out.code, Some(0), "{way}: {}{}", out.text(), out.stderr);
                assert_eq!(seen.load(SeqCst), 39 + 3, "{way}: {}", out.stderr);
                assert!(out.text().starts_with("500:4000 1000:4000 "), "{}", out.text());
            }
            results.push((prog.len(), *way, out));
        }
    }
    let plain = results.remove(0).2;
    let wrong = results.remove(0).2;
    assert_eq!((wrong.code, wrong.text()), (Some(1), String::new()));
    for (bad, way, out) in &results {
        wspolne::same(way, if *bad == 0 { &plain } else { &wrong }, out);
    }
}

// Zadania mają własne stosy, a przepełniony ma dać ten sam komunikat co stos programu.
#[test]
fn za_gleboka_rekurencja_w_zapytaniu() {
    let code = r#"fn main(terminal: Terminal, api: Http, threads: Threads)
  got = threads.map([1, 2, 3], n => load(n, api))
  terminal.write(to_string(sum(got)) + "\n")

fn load(n: Int, api: Http) -> Int
  match api.get("/" + to_string(n))
    HttpResponse r => return down(len(r.body) * 25000)
    HttpError => return 0

fn down(n: Int) -> Int
  if n == 0
    return 0
  return down(n - 1) % 1000 * 3 + n % 7
"#;
    let (port, _) = server(3);
    let dir = http("watki-http-gleboko", port);
    fs::write(dir.join("impl/main.impl.sowa"), code).unwrap();
    build(&dir);
    let out = with_ports(|| {
        let out = run(Command::new(dir.join(".sowa/app_rs")), b"");
        let err = out.stderr.clone();
        (out, err)
    });
    assert_eq!((out.code, out.text(), out.stderr.as_str()), (Some(1), String::new(), "błąd programu: zbyt głęboka rekurencja\n"));
    fs::remove_dir_all(dir).unwrap();
}

// Na stosie programu, z `Files` (pełne `std`) i bez, a tekst wypisany wcześniej nie przepada. Potem to samo po
// threads.map, w którym każde zadanie miało własny stos.
#[test]
fn za_gleboka_rekurencja_w_programie() {
    let down = "\nfn down(n: Int) -> Int\n  if n == 0\n    return 0\n  return down(n - 1) % 1000 * 3 + n % 7\n";
    let deep = "  terminal.write(\"przed\\n\")\n  n = down(100000000)\n  terminal.write(to_string(n))\n";
    let (port, _) = server(3);
    let api = format!("[resources]\napi = {{ type = \"Http\", url = \"http://127.0.0.1:{port}\" }}\n");
    let asks = "  got = threads.map([1, 2, 3], n => load(n, api))\n  terminal.write(to_string(len(got)) + \"\\n\")\n";
    let load = "\nfn load(n: Int, api: Http) -> Int\n  match api.get(\"/\" + to_string(n))\n    HttpResponse r => return len(r.body)\n    HttpError => return 0\n";
    let cases = [
        ("terminal: Terminal", "", "", "", "przed\n"),
        ("terminal: Terminal, own: Files", "[resources]\nown = { type = \"Files\", dir = \"dane\" }\n", "  terminal.write(to_string(len(own.list(\"\") as List<String> or [])) + \"\\n\")\n", "", "0\nprzed\n"),
        ("terminal: Terminal, api: Http, threads: Threads", &api, asks, load, "3\nprzed\n"),
    ];
    for (i, (params, resources, first, more, want)) in cases.into_iter().enumerate() {
        let main = format!("fn main({params})\n");
        let toml = format!("[project]\nname = \"gleboko\"\n\n{resources}");
        let code = format!("{main}{first}{deep}{down}{more}");
        let dir = files(&format!("watki-program-gleboko-{i}"), &[("sowa.toml", &toml), ("src/main.sowa", &main), ("impl/main.impl.sowa", &code)]);
        fs::create_dir_all(dir.join("dane")).unwrap();
        build(&dir);
        let out = with_ports(|| {
            let mut c = Command::new(dir.join(".sowa/app_rs"));
            c.current_dir(&dir);
            let out = run(c, b"");
            let err = out.stderr.clone();
            (out, err)
        });
        assert_eq!((out.code, out.text().as_str(), out.stderr.as_str()), (Some(1), want, "błąd programu: zbyt głęboka rekurencja\n"), "{params}");
        fs::remove_dir_all(dir).unwrap();
    }
}

// Serwer w Sowie, który przy każdym zapytaniu pyta inny serwer. Taki program ma inny runtime: błąd w lambdzie
// kończy zapytanie, a nie program.
#[test]
fn zapytania_naraz_w_serwerze() {
    let src = "type Request\n  method: Method\n  path: String\n\ntype Response = Ok(body: String)\n\nfn main(web: Server, api: Http, threads: Threads)\n";
    let code = r#"fn main(web: Server, api: Http, threads: Threads)
  web.serve(req => handle(req, api, threads))

fn handle(req: Request, api: Http, threads: Threads) -> Response
  sizes = threads.map(chars("abcdefghijklmnopqrst"), c => size(req.path, c, api))
  squares = threads.map(sizes, n => n * n)
  return Ok(body: to_string(sum(squares)))

fn size(path: String, c: String, api: Http) -> Int
  match api.get("/" + c)
    HttpResponse r => return check(path, c, len(r.body))
    HttpError => return 0

fn check(path: String, c: String, n: Int) -> Int
  if path == "/zle" && c == "f"
    return at([1, 2], n)
  return n
"#;
    let (port, _) = server(16);
    let toml = format!(
        "[project]\nname = \"s\"\n\n[resources]\nweb = {{ type = \"Server\", listen = \"127.0.0.1:0\" }}\napi = {{ type = \"Http\", url = \"http://127.0.0.1:{port}\" }}\n"
    );
    let dir = files("watki-serwer", &[("sowa.toml", &toml), ("src/main.sowa", src), ("impl/main.impl.sowa", code)]);
    build(&dir);
    let want = [("/", 200, "320000000"), ("/zle", 500, ""), ("/", 200, "320000000")];
    let got = with_ports(|| {
        let server = serwer::Server::start(Command::new(dir.join(".sowa/app_rs")));
        let got = want.map(|(path, ..)| server.ask(&format!("GET {path}"), ""));
        (got, server.stop().1)
    });
    for ((path, status, body), got) in want.iter().zip(got) {
        assert_eq!(got.code, *status, "{path}: {}", got.body);
        assert!(got.body.contains(body), "{path}: {}", got.body);
    }
    fs::remove_dir_all(dir).unwrap();
}

// Każda linia z `// błąd` ma jeden błąd, a reszta programu żadnego.
#[test]
fn zle_uzycia() {
    let dir = files("watki-zle", BAD);
    let out = sowa(&dir, &["check"], b"");
    let got: Vec<&str> = out.stderr.lines().filter_map(|l| l.strip_prefix("błąd: ")).collect();
    let code = BAD.last().unwrap().1;
    let want: Vec<(usize, &str)> = code.lines().enumerate().filter_map(|(i, l)| Some((i + 1, l.split_once("// błąd: ")?.1))).collect();
    assert_eq!(got.len(), want.len(), "{got:#?}");
    for ((line, m), e) in want.iter().zip(&got) {
        assert!(e.starts_with(&format!("impl/main.impl.sowa:{line}: ")) && e.contains(m), "ma być {line}: {m}, a jest {e}");
    }
    fs::remove_dir_all(dir).unwrap();
}
