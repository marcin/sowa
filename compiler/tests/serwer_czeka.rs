// Żądanie, które czeka na odpowiedź obcego serwera, nie zatrzymuje następnych. Dane, których dotknęło przed wysłaniem
// i które zapisze po nim, są do jego końca jego: nic nie wychodzi dwa razy i żaden zapis nie ginie.
mod wspolne;
use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use wspolne::serwer::*;
use wspolne::*;

const SRC: &str = r#"type Request
  method: Method
  path: String
  body: String

type Named
  name: String(len(value) > 0)

type Response = Ok(body: String | Int | Named | List<Int>) | NoContent | BadRequest(body: String)
  | NotFound(body: String) | BadGateway(body: String) | Unavailable(body: String)

fn handle(req: Request, db: Db, other: Db, api: Http, mail: Mailer, files: Files, threads: Threads) -> Response

fn main(db: Db, other: Db, api: Http, mail: Mailer, files: Files, threads: Threads, web: Server)
"#;

const IMPL: &str = r#"fn main(db: Db, other: Db, api: Http, mail: Mailer, files: Files, threads: Threads, web: Server)
  web.serve(req => handle(req, db, other, api, mail, files, threads))

fn handle(req: Request, db: Db, other: Db, api: Http, mail: Mailer, files: Files, threads: Threads) -> Response
  match req.method, segments(req.path)
    Get,  ["list", c]         => return Ok(body: db.all<Int>(c))
    Get,  [c, key]            => return Ok(body: db.get<Int>(c, key: key) as Int or return NotFound(body: key))
    Put,  [c, key]            =>
      db.save(c, key: key, value: len(req.body))
      return NoContent
    Post, ["send", key]       => return send(key, db, api)
    Post, ["add", key]        => return add(key, db, api)
    Post, ["cross", a, b]     => return cross(a, b, db, api)
    Post, ["inside", key]     => return inside(key, db, api)
    Post, ["bump", key]       => return bump(key, db, api)
    Post, ["both", key]       => return both(key, db, other)
    Post, ["hold", key]       => return hold(key, other, api)
    Post, ["nested", key]     => return nested(key, db, other)
    Post, ["once", key]       => return once(key, db, api)
    Get,  ["other", c, key]   => return Ok(body: other.get<Int>(c, key: key) as Int or return NotFound(body: key))
    Post, ["get", key]        => return Ok(body: ask("/" + key, api))
    Post, ["pair", key]       =>
      hidden = [k => len(threads.map(["a", "b"], x => ask("/" + k + x, api)))]
      done = db.transaction(tx =>
        parts = at([key].map(at(hidden, 0)), 0)
        tx.save("log", key: key, value: parts)
        return parts
      ) as Int or return Unavailable(body: "baza")
      return Ok(body: done)
    Post, ["file", key]       =>
      match files.write(key + ".txt", "ślad")
        FileError => return Unavailable(body: "plik")
        _         => return keep(key, db, api)
    Post, ["save", key]       =>
      db.save("docs", key: key, value: 5)
      return Ok(body: ask("/" + key, api))
    Post, ["fan", key]        =>
      parts = threads.map(["a", "b", "c"], x => ask("/" + key + x, api))
      return Ok(body: join(parts, " ") + " " + ask("/" + key + "d", api))
    Post, ["error", key]      =>
      answer = ask("/" + key, api)
      return Ok(body: Named(name: req.body))
    Post, ["deep", key]       =>
      answer = ask("/" + key, api)
      return Ok(body: deep(len(req.body) * 100000))
    // Nie poddaje się: po błędzie pyta jeszcze raz.
    Post, ["again", key]      =>
      var answer = "HttpError"
      while answer == "HttpError"
        answer = ask("/" + key, api)
      return Ok(body: answer)
    Post, ["long", key]       => return Ok(body: long(key, 0))
    Post, ["mail", key]       =>
      match mail.send(key + "@example.com", "Temat", html"<b>Treść</b>")
        Sent => return Ok(body: "wysłane")
        _    => return BadGateway(body: "poczta")
    _ => return NotFound(body: req.path)

fn keep(key: String, db: Db, api: Http) -> Response
  answer = ask("/" + key, api)
  db.save("docs", key: key, value: 7)
  return Ok(body: answer)

// Dwa kliknięcia „wyślij”.
fn send(key: String, db: Db, api: Http) -> Response
  state = db.get<Int>("docs", key: key) as Int or return NotFound(body: key)
  if state == 1
    return BadRequest(body: "już wysłane")
  answer = ask("/" + key, api)
  db.save("docs", key: key, value: 1)
  return Ok(body: answer)

