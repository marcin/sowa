// Secret: tekst, którego nie pokazuje opis błędu. Poza tym działa jak String.
mod wspolne;
use std::process::Command;
use wspolne::serwer::*;
use wspolne::*;

const TOML: &str = "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n";

const SRC: &str = "type Long = Secret(len(value) > 10)
type Key = Secret | NoField
type Config
  name: String
  token: Key
type Login = Password(login: String, password: Secret) | Anonymous
type Group
  logins: List<Login>
  inner: List<Group>

fn main(terminal: Terminal)
fn long(token: Long) -> Int
fn all_long(tokens: List<Long>) -> Int
fn by_key(tokens: Map<Long, Int>) -> Int
fn longer(token: Secret) -> Long
fn open(login: Login) -> Int
";

const IMPL: &str = r#"fn main(terminal: Terminal)
  config = Config(name: "test", token: "TAJNE-TAJNE")
  for t in terminal.args()
    match t
      "usual" => terminal.write(usual(config))
      "param" => terminal.write(to_string(long("TAJNE")))
      "list" => terminal.write(to_string(all_long(["TAJNE-TAJNE", "TAJNE"])))
      "map" => terminal.write(to_string(by_key(put(empty_map(), "TAJNE", 1))))
      "result" => terminal.write(longer("TAJNE"))
      "as" => terminal.write("TAJNE" as Long)
      "as_field" => terminal.write(config.token as Long(len(value) > 100))
      "match" => terminal.write(to_string(open(Password(login: "ola", password: "TAJNE"))))
      "sent" => terminal.write(send(config))
      "deep" => terminal.write(deep(Group(logins: [], inner: [Group(logins: [Password(login: "ola", password: "TAJNE-TAJNE")], inner: [])])))
      "after" => terminal.write(login("ola", "TAJNE"))
      _ => terminal.write(nothing(Config(name: "pusty", token: NoField), []))

// Zwykły tekst: dokleja się, porównuje i idzie do parametru String.
fn usual(config: Config) -> String
  token = config.token as Secret or "brak"
  words = split(token, "-").map(w => w + "!")
  same = token == "TAJNE-TAJNE"
  return join(words, " ") + " " + to_string(len(token)) + " " + to_string(same) + " " + shout(token) + "\n"

fn shout(text: String) -> String
  return upper(text)

fn long(token: Long) -> Int
  return len(token)

fn all_long(tokens: List<Long>) -> Int
  return len(tokens)

fn by_key(tokens: Map<Long, Int>) -> Int
  return len(tokens)

fn longer(token: Secret) -> Long
  return token

fn open(login: Login) -> Int
  match login
    Anonymous => return 0
    Password p => return at([1], len(p.password))

// Dalej idzie już String, a ostatni odczyt innego pola nie zabiera rekordu razem z tokenem.
fn send(config: Config) -> String
  return header("Bearer " + (config.token as Secret or ""), config.name)

fn header(text: String, name: String) -> String
  return to_string(at([1], 5)) + text + name

// Hasło głęboko w typie, który zawiera sam siebie.
fn deep(group: Group) -> String
  match at(at(group.inner, 0).logins, 0)
    Anonymous => return ""
    Password p => return header("Basic " + p.password, p.login)

// Krótszy niż 8 znaków liczy się tylko jako cała wartość.
fn login(name: String, password: Secret) -> String
  return check(password, [name, password, "jawne"])

fn check(text: String, all: List<String>) -> String
  return at(all, 7) + text

fn nothing(config: Config, all: List<String>) -> String
  return at(all, 0) + config.name
"#;

// Argument programu, treść błędu i parametry, które pokazuje `sowa run`.
const CASES: &[(&str, &str, &str)] = &[
    ("param", "long: parametr token: … nie jest Long", "main(terminal)"),
    ("list", "all_long: parametr tokens[1]: … nie jest Long", "main(terminal)"),
    ("map", "by_key: parametr tokens, klucz: … nie jest Long", "main(terminal)"),
    ("result", "longer: wynik: … nie jest Long", "longer(token = …)"),
    ("as", "… as Long: wartość nie pasuje do typu", "main(terminal)"),
    ("as_field", "… as Long(len(value) > 100): wartość nie pasuje do typu", "main(terminal)"),
    ("match", "at: indeks 5 poza listą o długości 1", "open(login = Password(login: \"ola\", password: …))"),
    ("sent", "at: indeks 5 poza listą o długości 1", "header(text = \"Bearer …\", name = \"test\")"),
    ("deep", "at: indeks 5 poza listą o długości 1", "header(text = \"Basic …\", name = \"ola\")"),
    ("after", "at: indeks 7 poza listą o długości 3", "check(text = …, all = [\"ola\", …, \"jawne\"])"),
    ("none", "at: indeks 0 poza listą o długości 0", "nothing(config = Config(name: \"pusty\", token: NoField), all = [])"),
];

