// Kilka procesów serwera: `processes` w sowa.toml. Każdy wykonuje całe main i odpowiada na tym samym porcie, a koniec
// jednego kończy wszystkie. `sowa run` ma zawsze jeden. Tu jest też `log = false`.
mod wspolne;
use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::Duration;
use wspolne::far::Far;
use wspolne::serwer::*;
use wspolne::*;

const SRC: &str = "type Request\n  path: String\ntype Response = Ok(body: String) | NotFound(body: String)\n\n\
    fn main(terminal: Terminal, random: Random, web: Server)\n";
// Liczba z `first` jest inna w każdym procesie, więc po niej widać, który odpowiada.
const CODE: &str = r#"fn main(terminal: Terminal, random: Random, web: Server)
  if contains(terminal.args(), "migrate")
    terminal.write("migrated\n")
    return
  first = random.int(1, 1000000000)
  web.serve(req => answer(req, first))

fn answer(req: Request, first: Int) -> Response
  match segments(req.path)
    ["id"]   => return Ok(body: to_string(first))
    ["deep"] => return Ok(body: to_string(deep(1000000000)))
    _        => return NotFound(body: req.path)

fn deep(n: Int) -> Int
  if n == 0
    return 0
  return deep(n - 1) + n % 7
"#;

fn project(name: &str, web: &str) -> PathBuf {
    let toml = format!(
        "[project]\nname = \"s\"\n\n[resources]\nterminal = {{ type = \"Terminal\" }}\nrandom = {{ type = \"Random\", seed = 5 }}\n\
         web = {{ type = \"Server\", listen = \"127.0.0.1:0\"{web} }}\n"
    );
    files(
        &format!("server-processes-{name}"),
        &[("sowa.toml", &toml), ("src/main.sowa", SRC), ("impl/main.impl.sowa", CODE)],
    )
}

// Numery procesów potomnych.
fn children(pid: u32) -> Vec<String> {
    let o = Command::new("ps").args(["-A", "-o", "pid=,ppid="]).output().unwrap();
    let all = String::from_utf8(o.stdout).unwrap();
    let pairs = all.lines().map(|l| l.split_whitespace().collect::<Vec<_>>());
    pairs.filter(|p| p[1] == pid.to_string()).map(|p| p[0].to_string()).collect()
}
// Proces, który skończył pracę, a na którego nikt już nie czeka, `ps` pokazuje jeszcze chwilę jako zombie.
fn alive(pid: &str) -> bool {
    let o = Command::new("ps").args(["-o", "stat=", "-p", pid]).output().unwrap();
    let state = String::from_utf8(o.stdout).unwrap();
    !state.trim().is_empty() && !state.contains('Z')
}
fn signal_to(sig: &str, pid: &str) {
    assert!(Command::new("kill").args([sig, pid]).status().unwrap().success());
}

// Czeka na koniec programu, ale nie bez końca.
fn ended(p: &mut Child) -> ExitStatus {
    let mut status = None;
    wait_for("koniec programu", || {
        status = p.try_wait().unwrap();
        status.is_some()
    });
    status.unwrap()
}
// Po końcu programu nie ma żadnego z jego procesów ani nikogo na porcie.
fn gone(name: &str, port: u16, pids: &[String]) {
    wait_for(&format!("{name}: koniec procesów"), || !pids.iter().any(|p| alive(p)));
    assert!(TcpStream::connect(("127.0.0.1", port)).is_err(), "{name}: ktoś słucha na porcie {port}");
}

// Ile procesów odpowiada przy `processes = 3`: `sowa run`, także z --native, działa w kompilatorze, więc w jednym.
fn processes(name: &str) -> usize {
    if name.starts_with("sowa run") { 1 } else { 3 }
}

// Odpowiedzi z tylu połączeń, aż odezwą się wszystkie procesy.
fn everyone(name: &str, srv: &Server, processes: usize) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    wait_for(&format!("{name}: odpowiedź każdego procesu"), || {
        // Otwarte naraz, więc zajęty proces zostawia następne innym.
        let mut open: Vec<Client> = (0..32).map(|_| srv.open()).collect();
        open.iter_mut().for_each(|c| c.send(request("GET /id", "")));
        ids.extend(open.iter_mut().map(|c| c.answer("GET").body));
        ids.len() >= processes
    });
    ids
}

