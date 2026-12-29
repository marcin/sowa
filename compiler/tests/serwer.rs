// Serwer HTTP: `sowa run` i program z `sowa build` odpowiadają tak samo, bajt w bajt.
mod wspolne;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use wspolne::*;

const TOML: &str = r#"[project]
name = "serwer"
src = "src"
impl = "impl"

[resources]
db = { type = "Db", url = "memory" }
web = { type = "Server", listen = "127.0.0.1:0", cors = "https://app.example", static = "impl/public" }

[resources.test]
db = { type = "Db", url = "memory" }
"#;

const SRC: &str = r#"type Request
  method: Method
  path: String
  query: String
  body: String

type Note
  id: Int
  text: String(len(α) > 0)
  done: Bool

type Response = Ok(body: Html | String | Note | List<Note>) | Created(body: Note) | NoContent
  | Redirect(to: String) | BadRequest(body: String) | NotFound(body: String)
  | InternalServerError(body: String) | BadGateway(body: String) | Unavailable(body: String)

fn handle(req: Request, db: Db) -> Response

fn main(db: Db, web: Server)
"#;

const IMPL: &str = r#"type NewNote
  text: String
  done: Bool | NoField

type NotePatch
  text: String | NoField
  done: Bool | NoField

type Search
  text: String | NoField
  page: Int | NoField

fn main(db: Db, web: Server)
  web.serve(req => handle(req, db))

fn handle(req: Request, db: Db) -> Response
  match req.method, segments(req.path)
    Get,    ["notes"]     => return Ok(body: db.all<Note>("notes"))
    Post,   ["notes"]     => return add(req.body, db)
    Get,    ["notes", id] => return Ok(body: db.get<Note>("notes", key: id) as Note or return NotFound(body: "nie ma"))
    Patch,  ["notes", id] => return change(id, req.body, db)
    Delete, ["notes", id] =>
      db.delete("notes", key: id)
      return NoContent
    Get,    ["html"]      => return Ok(body: html"<b>{req.query}</b>")
    Get,    ["text"]      => return Ok(body: "<b>" + req.query + "</b>")
    Get,    ["search"]    => return search(req.query)
    Get,    ["go"]        => return Redirect(to: "/zażółć?a=1&b= x")
    Get,    ["500"]       => return InternalServerError(body: "źle")
    Get,    ["502"]       => return BadGateway(body: "obok")
    Get,    ["503"]       => return Unavailable(body: "zajęte")
    Get,    ["crash"]     => return crash(req.body, db)
    Get,    ["big"]       => return Ok(body: pad_left("", 3000000, "x"))
    Put,    ["echo"]      => return Ok(body: req.body)
    _ => return NotFound(body: "brak " + req.path)

// Błąd programu w transakcji: nie zostaje z niej nic, a serwer działa dalej.
fn crash(text: String, db: Db) -> Response
  note = db.transaction(tx =>
    tx.delete("notes", key: "2")
    return tx.transaction(inner =>
      inner.save("notes", key: "3", value: Note(id: 3, text: "c", done: true))
      return Note(id: 4, text: text, done: true)
    )
  ) as Note or return Unavailable(body: "baza")
  return Ok(body: note)

fn search(query: String) -> Response
  s = query as Search or return BadRequest(body: "zapytanie")
  return Ok(body: (s.text as String or "wszystko") + " " + to_string(s.page as Int or 1))

fn add(body: String, db: Db) -> Response
  new = body as NewNote or return BadRequest(body: "json")
  text = new.text as String(len(α) > 0) or return BadRequest(body: "text")
  id = len(db.all<Note>("notes")) + 1
  note = Note(id: id, text: text, done: new.done as Bool or false)
  db.save("notes", key: to_string(id), value: note)
  return Created(body: note)

fn change(id: String, body: String, db: Db) -> Response
  note = db.get<Note>("notes", key: id) as Note or return NotFound(body: "nie ma")
  patch = body as NotePatch or return BadRequest(body: "json")
  text = (patch.text as String or note.text) as String(len(α) > 0) or return BadRequest(body: "text")
  changed = note with text: text, done: patch.done as Bool or note.done
  db.save("notes", key: id, value: changed)
  return Ok(body: changed)
"#;

fn project_for(name: &str) -> PathBuf {
    let dir = files(
        name,
        &[
            ("sowa.toml", TOML),
            ("src/web.sowa", SRC),
            ("impl/web.sowa", IMPL),
            ("impl/public/index.html", "<h1>Notatki</h1>\n"),
            ("impl/public/css/a.css", "b { color: red }\n"),
            ("impl/public/żółw.txt", "żółw"),
            ("impl/public/.ukryty", "hasło"),
        ],
    );
    std::os::unix::fs::symlink(dir.join("sowa.toml"), dir.join("impl/public/skrot.txt")).unwrap();
    dir
}

