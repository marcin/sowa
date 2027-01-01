// Tcp w programie z Server: żądanie, które czeka na odpowiedź, nie wstrzymuje innych, a każde rozmawia własnym połączeniem.
#![cfg(unix)]
mod wspolne;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use wspolne::serwer::*;
use wspolne::*;

const SRC: &str = r#"type Request
  method: Method
  path: String

type Response = Ok(body: String) | NotFound

fn handle(req: Request, net: Tcp, other: Tcp, db: Db) -> Response

fn main(net: Tcp, other: Tcp, db: Db, web: Server)
"#;

// Każda wiadomość to jeden wiersz. `login` idzie tylko po nowym połączeniu, tak jak w bibliotece postgres.
const IMPL: &str = r#"fn main(net: Tcp, other: Tcp, db: Db, web: Server)
  first = ask("start", net)
  web.serve(req => handle(req, net, other, db))

fn handle(req: Request, net: Tcp, other: Tcp, db: Db) -> Response
  match segments(req.path)
    ["fast"] => return Ok(body: "fast")
    ["ask", what] => return Ok(body: ask(what, net))
    ["two", a, b] => return Ok(body: ask(a, net) + " " + ask(b, net))
    ["half", what] => return Ok(body: half(what, net))
    ["later", what, pause] => return Ok(body: later(what, pause, net, other))
    ["after", pause, what] => return Ok(body: after(pause, what, net, other))
    ["inside", what] => return Ok(body: inside(what, net, db))
    ["count", what] => return Ok(body: counted(what, net, db))
    ["big", what] => return Ok(body: big(what, net))
    _ => return NotFound

fn opened(net: Tcp) -> String
  fresh = net.open() as Bool or return "brak"
  if fresh
    answer = net.ask(to_bytes("login\n")) as Bytes or return "login"
    net.remember("login", answer)
  return ""

fn ask(what: String, net: Tcp) -> String
  bad = opened(net)
  if bad != ""
    return bad
  got = net.ask(to_bytes(what + "\n")) as Bytes or return "błąd"
  net.done()
  return trim(to_text(got) as String or "?")

// `check` zabrania czekać w transakcji, ale nie śledzi lambdy schowanej w liście. Taki program też ma działać.
fn inside(what: String, net: Tcp, db: Db) -> String
  hidden = [w => ask(w, net)]
  return db.transaction(tx => at([what].map(at(hidden, 0)), 0))

// Nie kończy rozmowy, więc następne żądanie nie może dostać tego połączenia.
fn half(what: String, net: Tcp) -> String
  bad = opened(net)
  if bad != ""
    return bad
  net.push(to_bytes(what + "\n"))
  return "połowa"

// Po `done` połączenie i zapamiętane bajty zostają, dopóki nie weźmie ich inne żądanie.
fn later(what: String, pause: String, net: Tcp, other: Tcp) -> String
  first = ask(what, net)
  middle = ask(pause, other)
  kept = to_string(len(net.recall("login")))
  got = net.ask(to_bytes(what + "\n")) as Bytes or return kept + " skończona"
  net.done()
  return kept + " " + trim(to_text(got) as String or "?")

// Prosi o połączenie z `net` dopiero po odpowiedzi z `other`.
fn after(pause: String, what: String, net: Tcp, other: Tcp) -> String
  first = ask(pause, other)
  return ask(what, net)

// Żądania dla tego samego klucza czekają na siebie, a w tym czasie mają połączenie.
fn counted(what: String, net: Tcp, db: Db) -> String
  n = db.get<Int>("counts", key: what) as Int or 0
  bad = opened(net)
  if bad != ""
    return bad
  got = net.ask(to_bytes(what + "\n")) as Bytes or return "błąd"
  db.save("counts", key: what, value: n + 1)
  net.done()
  return to_string(n + 1)

// Odpowiedź tej samej długości co pytanie: obie strony piszą naraz.
fn big(what: String, net: Tcp) -> String
  bad = opened(net)
  if bad != ""
    return bad
  net.push(to_bytes(pad_left("", 8000000, "a")))
  var got = len(net.ask(to_bytes(what + "\n")) as Bytes or return "błąd")
  while got < 8000000 + len(what) + 1
    got = got + len(net.more() as Bytes or return "błąd")
  net.done()
  return to_string(got)
"#;

