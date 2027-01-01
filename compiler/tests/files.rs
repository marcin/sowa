// Plik z programu (`File`): odpowiedź serwera, tak samo w każdym silniku.
mod wspolne;
use wspolne::serwer::*;
use wspolne::*;

const SRC: &str = r#"type Request
  method: Method
  path: String
  body: String
  cookies: Jar

type Jar
  seen: String | NoField

type Response = Ok(body: File | Html) | Created(body: File, cookies: Jar) | NotFound(body: String)

fn main(web: Server)
"#;

const IMPL: &str = r#"fn main(web: Server)
  web.serve(req => handle(req))

fn data() -> Bytes
  return bytes([0, 13, 10, 255, 128, 34])

fn big() -> Bytes
  return to_bytes(pad_left("", 3000000, "0123456789"))

fn handle(req: Request) -> Response
  match req.method, segments(req.path)
    Post, ["file"]        => return Ok(body: File(name: req.body, content: data()))
    Get,  ["r.pdf"]       => return Ok(body: File(name: "r.pdf", content: data()))
    Get,  ["empty"]       => return Ok(body: File(name: "a.txt", content: bytes([])))
    Get,  ["big"]         => return Ok(body: File(name: "big.bin", content: big()))
    Get,  ["page"]        => return Ok(body: html"<b>strona</b>")
    Post, ["created"]     => return Created(body: File(name: "a.png", content: data()), cookies: Jar(seen: "1"))
    _ => return NotFound(body: "brak")
"#;

const DATA: &[u8] = &[0, 13, 10, 255, 128, 34];

const TOML: &str = "[project]\nname = \"pliki\"\n\n[resources]\nweb = { type = \"Server\", listen = \"127.0.0.1:0\" }\n";

#[test]
fn pliki_w_odpowiedzi() {
    const ANY: &str = "application/octet-stream";
    // Nazwa z programu, rodzaj treści i nagłówek z nazwą.
    let cases = [
        ("faktura.pdf", "application/pdf", "inline; filename=\"faktura.pdf\""),
        ("A B.PDF", "application/pdf", "inline; filename=\"A B.PDF\""),
        ("a.png", "image/png", "inline; filename=\"a.png\""),
        ("a.b.jpeg", "image/jpeg", "inline; filename=\"a.b.jpeg\""),
        ("a.txt", "text/plain; charset=utf-8", "inline; filename=\"a.txt\""),
        ("a.csv", "text/csv; charset=utf-8", "attachment; filename=\"a.csv\""),
        ("a.zip", "application/zip", "attachment; filename=\"a.zip\""),
        // W tych może być skrypt, który działałby w imieniu zalogowanej osoby.
        ("a.html", ANY, "attachment; filename=\"a.html\""),
        ("a.svg", ANY, "attachment; filename=\"a.svg\""),
        ("a.xml", ANY, "attachment; filename=\"a.xml\""),
        ("a.js", ANY, "attachment; filename=\"a.js\""),
        ("a.pdf.html", ANY, "attachment; filename=\"a.pdf.html\""),
        ("bez rozszerzenia", ANY, "attachment; filename=\"bez rozszerzenia\""),
        ("pdf", ANY, "attachment; filename=\"pdf\""),
        // Nazwa nie doda nagłówka, nie wskaże innego katalogu i nie ukryje rozszerzenia.
        ("a\r\nSet-Cookie: x=1\r\n\r\n.pdf", "application/pdf", "inline; filename=\"a__Set-Cookie: x=1____.pdf\""),
        ("../../etc/x.pdf", "application/pdf", "inline; filename=\".._.._etc_x.pdf\""),
        ("..\\x.pdf", "application/pdf", "inline; filename=\".._x.pdf\""),
        ("a\"; filename=\"b.exe", ANY, "attachment; filename=\"a_; filename=_b.exe\""),
        ("a\u{202E}fdp.exe", ANY, "attachment; filename=\"a_fdp.exe\""),
        ("żółw 1%.pdf", "application/pdf", "inline; filename=\"___w 1_.pdf\"; filename*=UTF-8''%C5%BC%C3%B3%C5%82w%201%25.pdf"),
        ("", ANY, "attachment; filename=\"file\""),
        (" \r\n ", ANY, "attachment; filename=\"file\""),
    ];
    let dir = files("files-response", &[("sowa.toml", TOML), ("src/web.sowa", SRC), ("impl/web.impl.sowa", IMPL)]);
    for (name, srv) in both(&dir) {
        let ask = |line: &str, body: &str| {
            let mut c = srv.open();
            c.send(request(line, body));
            c.answer_bytes(line)
        };
        for (file, ctype, place) in cases {
            let (a, body) = ask("POST /file", file);
            assert_eq!((a.code, a.get("Content-Type"), a.get("Content-Disposition")), (200, Some(ctype), Some(place)), "{}: {:?}", name, file);
            assert_eq!(a.get("X-Content-Type-Options"), Some("nosniff"), "{}: {:?}", name, file);
            assert_eq!((a.get("Set-Cookie"), body.as_slice()), (None, DATA), "{}: {:?}", name, file);
        }
        // Bardzo długa nazwa traci środek, a nie rozszerzenie.
        let (a, _) = ask("POST /file", &format!("{}.pdf", "ż".repeat(5000)));
        assert_eq!(a.get("Content-Type"), Some("application/pdf"), "{}", name);
        let long = a.get("Content-Disposition").unwrap();
        assert!(long.len() < 900 && long.ends_with("%C5%BC.pdf"), "{}: {}", name, long);

        let (a, body) = ask("GET /r.pdf", "");
        let (h, none) = ask("HEAD /r.pdf", "");
        assert_eq!((h.head, none, body.as_slice()), (a.head, vec![], DATA), "{}", name);
        let (a, body) = ask("GET /empty", "");
        assert_eq!((a.code, a.get("Content-Length"), body), (200, Some("0"), vec![]), "{}", name);
        let (_, body) = ask("GET /big", "");
        assert!(body.len() == 3000000 && body.starts_with(b"0123456789"), "{}: {}", name, body.len());
        // Inna możliwość tego samego `body` dalej jest stroną, a plik może iść razem z ciasteczkiem.
        let (a, _) = ask("GET /page", "");
        assert_eq!((a.get("Content-Type"), a.get("Content-Disposition")), (Some("text/html; charset=utf-8"), None), "{}", name);
        let (a, body) = ask("POST /created", "");
        assert_eq!((a.code, a.get("Content-Type"), body.as_slice()), (201, Some("image/png"), DATA), "{}", name);
        assert!(a.get("Set-Cookie").is_some_and(|c| c.starts_with("seen=1;")), "{}: {}", name, a.head);
    }
    std::fs::remove_dir_all(dir).unwrap();
}
