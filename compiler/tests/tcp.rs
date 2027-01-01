// Tcp: połączenie z jednym serwerem z sowa.toml, od razu (vm.rs) i w gotowym programie, oraz atrapa w `sowa test`.
// TLS i cały protokół bazy sprawdza postgres.rs.
mod wspolne;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};
use wspolne::serwer::*;
use wspolne::*;

const SRC: &str = r#"fn main(terminal: Terminal, net: Tcp)

fn talk(net: Tcp) -> String
  example talk(net) == "true false AB|CD|"

fn flood(net: Tcp) -> String
"#;

const FAKE: &str = r#"fn fake_net(sent: Bytes) -> Bytes
  return to_bytes(upper(to_text(sent) as String or "?"))
"#;

const IMPL: &str = r#"fn main(terminal: Terminal, net: Tcp)
  match terminal.args()
    ["talk"] => terminal.write(talk(net) + "\n")
    ["again"] => terminal.write(talk(net) + "\n" + after_close(net) + "\n")
    _ => terminal.write(flood(net) + "\n")

fn talk(net: Tcp) -> String
  first = net.open() as Bool or return "nie ma połączenia"
  net.push(to_bytes("ab|"))
  var text = net.ask(to_bytes("cd|")) as Bytes or return "zerwane"
  while len(text) < 6
    text = text + (net.more() as Bytes or return "zerwane")
  net.done()
  // Po `done` połączenie jest gotowe i następne `open` go używa.
  second = net.open() as Bool or return "nie ma połączenia"
  return to_string(first) + " " + to_string(second) + " " + (to_text(text) as String or "?")

fn after_close(net: Tcp) -> String
  net.remember("klucz", to_bytes("x"))
  kept = len(net.recall("klucz"))
  net.close()
  return to_string(kept) + " " + to_string(len(net.recall("klucz"))) + " " + to_string(net.open() as Bool or false)

// Serwer odsyła wszystko od razu, więc wysyłanie bez czytania zapełniłoby bufory po obu stronach.
fn flood(net: Tcp) -> String
  opened = net.open() as Bool or return "nie ma połączenia"
  part = to_bytes(pad_left("", 1000000, "a"))
  var i = 0
  while i < 20
    net.push(part)
    i = i + 1
  var got = len(net.ask(to_bytes("|")) as Bytes or return "zerwane")
  while got < 20000001
    got = got + len(net.more() as Bytes or return "zerwane")
  return to_string(opened) + " " + to_string(got)
"#;

fn project_for(name: &str, url: &str) -> PathBuf {
    let toml = format!(
        "[project]\nname = \"tcp\"\n\n[resources]\nnet = {{ type = \"Tcp\", url = \"{url}\" }}\n\n[resources.test]\nnet = {{ type = \"Tcp\", fake = \"fake_net\" }}\n"
    );
    files(
        name,
        &[
            ("sowa.toml", &toml),
            ("src/main.sowa", SRC),
            ("impl/main.impl.sowa", IMPL),
            ("tests/fakes.test.sowa", FAKE),
        ],
    )
}

// Serwer, który odsyła to, co dostał, wielkimi literami.
fn server() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for c in l.incoming() {
            let mut c = c.unwrap();
            std::thread::spawn(move || {
                let mut buf = vec![0; 65536];
                while let Ok(n @ 1..) = c.read(&mut buf) {
                    if c.write_all(&buf[..n].to_ascii_uppercase()).is_err() {
                        break;
                    }
                }
            });
        }
    });
    port
}

fn everywhere(dir: &PathBuf, arg: &str) -> Out {
    let vm = sowa_args(dir, &["run"], &[arg], b"");
    for exe in EXES {
        let mut c = Command::new(dir.join(".sowa").join(exe));
        c.arg(arg).current_dir(dir);
        same(&format!("{exe}: {arg}"), &vm, &run(c, b""));
    }
    vm
}

#[test]
fn rozmowa_z_serwerem() {
    let dir = project_for("tcp", &format!("echo://127.0.0.1:{}", server()));
    build(&dir);
    assert_eq!(everywhere(&dir, "talk").text(), "true false AB|CD|\n");
    // Zamknięte połączenie zapomina zapamiętane bajty, a następne `open` łączy od nowa.
    assert_eq!(everywhere(&dir, "again").text(), "true false AB|CD|\n1 0 true\n");
    let o = everywhere(&dir, "flood");
    assert_eq!((o.text().as_str(), o.stderr.as_str()), ("true 20000001\n", ""));
}

#[test]
fn brak_serwera() {
    // Port był wolny i nikt na nim nie słucha.
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let dir = project_for("tcp_brak", &format!("echo://127.0.0.1:{port}"));
    build(&dir);
    let o = everywhere(&dir, "talk");
    assert_eq!(o.text(), "nie ma połączenia\n");
    assert!(o.stderr.contains(&format!("127.0.0.1:{port}")), "{}", o.stderr);
}

#[test]
fn serwer_zrywa_polaczenie() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || l.incoming().for_each(drop));
    let dir = project_for("tcp_zerwane", &format!("echo://127.0.0.1:{port}"));
    build(&dir);
    // Opis na wyjściu błędów zależy od chwili, w której serwer zamknie gniazdo.
    assert_eq!(sowa_args(&dir, &["run"], &["talk"], b"").text(), "zerwane\n");
    for exe in EXES {
        let mut c = Command::new(dir.join(".sowa").join(exe));
        c.arg("talk");
        assert_eq!(run(c, b"").text(), "zerwane\n", "{exe}");
    }
}

