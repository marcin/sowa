// Http łączy się tylko z serwerem z sowa.toml, cokolwiek program poda jako ścieżkę.
mod wspolne;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use wspolne::*;

const NATIVE: bool = cfg!(all(target_os = "macos", target_arch = "aarch64"));

const SRC: &str = r#"fn main(terminal: Terminal, api: Http)

fn ask(path: String, api: Http) -> String
  example ask("/x", api) == "200 200"
  example ask("x", api) == "HttpError HttpError"
  example ask("@inny.pl/x", api) == "HttpError HttpError"
"#;

const IMPL: &str = r#"fn main(terminal: Terminal, api: Http)
  for path in terminal.args()
    terminal.write(ask(path, api) + "\n")

fn ask(path: String, api: Http) -> String
  return code(api.get(path)) + " " + code(api.post(path, "tak"))

fn code(answer: HttpResponse | HttpError) -> String
  match answer
    HttpResponse r => return to_string(r.status)
    HttpError => return "HttpError"
"#;

fn project_for(name: &str, port: u16) -> PathBuf {
    let toml = format!(
        "[project]\nname = \"http\"\nsrc = \"src\"\nimpl = \"impl\"\n\n[resources]\napi = {{ type = \"Http\", url = \"http://127.0.0.1:{}\" }}\n\n[resources.test]\napi = {{ type = \"Http\", fake = \"fake_api\" }}\n",
        port
    );
    files(
        name,
        &[
            ("sowa.toml", &toml),
            ("src/main.sowa", SRC),
            ("impl/main.impl.sowa", IMPL),
            ("tests/fakes.test.sowa", "fn fake_api(req: HttpRequest) -> HttpResponse\n  return HttpResponse(status: 200, body: req.path)\n"),
        ],
    )
}

// Serwer na wolnym porcie z listą zapytań, które dostał. Na /dalej odpowiada przekierowaniem na port `next`.
fn server(next: u16) -> (u16, Arc<Mutex<Vec<String>>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(vec![]));
    let log = seen.clone();
    std::thread::spawn(move || {
        for c in l.incoming() {
            let mut c = c.unwrap();
            let mut from = BufReader::new(c.try_clone().unwrap());
            let (mut head, mut line, mut len, mut named) = (String::new(), String::new(), 0, false);
            from.read_line(&mut head).unwrap();
            while from.read_line(&mut line).unwrap() > 2 {
                if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                    len = n.trim().parse().unwrap();
                }
                named |= line.trim_end() == "User-Agent: sowa";
                line.clear();
            }
            from.read_exact(&mut vec![0; len]).unwrap();
            // Bez tego nagłówka api.github.com odrzuca zapytanie.
            let request = if named { head.trim_end().trim_end_matches(" HTTP/1.1") } else { "brak User-Agent" }.to_string();
            let status = if request.ends_with("/dalej") {
                format!("302 Found\r\nLocation: http://127.0.0.1:{}/x", next)
            } else {
                "200 OK".into()
            };
            log.lock().unwrap().push(request);
            let _ = write!(c, "HTTP/1.1 {}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", status);
        }
    });
    (port, seen)
}

#[test]
fn sciezka_nie_zmienia_serwera() {
    let (other, stolen) = server(0);
    let (port, seen) = server(other);
    let dir = project_for("http-siec", port);
    let good = [
        ("/x", "/x", 200),
        ("", "/", 200),
        ("?q=1", "/?q=1", 200),
        ("//a", "//a", 200),
        ("/dalej", "/dalej", 302),
    ];
    let at = format!("@127.0.0.1:{}/x", other);
    let bad = [&at, "x", ".inny.pl/x", ":80/x", "\\x", " /x", "#x"];
    let (mut paths, mut text, mut err, mut requests) = (vec![], String::new(), String::new(), vec![]);
    for (path, target, status) in good {
        paths.push(path);
        text += &format!("{} {}\n", status, status);
        requests.extend([format!("GET {}", target), format!("POST {}", target)]);
    }
    for path in bad {
        paths.push(path);
        text += "HttpError HttpError\n";
        err += &format!("[sowa] Http: ścieżka {:?} nie zaczyna się od / ani ?, więc mogłaby zmienić serwer\n", path).repeat(2);
    }
    for args in [&["run"][..], &["run", "--release"]] {
        let o = sowa_args(&dir, args, &paths, b"");
        assert_eq!(*stolen.lock().unwrap(), [""; 0], "sowa {}: zapytanie na serwer spoza sowa.toml", args.join(" "));
        assert_eq!((o.text(), o.stderr, o.code), (text.clone(), err.clone(), Some(0)));
        assert_eq!(std::mem::take(&mut *seen.lock().unwrap()), requests);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Atrapa odpowiada 200 na wszystko, więc HttpError w przykładach pochodzi z odrzuconej ścieżki.
#[test]
fn atrapa_odrzuca_te_same_sciezki() {
    let dir = project_for("http-atrapa", 1);
    for args in [&["test"][..], &["test", "--release"]] {
        let o = sowa(&dir, args, b"");
        assert_eq!(o.code, Some(0), "sowa {}: {}{}", args.join(" "), o.text(), o.stderr);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Po `?` bywają hasła i kody, więc do logu idzie tylko początek adresu.
#[test]
fn log_bez_parametrow() {
    // Port, na którym nikt nie słucha.
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let dir = project_for("http-log", port);
    let mut ways = vec![&["run"][..], &["run", "--release"]];
    if NATIVE {
        ways.push(&["run", "--native"]);
    }
    for args in ways {
        let o = sowa_args(&dir, args, &["/x?kod=tajne", "x?kod=tajne"], b"");
        assert_eq!((o.text(), o.code), ("HttpError HttpError\n".repeat(2), Some(0)), "{}", o.stderr);
        assert!(!o.stderr.contains("tajne"), "sowa {}: {}", args.join(" "), o.stderr);
        assert!(o.stderr.starts_with(&format!("[sowa] http://127.0.0.1:{}/x?…: ", port)), "{}", o.stderr);
        assert!(o.stderr.ends_with("[sowa] Http: ścieżka \"x?…\" nie zaczyna się od / ani ?, więc mogłaby zmienić serwer\n"), "{}", o.stderr);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Obcy serwer wysyła bez końca. Program dostaje HttpError, zanim odpowiedź zajmie mu pamięć.
#[test]
fn za_dluga_odpowiedz() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for c in l.incoming() {
            let mut c = c.unwrap();
            let part = vec![b'a'; 1 << 20];
            // /ok ma dokładnie 64 MB i się mieści, a reszta nie ma końca.
            let mut head = String::new();
            BufReader::new(c.try_clone().unwrap()).read_line(&mut head).unwrap();
            let parts = if head.contains("/ok") { 64 } else { usize::MAX };
            let _ = write!(c, "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n");
            for _ in 0..parts {
                if c.write_all(&part).is_err() {
                    break;
                }
            }
        }
    });
    let dir = project_for("http-dluga", port);
    let mut ways = vec![&["run"][..], &["run", "--release"]];
    if NATIVE {
        ways.push(&["run", "--native"]);
    }
    for args in ways {
        let o = sowa_args(&dir, args, &["/ok", "/x"], b"");
        let err = format!("[sowa] http://127.0.0.1:{}/x: odpowiedź ma więcej niż 64 MB\n", port).repeat(2);
        assert_eq!((o.text(), o.stderr, o.code), ("200 200\nHttpError HttpError\n".into(), err, Some(0)), "sowa {}", args.join(" "));
    }
    std::fs::remove_dir_all(dir).unwrap();
}
