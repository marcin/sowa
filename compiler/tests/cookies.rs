// Nagłówki i ciasteczka: program czyta te, które wymieni w typie, a serwer pilnuje reszty.
mod wspolne;
use std::time::Duration;
use wspolne::serwer::*;
use wspolne::*;

const TOML: &str = "[project]\nname = \"sesja\"\n\n[resources]\nweb = { type = \"Server\", listen = \"127.0.0.1:0\" }\n";

const SRC: &str = r#"type Headers
  authorization: String | NoField
  mcp_protocol_version: String | NoField

type Cookies
  session: String | NoField
  theme: NoField | String

type Request
  method: Method
  path: String
  body: String
  headers: Headers
  cookies: Cookies

type Response = Ok(body: String, cookies: Cookies) | Redirect(to: String, cookies: Cookies)
  | NoContent(cookies: Cookies) | Unauthorized(body: String) | Forbidden(body: String)
  | MethodNotAllowed(allow: List<Method>) | Accepted

fn main(web: Server)

fn handle(req: Request) -> Response
  example handle(Request(method: Post, path: "/login", body: "k1", headers: Headers(authorization: NoField, mcp_protocol_version: NoField), cookies: Cookies(session: NoField, theme: "ciemny"))) == Redirect(to: "/", cookies: Cookies(session: "k1", theme: "ciemny"))
"#;

const IMPL: &str = r#"fn main(web: Server)
  web.serve(req => handle(req))

fn handle(req: Request) -> Response
  match req.method, segments(req.path)
    Get,  []         => return Ok(body: show(req), cookies: req.cookies)
    Post, ["login"]  => return Redirect(to: "/", cookies: req.cookies with session: req.body)
    Post, ["logout"] => return NoContent(cookies: Cookies(session: NoField, theme: NoField))
    Post, ["later"]  => return Accepted
    Get,  ["secret"] => return Unauthorized(body: "zaloguj się")
    Get,  ["admin"]  => return Forbidden(body: "nie dla ciebie")
    Get,  ["boom"]   => return boom(req)
    Get,  ["leak", how] => return Ok(body: leak(how, req), cookies: req.cookies)
    _ => return MethodNotAllowed(allow: [Get, Post])

fn show(req: Request) -> String
  all = [req.headers.authorization, req.headers.mcp_protocol_version, req.cookies.session, req.cookies.theme]
  var text = ""
  for x in all
    text = text + "[" + (x as String or "-") + "]"
  return text

fn boom(req: Request) -> Response
  return Ok(body: at(["a"], 3), cookies: req.cookies)

type Short = String(len(value) < 5)

type Login
  key: String
  user: Int

fn leak(how: String, req: Request) -> String
  key = req.cookies.session as String or "brak"
  token = req.headers.authorization as String or "brak brak"
  theme = req.cookies.theme as String or "brak"
  match how
    "key"   => return find(key)
    "token" => return find(at(split(token, " "), 1))
    "part"  => return find(at(split(key, "."), 0))
    "inner" => return find("user:" + key + ":5")
    "deep"  => return find_login(Login(key: key, user: 51), [key, "jawne"])
    "bytes" => return find_bytes(to_bytes(key))
    "theme" => return find(theme)
    "open"  => return find("aplikacja")
    _ => return short(key)

fn find(key: String) -> String
  return at(["a"], 3) + key

fn find_login(login: Login, keys: List<String>) -> String
  return at(keys, 3) + login.key

fn find_bytes(key: Bytes) -> String
  return at(["a"], 3) + to_string(len(key))

fn short(key: String) -> Short
  return key
"#;

// Żądanie z nagłówkami `more`, każdy w osobnym wierszu.
fn ask(srv: &Server, line: &str, more: &[&str], body: &str) -> Answer {
    let more: String = more.iter().map(|l| format!("{}\r\n", l)).collect();
    let mut c = srv.open();
    c.send(request(line, body).replacen("\r\nContent-Length", &format!("\r\n{}Content-Length", more), 1));
    c.answer(line)
}

