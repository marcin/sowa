// Tcp: połączenie z jednym serwerem z sowa.toml, od razu (vm.rs) i w gotowym programie, oraz atrapa w `sowa test`.
// TLS i cały protokół bazy sprawdza postgres.rs.
mod wspolne;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;
use wspolne::*;

const SRC: &str = r#"fn main(terminal: Terminal, net: Tcp)

fn talk(net: Tcp) -> String
  example talk(net) == "true false AB|CD|"

fn flood(net: Tcp) -> String

fn fake_net(sent: Bytes) -> Bytes
"#;

const IMPL: &str = r#"fn main(terminal: Terminal, net: Tcp)
  match terminal.args()
    ["talk"] => terminal.write(talk(net) + "\n")
    ["again"] => terminal.write(talk(net) + "\n" + after_close(net) + "\n")
    _ => terminal.write(flood(net) + "\n")

fn talk(net: Tcp) -> String
  first = net.open() as Bool or return "nie ma połączenia"
  net.push(to_bytes("ab|"))
  var text = net.ask(to_bytes("cd|")) as Bytes or return "zerwane"
  while len(text) < 6
    text = text + (net.more() as Bytes or return "zerwane")
  net.done()
  // Po `done` połączenie jest gotowe i następne `open` go używa.
  second = net.open() as Bool or return "nie ma połączenia"
  return to_string(first) + " " + to_string(second) + " " + (to_text(text) as String or "?")

fn after_close(net: Tcp) -> String
  net.remember("klucz", to_bytes("x"))
  kept = len(net.recall("klucz"))
  net.close()
  return to_string(kept) + " " + to_string(len(net.recall("klucz"))) + " " + to_string(net.open() as Bool or false)

// Serwer odsyła wszystko od razu, więc wysyłanie bez czytania zapełniłoby bufory po obu stronach.
fn flood(net: Tcp) -> String
  opened = net.open() as Bool or return "nie ma połączenia"
  part = to_bytes(pad_left("", 1000000, "a"))
  var i = 0
  while i < 20
    net.push(part)
    i = i + 1
  var got = len(net.ask(to_bytes("|")) as Bytes or return "zerwane")
  while got < 20000001
    got = got + len(net.more() as Bytes or return "zerwane")
  return to_string(opened) + " " + to_string(got)

fn fake_net(sent: Bytes) -> Bytes
  return to_bytes(upper(to_text(sent) as String or "?"))
"#;

fn project_for(name: &str, url: &str) -> PathBuf {
    let toml = format!(
        "[project]\nname = \"tcp\"\n\n[resources]\nnet = {{ type = \"Tcp\", url = \"{url}\" }}\n\n[resources.test]\nnet = {{ type = \"Tcp\", fake = \"fake_net\" }}\n"
    );
    files(
        name,
        &[
            ("sowa.toml", &toml),
            ("CODEOWNERS", "impl/main.impl.sowa @sowa-test\n"),
            (".gitattributes", "impl/main.impl.sowa -linguist-generated\n"),
            ("src/main.sowa", SRC),
            ("impl/main.impl.sowa", IMPL),
        ],
    )
}

// Serwer, który odsyła to, co dostał, wielkimi literami.
fn server() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for c in l.incoming() {
            let mut c = c.unwrap();
            std::thread::spawn(move || {
                let mut buf = vec![0; 65536];
                while let Ok(n @ 1..) = c.read(&mut buf) {
                    if c.write_all(&buf[..n].to_ascii_uppercase()).is_err() {
                        break;
                    }
                }
            });
        }
    });
    port
}

fn everywhere(dir: &PathBuf, arg: &str) -> Out {
    let vm = sowa_args(dir, &["run"], &[arg], b"");
    for exe in EXES {
        let mut c = Command::new(dir.join(".sowa").join(exe));
        c.arg(arg).current_dir(dir);
        same(&format!("{exe}: {arg}"), &vm, &run(c, b""));
    }
    vm
}

#[test]
fn rozmowa_z_serwerem() {
    let dir = project_for("tcp", &format!("echo://127.0.0.1:{}", server()));
    build(&dir);
    assert_eq!(everywhere(&dir, "talk").text(), "true false AB|CD|\n");
    // Zamknięte połączenie zapomina zapamiętane bajty, a następne `open` łączy od nowa.
    assert_eq!(everywhere(&dir, "again").text(), "true false AB|CD|\n1 0 true\n");
    let o = everywhere(&dir, "flood");
    assert_eq!((o.text().as_str(), o.stderr.as_str()), ("true 20000001\n", ""));
}

#[test]
fn brak_serwera() {
    // Port był wolny i nikt na nim nie słucha.
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let dir = project_for("tcp_brak", &format!("echo://127.0.0.1:{port}"));
    build(&dir);
    let o = everywhere(&dir, "talk");
    assert_eq!(o.text(), "nie ma połączenia\n");
    assert!(o.stderr.contains(&format!("127.0.0.1:{port}")), "{}", o.stderr);
}

#[test]
fn serwer_zrywa_polaczenie() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || l.incoming().for_each(drop));
    let dir = project_for("tcp_zerwane", &format!("echo://127.0.0.1:{port}"));
    build(&dir);
    // Opis na wyjściu błędów zależy od chwili, w której serwer zamknie gniazdo.
    assert_eq!(sowa_args(&dir, &["run"], &["talk"], b"").text(), "zerwane\n");
    for exe in EXES {
        let mut c = Command::new(dir.join(".sowa").join(exe));
        c.arg("talk");
        assert_eq!(run(c, b"").text(), "zerwane\n", "{exe}");
    }
}

#[test]
fn atrapa() {
    let dir = project_for("tcp_atrapa", "echo://127.0.0.1:9");
    for args in [&["test"][..], &["test", "--release"]] {
        let o = sowa(&dir, args, b"");
        assert_eq!(o.code, Some(0), "{:?} {}{}", args, o.text(), o.stderr);
    }
}

#[test]
fn zly_adres() {
    for url in ["127.0.0.1:5432", "echo://127.0.0.1", "echo://127.0.0.1:0", "echo://jan:haslo@127.0.0.1:5432"] {
        let o = sowa(&project_for("tcp_adres", url), &["check"], b"");
        assert_eq!(o.code, Some(1), "{url}: {}{}", o.text(), o.stderr);
        assert!(!o.stderr.contains("haslo"), "hasło w komunikacie: {}", o.stderr);
    }
}