// Serwer z jedną rozmową na połączenie. Odsyła każdy wiersz wielkimi literami, a ten, który zaczyna się od `w`, dopiero, gdy test go
// przepuści. Długi wiersz odsyła w kawałkach, zanim przeczyta go całego.
#[derive(Default)]
struct State {
    // Wiersz i numer połączenia, w kolejności przyjścia.
    came: Vec<(String, usize)>,
    open: Vec<String>,
    // Otwarte teraz i najwięcej naraz.
    now: usize,
    most: usize,
    // Numery zamkniętych połączeń.
    gone: Vec<usize>,
}
impl State {
    fn started(&self, with: &str) -> usize {
        self.came.iter().filter(|(w, _)| w.starts_with(with)).count()
    }
}
unsafe extern "C" {
    fn getsockopt(fd: i32, level: i32, name: i32, to: *mut u8, n: *mut u32) -> i32;
}
// Kończy rozmowę i czeka, aż druga strona to zobaczy. Samo zamknięcie gniazda nie wystarcza: gdy inny test uruchamia
// właśnie program, ten przez chwilę ma kopię gniazda i połączenie żyje dalej.
fn hang_up(c: &TcpStream) -> std::io::Result<()> {
    c.shutdown(Shutdown::Write)?;
    // Pierwszy bajt TCP_INFO to stan połączenia. FIN_WAIT_1 trwa, dopóki druga strona nie potwierdzi końca.
    let (name, waiting) = if cfg!(target_os = "linux") { (11, 4) } else { (0x106, 6) };
    let (mut info, mut n) = ([0u8; 512], 512);
    // SAFETY: system zapisuje najwyżej `n` bajtów.
    while unsafe { getsockopt(c.as_raw_fd(), 6, name, info.as_mut_ptr(), &mut n) } == 0 && info[0] == waiting {
        std::thread::sleep(Duration::from_micros(50));
        n = 512;
    }
    Ok(())
}

struct Far {
    port: u16,
    state: Arc<(Mutex<State>, Condvar)>,
}
impl Far {
    fn new() -> Far {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let far = Far { port: l.local_addr().unwrap().port(), state: Arc::default() };
        let state = far.state.clone();
        std::thread::spawn(move || {
            for (i, c) in l.incoming().enumerate() {
                let (c, state) = (c.unwrap(), state.clone());
                std::thread::spawn(move || {
                    let mut s = state.0.lock().unwrap();
                    s.now += 1;
                    s.most = s.most.max(s.now);
                    drop(s);
                    let _ = Far::one(i, c, &state);
                    let mut s = state.0.lock().unwrap();
                    s.now -= 1;
                    s.gone.push(i);
                    drop(s);
                    state.1.notify_all();
                });
            }
        });
        far
    }
    fn one(i: usize, mut c: TcpStream, state: &(Mutex<State>, Condvar)) -> std::io::Result<()> {
        let mut from = BufReader::new(c.try_clone()?);
        let mut line = vec![];
        loop {
            let part = from.fill_buf()?;
            if part.is_empty() {
                return Ok(());
            }
            let end = part.iter().position(|b| *b == b'\n').map(|n| n + 1);
            let n = end.unwrap_or(part.len());
            let data = part[..n].to_ascii_uppercase();
            from.consume(n);
            line.extend_from_slice(&data[..data.len().min(100)]);
            if end.is_some() {
                let text = String::from_utf8_lossy(&line).trim_end().to_lowercase();
                line.clear();
                let mut s = state.0.lock().unwrap();
                s.came.push((text.clone(), i));
                state.1.notify_all();
                while text.starts_with('w') && !s.open.contains(&text) && !s.open.contains(&"*".into()) {
                    s = state.1.wait(s).unwrap();
                }
                drop(s);
            }
            c.write_all(&data)?;
            if data == b"BYE\n" {
                return hang_up(&c);
            }
        }
    }
    fn open(&self, what: &str) {
        self.state.0.lock().unwrap().open.push(what.into());
        self.state.1.notify_all();
    }
    // Następny program zaczyna od zera. Poprzedni już się skończył, więc czeka tylko na zamknięcie jego połączeń.
    fn reset(&self) {
        self.open("*");
        self.until("zamknięte połączenia", |s| s.now == 0);
        *self.state.0.lock().unwrap() = State::default();
    }
    fn until(&self, what: &str, ok: impl Fn(&State) -> bool) {
        let s = self.state.0.lock().unwrap();
        let (s, late) = self.state.1.wait_timeout_while(s, Duration::from_secs(20), |s| !ok(s)).unwrap();
        assert!(!late.timed_out(), "{}: za długo, przyszło {:?}", what, s.came);
    }
    fn came(&self, what: &str) {
        self.until(what, |s| s.came.iter().any(|(w, _)| w == what));
    }
    fn count(&self, start: &str) -> usize {
        self.state.0.lock().unwrap().started(start)
    }
    // Numery połączeń, którymi przyszły te wiersze, licząc od połączenia z `main`.
    fn lines(&self, what: &[&str]) -> Vec<usize> {
        let all: HashMap<_, _> = self.state.0.lock().unwrap().came.iter().cloned().collect();
        what.iter().map(|w| all[*w] - all["start"]).collect()
    }
}