#[test]
fn opis_bledu_nie_pokazuje_secret() {
    let dir = files("secret", &[("sowa.toml", TOML), ("src/main.sowa", SRC), ("impl/main.impl.sowa", IMPL)]);
    let exes = build(&dir);
    let ways = || {
        let run = ("sowa run", None);
        std::iter::once(run).chain(exes.iter().map(|e| ("program", Some(e))))
    };
    for (way, exe) in ways() {
        let start = |arg: &str| match exe {
            None => sowa_args(&dir, &["run"], &[arg], b""),
            Some(e) => {
                let mut c = Command::new(e);
                c.env("SOWA_LANG", "pl").arg(arg);
                run(c, b"")
            }
        };
        let o = start("usual");
        assert_eq!((o.code, &*o.text()), (Some(0), "TAJNE! TAJNE! 11 true TAJNE-TAJNE\n"), "{way}: {}", o.stderr);
        for (arg, text, args) in CASES {
            let o = start(arg);
            assert_eq!(o.code, Some(1), "{way} {arg}: {}", o.stderr);
            assert!(o.stderr.contains(text) && !o.stderr.contains("TAJN\n"), "{way} {arg}: {}", o.stderr);
            // Linia kodu z opisu może mieć stały tekst z programu, więc jej nie liczymy.
            let shown: Vec<&str> = o.stderr.lines().filter(|l| !IMPL.contains(l.trim())).collect();
            assert!(!shown.join("\n").contains("TAJN"), "{way} {arg}: {}", o.stderr);
            assert!(exe.is_some() || shown.iter().any(|l| l.trim() == *args), "{way} {arg}: brak {args} w {}", o.stderr);
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// To samo w module dla JavaScriptu, także gdy tekst jest w rekordzie.
#[test]
fn modul_js_nie_pokazuje_secret() {
    let src = "type Long = Secret(len(value) > 10)\ntype Login\n  name: String(len(value) > 2)\n  password: Secret | NoField\n\nfn long(token: Long) -> Int\nfn size(text: String) -> Int\nfn first(logins: List<Login>) -> String\n";
    let imp = "fn long(token: Long) -> Int\n  return len(token)\n\nfn size(text: String) -> Int\n  return len(text as Long)\n\nfn first(logins: List<Login>) -> String\n  return at(logins, 0).name\n";
    let dir = files("secret-js", &[("sowa.toml", "[project]\nname = \"app\"\n"), ("src/app.sowa", src), ("impl/app.impl.sowa", imp)]);
    let o = sowa(&dir, &["build", "--target", "js"], b"");
    assert_eq!(o.code, Some(0), "{}{}", o.text(), o.stderr);
    let mut c = Command::new("node");
    c.env("SOWA_LANG", "pl").args(["--input-type=module", "-e"]);
    c.arg(
        "const app = await import('file://' + process.argv[1]);
        const told = f => { try { return f() } catch (e) { return e.message } };
        console.log(told(() => app.long('TAJNE')));
        console.log(told(() => app.size('TAJNE')));
        console.log(told(() => app.first([{ name: 'ola', password: 'TAJNE' }])));
        console.log(told(() => app.first([{ name: 'o', password: 'TAJNE' }])));",
    );
    c.arg(dir.join(".sowa/app.js"));
    let o = run(c, b"");
    assert_eq!(o.code, Some(0), "{}", o.stderr);
    let text = o.text();
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines[0].contains("parametr token: … nie jest"), "{text}");
    assert!(lines[1].contains("… as Long"), "{text}");
    assert_eq!(lines[2], "ola", "{text}");
    assert!(!text.contains("TAJN"), "{text}");
    std::fs::remove_dir_all(dir).unwrap();
}

// Formularz z hasłem: treść żądania i to, co program z niej wziął.
#[test]
fn serwer_nie_pokazuje_secret() {
    let toml = "[project]\nname = \"app\"\n\n[resources]\nweb = { type = \"Server\", listen = \"127.0.0.1:0\" }\n";
    let src = "type Login\n  name: String\n  password: Secret\n\ntype Request\n  method: Method\n  path: String\n  body: Secret\n\n\
               type Response = Ok(body: String) | NotFound(body: String)\n\nfn main(web: Server)\nfn handle(req: Request) -> Response\n";
    let imp = r#"fn main(web: Server)
  web.serve(req => handle(req))

fn handle(req: Request) -> Response
  login = req.body as Login or return Ok(body: to_string(at([1], len(req.body))))
  return Ok(body: inside(login, "Bearer " + login.password))

fn inside(login: Login, text: String) -> String
  return to_string(at([1], len(login.name))) + text
"#;
    let dir = files("secret-serwer", &[("sowa.toml", toml), ("src/web.sowa", src), ("impl/web.impl.sowa", imp)]);
    let mut run = Command::new(env!("CARGO_BIN_EXE_sowa"));
    run.arg("run").arg(&dir);
    let srv = Server::start(run);
    assert_eq!(srv.ask("POST /login", "name=ola&password=TAJNE-TAJNE").code, 500);
    assert_eq!(srv.ask("POST /login", "TAJNE-TAJNE").code, 500);
    std::thread::sleep(std::time::Duration::from_millis(100));
    let (log, err) = srv.stop();
    for s in ["inside(login = Login(name: \"ola\", password: …), text = \"Bearer …\")", "handle(req = Request(method: Post, path: \"/login\", body: …))"] {
        assert!(err.contains(s), "brak {s} w {err}");
    }
    assert!(!err.contains("TAJN") && !log.contains("TAJN"), "{log}{err}");
    std::fs::remove_dir_all(dir).unwrap();
}

// Nazwa jest zajęta, tak jak String.
#[test]
fn wlasny_typ_secret() {
    let src = "type Secret = String\n\nfn main(terminal: Terminal)\n";
    let dir = files("secret-wlasny", &[("sowa.toml", TOML), ("src/main.sowa", src), ("impl/main.impl.sowa", "fn main(terminal: Terminal)\n  terminal.write(\"a\")\n")]);
    let o = sowa(&dir, &["check"], b"");
    assert!(o.code == Some(1) && o.stderr.contains("src/main.sowa:1: "), "{}", o.stderr);
    std::fs::remove_dir_all(dir).unwrap();
}
