// Http łączy się tylko z serwerem z sowa.toml, cokolwiek program poda jako ścieżkę.
mod wspolne;
#[path = "wspolne/http.rs"]
mod projekt;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;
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

const HEADERS_SRC: &str = r#"fn main(terminal: Terminal, api: Http)

type ApiHeaders
  authorization: String | NoField
  content_type: String | NoField
  user_agent: String | NoField
  x_api_key: String
"#;

const HEADERS_IMPL: &str = r#"fn main(terminal: Terminal, api: Http)
  for key in terminal.args()
    plain = ApiHeaders(authorization: NoField, content_type: NoField, user_agent: NoField, x_api_key: key)
    all = ApiHeaders(authorization: "Bearer abc", content_type: "text/plain", user_agent: "test", x_api_key: key)
    terminal.write(code(api.get("/get", headers: plain)) + "\n")
    terminal.write(code(api.post("/post", "żółć", headers: all)) + "\n")
    terminal.write(code(api.put("/put", "a\nb", headers: all)) + "\n")
    terminal.write(code(api.patch("/patch", headers: plain, body: "")) + "\n")
    terminal.write(code(api.delete("/delete", headers: plain)) + "\n")
  terminal.write(code(api.put("/put", "x")) + "\n")
  terminal.write(code(api.patch(path: "/patch", body: "x")) + "\n")
  terminal.write(code(api.delete("/delete")) + "\n")

fn code(answer: HttpResponse | HttpError) -> String
  match answer
    HttpResponse r => return to_string(r.status)
    HttpError => return "HttpError"
"#;

// Serwer, który zapisuje całe zapytania: pierwszą linię, nagłówki bez Host i Accept w kolejności alfabetycznej i treść.
fn recorder() -> (u16, Arc<Mutex<Vec<String>>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(vec![]));
    let log = seen.clone();
    std::thread::spawn(move || {
        for c in l.incoming() {
            let mut c = c.unwrap();
            let mut from = BufReader::new(c.try_clone().unwrap());
            let (mut head, mut len) = (vec![], 0);
            loop {
                let mut line = String::new();
                from.read_line(&mut line).unwrap();
                let line = line.trim_end_matches(['\r', '\n']).to_string();
                if line.is_empty() {
                    break;
                }
                if let Some(n) = line.strip_prefix("Content-Length: ") {
                    len = n.parse().unwrap();
                }
                head.push(line);
            }
            head.retain(|x| !x.starts_with("Host: ") && !x.starts_with("Accept: "));
            head[1..].sort();
            let mut body = vec![0; len];
            from.read_exact(&mut body).unwrap();
            log.lock().unwrap().push(format!("{}\n{}", head.join("\n"), String::from_utf8(body).unwrap()));
            let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        }
    });
    (port, seen)
}

fn headers_project(name: &str, port: u16, more: &str) -> PathBuf {
    let toml = format!(
        "[project]\nname = \"http\"\nsrc = \"src\"\nimpl = \"impl\"\n\n[resources]\napi = {{ type = \"Http\", url = \"http://127.0.0.1:{}\"{} }}\n",
        port, more
    );
    files(name, &[("sowa.toml", &toml), ("src/main.sowa", HEADERS_SRC), ("impl/main.impl.sowa", HEADERS_IMPL)])
}

fn ways() -> Vec<&'static [&'static str]> {
    let mut ways = vec![&["run"][..], &["run", "--release"]];
    if NATIVE {
        ways.push(&["run", "--native"]);
    }
    ways
}

