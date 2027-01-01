// password_hash i password_matches: zapis zgodny z innymi językami, złe zapisy i serwer, który w czasie liczenia
// odpowiada na inne żądania. Wyniki we wszystkich trybach sprawdza natywny/password_hash.
mod wspolne;
use std::time::{Duration, Instant};
use wspolne::serwer::*;
use wspolne::*;

// Skrót hasła "password" z dokumentacji biblioteki passlib (Python).
const PASSLIB: &str = "$scrypt$ln=16,r=8,p=1$aM15713r3Xsvxbi31lqr1Q$nFNh2CVHVjNldFVKDHDlm4CbdRSCdEBsjjJxD+iCs5E";

const SRC: &str = "type Request
  method: Method
  path: String
  body: String

type Response = Ok(body: String | Int | Bool) | NotFound(body: String) | Unavailable(body: String)

fn handle(req: Request, db: Db, random: Random) -> Response

fn main(db: Db, random: Random, web: Server)
";

const IMPL: &str = r#"fn main(db: Db, random: Random, web: Server)
  web.serve(req => handle(req, db, random))

fn handle(req: Request, db: Db, random: Random) -> Response
  match req.method, segments(req.path)
    Get,  ["fast"]  => return Ok(body: "szybko")
    Post, ["check"] => return Ok(body: password_matches(req.body, "PASSLIB"))
    Post, ["long"]  =>
      var good = 0
      for i in [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20]
        if password_matches(req.body + to_string(i), "PASSLIB")
          good = good + 1
      return Ok(body: good)
    // Licznik, który czyta przed liczeniem skrótu, a zapisuje po nim.
    Post, ["bump"]  =>
      old = db.get<Int>("docs", key: "k") as Int or 0
      hash = password_hash(req.body, random.token())
      db.save("docs", key: "k", value: old + 1)
      if not password_matches(req.body, hash)
        return Ok(body: 0)
      return Ok(body: old + 1)
    // Transakcja trzyma całą bazę, więc skrót liczy się na miejscu.
    Post, ["inside"] =>
      done = db.transaction(tx =>
        old = tx.get<String>("users", key: "ala") as String or ""
        tx.save("users", key: "ala", value: password_hash(req.body, random.token()))
        return old == "" || password_matches(req.body, old)
      ) as Bool or return Unavailable(body: "baza")
      return Ok(body: done)
    _ => return NotFound(body: req.path)
"#;

fn project_for(name: &str, more: &str) -> std::path::PathBuf {
    let toml = format!(
        "[project]\nname = \"hasla\"\n\n[resources]\ndb = {{ type = \"Db\", url = \"memory\" }}\nrandom = {{ type = \"Random\" }}\n\
         web = {{ type = \"Server\", listen = \"127.0.0.1:0\" }}\n{more}"
    );
    files(name, &[("sowa.toml", &toml), ("src/web.sowa", SRC), ("impl/web.impl.sowa", &IMPL.replace("PASSLIB", PASSLIB))])
}

fn ask(srv: &Server, line: &str, body: &str) -> Client {
    let mut c = srv.open();
    c.send(request(line, body));
    c
}

#[test]
fn inne_zadania_nie_czekaja_na_hasla() {
    let dir = project_for("hasla-naraz", "");
    for (name, srv) in both(&dir) {
        let t = Instant::now();
        let slow: Vec<Client> = (0..12).map(|i| ask(&srv, "POST /check", if i % 2 == 0 { "password" } else { "Password" })).collect();
        for _ in 0..20 {
            assert_eq!(srv.ask("GET /fast", "").body, "szybko", "{name}");
        }
        let fast = t.elapsed();
        for (i, mut c) in slow.into_iter().enumerate() {
            assert_eq!(c.answer("POST").body, (i % 2 == 0).to_string(), "{name}");
        }
        let all = t.elapsed();
        assert!(fast * 2 < all, "{name}: {fast:?} z {all:?}");
        // Ten sam klucz: żadne zwiększenie nie ginie.
        let bumps: Vec<Client> = (0..5).map(|_| ask(&srv, "POST /bump", "tajne")).collect();
        let mut got: Vec<String> = bumps.into_iter().map(|mut c| c.answer("POST").body).collect();
        got.sort();
        assert_eq!(got, ["1", "2", "3", "4", "5"], "{name}");
        let inside: Vec<Client> = (0..3).map(|_| ask(&srv, "POST /inside", "tajne")).collect();
        inside.into_iter().for_each(|mut c| assert_eq!(c.answer("POST").body, "true", "{name}"));
        let (_, err) = srv.stop();
        assert!(err.lines().all(|l| l.starts_with("uwaga: ")), "{name}: {err}");
    }
}

#[test]
fn limit_czasu_przerywa_liczenie() {
    let dir = project_for("hasla-limit", "\n[program]\nmax_request_seconds = 1\n");
    for (name, srv) in both(&dir) {
        let t = Instant::now();
        let a = ask(&srv, "POST /long", "x").answer("POST");
        assert_eq!((a.code, a.body.as_str()), (503, "Żądanie trwało za długo."), "{name}");
        assert!(t.elapsed() < Duration::from_secs(4), "{name}: {:?}", t.elapsed());
        assert_eq!(srv.ask("GET /fast", "").body, "szybko", "{name}");
    }
}

// Zły zapis to zawsze `false`, nigdy błąd. Trwa to tyle co dobre hasło, więc po czasie nie widać, czy konto istnieje.
#[test]
fn zly_zapis_nie_pasuje() {
    let (head, tail) = PASSLIB.split_at(PASSLIB.len() - 1);
    let bad = [
        "".to_string(),
        "password".into(),
        head.into(),
        format!("{PASSLIB}A"),
        format!("{head}{}", if tail == "E" { "I" } else { "E" }),
        PASSLIB.replace("ln=16", "ln=15"),
        PASSLIB.replace("ln=16", "ln=0"),
        PASSLIB.replace("ln=16", "ln=-1"),
        // Więcej pamięci albo pracy, niż wolno.
        PASSLIB.replace("ln=16", "ln=21"),
        PASSLIB.replace("ln=16", "ln=99999999999"),
        PASSLIB.replace("p=1", "p=17"),
        PASSLIB.replace("r=8", "r=18446744073709551615"),
        PASSLIB.replace("r=8", "r=0"),
        PASSLIB.replace("aM15", "a!15"),
        PASSLIB.replace("$scrypt$", "$argon2$"),
        PASSLIB.replace("$nFNh", "nFNh"),
    ];
    let list = bad.iter().map(|b| format!("\"{b}\"")).collect::<Vec<_>>().join(", ");
    let code = format!(
        "fn main(terminal: Terminal)\n  for hash in [{list}]\n    terminal.write(to_string(password_matches(\"password\", hash)) + \"\\n\")\n  \
         terminal.write(to_string(password_matches(\"password\", \"{PASSLIB}\")) + \"\\n\")\n"
    );
    let toml = "[project]\nname = \"zapisy\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n";
    let dir = files("hasla-zapisy", &[("sowa.toml", toml), ("src/main.sowa", "fn main(terminal: Terminal)\n"), ("impl/main.impl.sowa", &code)]);
    let want = "false\n".repeat(bad.len()) + "true\n";
    assert_eq!(sowa(&dir, &["run"], b"").text(), want);
    for exe in build(&dir) {
        assert_eq!(run(std::process::Command::new(&exe), b"").text(), want);
    }
}
