// threads.map w serwerze: elementy liczą wątki, a serwer obsługuje w tym czasie inne żądania. Wynik, błąd i zapis
// w bazie są takie same jak wtedy, gdy liczy jeden wątek.
mod wspolne;
use std::fs;
use std::io::BufRead;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};
use wspolne::serwer::*;
use wspolne::*;

const SRC: &str = "type Request
  method: Method
  path: String

type Row
  name: String
  tags: List<String>

type Response = Ok(body: String) | Unavailable(body: String)

fn main(db: Db, web: Server, threads: Threads)
";

const IMPL: &str = r#"fn main(db: Db, web: Server, threads: Threads)
  rows = upto(1000).map(i => Row(name: "wiersz " + to_string(i), tags: ["a" + to_string(i), "b"]))
  web.serve(req => handle(req, rows, db, threads))

fn handle(req: Request, rows: List<Row>, db: Db, threads: Threads) -> Response
  match segments(req.path)
    ["ping"]    => return Ok(body: "ok")
    // Jeden element też nie zatrzymuje serwera.
    ["long"]    => return Ok(body: to_string(sum(threads.map([1500], n => work(n)))))
    ["many"]    => return Ok(body: to_string(sum(threads.map(upto(300), n => work(n % 3)))))
    ["rows"]    => return Ok(body: shared(rows, threads))
    ["twice"]   => return Ok(body: twice(threads))
    ["bad"]     => return Ok(body: to_string(sum(threads.map(upto(500), i => picky(i)))))
    ["deep", n] => return Ok(body: to_string(sum(threads.map([1, parse_int(n) as Int or 0, 2], k => deep(k)))))
    ["bump"]    => return bump(db, threads)
    ["inside"]  => return inside(db, threads)
    // Dużo małych wartości, które zaraz zwalnia wątek serwera.
    ["alloc"]   => return Ok(body: to_string(len(upto(20000).map(i => Row(name: "a" + to_string(i), tags: ["t" + to_string(i)])))))
    ["count"]   => return Ok(body: to_string(db.get<Int>("docs", key: "n") as Int or 0))
    // Ponad minuta liczenia: w pętli while, a potem w pętli, która sama nie sprawdza czasu.
    ["endless"] => return Ok(body: to_string(sum(threads.map(upto(40), n => work(200000 + n)))))
    ["stuck"]   => return Ok(body: to_string(sum(threads.map([1], n => stuck(upto(200000))))))
    _           => return Ok(body: "?")

// Mniej więcej n milisekund liczenia.
fn work(n: Int) -> Int
  var x = n
  var i = 0
  while i < n * 200000
    x = (x * 31 + i) % 1000003
    i = i + 1
  return x

fn stuck(all: List<Int>) -> Int
  var x = 0
  for a in all
    for b in all
      x = (x * 31 + a * b) % 1000003
  return x

// Te same wiersze są w wielu elementach naraz, więc używają ich i wątki, i serwer.
fn shared(rows: List<Row>, threads: Threads) -> String
  all = threads.map(upto(2000), i => [at(rows, i % 1000), at(rows, (i * 7) % 1000), Row(name: "n", tags: at(rows, i % 10).tags)])
  sizes = threads.map(all, x => len(at(x, 0).name) + len(at(x, 1).tags) + len(at(x, 2).tags))
  return to_string(sum(sizes))

// Wynik jednego threads.map jest w następnym, a na końcu zmienia go wątek serwera.
fn twice(threads: Threads) -> String
  a = threads.map(upto(200), i => Row(name: "x" + to_string(i), tags: [to_string(i)]))
  var b = threads.map(a, r => Row(name: r.name + "!", tags: r.tags + ["y"]))
  b = b + [Row(name: "koniec", tags: [])]
  c = threads.map(b, r => r.name + join(r.tags, ","))
  return to_string(len(join(c, ""))) + " " + to_string(len(a)) + " " + to_string(len(b))

fn picky(i: Int) -> Int
  if i == 321 || i == 400
    return at([1, 2], i)
  return work(i % 2)

fn deep(n: Int) -> Int
  if n == 0
    return 0
  return 1 + deep(n - 1)

// Serwer obsługuje w czasie liczenia inne żądania, a mimo to żaden zapis nie ginie.
fn bump(db: Db, threads: Threads) -> Response
  old = db.get<Int>("docs", key: "n") as Int or 0
  one = len(threads.map([20], n => work(n)))
  db.save("docs", key: "n", value: old + one)
  return Ok(body: "+1")

fn inside(db: Db, threads: Threads) -> Response
  done = db.transaction(tx =>
    old = tx.get<Int>("docs", key: "n") as Int or 0
    one = len(threads.map([5], n => work(n)))
    tx.save("docs", key: "n", value: old + one)
    return old + one
  ) as Int or return Unavailable(body: "baza")
  return Ok(body: "+1")

fn upto(n: Int) -> List<Int>
  var out = []
  var i = 0
  while i < n
    out = out + [i]
    i = i + 1
  return out
"#;

fn project(name: &str, more: &str) -> PathBuf {
    let toml = format!(
        "[project]\nname = \"s\"\n\n[resources]\ndb = {{ type = \"Db\", url = \"memory\" }}\nweb = {{ type = \"Server\", listen = \"127.0.0.1:0\" }}\n{more}"
    );
    files(&format!("serwer-watki-{name}"), &[("sowa.toml", &toml), ("src/main.sowa", SRC), ("impl/main.impl.sowa", IMPL)])
}

