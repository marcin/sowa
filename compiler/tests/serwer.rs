// Serwer HTTP: `sowa run` i program z `sowa build` odpowiadają tak samo, bajt w bajt.
mod wspolne;
use std::io::{BufReader, Read};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};
use wspolne::serwer::*;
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
  text: String(len(value) > 0)
  done: Bool

type Response = Ok(body: Html | String | Note | List<Note>) | Created(body: Note) | NoContent
  | Redirect(to: String) | BadRequest(body: String) | NotFound(body: String)
  | UnsupportedMediaType(body: String) | InternalServerError(body: String) | BadGateway(body: String) | Unavailable(body: String)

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
    Get,    ["go-to"]     => return Redirect(to: req.query)
    Get,    ["415"]       => return UnsupportedMediaType(body: "tylko JSON")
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
  text = new.text as String(len(value) > 0) or return BadRequest(body: "text")
  id = len(db.all<Note>("notes")) + 1
  note = Note(id: id, text: text, done: new.done as Bool or false)
  db.save("notes", key: to_string(id), value: note)
  return Created(body: note)

fn change(id: String, body: String, db: Db) -> Response
  note = db.get<Note>("notes", key: id) as Note or return NotFound(body: "nie ma")
  patch = body as NotePatch or return BadRequest(body: "json")
  text = (patch.text as String or note.text) as String(len(value) > 0) or return BadRequest(body: "text")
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
            ("impl/web.impl.sowa", IMPL),
            ("impl/public/index.html", "<h1>Notatki</h1>\n"),
            ("impl/public/css/a.css", "b { color: red }\n"),
            ("impl/public/żółw.txt", "żółw"),
            ("impl/public/.ukryty", "hasło"),
        ],
    );
    std::os::unix::fs::symlink(dir.join("sowa.toml"), dir.join("impl/public/skrot.txt")).unwrap();
    dir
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
        ("GET /415", "", 415, TEXT, "tylko JSON"),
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
        // Przeglądarka czyta `\` jak `/`, więc oba początki prowadzą na inną stronę, choć adres wygląda jak ścieżka.
        let go = |to: &str| {
            let a = srv.ask(&format!("GET /go-to?{}", to), "");
            (a.code, a.get("Location").map(String::from))
        };
        for to in ["//inny.example/x", "/\\inny.example", "\\/inny.example", "\\\\inny.example", "//", "//inny.example?haslo=tajne"] {
            assert_eq!(go(to), (500, None), "{}: {}", name, to);
        }
        for to in ["/", "/a//b", "/a\\b", "/?//x", "https://inny.example/x", "x//y", ""] {
            assert_eq!(go(to), (303, Some(to.into())), "{}: {}", name, to);
        }
        std::thread::sleep(Duration::from_millis(200));
        // Log bez części adresu po `?`, a błąd programu z miejscem na stderr.
        let (log, err) = (srv.log.lock().unwrap().clone(), srv.err.lock().unwrap().clone());
        for to in [r#""//inny.example/x""#, r#""/\\inny.example""#, r#""//inny.example?…""#] {
            assert!(err.contains(&format!("przekierowanie na {} prowadzi na inną stronę", to)), "{}: {}", name, err);
        }
        assert!(!err.contains("tajne"), "{}: {}", name, err);
        assert!(log.contains("GET /nie-ma → 404 (") && !log.contains("tajne"), "{}: {}", name, log);
        assert_eq!(log.lines().filter(|l| l.contains(" → ")).count(), log.lines().count(), "{}: {}", name, log);
        assert!(err.contains("Note.text: \"\" nie jest"), "{}: {:?}", name, err);
        // `sowa run` czyta pliki strony z dysku przy każdym żądaniu, a program z `sowa build` ma je w sobie.
        std::fs::write(dir.join("impl/public/css/a.css"), "nowe").unwrap();
        let css = srv.ask("GET /css/a.css", "").body;
        assert_eq!(css, if name.starts_with("sowa run") { "nowe" } else { "b { color: red }\n" }, "{}", name);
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
    for other in &raw[1..] {
        assert_eq!(&raw[0], other);
    }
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

