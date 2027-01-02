// Praca w tle obok serwera: `web.serve(…, background: () => …)`. Idzie w kółko z przerwą, jedno wywołanie jest jak
// jedno żądanie, a zatrzymany serwer kończy to, co zaczął.
mod wspolne;
use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::{Duration, Instant};
use wspolne::far::Far;
use wspolne::serwer::*;
use wspolne::*;

#[path = "wspolne/background.rs"]
mod cases;

const SRC: &str = r#"type Request
  method: Method
  path: String
  body: String

type Response = Ok(body: String) | NotFound(body: String)

fn handle(req: Request, db: Db, api: Http) -> Response

fn main(db: Db, api: Http, web: Server)
"#;

// `mode` mówi pracy w tle, co ma robić, a jego wartość to początek ścieżek w obcym serwerze.
const IMPL: &str = r#"fn handle(req: Request, db: Db, api: Http) -> Response
  parts = split(req.path, "/")
  name = at(parts, 1)
  key = at(parts, 2)
  if name == "get"
    return Ok(body: to_string(number(key, db)))
  if name == "mode"
    db.save("mode", key: key, value: req.body)
    return Ok(body: key)
  if name == "off"
    db.delete("mode", key: key)
    return Ok(body: key)
  if name == "wait"
    return Ok(body: ask("/" + req.body, api))
  if name == "hold"
    old = number(key, db)
    answer = ask("/" + req.body, api)
    db.save("numbers", key: key, value: old + 1)
    return Ok(body: answer)
  return NotFound(body: req.path)

fn main(db: Db, api: Http, web: Server)
  web.serve(req => handle(req, db, api), background: () => work(db, api))

fn work(db: Db, api: Http)
  db.save("numbers", key: "runs", value: number("runs", db) + 1)
  send(db, api)
  twice(db, api)
  take(db)
  if db.get<String>("mode", key: "error") is String
    db.save("numbers", key: "left", value: at([1], 7))

// Wysyła i zapisuje, że wysłało.
fn send(db: Db, api: Http)
  path = db.get<String>("mode", key: "send") as String or return
  answer = ask("/" + path, api)
  db.save("numbers", key: "sent", value: number("sent", db) + 1)
  db.delete("mode", key: "send")
  ask("/" + path + "-done-" + to_string(len(answer)), api)

// Czeka drugi raz, gdy czasu już nie ma.
fn twice(db: Db, api: Http)
  path = db.get<String>("mode", key: "twice") as String or return
  ask("/" + path, api)
  ask("/" + path, api)

// Zmienia te same dane co /hold.
fn take(db: Db)
  key = db.get<String>("mode", key: "take") as String or return
  db.save("numbers", key: key, value: number(key, db) * 10)
  db.delete("mode", key: "take")

fn number(key: String, db: Db) -> Int
  return db.get<Int>("numbers", key: key) as Int or 0

fn ask(path: String, api: Http) -> String
  match api.post(path, "x")
    HttpResponse r => return r.body
    HttpError => return ""
"#;

fn project_for(name: &str, far: &Far, more: &str) -> PathBuf {
    let toml = format!(
        "[project]\nname = \"tlo\"\n\n[resources]\ndb = {{ type = \"Db\", url = \"memory\" }}\napi = {{ type = \"Http\", url = \"http://127.0.0.1:{}\" }}\nweb = {{ type = \"Server\", listen = \"127.0.0.1:0\" }}\n{more}",
        far.port
    );
    files(name, &[("sowa.toml", &toml), ("src/web.sowa", SRC), ("impl/web.impl.sowa", IMPL)])
}

// Wszystkie silniki naraz, bo testy głównie czekają. Każdy ma własne ścieżki w obcym serwerze: `tag`.
fn each(name: &str, more: &str, test: impl Fn(&str, &str, Server, &Far) + Sync) {
    let far = Far::new();
    let dir = project_for(name, &far, more);
    std::thread::scope(|s| {
        for (i, (engine, srv)) in both(&dir).into_iter().enumerate() {
            let (far, test) = (&far, &test);
            s.spawn(move || test(engine, &format!("t{i}"), srv, far));
        }
    });
    std::fs::remove_dir_all(dir).unwrap();
}

fn number(srv: &Server, line: &str) -> i64 {
    srv.ask(line, "").body.parse().unwrap()
}
fn set(srv: &Server, mode: &str, value: &str) {
    assert_eq!(srv.ask(&format!("PUT /mode/{mode}"), value).body, mode);
}
// Czeka na koniec programu i oddaje sygnał, który go zakończył.
fn ended(engine: &str, p: &mut Child, within: Duration) -> Option<i32> {
    let t = Instant::now();
    loop {
        if let Some(st) = p.try_wait().unwrap() {
            assert!(t.elapsed() <= within, "{engine}: koniec dopiero po {:?}", t.elapsed());
            return st.signal();
        }
        assert!(t.elapsed() < Duration::from_secs(20), "{engine}: program się nie kończy");
        std::thread::sleep(Duration::from_millis(5));
    }
}
fn log(srv: &Server) -> String {
    srv.log.lock().unwrap().clone()
}
const FINISHING: &str = "Sowa: kończę to, co zaczęte; następne Ctrl+C kończy od razu\n";