#[test]
fn atrapa() {
    let dir = project_for("tcp_atrapa", "echo://127.0.0.1:9");
    for args in [&["test"][..], &["test", "--release"]] {
        let o = sowa(&dir, args, b"");
        assert_eq!(o.code, Some(0), "{:?} {}{}", args, o.text(), o.stderr);
    }
}

#[test]
fn zly_adres() {
    for url in ["127.0.0.1:5432", "echo://127.0.0.1", "echo://127.0.0.1:0", "echo://jan:haslo@127.0.0.1:5432"] {
        let o = sowa(&project_for("tcp_adres", url), &["check"], b"");
        assert_eq!(o.code, Some(1), "{url}: {}{}", o.text(), o.stderr);
        assert!(!o.stderr.contains("haslo"), "hasło w komunikacie: {}", o.stderr);
    }
}

// Serwer w Sowie, który w środku rozmowy przez Tcp czeka na odpowiedź z Http.
const WEB_SRC: &str = r#"type Request
  method: Method
  path: String
  body: String

type Response = Ok(body: String) | NotFound(body: String)

fn main(net: Tcp, api: Http, web: Server)

fn talk(key: String, net: Tcp, api: Http) -> String
"#;
const WEB_IMPL: &str = r#"fn main(net: Tcp, api: Http, web: Server)
  web.serve(req => handle(req, net, api))

fn handle(req: Request, net: Tcp, api: Http) -> Response
  match segments(req.path)
    ["talk", key]  => return Ok(body: talk(key, net, api))
    ["quiet"]      => return Ok(body: quiet(net))
    ["stubborn"]   => return Ok(body: quiet(net) + quiet(net))
    _              => return NotFound(body: req.path)

fn quiet(net: Tcp) -> String
  opened = net.open() as Bool or return "zamknięte"
  return say("quiet", net)

fn say(text: String, net: Tcp) -> String
  return to_text(net.ask(to_bytes(text)) as Bytes or return "cisza") as String or "?"

fn talk(key: String, net: Tcp, api: Http) -> String
  opened = net.open() as Bool or return "zamknięte"
  first = say(key + "1", net)
  slow = api.get("/") as HttpResponse or return "HttpError"
  second = say(key + "2", net)
  net.close()
  return first + " " + second
"#;

// Każda odpowiedź to wszystko, co przyszło dotąd tym połączeniem. Na „quiet” nie ma odpowiedzi.
fn remembering() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for c in l.incoming() {
            let mut c = c.unwrap();
            std::thread::spawn(move || {
                let (mut all, mut buf) = (vec![], [0; 1024]);
                while let Ok(n @ 1..) = c.read(&mut buf) {
                    all.extend_from_slice(&buf[..n]);
                    if !all.ends_with(b"quiet") && c.write_all(&all).is_err() {
                        break;
                    }
                }
            });
        }
    });
    port
}
fn slow_http() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for c in l.incoming() {
            let mut c = c.unwrap();
            std::thread::spawn(move || {
                let _ = c.read(&mut [0; 4096]);
                std::thread::sleep(Duration::from_millis(200));
                let _ = c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");
            });
        }
    });
    port
}
fn web_project(name: &str, more: &str) -> PathBuf {
    let toml = format!(
        "[project]\nname = \"tcp\"\n\n[resources]\nnet = {{ type = \"Tcp\", url = \"echo://127.0.0.1:{}\" }}\napi = {{ type = \"Http\", url = \"http://127.0.0.1:{}\" }}\nweb = {{ type = \"Server\", listen = \"127.0.0.1:0\" }}\n{more}",
        remembering(),
        slow_http()
    );
    files(name, &[("sowa.toml", &toml), ("src/web.sowa", WEB_SRC), ("impl/web.impl.sowa", WEB_IMPL)])
}

// Zasób to jedno połączenie, więc rozmowa jednego żądania nie miesza się z rozmową innego.
#[test]
fn rozmowy_sie_nie_mieszaja() {
    for (name, srv) in both(&web_project("tcp_rozmowy", "")) {
        let mut all: Vec<Client> = vec![];
        for key in ["a", "b", "c"] {
            let mut c = srv.open();
            c.send(request(&format!("POST /talk/{key}"), ""));
            all.push(c);
        }
        for (mut c, key) in all.into_iter().zip(["a", "b", "c"]) {
            assert_eq!(c.answer("POST").body, format!("{key}1 {key}1{key}2"), "{name}");
        }
    }
}

// max_request_seconds kończy też czekanie na odpowiedź przez Tcp, a strażnik nie bierze go za liczenie.
#[test]
fn limit_czasu_zadania() {
    for (name, srv) in both(&web_project("tcp_limit", "\n[program]\nmax_request_seconds = 1\n")) {
        for (path, code, body) in [("quiet", 200, "cisza"), ("stubborn", 503, "Żądanie trwało za długo."), ("talk/a", 200, "a1 a1a2")] {
            let t = Instant::now();
            let a = srv.ask(&format!("POST /{path}"), "");
            assert_eq!((a.code, a.body.as_str()), (code, body), "{name}: {path}");
            assert!(t.elapsed() < Duration::from_secs(3), "{name}: {path} {:?}", t.elapsed());
        }
    }
}