fn project_for(name: &str, port: u16, more: &str) -> PathBuf {
    let toml = format!(
        "[project]\nname = \"tcp\"\n\n[resources]\nnet = {{ type = \"Tcp\", url = \"echo://127.0.0.1:{port}\" }}\nother = {{ type = \"Tcp\", url = \"echo://127.0.0.1:{port}\" }}\ndb = {{ type = \"Db\", url = \"memory\" }}\nweb = {{ type = \"Server\", listen = \"127.0.0.1:0\" }}\n{more}"
    );
    files(name, &[("sowa.toml", &toml), ("src/main.sowa", SRC), ("impl/main.impl.sowa", IMPL)])
}

// Wysyła żądanie i nie czeka na odpowiedź.
fn ask(srv: &Server, path: &str) -> Client {
    let mut c = srv.open();
    c.send(request(&format!("GET {}", path), ""));
    c
}
fn body(mut c: Client) -> String {
    let a = c.answer("GET");
    assert_eq!(a.code, 200, "{:?}", a);
    a.body
}
fn now(srv: &Server, path: &str) -> String {
    body(ask(srv, path))
}
fn start(dir: &Path, exe: &Path, env: &[(&str, &str)]) -> Server {
    let mut c = Command::new(exe);
    c.current_dir(dir).envs(env.iter().copied());
    Server::start(c)
}

#[test]
fn inne_zadania_nie_czekaja() {
    let far = Far::new();
    for (name, srv) in both(&project_for("tcp-czeka", far.port, "")) {
        // Programy z `both` działają już wszystkie, a każdy ma jedno połączenie z `main`.
        let before = far.state.0.lock().unwrap().came.len();
        let (a, b) = (format!("wa{before}"), format!("wb{before}"));
        let slow = [ask(&srv, &format!("/ask/{a}")), ask(&srv, &format!("/two/x/{b}"))];
        far.came(&a);
        far.came(&b);
        assert_eq!((now(&srv, "/fast"), now(&srv, "/ask/c")), ("fast".into(), "C".into()), "{name}");
        // Odpowiedzi trafiają do właściwych żądań, choć przychodzą w odwrotnej kolejności.
        let [first, second] = slow;
        far.open(&b);
        assert_eq!(body(second), format!("X WB{before}"), "{name}");
        far.open(&a);
        assert_eq!(body(first), format!("WA{before}"), "{name}");
        // W transakcji, która trzyma bazę, rozmowa też działa, tylko po kolei.
        assert_eq!((now(&srv, "/inside/t"), now(&srv, "/big/d")), ("T".into(), "8000002".into()), "{name}");
        assert_eq!(now(&srv, "/later/e/x"), "6 E", "{name}");
        let (_, err) = srv.stop();
        assert!(!err.contains("[sowa]"), "{name}: {err}");
    }
}

#[test]
fn polaczenia() {
    let far = Far::new();
    let dir = project_for("tcp-polaczenia", far.port, "");
    for exe in build(&dir) {
        far.reset();
        let srv = start(&dir, &exe, &[]);
        // Jedno po drugim idą tym samym połączeniem, które otworzył `main`.
        assert_eq!((now(&srv, "/ask/a"), now(&srv, "/two/b/c")), ("A".into(), "B C".into()));
        assert_eq!(far.lines(&["a", "b", "c"]), [0, 0, 0]);
        // Inne żądanie wzięło połączenie po `done`, więc rozmowy nie da się już ciągnąć bez `open`.
        let long = ask(&srv, "/later/e/wp");
        far.came("wp");
        assert_eq!(now(&srv, "/ask/f"), "F");
        far.open("wp");
        assert_eq!(body(long), "0 skończona");
        assert_eq!(far.lines(&["e", "f"]), [0, 0]);
        // Przerwana rozmowa: jej odpowiedź nie może trafić do następnego żądania.
        assert_eq!((now(&srv, "/half/h"), now(&srv, "/ask/d")), ("połowa".into(), "D".into()));
        assert_eq!(far.lines(&["h", "d"]), [0, 2]);
        // Naraz najwyżej dziesięć rozmów, a reszta czeka na swoją kolej.
        let mut all = vec![];
        for i in 0..25 {
            all.push(ask(&srv, &format!("/ask/wn{i}")));
            if i < 10 {
                far.came(&format!("wn{i}"));
            }
        }
        assert_eq!(now(&srv, "/fast"), "fast");
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(far.count("wn"), 10);
        for (i, c) in all.into_iter().enumerate() {
            far.open(&format!("wn{i}"));
            assert_eq!(body(c), format!("WN{i}"));
        }
        assert!(far.state.0.lock().unwrap().most <= 11, "{}", far.state.0.lock().unwrap().most);
        // Żądania z połączeniami, które czekają na dane innego, nie zabierają mu miejsca.
        let first = ask(&srv, "/count/wk");
        far.came("wk");
        let rest: Vec<Client> = (0..15).map(|_| ask(&srv, "/count/wk")).collect();
        assert_eq!(now(&srv, "/ask/z"), "Z");
        far.open("wk");
        let mut got: Vec<u32> = [first].into_iter().chain(rest).map(|c| body(c).parse().unwrap()).collect();
        got.sort();
        assert_eq!(got, (1..=16).collect::<Vec<_>>());
        // Serwer zerwał bezczynne połączenie: następne żądanie bierze inne albo łączy się od nowa.
        for _ in 0..12 {
            assert_eq!(now(&srv, "/ask/bye"), "BYE");
            // Odpowiedź przychodzi przed końcem połączenia, a do tej chwili wygląda ono na dobre.
            far.until("zerwane połączenie", |s| s.came.iter().rfind(|(w, _)| w == "bye").is_some_and(|(_, i)| s.gone.contains(i)));
            assert_eq!(now(&srv, "/ask/e"), "E");
        }
    }
}