// Zapis po wysłaniu w transakcji, która czyta dane jeszcze raz.
fn add(key: String, db: Db, api: Http) -> Response
  answer = ask("/" + key, api)
  done = db.transaction(tx =>
    old = tx.get<Int>("docs", key: "sum") as Int or 0
    tx.save("docs", key: "sum", value: old + 1)
    return old + 1
  ) as Int or return Unavailable(body: "baza")
  return Ok(body: done)

fn cross(a: String, b: String, db: Db, api: Http) -> Response
  mine = db.get<Int>("docs", key: a) as Int or 0
  answer = ask("/" + a, api)
  db.save("docs", key: b, value: mine + 10)
  return Ok(body: answer)

// `check` zabrania czekać w transakcji, ale nie śledzi lambdy schowanej w liście. Taki program też ma działać.
fn inside(key: String, db: Db, api: Http) -> Response
  hidden = [k => ask("/" + k, api)]
  done = db.transaction(tx =>
    old = tx.get<Int>("docs", key: key) as Int or 0
    answer = [key].map(at(hidden, 0))
    tx.save("docs", key: key, value: old + 1)
    return old + 1
  ) as Int or return Unavailable(body: "baza")
  return Ok(body: done)

// Wysyła w transakcji, zanim dotknie danych.
fn bump(key: String, db: Db, api: Http) -> Response
  hidden = [k => ask("/b" + k, api)]
  done = db.transaction(tx =>
    answer = at([key].map(at(hidden, 0)), 0)
    tx.save("docs", key: key, value: 5)
    return len(answer)
  ) as Int or return Unavailable(body: "baza")
  return Ok(body: done)

// Zapis do drugiej bazy w środku transakcji zostaje od razu.
fn both(key: String, db: Db, other: Db) -> Response
  done = db.transaction(tx =>
    old = other.get<Int>("m", key: key) as Int or 0
    other.save("m", key: key, value: old + 1)
    tx.save("docs", key: key, value: 2)
    return old + 1
  ) as Int or return Unavailable(body: "baza")
  return Ok(body: done)

// Wysyła w transakcji, jeśli klucza jeszcze nie ma, a potem drugi raz poza nią.
fn once(key: String, db: Db, api: Http) -> Response
  hidden = [k => ask("/" + k, api)]
  done = db.transaction(tx =>
    old = tx.get<Int>("docs", key: key) as Int or 0
    if old > 0
      return "było"
    return at([key].map(at(hidden, 0)), 0)
  ) as String or return Unavailable(body: "baza")
  return Ok(body: done + " " + ask("/late" + key, api))

fn hold(key: String, other: Db, api: Http) -> Response
  old = other.get<Int>("c", key: key) as Int or 0
  answer = ask("/" + key, api)
  other.save("c", key: key, value: old + 1)
  return Ok(body: answer)

// Transakcja w transakcji innej bazy, a na końcu błąd programu: dzielenie przez zero.
fn nested(key: String, db: Db, other: Db) -> Response
  other.save("pre", key: key, value: 1)
  done = db.transaction(tx =>
    tx.save("log", key: key, value: 1)
    zero = other.transaction(o =>
      o.save("c", key: key, value: 7)
      return 0
    ) as Int or return 0
    return 10 % zero
  ) as Int or return Unavailable(body: "baza")
  return Ok(body: done)

fn ask(path: String, api: Http) -> String
  match api.post(path, "x")
    HttpResponse r => return r.body
    HttpError => return "HttpError"

// Nigdy się nie kończy.
fn long(key: String, from: Int) -> Int
  var n = from
  while key != to_string(n % 7)
    n = (n + 1) % 1000000
  return n

fn deep(n: Int) -> Int
  if n == 0
    return 0
  return 1 + deep(n - 1)
"#;

