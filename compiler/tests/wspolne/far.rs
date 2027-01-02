use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

// Obcy serwer: odpowiada ścieżką, ale dopiero, gdy test ją przepuści. Zapisuje, co i w jakiej kolejności przyszło.
pub struct Far {
    pub port: u16,
    state: Arc<(Mutex<(Vec<String>, HashSet<String>)>, Condvar)>,
}
impl Far {
    pub fn new() -> Far {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let far = Far { port: l.local_addr().unwrap().port(), state: Arc::default() };
        let state = far.state.clone();
        std::thread::spawn(move || {
            for c in l.incoming() {
                let (c, state) = (c.unwrap(), state.clone());
                std::thread::Builder::new().stack_size(128 << 10).spawn(move || Far::one(c, &state)).unwrap();
            }
        });
        far
    }
    fn one(mut c: TcpStream, state: &(Mutex<(Vec<String>, HashSet<String>)>, Condvar)) {
        let mut from = BufReader::new(c.try_clone().unwrap());
        let (mut first, mut len) = (String::new(), 0);
        from.read_line(&mut first).unwrap();
        loop {
            let mut line = String::new();
            if from.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                break;
            }
            if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                len = n.trim().parse().unwrap();
            }
        }
        from.read_exact(&mut vec![0; len]).unwrap();
        let path = first.split(' ').nth(1).unwrap_or_default().to_string();
        let mut s = state.0.lock().unwrap();
        s.0.push(path.clone());
        state.1.notify_all();
        while !s.1.contains(&path) && !s.1.contains("*") {
            s = state.1.wait(s).unwrap();
        }
        drop(s);
        let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}", path.len(), path);
    }
    pub fn open(&self, path: &str) {
        self.state.0.lock().unwrap().1.insert(path.into());
        self.state.1.notify_all();
    }
    pub fn close(&self) {
        *self.state.0.lock().unwrap() = Default::default();
    }
    // Czeka, aż ścieżka przyjdzie `n` razy.
    pub fn came(&self, path: &str, n: usize) {
        let s = self.state.0.lock().unwrap();
        let few = |s: &mut (Vec<String>, HashSet<String>)| s.0.iter().filter(|p| *p == path).count() < n;
        let got = self.state.1.wait_timeout_while(s, Duration::from_secs(20), few).unwrap();
        assert!(!got.1.timed_out(), "{} nie przyszło {} razy", path, n);
    }
    pub fn count(&self, path: &str) -> usize {
        self.state.0.lock().unwrap().0.iter().filter(|p| *p == path).count()
    }
}
