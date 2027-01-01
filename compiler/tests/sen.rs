// `clock.sleep` w serwerze usypia jedno żądanie, a reszta idzie dalej. Program nie ma tu Http ani Mailer, więc
// żądania przeplatają się tylko przez sen. Sen w zwykłym programie sprawdza natywny/sen.
mod wspolne;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use wspolne::serwer::*;
use wspolne::*;

const SRC: &str = "type Request
  method: Method
  path: String
  body: String

type Response = Ok(body: String | Int) | NotFound(body: String) | Unavailable(body: String)

fn handle(req: Request, db: Db, clock: Clock) -> Response

fn main(db: Db, clock: Clock, web: Server)
";

const IMPL: &str = r#"fn main(db: Db, clock: Clock, web: Server)
  web.serve(req => handle(req, db, clock))

fn handle(req: Request, db: Db, clock: Clock) -> Response
  match req.method, segments(req.path)
    Get,  ["docs", key] => return Ok(body: db.get<Int>("docs", key: key) as Int or return NotFound(body: key))
    Post, ["nap"]       =>
      clock.sleep(parse_int(req.body) as Int or 0)
      return Ok(body: "wyspane")
    // Licznik, który czyta przed snem, a zapisuje po nim.
    Post, ["bump", key] =>
      old = db.get<Int>("docs", key: key) as Int or 0
      clock.sleep(100)
      db.save("docs", key: key, value: old + 1)
      return Ok(body: old + 1)
    // `check` zabrania spać w transakcji, ale nie śledzi lambdy schowanej w liście. Taki program też ma działać.
    Post, ["inside"]    =>
      hidden = [ms => clock.sleep(ms)]
      done = db.transaction(tx =>
        old = tx.get<Int>("docs", key: "inside") as Int or 0
        _ = [30].map(at(hidden, 0))
        tx.save("docs", key: "inside", value: old + 1)
        return old + 1
      ) as Int or return Unavailable(body: "baza")
      return Ok(body: done)
    _ => return NotFound(body: req.path)
"#;

fn project_for(name: &str, more: &str) -> PathBuf {
    let toml = format!(
        "[project]\nname = \"sen\"\n\n[resources]\ndb = {{ type = \"Db\", url = \"memory\" }}\nclock = {{ type = \"Clock\" }}\n\
         web = {{ type = \"Server\", listen = \"127.0.0.1:0\" }}\n{more}"
    );
    files(name, &[("sowa.toml", &toml), ("src/web.sowa", SRC), ("impl/web.impl.sowa", IMPL)])
}

fn ask(srv: &Server, line: &str, body: &str) -> Client {
    let mut c = srv.open();
    c.send(request(line, body));
    c
}

#[test]
fn zadania_spia_naraz() {
    let dir = project_for("sen-naraz", "");
    for (name, srv) in both(&dir) {
        let t = Instant::now();
        let slow: Vec<Client> = (0..60).map(|i| ask(&srv, "POST /nap", &(500 + i).to_string())).collect();
        // Krótszy sen, który zaczął się później, kończy się wcześniej.
        assert_eq!(srv.ask("POST /nap", "1").body, "wyspane", "{name}");
        assert_eq!(srv.ask("GET /docs/x", "").code, 404, "{name}");
        assert!(t.elapsed() < Duration::from_millis(500), "{name}: {:?}", t.elapsed());
        for mut c in slow {
            assert_eq!(c.answer("POST").body, "wyspane", "{name}");
        }
        let took = t.elapsed();
        assert!(took >= Duration::from_millis(559) && took < Duration::from_secs(5), "{name}: {took:?}");
        // Ten sam klucz: żadne zwiększenie nie ginie.
        let bumps: Vec<Client> = (0..5).map(|_| ask(&srv, "POST /bump/k", "")).collect();
        let mut got: Vec<String> = bumps.into_iter().map(|mut c| c.answer("POST").body).collect();
        got.sort();
        assert_eq!(got, ["1", "2", "3", "4", "5"], "{name}");
        let inside: Vec<Client> = (0..3).map(|_| ask(&srv, "POST /inside", "")).collect();
        inside.into_iter().for_each(|mut c| assert_eq!(c.answer("POST").code, 200, "{name}"));
        assert_eq!(srv.ask("GET /docs/inside", "").body, "3", "{name}");
        let (_, err) = srv.stop();
        assert!(err.lines().all(|l| l.starts_with("uwaga: ")), "{name}: {err}");
    }
}

// Sen nie przedłuża żądania ponad max_request_seconds, a serwer działa dalej. Druga liczba to największy Int.
#[test]
fn limit_czasu_budzi() {
    let dir = project_for("sen-limit", "\n[program]\nmax_request_seconds = 1\n");
    for (name, srv) in both(&dir) {
        let t = Instant::now();
        let mut slow: Vec<Client> = ["60000", "9007199254740991"].iter().map(|ms| ask(&srv, "POST /nap", ms)).collect();
        assert_eq!(srv.ask("POST /nap", "200").body, "wyspane", "{name}");
        for c in &mut slow {
            let a = c.answer("POST");
            assert_eq!((a.code, a.body.as_str()), (503, "Żądanie trwało za długo."), "{name}");
        }
        let took = t.elapsed();
        assert!(took > Duration::from_millis(900) && took < Duration::from_secs(4), "{name}: {took:?}");
        assert_eq!(srv.ask("POST /nap", "1").body, "wyspane", "{name}");
    }
}