fn cookies(a: &Answer) -> Vec<&str> {
    a.head.lines().filter_map(|l| l.strip_prefix("Set-Cookie: ")).collect()
}

const SAFE: &str = "HttpOnly; SameSite=Lax; Secure";

#[test]
fn naglowki_i_ciasteczka() {
    let dir = files("ciasteczka", &[("sowa.toml", TOML), ("src/web.sowa", SRC), ("impl/web.impl.sowa", IMPL)]);
    let r = sowa(&dir, &["test"], b"");
    assert_eq!(r.code, Some(0), "{}{}", r.text(), r.stderr);
    let keep = |v: &str| format!("session={}; Path=/; Max-Age=34560000; {}", v, SAFE);
    let gone = |n: &str| format!("{}=; Path=/; Max-Age=0; {}", n, SAFE);
    for (name, srv) in both(&dir) {
        // Co program widzi: brak to NoField, a pusta wartość to "".
        let reads: [(&[&str], &str); 13] = [
            (&[], "[-][-][-][-]"),
            (&["AUTHORIZATION:  Bearer x ", "mcp-protocol-version: 2026-07-28"], "[Bearer x][2026-07-28][-][-]"),
            (&["Authorization:"], "[][-][-][-]"),
            // Powtórzony nagłówek łączy się przecinkiem.
            (&["Authorization: a", "Authorization: b"], "[a, b][-][-][-]"),
            // Nagłówek z `_` w nazwie ktoś mógł podrobić za proxy, więc program go nie widzi.
            (&["Mcp_Protocol_Version: x"], "[-][-][-][-]"),
            (&["Authorization2: x", "X-Authorization: x"], "[-][-][-][-]"),
            (&["Cookie: theme=a%20b; session=abc"], "[-][-][abc][a b]"),
            (&["Cookie: session=abc", "Cookie: theme=x=y"], "[-][-][abc][x=y]"),
            // Z dwóch ciasteczek o tej samej nazwie liczy się pierwsze, jak każe RFC 6265 przy dłuższej ścieżce.
            (&["Cookie: session=abc; session=b;;theme="], "[-][-][abc][]"),
            (&["Cookie: session=za%C5%BC;theme=%3B%22"], "[-][-][zaż][;\"]"),
            // Zły zapis to brak ciasteczka, a nie błąd całego żądania.
            (&["Cookie: session=%zz; theme=%ff"], "[-][-][-][-]"),
            (&["Cookie: Session=a; my_session=b; session; theme"], "[-][-][-][-]"),
            (&["Cookie: ; =; ==;"], "[-][-][-][-]"),
        ];
        for (more, want) in reads {
            let a = ask(&srv, "GET /", more, "");
            assert_eq!((a.code, a.body.as_str()), (200, want), "{}: {:?}", name, more);
            assert_eq!(a.get("Cache-Control"), None, "{}: {:?}", name, more);
        }

        // Ciasteczko wychodzi tylko wtedy, gdy różni się od przysłanego.
        let a = ask(&srv, "POST /login", &[], "za ż;\"%");
        assert_eq!((a.code, cookies(&a)), (303, vec![&*keep("za%20%C5%BC%3B%22%25")]), "{}", name);
        assert_eq!(a.get("Cache-Control"), Some("no-store"), "{}", name);
        let a = ask(&srv, "POST /login", &["Cookie: session=k1"], "k1");
        assert_eq!((a.code, cookies(&a), a.get("Cache-Control")), (303, vec![], None), "{}", name);
        let a = ask(&srv, "POST /login", &["Cookie: session=k1; theme=b"], "k2");
        assert_eq!(cookies(&a), [keep("k2")], "{}", name);
        // To, co wyszło, wraca takie samo.
        let a = ask(&srv, "GET /", &["Cookie: session=za%20%C5%BC%3B%22%25"], "");
        assert_eq!((a.body.as_str(), cookies(&a)), ("[-][-][za ż;\"%][-]", vec![]), "{}", name);
        let a = ask(&srv, "POST /logout", &["Cookie: session=k1; theme=b"], "");
        assert_eq!((a.code, cookies(&a)), (204, vec![&*gone("session"), &gone("theme")]), "{}", name);
        assert_eq!(cookies(&ask(&srv, "POST /logout", &[], "")), [""; 0], "{}", name);
        // Safari nie przyjmuje Secure ze strony na własnym komputerze, więc tylko tam go nie ma.
        let hosts = ["http://127.0.0.1:7777", "http://localhost:7777", "http://[::1]:7777", "http://localhost", "http://localhost.evil.example", "http://sklep.example"];
        for origin in hosts {
            let mut c = srv.open();
            c.send(format!("POST /login HTTP/1.1\r\nHost: {}\r\nOrigin: {}\r\nContent-Length: 1\r\n\r\na", &origin[7..], origin));
            let a = c.answer("POST /login");
            assert_eq!((a.code, cookies(&a)[0].ends_with("; Secure")), (303, origin.contains("example")), "{}: {}", name, origin);
        }

        // Kody bez własnej treści albo z własnym nagłówkiem.
        let a = ask(&srv, "POST /later", &[], "");
        assert_eq!((a.code, a.get("Content-Length")), (202, Some("0")), "{}", name);
        let a = ask(&srv, "GET /secret", &[], "");
        assert_eq!((a.code, a.body.as_str(), a.get("WWW-Authenticate")), (401, "zaloguj się", Some("Bearer")), "{}", name);
        let a = ask(&srv, "GET /admin", &[], "");
        assert_eq!((a.code, a.body.as_str()), (403, "nie dla ciebie"), "{}", name);
        let a = ask(&srv, "PUT /", &[], "");
        assert_eq!((a.code, a.body.as_str(), a.get("Allow")), (405, "", Some("GET, HEAD, POST")), "{}", name);
        // HEAD ma te same nagłówki co GET, a przeglądarka dostaje listę nagłówków, które program czyta.
        assert_eq!(ask(&srv, "HEAD /secret", &[], "").head, ask(&srv, "GET /secret", &[], "").head, "{}", name);
        let a = ask(&srv, "OPTIONS /", &[], "");
        assert_eq!(a.get("Access-Control-Allow-Headers"), None, "{}: bez cors", name);

        // Ciasteczko dłuższe, niż przyjmie przeglądarka, to błąd programu, a nie cichy brak logowania.
        let long = "a".repeat(4096 - "session".len());
        assert_eq!(cookies(&ask(&srv, "POST /login", &[], &long)), [keep(&long)], "{}", name);
        let a = ask(&srv, "POST /login", &[], &(long + "a"));
        assert_eq!((a.code, a.body.as_str(), cookies(&a).len()), (500, "Błąd programu.", 0), "{}", name);
        // Opis błędu nie pokazuje klucza sesji ani hasła.
        let a = ask(&srv, "GET /boom", &["Cookie: session=TAJNE", "Authorization: TAJNE"], "");
        assert_eq!(a.code, 500, "{}", name);
        // Także wtedy, gdy program podał go dalej: cały, jego część, w rekordzie albo w komunikacie.
        for how in ["key", "token", "part", "inner", "deep", "bytes", "theme", "open", "short"] {
            let secrets = ["Cookie: session=TAJNY%22klucz.TAJNYpodpis; theme=pl", "Authorization: Bearer TAJNY-token"];
            assert_eq!(ask(&srv, &format!("GET /leak/{}", how), &secrets, "").code, 500, "{}: {}", name, how);
        }
        std::thread::sleep(Duration::from_millis(100));
        let (log, err) = srv.stop();
        assert!(err.contains("ciasteczko session ma ponad 4096 bajtów"), "{}: {}", name, err);
        // Dane z chwili błędu pokazuje tylko `sowa run` bez `--native`.
        assert!(name != "sowa run" || err.contains("headers: Headers(…), cookies: Cookies(…)"), "{}: {}", name, err);
        if name == "sowa run" {
            let shown = ["find(key = …)", "find(key = \"user:…:5\")", "find_login(login = Login(key: …, user: 51), keys = […, \"jawne\"])", "find_bytes(key = Bytes(…))", "find(key = \"aplikacja\")"];
            for s in shown {
                assert!(err.contains(s), "{}: brak {} w {}", name, s, err);
            }
            assert_eq!(err.matches("find(key = …)").count(), 4, "{}: {}", name, err);
        }
        assert!(err.contains(": … nie jest Short") || err.contains(": \"…\" nie jest Short"), "{}: {}", name, err);
        assert!(!err.contains("TAJN") && !log.contains("TAJN"), "{}: {}{}", name, log, err);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Żądanie, które coś zmienia, przechodzi tylko z własnej strony, z adresu z cors albo spoza przeglądarki.
#[test]
fn obce_strony() {
    // Nagłówki, wynik bez cors, z cors = "https://app.example" i z cors = "*".
    let cases: [(&[&str], [bool; 3]); 14] = [
        (&[], [true, true, true]),
        (&["Sec-Fetch-Site: same-origin"], [true, true, true]),
        (&["Sec-Fetch-Site: none"], [true, true, true]),
        (&["Sec-Fetch-Site: cross-site"], [false, false, true]),
        (&["Sec-Fetch-Site: same-site"], [false, false, true]),
        (&["Sec-Fetch-Site: cross-site", "Origin: https://app.example"], [false, true, true]),
        (&["Sec-Fetch-Site: cross-site", "Origin: https://app.example.evil.example"], [false, false, true]),
        // Proxy, które zmienia Host, nie przeszkadza przeglądarce z Sec-Fetch-Site.
        (&["Sec-Fetch-Site: same-origin", "Origin: https://sklep.example"], [true, true, true]),
        // Starsza przeglądarka: zostaje Origin, porównany z Host.
        (&["Origin: http://127.0.0.1"], [true, true, true]),
        (&["Origin: https://127.0.0.1"], [true, true, true]),
        (&["Origin: http://127.0.0.1:81"], [false, false, true]),
        (&["Origin: https://app.example"], [false, true, true]),
        (&["Origin: http://app.example"], [false, false, true]),
        (&["Origin: null"], [false, false, true]),
    ];
    std::thread::scope(|s| {
        for (i, cors) in ["", ", cors = \"https://app.example\"", ", cors = \"*\""].into_iter().enumerate() {
            s.spawn(move || {
                let toml = TOML.replace("0\" }", &format!("0\"{} }}", cors));
                let dir = files(&format!("obce-{}", i), &[("sowa.toml", &*toml), ("src/web.sowa", SRC), ("impl/web.impl.sowa", IMPL)]);
                for (name, srv) in both(&dir) {
                    for (more, ok) in cases {
                        for method in ["POST", "PUT", "PATCH", "DELETE"] {
                            let a = ask(&srv, &format!("{} /later", method), more, "");
                            let want = if !ok[i] { 403 } else if method == "POST" { 202 } else { 405 };
                            assert_eq!(a.code, want, "{}{}: {} {:?}", name, cors, method, more);
                            assert_eq!(a.body.contains("ustaw cors w sowa.toml"), want == 403, "{}: {}", name, a.body);
                        }
                        // Odczyt niczego nie zmienia, więc przechodzi zawsze, a odpowiedzi obca strona bez cors nie zobaczy.
                        assert_eq!(ask(&srv, "GET /", more, "").code, 200, "{}{}: {:?}", name, cors, more);
                    }
                    let want = if i == 0 { None } else { Some("Content-Type, authorization, mcp-protocol-version") };
                    assert_eq!(ask(&srv, "OPTIONS /", &[], "").get("Access-Control-Allow-Headers"), want, "{}{}", name, cors);
                }
                std::fs::remove_dir_all(dir).unwrap();
            });
        }
    });
}