#[test]
fn each_process_answers() {
    let dir = project("answer", ", processes = 3");
    let mut before = None;
    for (name, srv) in both(&dir) {
        let want = processes(name);
        let ids = everyone(name, &srv, want);
        assert_eq!(ids.len(), want, "{name}: {ids:?}");
        // Ziarno jest stałe, więc każde uruchomienie losuje to samo.
        if want > 1 {
            assert_eq!(before.get_or_insert(ids.clone()), &ids, "{name}");
        }
        let pids = children(srv.p.id());
        assert_eq!(pids.len(), if want > 1 { want } else { 0 }, "{name}");
        let port = srv.port;
        let asked = srv.ask("GET /ostatnie", "");
        assert_eq!((asked.code, &*asked.body), (404, "/ostatnie"), "{name}");
        let (log, err) = srv.stop();
        assert_eq!(err, "", "{name}");
        // Cały wiersz w logu, a adres serwera tylko raz (Server::start już go przeczytał).
        assert!(
            log.lines().all(|l| l.starts_with("GET /id → 200 (") || l.starts_with("GET /ostatnie → 404 (")),
            "{name}: {log}"
        );
        gone(name, port, &pids);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Jak by się nie skończył program, nie zostaje po nim żaden proces, a kod jest taki jak przy jednym procesie.
#[test]
fn all_end_together() {
    use std::os::unix::process::ExitStatusExt;
    let dir = project("end", ", processes = 3");
    for exe in build(&dir) {
        let name = exe.file_name().unwrap().to_str().unwrap().to_string();
        let start = || {
            let mut c = Command::new(&exe);
            c.current_dir(&dir).env("SOWA_LANG", "en");
            let srv = Server::start(c);
            everyone(&name, &srv, 3);
            let pids = children(srv.p.id());
            assert_eq!(pids.len(), 3, "{name}");
            (srv, pids)
        };
        // Sygnał do programu: kto na niego czeka, widzi ten sygnał.
        for (sig, number) in [("-TERM", 15), ("-INT", 2), ("-HUP", 1)] {
            let (mut srv, pids) = start();
            kill(sig, &srv.p);
            assert_eq!(ended(&mut srv.p).signal(), Some(number), "{name}");
            gone(&name, srv.port, &pids);
        }
        // Nadrzędny ginie i nie może nic powiedzieć pozostałym.
        let (mut srv, pids) = start();
        kill("-KILL", &srv.p);
        ended(&mut srv.p);
        gone(&name, srv.port, &pids);
        // Ginie jeden z procesów.
        let (mut srv, pids) = start();
        signal_to("-KILL", &pids[1]);
        assert_eq!(ended(&mut srv.p).code(), Some(128 + 9), "{name}");
        gone(&name, srv.port, &pids);
        // Błąd, który kończy program: rekurencja bez końca.
        let (mut srv, pids) = start();
        let mut c = srv.open();
        c.send(request("GET /deep", ""));
        assert_eq!(ended(&mut srv.p).code(), Some(1), "{name}");
        gone(&name, srv.port, &pids);
        assert_eq!(srv.stop().1, "program error: recursion is too deep\n", "{name}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Każdy proces rozmawia z siecią. Na macOS libcurl sięga po biblioteki systemu, które nie działają w procesie
// oddzielonym od programu z wątkami.
#[test]
fn each_process_uses_network() {
    let far = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://127.0.0.1:{}", far.local_addr().unwrap().port());
    std::thread::spawn(move || {
        for c in far.incoming() {
            let mut c = c.unwrap();
            let _ = c.read(&mut [0; 4096]);
            let _ = c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\nConnection: close\r\n\r\nfar");
        }
    });
    let toml = format!(
        "[project]\nname = \"s\"\n\n[resources]\nrandom = {{ type = \"Random\", seed = 5 }}\napi = {{ type = \"Http\", url = \"{url}\" }}\n\
         web = {{ type = \"Server\", listen = \"127.0.0.1:0\", processes = 3 }}\n"
    );
    let src = SRC.replace("terminal: Terminal, random: Random", "random: Random, api: Http");
    let code = "fn main(random: Random, api: Http, web: Server)\n  first = random.int(1, 1000000000)\n  \
        web.serve(req => answer(req, first, api))\n\nfn answer(req: Request, first: Int, api: Http) -> Response\n  \
        match api.get(\"/\")\n    HttpResponse r => return Ok(body: r.body + to_string(first))\n    _ => return NotFound(body: req.path)\n";
    let dir = files(
        "server-processes-network",
        &[("sowa.toml", &toml), ("src/main.sowa", &src), ("impl/main.impl.sowa", code)],
    );
    for (name, srv) in both(&dir) {
        let ids = everyone(name, &srv, processes(name));
        assert!(ids.iter().all(|id| id.starts_with("far")), "{name}: {ids:?}");
        assert_eq!(srv.stop().1, "", "{name}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Praca w tle i zapytanie, które czeka na obcy serwer.
fn with_work(name: &str, far: &Far) -> PathBuf {
    let toml = format!(
        "[project]\nname = \"s\"\n\n[resources]\nrandom = {{ type = \"Random\", seed = 5 }}\napi = {{ type = \"Http\", url = \"http://127.0.0.1:{}\" }}\n\
         web = {{ type = \"Server\", listen = \"127.0.0.1:0\", processes = 3 }}\n",
        far.port
    );
    let src = SRC.replace("terminal: Terminal, random: Random", "random: Random, api: Http");
    let code = r#"fn main(random: Random, api: Http, web: Server)
  first = random.int(1, 1000000000)
  web.serve(req => answer(req, first, api), background: () => work(first, api))

fn answer(req: Request, first: Int, api: Http) -> Response
  if req.path == "/wait" && api.get("/wait") is HttpError
    return NotFound(body: req.path)
  if req.path == "/busy" && busy() < 0
    return NotFound(body: req.path)
  return Ok(body: to_string(first))

// Ok. 0,2 s liczenia.
fn busy() -> Int
  var x = 1
  var i = 0
  while i < 100000000
    x = (x * 31 + i) % 1000003
    i = i + 1
  return x

fn work(first: Int, api: Http)
  for path in ["/work", "/work-" + to_string(first)]
    if api.get(path) is HttpError
      return
"#;
    files(
        &format!("server-processes-{name}"),
        &[("sowa.toml", &toml), ("src/main.sowa", &src), ("impl/main.impl.sowa", code)],
    )
}

// Dwa wywołania pracy w tle nie trwają naraz, więc ma ją tylko jeden proces.
#[test]
fn one_process_works_in_background() {
    let far = Far::new();
    far.open("*");
    let dir = with_work("work", &far);
    for exe in build(&dir) {
        let mut c = Command::new(&exe);
        c.current_dir(&dir);
        let srv = Server::start(c);
        let ids = everyone("build", &srv, 3);
        let before = far.count("/work");
        far.came("/work", before + 3);
        let workers = ids.iter().filter(|id| far.count(&format!("/work-{id}")) > 0).count();
        assert_eq!(workers, 1, "{}", exe.display());
        assert_eq!(srv.stop().1, "", "{}", exe.display());
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Ctrl+C dostają wszystkie procesy naraz. Każdy kończy zaczęte zapytania, a dopiero drugie przerywa je od razu.
#[test]
fn stop_finishes_what_has_started() {
    use std::os::unix::process::{CommandExt, ExitStatusExt};
    const FINISHING: &str = "Sowa: kończę to, co zaczęte; następne Ctrl+C kończy od razu\n";
    let far = Far::new();
    far.open("/work");
    let dir = with_work("stop", &far);
    for exe in build(&dir) {
        let name = exe.file_name().unwrap().to_str().unwrap();
        for twice in [false, true] {
            far.close();
            let mut c = Command::new(&exe);
            c.current_dir(&dir).process_group(0);
            let mut srv = Server::start(c);
            // Po połączeniu w każdym procesie: gdy jeden liczy, następne bierze inny.
            let (mut open, mut ids) = (vec![], BTreeSet::new());
            wait_for("odpowiedź każdego procesu", || {
                let mut more = vec![];
                for _ in 0..3 {
                    let mut c = srv.open();
                    c.send(request("GET /busy", ""));
                    more.push(c);
                    std::thread::sleep(Duration::from_millis(20));
                }
                ids.extend(more.iter_mut().map(|c| c.answer("GET").body));
                open.append(&mut more);
                ids.len() == 3
            });
            let pids = children(srv.p.id());
            let group = format!("-{}", srv.p.id());
            let interrupt = || assert!(Command::new("kill").args(["-INT", "--", &group]).status().unwrap().success());
            open.iter_mut().for_each(|c| c.send(request("GET /wait", "")));
            far.came("/wait", open.len());
            interrupt();
            wait_for("koniec nasłuchu", || TcpStream::connect(("127.0.0.1", srv.port)).is_err());
            std::thread::sleep(Duration::from_millis(300));
            assert!(srv.p.try_wait().unwrap().is_none(), "{name}");
            assert_eq!(pids.iter().filter(|p| alive(p)).count(), 3, "{name}");
            if twice {
                interrupt();
            } else {
                far.open("*");
                for c in &mut open {
                    let a = c.answer("GET");
                    assert_eq!((a.code, a.get("Connection")), (200, Some("close")), "{name}");
                    assert!(ids.contains(&a.body) && c.closed(), "{name}");
                }
            }
            assert_eq!(ended(&mut srv.p).signal(), Some(2), "{name}");
            gone(name, srv.port, &pids);
            let (log, err) = srv.stop();
            assert_eq!((log.matches(FINISHING).count(), &*err), (1, ""), "{name}: {log}");
            let answers = log.matches("GET /wait → 200").count();
            assert_eq!(answers, if twice { 0 } else { open.len() }, "{name}: {log}");
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

fn run_exe(exe: &Path, dir: &Path, args: &[&str]) -> Out {
    let mut c = Command::new(exe);
    c.current_dir(dir).args(args);
    run(c, b"")
}

// Program, który tym razem nie dochodzi do serve, robi swoje raz.
#[test]
fn work_without_serve_happens_once() {
    let dir = project("once", ", processes = 4");
    for exe in build(&dir) {
        let o = run_exe(&exe, &dir, &["migrate"]);
        assert_eq!((o.code, &*o.text(), &*o.stderr), (Some(0), "migrated\n", ""), "{}", exe.display());
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn taken_port_is_one_error() {
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let dir = project("taken", ", processes = 4");
    let toml = std::fs::read_to_string(dir.join("sowa.toml")).unwrap();
    let port = taken.local_addr().unwrap().port();
    std::fs::write(dir.join("sowa.toml"), toml.replace("127.0.0.1:0", &format!("127.0.0.1:{port}"))).unwrap();
    for exe in build(&dir) {
        let o = run_exe(&exe, &dir, &[]);
        assert_eq!((o.code, &*o.text()), (Some(1), ""), "{}", o.stderr);
        assert_eq!(
            o.stderr.matches(&format!("Server: nie da się słuchać na 127.0.0.1:{port}")).count(),
            1,
            "{}",
            o.stderr
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Domyślnie, z `processes = 1` i z SOWA_THREADS=1 jest jeden proces.
#[test]
fn one_process() {
    for (name, web, threads) in [("none", "", "4"), ("one", ", processes = 1", "4"), ("threads", ", processes = 3", "1")] {
        let dir = project(name, web);
        for exe in build(&dir) {
            let mut c = Command::new(&exe);
            c.current_dir(&dir).env("SOWA_THREADS", threads);
            let srv = Server::start(c);
            assert_eq!(everyone(name, &srv, 1).len(), 1, "{name}");
            assert!(children(srv.p.id()).is_empty(), "{name}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}

// Bez logu zapytań: na wyjściu jest tylko adres serwera i to, co pisze program.
#[test]
fn no_log_of_requests() {
    for (i, (web, lines)) in [(", log = false", 0), (", log = true", 2), (", processes = 2, log = false", 0)]
        .into_iter()
        .enumerate()
    {
        let dir = project(&format!("log-{i}"), web);
        for (name, srv) in both(&dir) {
            assert_eq!(srv.ask("GET /id", "").code, 200, "{name}");
            assert_eq!(srv.ask("GET /brak", "").code, 404, "{name}");
            if lines > 0 {
                let log = srv.log.clone();
                wait_for("log", || log.lock().unwrap().lines().count() == lines);
            }
            let (log, err) = srv.stop();
            assert_eq!((log.lines().count(), &*err), (lines, ""), "{name}: {log}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}

// Wiersze z kilku procesów nie mieszają się w jednym logu, także gdy każdy ma dużo do zapisania.
#[test]
fn whole_lines_in_log() {
    let dir = project("lines", ", processes = 4");
    let exe = build(&dir).pop().unwrap();
    let mut c = Command::new(exe);
    c.current_dir(&dir);
    let srv = Server::start(c);
    let path = format!("/{}", "d".repeat(150));
    std::thread::scope(|s| {
        for _ in 0..16 {
            s.spawn(|| {
                let mut c = srv.open();
                for _ in 0..20 {
                    c.send(request(&format!("GET {path}"), "").repeat(20));
                    (0..20).for_each(|_| assert_eq!(c.answer("GET").code, 404));
                }
            });
        }
    });
    let log = srv.log.clone();
    wait_for("log", || log.lock().unwrap().lines().count() >= 16 * 20 * 20);
    let want = format!("GET {path} → 404 (");
    for line in log.lock().unwrap().lines() {
        assert!(line.starts_with(&want) && line.ends_with(" ms)") && line.len() < want.len() + 20, "{line}");
    }
    drop(srv);
    std::fs::remove_dir_all(dir).unwrap();
}

// Potok zamknięty przez program obok: gdy `sowa` nie ma kto czytać, procesy i tak się kończą.
#[test]
fn closed_output() {
    let dir = project("closed", ", processes = 2");
    let exe = build(&dir).pop().unwrap();
    let mut p = Command::new(exe)
        .current_dir(&dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut out = p.stdout.take().unwrap();
    let mut text = String::new();
    while !text.ends_with('\n') {
        let mut b = [0];
        assert_eq!(out.read(&mut b).unwrap(), 1);
        text.push(b[0] as char);
    }
    let port: u16 = text.trim_end().rsplit(':').next().unwrap().parse().unwrap();
    wait_for("dwa procesy", || children(p.id()).len() == 2);
    let pids = children(p.id());
    drop(out);
    // Pierwszy zapis w logu trafia w zamknięty potok.
    let _ = TcpStream::connect(("127.0.0.1", port)).map(|mut c| {
        let _ = c.write_all(request("GET /id", "").as_bytes());
        let _ = c.read(&mut [0; 64]);
    });
    assert_eq!(ended(&mut p).code(), Some(141));
    gone("closed", port, &pids);
    std::fs::remove_dir_all(dir).unwrap();
}

// Program jest pisany tak, jakby zapytania szły po jednym, więc kilku procesów nie ma obok danych, których nikt poza
// programem nie pilnuje.
#[test]
fn wrong_settings() {
    let number = "processes musi być liczbą całkowitą od 1 do 256";
    let log = "log musi być true albo false";
    let body = "max_body_mb musi być liczbą całkowitą od 1 do 1024";
    let db = "processes nie działa razem z db (Db): między get a save mógłby wejść inny proces";
    let disk = "processes nie działa razem z disk (Files): między read a write mógłby wejść inny proces";
    let tools = "processes nie działa razem z tools (ExecutableFiles): między read a write mógłby wejść inny proces";
    let cases: &[(&str, &str, Option<&str>)] = &[
        ("processes = 0", "", Some(number)),
        ("processes = 257", "", Some(number)),
        ("processes = -2", "", Some(number)),
        ("processes = \"auto\"", "", Some(number)),
        ("processes = true", "", Some(number)),
        ("log = \"no\"", "", Some(log)),
        ("log = 0", "", Some(log)),
        ("max_body_mb = 0", "", Some(body)),
        ("max_body_mb = 1025", "", Some(body)),
        ("max_body_mb = \"2\"", "", Some(body)),
        ("max_body_mb = 1024", "", None),
        ("processes = 2", "db = { type = \"Db\" }", Some(db)),
        ("processes = 2", "disk = { type = \"Files\", dir = \"data\" }", Some(disk)),
        ("processes = 2", "tools = { type = \"ExecutableFiles\", dir = \"data\" }", Some(tools)),
        ("processes = 256", "", None),
        ("processes = 1", "db = { type = \"Db\" }", None),
        ("processes = 2", "net = { type = \"Tcp\", url = \"x://127.0.0.1:1\" }", None),
        ("log = false", "db = { type = \"Db\" }", None),
    ];
    for (i, (web, more, want)) in cases.iter().enumerate() {
        let toml = format!("[project]\nname = \"s\"\n\n[resources]\n{more}\nweb = {{ type = \"Server\", {web} }}\n");
        let param = more
            .split_once(" = { type = \"")
            .map(|(name, ty)| format!("{name}: {}, ", ty.split('"').next().unwrap()));
        let main = format!("fn main({}web: Server)\n", param.unwrap_or_default());
        let src = format!("{}{main}", SRC.split("fn main").next().unwrap());
        let code = format!("{main}  web.serve(req => NotFound(body: req.path))\n");
        let text = [("sowa.toml", &*toml), ("src/main.sowa", &src), ("impl/main.impl.sowa", &code)];
        let dir = files(&format!("server-processes-wrong-{i}"), &text);
        let o = sowa(&dir, &["check"], b"");
        let errors: Vec<&str> = o.stderr.lines().filter_map(|l| l.strip_prefix("błąd: ")).collect();
        let want: Vec<String> = want.iter().map(|w| format!("sowa.toml:6: [resources] web: {w}")).collect();
        assert_eq!(errors, want, "{web} {more}: {}", o.stderr);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
