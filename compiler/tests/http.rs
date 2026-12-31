// Http łączy się tylko z serwerem z sowa.toml, cokolwiek program poda jako ścieżkę.
mod wspolne;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use wspolne::*;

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
    let fake = "fn fake_api(req: HttpRequest) -> HttpResponse\n";
    files(
        name,
        &[
            ("sowa.toml", &toml),
            ("CODEOWNERS", "impl/fake_api.impl.sowa @sowa-test\n"),
            (".gitattributes", "impl/fake_api.impl.sowa -linguist-generated\n"),
            ("src/main.sowa", SRC),
            ("impl/main.impl.sowa", IMPL),
            ("src/fake_api.sowa", fake),
            ("impl/fake_api.impl.sowa", &format!("{}  return HttpResponse(status: 200, body: req.path)\n", fake)),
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
            let (mut head, mut line, mut len) = (String::new(), String::new(), 0);
            from.read_line(&mut head).unwrap();
            while from.read_line(&mut line).unwrap() > 2 {
                if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                    len = n.trim().parse().unwrap();
                }
                line.clear();
            }
            from.read_exact(&mut vec![0; len]).unwrap();
            let request = head.trim_end().trim_end_matches(" HTTP/1.1").to_string();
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