// Obcy serwer: odpowiada ścieżką, ale dopiero, gdy test ją przepuści. Zapisuje, co i w jakiej kolejności przyszło.
struct Far {
    port: u16,
    state: Arc<(Mutex<(Vec<String>, HashSet<String>)>, Condvar)>,
}
impl Far {
    fn new() -> Far {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let far = Far { port: l.local_addr().unwrap().port(), state: Arc::default() };
        let state = far.state.clone();
        std::thread::spawn(move || {
            for c in l.incoming() {
                let (c, state) = (c.unwrap(), state.clone());
                std::thread::Builder::new().stack_size(128 << 10).spawn(move || Far::one(c, &state)).unwrap();
            }
        });
        far
    }
    fn one(mut c: TcpStream, state: &(Mutex<(Vec<String>, HashSet<String>)>, Condvar)) {
        let mut from = BufReader::new(c.try_clone().unwrap());
        let (mut first, mut len) = (String::new(), 0);
        from.read_line(&mut first).unwrap();
        loop {
            let mut line = String::new();
            if from.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                break;
            }
            if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                len = n.trim().parse().unwrap();
            }
        }
        from.read_exact(&mut vec![0; len]).unwrap();
        let path = first.split(' ').nth(1).unwrap_or_default().to_string();
        let mut s = state.0.lock().unwrap();
        s.0.push(path.clone());
        state.1.notify_all();
        while !s.1.contains(&path) && !s.1.contains("*") {
            s = state.1.wait(s).unwrap();
        }
        drop(s);
        let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}", path.len(), path);
    }
    fn open(&self, path: &str) {
        self.state.0.lock().unwrap().1.insert(path.into());
        self.state.1.notify_all();
    }
    fn close(&self) {
        *self.state.0.lock().unwrap() = Default::default();
    }
    // Czeka, aż ścieżka przyjdzie `n` razy.
    fn came(&self, path: &str, n: usize) {
        let s = self.state.0.lock().unwrap();
        let few = |s: &mut (Vec<String>, HashSet<String>)| s.0.iter().filter(|p| *p == path).count() < n;
        let got = self.state.1.wait_timeout_while(s, Duration::from_secs(20), few).unwrap();
        assert!(!got.1.timed_out(), "{} nie przyszło {} razy", path, n);
    }
    fn count(&self, path: &str) -> usize {
        self.state.0.lock().unwrap().0.iter().filter(|p| *p == path).count()
    }
}

// Najprostszy serwer SMTP: przyjmuje wszystko, ale koniec wiadomości potwierdza dopiero po `go`.
fn smtp(go: Arc<(Mutex<bool>, Condvar)>) -> (u16, Arc<Mutex<usize>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let (port, got) = (l.local_addr().unwrap().port(), Arc::new(Mutex::new(0)));
    let all = got.clone();
    std::thread::spawn(move || {
        for c in l.incoming() {
            let (mut c, all, go) = (c.unwrap(), all.clone(), go.clone());
            std::thread::spawn(move || {
                let mut from = BufReader::new(c.try_clone().unwrap());
                c.write_all(b"220 test\r\n").unwrap();
                let mut data = false;
                let mut line = String::new();
                while from.read_line(&mut line).is_ok_and(|n| n > 0) {
                    let l = std::mem::take(&mut line);
                    let answer: &[u8] = match l.trim_end() {
                        "." if data => {
                            *all.lock().unwrap() += 1;
                            let open = go.0.lock().unwrap();
                            drop(go.1.wait_while(open, |o| !*o).unwrap());
                            data = false;
                            b"250 ok\r\n"
                        }
                        _ if data => continue,
                        "DATA" => {
                            data = true;
                            b"354 dalej\r\n"
                        }
                        "QUIT" => b"221 koniec\r\n",
                        _ => b"250 ok\r\n",
                    };
                    if c.write_all(answer).is_err() {
                        break;
                    }
                }
            });
        }
    });
    (port, got)
}

fn project_for(name: &str, db: &str, api: u16, mail: u16) -> PathBuf {
    let other = db.replace("dane", "drugie");
    let toml = format!(
        r#"[project]
name = "czeka"

[resources]
db = {{ type = "Db", url = "{db}" }}
other = {{ type = "Db", url = "{other}" }}
api = {{ type = "Http", url = "http://127.0.0.1:{api}" }}
mail = {{ type = "Mailer", server = "127.0.0.1:{mail}", from = "sklep@example.com" }}
files = {{ type = "Files", dir = "." }}
threads = {{ type = "Threads" }}
web = {{ type = "Server", listen = "127.0.0.1:0" }}
"#
    );
    files(name, &[("sowa.toml", &toml), ("src/web.sowa", SRC), ("impl/web.impl.sowa", IMPL)])
}

// Wysyła żądanie i nie czeka na odpowiedź.
fn ask(srv: &Server, line: &str, body: &str) -> Client {
    let mut c = srv.open();
    c.send(request(line, body));
    c
}
fn body(mut c: Client) -> (u16, String) {
    let a = c.answer("POST");
    (a.code, a.body)
}
// Przez chwilę nie ma odpowiedzi.
fn silent(c: &mut Client) -> bool {
    c.0.get_ref().set_read_timeout(Some(Duration::from_millis(150))).unwrap();
    let r = c.0.fill_buf().is_err();
    c.0.get_ref().set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    r
}
fn ok(s: &str) -> (u16, String) {
    (200, s.into())
}