// Działający serwer. Koniec testu, także nieudanego, zatrzymuje program.
struct Server {
    p: Child,
    port: u16,
    log: Arc<Mutex<String>>,
    err: Arc<Mutex<String>>,
}
impl Drop for Server {
    fn drop(&mut self) {
        // SIGTERM, a nie SIGKILL: `--watch` kończy wtedy też program.
        if let Ok(None) = self.p.try_wait() {
            kill("-TERM", &self.p);
            let _ = self.p.wait();
        }
    }
}
impl Server {
    fn start(mut c: Command) -> Server {
        // `cargo test &` w skrypcie pomija SIGINT, a uruchomiony program przejmuje to ustawienie.
        unsafe {
            std::os::unix::process::CommandExt::pre_exec(&mut c, || {
                for sig in [1, 2, 15] {
                    signal(sig, 0);
                }
                Ok(())
            });
        }
        let mut p = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let (mut out, err) = (BufReader::new(p.stdout.take().unwrap()), p.stderr.take().unwrap());
        let mut line = String::new();
        out.read_line(&mut line).unwrap();
        let port = line.trim_end().strip_prefix("Sowa: serwer na http://127.0.0.1:").and_then(|p| p.parse().ok());
        let keep = |mut from: Box<dyn BufRead + Send>| {
            let all = Arc::new(Mutex::new(String::new()));
            let to = all.clone();
            std::thread::spawn(move || {
                let mut line = String::new();
                while from.read_line(&mut line).is_ok_and(|n| n > 0) {
                    to.lock().unwrap().push_str(&std::mem::take(&mut line));
                }
            });
            all
        };
        let (log, err) = (keep(Box::new(out)), keep(Box::new(BufReader::new(err))));
        let Some(port) = port else {
            let _ = p.wait();
            std::thread::sleep(Duration::from_millis(100));
            panic!("serwer nie działa: {:?} {}", line, err.lock().unwrap());
        };
        Server { p, port, log, err }
    }
    fn open(&self) -> Client {
        let c = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        c.set_nodelay(true).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        Client(BufReader::new(c))
    }
    // Jedno żądanie na osobnym połączeniu.
    fn ask(&self, line: &str, body: &str) -> Answer {
        let mut c = self.open();
        c.send(&request(line, body));
        c.answer(line)
    }
}

unsafe extern "C" {
    fn signal(sig: i32, on: usize) -> usize;
}

fn kill(sig: &str, p: &Child) {
    assert!(Command::new("kill").args([sig, &p.id().to_string()]).status().unwrap().success());
}

// Ten sam projekt przez `sowa run` i jako program z `sowa build`.
fn both(dir: &Path) -> [(&'static str, Server); 2] {
    let b = sowa(dir, &["build"], b"");
    assert_eq!(b.code, Some(0), "{}", b.stderr);
    let mut run = Command::new(env!("CARGO_BIN_EXE_sowa"));
    run.arg("run").arg(dir);
    let mut app = Command::new(dir.join(".sowa/app_rs"));
    app.current_dir(dir);
    [("sowa run", Server::start(run)), ("sowa build", Server::start(app))]
}

fn request(line: &str, body: &str) -> String {
    format!("{} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: {}\r\n\r\n{}", line, body.len(), body)
}

#[derive(PartialEq, Debug)]
struct Answer {
    code: u16,
    // Bez Date, którego wartość jest za każdym razem inna.
    head: String,
    body: String,
}
impl Answer {
    fn get(&self, name: &str) -> Option<&str> {
        self.head.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(": "))
    }
}

struct Client(BufReader<TcpStream>);
impl Client {
    fn send(&mut self, text: impl AsRef<[u8]>) {
        self.0.get_mut().write_all(text.as_ref()).unwrap();
    }
    // Następna odpowiedź. `line` to żądanie: na HEAD przychodzą same nagłówki.
    fn answer(&mut self, line: &str) -> Answer {
        let (mut head, mut date) = (String::new(), 0);
        loop {
            let mut l = String::new();
            assert!(self.0.read_line(&mut l).unwrap() > 0, "{}: koniec połączenia po {:?}", line, head);
            match l.strip_suffix("\r\n").unwrap_or_else(|| panic!("{}: wiersz bez CRLF: {:?}", line, l)) {
                "" => break,
                l if l.starts_with("Date: ") => {
                    assert!(l.len() == 35 && l.ends_with(" GMT"), "{:?}", l);
                    date += 1;
                }
                l => head += &format!("{}\n", l),
            }
        }
        assert_eq!(date, 1, "{}: nagłówek Date w {:?}", line, head);
        let code = head.strip_prefix("HTTP/1.1 ").and_then(|h| h.get(..3)?.parse().ok()).unwrap_or_else(|| panic!("{:?}", head));
        let mut a = Answer { code, head, body: String::new() };
        let len = a.get("Content-Length").map(|n| n.parse::<usize>().unwrap());
        assert_eq!(len.is_none(), code == 204, "{}: {:?}", line, a);
        let mut body = vec![0; if line.starts_with("HEAD ") { 0 } else { len.unwrap_or(0) }];
        self.0.read_exact(&mut body).unwrap();
        a.body = String::from_utf8(body).unwrap();
        a
    }
    // Serwer zamknął połączenie i nic więcej nie wysłał.
    fn closed(&mut self) -> bool {
        self.0.read(&mut [0]).unwrap() == 0
    }
}

