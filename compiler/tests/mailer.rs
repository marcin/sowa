// Biblioteka mailer (ta z examples/invoices) na prawdziwym połączeniu: wiadomość z plikiem, odmowa i następna wiadomość.
// Samą treść wiadomości sprawdzają testy biblioteki, a szyfrowanie tcp.rs.
mod wspolne;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use wspolne::*;

const SRC: &str = "fn main(terminal: Terminal, mail: Tcp)\n";
const IMPL: &str = r#"fn main(terminal: Terminal, mail: Tcp)
  letter = mailer.message("ala@example.com", "Temat ą", html"<b>Treść</b>")
  files = [File(name: "a.bin", content: bytes([0, 13, 10, 46, 255])), File(name: "duży.txt", content: to_bytes(pad_left("", 300000, "0123456789")))]
  terminal.write(said(mailer.send(letter, mail)))
  terminal.write(said(mailer.send(letter with to: ["zla@example.com"], mail)))
  terminal.write(said(mailer.send(letter with attachments: files, mail)))

fn said(result: mailer.Delivery | mailer.Refused | TcpError) -> String
  match result
    mailer.Accepted  => return "wysłane\n"
    mailer.Refused r => return to_string(r.code) + " " + r.message + "\n"
    TcpError         => return "TcpError\n"
"#;

// Zapamiętuje każde połączenie tak, jak przyszło. Nie zna tylko zla@example.com.
fn smtp() -> (u16, Arc<Mutex<Vec<String>>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let (port, got) = (l.local_addr().unwrap().port(), Arc::new(Mutex::new(vec![])));
    let all = got.clone();
    std::thread::spawn(move || {
        for c in l.incoming() {
            let (mut c, mut data, mut line) = (c.unwrap(), false, String::new());
            let mut from = BufReader::new(c.try_clone().unwrap());
            all.lock().unwrap().push(String::new());
            c.write_all(b"220 test\r\n").unwrap();
            while from.read_line(&mut line).is_ok_and(|n| n > 0) {
                let l = std::mem::take(&mut line);
                all.lock().unwrap().last_mut().unwrap().push_str(&l);
                let answer: &[u8] = match l.trim_end() {
                    "." if data => {
                        data = false;
                        b"250 ok\r\n"
                    }
                    _ if data => continue,
                    "DATA" => {
                        data = true;
                        b"354 dalej\r\n"
                    }
                    "QUIT" => b"221 koniec\r\n",
                    l if l.contains("zla@example.com") => b"550 nie ma takiej skrzynki\r\n",
                    _ => b"250 ok\r\n",
                };
                if c.write_all(answer).is_err() {
                    break;
                }
            }
        }
    });
    (port, got)
}

fn project_for(port: u16) -> PathBuf {
    let invoices = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/invoices");
    let out = sowa(&invoices, &["check"], b"");
    assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
    let toml = std::fs::read_to_string(invoices.join("sowa.toml")).unwrap();
    let version = toml.split("version = \"").nth(1).unwrap().split('"').next().unwrap();
    let lib = invoices.join(format!(".sowa/libs/mailer-{version}"));
    let toml = format!(
        "[project]\nname = \"poczta\"\n\n[libraries]\nmailer = {{ path = {lib:?} }}\n\n[resources]\nmail = {{ type = \"Tcp\", url = \"smtp://localhost:{port}?from=firma@example.com\", only = [\"mailer\"] }}\n"
    );
    files("mailer", &[("sowa.toml", &toml), ("src/main.sowa", SRC), ("impl/main.impl.sowa", IMPL)])
}

#[test]
fn prawdziwe_polaczenie() {
    let (port, got) = smtp();
    let dir = project_for(port);
    let mut all: Vec<(String, Command)> = build(&dir).into_iter().map(|p| (p.display().to_string(), Command::new(p))).collect();
    let mut vm = Command::new(env!("CARGO_BIN_EXE_sowa"));
    vm.arg("run").arg(&dir);
    all.push(("sowa run".into(), vm));
    for (what, mut c) in all {
        c.current_dir(&dir);
        let o = run(c, b"");
        assert_eq!(o.text(), "wysłane\n550 zla@example.com: nie ma takiej skrzynki\nwysłane\n", "{what}: {}", o.stderr);
        let talk = std::mem::take(&mut *got.lock().unwrap()).concat();
        assert_eq!(talk.matches("\r\nDATA\r\n").count(), 2, "{what}: {talk}");
        assert_eq!(talk.matches("MAIL FROM:<firma@example.com>").count(), 3, "{what}");
        assert_eq!(talk.matches("\r\nSubject: =?UTF-8?B?VGVtYXQgxIU=?=\r\n").count(), 2, "{what}: {talk}");
        // Bajty 0, 13, 10, 46 i 255, a potem duży plik w wierszach po 76 znaków.
        assert!(talk.contains("\r\n\r\nAA0KLv8=\r\n"), "{what}: {talk}");
        assert_eq!(talk.lines().filter(|l| l.len() == 76).count(), 300000 / 57, "{what}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}