#[test]
fn inne_zadania_nie_czekaja() {
    let far = Far::new();
    let go = Arc::new((Mutex::new(false), Condvar::new()));
    let (smtp, mails) = smtp(go.clone());
    let dir = project_for("czeka-inne", "memory", far.port, smtp);
    for (name, srv) in both(&dir) {
        far.close();
        *go.0.lock().unwrap() = false;
        *mails.lock().unwrap() = 0;
        srv.ask("PUT /docs/1", "abc");
        // Dziesięć żądań czeka na sieć, jedno na pocztę, a jedno wysyła kilka zapytań naraz.
        let slow: Vec<Client> = (0..10).map(|i| ask(&srv, &format!("POST /get/s{}", i), "")).collect();
        (0..10).for_each(|i| far.came(&format!("/s{}", i), 1));
        let mail = ask(&srv, "POST /mail/ala", "");
        let fan = ask(&srv, "POST /fan/f", "");
        far.came("/fa", 1);
        // W innych silnikach threads.map idzie po kolei.
        if name == "sowa build" {
            far.came("/fb", 1);
            far.came("/fc", 1);
        }
        wait_for("poczta", || *mails.lock().unwrap() == 1);
        // Pozostałe idą dalej: odczyt, zapis i kilka żądań wysłanych razem, z których środkowe czeka.
        let t = Instant::now();
        assert_eq!(srv.ask("GET /docs/1", "").body, "3", "{}", name);
        assert_eq!(srv.ask("PUT /docs/2", "ab").code, 204, "{}", name);
        let mut c = srv.open();
        c.send(request("GET /docs/1", "") + &request("POST /get/mid", "") + &request("GET /docs/2", ""));
        assert_eq!(c.answer("GET").body, "3", "{}", name);
        assert!(t.elapsed() < Duration::from_secs(5), "{}: {:?}", name, t.elapsed());
        assert!(silent(&mut c), "{}", name);
        far.open("/mid");
        assert_eq!((c.answer("POST").body, c.answer("GET").body), ("/mid".into(), "2".into()), "{}", name);
        // Odpowiedzi w innej kolejności niż żądania.
        for (i, c) in slow.into_iter().enumerate().rev() {
            far.open(&format!("/s{}", i));
            assert_eq!(body(c), ok(&format!("/s{}", i)), "{}", name);
        }
        ["/fc", "/fa", "/fb"].iter().for_each(|p| far.open(p));
        far.came("/fd", 1);
        far.open("/fd");
        assert_eq!(body(fan), ok("/fa /fb /fc /fd"), "{}", name);
        *go.0.lock().unwrap() = true;
        go.1.notify_all();
        assert_eq!(body(mail), ok("wysłane"), "{}", name);
        let (log, err) = srv.stop();
        assert_eq!(log.matches("POST /get/s").count(), 10, "{}: {}", name, log);
        assert!(err.lines().all(|l| l.starts_with("uwaga: ")), "{}: {}", name, err);
    }
}

