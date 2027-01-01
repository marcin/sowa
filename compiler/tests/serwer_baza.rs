// Serwer z bazą w pliku. Zapisy z kilku żądań zatwierdza razem, dziennik bazy przepisuje w tle, a z tej samej bazy
// może korzystać inny program. Nic z tego nie może zmienić odpowiedzi ani tego, co zostaje w bazie.
mod wspolne;
use std::io::{BufRead, Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Barrier;
use wspolne::serwer::*;
use wspolne::*;

const TOML: &str = r#"[project]
name = "zapis"

[resources]
db = { type = "Db", url = "sqlite:dane.db" }
other = { type = "Db", url = "sqlite:inna.db" }
same = { type = "Db", url = "sqlite:dane.db" }
files = { type = "Files", dir = "." }
terminal = { type = "Terminal" }
web = { type = "Server", listen = "127.0.0.1:0" }
"#;

const SRC: &str = r#"type Request
  method: Method
  path: String
  body: String

type Named
  name: String(len(value) > 0)

type Response = Ok(body: String | Int | Named | List<Int>) | Created(body: Int) | NoContent | NotFound(body: String)
  | InternalServerError(body: String) | Unavailable(body: String)

fn handle(req: Request, db: Db, other: Db, same: Db, files: Files, terminal: Terminal) -> Response

fn main(db: Db, other: Db, same: Db, files: Files, terminal: Terminal, web: Server)
"#;

const IMPL: &str = r#"fn main(db: Db, other: Db, same: Db, files: Files, terminal: Terminal, web: Server)
  web.serve(req =>
    response = handle(req, db, other, same, files, terminal)
    // Tylko w main kompilator zna rodzaj uprawnienia i pisze krótszą drogą, inną dla gotowego tekstu, inną dla sklejanego.
    if req.body == "tekst"
      text = pad_left("", 70000, "x")
      terminal.write(text)
    if req.body == "sklejany"
      terminal.write("z main " + to_string(len(req.path)) + pad_left("", 70000, "x"))
    return response
  )

fn handle(req: Request, db: Db, other: Db, same: Db, files: Files, terminal: Terminal) -> Response
  match req.method, segments(req.path)
    Get,    [c]               => return Ok(body: db.all<Int>(c))
    Get,    [_, "big"]        => return Ok(body: pad_left("", 300000, "x"))
    Get,    [_, "slow"]       => return Ok(body: len(split(pad_left("", 100000, ","), ",")))
    Get,    [c, key]          => return Ok(body: db.get<Int>(c, key: key) as Int or return NotFound(body: key))
    Delete, [c, key]          =>
      db.delete(c, key: key)
      return NoContent
    Put,    ["texts", key]    =>
      db.save("texts", key: key, value: req.body)
      return NoContent
    Put,    [c, key]          =>
      db.save(c, key: key, value: len(req.body))
      return Ok(body: db.all<Int>(c))
    Post,   [c, "next"]       => return next(c, db)
    Post,   [c, "undo", key]  => return undo(c, key, req.body, db)
    Post,   [c, "both", key]  => return both(c, key, req.body, db)
    // Cofnięta transakcja nie zabiera zapisów sprzed niej i nie przeszkadza następnym.
    Post,   [c, "tried", key] =>
      db.save(c, key: "a", value: 114)
      answer = tried(c, key, req.body, db)
      db.save(c, key: "10", value: 115)
      return answer
    // Bez transakcji: po błędzie w drugim wierszu pierwszy zapis zostaje.
    Post,   [c, "error", key] =>
      db.save(c, key: key, value: 101)
      return Ok(body: Named(name: req.body))
    Post,   [c, "plain", key] =>
      db.save(c, key: key, value: 102)
      db.save(c, key: req.body, value: 103)
      return NoContent
    // Druga baza nie należy do wspólnego zapisu pierwszej.
    Post,   [c, "two", key]   =>
      db.save(c, key: key, value: 111)
      return next(c, other)
    Post,   [c, "owt", key]   =>
      answer = next(c, other)
      db.save(c, key: key, value: 112)
      return answer
    // Ten sam plik, ale inne połączenie, które nie widzi zmian przed zatwierdzeniem.
    Post,   [c, "same", key]  =>
      db.save(c, key: key, value: len(req.body))
      return Ok(body: same.get<Int>(c, key: key) as Int or return NotFound(body: key))
    Get,    [c, "same", _]    => return Ok(body: same.all<Int>(c))
    // Ślad poza bazą: przed zapisem, po zapisie i między zapisami. Tak długi tekst wychodzi na ekran od razu.
    Post,   [c, "say", key]   =>
      terminal.write("przed " + c + " " + key + pad_left("", 70000, "x") + "\n")
      db.save(c, key: key, value: 104)
      return NoContent
    Post,   [c, "print", key] =>
      db.save(c, key: key, value: 105)
      terminal.write("po " + c + " " + key + pad_left("", 70000, "x") + "\n")
      db.save(c, key: "print", value: 106)
      return NoContent
    Post,   [c, "mark", key]  =>
      files.append("slad.txt", "przed " + c + " " + key + "\n") as FileSaved or return InternalServerError(body: "plik")
      db.save(c, key: key, value: 107)
      return NoContent
    Post,   [c, "file", key]  =>
      db.save(c, key: key, value: 107)
      files.append("slad.txt", "po " + c + " " + key + "\n") as FileSaved or return InternalServerError(body: "plik")
      return NoContent
    // Przeczytany wiersz wejścia nie wróci.
    Post,   [c, "input", key] =>
      db.save(c, key: key, value: 113)
      for line in terminal.lines()
        return Ok(body: line)
      return Ok(body: "koniec")
    _ => return NotFound(body: req.path)

fn next(c: String, db: Db) -> Response
  number = db.transaction(tx =>
    number = (tx.get<Int>("counters", key: c) as Int or 0) + 1
    tx.save("counters", key: c, value: number)
    tx.save(c, key: to_string(number), value: number)
    return number
  ) as Int or return Unavailable(body: "baza")
  return Created(body: number)

// Pusta nazwa to błąd programu w środku transakcji.
fn undo(c: String, key: String, name: String, db: Db) -> Response
  named = db.transaction(tx =>
    tx.save(c, key: key, value: 108)
    return Named(name: name)
  ) as Named or return Unavailable(body: "baza")
  return Ok(body: named)

// Gdy text nie jest liczbą, `try` cofa transakcję.
fn tried(c: String, key: String, text: String, db: Db) -> Response
  match stored(c, key, text, db)
    Int n      => return Created(body: n)
    NotANumber => return NotFound(body: text)
    DbError    => return Unavailable(body: "baza")

fn stored(c: String, key: String, text: String, db: Db) -> Int | NotANumber | DbError
  return db.transaction(tx =>
    tx.save(c, key: key, value: 116)
    tx.delete(c, key: "a")
    return try parse_int(text)
  )

// Drugi zapis może odrzucić wyzwalacz.
fn both(c: String, key: String, second: String, db: Db) -> Response
  saved = db.transaction(tx =>
    tx.save(c, key: key, value: 109)
    tx.save(c, key: second, value: 110)
    return tx.all<Int>(c)
  ) as List<Int> or return Unavailable(body: "baza")
  return Ok(body: saved)
"#;

// Wyzwalacz odrzuca sam zapis albo, jak przy pełnym dysku, cofa od razu całą transakcję.
const TRIGGER: &str = "CREATE TRIGGER t BEFORE INSERT ON sowa_kv BEGIN
    SELECT RAISE(ABORT, 'jeden zapis') WHERE NEW.key = 'zakaz';
    SELECT RAISE(ROLLBACK, 'całość') WHERE NEW.key = 'całość';
  END";

// Zbudowany projekt i pusta baza z wyzwalaczem.
fn built(name: &str) -> PathBuf {
    let dir = files(name, &[("sowa.toml", TOML), ("src/web.sowa", SRC), ("impl/web.impl.sowa", IMPL)]);
    build(&dir);
    sql(&dir.join("dane.db"), &format!("PRAGMA journal_mode = WAL; {} {}", KV, TRIGGER));
    dir
}

// Katalog na jedną próbę: projekt dla `sowa run`, pusta baza z wyzwalaczem z `dir` i wejście programu.
fn work(dir: &Path, name: &str) -> PathBuf {
    let at = files(name, &[("sowa.toml", TOML), ("src/web.sowa", SRC), ("impl/web.impl.sowa", IMPL), (INPUT, "pierwszy\ndrugi\n")]);
    std::fs::copy(dir.join("dane.db"), at.join("dane.db")).unwrap();
    at
}
const INPUT: &str = "wejscie.txt";

// Program `.sowa/<exe>` zbudowany w `dir`, który pracuje w katalogu `at`.
fn app(dir: &Path, exe: &str, at: &Path) -> Command {
    let mut c = Command::new(dir.join(".sowa").join(exe));
    c.current_dir(at);
    c
}
fn run(at: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_sowa"));
    c.arg("run").arg(at);
    c
}

// Żądania jednego połączenia, na jego własnej kolekcji. Na `trouble` żądań na sto przypada kłopot: błąd programu,
// błąd bazy albo ślad poza bazą.
fn requests(g: &mut Rng, c: usize, trouble: i64) -> Vec<String> {
    let one = |g: &mut Rng| {
        let key = g.pick(&["1", "2", "3", "10", "a"]);
        let size = "x".repeat(g.below(40) as usize);
        if g.below(100) < trouble {
            return match g.below(16) {
                0 => request(&format!("POST /c{}/undo/{}", c, key), g.pick(&["", "", "nazwa"])),
                1 => request(&format!("POST /c{}/error/{}", c, key), g.pick(&["", "", "nazwa"])),
                2 | 3 => request(&format!("POST /c{}/both/{}", c, key), g.pick(&["zakaz", "całość", "7"])),
                4 => request(&format!("POST /c{}/plain/{}", c, key), g.pick(&["zakaz", "całość", "7", "tekst", "sklejany"])),
                5 => request(&format!("POST /c{}/say/{}", c, key), ""),
                6 => request(&format!("POST /c{}/print/{}", c, key), ""),
                7 => request(&format!("POST /c{}/two/{}", c, key), ""),
                8 => request(&format!("POST /c{}/owt/{}", c, key), ""),
                9 => request(&format!("POST /c{}/mark/{}", c, key), ""),
                // Tylko jedno połączenie, bo kolejność między połączeniami bywa różna.
                10 if c == 0 => request("POST /c0/input/1", ""),
                11 => request(&format!("POST /c{}/same/{}", c, key), &size),
                12 => request(&format!("GET /c{}/same/{}", c, key), ""),
                13 | 14 => request(&format!("POST /c{}/tried/{}", c, key), g.pick(&["", "x", "7"])),
                _ => request(&format!("POST /c{}/file/{}", c, key), ""),
            };
        }
        match g.below(40) {
            0..=11 => request(&format!("PUT /c{}/{}", c, key), &size),
            12..=21 => request(&format!("POST /c{}/next", c), ""),
            22..=27 => request(&format!("DELETE /c{}/{}", c, key), ""),
            28..=32 => request(&format!("GET /c{}", c), ""),
            33..=36 => request(&format!("GET /c{}/{}", c, key), ""),
            37 => request(&format!("GET /c{}/slow", c), ""),
            38 => request(&format!("GET /c{}/big", c), ""),
            _ => request("BREW /", ""),
        }
    };
    let mut all: Vec<String> = (0..5 + g.below(30)).map(|_| one(g)).collect();
    if g.below(2) == 0 {
        let last = all.last_mut().unwrap();
        *last = last.replacen("\r\n", CLOSE, 1);
    }
    all
}
const CLOSE: &str = "\r\nConnection: close\r\n";

// Wszystko, co widać po pracy serwera: odpowiedzi, log bez czasów, stderr, plik i baza.
#[derive(PartialEq, Debug)]
struct Seen {
    answers: Vec<Vec<Answer>>,
    log: Vec<String>,
    err: Vec<String>,
    file: Vec<String>,
    db: [String; 2],
}

// `chunks`: ile żądań wysyła naraz każde połączenie. None: jedno po drugim, a połączenia też po kolei.
fn serve(c: Command, dir: &Path, asked: &[Vec<String>], chunks: Option<&[Vec<usize>]>) -> Seen {
    let srv = Server::reading(c, std::fs::File::open(dir.join(INPUT)).unwrap());
    let line = |r: &str| r.lines().next().unwrap().to_string();
    // Po „Connection: close” serwer zamyka połączenie, a następnego żądania już nie wykonuje.
    let end = |mut c: Client, all: &[String]| assert!(!all.last().unwrap().contains(CLOSE) || c.closed());
    let ready = Barrier::new(asked.len());
    let answers = match chunks {
        None => {
            let ask = |all: &Vec<String>| {
                let mut c = srv.open();
                let one = |r: &String| {
                    c.send(r);
                    c.answer(&line(r))
                };
                let got = all.iter().map(one).collect();
                end(c, all);
                got
            };
            asked.iter().map(ask).collect()
        }
        Some(chunks) => std::thread::scope(|s| {
            let (srv, ready) = (&srv, &ready);
            let ask = |(all, sizes): (&'_ Vec<String>, &'_ Vec<usize>)| {
                let (all, sizes) = (all.clone(), sizes.clone());
                s.spawn(move || {
                    let (mut c, mut got, mut at) = (srv.open(), vec![], 0);
                    ready.wait();
                    for n in sizes {
                        let part = &all[at..(at + n).min(all.len())];
                        at += part.len();
                        let after = if part.concat().contains(CLOSE) { request("PUT /po/1", "") } else { String::new() };
                        c.send(part.concat() + &after);
                        got.extend(part.iter().map(|r| c.answer(&line(r))));
                    }
                    end(c, &all);
                    got
                })
            };
            let all: Vec<_> = asked.iter().zip(chunks).map(ask).collect();
            all.into_iter().map(|t| t.join().unwrap()).collect()
        }),
    };
    // Każde żądanie ma w logu jeden wiersz. Wychodzą z bufora chwilę po odpowiedziach.
    let count: usize = asked.iter().map(Vec::len).sum();
    wait_for("log", || srv.log.lock().unwrap().matches(" → ").count() >= count);
    std::thread::sleep(std::time::Duration::from_millis(5));
    let (log, err) = srv.stop();
    let log = log.replace(&"x".repeat(70000), "…");
    let log = log.lines().map(|l| l.split(" (").next().unwrap().to_string()).collect();
    let mut seen = Seen { answers, log, err: vec![], file: vec![], db: Default::default() };
    seen.err = bare(&err).replace("[sowa] błąd programu: ", "błąd programu: ").lines().map(String::from).collect();
    seen.file = std::fs::read_to_string(dir.join("slad.txt")).unwrap_or_default().lines().map(String::from).collect();
    seen.db = ["dane.db", "inna.db"].map(|db| sql(&dir.join(db), "SELECT collection, key, value FROM sowa_kv ORDER BY 1, 2"));
    if asked.len() > 1 {
        for all in [&mut seen.log, &mut seen.err, &mut seen.file] {
            all.sort();
        }
    }
    seen
}

// Te same żądania po jednym i naraz, w dowolnie dobranych porcjach i z kilku połączeń. Klient ma dostać to samo, a w
// logu, w bazie i w pliku ma zostać to samo. Po kłopocie serwer przez sekundę zapisuje osobno, więc każda runda ma
// nowy serwer.
#[test]
fn wspolny_zapis_niczego_nie_zmienia() {
    let dir = built("zapis");
    let rounds = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let round = rounds.fetch_add(1, Ordering::Relaxed);
                if round >= 100 {
                    return;
                }
                let mut g = Rng(0x9e3779b97f4a7c15 ^ (round as u64 + 1) << 32);
                let (count, trouble) = ([1, 2, 6][round % 3], [0, 5, 20, 60][round % 4]);
                let asked: Vec<_> = (0..count).map(|c| requests(&mut g, c, trouble)).collect();
                let most = [2, 8, 40][g.below(3) as usize];
                let chunks: Vec<_> = asked.iter().map(|a| a.iter().map(|_| 1 + g.below(most) as usize).collect()).collect();
                let programs: &[&str] = if round % 2 == 0 { EXES } else { &["sowa run"] };
                for &program in programs {
                    let seen = |kind: &str, chunks: Option<&[Vec<usize>]>| {
                        let at = work(&dir, &format!("zapis-{}-{}", round, kind));
                        let c = if round % 2 == 0 { app(&dir, program, &at) } else { run(&at) };
                        let seen = serve(c, &at, &asked, chunks);
                        std::fs::remove_dir_all(at).unwrap();
                        seen
                    };
                    let (want, got) = (seen("osobno", None), seen("razem", Some(&chunks)));
                    for (c, (want, got)) in want.answers.iter().zip(&got.answers).enumerate() {
                        for (i, (w, g)) in want.iter().zip(got).enumerate() {
                            assert_eq!(w, g, "{}: runda {}, połączenie {}, żądanie {}: {:?}", program, round, c, i, asked[c][i]);
                        }
                    }
                    assert!(want == got, "{}: runda {}\nosobno: {:#?}\nrazem: {:#?}", program, round, want, got);
                }
            });
        }
    });
    std::fs::remove_dir_all(dir).unwrap();
}

