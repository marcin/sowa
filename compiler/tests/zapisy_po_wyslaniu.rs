// Kolekcje zapisywane po wysłaniu czegoś na zewnątrz (src/late.rs). Wynik pokazuje `sowa dump late`.

use std::path::Path;
use std::process::Command;

const RUST: &str = env!("CARGO_BIN_EXE_sowa");

const TOML: &str = r#"[project]
name = "app"

[resources]
db = { type = "Db", url = "memory" }
api = { type = "Http", url = "https://api.example" }
mail = { type = "Mailer", server = "smtp.example:587", from = "a@example.com" }
web = { type = "Server" }
"#;

const SPEC: &str = "type Request
  method: Method
  path: String
  body: String

type Response = Ok(body: String)

fn main(db: Db, api: Http, mail: Mailer, web: Server)
  desc Serwer.
";

const MAIN: &str = "fn main(db: Db, api: Http, mail: Mailer, web: Server)
  web.serve(req => handle(req, db, api, mail))
";

// Projekt z podaną funkcją handle i pomocniczymi. Oddaje ostatni wiersz `sowa dump late`.
fn result(name: &str, code: &str) -> String {
    project(name, TOML, SPEC, &format!("{MAIN}\n{code}"))
}

fn project(name: &str, toml: &str, spec: &str, code: &str) -> String {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("late-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in [("sowa.toml", toml), ("src/main.sowa", spec), ("impl/main.impl.sowa", code)] {
        let file = dir.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    let sowa = |args: &[&str]| {
        let o = Command::new(RUST).args(args).arg(&dir).output().unwrap();
        let text = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        assert!(o.status.success(), "{name}:\n{text}");
        text
    };
    sowa(&["check"]);
    sowa(&["dump", "late"]).lines().last().unwrap().strip_prefix("wynik: ").unwrap().to_string()
}

const HEAD: &str = "fn handle(req: Request, db: Db, api: Http, mail: Mailer) -> Response\n";

fn handle(name: &str, body: &str) -> String {
    result(name, &format!("{HEAD}{body}  return Ok(body: \"\")\n"))
}

#[test]
fn w_jednej_funkcji() {
    let post = "  _ = api.post(\"/x\", req.body)\n";
    assert_eq!(handle("po", &format!("{post}  db.save(\"a\", key: \"k\", value: 1)\n  db.delete(\"b\", key: \"k\")\n")), "\"a\" \"b\"");
    assert_eq!(handle("przed", &format!("  db.save(\"a\", key: \"k\", value: 1)\n{post}")), "-");
    assert_eq!(handle("get", "  _ = api.get(\"/x\")\n  db.save(\"a\", key: \"k\", value: 1)\n"), "\"a\"");
    for (name, call) in [("put", "api.put(\"/x\", \"\")"), ("patch", "api.patch(\"/x\", \"\")"), ("delete", "api.delete(\"/x\")")] {
        assert_eq!(handle(name, &format!("  _ = {call}\n  db.delete(\"b\", key: \"k\")\n")), "\"b\"", "{name}");
        assert_eq!(handle(name, &format!("  db.delete(\"b\", key: \"k\")\n  _ = {call}\n")), "-", "{name}");
    }
    assert_eq!(handle("baza", "  _ = db.get<Int>(\"a\", key: \"k\")\n  db.save(\"a\", key: \"k\", value: 1)\n"), "nie dotyczy");
    assert_eq!(handle("mailer", "  _ = mail.send(\"b@example.com\", \"t\", html\"<p>{req.body}</p>\")\n  db.save(\"m\", key: \"k\", value: 1)\n"), "\"m\"");
}

#[test]
fn galezie_i_return() {
    // Zapis w innej gałęzi niż wysłanie i za gałęzią, która kończy się przez return.
    let other = "  if req.body == \"\"
    _ = api.post(\"/x\", \"\")
  else
    db.save(\"a\", key: \"k\", value: 1)
";
    assert_eq!(handle("inna", other), "-");
    let returned = "  if req.body == \"\"
    _ = api.post(\"/x\", \"\")
    return Ok(body: \"\")
  db.save(\"a\", key: \"k\", value: 1)
";
    assert_eq!(handle("return", returned), "-");
    let after = "  if req.body == \"\"
    _ = api.post(\"/x\", \"\")
  db.save(\"a\", key: \"k\", value: 1)
";
    assert_eq!(handle("za", after), "\"a\"");
    let matched = "  match req.path
    \"/x\" => _ = api.post(\"/x\", \"\")
    _ => db.save(\"b\", key: \"k\", value: 1)
  db.save(\"a\", key: \"k\", value: 1)
";
    assert_eq!(handle("match", matched), "\"a\"");
}

#[test]
fn funkcje_pomocnicze_i_rekurencja() {
    let helper = "fn handle(req: Request, db: Db, api: Http, mail: Mailer) -> Response
  store(db, \"b\")
  ping(api)
  put(db)
  return Ok(body: \"\")

fn ping(api: Http)
  _ = api.post(\"/x\", \"\")

fn put(db: Db)
  db.save(\"a\", key: \"k\", value: 1)

fn store(db: Db, key: String)
  db.save(\"przed\", key: key, value: 1)
";
    assert_eq!(result("pomocnicza", helper), "\"a\"");
    let recursion = "fn handle(req: Request, db: Db, api: Http, mail: Mailer) -> Response
  walk(3, db, api)
  return Ok(body: \"\")

fn walk(n: Int, db: Db, api: Http)
  if n > 0
    db.save(\"a\", key: \"k\", value: 1)
    step(n - 1, db, api)

fn step(n: Int, db: Db, api: Http)
  _ = api.post(\"/x\", \"\")
  walk(n, db, api)
";
    assert_eq!(result("rekurencja", recursion), "\"a\"");
}

#[test]
fn petle_i_lambdy() {
    let looped = "  for x in [1, 2]
    db.save(\"a\", key: \"k\", value: x)
    _ = api.post(\"/x\", \"\")
";
    assert_eq!(handle("for", looped), "\"a\"");
    let repeated = "  var i = 0
  while i < 2
    db.save(\"a\", key: \"k\", value: i)
    _ = api.post(\"/x\", \"\")
    i = i + 1
";
    assert_eq!(handle("while", repeated), "\"a\"");
    let mapped = "  _ = [1, 2].map(x =>
    db.save(\"a\", key: \"k\", value: x)
    _ = api.post(\"/x\", \"\")
    return x
  )
";
    assert_eq!(handle("map", mapped), "\"a\"");
    // Lambda w zmiennej może się wykonać kiedykolwiek, więc pilnowana jest każda kolekcja.
    let stored = "  f = x =>
    _ = api.post(\"/x\", \"\")
    return x
  _ = [1].map(f)
  db.save(\"a\", key: \"k\", value: 1)
";
    assert_eq!(handle("zmienna", stored), "*");
}

#[test]
fn transakcja() {
    let tx = "  _ = api.post(\"/x\", \"\")
  done = db.transaction(tx =>
    n = tx.get<Int>(\"n\", key: \"k\") as Int or 0
    tx.save(\"a\", key: \"k\", value: n)
    return n
  )
";
    assert_eq!(handle("transakcja", tx), "\"a\"");
}

#[test]
fn nazwy_kolekcji() {
    let post = "  _ = api.post(\"/x\", \"\")\n";
    let constant = format!("{post}  name = \"stała\"\n  db.save(name, key: \"k\", value: 1)\n  db.delete(other(), key: \"k\")\n");
    let code = format!("{HEAD}{constant}  return Ok(body: \"\")\n\nfn other() -> String\n  return \"z funkcji\"\n");
    assert_eq!(result("stala", &code), "\"stała\" \"z funkcji\"");
    let var = format!("{post}  var name = \"a\"\n  name = req.path\n  db.save(name, key: \"k\", value: 1)\n");
    assert_eq!(handle("zmienna-var", &var), "*");
    let param = format!("{HEAD}{post}  put(db, \"a\")\n  return Ok(body: \"\")\n\nfn put(db: Db, name: String)\n  db.save(name, key: \"k\", value: 1)\n");
    assert_eq!(result("parametr", &param), "*");
    // Nieznana nazwa przed wysłaniem nie szkodzi.
    let early = format!("{HEAD}  db.save(req.path, key: \"k\", value: 1)\n{post}  return Ok(body: \"\")\n");
    assert_eq!(result("przed-nieznana", &early), "-");
}

// Jak `result`, ale zamiast Http i Mailer program ma jeden inny zasób.
fn with_only(var: &str, cap: &str, toml: &str, name: &str, body: &str) -> String {
    let swap = |t: &str| t.replace("api: Http, mail: Mailer", &format!("{var}: {cap}")).replace("db, api, mail", &format!("db, {var}"));
    // Zasoby mają tę samą kolejność co parametry `main`.
    let toml: String = TOML.lines().filter(|l| !l.starts_with("mail")).map(|l| if l.starts_with("api") { toml } else { l }.to_string() + "\n").collect();
    project(name, &toml, &swap(SPEC), &swap(&format!("{MAIN}\n{HEAD}{body}  return Ok(body: \"\")\n")))
}

// Czekanie na serwer za Tcp oddaje wątek tak samo jak Http. Metody, które nie czekają, się nie liczą.
#[test]
fn tcp() {
    let talk = |name: &str, body: &str| {
        let toml = "net = { type = \"Tcp\", url = \"x://db.example:1\" }";
        with_only("net", "Tcp", toml, name, &format!("{body}  db.save(\"a\", key: \"k\", value: 1)\n"))
    };
    let or = "as Bytes or return Ok(body: \"\")\n";
    assert_eq!(talk("tcp-open", "  _ = net.open() as Bool or return Ok(body: \"\")\n"), "\"a\"");
    assert_eq!(talk("tcp-tls", "  _ = net.start_tls() as TlsStarted or return Ok(body: \"\")\n"), "\"a\"");
    assert_eq!(talk("tcp-push", "  net.push(to_bytes(\"x\"))\n"), "\"a\"");
    assert_eq!(talk("tcp-ask", &format!("  _ = net.ask(to_bytes(\"x\")) {or}")), "\"a\"");
    assert_eq!(talk("tcp-more", &format!("  _ = net.more() {or}")), "\"a\"");
    assert_eq!(talk("tcp-bez", "  _ = net.recall(net.url())\n  net.done()\n  net.close()\n"), "nie dotyczy");
}

// Pauza oddaje wątek innym żądaniom tak samo jak wysłanie, także w programie, który niczego nie wysyła.
#[test]
fn pauza() {
    let paused = |name: &str, body: &str| with_only("clock", "Clock", "clock = { type = \"Clock\" }", name, body);
    let save = "  db.save(\"a\", key: \"k\", value: 1)\n";
    assert_eq!(paused("pauza-przed", &format!("  clock.sleep(5)\n{save}")), "\"a\"");
    assert_eq!(paused("pauza-po", &format!("{save}  clock.sleep(5)\n")), "-");
    assert_eq!(paused("pauza-godzina", &format!("  _ = clock.now()\n{save}")), "nie dotyczy");
}

// threads.map też oddaje wątek, nawet gdy niczego nie wysyła, bo liczą inne wątki.
#[test]
fn watki() {
    let split = |name: &str, body: &str| with_only("threads", "Threads", "", name, body);
    let save = "  db.save(\"a\", key: \"k\", value: 1)\n";
    let map = "  _ = threads.map([1, 2], n => n * 2)\n";
    assert_eq!(split("watki-przed", &format!("{map}{save}")), "\"a\"");
    assert_eq!(split("watki-po", &format!("{save}{map}")), "-");
    assert_eq!(split("watki-zwykle", &format!("  _ = [1, 2].map(n => n * 2)\n{save}")), "nie dotyczy");
}

#[test]
fn program_bez_wysylania() {
    let toml = "[project]\nname = \"app\"\n\n[resources]\ndb = { type = \"Db\", url = \"memory\" }\nweb = { type = \"Server\" }\n";
    let spec = "fn main(db: Db, web: Server)\n  web.serve(req => Ok(body: \"\"))\n";
    // SPEC ma w main inne parametry, więc ten projekt nie przechodzi przez `project`.
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("late-bez");
    let _ = std::fs::remove_dir_all(&dir);
    let src = SPEC.replace("db: Db, api: Http, mail: Mailer, web: Server", "db: Db, web: Server");
    for (file, text) in [("sowa.toml", toml), ("src/main.sowa", &src), ("impl/main.impl.sowa", spec)] {
        let file = dir.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    let o = Command::new(RUST).args(["dump", "late"]).arg(&dir).output().unwrap();
    assert!(String::from_utf8_lossy(&o.stdout).ends_with("wynik: nie dotyczy\n"));
}
