// Biblioteka postgres (ta z examples/tasks) na prawdziwym serwerze: test sam stawia tymczasowy PostgreSQL z hasłem SCRAM
// i TLS. Programy szuka w SOWA_PG_BIN, w PATH i tam, gdzie instalują je pakiety. Bez nich test jest pominięty.
#![cfg(unix)]
mod wspolne;
use std::path::{Path, PathBuf};
use std::process::Command;
use wspolne::*;

const SRC: &str = "fn main(terminal: Terminal, db: Tcp)\n";
const IMPL: &str = r#"fn main(terminal: Terminal, db: Tcp)
  match all(terminal, db)
    Done => terminal.write("koniec\n")
    postgres.QueryFailed e => terminal.write(e.code + "\n")
    TcpError => terminal.write("TcpError\n")

type Done = Finished

fn all(terminal: Terminal, db: Tcp) -> Done | postgres.QueryFailed | TcpError
  made = try postgres.query("create temp table t (id int primary key, name text, price float8, raw bytea)", [], db)
  terminal.write(to_string(made.count) + "\n")
  odd = "tab\t nowa\n ukośnik\\ cudzysłów\" ż" + char(13)
  names = ["id", "name", "price", "raw"]
  rows = [[1, odd, 1.5, to_bytes("ab")], [2, NoValue, NoValue, NoValue], [3, "\\N", 2, bytes([0, 255])]]
  terminal.write(to_string(try postgres.insert_all("t", names, rows, db)) + "\n")
  terminal.write(postgres.json(try postgres.query("select * from t order by id", [], db)) + "\n")
  // Powtórzony klucz w ostatnim wierszu cofa wszystkie, a połączenie działa dalej.
  var many = []
  var i = 0
  while i < 50000
    many = many + [[10 + i, "wiersz", 0, NoValue]]
    i = i + 1
  terminal.write(code(postgres.insert_all("t", names, many + [[1, "x", 0, NoValue]], db)) + "\n")
  terminal.write(code(postgres.insert_all("t", names, [["zły", "x", 0, NoValue]], db)) + "\n")
  terminal.write(code(postgres.insert_all("nie ma", ["id"], many.map(r => [at(r, 0)]), db)) + "\n")
  terminal.write(to_string(try postgres.insert_all("t", names, many, db)) + "\n")
  // Więcej niż mieści jedna porcja, w jednej transakcji.
  renames = many.map(r => postgres.Query(sql: "update t set name = $2 where id = $1 returning id", values: [at(r, 0), "nowa " + to_string(at(r, 0))]))
  ids = (try postgres.transaction(renames, db)).map(r => at(postgres.ints(r, "id") as List<Int> or [0], 0))
  terminal.write(to_string(sum(ids)) + "\n")
  // Serwer zrywa to połączenie. Następne zapytanie łączy od nowa, więc tabeli tymczasowej już nie ma.
  gone = postgres.query("select pg_terminate_backend(pg_backend_pid())", [], db)
  match gone
    postgres.Rows => terminal.write("dalej działa\n")
    _ => terminal.write("zerwane\n")
  terminal.write(to_string(at(postgres.ints(try postgres.query("select $1::int as n", [7], db), "n") as List<Int> or [0], 0)) + "\n")
  terminal.write(to_string((try postgres.query("select 1 from pg_stat_ssl where pid = pg_backend_pid() and ssl", [], db)).count) + "\n")
  again = try postgres.query("select id from t", [], db)
  return Finished

fn code(answer: Int | postgres.QueryFailed | TcpError) -> String
  match answer
    Int n => return to_string(n)
    postgres.QueryFailed e => return e.code
    TcpError => return "TcpError"
"#;

fn tool(name: &str) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("SOWA_PG_BIN").into_iter().map(PathBuf::from).collect();
    dirs.extend(std::env::split_paths(&std::env::var_os("PATH")?));
    for v in (13..=19).rev() {
        dirs.push(format!("/opt/homebrew/opt/postgresql@{v}/bin").into());
        dirs.push(format!("/usr/lib/postgresql/{v}/bin").into());
    }
    dirs.into_iter().map(|d| d.join(name)).find(|p| p.is_file())
}