const HTML: &str = "text/html; charset=utf-8";
const TEXT: &str = "text/plain; charset=utf-8";
const JSON: &str = "application/json";

#[test]
fn odpowiedzi() {
    let dir = project_for("serwer-odpowiedzi");
    // Żądanie, treść, kod, Content-Type i treść odpowiedzi.
    let cases = [
        // Pliki strony mają pierwszeństwo przed programem, ale tylko przy GET i HEAD.
        ("GET /", "", 200, HTML, "<h1>Notatki</h1>\n"),
        ("GET /index.html?a=1", "", 200, HTML, "<h1>Notatki</h1>\n"),
        ("GET /css/a.css", "", 200, "text/css; charset=utf-8", "b { color: red }\n"),
        ("GET /%C5%BC%C3%B3%C5%82w.txt", "", 200, TEXT, "żółw"),
        ("GET /css", "", 404, TEXT, "brak /css"),
        ("GET /css/", "", 404, TEXT, "brak /css/"),
        ("PUT /css/a.css", "", 404, TEXT, "brak /css/a.css"),
        // Nic spoza katalogu, żadnych plików ukrytych ani dowiązań.
        ("GET /.ukryty", "", 404, TEXT, "brak /.ukryty"),
        ("GET /skrot.txt", "", 404, TEXT, "brak /skrot.txt"),
        ("GET /../../sowa.toml", "", 404, TEXT, "brak /../../sowa.toml"),
        ("GET /css/../index.html", "", 404, TEXT, "brak /css/../index.html"),
        ("GET /%2e%2e/web.sowa", "", 404, TEXT, "brak /%2e%2e/web.sowa"),
        ("GET //etc/passwd", "", 404, TEXT, "brak //etc/passwd"),
        // Rodzaj treści wynika z typu: Html, String, a reszta to JSON.
        ("GET /html?<i>&\"", "", 200, HTML, "<b>&lt;i&gt;&amp;&quot;</b>"),
        ("GET /text?<i>&\"", "", 200, TEXT, "<b><i>&\"</b>"),
        ("GET /notes", "", 200, JSON, "[]"),
        // null to nie brak pola, a liczba ani tekst nie pasuje do Bool.
        ("POST /notes", r#"{"text":"a \"<b>\" ąę"}"#, 201, JSON, r#"{"id":1,"text":"a \"<b>\" ąę","done":false}"#),
        ("POST /notes", r#" { "done" : true , "text" : "\u0062\n" } "#, 201, JSON, r#"{"id":2,"text":"b\n","done":true}"#),
        ("POST /notes", r#"{"text":""}"#, 400, TEXT, "text"),
        ("POST /notes", r#"{"text":"a","done":null}"#, 400, TEXT, "json"),
        ("POST /notes", r#"{"text":"a","done":"true"}"#, 400, TEXT, "json"),
        ("POST /notes", r#"{"text":1}"#, 400, TEXT, "json"),
        ("POST /notes", r#"{"text":"a""#, 400, TEXT, "json"),
        ("POST /notes", "{}", 400, TEXT, "json"),
        ("POST /notes", "", 400, TEXT, "json"),
        ("GET /notes/2", "", 200, JSON, r#"{"id":2,"text":"b\n","done":true}"#),
        ("PATCH /notes/2", r#"{"done":false}"#, 200, JSON, r#"{"id":2,"text":"b\n","done":false}"#),
        ("PATCH /notes/2", r#"{"text":"c","inne":[1]}"#, 200, JSON, r#"{"id":2,"text":"c","done":false}"#),
        ("PATCH /notes/2", "{}", 200, JSON, r#"{"id":2,"text":"c","done":false}"#),
        ("PATCH /notes/2", r#"{"text":null}"#, 400, TEXT, "json"),
        ("PATCH /notes/2", r#"{"text":""}"#, 400, TEXT, "text"),
        // Żadne pole nie jest wymagane, a mimo to zwykły tekst nie jest pustą zmianą.
        ("PATCH /notes/2", "nie json", 400, TEXT, "json"),
        ("PATCH /notes/2", "[]", 400, TEXT, "json"),
        ("PATCH /notes/7", "{}", 404, TEXT, "nie ma"),
        ("DELETE /notes/1", "", 204, "", ""),
        ("DELETE /notes/1", "", 204, "", ""),
        ("GET /notes/1", "", 404, TEXT, "nie ma"),
        ("GET /notes", "", 200, JSON, r#"[{"id":2,"text":"c","done":false}]"#),
        // Zapytanie z adresu czyta się jak formularz.
        ("GET /search", "", 200, TEXT, "wszystko 1"),
        ("GET /search?text=za%C5%BC+a&page=3&utm_source=x", "", 200, TEXT, "zaż a 3"),
        ("GET /search?page=trzy", "", 400, TEXT, "zapytanie"),
        ("GET /search?text=%ff", "", 400, TEXT, "zapytanie"),
        ("GET /search?text", "", 400, TEXT, "zapytanie"),
        ("GET /go", "", 303, "", ""),
        ("GET /500", "", 500, TEXT, "źle"),
        ("GET /502", "", 502, TEXT, "obok"),
        ("GET /503", "", 503, TEXT, "zajęte"),
        ("GET /crash", "", 500, TEXT, "Błąd programu."),
        ("GET /notes", "", 200, JSON, r#"[{"id":2,"text":"c","done":false}]"#),
        ("PATCH /notes/2", r#"{"text":"d"}"#, 200, JSON, r#"{"id":2,"text":"d","done":false}"#),
        ("GET /crash", "", 500, TEXT, "Błąd programu."),
        ("GET /notes", "", 200, JSON, r#"[{"id":2,"text":"d","done":false}]"#),
        ("PUT /echo", "ąę\n", 200, TEXT, "ąę\n"),
        ("GET /nie-ma?haslo=tajne", "", 404, TEXT, "brak /nie-ma"),
        ("OPTIONS /notes", "", 204, "", ""),
        ("OPTIONS /nie-ma", "", 204, "", ""),
        ("TRACE /notes", "", 405, "", ""),
    ];
    let mut raw: Vec<Vec<Answer>> = vec![];
    for (name, srv) in both(&dir) {
        let mut all = vec![];
        for (line, body, code, ctype, want) in cases {
            let a = srv.ask(line, body);
            assert_eq!((a.code, a.get("Content-Type").unwrap_or(""), a.body.as_str()), (code, ctype, want), "{}: {} {}", name, line, body);
            assert_eq!(a.get("Access-Control-Allow-Origin"), Some("https://app.example"), "{}: {}", name, line);
            assert_eq!(a.get("Content-Length").is_none(), code == 204, "{}: {}", name, line);
            assert_eq!(a.get("Connection"), None, "{}: {}", name, line);
            if line.starts_with("GET ") {
                let h = srv.ask(&line.replacen("GET", "HEAD", 1), body);
                assert_eq!((h.head, h.body), (a.head.clone(), String::new()), "{}: HEAD {}", name, line);
            }
            match code {
                303 => assert_eq!(a.get("Location"), Some("/za%C5%BC%C3%B3%C5%82%C4%87?a=1&b=%20x"), "{}", name),
                405 => assert_eq!(a.get("Allow"), Some("GET, HEAD, POST, PUT, PATCH, DELETE"), "{}", name),
                _ if line.starts_with("OPTIONS") => {
                    assert_eq!(a.get("Access-Control-Allow-Methods"), Some("GET, POST, PUT, PATCH, DELETE"), "{}", name);
                    assert_eq!(a.get("Access-Control-Allow-Headers"), Some("Content-Type"), "{}", name);
                }
                _ => {}
            }
            all.push(a);
        }
        raw.push(all);
        std::thread::sleep(Duration::from_millis(200));
        // Log bez części adresu po `?`, a błąd programu z miejscem na stderr.
        let (log, err) = (srv.log.lock().unwrap().clone(), srv.err.lock().unwrap().clone());
        assert!(log.contains("GET /nie-ma → 404 (") && !log.contains("tajne"), "{}: {}", name, log);
        assert_eq!(log.lines().filter(|l| l.contains(" → ")).count(), log.lines().count(), "{}: {}", name, log);
        assert!(err.contains("Note.text: \"\" nie jest"), "{}: {:?}", name, err);
        // `sowa run` czyta pliki strony z dysku przy każdym żądaniu, a program z `sowa build` ma je w sobie.
        std::fs::write(dir.join("impl/public/css/a.css"), "nowe").unwrap();
        let css = srv.ask("GET /css/a.css", "").body;
        assert_eq!(css, if name == "sowa run" { "nowe" } else { "b { color: red }\n" }, "{}", name);
        std::fs::write(dir.join("impl/public/css/a.css"), "b { color: red }\n").unwrap();
        // Gdy nic się nie dzieje, wiersz wychodzi po ok. 1 ms, a nie dopiero po 20 ms, jak pod ciągłym obciążeniem.
        // Zajęty komputer może czasem nie zdążyć, więc liczy się najkrótszy czas z 30 prób.
        let seen = || srv.log.lock().unwrap().matches("GET /text → 200").count();
        let quickest = (0..30).map(|_| {
            let n = seen();
            assert_eq!(srv.ask("GET /text", "").code, 200, "{}", name);
            let t = Instant::now();
            while seen() == n {
                assert!(t.elapsed() < Duration::from_secs(20), "{}: brak wiersza w logu", name);
                std::thread::sleep(Duration::from_micros(200));
            }
            t.elapsed()
        });
        let quickest = quickest.min().unwrap();
        assert!(quickest < Duration::from_millis(10), "{}: {:?}", name, quickest);
    }
    assert_eq!(raw[0], raw[1]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn polaczenia() {
    let dir = project_for("serwer-polaczenia");
    for (name, srv) in both(&dir) {
        // Kilka żądań na jednym połączeniu, jedno po drugim i potokiem.
        let mut c = srv.open();
        for n in ["1", "2"] {
            c.send(request(&format!("GET /text?{}", n), ""));
            assert_eq!(c.answer("").body, format!("<b>{}</b>", n), "{}", name);
        }
        c.send(format!("{}{}{}", request("PUT /echo", "a"), request("GET /nie-ma", ""), request("PUT /echo", "b")));
        assert_eq!([c.answer("").body, c.answer("").body, c.answer("").body], ["a", "brak /nie-ma", "b"], "{}", name);

        // Żądanie w kawałkach, a po nim początek następnego.
        let text = request("PUT /echo", "zażółć") + "GET /te";
        for part in text.as_bytes().chunks(11) {
            c.send(part);
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(c.answer("").body, "zażółć", "{}", name);
        c.send("xt HTTP/1.1\r\nhost: x\r\nconnection: Close\r\n\r\n");
        let last = c.answer("");
        assert_eq!((last.body.as_str(), last.get("Connection")), ("<b></b>", Some("close")), "{}", name);
        assert!(c.closed(), "{}", name);

        // HTTP/1.0 kończy połączenie, chyba że klient prosi inaczej.
        let mut c = srv.open();
        c.send("GET /text HTTP/1.0\r\nConnection: keep-alive\r\n\r\n");
        assert_eq!(c.answer("").get("Connection"), Some("keep-alive"), "{}", name);
        c.send("GET /text HTTP/1.0\r\n\r\n");
        assert_eq!(c.answer("").get("Connection"), Some("close"), "{}", name);
        assert!(c.closed(), "{}", name);

        // Klient, który przed wysłaniem treści czeka na zgodę.
        let mut c = srv.open();
        c.send("PUT /echo HTTP/1.1\r\nHost: x\r\nExpect: 100-continue\r\nContent-Length: 3\r\n\r\n");
        let mut go = [0; 25];
        c.0.read_exact(&mut go).unwrap();
        assert_eq!(&go, b"HTTP/1.1 100 Continue\r\n\r\n", "{}", name);
        c.send("abc");
        assert_eq!(c.answer("").body, "abc", "{}", name);

        // Dwa zaczęte połączenia nie wstrzymują innych: jedno czeka na resztę żądania, drugie nie odbiera odpowiedzi.
        let (mut slow, mut big) = (srv.open(), srv.open());
        slow.send("PUT /echo HTTP/1.1\r\nHost: x\r\nContent-Length: 2\r\n\r\na");
        big.send(request("GET /big", "") + &request("GET /text?po", ""));
        for _ in 0..3 {
            assert_eq!(srv.ask("GET /text", "").code, 200, "{}", name);
        }
        slow.send("b");
        assert_eq!(slow.answer("").body, "ab", "{}", name);
        let a = big.answer("");
        assert!(a.body.len() == 3_000_000 && a.body.bytes().all(|b| b == b'x'), "{}: {}", name, a.body.len());
        assert_eq!(big.answer("").body, "<b>po</b>", "{}", name);

        // Klient, który odbiera powoli i dosyła coś po żądaniu z `close`, i tak dostaje całą odpowiedź.
        for (path, len) in [("/text?a", 8), ("/big", 3_000_000)] {
            let (mut c, mut all, mut part) = (srv.open(), 0, [0; 65536]);
            c.send(format!("GET {} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n", path));
            std::thread::sleep(Duration::from_millis(50));
            c.send("\r\n");
            std::thread::sleep(Duration::from_millis(10));
            loop {
                match c.0.read(&mut part).unwrap_or_else(|e| panic!("{} {}: {} po {} bajtach", name, path, e, all)) {
                    0 => break,
                    n => all += n,
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            assert!((len + 100..len + 400).contains(&all), "{} {}: {}", name, path, all);
        }

        // Bardzo głęboki JSON to zwykły błąd danych.
        for text in ["[".repeat(1_000_000), "{\"text\":".repeat(100_000), format!("{{\"text\":{}", "[".repeat(900_000))] {
            let a = srv.ask("POST /notes", &text);
            assert_eq!((a.code, a.body.as_str()), (400, "json"), "{}", name);
        }
        assert_eq!(srv.ask("GET /notes", "").body, "[]", "{}", name);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Wszystko, co dwa serwery mogłyby odczytać różnie, jest błędem i kończy połączenie.
#[test]
fn niepoprawne_zadania() {
    let dir = project_for("serwer-niepoprawne");
    let long = format!("GET / HTTP/1.1\r\nHost: x\r\nX: {}\r\n\r\n", "a".repeat(17_000));
    let open = "a".repeat(17_000);
    let cases: [(&[u8], u16); 24] = [
        (b"GET / HTTP/1.1\r\n\r\n", 400),
        (b"GET / HTTP/1.1\r\nHost: a\r\nHost: b\r\n\r\n", 400),
        (b"GET / HTTP/1.1\nHost: a\n\n", 400),
        (b"GET / HTTP/1.1\r\nHost: a\n\r\n", 400),
        (b"GET / HTTP/1.1\r\nHost: a\r\n b: c\r\n\r\n", 400),
        (b"GET / HTTP/1.1\r\nHost : a\r\n\r\n", 400),
        (b"GET / HTTP/1.1\r\nHost: a\r\nbez dwukropka\r\n\r\n", 400),
        (b"GET / HTTP/1.1\r\nHost: a\r\nX: \x01\r\n\r\n", 400),
        (b"GET /\x00 HTTP/1.1\r\nHost: a\r\n\r\n", 400),
        (b"GET /\xff HTTP/1.1\r\nHost: a\r\n\r\n", 400),
        (b"GET / x HTTP/1.1\r\nHost: a\r\n\r\n", 400),
        (b"GET  / HTTP/1.1\r\nHost: a\r\n\r\n", 400),
        (b"GET x HTTP/1.1\r\nHost: a\r\n\r\n", 400),
        (b"GET / HTTP/2.0\r\nHost: a\r\n\r\n", 400),
        (b"GET /\r\nHost: a\r\n\r\n", 400),
        (b"PUT /echo HTTP/1.1\r\nHost: a\r\nContent-Length: 1\r\nContent-Length: 1\r\n\r\na", 400),
        (b"PUT /echo HTTP/1.1\r\nHost: a\r\nContent-Length: 1, 1\r\n\r\na", 400),
        (b"PUT /echo HTTP/1.1\r\nHost: a\r\nContent-Length: +1\r\n\r\na", 400),
        (b"PUT /echo HTTP/1.1\r\nHost: a\r\nContent-Length: 1\r\n\r\n\xff", 400),
        (b"PUT /echo HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n", 411),
        (b"PUT /echo HTTP/1.1\r\nHost: a\r\nContent-Length: 1048577\r\n\r\n", 413),
        (b"PUT /echo HTTP/1.1\r\nHost: a\r\nContent-Length: 99999999999999999999999\r\n\r\n", 413),
        (long.as_bytes(), 431),
        (open.as_bytes(), 431),
    ];
    // Oba serwery naraz, bo każdy czeka 5 sekund na utknięte połączenie.
    let check = |name: &str, srv: Server| {
        for (text, code) in cases {
            let mut c = srv.open();
            c.send(text);
            let (a, what) = (c.answer(""), String::from_utf8_lossy(&text[..text.len().min(80)]));
            assert_eq!((a.code, a.body.as_str(), a.get("Connection")), (code, "", Some("close")), "{}: {:?}", name, what);
            assert!(c.closed(), "{}: {:?}", name, what);
        }
        // Największa treść, którą serwer przyjmuje.
        let max = "a".repeat(1 << 20);
        assert_eq!(srv.ask("PUT /echo", &max).body.len(), 1 << 20, "{}", name);
        // Połączenie bez dalszego ciągu żądania serwer zamyka po 5 sekundach, a czekające na nowe żądanie zostaje.
        let (mut stuck, mut idle) = (srv.open(), srv.open());
        // Pusty wiersz po żądaniu nie jest początkiem następnego.
        idle.send(request("GET /text", "") + "\r\n");
        assert_eq!(idle.answer("").code, 200, "{}", name);
        stuck.send("GET / HTTP/1.1\r\nHost:");
        let t = Instant::now();
        assert!(stuck.closed(), "{}", name);
        assert!((4..12).contains(&t.elapsed().as_secs()), "{}: {:?}", name, t.elapsed());
        idle.send(request("GET /text", ""));
        assert_eq!(idle.answer("").code, 200, "{}", name);
    };
    std::thread::scope(|s| {
        for (name, srv) in both(&dir) {
            s.spawn(|| check(name, srv));
        }
    });
    std::fs::remove_dir_all(dir).unwrap();
}

// Czeka najwyżej 60 s, bo pierwsze budowanie przez rustc trwa kilka sekund.
fn wait_for(what: &str, mut ok: impl FnMut() -> bool) {
    for _ in 0..6000 {
        if ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("{}: za długo", what);
}

fn listens(port: u16) -> bool {
    TcpStream::connect(("127.0.0.1", port)).is_ok()
}

// Zabite `sowa` nie zostawia programu, który dalej trzyma port.
#[test]
fn zabite_polecenie() {
    let dir = project_for("zabite");
    for args in [&["run"][..], &["run", "--release"], &["run", "--watch"], &["run", "--release", "--watch"]] {
        for sig in ["-TERM", "-INT", "-HUP"] {
            let mut c = Command::new(env!("CARGO_BIN_EXE_sowa"));
            c.args(args).arg(&dir);
            let mut s = Server::start(c);
            assert_eq!(s.ask("GET /text", "").code, 200, "{:?}", args);
            kill(sig, &s.p);
            let mut end = None;
            wait_for(&format!("{:?} {}: koniec", args, sig), || {
                end = s.p.try_wait().unwrap();
                end.is_some()
            });
            let by = end.and_then(|e| std::os::unix::process::ExitStatusExt::signal(&e));
            assert!(by.is_some(), "{:?} {}: {:?}", args, sig, end);
            wait_for(&format!("{:?} {}: port", args, sig), || !listens(s.port));
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Po zmianie pliku `--watch` zatrzymuje stary serwer i uruchamia nowy.
#[test]
fn watch_uruchamia_serwer_od_nowa() {
    let dir = project_for("od_nowa");
    for args in [&["run", "--watch"][..], &["run", "--release", "--watch"]] {
        std::fs::write(dir.join("impl/web.sowa"), IMPL).unwrap();
        let mut c = Command::new(env!("CARGO_BIN_EXE_sowa"));
        c.args(args).arg(&dir);
        let s = Server::start(c);
        assert_eq!(s.ask("GET /text?a", "").body, "<b>a</b>", "{:?}", args);
        std::fs::write(dir.join("impl/web.sowa"), IMPL.replace("body: \"<b>\" +", "body: \"nowy \" +")).unwrap();
        let port = || s.log.lock().unwrap().lines().find_map(|l| l.strip_prefix("Sowa: serwer na http://127.0.0.1:")?.parse().ok());
        wait_for(&format!("{:?}: nowy serwer", args), || port().is_some());
        assert!(!listens(s.port), "{:?}: stary serwer działa", args);
        let mut c = Client(BufReader::new(TcpStream::connect(("127.0.0.1", port().unwrap())).unwrap()));
        c.send(request("GET /text?a", ""));
        assert_eq!(c.answer("GET").body, "nowy a</b>", "{:?}", args);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Projekt z serwerem, którego nikt nie uruchamia: samo `sowa check`. `web` to pola serwera w sowa.toml,
// `req` i `resp` to dalsze pola Request i dalsze odpowiedzi.
fn checked(name: &str, args: &[&str], web: &str, req: &str, resp: &str) -> Vec<String> {
    let toml = format!("[project]\nname = \"s\"\nsrc = \"src\"\nimpl = \"impl\"\n\n[resources]\nweb = {{ type = \"Server\", {} }}\n", web);
    let src = format!("type Request\n  method: Method\n  body: String\n{}\ntype Response = NotFound(body: Html){}\n\nfn main(web: Server)\n", req, resp);
    let imp = "fn main(web: Server)\n  web.serve(req => handle(req))\n\nfn handle(req: Request) -> Response\n  return NotFound(body: html\"{req.body}\")\n";
    let text = [("sowa.toml", &*toml), ("src/web.sowa", &src), ("impl/web.sowa", imp), ("impl/public/a.txt", "a"), ("docs/b.txt", "b")];
    let dir = files(&format!("serwer-{}", name), &text);
    std::os::unix::fs::symlink("public", dir.join("impl/link")).unwrap();
    let r = sowa(&dir, args, b"");
    std::fs::remove_dir_all(dir).unwrap();
    let errs: Vec<String> = r.stderr.lines().filter_map(|l| l.strip_prefix("błąd: ")).map(String::from).collect();
    assert_eq!(r.code, Some(if errs.is_empty() { 0 } else { 1 }), "{}: {}", name, r.stderr);
    errs
}

// Literówka w sowa.toml, w polu żądania albo w nazwie odpowiedzi nie może po cichu zmienić działania serwera.
#[test]
fn bledy_kompilacji() {
    const OK: &str = "listen = \"127.0.0.1:0\"";
    let toml = [
        ("listen = \"3000\"", "listen musi być adresem z portem, np. \"127.0.0.1:8080\""),
        ("listen = \"127.0.0.1:70000\"", "listen musi być adresem z portem, np. \"127.0.0.1:8080\""),
        ("cors = \"https://app.example/\"", "cors musi być adresem strony bez ścieżki, np. \"https://app.example\", albo \"*\", czyli każdą stroną"),
        ("cors = \"app.example\"", "cors musi być adresem strony"),
        ("cors = \"https://a.example, https://b.example\"", "cors musi być adresem strony"),
        ("static = \"docs\"", "static musi być katalogiem w impl/, np. \"impl/public\": wszystko, co w nim leży, widzi każdy"),
        ("static = \"impl\"", "static musi być katalogiem w impl/"),
        ("static = \"impl/../docs\"", "static musi być katalogiem w impl/"),
        ("static = \"/etc\"", "static musi być katalogiem w impl/"),
        ("static = \"impl/publc\"", "static wskazuje katalog, którego nie ma: impl/publc"),
        ("static = \"impl/web.sowa\"", "static musi być katalogiem, a jest plikiem"),
        ("static = \"impl/link\"", "static nie może prowadzić przez dowiązanie symboliczne"),
        ("statc = \"impl/public\"", "statc nie jest polem Server (są listen, cors i static)"),
    ];
    for (i, (web, what)) in toml.iter().enumerate() {
        let errs = checked(&format!("toml-{}", i), &["check"], web, "", "");
        assert!(errs.len() == 1 && errs[0].starts_with(&format!("sowa.toml:7: [resources] web: {}", what)), "{}: {:?}", web, errs);
    }
    // Dalsze pola Request, dalsze odpowiedzi i błędy (linia w src/web.sowa, treść).
    let code: [(&str, &str, &[(usize, &str)]); 8] = [
        ("  headers: String\n", "", &[(4, "serwer nie zna pola Request.headers; są method, path, query i body")]),
        ("  path: Int\n", "", &[(4, "serwer daje w Request.path String, a pole ma typ Int")]),
        ("", " | Ok(body: Html, code: Int)", &[(5, "serwer nie wysyła pola Ok.code; treść stoi w polu body")]),
        ("", " | NoContent(body: String)", &[(5, "serwer nie wysyła pola NoContent.body; ta odpowiedź nie ma treści")]),
        ("", " | Redirect", &[(5, "Redirect musi mieć pole to, czyli adres")]),
        ("", " | Ok(body: String | Bytes)", &[(5, "serwer nie wysyła Bytes; Ok.body to Html, String albo wartość, która wychodzi jako JSON")]),
        (
            "",
            " | Redirect(url: String)",
            &[(5, "serwer nie wysyła pola Redirect.url; adres stoi w polu to"), (5, "Redirect musi mieć pole to, czyli adres")],
        ),
        ("  path: String(len(α) > 0)\n  query: String\n", " | Ok(body: Html | Int | Request) | NoContent | Redirect(to: String)", &[]),
    ];
    for (i, (req, resp, want)) in code.iter().enumerate() {
        let errs = checked(&format!("kod-{}", i), &["check"], OK, req, resp);
        let want: Vec<String> = want.iter().map(|(n, m)| format!("src/web.sowa:{}: {}", n, m)).collect();
        assert_eq!(errs, want, "{}{}", req, resp);
    }
    // Nieznaną odpowiedź zgłasza miejsce, w którym dostaje ją serwer.
    let errs = checked("teapot", &["check"], OK, "", " | Teapot(body: Html)");
    let all = "Ok, Created, NoContent, Redirect, BadRequest, NotFound, InternalServerError, BadGateway, Unavailable";
    assert_eq!(errs, [format!("impl/web.sowa:2: serwer nie zna odpowiedzi Teapot; są {}", all)]);

    // Przestarzały backend dla Buna mówi, czego nie umie, zamiast odpowiadać inaczej.
    let web = format!("{}, cors = \"*\", static = \"impl/public\"", OK);
    let errs = checked("bun", &["check", "--bun"], &web, "  query: String\n", " | Ok(body: String) | Created(body: Html) | NoContent");
    for what in [
        "pola cors w Server",
        "pola static w Server",
        "pola Request.query",
        "odpowiedzi Ok z treścią inną niż Html",
        "odpowiedzi Created",
        "odpowiedzi NoContent",
    ] {
        let want = format!(": backend dla Buna jest przestarzały i nie zna {}; uruchom bez --bun", what);
        assert!(errs.iter().any(|e| e.ends_with(&want)), "brak {:?} w {:#?}", what, errs);
    }
    assert_eq!(errs.len(), 6, "{:#?}", errs);
    assert_eq!(checked("bun-dawny", &["check", "--bun"], OK, "  path: String\n", " | Ok(body: Html) | Redirect(to: String)"), [""; 0]);
}

// Czas pracy programu nie liczy się do czasu, po którym serwer zamyka bezczynne połączenie (5 s).
#[test]
fn wolne_zapytanie() {
    let src = "type Request\n  method: Method\n  path: String\n  body: String\n\ntype Response = Ok(body: String)\n\n\
        fn handle(req: Request, clock: Clock) -> Response\n\nfn main(web: Server, clock: Clock)\n";
    // Zegar chodzi co sekundę, więc 7 zmian to od 6 do 7 sekund.
    let code = "fn main(web: Server, clock: Clock)\n  web.serve(req => handle(req, clock))\n\n\
        fn handle(req: Request, clock: Clock) -> Response\n  if req.path != \"/slow\"\n    return Ok(body: \"szybko\")\n  \
        var last = clock.now()\n  var ticks = 0\n  while ticks < 7\n    now = clock.now()\n    if now != last\n      \
        last = now\n      ticks = ticks + 1\n  return Ok(body: \"wolno\")\n";
    let toml = "[project]\nname = \"wolny\"\n\n[resources]\nweb = { type = \"Server\", listen = \"127.0.0.1:0\" }\n";
    let dir = files("serwer-wolny", &[("sowa.toml", toml), ("src/web.sowa", src), ("impl/web.sowa", code)]);
    std::thread::scope(|s| {
        for (name, srv) in both(&dir) {
            s.spawn(move || {
                // Po wolnym żądaniu w tym samym kawałku zaczyna się następne, a jego reszta przychodzi później.
                let next = request("GET /next", "");
                let mut c = srv.open();
                c.send(request("GET /slow", "") + &next[..12]);
                assert_eq!(c.answer("GET /slow").body, "wolno", "{}", name);
                std::thread::sleep(Duration::from_millis(1500));
                c.send(&next[12..]);
                assert_eq!(c.answer("GET /next").body, "szybko", "{}", name);
            });
        }
    });
    std::fs::remove_dir_all(dir).unwrap();
}