#[test]
fn w_kolko_z_przerwa() {
    each("tlo-kolko", "", |engine, tag, mut srv, far| {
        // Pierwsze wywołanie idzie od razu, a każde następne sekundę po końcu poprzedniego.
        wait_for("pierwsze wywołanie", || number(&srv, "GET /get/runs") > 0);
        let (first, t) = (number(&srv, "GET /get/runs"), Instant::now());
        wait_for("trzy następne", || number(&srv, "GET /get/runs") >= first + 3);
        let took = t.elapsed();
        assert!(took > Duration::from_millis(1900) && took < Duration::from_secs(8), "{engine}: {took:?}");

        // Gdy praca czeka na obcy serwer, żądania idą dalej, a drugie wywołanie nie rusza.
        set(&srv, "send", tag);
        let path = format!("/{tag}");
        far.came(&path, 1);
        let runs = number(&srv, "GET /get/runs");
        std::thread::sleep(Duration::from_millis(1500));
        assert_eq!((number(&srv, "GET /get/runs"), number(&srv, "GET /get/sent"), far.count(&path)), (runs, 0, 1), "{engine}");
        far.open(&path);
        far.open(&format!("{path}-done-3"));
        wait_for("następne wywołanie", || number(&srv, "GET /get/runs") > runs);
        assert_eq!((number(&srv, "GET /get/sent"), far.count(&path)), (1, 1), "{engine}");

        // W przerwie nie ma czego kończyć, także gdy klient dostał odpowiedź, a jeszcze nie zamknął połączenia.
        let mut answered = srv.open();
        answered.send(request("GET /get/sent", "").replacen("\r\n", "\r\nConnection: close\r\n", 1));
        assert!(answered.answer("GET").code == 200 && answered.closed(), "{engine}");
        kill("-TERM", &srv.p);
        assert_eq!(ended(engine, &mut srv.p, Duration::from_secs(2)), Some(15), "{engine}");
        let (log, err) = srv.stop();
        assert!(!log.contains(FINISHING) && err.lines().all(|l| l.starts_with("uwaga: ")), "{engine}: {log}{err}");
    });
}

#[test]
fn blad_konczy_tylko_jedno_wywolanie() {
    each("tlo-blad", "", |engine, _, srv, _| {
        set(&srv, "error", "x");
        let errors = || srv.err.lock().unwrap().matches("indeks 7 poza listą").count();
        wait_for("dwa błędy", || errors() >= 2);
        assert_eq!(srv.ask("PUT /off/error", "").code, 200, "{engine}");
        let (runs, before) = (number(&srv, "GET /get/runs"), errors());
        wait_for("dwa dobre wywołania", || number(&srv, "GET /get/runs") >= runs + 2);
        assert!(errors() <= before + 1, "{engine}");
    });
}

#[test]
fn limit_czasu() {
    each("tlo-limit", "\n[program]\nmax_request_seconds = 1\n", |engine, tag, srv, far| {
        set(&srv, "twice", tag);
        let path = format!("/{tag}");
        // Pierwsze czekanie kończy się po sekundzie, a drugie już się nie zaczyna.
        far.came(&path, 2);
        let err = srv.err.lock().unwrap().clone();
        assert!(err.contains("trwało dłużej niż 1 s (max_request_seconds w sowa.toml)"), "{engine}: {err}");
        srv.ask("PUT /off/twice", "");
        let runs = number(&srv, "GET /get/runs");
        wait_for("następne wywołanie", || number(&srv, "GET /get/runs") > runs + 1);
    });
}

// Praca w tle czeka na żądanie, które trzyma te same dane, więc żaden zapis nie ginie.
#[test]
fn wspolne_dane() {
    each("tlo-dane", "", |engine, tag, srv, far| {
        let path = format!("{tag}-hold");
        let mut c = srv.open();
        c.send(request("POST /hold/k", &path));
        far.came(&format!("/{path}"), 1);
        set(&srv, "take", "k");
        std::thread::sleep(Duration::from_millis(1500));
        assert_eq!(number(&srv, "GET /get/k"), 0, "{engine}");
        far.open(&format!("/{path}"));
        assert_eq!(c.answer("POST").body, format!("/{path}"), "{engine}");
        wait_for("praca po żądaniu", || number(&srv, "GET /get/k") == 10);
        assert_eq!(far.count(&format!("/{path}")), 1, "{engine}");
    });
}