// Nagłówek z programu zastępuje ten, który Sowa dodaje sama, także token z token_env. Pole z NoField nie idzie wcale.
#[test]
fn metody_i_naglowki() {
    let (port, seen) = recorder();
    let dir = headers_project("http-naglowki", port, ", token_env = \"HTTP_TEST_TOKEN\"");
    let json = "Content-Type: application/json";
    let (own, token) = ("Authorization: Bearer abc", "Authorization: Bearer z-env");
    let with_key = |key: &str| {
        let key = if key.is_empty() { "X-Api-Key:".into() } else { format!("X-Api-Key: {}", key) };
        vec![
            format!("GET /get HTTP/1.1\n{}\n{}\nUser-Agent: sowa\n{}\n", token, json, key),
            format!("POST /post HTTP/1.1\n{}\nContent-Length: 8\nContent-Type: text/plain\nUser-Agent: test\n{}\nżółć", own, key),
            format!("PUT /put HTTP/1.1\n{}\nContent-Length: 3\nContent-Type: text/plain\nUser-Agent: test\n{}\na\nb", own, key),
            format!("PATCH /patch HTTP/1.1\n{}\nContent-Length: 0\n{}\nUser-Agent: sowa\n{}\n", token, json, key),
            format!("DELETE /delete HTTP/1.1\n{}\n{}\nUser-Agent: sowa\n{}\n", token, json, key),
        ]
    };
    let mut requests = with_key("klucz ąę");
    requests.extend(with_key(""));
    requests.extend([
        format!("PUT /put HTTP/1.1\n{}\nContent-Length: 1\n{}\nUser-Agent: sowa\nx", token, json),
        format!("PATCH /patch HTTP/1.1\n{}\nContent-Length: 1\n{}\nUser-Agent: sowa\nx", token, json),
        format!("DELETE /delete HTTP/1.1\n{}\n{}\nUser-Agent: sowa\n", token, json),
    ]);
    for args in ways() {
        let mut c = Command::new(env!("CARGO_BIN_EXE_sowa"));
        c.args(args).arg(&dir).args(["--", " klucz ąę\t", ""]).env("HTTP_TEST_TOKEN", "z-env");
        let o = run(c, b"");
        assert_eq!((o.text(), o.stderr.as_str(), o.code), ("200\n".repeat(13), "", Some(0)), "sowa {}", args.join(" "));
        assert_eq!(std::mem::take(&mut *seen.lock().unwrap()), requests, "sowa {}", args.join(" "));
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Koniec linii w wartości dopisałby do zapytania następny nagłówek.
#[test]
fn znak_sterujacy_w_naglowku() {
    let (port, seen) = recorder();
    let dir = headers_project("http-znak", port, "");
    let keys = ["tajne\r\nHost: inny.pl", "tajne\nX: y", "tajne\u{1}", "tajne\u{7f}"];
    for args in ways() {
        let o = sowa_args(&dir, args, &keys, b"");
        assert_eq!((o.text(), o.code), ("HttpError\n".repeat(20) + &"200\n".repeat(3), Some(0)), "{}", o.stderr);
        assert_eq!(o.stderr, "[sowa] Http: nagłówek X-Api-Key ma znak sterujący, np. koniec linii\n".repeat(20), "sowa {}", args.join(" "));
        assert_eq!(std::mem::take(&mut *seen.lock().unwrap()).len(), 3);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Każda linia z `// błąd` ma jeden błąd, a reszta programu żadnego.
#[test]
fn zle_argumenty_i_naglowki() {
    let dir = files("http-dobre", projekt::GOOD);
    let o = sowa(&dir, &["check"], b"");
    assert_eq!((o.code, o.stderr.contains("błąd: ")), (Some(0), false), "{}", o.stderr);
    std::fs::remove_dir_all(dir).unwrap();

    let dir = files("http-zle", projekt::BAD);
    let o = sowa(&dir, &["check"], b"");
    std::fs::remove_dir_all(dir).unwrap();
    let got: Vec<&str> = o.stderr.lines().filter_map(|l| l.strip_prefix("błąd: ")).collect();
    let mut want = vec![];
    for (path, text) in projekt::BAD.iter().rev() {
        for (i, line) in text.lines().enumerate() {
            if let Some((_, m)) = line.split_once("// błąd: ") {
                want.push((format!("{}:{}: ", path, i + 1), m));
            }
        }
    }
    assert_eq!(got.len(), want.len(), "{got:#?}");
    for ((at, m), e) in want.iter().zip(got) {
        assert!(e.starts_with(at.as_str()) && e.contains(m), "ma być {at}{m}, a jest {e}");
    }
}

// Opis błędu pokazuje wartości parametrów, ale nie to, co jest w nagłówkach, także przed pierwszym zapytaniem.
// Liczy się to, czy typ trafia do `headers:`, a nie jego nazwa.
#[test]
fn opis_bledu_bez_naglowkow() {
    let toml = "[project]\nname = \"http\"\n\n[resources]\nterminal = { type = \"Terminal\" }\napi = { type = \"Http\", url = \"http://127.0.0.1:1\" }\n\n[libraries]\nlib = { path = \"lib\" }\n";
    let src = r#"type Extra
  authorization: String

type Login = Extra

type Work
  name: String
  all: List<Extra>

// Nie trafia do żadnego zapytania.
type PageHeaders
  title: String

fn main(terminal: Terminal, api: Http)
"#;
    let imp = r#"fn main(terminal: Terminal, api: Http)
  terminal.write("")
  ask(Extra(authorization: "TAJNE"), Work(name: "praca", all: [Extra(authorization: "TAJNE")]), lib.Access(x_api_key: "TAJNE"), PageHeaders(title: "Cennik"), [], api)

fn ask(own: Login, work: Work, other: lib.Access, page: PageHeaders, paths: List<String>, api: Http)
  first = lib.ask(at(paths, 0), other, api)
  rest = [1].map(x => api.get("/" + to_string(x), headers: own))
  _ = [to_string(first), to_string(rest), work.name, page.title]
"#;
    let lib = [
        ("lib/sowa.toml", "[project]\nname = \"lib\"\n"),
        ("lib/src/lib.sowa", "type Access\n  x_api_key: String\n\nfn ask(path: String, key: Access, api: Http) -> HttpResponse | HttpError\n"),
        ("lib/impl/lib.impl.sowa", "fn ask(path: String, key: Access, api: Http) -> HttpResponse | HttpError\n  return api.get(path, headers: key)\n"),
    ];
    let dir = files("http-opis", &[&[("sowa.toml", toml), ("src/main.sowa", src), ("impl/main.impl.sowa", imp)][..], &lib].concat());
    for args in ways() {
        let o = sowa(&dir, args, b"");
        assert_eq!(o.code, Some(1), "sowa {}: {}", args.join(" "), o.stderr);
        assert!(!o.stderr.contains("TAJNE"), "sowa {}: {}", args.join(" "), o.stderr);
        // Parametry pokazuje tylko `sowa run` bez `--release` i `--native`.
        let shown = "ask(own = Extra(…), work = Work(name: \"praca\", all: [Extra(…)]), other = lib.Access(…), page = PageHeaders(title: \"Cennik\"), paths = [], api)";
        assert!(args.len() > 1 || o.stderr.contains(shown), "{}", o.stderr);
    }
    std::fs::remove_dir_all(dir).unwrap();
}