// Programy, w których threads.map pracuje w wątkach: z siedmioma i z jednym, czyli bez wątków.
fn start(dir: &PathBuf, threads: &str) -> Server {
    let mut c = Command::new(dir.join(".sowa/app_rs"));
    c.current_dir(dir).env("SOWA_THREADS", threads);
    Server::start(c)
}
fn ask(srv: &Server, path: &str) -> Client {
    let mut c = srv.open();
    c.send(request(&format!("GET {path}"), ""));
    c
}
fn body(mut c: Client) -> (u16, String) {
    let a = c.answer("GET");
    (a.code, a.body)
}
fn silent(c: &mut Client) -> bool {
    c.0.get_ref().set_read_timeout(Some(Duration::from_millis(1))).unwrap();
    let r = c.0.fill_buf().is_err();
    c.0.get_ref().set_read_timeout(Some(Duration::from_secs(60))).unwrap();
    r
}
fn ok(s: &str) -> (u16, String) {
    (200, s.into())
}

#[test]
fn inne_zadania_nie_czekaja() {
    let dir = project("inne", "");
    build(&dir);
    let srv = start(&dir, "4");
    let mut long = ask(&srv, "/long");
    for _ in 0..50 {
        assert_eq!(body(ask(&srv, "/ping")), ok("ok"));
    }
    // Krótkie zlecenie też nie czeka, aż skończy się długie.
    assert_eq!(body(ask(&srv, "/twice")), ok("1786 200 201"));
    assert!(silent(&mut long));
    let alone = start(&dir, "1");
    assert_eq!(body(long), body(ask(&alone, "/long")));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn wynik_jak_po_kolei() {
    let dir = project("wynik", "");
    build(&dir);
    let (srv, alone) = (start(&dir, "7"), start(&dir, "1"));
    let paths = ["/rows", "/twice", "/many", "/ping", "/bad"];
    let want: Vec<_> = paths.iter().map(|p| body(ask(&alone, p))).collect();
    assert_eq!((want[0].0, want[4].0), (200, 500));
    std::thread::scope(|s| {
        for k in 0..8 {
            let (srv, want) = (&srv, &want);
            s.spawn(move || {
                let mut c = srv.open();
                for i in 0..60 {
                    let n = (i + k) % paths.len();
                    let line = format!("GET {}", paths[n]);
                    c.send(request(&line, ""));
                    let a = c.answer(&line);
                    assert_eq!((a.code, a.body), want[n], "{}", paths[n]);
                }
            });
        }
    });
    // Element, który nie zmieścił się na stosie wątku, liczy jeszcze raz wątek serwera.
    assert_eq!(body(ask(&srv, "/deep/4000000")), ok("4000003"));
    let (_, err) = srv.stop();
    let (bad, rest): (Vec<&str>, Vec<&str>) = err.lines().partition(|l| l.ends_with("at: indeks 321 poza listą o długości 2"));
    assert_eq!((bad.len(), rest), (96, vec![]));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn zapisy_nie_gina() {
    let dir = project("zapisy", "");
    build(&dir);
    let srv = start(&dir, "4");
    let all: Vec<Client> = (0..40).map(|i| ask(&srv, if i % 4 == 0 { "/inside" } else { "/bump" })).collect();
    for c in all {
        assert_eq!(body(c), ok("+1"));
    }
    assert_eq!(body(ask(&srv, "/count")), ok("40"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn limit_czasu_zadania() {
    let dir = project("limit", "\n[program]\nmax_request_seconds = 1\n");
    build(&dir);
    let mut srv = start(&dir, "4");
    let t = Instant::now();
    let late = ask(&srv, "/endless");
    assert_eq!(body(ask(&srv, "/ping")), ok("ok"));
    assert_eq!(body(late), (503, "Żądanie trwało za długo.".into()));
    assert!(t.elapsed() < Duration::from_secs(10), "{:?}", t.elapsed());
    // Wątki są wolne i liczą następne zlecenia.
    assert_eq!(body(ask(&srv, "/twice")), ok("1786 200 201"));
    // Liczenia, które nie sprawdza czasu, nie da się przerwać, więc kończy się program.
    let _stuck = ask(&srv, "/stuck");
    assert_eq!(srv.p.wait().unwrap().code(), Some(124));
    wait_for("komunikat", || srv.err.lock().unwrap().contains("serwer kończy pracę"));
    fs::remove_dir_all(dir).unwrap();
}

// Przed każdym zleceniem serwer oddaje wątkom swoje wolne bloki. Gdy mu ich potem zabraknie, bierze je z powrotem,
// a nie nowe z systemu.
#[test]
fn pamiec_nie_rosnie() {
    let dir = project("pamiec", "");
    build(&dir);
    let srv = start(&dir, "4");
    let mut c = srv.open();
    let mut round = |n: usize| {
        for _ in 0..n {
            for (path, want) in [("/alloc", "20000"), ("/twice", "1786 200 201")] {
                let line = format!("GET {path}");
                c.send(request(&line, ""));
                assert_eq!(c.answer(&line).body, want);
            }
        }
        let out = Command::new("ps").args(["-o", "rss=", "-p", &srv.p.id().to_string()]).output().unwrap();
        String::from_utf8(out.stdout).unwrap().trim().parse::<usize>().unwrap() / 1024
    };
    let (first, last) = (round(20), round(200));
    assert!(last < first + 30, "{first} MB, a potem {last} MB");
    drop(c);
    fs::remove_dir_all(dir).unwrap();
}