// Ślad poza bazą powstaje raz, także gdy zaraz po nim inne żądanie kończy się błędem i serwer cofa wspólny zapis.
#[test]
fn slad_powstaje_raz() {
    let dir = built("slad");
    let (save, bad) = (request("PUT /c0/2", "x"), request("POST /c0/undo/3", ""));
    let ask = |(name, body): (&str, &str)| {
        let trace = request(&format!("POST /c0/{}/1", name), body);
        for asked in [[&save, &trace, &bad], [&trace, &save, &bad]] {
            let asked = asked.map(String::clone).to_vec();
            // `exe` None to `sowa run`.
            let seen = |kind: &str, exe: Option<&str>, chunks: Option<&[Vec<usize>]>| {
                let at = work(&dir, &format!("slad-{}{}-{}", name, body, kind));
                let c = match exe {
                    Some(exe) => app(&dir, exe, &at),
                    None => run(&at),
                };
                let seen = serve(c, &at, &[asked.clone()], chunks);
                std::fs::remove_dir_all(at).unwrap();
                seen
            };
            let all = Some(&[vec![3]][..]);
            for &first in EXES {
                let want = seen("osobno", Some(first), None);
                for exe in [Some(first), None] {
                    let kind = exe.unwrap_or("sowa run");
                    let got = seen(kind, exe, all);
                    assert!(want == got, "{:?}\n{} osobno: {:#?}\n{}: {:#?}", asked, first, want, kind, got);
                }
            }
        }
    };
    std::thread::scope(|s| {
        for name in ["say", "print", "mark", "file", "two", "owt", "input"] {
            s.spawn(move || ask((name, "")));
        }
        for body in ["tekst", "sklejany"] {
            s.spawn(move || ask(("plain", body)));
        }
    });
    std::fs::remove_dir_all(dir).unwrap();
}

