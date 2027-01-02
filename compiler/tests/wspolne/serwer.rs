// Uruchomiony serwer i klient HTTP, który widzi każdy bajt odpowiedzi.
use super::{RUNS, build};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

// Działający serwer. Koniec testu, także nieudanego, zatrzymuje program.
pub struct Server {
    pub p: Child,
    pub port: u16,
    pub log: Arc<Mutex<String>>,
    pub err: Arc<Mutex<String>>,
    readers: Vec<std::thread::JoinHandle<()>>,
}
impl Drop for Server {
    fn drop(&mut self) {
        // SIGTERM, a nie SIGKILL: `--watch` kończy wtedy też program.
        if let Ok(None) = self.p.try_wait() {
            kill("-TERM", &self.p);
            let _ = self.p.wait();
        }
    }
}
impl Server {
    pub fn start(c: Command) -> Server {
        Server::reading(c, Stdio::null())
    }
    // Serwer, który może czytać standardowe wejście.
    pub fn reading(mut c: Command, input: impl Into<Stdio>) -> Server {
        // `cargo test &` w skrypcie pomija SIGINT, a uruchomiony program przejmuje to ustawienie.
        unsafe {
            std::os::unix::process::CommandExt::pre_exec(&mut c, || {
                for sig in [1, 2, 15] {
                    signal(sig, 0);
                }
                Ok(())
            });
        }
        let mut p = c.stdin(input).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let (mut out, err) = (BufReader::new(p.stdout.take().unwrap()), p.stderr.take().unwrap());
        let mut line = String::new();
        out.read_line(&mut line).unwrap();
        // Język komunikatu zależy od SOWA_LANG, które test może ustawić sam.
        let starts = ["Sowa: server at http://127.0.0.1:", "Sowa: serwer na http://127.0.0.1:"];
        let port = starts.iter().find_map(|s| line.trim_end().strip_prefix(s)?.parse().ok());
        let mut readers = vec![];
        let mut keep = |mut from: Box<dyn BufRead + Send>| {
            let all = Arc::new(Mutex::new(String::new()));
            let to = all.clone();
            readers.push(std::thread::spawn(move || {
                let mut line = String::new();
                while from.read_line(&mut line).is_ok_and(|n| n > 0) {
                    to.lock().unwrap().push_str(&std::mem::take(&mut line));
                }
            }));
            all
        };
        let (log, err) = (keep(Box::new(out)), keep(Box::new(BufReader::new(err))));
        let Some(port) = port else {
            let _ = p.wait();
            std::thread::sleep(Duration::from_millis(100));
            panic!("serwer nie działa: {:?} {}", line, err.lock().unwrap());
        };
        Server { p, port, log, err, readers }
    }
    // Zatrzymuje program i oddaje cały jego log i stderr. Każdy strumień czyta osobny wątek, więc przed końcem programu
    // wiersz z jednego może już być, a wcześniejszego z drugiego jeszcze nie.
    pub fn stop(mut self) -> (String, String) {
        if self.p.try_wait().unwrap().is_none() {
            kill("-TERM", &self.p);
            self.p.wait().unwrap();
        }
        for r in self.readers.drain(..) {
            r.join().unwrap();
        }
        let text = |t: &Mutex<String>| t.lock().unwrap().clone();
        (text(&self.log), text(&self.err))
    }
    pub fn open(&self) -> Client {
        let mut c = None;
        // Gdy inne programy zużyły wszystkie porty (with_ports), czeka na wolny.
        wait_for("wolny port", || {
            c = Some(TcpStream::connect(("127.0.0.1", self.port)));
            !matches!(&c, Some(Err(e)) if e.kind() == std::io::ErrorKind::AddrNotAvailable)
        });
        let c = c.unwrap().unwrap();
        c.set_nodelay(true).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        Client(BufReader::new(c))
    }
    // Jedno żądanie na osobnym połączeniu.
    pub fn ask(&self, line: &str, body: &str) -> Answer {
        let mut c = self.open();
        c.send(&request(line, body));
        c.answer(line)
    }
}