// Treść wysłana w kawałkach (`Transfer-Encoding: chunked`) to dla programu taka sama treść jak każda inna.
#[test]
fn tresc_w_kawalkach() {
    let dir = project_for("serwer-kawalki");
    let chunks = |sizes: &[usize], text: &str| {
        let (mut out, mut at) = (String::new(), 0);
        for n in sizes {
            out += &format!("{:x}\r\n{}\r\n", n, &text[at..at + n]);
            at += n;
        }
        assert_eq!(at, text.len());
        out + "0\r\n\r\n"
    };
    let head = "PUT /echo HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\n\r\n";
    for (name, srv) in both(&dir) {
        let mut c = srv.open();
        for (text, want) in [
            (chunks(&[], ""), ""),
            (chunks(&[3], "abc"), "abc"),
            (chunks(&[1, 10, 1], "abcdefghijkl"), "abcdefghijkl"),
            // Wielkie cyfry, zera na początku, dopiski i nagłówki po treści.
            ("000A;a=1;b=\"c d\"\r\n0123456789\r\n0;koniec\r\nX-Suma: 1\r\nY:\r\n\r\n".into(), "0123456789"),
        ] {
            c.send(head.to_string() + &text);
            assert_eq!(c.answer("").body, want, "{}: {:?}", name, text);
        }
        // Litera rozcięta między dwa kawałki.
        c.send([head.as_bytes(), b"1\r\n\xc5\r\n1\r\n\xbc\r\n0\r\n\r\n"].concat());
        assert_eq!(c.answer("").body, "ż", "{}", name);

        // Potok: następne żądanie zaczyna się tuż za ostatnim kawałkiem.
        let one = head.to_string() + &chunks(&[2, 1], "raz");
        c.send(one.clone() + &request("PUT /echo", "dwa") + &one.replace("chunked", "Chunked") + &request("GET /text?x", ""));
        for want in ["raz", "dwa", "raz", "<b>x</b>"] {
            assert_eq!(c.answer("").body, want, "{}", name);
        }

        // Po jednym bajcie, więc żądanie urywa się w każdym możliwym miejscu.
        let text = head.to_string() + "2;x\r\nab\r\n1\r\nc\r\n0\r\nX: 1\r\n\r\n" + &request("PUT /echo", "dalej");
        for b in text.bytes() {
            c.send([b]);
        }
        assert_eq!((c.answer("").body, c.answer("").body), ("abc".into(), "dalej".into()), "{}", name);

        // Klient, który przed wysłaniem treści czeka na zgodę.
        c.send(head.replace("\r\n\r\n", "\r\nExpect: 100-continue\r\n\r\n"));
        let mut go = [0; 25];
        c.0.read_exact(&mut go).unwrap();
        assert_eq!(&go, b"HTTP/1.1 100 Continue\r\n\r\n", "{}", name);
        c.send(chunks(&[3], "abc"));
        assert_eq!(c.answer("").body, "abc", "{}", name);

        // Największa treść, jednym kawałkiem i w wielu małych.
        let max = "a".repeat(1 << 20);
        for n in [1 << 20, 16] {
            c.send(head.to_string() + &chunks(&vec![n; (1 << 20) / n], &max));
            assert_eq!(c.answer("").body.len(), 1 << 20, "{}", name);
        }

        // Żądanie z 20 tysięcy kawałków, z których każdy przychodzi osobno, nie jest czytane za każdym razem od początku.
        let t = Instant::now();
        c.send(head);
        for _ in 0..20_000 {
            c.send("1\r\na\r\n");
        }
        c.send("0\r\n\r\n");
        assert_eq!(c.answer("").body.len(), 20_000, "{}", name);
        assert!(t.elapsed().as_secs() < 10, "{}: {:?}", name, t.elapsed());
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Gdy `body` ma typ `Bytes`, program dostaje treść taką, jaka przyszła, także gdy nie jest tekstem.
#[test]
fn tresc_jako_bajty() {
    let dir = files(
        "serwer-bajty",
        &[
            ("sowa.toml", "[project]\nname = \"bajty\"\n\n[resources]\nweb = { type = \"Server\", listen = \"127.0.0.1:0\" }\n"),
            (
                "src/web.sowa",
                "type Request\n  method: Method\n  path: String\n  body: Upload\n\ntype Upload = Bytes\n\ntype Response = Ok(body: String | File)\n\n\
                 fn handle(req: Request) -> Response\n\nfn main(web: Server)\n",
            ),
            (
                "impl/web.impl.sowa",
                "fn main(web: Server)\n  web.serve(req => handle(req))\n\nfn handle(req: Request) -> Response\n  match req.method, req.path\n    \
                 Put, \"/file\" => return Ok(body: File(name: \"a.bin\", content: req.body))\n    \
                 _, _ => return Ok(body: to_string(len(req.body)) + \" \" + to_hex(req.body))\n",
            ),
        ],
    );
    let whole = |line: &str, body: &[u8]| [request(line, "").replace("Length: 0", &format!("Length: {}", body.len())).as_bytes(), body].concat();
    let head = "PUT /hex HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\n\r\n".as_bytes();
    for (name, srv) in both(&dir) {
        let mut c = srv.open();
        for (body, want) in [(&b"\xff\x00\r\n"[..], "4 ff000d0a"), ("ż".as_bytes(), "2 c5bc"), (b"", "0 ")] {
            c.send(whole("PUT /hex", body));
            assert_eq!(c.answer("").body, want, "{}", name);
        }
        // W kawałkach, potokiem i po jednym bajcie.
        let one = [head, b"2\r\n\xff\x00\r\n1\r\n\xfe\r\n0\r\n\r\n"].concat();
        c.send([&one[..], &whole("PUT /hex", b"\xc5"), &one].concat());
        for want in ["3 ff00fe", "1 c5", "3 ff00fe"] {
            assert_eq!(c.answer("").body, want, "{}", name);
        }
        for b in &one {
            c.send([*b]);
        }
        assert_eq!(c.answer("").body, "3 ff00fe", "{}", name);
        // Przy GET treść jest pusta, tak jak przy `String`.
        c.send(whole("GET /hex", b"\xff"));
        assert_eq!(c.answer("").body, "0 ", "{}", name);
        // Największa treść: każdy bajt wraca taki sam.
        let max: Vec<u8> = (0..1 << 20).map(|i| (i * 7 / 3) as u8).collect();
        c.send(whole("PUT /file", &max));
        assert!(c.answer_bytes("").1 == max, "{}", name);
        c.send(whole("PUT /file", &[max, vec![0]].concat()));
        assert_eq!(c.answer("").code, 413, "{}", name);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// `max_body_mb` zmienia limit treści podanej długością i w kawałkach, ale nie limit opisów kawałków.
#[test]
fn max_body_mb() {
    let dir = files(
        "serwer-max-body",
        &[
            ("sowa.toml", "[project]\nname = \"s\"\n\n[resources]\nweb = { type = \"Server\", listen = \"127.0.0.1:0\", max_body_mb = 3 }\n"),
            ("src/web.sowa", "type Request\n  method: Method\n  path: String\n  body: String\n\ntype Response = Ok(body: Int)\n\nfn handle(req: Request) -> Response\n\nfn main(web: Server)\n"),
            ("impl/web.impl.sowa", "fn main(web: Server)\n  web.serve(req => handle(req))\n\nfn handle(req: Request) -> Response\n  return Ok(body: len(req.body))\n"),
        ],
    );
    let max = 3 << 20;
    let chunked = |n: usize| format!("PUT / HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\n\r\n{n:x}\r\n{}\r\n0\r\n\r\n", "a".repeat(n));
    for (name, srv) in both(&dir) {
        let mut c = srv.open();
        c.send(request("PUT /", &"a".repeat(max)));
        assert_eq!(c.answer("").body, max.to_string(), "{}", name);
        c.send(chunked(max));
        assert_eq!(c.answer("").body, max.to_string(), "{}", name);
        for head in [format!("Content-Length: {}\r\n\r\n", max + 1), format!("Transfer-Encoding: chunked\r\n\r\n{:x}\r\n", max + 1)] {
            let mut c = srv.open();
            c.send(format!("PUT / HTTP/1.1\r\nHost: x\r\n{head}"));
            assert_eq!(c.answer("").code, 413, "{}", name);
        }
        let notes = format!("1;{}\r\na\r\n", "b".repeat(250)).repeat(4_200);
        let mut c = srv.open();
        c.send(format!("PUT / HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\n\r\n{notes}"));
        assert_eq!(c.answer("").code, 413, "{}", name);
    }
}

// Wszystko, co dwa serwery mogłyby odczytać różnie, jest błędem i kończy połączenie.
#[test]
fn niepoprawne_zadania() {
    let dir = project_for("serwer-niepoprawne");
    let long = format!("GET / HTTP/1.1\r\nHost: x\r\nX: {}\r\n\r\n", "a".repeat(17_000));
    let open = "a".repeat(17_000);
    let chunked = "PUT /echo HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n";
    let chunk_line = format!("{}1;{}", chunked, "a".repeat(300));
    let trailer = format!("{}0\r\nX: {}", chunked, "a".repeat(17_000));
    // Dopiski do kawałków dłuższe niż największa treść.
    let notes = chunked.to_string() + &format!("1;{}\r\na\r\n", "b".repeat(250)).repeat(4_200);
    let cases: [(&[u8], u16); 39] = [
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
        (b"PUT /echo HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n1\r\n\xff\r\n0\r\n\r\n", 400),
        (b"PUT /echo HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\nContent-Length: 1\r\n\r\n1\r\na\r\n0\r\n\r\n", 400),
        (b"PUT /echo HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n", 400),
        (b"PUT /echo HTTP/1.0\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n", 400),
        (b"PUT /echo HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n\r\n", 400),
        (b"PUT /echo HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n0x1\r\na\r\n0\r\n\r\n", 400),
        (b"PUT /echo HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n1 \r\na\r\n0\r\n\r\n", 400),
        (b"PUT /echo HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n1\na\r\n0\r\n\r\n", 400),
        (b"PUT /echo HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n1\r\nab\r\n0\r\n\r\n", 400),
        (b"PUT /echo HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n0\r\nbez dwukropka\r\n\r\n", 400),
        (b"PUT /echo HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n100001\r\n", 413),
        (b"PUT /echo HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\nffffffffffffffffffffffff\r\n", 413),
        (b"PUT /echo HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: gzip, chunked\r\n\r\n0\r\n\r\n", 501),
        (chunk_line.as_bytes(), 400),
        (trailer.as_bytes(), 431),
        (notes.as_bytes(), 413),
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

fn listens(port: u16) -> bool {
    TcpStream::connect(("127.0.0.1", port)).is_ok()
}

// Bez listen serwer słucha na 127.0.0.1:7777. Port jest w teście zajęty, więc adres widać w błędzie.
#[test]
fn domyslny_adres() {
    let _busy = std::net::TcpListener::bind("127.0.0.1:7777");
    let dir = project_for("domyslny");
    std::fs::write(dir.join("sowa.toml"), TOML.replace("listen = \"127.0.0.1:0\", ", "")).unwrap();
    for args in RUNS {
        let r = sowa(&dir, args, b"");
        assert_eq!(r.code, Some(1), "{:?}: {}{}", args, r.text(), r.stderr);
        assert!(r.stderr.contains("Server: nie da się słuchać na 127.0.0.1:7777: "), "{:?}: {}", args, r.stderr);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Zabite `sowa` nie zostawia programu, który dalej trzyma port.
#[test]
fn zabite_polecenie() {
    let dir = project_for("zabite");
    let more = [&["run", "--release"][..], &["run", "--watch"], &["run", "--release", "--watch"]];
    for args in RUNS.iter().copied().chain(more) {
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
        std::fs::write(dir.join("impl/web.impl.sowa"), IMPL).unwrap();
        let mut c = Command::new(env!("CARGO_BIN_EXE_sowa"));
        c.args(args).arg(&dir);
        let s = Server::start(c);
        assert_eq!(s.ask("GET /text?a", "").body, "<b>a</b>", "{:?}", args);
        std::fs::write(dir.join("impl/web.impl.sowa"), IMPL.replace("body: \"<b>\" +", "body: \"nowy \" +")).unwrap();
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
    let body = if req.contains("  body: ") { "" } else { "  body: String\n" };
    let src = format!("type Request\n  method: Method\n{body}{}\ntype Response = NotFound(body: Html){}\n\nfn main(web: Server)\n", req, resp);
    let imp = "fn main(web: Server)\n  web.serve(req => handle(req))\n\nfn handle(req: Request) -> Response\n  return NotFound(body: html\"{req.body}\")\n";
    let text = [("sowa.toml", &*toml), ("src/web.sowa", &src), ("impl/web.impl.sowa", imp), ("impl/public/a.txt", "a"), ("docs/b.txt", "b")];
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
        ("listen = \"3000\"", "listen musi być adresem z portem, np. \"127.0.0.1:7777\""),
        ("listen = \"127.0.0.1:70000\"", "listen musi być adresem z portem, np. \"127.0.0.1:7777\""),
        ("cors = \"https://app.example/\"", "cors musi być adresem strony bez ścieżki, np. \"https://app.example\", albo \"*\", czyli każdą stroną"),
        ("cors = \"app.example\"", "cors musi być adresem strony"),
        ("cors = \"https://a.example, https://b.example\"", "cors musi być adresem strony"),
        ("static = \"docs\"", "static musi być katalogiem w impl/, np. \"impl/public\": wszystko, co w nim leży, widzi każdy"),
        ("static = \"impl\"", "static musi być katalogiem w impl/"),
        ("static = \"impl/../docs\"", "static musi być katalogiem w impl/"),
        ("static = \"/etc\"", "static musi być katalogiem w impl/"),
        ("static = \"impl/publc\"", "static wskazuje katalog, którego nie ma: impl/publc"),
        ("static = \"impl/web.impl.sowa\"", "static musi być katalogiem, a jest plikiem"),
        ("static = \"impl/link\"", "static nie może prowadzić przez dowiązanie symboliczne"),
        ("statc = \"impl/public\"", "statc nie jest polem Server (są listen, cors, static, processes, log, max_body_mb i only)"),
    ];
    for (i, (web, what)) in toml.iter().enumerate() {
        let errs = checked(&format!("toml-{}", i), &["check"], web, "", "");
        assert!(errs.len() == 1 && errs[0].starts_with(&format!("sowa.toml:7: [resources] web: {}", what)), "{}: {:?}", web, errs);
    }
    // Dalsze pola Request, dalsze odpowiedzi i błędy (linia w src/web.sowa, treść).
    let code: [(&str, &str, &[(usize, &str)]); 10] = [
        ("  address: String\n", "", &[(4, "serwer nie zna pola Request.address; są method, path, query, body, headers i cookies")]),
        ("  path: Int\n", "", &[(4, "serwer daje w Request.path String, a pole ma typ Int")]),
        ("  body: Int\n", "", &[(3, "serwer daje w Request.body String albo Bytes, a pole ma typ Int")]),
        ("", " | Ok(body: Html, code: Int)", &[(5, "serwer nie wysyła pola Ok.code; treść stoi w polu body")]),
        ("", " | NoContent(body: String)", &[(5, "serwer nie wysyła pola NoContent.body; ta odpowiedź nie ma treści")]),
        ("", " | Redirect", &[(5, "Redirect musi mieć pole to, czyli adres")]),
        ("", " | Ok(body: String | Bytes)", &[(5, "serwer nie wysyła samych Bytes; daj Ok.body typ File i odpowiedz File(name: \"faktura.pdf\", content: …)")]),
        (
            "",
            " | Redirect(url: String)",
            &[(5, "serwer nie wysyła pola Redirect.url; adres stoi w polu to"), (5, "Redirect musi mieć pole to, czyli adres")],
        ),
        (
            "",
            " | MethodNotAllowed(body: String)",
            &[
                (5, "serwer nie wysyła pola MethodNotAllowed.body; dozwolone metody stoją w polu allow"),
                (5, "MethodNotAllowed musi mieć pole allow: List<Method>, czyli listę dozwolonych metod"),
            ],
        ),
        ("  path: String(len(value) > 0)\n  query: String\n", " | Ok(body: Html | Int | Request) | NoContent | Redirect(to: String)", &[]),
    ];
    for (i, (req, resp, want)) in code.iter().enumerate() {
        let errs = checked(&format!("kod-{}", i), &["check"], OK, req, resp);
        let want: Vec<String> = want.iter().map(|(n, m)| format!("src/web.sowa:{}: {}", n, m)).collect();
        assert_eq!(errs, want, "{}{}", req, resp);
    }
    // Nagłówki i ciasteczka to rekordy, w których każde pole może nie przyjść.
    let (headers, cookies) = ("\ntype Headers\n  authorization: String | NoField\n  cookie: String | NoField\n  wiek: Int | NoField\n  żółw: String\n", "\ntype Cookies\n  session: String\n");
    let req = format!("  headers: Headers\n  cookies: Cookies\n{}{}", headers, cookies);
    assert_eq!(
        checked("rekordy", &["check"], OK, &req, " | Ok(body: Html, cookies: Cookies) | NoContent(cookies: String)"),
        [
            "src/web.sowa:9: Headers.cookie: ciasteczka są w Request.cookies, a nie w nagłówkach",
            "src/web.sowa:10: Headers.wiek musi mieć typ String | NoField, bo żądanie może przyjść bez tego",
            "src/web.sowa:11: Headers.żółw: nazwa nagłówka i ciasteczka ma tylko litery ASCII, cyfry i _",
            "src/web.sowa:11: Headers.żółw musi mieć typ String | NoField, bo żądanie może przyjść bez tego",
            "src/web.sowa:14: Cookies.session musi mieć typ String | NoField, bo żądanie może przyjść bez tego",
            "src/web.sowa:16: NoContent.cookies musi być rekordem z polem na każdą nazwę, np. session: String | NoField",
        ]
    );
    assert_eq!(
        checked("nie-rekordy", &["check"], OK, "  headers: Map<String, String>\n  cookies: String\n", ""),
        [
            "src/web.sowa:4: Request.headers musi być rekordem z polem na każdą nazwę, np. authorization: String | NoField",
            "src/web.sowa:5: Request.cookies musi być rekordem z polem na każdą nazwę, np. session: String | NoField",
        ]
    );
    // Nieznaną odpowiedź zgłasza miejsce, w którym dostaje ją serwer.
    let errs = checked("teapot", &["check"], OK, "", " | Teapot(body: Html)");
    let all = "Ok, Created, Accepted, NoContent, Redirect, BadRequest, Unauthorized, Forbidden, NotFound, MethodNotAllowed, \
        UnsupportedMediaType, InternalServerError, BadGateway, Unavailable";
    assert_eq!(errs, [format!("impl/web.impl.sowa:2: serwer nie zna odpowiedzi Teapot; są {}", all)]);
}

// Adres z treści żądania, więc może mieć też tabulator, który przeglądarka usuwa.
#[test]
fn przekierowanie_z_warunkiem() {
    let src = r#"type Request
  method: Method
  path: String
  body: String

type Response = Redirect(to: String(starts_with(value, "/"))) | NotFound(body: Html)

fn main(web: Server)
"#;
    let imp = "fn main(web: Server)\n  web.serve(req => Redirect(to: req.body))\n";
    let toml = "[project]\nname = \"dokad\"\n\n[resources]\nweb = { type = \"Server\", listen = \"127.0.0.1:0\" }\n";
    let dir = files("serwer-dokad", &[("sowa.toml", toml), ("src/web.sowa", src), ("impl/web.impl.sowa", imp)]);
    let mut run = Command::new(env!("CARGO_BIN_EXE_sowa"));
    run.arg("run").arg(&dir);
    let srv = Server::start(run);
    for (to, code, want) in [
        ("//inny.example/x", 500, None),
        ("/\\inny.example", 500, None),
        ("https://inny.example", 500, None),
        ("/\t/inny.example", 303, Some("/%09/inny.example")),
        ("/zażółć?a=1&b= x", 303, Some("/za%C5%BC%C3%B3%C5%82%C4%87?a=1&b=%20x")),
        ("/a//b", 303, Some("/a//b")),
    ] {
        let a = srv.ask("POST /", to);
        assert_eq!((a.code, a.get("Location")), (code, want), "{:?}", to);
    }
    std::fs::remove_dir_all(dir).unwrap();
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
    let dir = files("serwer-wolny", &[("sowa.toml", toml), ("src/web.sowa", src), ("impl/web.impl.sowa", code)]);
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
