// Praca w tle obok serwera: dobry program i program, który źle jej używa. Linia z błędem kończy się komentarzem
// `// błąd: fragment`. Korzystają z niego background.rs i kompilator_w_sowie.rs.
#![allow(dead_code)]

const TOML: &str = "[project]\nname = \"app\"\n\n[resources]\ndb = { type = \"Db\", url = \"memory\" }\napi = { type = \"Http\", url = \"https://example.com\" }\nweb = { type = \"Server\" }\n";
const SPEC: &str = "type Request\n  path: String\n\ntype Response = Ok(body: String)\n\nfn handle(req: Request, db: Db) -> Response\n\nfn main(db: Db, api: Http, web: Server)\n";

// Każdy zapis pracy w tle: wyrażenie, blok, `return` bez wartości, `or return` i zapis po wysłaniu.
pub const GOOD: &[(&str, &str)] = &[
    ("sowa.toml", TOML),
    ("src/main.sowa", SPEC),
    (
        "impl/main.impl.sowa",
        r#"fn handle(req: Request, db: Db) -> Response
  db.save("queue", key: req.path, value: false)
  return Ok(body: req.path)

fn main(db: Db, api: Http, web: Server)
  if db.get<Bool>("mode", key: "block") is Bool
    block(db, api, web)
  if db.get<Bool>("mode", key: "named") is Bool
    web.serve(background: () => send(db, api), handler: req => handle(req, db))
  web.serve(req => handle(req, db), background: () => send(db, api))

fn block(db: Db, api: Http, web: Server)
  web.serve(req => handle(req, db), background: () =>
    done = db.get<Bool>("queue", key: "/a") as Bool or return
    if done
      return
    match api.post("/a", "x")
      HttpError => return
      HttpResponse => db.save("queue", key: "/a", value: true)
  )

fn send(db: Db, api: Http)
  done = db.get<Bool>("queue", key: "/a") as Bool or return
  if not done && api.post("/a", "x") is HttpResponse
    db.save("queue", key: "/a", value: true)
"#,
    ),
];

pub const BAD: &[(&str, &str)] = &[
    ("sowa.toml", TOML),
    ("src/main.sowa", SPEC),
    (
        "impl/main.impl.sowa",
        r#"fn handle(req: Request, db: Db) -> Response
  return Ok(body: req.path)

fn main(db: Db, api: Http, web: Server)
  web.serve(req => handle(req, db), background: () => send(db, api))

fn arguments(db: Db, api: Http, web: Server)
  web.serve(background: () => send(db, api)) // błąd: Server.serve bierze 1 argument, a dostaje 0
  web.serve(req => handle(req, db), () => send(db, api)) // błąd: a dostaje 2; pracę w tle podaje się z nazwą: background: () => …
  web.serve(req => handle(req, db), background: () => send(db, api), background: () => send(db, api)) // błąd: Server.serve dostaje dwa razy background; parametry: handler, background
  web.serve(req => handle(req, db), every: () => send(db, api)) // błąd: Server.serve nie ma parametru every; parametry: handler, background

fn lambdas(db: Db, api: Http, web: Server)
  web.serve(req => handle(req, db), background: now => send(db, api)) // błąd: background bierze lambdę bez parametru: () => …
  web.serve(req => handle(req, db), background: 5) // błąd: background bierze lambdę bez parametru: () => …
  web.serve(req => handle(req, db), background: _ => send(db, api)) // błąd: background bierze lambdę bez parametru: () => …
  web.serve("a", background: () => send(db, api)) // błąd: Server.serve bierze lambdę, a dostaje String
  web.serve(() => Ok(body: "a")) // błąd: lambda bez parametru działa tylko w web.serve(…, background: () => …)
  xs = [1, 2].map(() => 3) // błąd: lambda bez parametru działa tylko w web.serve(…, background: () => …)

fn results(db: Db, api: Http, web: Server)
  var sent = 0
  web.serve(req => handle(req, db), background: () =>
    sent = sent + 1 // błąd: sent jest spoza lambdy background, więc przypisanie w niej ginie; trzymaj to w bazie
    x = db.get<Int>("a", key: "b") as Int or return 5 // błąd: wyniku pracy w tle nikt nie czyta: napisz return bez wartości
    api.post("/a", "x") // błąd: HttpError
    return x // błąd: wyniku pracy w tle nikt nie czyta: napisz return bez wartości
  )
  web.serve(req => handle(req, db), background: () => api.post("/a", "x")) // błąd: HttpError

fn send(db: Db, api: Http)
  db.save("a", key: "b", value: 1)
"#,
    ),
];
