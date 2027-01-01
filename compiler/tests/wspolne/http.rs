// Projekty z metodami Http i z nagłówkami: poprawny i z błędem w każdej linii z `// błąd`. Używają ich http.rs
// i kompilator_w_sowie.rs.
#![allow(dead_code)]

const TOML: &str = "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\napi = { type = \"Http\", url = \"http://127.0.0.1:1\" }\n\n[libraries]\nlib = { path = \"lib\" }\n";
const LIB: (&str, &str) = ("lib/sowa.toml", "[project]\nname = \"lib\"\n");
const LIB_SPEC: (&str, &str) = (
    "lib/src/lib.sowa",
    "type Token = Secret(len(value) > 0)\n\ntype ApiHeaders\n  authorization: Token | NoField\n  cookie: NoField | Secret\n\nfn headers(token: Token) -> ApiHeaders\n  example headers(\"abc\").authorization == \"abc\"\n",
);
const LIB_CODE: (&str, &str) = ("lib/impl/lib.impl.sowa", "fn headers(token: Token) -> ApiHeaders\n  return ApiHeaders(authorization: token, cookie: NoField)\n");

pub const GOOD: &[(&str, &str)] = &[
    ("sowa.toml", TOML),
    LIB,
    LIB_SPEC,
    LIB_CODE,
    ("src/main.sowa", "type Csv\n  x_api_key: Secret\n  accept: String(starts_with(value, \"text/\")) | NoField\n\nfn main(terminal: Terminal, api: Http)\n"),
    (
        "impl/main.impl.sowa",
        r#"fn main(terminal: Terminal, api: Http)
  own = Csv(x_api_key: "klucz", accept: NoField)
  terminal.write(code(api.get("/a")) + code(api.get("/a", headers: own)) + code(api.get(headers: lib.headers("abc"), path: "/a")) + "\n")
  terminal.write(code(api.post("/a", "b")) + code(api.post("/a", headers: lib.ApiHeaders(authorization: "a", cookie: "b"), body: "b")) + "\n")
  terminal.write(code(api.put("/a", "b")) + code(api.put("/a", "b", headers: own with accept: "text/csv")) + "\n")
  terminal.write(code(api.patch("/a", "b")) + code(api.patch(headers: own, body: "b", path: "/a")) + "\n")
  terminal.write(code(api.delete("/a")) + code(api.delete("/a", headers: own)) + "\n")

fn code(answer: HttpResponse | HttpError) -> String
  match answer
    HttpResponse r => return to_string(r.status)
    HttpError => return "-"
"#,
    ),
];

pub const BAD: &[(&str, &str)] = &[
    ("sowa.toml", TOML),
    LIB,
    LIB_SPEC,
    LIB_CODE,
    (
        "src/main.sowa",
        r#"type BadHeaders
  host: String // błąd: BadHeaders.host: ten nagłówek ustawia samo połączenie
  Content_Length: String | NoField // błąd: BadHeaders.Content_Length: ten nagłówek ustawia samo połączenie
  größe: String // błąd: BadHeaders.größe: nazwa nagłówka i ciasteczka ma tylko litery ASCII, cyfry i _
  age: Int | NoField // błąd: BadHeaders.age musi mieć typ String albo String | NoField, bo to nagłówek
  any: String | NoField | NoValue // błąd: BadHeaders.any musi mieć typ String albo String | NoField
  two: String | lib.Token // błąd: BadHeaders.two musi mieć typ String albo String | NoField
  none: NoField // błąd: BadHeaders.none musi mieć typ String albo String | NoField
  ok: NoField | lib.Token

type Settings
  Authorization: String // błąd: Settings.Authorization musi mieć typ Secret albo Secret | NoField, żeby nie pokazał go opis błędu
  proxy_authorization: NoField | Plain // błąd: Settings.proxy_authorization musi mieć typ Secret albo Secret | NoField
  cookie: Secret | NoField
  x_api_key: String

type Plain = String(len(value) > 0)

type KindHeaders = Short | Full

fn main(terminal: Terminal, api: Http)
"#,
    ),
    (
        "impl/main.impl.sowa",
        r#"fn main(terminal: Terminal, api: Http)
  own = lib.headers("abc")
  terminal.write(code(api.get())) // błąd: Http.get bierze 1 argument, a dostaje 0
  terminal.write(code(api.get("/a", own))) // błąd: Http.get bierze 1 argument, a dostaje 2; nagłówki podaje się z nazwą: headers: …
  terminal.write(code(api.delete("/a", "b"))) // błąd: Http.delete bierze 1 argument, a dostaje 2; nagłówki podaje się z nazwą
  terminal.write(code(api.post("/a"))) // błąd: Http.post bierze 2 argumenty, a dostaje 1
  terminal.write(code(api.put("/a", headers: own))) // błąd: Http.put bierze 2 argumenty, a dostaje 1
  terminal.write(code(api.patch("/a", body: 5))) // błąd: Http.patch
  terminal.write(code(api.put(5, "b"))) // błąd: Http.put
  terminal.write(code(api.put(adres: "/a", body: "b"))) // błąd: Http.put nie ma parametru adres; parametry: path, body, headers
  terminal.write(code(api.get("/a", headers: own, headers: own))) // błąd: Http.get dostaje dwa razy headers; parametry: path, headers
  terminal.write(code(api.get("/a", headers: Settings(Authorization: "a", proxy_authorization: "b", cookie: "c", x_api_key: "d"))))
  terminal.write(code(api.get("/a", headers: HttpResponse(status: 200, body: "")))) // błąd: Http.get: headers bierze rekord z jednym polem na nagłówek, a dostaje HttpResponse
  terminal.write(code(api.get("/a", headers: "a"))) // błąd: Http.get: headers bierze rekord z jednym polem na nagłówek, a dostaje String
  terminal.write(code(api.get("/a", headers: empty_map()))) // błąd: Http.get: headers bierze rekord z jednym polem na nagłówek
  terminal.write(code(api.get("/a", headers: maybe("a")))) // błąd: Http.get
  terminal.write(code(api.post("/a", "b", headers: kind()))) // błąd: Http.post: headers bierze rekord z jednym polem na nagłówek, a dostaje KindHeaders
  terminal.write(code(api.post("/a", "b", headers: [own]))) // błąd: Http.post: headers bierze rekord z jednym polem na nagłówek
  terminal.write(code(api.head("/a"))) // błąd: dostępne: get, post, put, patch, delete
  terminal.write(code(api.put("/a", "b", headers: bad())))
  terminal.write(code(api.patch("/a", "b", headers: bad())))

fn code(answer: HttpResponse | HttpError) -> String
  return "-"

fn maybe(token: String) -> lib.ApiHeaders | NoValue
  if token == ""
    return NoValue
  return lib.ApiHeaders(authorization: NoField, cookie: NoField)

fn kind() -> KindHeaders
  return Short

fn bad() -> BadHeaders
  return BadHeaders(host: "a", Content_Length: "1", größe: "1", age: 1, any: "a", two: "b", none: NoField, ok: NoField)
"#,
    ),
];