unsafe extern "C" {
    pub fn signal(sig: i32, on: usize) -> usize;
}

pub fn kill(sig: &str, p: &Child) {
    assert!(Command::new("kill").args([sig, &p.id().to_string()]).status().unwrap().success());
}

// Ten sam projekt przez `sowa run` i jako programy z `sowa build`, z `--native` i bez.
pub fn both(dir: &Path) -> Vec<(&'static str, Server)> {
    let exes = build(dir);
    let mut all = vec![];
    for args in RUNS {
        let mut run = Command::new(env!("CARGO_BIN_EXE_sowa"));
        run.args(*args).arg(dir);
        all.push((if args.len() > 1 { "sowa run --native" } else { "sowa run" }, Server::start(run)));
    }
    for exe in exes {
        let name = if exe.ends_with("app_rs") { "sowa build" } else { "sowa build --native" };
        let mut app = Command::new(exe);
        app.current_dir(dir);
        all.push((name, Server::start(app)));
    }
    all
}

pub fn request(line: &str, body: &str) -> String {
    format!("{} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: {}\r\n\r\n{}", line, body.len(), body)
}

#[derive(PartialEq, Debug)]
pub struct Answer {
    pub code: u16,
    // Bez Date, którego wartość jest za każdym razem inna.
    pub head: String,
    pub body: String,
}
impl Answer {
    pub fn get(&self, name: &str) -> Option<&str> {
        self.head.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(": "))
    }
}

pub struct Client(pub BufReader<TcpStream>);
impl Client {
    pub fn send(&mut self, text: impl AsRef<[u8]>) {
        self.0.get_mut().write_all(text.as_ref()).unwrap();
    }
    // Następna odpowiedź. `line` to żądanie: na HEAD przychodzą same nagłówki.
    pub fn answer(&mut self, line: &str) -> Answer {
        let (mut a, body) = self.answer_bytes(line);
        a.body = String::from_utf8(body).unwrap();
        a
    }
    // To samo, gdy treść nie jest tekstem: stoi obok, a `body` zostaje puste.
    pub fn answer_bytes(&mut self, line: &str) -> (Answer, Vec<u8>) {
        let (mut head, mut date) = (String::new(), 0);
        loop {
            let mut l = String::new();
            assert!(self.0.read_line(&mut l).unwrap() > 0, "{}: koniec połączenia po {:?}", line, head);
            match l.strip_suffix("\r\n").unwrap_or_else(|| panic!("{}: wiersz bez CRLF: {:?}", line, l)) {
                "" => break,
                l if l.starts_with("Date: ") => {
                    assert!(l.len() == 35 && l.ends_with(" GMT"), "{:?}", l);
                    date += 1;
                }
                l => head += &format!("{}\n", l),
            }
        }
        assert_eq!(date, 1, "{}: nagłówek Date w {:?}", line, head);
        let code = head.strip_prefix("HTTP/1.1 ").and_then(|h| h.get(..3)?.parse().ok()).unwrap_or_else(|| panic!("{:?}", head));
        let a = Answer { code, head, body: String::new() };
        let len = a.get("Content-Length").map(|n| n.parse::<usize>().unwrap());
        assert_eq!(len.is_none(), code == 204, "{}: {:?}", line, a);
        let mut body = vec![0; if line.starts_with("HEAD ") { 0 } else { len.unwrap_or(0) }];
        self.0.read_exact(&mut body).unwrap();
        (a, body)
    }
    // Serwer zamknął połączenie i nic więcej nie wysłał.
    pub fn closed(&mut self) -> bool {
        self.0.read(&mut [0]).unwrap() == 0
    }
}

// Czeka najwyżej 60 s, bo pierwsze budowanie przez rustc trwa kilka sekund.
pub fn wait_for(what: &str, mut ok: impl FnMut() -> bool) {
    for _ in 0..6000 {
        if ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("{}: za długo", what);
}