fn must(c: &mut Command) {
    let o = c.output().unwrap();
    assert!(o.status.success(), "{c:?}: {}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
}

struct Server {
    ctl: PathBuf,
    dir: PathBuf,
}
impl Drop for Server {
    fn drop(&mut self) {
        let _ = Command::new(&self.ctl).args(["-m", "immediate", "-w", "stop", "-D"]).arg(self.dir.join("data")).output();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

// Certyfikat dla localhost podpisany przez własny CA.
fn certificates(dir: &Path) {
    std::fs::write(dir.join("v3"), "subjectAltName=DNS:localhost\nextendedKeyUsage=serverAuth\n").unwrap();
    for args in [
        "req -x509 -newkey rsa:2048 -nodes -keyout ca.key -out ca.pem -days 30 -subj /CN=ca",
        "req -newkey rsa:2048 -nodes -keyout server.key -out server.csr -subj /CN=localhost",
        "x509 -req -in server.csr -CA ca.pem -CAkey ca.key -CAcreateserial -out server.crt -days 30 -extfile v3",
    ] {
        must(Command::new("openssl").args(args.split(' ')).current_dir(dir));
    }
}

fn server() -> Option<(Server, u16)> {
    let (Some(init), Some(ctl)) = (tool("initdb"), tool("pg_ctl")) else {
        eprintln!("pominięte: nie ma initdb i pg_ctl");
        return None;
    };
    let dir = std::env::temp_dir().join(format!("sowa-postgres-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let it = Server { ctl: ctl.clone(), dir: dir.clone() };
    certificates(&dir);
    std::fs::write(dir.join("haslo"), "tajne:haslo").unwrap();
    let data = dir.join("data");
    must(Command::new(init).args(["-U", "sowa", "-A", "scram-sha-256", "-E", "UTF8", "--locale=C", "--pwfile"]).arg(dir.join("haslo")).arg("-D").arg(&data));
    for f in ["server.key", "server.crt"] {
        std::fs::copy(dir.join(f), data.join(f)).unwrap();
    }
    must(Command::new("chmod").arg("600").arg(data.join("server.key")));
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let options = format!("-p {port} -c listen_addresses=localhost -c unix_socket_directories= -c ssl=on -c fsync=off");
    // Wyjście do pliku: serwer działa dalej i trzymałby potok otwarty.
    must(Command::new(ctl).args(["-w", "-o", &options, "-l"]).arg(dir.join("log")).arg("-D").arg(&data).arg("start").stdout(std::process::Stdio::null()));
    Some((it, port))
}

fn project_for(name: &str, port: u16, more: &str) -> PathBuf {
    let tasks = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/tasks");
    let out = sowa(&tasks, &["check"], b"");
    assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
    let toml = std::fs::read_to_string(tasks.join("sowa.toml")).unwrap();
    // Te same wpisy co w tasks. Źródła pobrał już check, więc niżej wystarczy je skopiować.
    let libs: String = toml.lines().filter(|l| l.contains(" = { git = ")).map(|l| format!("{l}\n")).collect();
    let toml = format!(
        "[project]\nname = \"baza\"\n\n[libraries]\n{libs}\n[resources]\ndb = {{ type = \"Tcp\", url = \"postgres://sowa@localhost:{port}/postgres\", login_env = \"SOWA_TEST_PG\"{more} }}\n"
    );
    let dir = files(name, &[("sowa.toml", &toml), ("src/main.sowa", SRC), ("impl/main.impl.sowa", IMPL)]);
    std::fs::create_dir_all(dir.join(".sowa")).unwrap();
    must(Command::new("cp").arg("-R").arg(tasks.join(".sowa/libs")).arg(dir.join(".sowa")));
    dir
}

fn with_login(mut c: Command, dir: &Path, login: &str) -> Out {
    c.env("SOWA_TEST_PG", login).current_dir(dir);
    run(c, b"")
}

#[test]
fn prawdziwy_serwer() {
    let Some((server, port)) = server() else { return };
    let ca = format!(", ca = {:?}", server.dir.join("ca.pem"));
    let wanted = |tls: u8| {
        format!(
            "0\n3\n{}\n23505\n22P02\n42P01\n50000\n1250475000\nzerwane\n7\n{tls}\n42P01\n",
            r#"[{"id":1,"name":"tab\t nowa\n ukośnik\\ cudzysłów\" ż\r","price":1.5,"raw":"\\x6162"},{"id":2,"name":null,"price":null,"raw":null},{"id":3,"name":"\\N","price":2,"raw":"\\x00ff"}]"#
        )
    };
    for (name, more, tls) in [("pg_tls", ca.as_str(), 1), ("pg_jawnie", "", 0)] {
        let dir = project_for(name, port, more);
        let mut all: Vec<(String, Command)> = build(&dir).into_iter().map(|p| (p.display().to_string(), Command::new(p))).collect();
        let mut vm = Command::new(env!("CARGO_BIN_EXE_sowa"));
        vm.arg("run").arg(&dir);
        all.push(("sowa run".into(), vm));
        for (what, c) in all {
            let o = with_login(c, &dir, "sowa:tajne:haslo");
            assert_eq!(o.text(), wanted(tls), "{name}, {what}: {}", o.stderr);
        }
        let o = with_login(Command::new(dir.join(".sowa/app_rs")), &dir, "sowa:inne");
        assert_eq!(o.text(), "28P01\n", "złe hasło: {}", o.stderr);
    }
    // Certyfikat podpisany przez kogoś innego.
    std::fs::create_dir(server.dir.join("inny")).unwrap();
    certificates(&server.dir.join("inny"));
    let dir = project_for("pg_obcy", port, &format!(", ca = {:?}", server.dir.join("inny/ca.pem")));
    build(&dir);
    let o = with_login(Command::new(dir.join(".sowa/app_rs")), &dir, "sowa:tajne:haslo");
    assert_eq!(o.text(), "TcpError\n", "{}", o.stderr);
}