// Ten sam klucz: drugie żądanie czeka na koniec pierwszego i widzi jego zapis. Inny klucz nie czeka.
fn same_key(name: &str, srv: &Server, far: &Far) {
    far.close();
    for k in ["1", "2", "3", "a", "b"] {
        srv.ask(&format!("PUT /docs/{}", k), "");
    }
    let first = ask(srv, "POST /send/1", "");
    far.came("/1", 1);
    let mut second = ask(srv, "POST /send/1", "");
    let mut save = ask(srv, "PUT /docs/1", "12345");
    let other = ask(srv, "POST /send/2", "");
    far.came("/2", 1);
    assert!(silent(&mut second) && silent(&mut save), "{}", name);
    // Zwykły odczyt nie czeka.
    assert_eq!(srv.ask("GET /docs/1", "").body, "0", "{}", name);
    far.open("/2");
    assert_eq!(body(other), ok("/2"), "{}", name);
    far.open("/1");
    assert_eq!(body(first), ok("/1"), "{}", name);
    assert_eq!(body(second), (400, "już wysłane".into()), "{}", name);
    assert_eq!(save.answer("PUT").code, 204, "{}", name);
    assert_eq!((far.count("/1"), srv.ask("GET /docs/1", "").body), (1, "5".into()), "{}", name);

    // Dwadzieścia kliknięć naraz: jedna wysyłka.
    let all: Vec<Client> = (0..20).map(|_| ask(srv, "POST /send/3", "")).collect();
    far.came("/3", 1);
    far.open("/3");
    let got: Vec<u16> = all.into_iter().map(|c| body(c).0).collect();
    assert_eq!((got.iter().filter(|c| **c == 200).count(), got.iter().filter(|c| **c == 400).count()), (1, 19), "{}", name);
    assert_eq!(far.count("/3"), 1, "{}", name);

    // Transakcja po wysłaniu: trzydzieści równoległych, żadna nie ginie.
    let all: Vec<Client> = (0..30).map(|i| ask(srv, &format!("POST /add/t{}", i), "")).collect();
    (0..30).for_each(|i| far.came(&format!("/t{}", i), 1));
    far.open("*");
    let mut got: Vec<i32> = all.into_iter().map(|c| body(c).1.parse().unwrap()).collect();
    got.sort();
    assert_eq!(got, (1..=30).collect::<Vec<_>>(), "{}", name);

    // Każde trzyma to, co drugie chce zapisać. Nie czekają na siebie bez końca, a każde wysyła raz.
    far.close();
    let (x, y) = (ask(srv, "POST /cross/a/b", ""), ask(srv, "POST /cross/b/a", ""));
    far.came("/a", 1);
    far.came("/b", 1);
    far.open("*");
    let (x, y) = (body(x), body(y));
    assert!([x.0, y.0].contains(&200), "{}: {:?} {:?}", name, x, y);
    assert_eq!((far.count("/a"), far.count("/b")), (1, 1), "{}", name);

    // Wysłanie w środku transakcji dalej działa, choć wtedy czekają wszyscy.
    assert_eq!(body(ask(srv, "POST /inside/i", "")), ok("1"), "{}", name);
    assert_eq!(body(ask(srv, "POST /inside/i", "")), ok("2"), "{}", name);
    assert_eq!(far.count("/i"), 2, "{}", name);

    // Transakcja, która sama coś wysyła, czeka najpierw, aż nikt inny nie trzyma danych. Inaczej zapisałaby to, co
    // pierwsze żądanie zapisze po swoim wysłaniu, i wyszłoby ono drugi raz. Następne żądania czekają za nią.
    far.close();
    srv.ask("PUT /docs/1", "");
    srv.ask("PUT /docs/2", "");
    let first = ask(srv, "POST /send/1", "");
    far.came("/1", 1);
    let mut inner = ask(srv, "POST /bump/1", "");
    assert!(silent(&mut inner), "{}", name);
    let mut next = ask(srv, "POST /send/2", "");
    assert!(silent(&mut next), "{}", name);
    assert_eq!((far.count("/b1"), far.count("/2")), (0, 0), "{}", name);
    far.open("/1");
    assert_eq!(body(first), ok("/1"), "{}", name);
    far.came("/b1", 1);
    far.open("/b1");
    assert_eq!(body(inner), ok("3"), "{}", name);
    far.came("/2", 1);
    far.open("/2");
    assert_eq!(body(next), ok("/2"), "{}", name);
    assert_eq!(srv.ask("GET /docs/1", "").body, "5", "{}", name);
    assert_eq!((far.count("/1"), far.count("/b1"), far.count("/2")), (1, 1, 1), "{}", name);

    // Transakcja, która po czekaniu nie ma już czego wysyłać, przestaje wstrzymywać innych, gdy się skończy.
    far.close();
    srv.ask("PUT /docs/c1", "");
    let first = ask(srv, "POST /cross/c1/c2", "");
    far.came("/c1", 1);
    let mut once = ask(srv, "POST /once/c2", "");
    assert!(silent(&mut once), "{}", name);
    far.open("/c1");
    assert_eq!(body(first), ok("/c1"), "{}", name);
    far.came("/latec2", 1);
    far.open("/free");
    assert_eq!(body(ask(srv, "POST /get/free", "")), ok("/free"), "{}", name);
    far.open("/latec2");
    assert_eq!((body(once), far.count("/c2")), (ok("było /latec2"), 0), "{}", name);

    // Dwie bazy: zapis do drugiej w środku transakcji robi się raz, choć transakcja trafia na cudze dane.
    srv.ask("PUT /docs/u", "");
    let first = ask(srv, "POST /send/u", "");
    far.came("/u", 1);
    let mut two = ask(srv, "POST /both/u", "");
    assert!(silent(&mut two), "{}", name);
    far.open("/u");
    assert_eq!((body(first), body(two)), (ok("/u"), ok("1")), "{}", name);
    assert_eq!((srv.ask("GET /other/m/u", "").body, srv.ask("GET /docs/u", "").body), ("1".into(), "2".into()), "{}", name);

    // Żądanie nie czeka z otwartą transakcją, więc jej cofnięcie nie zabiera cudzego zapisu.
    let first = ask(srv, "POST /hold/v", "");
    far.came("/v", 1);
    let mut nested = ask(srv, "POST /nested/v", "");
    assert!(silent(&mut nested), "{}", name);
    assert_eq!(srv.ask("PUT /docs/v", "abcd").code, 204, "{}", name);
    far.open("/v");
    assert_eq!((body(first), body(nested).0), (ok("/v"), 500), "{}", name);
    assert_eq!((srv.ask("GET /docs/v", "").body, srv.ask("GET /other/c/v", "").body), ("4".into(), "7".into()), "{}", name);
    assert_eq!(srv.ask("GET /log/v", "").code, 404, "{}", name);

    // Plik zapisany przed wysłaniem powstaje raz, a zapis w bazie zrobiony przed wysłaniem widać w trakcie.
    far.close();
    let (f, s) = (ask(srv, "POST /file/p", ""), ask(srv, "POST /save/q", ""));
    far.came("/p", 1);
    far.came("/q", 1);
    assert_eq!(srv.ask("GET /docs/q", "").body, "5", "{}", name);
    far.open("*");
    assert_eq!((body(f), body(s)), (ok("/p"), ok("/q")), "{}", name);
    assert_eq!(srv.ask("GET /docs/p", "").body, "7", "{}", name);
}