#[test]
fn zatrzymanie_konczy_to_co_zaczete() {
    each("tlo-koniec", "", |engine, tag, mut srv, far| {
        set(&srv, "send", tag);
        let (work, slow) = (format!("/{tag}"), format!("{tag}-slow"));
        far.came(&work, 1);
        // Żądanie, które czeka na obcy serwer, żądanie przysłane do połowy i połączenie, na którym nic się nie dzieje.
        let (mut waits, mut half, mut idle) = (srv.open(), srv.open(), srv.open());
        waits.send(request("POST /wait/x", &slow));
        far.came(&format!("/{slow}"), 1);
        idle.send(request("GET /get/sent", ""));
        assert_eq!(idle.answer("GET").get("Connection"), None, "{engine}");
        half.send("GET /get/sent HTTP/1.1\r\nHost: 127.0.0.1\r\n");
        // Ta odpowiedź przychodzi po tym, jak serwer odczytał połowę tamtego żądania.
        number(&srv, "GET /get/runs");

        kill("-TERM", &srv.p);
        assert!(idle.closed(), "{engine}");
        wait_for("koniec nasłuchu", || std::net::TcpStream::connect(("127.0.0.1", srv.port)).is_err());
        half.send("\r\n");
        let a = half.answer("GET");
        assert_eq!((a.code, a.get("Connection"), a.body.as_str()), (200, Some("close"), "0"), "{engine}");
        assert!(half.closed(), "{engine}");
        far.open(&format!("/{slow}"));
        let a = waits.answer("POST");
        assert_eq!((a.code, a.get("Connection"), a.body.as_str()), (200, Some("close"), &*format!("/{slow}")), "{engine}");
        assert!(waits.closed(), "{engine}");

        // Praca w tle trwa do końca, także to, co robi po odpowiedzi, a nowa się nie zaczyna.
        assert!(srv.p.try_wait().unwrap().is_none(), "{engine}");
        let done = format!("{work}-done-3");
        far.open(&done);
        far.open(&work);
        assert_eq!(ended(engine, &mut srv.p, Duration::from_secs(3)), Some(15), "{engine}");
        assert_eq!((far.count(&work), far.count(&done)), (1, 1), "{engine}");
        let (log, _) = srv.stop();
        assert_eq!(log.matches(FINISHING).count(), 1, "{engine}: {log}");
        assert!(log.contains("POST /wait/x → 200"), "{engine}: {log}");
    });
}

#[test]
fn drugi_sygnal_konczy_od_razu() {
    each("tlo-drugi", "", |engine, tag, mut srv, far| {
        set(&srv, "send", tag);
        far.came(&format!("/{tag}"), 1);
        kill("-INT", &srv.p);
        wait_for("pierwszy sygnał", || log(&srv).contains(FINISHING));
        std::thread::sleep(Duration::from_millis(300));
        assert!(srv.p.try_wait().unwrap().is_none(), "{engine}");
        kill("-INT", &srv.p);
        assert_eq!(ended(engine, &mut srv.p, Duration::from_secs(1)), Some(2), "{engine}");
    });
}

// Serwer bez pracy w tle zatrzymuje się tak samo, a sygnał pominięty przez tego, kto go uruchomił, dalej nic nie robi.
#[test]
fn bez_pracy_w_tle() {
    let far = Far::new();
    let dir = project_for("tlo-bez", &far, "");
    std::fs::write(dir.join("impl/web.impl.sowa"), IMPL.replace(", background: () => work(db, api))", ")\n\nfn unused(db: Db, api: Http)\n  work(db, api)")).unwrap();
    for (i, exe) in build(&dir).iter().enumerate() {
        let mut c = Command::new("sh");
        c.args(["-c", "trap '' INT; exec \"$0\""]).arg(exe);
        let mut srv = Server::start(c);
        kill("-INT", &srv.p);
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(number(&srv, "GET /get/runs"), 0);
        let (mut c, slow) = (srv.open(), format!("n{i}"));
        c.send(request("POST /wait/x", &slow));
        far.came(&format!("/{slow}"), 1);
        kill("-TERM", &srv.p);
        wait_for("koniec nasłuchu", || log(&srv).contains(FINISHING));
        far.open(&format!("/{slow}"));
        assert_eq!(c.answer("POST").body, format!("/{slow}"));
        assert_eq!(ended("sowa build", &mut srv.p, Duration::from_secs(3)), Some(15));
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Każda linia z `// błąd` ma błąd z tym tekstem, a reszta programu żadnego.
#[test]
fn zle_uzycia() {
    let dir = files("tlo-zle", cases::BAD);
    let out = sowa(&dir, &["check"], b"");
    let errors: Vec<&str> = out.stderr.lines().filter_map(|l| l.strip_prefix("błąd: impl/main.impl.sowa:")).collect();
    for (i, line) in cases::BAD.last().unwrap().1.lines().enumerate() {
        let here: Vec<&str> = errors.iter().filter_map(|e| e.strip_prefix(&format!("{}: ", i + 1))).collect();
        match line.split_once("// błąd: ") {
            Some((_, want)) => assert!(here.iter().any(|e| e.contains(want)), "linia {}: ma być {want}, a jest {here:?}", i + 1),
            None => assert!(here.is_empty(), "linia {}: {here:?}", i + 1),
        }
    }
    let good = files("tlo-dobre", cases::GOOD);
    let out = sowa(&good, &["check"], b"");
    assert_eq!((out.code, out.stderr.as_str()), (Some(0), ""), "{}", out.text());
    std::fs::remove_dir_all(dir).unwrap();
    std::fs::remove_dir_all(good).unwrap();
}