#[test]
fn limit_czasu_zadania() {
    let far = Far::new();
    for (name, srv) in both(&project_for("tcp-limit", far.port, "\n[program]\nmax_request_seconds = 1\n")) {
        let before = far.state.0.lock().unwrap().came.len();
        let t = Instant::now();
        // Dziesięć czeka na odpowiedź, a trzy na wolne połączenie. Te trzy zaczynają wcześniej, więc ich limit mija,
        // zanim któreś z dziesięciu odda swoje połączenie.
        let (pause, held) = (format!("w{before}p"), format!("w{before}x"));
        let late: Vec<Client> = (0..3).map(|i| ask(&srv, &format!("/after/{pause}{i}/po{i}"))).collect();
        far.until("trzy czekające", |s| s.started(&pause) == 3);
        std::thread::sleep(Duration::from_millis(300));
        let all: Vec<Client> = (0..10).map(|i| ask(&srv, &format!("/ask/{held}{i}"))).collect();
        far.until("dziesięć zajętych", |s| s.started(&held) == 10);
        (0..3).for_each(|i| far.open(&format!("{pause}{i}")));
        assert_eq!(now(&srv, "/fast"), "fast", "{name}");
        assert!(t.elapsed() < Duration::from_millis(900), "{name}: {:?}", t.elapsed());
        assert_eq!(late.into_iter().map(body).collect::<Vec<_>>(), ["brak"; 3], "{name}");
        assert_eq!(all.into_iter().map(body).collect::<Vec<_>>(), ["błąd"; 10], "{name}");
        assert!(t.elapsed() > Duration::from_millis(900) && t.elapsed() < Duration::from_secs(4), "{name}: {:?}", t.elapsed());
        assert_eq!(now(&srv, "/ask/po"), "PO", "{name}");
        // Transakcja trzyma wątek, ale czekanie to nie liczenie, więc też kończy się zwykłym błędem.
        assert_eq!(now(&srv, &format!("/inside/w{before}t")), "błąd", "{name}");
        assert_eq!(now(&srv, "/ask/koniec"), "KONIEC", "{name}");
        let (_, err) = srv.stop();
        let why = "żądanie trwało dłużej niż 1 s (max_request_seconds w sowa.toml)";
        for want in [format!(":{}: {why}", far.port), format!("żadne połączenie się nie zwolniło: {why}")] {
            assert!(err.contains(&want), "{name}: {err}");
        }
    }
}

// SOWA_THREADS=1: żądania idą po kolei, jednym połączeniem, ale limit czasu działa tak samo.
#[test]
fn po_kolei() {
    let far = Far::new();
    let dir = project_for("tcp-po-kolei", far.port, "\n[program]\nmax_request_seconds = 1\n");
    for exe in build(&dir) {
        far.reset();
        let srv = start(&dir, &exe, &[("SOWA_THREADS", "1")]);
        assert_eq!((now(&srv, "/ask/a"), now(&srv, "/half/h"), now(&srv, "/ask/b")), ("A".into(), "połowa".into(), "B".into()));
        assert_eq!(now(&srv, "/ask/w"), "błąd");
        assert_eq!((now(&srv, "/ask/c"), now(&srv, "/big/d")), ("C".into(), "8000002".into()));
        assert_eq!(far.lines(&["a", "h", "b", "w", "c"]), [0, 0, 1, 1, 2]);
    }
}