#[test]
fn dane_zadania_ktore_czeka() {
    let far = Far::new();
    let dir = project_for("czeka-dane", "memory", far.port, 1);
    for (name, srv) in both(&dir) {
        same_key(name, &srv, &far);
        let (_, err) = srv.stop();
        // Najwyżej jedno z pary, która trzymała sobie dane nawzajem.
        assert!(err.matches("wartość zmieniła się").count() <= 1, "{}: {}", name, err);
    }
}

#[test]
fn baza_w_pliku() {
    let far = Far::new();
    let dir = project_for("czeka-plik", "sqlite:dane.db", far.port, 1);
    for exe in build(&dir) {
        let _ = std::fs::remove_file(dir.join("dane.db"));
        let mut c = Command::new(&exe);
        c.current_dir(&dir);
        let srv = Server::start(c);
        same_key("plik", &srv, &far);
        // Podczas czekania baza jest wolna dla innych programów.
        far.close();
        let wait = ask(&srv, "POST /save/z", "");
        far.came("/z", 1);
        sql(&dir.join("dane.db"), "INSERT INTO sowa_kv VALUES ('docs', 'obcy', '9')");
        assert_eq!(srv.ask("GET /docs/obcy", "").body, "9");
        far.open("*");
        assert_eq!(body(wait), ok("/z"));
        srv.stop();
        for end in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(dir.join(format!("dane.db{}", end)));
            let _ = std::fs::remove_file(dir.join(format!("drugie.db{}", end)));
        }
    }
}

// Błąd programu po odpowiedzi z sieci dotyczy tylko jego żądania, a klient, który się rozłączył, nikomu nie szkodzi.
#[test]
fn bledy_i_rozlaczenia() {
    let far = Far::new();
    let dir = project_for("czeka-bledy", "memory", far.port, 1);
    for (name, srv) in both(&dir) {
        far.close();
        let bad = ask(&srv, "POST /error/e", "");
        let gone = ask(&srv, "POST /send/g", "");
        drop(gone);
        srv.ask("PUT /docs/g", "");
        let gone = ask(&srv, "POST /send/g", "");
        let fine = ask(&srv, "POST /get/h", "");
        ["/e", "/g", "/h"].iter().for_each(|p| far.came(p, 1));
        drop(gone);
        let again = ask(&srv, "POST /send/g", "");
        far.open("*");
        assert_eq!(body(bad), (500, "Błąd programu.".into()), "{}", name);
        assert_eq!(body(fine), ok("/h"), "{}", name);
        assert_eq!(body(again).0, 400, "{}", name);
        // Głęboka rekurencja na stosie żądania mieści się tak samo jak bez Http.
        assert_eq!(body(ask(&srv, "POST /deep/d", "x")), ok("100000"), "{}", name);
        assert_eq!(srv.ask("GET /docs/g", "").body, "1", "{}", name);
        let (_, err) = srv.stop();
        assert!(!err.contains("panicked"), "{}: {}", name, err);
    }
    // Rekurencja bez końca: w `sowa run` to błąd jednego żądania, a skompilowany program kończy pracę z tym samym
    // komunikatem.
    for (name, mut srv) in both(&dir) {
        let mut c = ask(&srv, "POST /deep/d", &"x".repeat(1000));
        if name == "sowa run" {
            assert_eq!(c.answer("POST").code, 500);
            assert_eq!(srv.ask("GET /list/docs", "").code, 200);
        } else {
            assert_eq!(srv.p.wait().unwrap().code(), Some(1), "{}", name);
        }
        wait_for("komunikat", || srv.err.lock().unwrap().contains("zbyt głęboka rekurencja\n"));
    }
}