// Że zapis był wspólny, widać tylko po dzienniku: sto osobnych transakcji dopisuje do niego kilka razy więcej stron.
#[test]
fn wspolny_zapis_oszczedza_dziennik() {
    let dir = built("oszczedny");
    for &exe in EXES {
        let size = [1, 100].map(|n| {
            let at = files(&format!("oszczedny-{}", n), &[]);
            let srv = Server::start(app(&dir, exe, &at));
            let mut c = srv.open();
            for i in 0..100 / n {
                c.send(request("POST /a/next", "").repeat(n));
                for k in 1..=n {
                    assert_eq!(c.answer("POST").body, (i * n + k).to_string());
                }
            }
            let size = std::fs::metadata(at.join("dane.db-wal")).unwrap().len();
            drop(srv);
            assert_eq!(sql(&at.join("dane.db"), "SELECT count(*), max(value + 0) FROM sowa_kv WHERE collection = 'a'"), "100|100\n");
            std::fs::remove_dir_all(at).unwrap();
            size
        });
        assert!(size[0] > 3 * size[1], "{:?}", size);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Klient wyśle treść dopiero, gdy serwer o nią poprosi. Prośba czeka z odpowiedziami innych połączeń na wspólny zapis,
// a po kłopocie wychodzi mimo wszystko, tak samo jak odpowiedź, po której połączenie się kończy.
#[test]
fn prosba_o_tresc_i_klopot() {
    let dir = built("tresc");
    for &exe in EXES {
        let at = work(&dir, "tresc-praca");
        let srv = Server::start(app(&dir, exe, &at));
        let [mut slow, mut save, mut c, mut last, mut bad] = [(); 5].map(|_| srv.open());
        for c in [&mut slow, &mut save, &mut c, &mut last, &mut bad] {
            c.send(request("PUT /a/1", ""));
            assert_eq!(c.answer("PUT").body, "[0]");
        }
        // Serwer jest przez kilka milisekund zajęty, więc żądania z pozostałych połączeń przyjdą w tym czasie razem.
        slow.send(request("GET /a/slow", "").repeat(10));
        std::thread::sleep(std::time::Duration::from_millis(2));
        save.send(request("PUT /a/1", "x"));
        c.send("PUT /a/2 HTTP/1.1\r\nHost: 127.0.0.1\r\nExpect: 100-continue\r\nContent-Length: 3\r\n\r\n");
        last.send("PUT /a/3 HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\nContent-Length: 2\r\n\r\nxx");
        bad.send(request("POST /a/undo/1", ""));
        assert_eq!((save.answer("PUT").body.as_str(), bad.answer("POST").code), ("[1]", 500));
        assert_eq!((last.answer("PUT").body.as_str(), last.closed()), ("[1,2]", true));
        for want in ["HTTP/1.1 100 Continue\r\n", "\r\n"] {
            let mut line = String::new();
            c.0.read_line(&mut line).unwrap();
            assert_eq!(line, want);
        }
        c.send("abc");
        assert_eq!(c.answer("PUT").body, "[1,3,2]");
        drop(srv);
        std::fs::remove_dir_all(at).unwrap();
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Gdy zabraknie miejsca, zatwierdzenie wspólnego zapisu się nie uda. Klient może wtedy dostać odpowiedź o zapisie tylko
// dla tego, co naprawdę jest w bazie, a serwer działa dalej.
#[test]
fn brak_miejsca() {
    let dir = built("miejsce");
    for &exe in EXES {
        let at = files("miejsce-praca", &[]);
        let mut c = app(&dir, exe, &at);
        unsafe {
            c.pre_exec(|| {
                const FSIZE: i32 = 1;
                const XFSZ: i32 = 25;
                const IGNORE: usize = 1;
                signal(XFSZ, IGNORE);
                assert!(setrlimit(FSIZE, &[300_000, 300_000]) == 0);
                Ok(())
            });
        }
        let srv = Server::start(c);
        let mut c = srv.open();
        let text = "x".repeat(3000);
        let mut kept = vec![];
        for part in 0..10 {
            let keys: Vec<String> = (0..20).map(|i| format!("{:03}", part * 20 + i)).collect();
            c.send(keys.iter().map(|k| request(&format!("PUT /texts/{}", k), &text)).collect::<String>());
            for k in keys {
                match c.answer("PUT").code {
                    204 => kept.push(k),
                    code => assert_eq!(code, 500, "{}", k),
                }
            }
        }
        assert!(kept.len() > 20 && kept.len() < 200, "{}", kept.len());
        assert_eq!(c.0.get_ref().peer_addr().unwrap().port(), srv.port);
        assert_eq!(srv.ask("GET /pusta", "").body, "[]");
        drop(srv);
        assert_eq!(sql(&at.join("dane.db"), "SELECT key FROM sowa_kv ORDER BY key").lines().collect::<Vec<_>>(), kept);
        std::fs::remove_dir_all(at).unwrap();
    }
    std::fs::remove_dir_all(dir).unwrap();
}

unsafe extern "C" {
    fn setrlimit(what: i32, l: *const [u64; 2]) -> i32;
}

// Pod ciągłym obciążeniem dziennik nie rośnie bez końca, a tę samą bazę czyta i zmienia inny program.
#[test]
fn dziennik_i_inny_program() {
    let dir = built("dziennik");
    for &exe in EXES {
        let at = work(&dir, "dziennik-praca");
        let db = at.join("dane.db");
        let srv = Server::start(app(&dir, exe, &at));
        for before in [true, false] {
            // Listę, którą serwer ma już w pamięci, zmienia inny program.
            for (change, want) in [
                ("INSERT INTO sowa_kv VALUES ('a', '1', '5')", "[5]"),
                ("INSERT INTO sowa_kv VALUES ('a', '2', '6')", "[5,6]"),
                ("UPDATE sowa_kv SET value = '7' WHERE collection = 'a' AND key = '1'", "[7,6]"),
                ("DELETE FROM sowa_kv WHERE collection = 'a'", "[]"),
            ] {
                sql(&db, change);
                for _ in 0..3 {
                    assert_eq!(srv.ask("GET /a", "").body, want, "{}", change);
                }
            }
            if !before {
                break;
            }
            // Cztery połączenia piszą bez chwili przerwy, więc samo przepisywanie w tle nigdy by ich nie dogoniło. Kluczy
            // jest tylko tysiąc: baza zostaje mała, a do dziennika idzie razem ponad 160 MB.
            std::thread::scope(|s| {
                for t in 0..4 {
                    let mut c = srv.open();
                    let mut to = c.0.get_ref().try_clone().unwrap();
                    let keys = move || (t..20_000).step_by(4);
                    let put = |i| request(&format!("PUT /texts/{}", i % 1000), &format!("{:06000}", i));
                    s.spawn(move || to.write_all(keys().map(put).collect::<String>().as_bytes()).unwrap());
                    s.spawn(move || keys().for_each(|i| assert_eq!(c.answer("PUT").code, 204, "{}", i)));
                }
            });
            // Serwer nie zmniejsza pliku dziennika, więc tyle miał najwięcej.
            let most = std::fs::metadata(at.join("dane.db-wal")).unwrap().len();
            assert!((4 << 20..80 << 20).contains(&most), "{}", most);
        }
        // Ostatnia wartość pod każdym kluczem to 19000 + klucz.
        let last = "PRAGMA integrity_check; SELECT count(*), sum(trim(value, '\"') - key) FROM sowa_kv";
        assert_eq!(sql(&db, last), "ok\n1000|19000000\n");
        drop(srv);
        std::fs::remove_dir_all(at).unwrap();
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Program ginie nagle, w środku pracy. W bazie jest wszystko, na co przyszła odpowiedź, i nic w połowie.
#[test]
fn nagly_koniec() {
    let dir = built("koniec");
    for &exe in EXES {
        for round in 0..10 {
            let at = work(&dir, "koniec-praca");
            let srv = Server::start(app(&dir, exe, &at));
            let answers: Vec<usize> = std::thread::scope(|s| {
                let ask = |t| {
                    let mut c = srv.open();
                    let mut to = c.0.get_ref().try_clone().unwrap();
                    s.spawn(move || to.write_all(request(&format!("POST /c{}/next", t), "").repeat(100_000).as_bytes()));
                    assert_eq!(c.answer("POST").body, "1");
                    s.spawn(move || {
                        let mut got = vec![];
                        let _ = c.0.read_to_end(&mut got);
                        1 + String::from_utf8_lossy(&got).matches("HTTP/1.1 201 Created").count()
                    })
                };
                let all: Vec<_> = (0..4).map(ask).collect();
                std::thread::sleep(std::time::Duration::from_millis(20 + round));
                kill("-KILL", &srv.p);
                all.into_iter().map(|t| t.join().unwrap()).collect()
            });
            drop(srv);
            let db = at.join("dane.db");
            assert_eq!(sql(&db, "PRAGMA integrity_check"), "ok\n");
            for (t, n) in answers.into_iter().enumerate() {
                let one = format!("SELECT count(*) FROM sowa_kv WHERE collection = 'c{t}' UNION ALL SELECT max(value + 0) FROM sowa_kv \
                    WHERE collection = 'c{t}' UNION ALL SELECT value + 0 FROM sowa_kv WHERE collection = 'counters' AND key = 'c{t}'");
                let kept: Vec<usize> = sql(&db, &one).lines().map(|l| l.parse().unwrap()).collect();
                assert!(kept[0] >= n && kept == [kept[0]; 3], "odpowiedzi: {}, w bazie: {:?}", n, kept);
            }
            std::fs::remove_dir_all(at).unwrap();
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}