// max_request_seconds: czekanie na sieć kończy się o czasie zwykłym błędem, a program, który liczy bez przerwy, kończy
// pracę. Bez limitu czekałby tu dziesięć sekund.
#[test]
fn limit_czasu_zadania() {
    let far = Far::new();
    let (smtp, mails) = smtp(Arc::default());
    let dir = project_for("czeka-limit", "memory", far.port, smtp);
    let toml = std::fs::read_to_string(dir.join("sowa.toml")).unwrap();
    std::fs::write(dir.join("sowa.toml"), toml + "\n[program]\nmax_request_seconds = 1\n").unwrap();
    for (name, mut srv) in both(&dir) {
        far.close();
        srv.ask("PUT /docs/w", "");
        let t = Instant::now();
        let soft = ask(&srv, "POST /get/a", "");
        let hard = ask(&srv, "POST /again/b", "");
        // Serwer pocztowy milczy po treści wiadomości, a naraz wychodzą 32. Te z kolejki też kończą się o czasie.
        *mails.lock().unwrap() = 0;
        let letters: Vec<Client> = (0..40).map(|i| ask(&srv, &format!("POST /mail/m{}", i), "")).collect();
        let inside = ask(&srv, "POST /send/w", "");
        far.came("/w", 1);
        // To żądanie czeka na koniec poprzedniego, a potem nie ma już czasu.
        let blocked = ask(&srv, "POST /send/w", "");
        assert_eq!(srv.ask("GET /docs/w", "").body, "0", "{}", name);
        let out = *mails.lock().unwrap();
        assert!(out <= 32 || t.elapsed() > Duration::from_millis(900), "{}: {}", name, out);
        assert_eq!(body(soft), ok("HttpError"), "{}", name);
        assert_eq!(body(hard), (503, "Żądanie trwało za długo.".into()), "{}", name);
        // Po błędzie sieci program może jeszcze zapisać wynik.
        assert_eq!(body(inside), ok("HttpError"), "{}", name);
        assert!(matches!(body(blocked).0, 400 | 503), "{}", name);
        for c in letters {
            assert_eq!(body(c), (502, "poczta".into()), "{}", name);
        }
        let took = t.elapsed();
        assert!(took > Duration::from_millis(900) && took < Duration::from_secs(4), "{}: {:?}", name, took);
        assert_eq!(far.count("/b"), 1, "{}", name);
        assert_eq!(srv.ask("GET /docs/w", "").body, "1", "{}", name);
        // Milczący serwer pocztowy nie przedłuża limitu. Libcurl w Linuksie bywa starszy i liczy tu pełne sekundy.
        if cfg!(target_os = "macos") {
            let quick = (0..3).any(|_| {
                let t = Instant::now();
                assert_eq!(body(ask(&srv, "POST /mail/ola", "")), (502, "poczta".into()), "{}", name);
                t.elapsed() < Duration::from_millis(1700)
            });
            assert!(quick, "{}", name);
        }
        // threads.map w transakcji czeka, trzymając wątek, ale to nie jest liczenie.
        far.open("/pa");
        assert_eq!(body(ask(&srv, "POST /pair/p", "")), ok("2"), "{}", name);
        let _long = ask(&srv, "POST /long/x", "");
        let t = Instant::now();
        let code = srv.p.wait().unwrap().code();
        assert!(t.elapsed() < Duration::from_secs(4), "{}: {:?}", name, t.elapsed());
        wait_for("komunikat", || srv.err.lock().unwrap().contains("serwer kończy pracę"));
        let err = srv.err.lock().unwrap().clone();
        assert_eq!(code, Some(124), "{}: {}", name, err);
        for want in [
            "żądanie trwało dłużej niż 1 s (max_request_seconds w sowa.toml)",
            "[sowa] żądanie liczyło bez przerwy dłużej niż 1 s (max_request_seconds w sowa.toml); serwer kończy pracę\n",
        ] {
            assert!(err.contains(want), "{}: {}", name, err);
        }
    }
}

// Obcy serwer ma na odpowiedź dziesięć sekund, ale nie liczy się czas, gdy transakcja z wysłaniem trzymała wątek i nikt
// tej odpowiedzi nie odbierał. Inaczej program uznałby, że wysłanie się nie udało, i wysłał drugi raz.
#[test]
fn dziesiec_sekund_na_odpowiedz() {
    let far = Far::new();
    let dir = project_for("czeka-dlugo", "memory", far.port, 1);
    let exe = build(&dir).remove(0);
    let start = || {
        let mut c = Command::new(&exe);
        c.current_dir(&dir);
        Server::start(c)
    };
    let (srv, calm) = (start(), start());
    let t = Instant::now();
    let never = ask(&calm, "POST /get/never", "");
    let (during, after) = (ask(&srv, "POST /get/during", ""), ask(&srv, "POST /get/after", ""));
    ["/never", "/during", "/after"].iter().for_each(|p| far.came(p, 1));
    std::thread::sleep(Duration::from_millis(1500));
    let inside = ask(&srv, "POST /inside/i", "");
    far.came("/i", 1);
    far.open("/during");
    std::thread::sleep(Duration::from_millis(9200));
    far.open("/i");
    assert_eq!(body(inside), ok("1"));
    assert_eq!(body(during), ok("/during"));
    std::thread::sleep(Duration::from_millis(500));
    far.open("/after");
    assert_eq!(body(after), ok("/after"));
    // Bez takiej przerwy czekanie kończy się po dziesięciu sekundach.
    assert_eq!(body(never), ok("HttpError"));
    assert!(t.elapsed() > Duration::from_secs(10) && t.elapsed() < Duration::from_secs(16), "{:?}", t.elapsed());
}

// Osiemset żądań czeka naraz, a serwer dalej odpowiada od razu. Tysiąc wiadomości w kolejce nie zatrzymuje Http.
#[test]
fn osiemset_naraz() {
    let far = Far::new();
    let go = Arc::new((Mutex::new(false), Condvar::new()));
    let (smtp, _) = smtp(go.clone());
    let dir = project_for("czeka-wiele", "memory", far.port, smtp);
    let exe = build(&dir).remove(0);
    let mut c = Command::new("sh");
    c.args(["-c", "ulimit -n 8000; exec \"$0\""]).arg(exe).current_dir(&dir);
    let srv = Server::start(c);
    srv.ask("PUT /docs/1", "abc");
    // Test sam też ma ograniczoną liczbę plików: połączenie klienta i dwa końce po stronie obcego serwera.
    unsafe extern "C" {
        fn setrlimit(what: i32, l: *const [u64; 2]) -> i32;
    }
    let what = if cfg!(target_os = "macos") { 8 } else { 7 };
    assert_eq!(unsafe { setrlimit(what, &[8000, 8000]) }, 0);
    let mut all = vec![];
    for i in 0..800 {
        all.push(ask(&srv, &format!("POST /get/n{}", i), ""));
        // Kolejka nowych połączeń w systemie mieści około stu.
        if i % 50 == 49 {
            (i - 49..=i).for_each(|i| far.came(&format!("/n{}", i), 1));
        }
    }
    let t = Instant::now();
    (0..50).for_each(|_| assert_eq!(srv.ask("GET /docs/1", "").body, "3"));
    assert!(t.elapsed() < Duration::from_secs(1), "{:?}", t.elapsed());
    far.open("*");
    for (i, c) in all.into_iter().enumerate() {
        assert_eq!(body(c), ok(&format!("/n{}", i)));
    }
    let mut all = vec![];
    for i in 0..1000 {
        all.push(ask(&srv, &format!("POST /mail/p{}", i), ""));
        if i % 50 == 49 {
            assert_eq!(srv.ask("GET /docs/1", "").body, "3");
        }
    }
    let t = Instant::now();
    assert_eq!(body(ask(&srv, "POST /get/po", "")), ok("/po"));
    assert!(t.elapsed() < Duration::from_secs(1), "{:?}", t.elapsed());
    *go.0.lock().unwrap() = true;
    go.1.notify_all();
    for c in all {
        assert_eq!(body(c), ok("wysłane"));
    }
}
