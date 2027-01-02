// Zasób Server: serwer HTTP/1.1. Moduł-dziecko runtime.rs, więc widzi wszystko, co tam jest. To, czego
// używa reszta runtime, ma `pub(super)`.
//
// Pętla zdarzeń na jednym wątku. System mówi, które połączenia mają dane (kqueue na macOS, epoll na
// Linuksie), a serwer czyta to, co już przyszło, woła program i odpisuje. Nigdy nie czeka na jedno
// połączenie, więc wolny klient nie wstrzymuje innych. Program dostaje żądania po kolei: wartości Sowy (Rc)
// i połączenie SQLite są jednowątkowe, a osobne wątki na połączenia tylko czekałyby na siebie.
//
// Połączenie zostaje otwarte na następne żądania. Żądania wysłane jedno za drugim bez czekania (potok)
// dostają odpowiedzi w tej samej kolejności, jednym zapisem.
// Bez TLS i HTTP/2. HTTPS robi reverse proxy przed aplikacją.
//
// Z `processes` w sowa.toml takich pętli jest kilka, każda w osobnym procesie (`processes` na końcu pliku).

use super::*;

// Pola zasobu Server z sowa.toml.
#[derive(Clone, Copy)]
pub struct Site {
    pub(super) listen: &'static str,
    pub(super) cors: Option<&'static str>,
    pub(super) public: Option<Public>,
    pub(super) late: Option<&'static [&'static str]>,
}

// Katalog `static` z Server albo Files: czytany z dysku przy każdym żądaniu i odczycie (`sowa run`) albo
// wbudowany w program.
#[derive(Clone, Copy)]
pub enum Public {
    Dir(&'static str),
    Files(&'static [(&'static str, &'static [u8])]),
}

const HTTP_MAX_HEAD: usize = 16 << 10;
// Najdłuższa treść żądania w bajtach (`max_body_mb` w sowa.toml).
pub static MAX_BODY: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1 << 20);
fn http_max_body() -> usize {
    MAX_BODY.load(std::sync::atomic::Ordering::Relaxed)
}
// Opis kawałka treści: liczba bajtów i dopiski po średniku.
const HTTP_MAX_CHUNK_LINE: usize = 256;
// Bez postępu w zaczętym żądaniu albo w wysyłaniu odpowiedzi.
const HTTP_STUCK: u64 = 5;
// Bez żądania na otwartym połączeniu.
const HTTP_IDLE: u64 = 75;
// Tyle bajtów odpowiedzi na żądania z potoku czeka najwyżej na jeden zapis.
const HTTP_BATCH: usize = 256 << 10;
// Log wychodzi z bufora po tylu milisekundach ciszy, więc zatrzymany serwer gubi najwyżej wiersze z ostatniej chwili.
const HTTP_LOG_QUIET: i64 = 1;
// Gdy żądania przychodzą bez przerwy, log wychodzi co tyle milisekund.
const HTTP_LOG: u64 = 20;
// Po tym czasie serwer nie dokłada żądań do wspólnego zapisu. Żądania, które już trwa, nie przerywa, więc wolne
// żądanie przedłuża wspólny zapis o swój czas.
const HTTP_HOLD: std::time::Duration = std::time::Duration::from_millis(1);
// Przerwa między końcem jednego wywołania pracy w tle a początkiem następnego.
#[cfg(not(sowa_mini))]
const PAUSE: std::time::Duration = std::time::Duration::from_secs(1);

// Najdłuższe ciasteczko (nazwa i wartość) i najdłuższy czas w sekundach, jakie przyjmują przeglądarki.
const COOKIE_MAX: usize = 4096;
const COOKIE_AGE: u32 = 400 * 24 * 60 * 60;

const HTML: &str = "text/html; charset=utf-8";
const TEXT: &str = "text/plain; charset=utf-8";
const JSON: &str = "application/json";

// Wariant Response → kod HTTP.
pub const RESPONSES: [(&str, u16); 14] = [
    ("Ok", 200),
    ("Created", 201),
    ("Accepted", 202),
    ("NoContent", 204),
    ("Redirect", 303),
    ("BadRequest", 400),
    ("Unauthorized", 401),
    ("Forbidden", 403),
    ("NotFound", 404),
    ("MethodNotAllowed", 405),
    ("UnsupportedMediaType", 415),
    ("InternalServerError", 500),
    ("BadGateway", 502),
    ("Unavailable", 503),
];

fn http_reason(code: u16) -> &'static str {
    match code {
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        204 => "No Content",
        303 => "See Other",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Content Too Large",
        415 => "Unsupported Media Type",
        431 => "Request Header Fields Too Large",
        501 => "Not Implemented",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        _ => "Internal Server Error",
    }
}

// Rodzaj pliku strony według rozszerzenia.
fn http_type(name: &str) -> &'static str {
    match name.rsplit_once('.').map_or("", |(_, x)| x).to_ascii_lowercase().as_str() {
        "html" | "htm" => HTML,
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" | "map" => JSON,
        "txt" | "md" => TEXT,
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "wasm" => "application/wasm",
        "pdf" => "application/pdf",
        _ => "application/octet-stream",
    }
}

// Treść żądania, taka jaką przyjmuje program: tekst albo same bajty. Treść w kawałkach jest tu już sklejona.
enum Body<'a> {
    Text(std::borrow::Cow<'a, str>),
    Raw(std::borrow::Cow<'a, [u8]>),
}

// Żądanie: wycinki tego, co przyszło z sieci.
struct HttpReq<'a> {
    method: &'a str,
    path: &'a str,
    query: &'a str,
    // Wiersze nagłówków, razem z pustym na końcu.
    head: &'a [u8],
    body: Body<'a>,
    // HTTP/1.1; w HTTP/1.0 o połączeniu, które zostaje otwarte, trzeba napisać w odpowiedzi.
    v11: bool,
    keep: bool,
}

#[cfg(not(sowa_mini))]
impl<'a> HttpReq<'a> {
    // Wartości nagłówka. `_` w nazwie pola to `-`. Nagłówek, który sam ma w nazwie `_`, nie pasuje do niczego, bo za
    // reverse proxy klient mógłby nim udać nagłówek od tego proxy.
    fn lines<'n>(&self, name: &'n str) -> impl Iterator<Item = &'a [u8]> + use<'a, 'n> {
        let same = move |k: &[u8]| k.len() == name.len() && k.iter().zip(name.bytes()).all(|(k, n)| if n == b'_' { *k == b'-' } else { k.eq_ignore_ascii_case(&n) });
        self.head.split(|&c| c == b'\n').filter_map(move |l| {
            let colon = l.iter().position(|&c| c == b':')?;
            same(&l[..colon]).then(|| l[colon + 1..].trim_ascii())
        })
    }

    // Powtórzony nagłówek to jedna wartość z przecinkami.
    fn header(&self, name: &str) -> Option<String> {
        self.lines(name).map(|v| String::from_utf8_lossy(v).into_owned()).reduce(|a, b| a + ", " + &b)
    }

    // Pierwsze ciasteczko o tej nazwie, zapisane jak w `set_cookies`.
    fn cookie(&self, name: &str) -> Option<String> {
        let v = self.lines("cookie").flat_map(|l| l.split(|&c| c == b';')).find_map(|x| x.trim_ascii().strip_prefix(name.as_bytes())?.strip_prefix(b"="))?;
        pct_decode(std::str::from_utf8(v).ok()?, false)
    }

    // Żądanie, które wysłała strona spod innego adresu niż serwer. Przeglądarka mówi o tym w Sec-Fetch-Site, starsza
    // tylko w Origin. Program, który nie jest przeglądarką, zwykle nie wysyła żadnego z nich.
    fn foreign(&self, cors: Option<&str>) -> bool {
        let origin = self.header("origin");
        if cors.is_some_and(|c| c == "*" || origin.as_deref() == Some(c)) {
            return false;
        }
        match (self.header("sec-fetch-site"), origin) {
            (Some(site), _) => site != "same-origin" && site != "none",
            (None, Some(o)) => {
                let host = self.header("host").unwrap_or_default();
                o.split_once("://").is_none_or(|(_, at)| !at.eq_ignore_ascii_case(&host))
            }
            (None, None) => false,
        }
    }

    // Strona otwarta bez HTTPS na tym samym komputerze.
    fn on_localhost(&self) -> bool {
        self.header("origin").is_some_and(|o| {
            ["http://localhost", "http://127.0.0.1", "http://[::1]"].iter().any(|x| o.strip_prefix(x).is_some_and(|port| port.is_empty() || port.starts_with(':')))
        })
    }

    // Nagłówki, które ustawiają w przeglądarce to, co program podał w polu `cookies`. Ciasteczko, które przeglądarka już
    // ma, nie idzie drugi raz: żądanie trwające obok mogło je w tym czasie zmienić.
    fn set_cookies(&self, o: &Obj, more: &mut String) -> Result<(), Ctl> {
        let Some(V::Rec(all)) = o.get("cookies") else { return Ok(()) };
        for (k, v) in &all.f {
            let new = if let V::Str(t) = v { Some(&**t) } else { None };
            if self.cookie(k).as_deref() == new {
                continue;
            }
            if more.is_empty() {
                // Wspólny bufor po drodze nie może zapamiętać czyjegoś ciasteczka.
                more.push_str("Cache-Control: no-store\r\n");
            }
            let _ = write!(more, "Set-Cookie: {}=", k);
            let at = more.len();
            pct_into(more, new.unwrap_or_default(), |b| matches!(b, b'!'..=b'~') && !b"%\",;\\".contains(&b));
            if more.len() - at + k.len() > COOKIE_MAX {
                return terr(t!("the cookie {} is longer than {} bytes, so the browser would not keep it", "ciasteczko {} ma ponad {} bajtów, więc przeglądarka by go nie zapamiętała", k, COOKIE_MAX));
            }
            let _ = write!(more, "; Path=/; Max-Age={}; HttpOnly; SameSite=Lax", if new.is_some() { COOKIE_AGE } else { 0 });
            // Safari nie przyjmuje ciasteczka z `Secure` na localhost bez HTTPS.
            more.push_str(if self.on_localhost() { "\r\n" } else { "; Secure\r\n" });
        }
        Ok(())
    }
}

// Miejsce w treści wysyłanej w kawałkach (`Transfer-Encoding: chunked`), do którego wszystko już przyszło i jest
// sprawdzone: bajt żądania, od którego zaczyna się następny kawałek, i liczba bajtów treści przed nim. Dzięki temu
// żądanie z tysięcy małych kawałków nie jest przy każdym pakiecie czytane od początku.
#[derive(Clone, Copy, Default)]
struct Chunks {
    at: usize,
    len: usize,
}

enum Got<'a> {
    // Żądanie nie przyszło jeszcze w całości: ile bajtów ma mieć (0, gdy tego nie wiadomo)
    // i czy klient czeka z treścią na „100 Continue”.
    Part(usize, bool),
    // Niepoprawne żądanie: kod odpowiedzi.
    Bad(u16),
    // Żądanie i liczba jego bajtów.
    Whole(HttpReq<'a>, usize),
}

// Czyta żądanie z początku `b`. Wszystko, co dwa serwery mogłyby odczytać różnie, jest tu błędem:
// za reverse proxy taka różnica pozwala przemycić drugie żądanie w pierwszym.
//
// `raw`: program przyjmuje treść jako bajty, więc nie musi być poprawnym tekstem w UTF-8.
// `had` to miejsce, do którego doszło poprzednie czytanie tego samego żądania. Po `Got::Part` jest w nim nowe.
fn http_parse<'a>(b: &'a [u8], raw: bool, had: &mut Chunks) -> Got<'a> {
    // Pusty wiersz przed żądaniem: niektóre klienty kończą nim treść poprzedniego.
    let start = if b.starts_with(b"\r\n") { 2 } else { 0 };
    let part = || if b.len() - start > HTTP_MAX_HEAD { Got::Bad(431) } else { Got::Part(0, false) };
    let mut at = start;
    let (mut first, mut head) = (None, start);
    let (mut len, mut hosts, mut keep, mut close, mut expect, mut chunked) = (None, 0, false, false, false, false);
    loop {
        // Wiersz kończy się CRLF. Inny znak sterujący niż tabulator to błąd, także samo CR i samo LF.
        let Some(n) = b[at..].iter().position(|&c| c < b' ' && c != b'\t' || c == 0x7f) else { return part() };
        let l = &b[at..at + n];
        match b[at + n..] {
            [b'\r', b'\n', ..] => at += n + 2,
            [b'\r'] => return part(),
            _ => return Got::Bad(400),
        }
        if at - start > HTTP_MAX_HEAD {
            return Got::Bad(431);
        }
        if first.is_none() {
            first = http_first(l);
            if first.is_none() {
                return Got::Bad(400);
            }
            head = at;
            continue;
        }
        if l.is_empty() {
            break;
        }
        // Spacja przed dwukropkiem i wiersz od spacji (dalszy ciąg poprzedniego) są niedozwolone.
        let Some(colon) = l.iter().position(|&c| c == b':') else { return Got::Bad(400) };
        let (k, v) = (&l[..colon], l[colon + 1..].trim_ascii());
        if k.is_empty() || k.iter().any(|&c| c <= b' ') {
            return Got::Bad(400);
        }
        if k.eq_ignore_ascii_case(b"content-length") {
            if len.is_some() || v.is_empty() || !v.iter().all(u8::is_ascii_digit) {
                return Got::Bad(400);
            }
            len = Some(v.iter().fold(0usize, |n, d| n.saturating_mul(10).saturating_add((d - b'0') as usize)));
        } else if k.eq_ignore_ascii_case(b"transfer-encoding") {
            // Inne kodowanie, także razem z `chunked`, to 501. Powtórzony nagłówek to błąd.
            if chunked {
                return Got::Bad(400);
            } else if !v.eq_ignore_ascii_case(b"chunked") {
                return Got::Bad(501);
            }
            chunked = true;
        } else if k.eq_ignore_ascii_case(b"host") {
            hosts += 1;
        } else if k.eq_ignore_ascii_case(b"connection") {
            for x in v.split(|&c| c == b',') {
                close |= x.trim_ascii().eq_ignore_ascii_case(b"close");
                keep |= x.trim_ascii().eq_ignore_ascii_case(b"keep-alive");
            }
        } else if k.eq_ignore_ascii_case(b"expect") {
            expect = v.eq_ignore_ascii_case(b"100-continue");
        }
    }
    let Some((method, path, query, v11)) = first else { return Got::Bad(400) };
    // Długość podana na dwa sposoby to błąd, a w HTTP/1.0 kawałków nie było.
    if hosts > 1 || v11 && hosts == 0 || chunked && (len.is_some() || !v11) {
        return Got::Bad(400);
    }
    let head = &b[head..at];
    let (body, end) = if chunked {
        match http_chunks(b, at, had) {
            Ok(x) => x,
            Err(Got::Part(need, _)) => return Got::Part(need, expect),
            Err(bad) => return bad,
        }
    } else {
        let len = len.unwrap_or(0);
        if len > http_max_body() {
            return Got::Bad(413);
        }
        let Some(body) = b.get(at..at + len) else { return Got::Part(at + len, expect && v11) };
        (body.into(), at + len)
    };
    let body = match body {
        x if raw => Some(Body::Raw(x)),
        std::borrow::Cow::Borrowed(x) => std::str::from_utf8(x).ok().map(|x| Body::Text(x.into())),
        std::borrow::Cow::Owned(x) => String::from_utf8(x).ok().map(|x| Body::Text(x.into())),
    };
    let Some(body) = body else { return Got::Bad(400) };
    Got::Whole(HttpReq { method, path, query, head, body, v11, keep: !close && (v11 || keep) }, end)
}

// Treść w kawałkach, która zaczyna się w `b` od `start`, i miejsce tuż za nią. Kawałek to wiersz z liczbą bajtów
// (szesnastkowo), te bajty i CRLF, a ostatni ma zero bajtów. Dopisków po średniku i nagłówków po treści program nie
// dostaje, ale muszą być poprawne.
fn http_chunks<'a>(b: &'a [u8], start: usize, had: &mut Chunks) -> Result<(std::borrow::Cow<'a, [u8]>, usize), Got<'a>> {
    let most = http_max_body();
    let mut x = if had.at > start { *had } else { Chunks { at: start, len: 0 } };
    let mut at = loop {
        *had = x;
        let Some((n, from)) = http_chunk(b, x.at)? else { return Err(Got::Part(0, false)) };
        if n == 0 {
            break from;
        }
        x.len += n;
        x.at = from + n + 2;
        // Opisy kawałków też zajmują pamięć, a mogą być dużo dłuższe niż sama treść. Ich limit nie zależy od `max_body_mb`,
        // a dodatek wystarcza na zwykłe kawałki po 1 kB.
        if x.len > most || x.at - start - x.len > (1 << 20) + x.len / 64 {
            return Err(Got::Bad(413));
        }
        match b.get(from + n..x.at) {
            Some(b"\r\n") => {}
            Some(_) => return Err(Got::Bad(400)),
            // Po tym kawałku przyjdzie jeszcze co najmniej ostatni: `0`, CRLF i pusty wiersz.
            None => return Err(Got::Part(x.at + 5, false)),
        }
    };
    let trailer = at;
    loop {
        let Some(l) = http_line(b, at)? else {
            return Err(if b.len() - trailer > HTTP_MAX_HEAD { Got::Bad(431) } else { Got::Part(0, false) });
        };
        at += l.len() + 2;
        if at - trailer > HTTP_MAX_HEAD {
            return Err(Got::Bad(431));
        }
        if l.is_empty() {
            break;
        }
        if !l.iter().position(|&c| c <= b' ' || c == b':').is_some_and(|i| i > 0 && l[i] == b':') {
            return Err(Got::Bad(400));
        }
    }
    *had = Chunks::default();
    let mut body = Vec::with_capacity(x.len);
    let mut from = start;
    while let Some((n @ 1.., i)) = http_chunk(b, from)? {
        body.extend_from_slice(&b[i..i + n]);
        from = i + n + 2;
    }
    Ok((body.into(), at))
}

// Długość kawałka, którego opis zaczyna się w `b` od `at`, i miejsce, od którego są jego bajty. None: opis nie
// przyszedł jeszcze w całości.
fn http_chunk<'a>(b: &[u8], at: usize) -> Result<Option<(usize, usize)>, Got<'a>> {
    let Some(l) = http_line(b, at)? else {
        return if b.len() - at > HTTP_MAX_CHUNK_LINE { Err(Got::Bad(400)) } else { Ok(None) };
    };
    let digits = l.iter().position(|&c| c == b';').unwrap_or(l.len());
    if digits == 0 || l.len() > HTTP_MAX_CHUNK_LINE || !l[..digits].iter().all(u8::is_ascii_hexdigit) {
        return Err(Got::Bad(400));
    }
    // Liczba, która nie mieści się w limicie, i tak skończy się błędem, więc dokładna nie jest potrzebna.
    let most = http_max_body() + 1;
    let n = l[..digits].iter().fold(0usize, |n, &d| (n * 16 + (d as char).to_digit(16).unwrap_or(0) as usize).min(most));
    Ok(Some((n, at + l.len() + 2)))
}

// Wiersz od `at` do CRLF, bez niego. None: nie przyszedł jeszcze w całości.
fn http_line<'a, 'b>(b: &'b [u8], at: usize) -> Result<Option<&'b [u8]>, Got<'a>> {
    let b = b.get(at..).unwrap_or_default();
    let Some(n) = b.iter().position(|&c| c < b' ' && c != b'\t' || c == 0x7f) else { return Ok(None) };
    match b[n..] {
        [b'\r', b'\n', ..] => Ok(Some(&b[..n])),
        [b'\r'] => Ok(None),
        _ => Err(Got::Bad(400)),
    }
}

// Pierwszy wiersz żądania: metoda, ścieżka, zapytanie i czy to HTTP/1.1.
fn http_first(l: &[u8]) -> Option<(&str, &str, &str, bool)> {
    let mut parts = std::str::from_utf8(l).ok()?.split(' ');
    let (method, to, v) = (parts.next()?, parts.next()?, parts.next()?);
    let minor = v.strip_prefix("HTTP/1.").filter(|m| m.len() == 1 && only_digits(m))?;
    if parts.next().is_some() || method.is_empty() || !method.is_ascii() || !to.starts_with('/') {
        return None;
    }
    let to = to.split('#').next()?;
    let (path, query) = to.split_once('?').unwrap_or((to, ""));
    Some((method, path, query, minor != "0"))
}

// Pliki z katalogu strony i jego podkatalogów: nazwa z adresu i ścieżka na dysku. Bez plików ukrytych
// i bez dowiązań symbolicznych, bo dowiązanie może prowadzić poza ten katalog.
#[cfg(not(sowa_mini))]
pub fn public_files(dir: &std::path::Path) -> std::io::Result<Vec<(String, std::path::PathBuf)>> {
    let mut out = vec![];
    let mut todo = vec![(String::new(), dir.to_path_buf())];
    while let Some((at, dir)) = todo.pop() {
        for e in std::fs::read_dir(dir)? {
            let e = e?;
            let (Ok(name), kind) = (e.file_name().into_string(), e.file_type()?) else { continue };
            if name.starts_with('.') {
                continue;
            } else if kind.is_dir() {
                todo.push((format!("{}{}/", at, name), e.path()));
            } else if kind.is_file() {
                out.push((format!("{}{}", at, name), e.path()));
            }
        }
    }
    out.sort();
    Ok(out)
}

#[cfg(not(sowa_mini))]
impl Public {
    // Plik spod ścieżki z adresu. Adres kończący się na `/` to index.html w tym katalogu.
    // O tym, co jest plikiem strony, decyduje tylko lista nazw, więc `..` nigdzie nie prowadzi.
    fn file(self, path: &str) -> Option<(&'static str, std::borrow::Cow<'static, [u8]>)> {
        let mut name = pct_decode(path.strip_prefix('/')?, false)?;
        if name.is_empty() || name.ends_with('/') {
            name.push_str("index.html");
        }
        Some((http_type(&name), self.read(&name)?))
    }

    pub(super) fn names(self) -> std::io::Result<Vec<String>> {
        Ok(match self {
            Public::Files(all) => all.iter().map(|f| f.0.to_string()).collect(),
            Public::Dir(dir) => public_files(std::path::Path::new(dir))?.into_iter().map(|f| f.0).collect(),
        })
    }

    pub(super) fn read(self, name: &str) -> Option<std::borrow::Cow<'static, [u8]>> {
        Some(match self {
            Public::Files(all) => all[all.binary_search_by(|f| f.0.cmp(name)).ok()?].1.into(),
            Public::Dir(dir) => {
                let dir = std::path::Path::new(dir);
                if !dir.join(name).exists() {
                    return None;
                }
                let (_, at) = public_files(dir).ok()?.into_iter().find(|f| f.0 == name)?;
                std::fs::read(at).ok()?.into()
            }
        })
    }
}

// Powiadomienia systemu o połączeniach, które mają dane albo miejsce na dalszy zapis. Mówią o stanie, a nie
// o zmianie: jeśli serwer nie odczyta wszystkiego, następne `wait` zwróci to samo połączenie.
#[cfg(not(sowa_mini))]
struct Poll {
    fd: c_int,
    events: Vec<Event>,
}
#[cfg(not(sowa_mini))]
const EVENTS: usize = 256;

#[cfg(all(not(sowa_mini), not(target_os = "linux")))]
#[repr(C)]
#[derive(Clone, Copy)]
struct Event {
    ident: usize,
    filter: i16,
    flags: u16,
    fflags: u32,
    data: isize,
    udata: *mut u8,
}
#[cfg(all(not(sowa_mini), not(target_os = "linux")))]
unsafe extern "C" {
    fn kqueue() -> c_int;
    fn kevent(kq: c_int, set: *const Event, n: c_int, got: *mut Event, max: c_int, wait: *const [i64; 2]) -> c_int;
}
#[cfg(all(not(sowa_mini), not(target_os = "linux")))]
impl Poll {
    fn new() -> std::io::Result<Poll> {
        match unsafe { kqueue() } {
            -1 => Err(std::io::Error::last_os_error()),
            fd => Ok(Poll { fd, events: vec![Poll::event(0, 0, 0); EVENTS] }),
        }
    }
    fn event(fd: c_int, filter: i16, flags: u16) -> Event {
        Event { ident: fd as usize, filter, flags, fflags: 0, data: 0, udata: std::ptr::null_mut() }
    }
    // Pilnuje połączenia: czeka na dane albo (`write`) na miejsce na zapis. `new`: pierwszy raz.
    fn watch(&self, fd: c_int, write: bool, new: bool) -> bool {
        const READ: i16 = -1;
        const WRITE: i16 = -2;
        const ADD: u16 = 1;
        const DELETE: u16 = 2;
        let (on, off) = if write { (WRITE, READ) } else { (READ, WRITE) };
        let set = [Poll::event(fd, on, ADD), Poll::event(fd, off, DELETE)];
        unsafe { kevent(self.fd, set.as_ptr(), if new { 1 } else { 2 }, std::ptr::null_mut(), 0, std::ptr::null()) != -1 }
    }
    // Czeka na zdarzenia, najwyżej `ms` milisekund, a przy -1 bez końca. Zwraca ich liczbę.
    fn wait(&mut self, ms: i64) -> usize {
        let t = [ms / 1000, ms % 1000 * 1_000_000];
        let t = if ms < 0 { std::ptr::null() } else { &t };
        unsafe { kevent(self.fd, std::ptr::null(), 0, self.events.as_mut_ptr(), EVENTS as c_int, t) }.max(0) as usize
    }
    fn fd(&self, i: usize) -> c_int {
        self.events[i].ident as c_int
    }
    // Pilnuje gniazda, na którym słucha też inny proces.
    fn listen(&self, fd: c_int) -> bool {
        self.watch(fd, false, true)
    }
    // Co się stało, w bitach libcurl: 1 dane, 2 miejsce na zapis, 4 błąd.
    fn what(&self, i: usize) -> c_int {
        let e = &self.events[i];
        (if e.filter == -2 { 2 } else { 1 }) | if e.flags & 0x4000 != 0 { 4 } else { 0 }
    }
    // Przestaje pilnować połączenia, które czeka na dane.
    fn leave(&self, fd: c_int) {
        poll_set(self.fd, fd, 1, 0);
    }
}
// Pilnuje obcego deskryptora: `want` i `had` to bity 1 (dane) i 2 (miejsce na zapis), teraz i dotąd.
#[cfg(all(not(sowa_mini), not(target_os = "linux")))]
pub(super) fn poll_set(poll: c_int, fd: c_int, had: c_int, want: c_int) {
    for (bit, filter) in [(1, -1), (2, -2)] {
        let flags = match (want & bit != 0, had & bit != 0) {
            (true, _) => 1,
            (false, true) => 2,
            _ => continue,
        };
        let e = Poll::event(fd, filter, flags);
        unsafe { kevent(poll, &e, 1, std::ptr::null_mut(), 0, std::ptr::null()) };
    }
}

#[cfg(all(not(sowa_mini), target_os = "linux"))]
#[repr(C)]
#[cfg_attr(target_arch = "x86_64", repr(packed))]
#[derive(Clone, Copy)]
struct Event {
    events: u32,
    data: u64,
}
#[cfg(all(not(sowa_mini), target_os = "linux"))]
unsafe extern "C" {
    fn epoll_create1(flags: c_int) -> c_int;
    fn epoll_ctl(ep: c_int, what: c_int, fd: c_int, e: *mut Event) -> c_int;
    fn epoll_wait(ep: c_int, got: *mut Event, max: c_int, ms: c_int) -> c_int;
}
#[cfg(all(not(sowa_mini), target_os = "linux"))]
impl Poll {
    fn new() -> std::io::Result<Poll> {
        const CLOEXEC: c_int = 0o2000000;
        match unsafe { epoll_create1(CLOEXEC) } {
            -1 => Err(std::io::Error::last_os_error()),
            fd => Ok(Poll { fd, events: vec![Event { events: 0, data: 0 }; EVENTS] }),
        }
    }
    fn watch(&self, fd: c_int, write: bool, new: bool) -> bool {
        const IN: u32 = 1;
        const OUT: u32 = 4;
        const ADD: c_int = 1;
        const MOD: c_int = 3;
        let mut e = Event { events: if write { OUT } else { IN }, data: fd as u64 };
        unsafe { epoll_ctl(self.fd, if new { ADD } else { MOD }, fd, &mut e) != -1 }
    }
    // Pilnuje gniazda, na którym słucha też inny proces: o nowym połączeniu system budzi jeden z nich, a nie wszystkie.
    fn listen(&self, fd: c_int) -> bool {
        const IN: u32 = 1;
        const EXCLUSIVE: u32 = 1 << 28;
        let mut e = Event { events: IN | EXCLUSIVE, data: fd as u64 };
        unsafe { epoll_ctl(self.fd, 1, fd, &mut e) != -1 }
    }
    fn wait(&mut self, ms: i64) -> usize {
        unsafe { epoll_wait(self.fd, self.events.as_mut_ptr(), EVENTS as c_int, ms.min(c_int::MAX as i64) as c_int) }.max(0) as usize
    }
    fn fd(&self, i: usize) -> c_int {
        self.events[i].data as c_int
    }
    fn what(&self, i: usize) -> c_int {
        // EPOLLIN i EPOLLHUP, EPOLLOUT, EPOLLERR
        let e = self.events[i].events;
        (if e & 0x11 != 0 { 1 } else { 0 }) | (if e & 4 != 0 { 2 } else { 0 }) | if e & 8 != 0 { 4 } else { 0 }
    }
    fn leave(&self, fd: c_int) {
        poll_set(self.fd, fd, 1, 0);
    }
}
#[cfg(all(not(sowa_mini), target_os = "linux"))]
pub(super) fn poll_set(poll: c_int, fd: c_int, _had: c_int, want: c_int) {
    const ADD: c_int = 1;
    const DEL: c_int = 2;
    const MOD: c_int = 3;
    let events = (if want & 1 != 0 { 1 } else { 0 }) | if want & 2 != 0 { 4 } else { 0 };
    let mut e = Event { events, data: fd as u64 };
    unsafe {
        if want == 0 {
            epoll_ctl(poll, DEL, fd, &mut e);
        } else if epoll_ctl(poll, ADD, fd, &mut e) == -1 {
            epoll_ctl(poll, MOD, fd, &mut e);
        }
    }
}

// Wspólny zapis. Zatwierdzenie trwa dłużej niż sam zapis, więc żądania, które przyszły w tej samej chwili, serwer
// zatwierdza razem: pierwszy zapis otwiera transakcję, następne żądania czytają i piszą w jej środku, a odpowiedzi
// wychodzą dopiero po zatwierdzeniu. Klient dowiaduje się więc tylko o zapisach, które są już w bazie.
//
// Program tego nie widzi. Gdy we wspólnym zapisie coś pójdzie nie tak (błąd programu, panika, nieudane zatwierdzenie),
// serwer cofa całość i obsługuje te same żądania od nowa, każde osobno. Może tak zrobić, bo program w Sowie nie ma
// zmiennych, które przeżywają żądanie, a na zewnątrz działa tylko przez uprawnienia. Przed każdym z nich poza bazą,
// zegarem i losowaniem stoi `outside`, więc list, plik ani wiersz na ekranie nie powstanie dwa razy.
#[cfg(not(sowa_mini))]
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Group {
    No,
    // Zapis z tego żądania może otworzyć wspólną transakcję.
    May,
    Open,
}
#[cfg(not(sowa_mini))]
thread_local! {
    // W tym wątku działa serwer.
    pub(super) static SERVING: Cell<bool> = const { Cell::new(false) };
    pub(super) static GROUP: Cell<Group> = const { Cell::new(Group::No) };
    // Baza z otwartą wspólną transakcją.
    pub(super) static GROUP_DB: RefCell<Option<Dc<dyn DbCalls>>> = const { RefCell::new(None) };
}
// Przed wszystkim, co zostawia ślad poza bazą. We wspólnym zapisie przerywa żądanie, a serwer powtarza je osobno.
#[cfg(not(sowa_mini))]
pub(super) fn outside() -> Result<(), Ctl> {
    if crew::on() {
        return crew::fix();
    }
    if GROUP.get() == Group::Open {
        return Err(over_again());
    }
    // Ślad już zostaje, więc późniejszy zapis z tego żądania nie otworzy wspólnego, bo tego nie wolno powtarzać.
    GROUP.set(Group::No);
    Ok(())
}
#[cfg(sowa_mini)]
pub(super) fn outside() -> Result<(), Ctl> {
    Ok(())
}
// Serwer zacznie to żądanie od nowa. Tego błędu program nie może złapać, a tekstu nikt nie zobaczy.
#[cfg(not(sowa_mini))]
#[cold]
pub(super) fn over_again() -> Ctl {
    Ctl::Fail(tr("request again", "żądanie od nowa").into())
}
#[cfg(not(sowa_mini))]
pub(super) fn group_end(save: bool) -> bool {
    GROUP.set(Group::No);
    GROUP_DB.take().is_some_and(|db| db.end(save))
}
// Limit czasu jednego żądania (max_request_seconds). Bez limitu UNTIL to zawsze None.
//
// Czekanie na sieć kończy się najpóźniej w chwili UNTIL i program dostaje zwykły błąd, więc może jeszcze zapisać, że się
// nie udało. Następnego wysłania już nie ma: żądanie kończy się kodem 503. Tak samo kończy się liczenie w `threads.map`,
// bo wątki sprawdzają czas same. Żądania, które liczy bez przerwy w wątku serwera, nie da się przerwać w połowie, więc
// po tym samym czasie strażnik z `limits` kończy cały program.
#[cfg(not(sowa_mini))]
thread_local! {
    pub(super) static UNTIL: Cell<Option<std::time::Instant>> = const { Cell::new(None) };
    // Bieżące żądanie skończyło się przez ten limit.
    static TOO_LONG: Cell<bool> = const { Cell::new(false) };
}
// Czas się skończył albo zaraz się skończy: libcurl liczy w całych milisekundach, więc czekanie może się skończyć
// odrobinę przed czasem, a z wysłania w ostatniej chwili i tak nie będzie już odpowiedzi.
#[cfg(not(sowa_mini))]
pub(super) fn too_late(end: std::time::Instant) -> bool {
    end <= std::time::Instant::now() + std::time::Duration::from_millis(5)
}
#[cfg(not(sowa_mini))]
pub(super) fn request_in_time() -> Result<(), Ctl> {
    match (UNTIL.get(), limits::request_limit()) {
        (Some(t), Some(l)) if too_late(t) => {
            TOO_LONG.set(true);
            terr(t!("the request took longer than {} s ({})", "żądanie trwało dłużej niż {} s ({})", l.value, l.from))
        }
        _ => Ok(()),
    }
}
// Koniec czasu żądania, które zaczęło się w chwili `began`.
#[cfg(not(sowa_mini))]
fn request_end(began: std::time::Instant) -> Option<std::time::Instant> {
    limits::request_limit().map(|l| began + std::time::Duration::from_secs(l.value as u64))
}
// Ile ms może trwać zapytanie do obcego serwera, które samo czekałoby najwyżej `most`.
pub(super) fn net_ms(most: c_long) -> c_long {
    #[cfg(not(sowa_mini))]
    if let Some(t) = UNTIL.get() {
        // Zero znaczy w libcurl „bez limitu”.
        return most.min(t.saturating_duration_since(std::time::Instant::now()).as_millis() as c_long).max(1);
    }
    most
}
// Program stoi, ale nie liczy: czeka na sieć, trzymając wątek.
pub(super) fn idle<T>(wait: impl FnOnce() -> T) -> T {
    #[cfg(not(sowa_mini))]
    if UNTIL.get().is_some() {
        limits::busy(false);
        let out = wait();
        limits::busy(true);
        return out;
    }
    wait()
}
pub(super) unsafe fn curl_wait(perform: unsafe extern "C" fn(*mut u8) -> c_int, h: *mut u8) -> c_int {
    idle(|| unsafe { perform(h) })
}

// Połączenie, którego odpowiedź czeka na wspólny zapis. `b` i `asked` są po to, żeby w razie kłopotu zacząć od nowa.
#[cfg(not(sowa_mini))]
struct Held {
    c: Box<Conn>,
    fd: c_int,
    b: Vec<u8>,
    asked: bool,
}

// Połączenie, którego żądanie czeka na odpowiedź z sieci: to żądanie, bajty po nim i chwila, w której się zaczęło.
// Do końca żądania serwer z takiego połączenia nie czyta.
#[cfg(not(sowa_mini))]
struct Parked {
    c: Box<Conn>,
    fd: c_int,
    req: Vec<u8>,
    rest: Vec<u8>,
    start: std::time::Instant,
}
// Co wyszło z jednego żądania.
#[cfg(not(sowa_mini))]
enum Did {
    Reply,
    // Kłopot we wspólnym zapisie: wszystkie jego żądania od nowa.
    Again,
    Parked(usize),
    // Od nowa, gdy skończy się żądanie, które trzyma te dane.
    Blocked(crew::Want),
}

// Praca w tle: `web.serve(…, background: () => …)`.
#[cfg(not(sowa_mini))]
enum Job {
    // Program jej nie ma albo serwer się zatrzymuje.
    Off,
    // Następne wywołanie ruszy w tej chwili.
    Rest(std::time::Instant),
    // Bieżące czeka na sieć w zadaniu o tym numerze.
    Parked(usize),
    // Zaczęło się w tej chwili i pójdzie od nowa, gdy skończy się żądanie, które trzyma te dane.
    Blocked(crew::Want, std::time::Instant),
}

#[cfg(not(sowa_mini))]
struct Conn {
    c: std::net::TcpStream,
    // Początek żądania, które nie przyszło jeszcze w całości, i liczba bajtów, od której jest co czytać.
    inp: Vec<u8>,
    need: usize,
    // Ile treści w kawałkach jest już sprawdzone w `inp`.
    chunks: Chunks,
    // Odpowiedzi, których system nie przyjął od razu, i ile z nich już wyszło.
    out: Vec<u8>,
    sent: usize,
    // Serwer czeka, aż system przyjmie więcej, i do tej pory nie czyta następnych żądań. Klient, który nie odbiera
    // odpowiedzi, nie zajmie więc całej pamięci.
    full: bool,
    // Ostatni postęp: przyszły dane albo wyszła część odpowiedzi.
    seen: std::time::Instant,
    // Klient dostał już „100 Continue”.
    asked: bool,
    // Po tej odpowiedzi koniec.
    bye: bool,
    // Kiedy zaczęło się pierwsze żądanie z `inp`, jeśli musi zacząć od nowa.
    began: Option<std::time::Instant>,
}

#[cfg(not(sowa_mini))]
impl Conn {
    // Wysyła to, co jest w `out`. Some(false): system nie przyjmie teraz więcej, None: połączenie zerwane.
    fn push(&mut self, now: std::time::Instant) -> Option<bool> {
        use std::io::{ErrorKind, Write};
        while self.sent < self.out.len() {
            match self.c.write(&self.out[self.sent..]) {
                Ok(n) if n > 0 => {
                    self.sent += n;
                    self.seen = now;
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) if e.kind() == ErrorKind::WouldBlock => return Some(false),
                _ => return None,
            }
        }
        self.sent = 0;
        self.out.clear();
        Some(true)
    }
    // Ostatnia odpowiedź wyszła, więc serwer kończy wysyłanie i czeka, aż połączenie zamknie klient. Gdyby
    // zamknął je sam, a klient coś jeszcze dosłał, system skasowałby klientowi nieodebraną część odpowiedzi.
    fn over(&mut self) -> bool {
        self.c.shutdown(std::net::Shutdown::Write).is_ok()
    }
}

#[cfg(not(sowa_mini))]
struct Srv<'a> {
    site: Site,
    handler: &'a V,
    work: &'a V,
    job: Job,
    // Koniec potoku, na którym słychać sygnał z `quiet`, i czy serwer się już zatrzymuje.
    bell: c_int,
    stopping: bool,
    // Rekord żądania w programie i czy treść jest w nim bajtami.
    req: T,
    raw: bool,
    poll: Poll,
    // Połączenia pod numerem deskryptora.
    conns: Vec<Option<Box<Conn>>>,
    open: usize,
    now: std::time::Instant,
    swept: std::time::Instant,
    // Bufory wspólne dla połączeń: dane z sieci, odpowiedzi i treść w JSON-ie.
    buf: Vec<u8>,
    out: Vec<u8>,
    json: String,
    // Gotowe nagłówki: Date z bieżącej sekundy i Access-Control-Allow-Origin.
    sec: i64,
    date: String,
    cors: String,
    // Nagłówki, które czyta program: „, Authorization”. Strona spod adresu z `cors` może je wysłać.
    reads: String,
    // Wspólny zapis: kto czeka na zatwierdzenie, od kiedy i ile tekstu było wtedy w logu.
    held: Vec<Held>,
    since: std::time::Instant,
    log: usize,
    // Do tej chwili każde żądanie zapisuje osobno.
    alone: std::time::Instant,
    // Ile zdarzeń czeka jeszcze w tym obrocie pętli.
    left: usize,
    // `redo`: żądania idą osobno.
    single: bool,
    // Żądania czekające na sieć, pod numerem zadania, i te, które zaczną od nowa, w kolejności przyjścia.
    crew: Option<&'static crew::Crew>,
    parked: std::collections::HashMap<usize, Parked>,
    blocked: Vec<(crew::Want, Held)>,
}

#[cfg(not(sowa_mini))]
impl Srv<'_> {
    fn run(&mut self, l: std::net::TcpListener) {
        use std::os::fd::AsRawFd;
        use std::time::{Duration, Instant};
        let mut l = Some(l);
        // Od kiedy log czeka w buforze.
        let mut since: Option<Instant> = None;
        loop {
            let before = Instant::now();
            let ms = if since.is_some() {
                HTTP_LOG_QUIET
            } else if self.open > 0 {
                1000
            } else {
                -1
            };
            if let Some(c) = self.crew {
                c.away(before);
            }
            let ms = self.job_ms(ms, before);
            let n = self.poll.wait(self.crew.map_or(ms, |c| c.wait_ms(ms)));
            self.tick();
            if let Some(c) = self.crew {
                c.back(self.now);
            }
            let mut quit = false;
            for i in 0..n {
                self.left = n - i - 1;
                let fd = self.poll.fd(i);
                if let Some(l) = l.as_ref().filter(|l| fd == l.as_raw_fd()) {
                    self.accept(l);
                } else if let Some(c) = self.conns.get_mut(fd as usize).and_then(Option::take) {
                    self.turn(c, fd);
                } else if fd == self.bell {
                    self.poll.leave(fd);
                    quit = true;
                } else if let Some(c) = self.crew {
                    c.event(fd, self.poll.what(i));
                }
            }
            self.settle();
            if let Some(c) = self.crew {
                self.go_on(c);
            }
            if let Some(l) = l.take_if(|_| quit) {
                self.stop(l);
            }
            if self.stopping {
                self.close_idle();
                if self.open == 0 && !matches!(self.job, Job::Parked(_)) {
                    return;
                }
                if quit && self.owes() && processes::first_to_say() {
                    out_write(tr("Sowa: finishing what has started; the next Ctrl+C stops at once\n", "Sowa: kończę to, co zaczęte; następne Ctrl+C kończy od razu\n"));
                }
            }
            self.background();
            // Połączenia, które nie miały nic do odczytania, liczą czas do chwili przed `wait`: później mogły
            // przyjść dane, gdy program zajmował się innym żądaniem.
            if n < EVENTS && before.duration_since(self.swept).as_secs() >= 1 {
                self.swept = before;
                self.sweep(before);
                if let Some(c) = self.crew {
                    c.sweep();
                }
            }
            match out_waiting() {
                0 => since = None,
                k => {
                    let t = *since.get_or_insert(self.now);
                    if n == 0 || k > 1 << 16 || self.now.duration_since(t) >= Duration::from_millis(HTTP_LOG) {
                        out_flush();
                        since = None;
                    }
                }
            }
        }
    }

    // Sygnał końca: serwer nie przyjmuje nowych połączeń i żądań ani nie zaczyna pracy w tle, a to, co zaczęte, kończy.
    fn stop(&mut self, l: std::net::TcpListener) {
        self.stopping = true;
        if !matches!(self.job, Job::Parked(_)) {
            self.job = Job::Off;
        }
        // Żądania, które już przyszły, dostaną jeszcze odpowiedź.
        self.accept(&l);
        // Samo zamknięcie na Linuksie nie wystarcza, gdy to gniazdo ma jeszcze inny proces.
        self.poll.leave(std::os::fd::AsRawFd::as_raw_fd(&l));
        drop(l);
        self.left = 0;
        for fd in 0..self.conns.len() {
            if let Some(c) = self.conns[fd].take() {
                self.turn(c, fd as c_int);
            }
        }
        self.settle();
    }
    // Połączenia bez zaczętego żądania i te, których klient sekundę po ostatniej odpowiedzi sam nie zamknął.
    fn close_idle(&mut self) {
        for x in self.conns.iter_mut() {
            let done = |c: &Conn| c.out.is_empty() && if c.bye { self.now.saturating_duration_since(c.seen) >= PAUSE } else { c.inp.is_empty() };
            if x.as_ref().is_some_and(|c| done(c)) {
                *x = None;
                self.open -= 1;
            }
        }
    }

    // Czy trwa praca w tle albo ktoś czeka na odpowiedź. Gdy serwer już odpowiedział i czeka tylko, aż klient zamknie
    // połączenie, nie ma czego kończyć.
    fn owes(&self) -> bool {
        let answered = self.conns.iter().flatten().filter(|c| c.bye && c.out.is_empty()).count();
        matches!(self.job, Job::Parked(_)) || self.open > answered
    }

    // Jedno wywołanie pracy w tle, gdy przyszła na nie pora. Jest jak jedno żądanie: ma ten sam limit czasu, czekając na
    // sieć oddaje wątek, a błąd kończy tylko je. Następne rusza po przerwie, więc dwa nigdy nie trwają naraz.
    fn background(&mut self) {
        let began = match &self.job {
            Job::Rest(at) if *at <= self.now => self.now,
            Job::Blocked(want, began) if !self.crew.is_some_and(|c| c.held(want)) || request_end(*began).is_some_and(|t| t <= self.now) => *began,
            _ => return,
        };
        // Tak jak w `answer`: dopóki jakieś żądanie czeka na sieć, zapisy czekają w transakcji, więc gdy praca w tle
        // trafi na dane, które tamto trzyma, można ją cofnąć. Po innym kłopocie też idzie od nowa, ale osobno.
        let busy = self.crew.is_some_and(|c| c.busy());
        for group in [Group::May, Group::No].into_iter().skip(!busy as usize) {
            GROUP.set(group);
            self.log = out_waiting();
            let got = match self.work(began) {
                crew::Ran::Parked(t) => return self.job = Job::Parked(t),
                crew::Ran::Done(got) => got,
            };
            let open = GROUP.get() == Group::Open;
            if let Ok(Ok(_)) = got {
                if !open || group_end(true) {
                    return self.rest(got);
                }
            } else if let Some(want) = self.crew.and_then(|c| c.want()) {
                if open {
                    self.undo();
                }
                return self.job = Job::Blocked(want, began);
            } else if !open && !self.crew.is_some_and(|c| c.broken()) {
                return self.rest(got);
            }
            self.undo();
        }
    }
    fn work(&mut self, began: std::time::Instant) -> crew::Ran {
        let limit = request_end(began);
        if limit.is_some() {
            UNTIL.set(limit);
            if let Err(e) = request_in_time() {
                return crew::Ran::Done(Ok(Err(e)));
            }
            limits::busy(true);
        }
        let ran = match self.crew {
            Some(c) => c.run(self.work, V::Unit),
            None => {
                tcp::over(crew::me());
                crew::Ran::Done(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| apply(self.work, V::Unit))))
            }
        };
        if limit.is_some() {
            limits::busy(false);
        }
        self.tick();
        ran
    }
    // Koniec jednego wywołania. Błąd widać tylko w logu, bo nikt na tę pracę nie czeka.
    fn rest(&mut self, got: std::thread::Result<R>) {
        TOO_LONG.set(false);
        if let Ok(Err(e)) = got {
            say_error(&e, &Hidden::default());
        }
        self.job = if self.stopping { Job::Off } else { Job::Rest(self.now + PAUSE) };
    }
    // Ile ms pętla może czekać na zdarzenia, gdy poza pracą w tle mogłaby czekać `ms`.
    fn job_ms(&self, ms: i64, now: std::time::Instant) -> i64 {
        let at = match &self.job {
            Job::Rest(at) => *at,
            Job::Blocked(_, began) => request_end(*began).map_or(now + PAUSE, |t| t.min(now + PAUSE)),
            Job::Off | Job::Parked(_) => return ms,
        };
        let left = at.saturating_duration_since(now).as_micros().div_ceil(1000) as i64;
        if ms < 0 { left } else { ms.min(left) }
    }

    // Czas i nagłówek Date.
    fn tick(&mut self) {
        self.now = std::time::Instant::now();
        let sec = unsafe { time(std::ptr::null_mut()) };
        if sec != self.sec {
            self.sec = sec;
            self.date = http_date(sec);
        }
    }

    fn accept(&mut self, l: &std::net::TcpListener) {
        use std::os::fd::AsRawFd;
        const ENFILE: i32 = 23;
        const EMFILE: i32 = 24;
        // Gdy procesów jest kilka, resztę połączeń biorą te, które mają akurat mniej pracy.
        for _ in 0..if processes::split() && !self.stopping { 1 } else { 64 } {
            match l.accept() {
                Ok((c, _)) => {
                    let c = if self.crew.is_some() { crew::make_room(c) } else { c };
                    let fd = c.as_raw_fd();
                    let _ = c.set_nodelay(true);
                    if c.set_nonblocking(true).is_err() || !self.poll.watch(fd, false, true) {
                        continue;
                    }
                    if self.conns.len() <= fd as usize {
                        self.conns.resize_with(fd as usize + 1, || None);
                    }
                    let (seen, no) = (self.now, false);
                    let c = Conn { c, inp: vec![], need: 0, chunks: Chunks::default(), out: vec![], sent: 0, full: no, seen, asked: no, bye: no, began: None };
                    self.conns[fd as usize] = Some(Box::new(c));
                    self.open += 1;
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return,
                // Limit otwartych plików: ustępuje połączenie, na którym najdłużej nic się nie działo.
                Err(e) if matches!(e.raw_os_error(), Some(ENFILE | EMFILE)) => {
                    let old = self.conns.iter_mut().filter(|c| c.is_some()).min_by_key(|c| c.as_ref().map(|c| c.seen));
                    match old {
                        Some(c) => {
                            *c = None;
                            self.open -= 1;
                        }
                        None => return std::thread::sleep(std::time::Duration::from_millis(50)),
                    }
                }
                // Klient zdążył się rozłączyć.
                Err(e) if e.kind() == std::io::ErrorKind::ConnectionAborted => {}
                // Inny błąd może trwać dłużej, a bez przerwy powtarzanie zajęłoby cały procesor.
                Err(_) => return std::thread::sleep(std::time::Duration::from_millis(1)),
            }
        }
    }

    // Zamyka połączenia, na których za długo nic się nie dzieje.
    fn sweep(&mut self, now: std::time::Instant) {
        for x in self.conns.iter_mut() {
            let Some(c) = x else { continue };
            let busy = c.bye || !c.inp.is_empty() || !c.out.is_empty();
            if now.saturating_duration_since(c.seen).as_secs() >= if busy { HTTP_STUCK } else { HTTP_IDLE } {
                *x = None;
                self.open -= 1;
            }
        }
    }

    // Połączenie ma dane albo miejsce na zapis.
    fn turn(&mut self, mut c: Box<Conn>, fd: c_int) {
        use std::io::{ErrorKind, Read};
        if c.full {
            match c.push(self.now) {
                Some(true) => c.out = vec![],
                more => return self.back(c, fd, more.is_some()),
            }
            c.full = false;
            if !self.poll.watch(fd, false, false) {
                return self.back(c, fd, false);
            }
            if c.bye {
                let open = c.over();
                return self.back(c, fd, open);
            }
            // Żądania, które przyszły, zanim wyszła odpowiedź.
            let b = std::mem::take(&mut c.inp);
            return self.requests(c, fd, b.into());
        }
        let mut buf = std::mem::take(&mut self.buf);
        match c.c.read(&mut buf) {
            Ok(0) => self.back(c, fd, false),
            // Po ostatniej odpowiedzi: do kosza.
            Ok(_) if c.bye => self.back(c, fd, true),
            Ok(n) => {
                c.seen = self.now;
                if c.inp.is_empty() {
                    self.requests(c, fd, buf[..n].into());
                } else {
                    c.inp.extend_from_slice(&buf[..n]);
                    if c.inp.len() < c.need {
                        self.back(c, fd, true);
                    } else {
                        let b = std::mem::take(&mut c.inp);
                        self.requests(c, fd, b.into());
                    }
                }
            }
            Err(e) => self.back(c, fd, matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted)),
        }
        self.buf = buf;
    }

    // Żądania, które mają już odpowiedź z sieci, a potem te, które czekały na ich koniec.
    fn go_on(&mut self, crew: &'static crew::Crew) {
        crew.turn();
        // Żądanie, które zaraz znowu będzie gotowe, poczeka na następny obrót, po nowych zdarzeniach. Każde schodzi z
        // kolejki tuż przed wznowieniem, bo te przed nim mogą je w tym czasie jeszcze raz obudzić.
        for _ in 0..crew.ready() {
            let Some(t) = crew.next() else { break };
            self.resume(crew, t);
        }
        if crew.freed() {
            self.left = 0;
            for (want, h) in std::mem::take(&mut self.blocked) {
                let until = h.c.began.and_then(request_end);
                if crew.held(&want) && until.is_none_or(|t| t > std::time::Instant::now()) {
                    crew.remind(until);
                    self.blocked.push((want, h));
                } else if self.poll.watch(h.fd, false, true) {
                    let Held { mut c, fd, b, asked } = h;
                    (c.asked, c.seen) = (asked, self.now);
                    if c.out.is_empty() {
                        self.requests(c, fd, b.into());
                    } else {
                        // Klient nie odebrał jeszcze poprzednich odpowiedzi.
                        (c.inp, c.full) = (b, true);
                        self.send(c, fd);
                    }
                } else {
                    self.open -= 1;
                }
            }
            self.settle();
        }
    }
    fn resume(&mut self, crew: &'static crew::Crew, t: usize) {
        GROUP.set(Group::No);
        let limited = crew.until(t).is_some();
        if limited {
            limits::busy(true);
        }
        let ran = crew.resume(t);
        if limited {
            limits::busy(false);
        }
        let crew::Ran::Done(got) = ran else { return };
        if matches!(self.job, Job::Parked(j) if j == t) {
            self.tick();
            return self.rest(got);
        }
        let Some(Parked { mut c, fd, req, rest, start }) = self.parked.remove(&t) else { return };
        let Got::Whole(r, _) = http_parse(&req, self.raw, &mut Chunks::default()) else { return };
        self.out.clear();
        let got = got.and_then(|res| {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut json = std::mem::take(&mut self.json);
                json.clear();
                let code = self.result(res?, &r, &mut json);
                self.json = json;
                code
            }))
        });
        self.tick();
        let code = self.code(got, &r, 0);
        log(&r, code, start.elapsed());
        c.out.append(&mut self.out);
        (c.seen, c.bye) = (self.now, !r.keep || self.stopping);
        c.full = !c.bye && !rest.is_empty();
        c.inp = rest;
        if self.poll.watch(fd, false, true) {
            self.send(c, fd);
        } else {
            self.open -= 1;
        }
    }
    // Połączenie, którego żądanie jeszcze potrwa: odpowiedzi na wcześniejsze wychodzą od razu.
    fn leave(&mut self, c: &mut Conn, fd: c_int) {
        c.asked = false;
        c.out = std::mem::take(&mut self.out);
        let _ = c.push(self.now);
        self.poll.leave(fd);
    }

    // Połączenie wraca na swoje miejsce albo się zamyka.
    fn back(&mut self, c: Box<Conn>, fd: c_int, open: bool) {
        if open {
            self.conns[fd as usize] = Some(c);
        } else {
            self.open -= 1;
        }
    }

    // Odpowiada na żądania z `b` i zostawia w połączeniu początek niepełnego.
    fn requests(&mut self, mut c: Box<Conn>, fd: c_int, b: std::borrow::Cow<[u8]>) {
        let (mut at, mut enough, asked) = (0, false, c.asked);
        // Dotyczy tylko żądania, od którego zaczyna się `b`.
        let mut chunks = std::mem::take(&mut c.chunks);
        self.out.clear();
        while at < b.len() && !c.bye && !enough {
            match http_parse(&b[at..], self.raw, &mut chunks) {
                Got::Part(need, ask) => {
                    c.chunks = chunks;
                    if ask && !c.asked {
                        c.asked = true;
                        self.out.extend_from_slice(b"HTTP/1.1 100 Continue\r\n\r\n");
                    }
                    c.need = need;
                    break;
                }
                Got::Bad(code) => {
                    self.reply(code, "", "", b"", None);
                    OUT.with(|o| writeln!(o.borrow_mut(), "{}", t!("bad request → {}", "niepoprawne żądanie → {}", code)));
                    c.bye = true;
                }
                // Od nowa idzie zawsze całe `b`, a przed tym żądaniem mogło być takie, które coś już wysłało.
                Got::Whole(..) if at > 0 && GROUP.get() != Group::Open && self.crew.is_some_and(|c| c.busy()) => {
                    enough = true;
                }
                Got::Whole(r, n) => {
                    // Wspólny zapis otwiera tylko pierwsze żądanie z `b`, żeby od nowa szło zawsze całe `b`.
                    let start = c.began.take().unwrap_or_else(std::time::Instant::now);
                    let did = self.answer(&r, start, at == 0, self.left > 0 || n < b.len());
                    if let Did::Again = did {
                        c.began = (at == 0).then_some(start);
                        self.held.push(Held { c, fd, b: b.to_vec(), asked });
                        return self.redo();
                    }
                    if let Did::Blocked(want) = did {
                        c.began = (at == 0).then_some(start);
                        if GROUP.get() == Group::Open {
                            if self.crew.is_some_and(|c| c.wrote()) && self.held.is_empty() && at == 0 {
                                self.undo();
                            } else if self.crew.is_some_and(|c| c.wrote()) || !group_end(true) {
                                self.held.push(Held { c, fd, b: b.to_vec(), asked });
                                return self.redo();
                            }
                        }
                        c.began = Some(start);
                        if let Some(crew) = self.crew {
                            crew.remind(request_end(start));
                        }
                        self.release();
                        let asked = c.asked;
                        self.leave(&mut c, fd);
                        return self.blocked.push((want, Held { c, fd, b: b[at..].to_vec(), asked }));
                    }
                    // Żądanie zatwierdziło wspólny zapis w połowie, bo coś wysyła.
                    if GROUP.get() != Group::Open {
                        self.release();
                    }
                    if let Did::Parked(t) = did {
                        self.leave(&mut c, fd);
                        let (req, rest) = (b[at..at + n].to_vec(), b[at + n..].to_vec());
                        self.parked.insert(t, Parked { c, fd, req, rest, start });
                        return;
                    }
                    at += n;
                    c.asked = false;
                    c.bye = !r.keep || self.stopping;
                    enough = self.out.len() > HTTP_BATCH || self.late();
                }
            }
        }
        // Po ostatniej odpowiedzi reszta żądań przepada.
        c.full = enough && !c.bye && at < b.len();
        // Początek żądania wraca do połączenia bez kopiowania: przy dużej treści w małych kawałkach kopia po każdym z nich
        // zajęłaby cały rdzeń. Nic jeszcze nie odpowiedziało, więc nie ma też na co czekać we wspólnym zapisie.
        if at == 0 && !c.bye && *b != *b"\r\n" {
            c.inp = b.into_owned();
            c.out = std::mem::take(&mut self.out);
            return self.send(c, fd);
        }
        // Sam pusty wiersz to jeszcze nie początek żądania, więc nie skraca czasu czekania na nie.
        c.inp = if b[at..] == *b"\r\n" { vec![] } else { b[at..].to_vec() };
        if GROUP.get() != Group::Open {
            c.out = std::mem::take(&mut self.out);
            return self.send(c, fd);
        }
        c.out = self.out.to_vec();
        self.held.push(Held { c, fd, b: b.to_vec(), asked });
        if enough {
            self.settle();
        }
    }

    // Wysyła odpowiedzi. Gdy system nie przyjmie wszystkich albo zostały jeszcze żądania, dalszy ciąg nastąpi, kiedy
    // będzie miejsce na zapis.
    fn send(&mut self, mut c: Box<Conn>, fd: c_int) {
        let open = match c.push(self.now) {
            None => false,
            Some(true) if c.bye => c.over(),
            Some(true) if !c.full => true,
            _ => {
                c.full = true;
                self.poll.watch(fd, true, false)
            }
        };
        // Pusty bufor wraca do wspólnego użytku.
        if c.out.is_empty() {
            let out = std::mem::take(&mut c.out);
            if out.capacity() > self.out.capacity() && out.capacity() <= 1 << 20 {
                self.out = out;
            }
        }
        self.back(c, fd, open);
    }

    fn late(&self) -> bool {
        GROUP.get() == Group::Open && self.since.elapsed() > HTTP_HOLD
    }

    // Zatwierdza wspólny zapis i wysyła odpowiedzi, które na to czekały.
    fn settle(&mut self) {
        if GROUP.get() != Group::Open {
            return;
        }
        if !group_end(true) {
            return self.redo();
        }
        self.release();
    }
    // Wysyła odpowiedzi, które czekały na wspólny zapis. W `out` może być już część następnej.
    fn release(&mut self) {
        if !self.held.is_empty() {
            let out = std::mem::take(&mut self.out);
            for h in std::mem::take(&mut self.held) {
                self.send(h.c, h.fd);
            }
            self.out = out;
        }
    }

    // Cofa wspólny zapis razem z tym, co od jego początku doszło do logu.
    fn undo(&mut self) {
        group_end(false);
        OUT.with(|o| o.borrow_mut().truncate(self.log));
    }

    // Kłopot we wspólnym zapisie: te same żądania od nowa, każde osobno, i przez sekundę bez wspólnego zapisu.
    fn redo(&mut self) {
        self.undo();
        self.alone = self.now + std::time::Duration::from_secs(1);
        self.single = true;
        for Held { mut c, fd, b, asked } in std::mem::take(&mut self.held) {
            (c.asked, c.bye, c.chunks) = (asked, false, Chunks::default());
            self.requests(c, fd, b.into());
        }
        self.single = false;
    }

    // Odpowiedź na jedno żądanie i wiersz w logu. W logu nie ma części adresu po `?`: bywają tam hasła i kody.
    // Panika (błąd w runtime albo w kompilatorze) kończy tylko to żądanie kodem 500, chyba że program
    // zbudowano z --panic-abort. `first` i `more`: pierwsze żądanie z tych, które przyszły razem, i czy są następne.
    // `began`: kiedy żądanie zaczęło się po raz pierwszy.
    fn answer(&mut self, r: &HttpReq, began: std::time::Instant, first: bool, more: bool) -> Did {
        let start = std::time::Instant::now();
        let had = self.out.len();
        if GROUP.get() != Group::Open {
            // Dopóki inne żądanie czeka na sieć, także jedno żądanie pisze we wspólnej transakcji: gdy trafi na dane,
            // które tamto trzyma, można je cofnąć i zacząć od nowa.
            let busy = self.crew.is_some_and(|c| c.busy());
            let share = first && !self.single && (busy || more && self.now >= self.alone);
            GROUP.set(if share { Group::May } else { Group::No });
            (self.since, self.log) = (start, out_waiting());
        }
        let limit = request_end(began);
        if limit.is_some() {
            UNTIL.set(limit);
            limits::busy(true);
        }
        let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            request_in_time()?;
            self.respond(r)
        }));
        if limit.is_some() {
            limits::busy(false);
        }
        // Program mógł liczyć długo, a `sweep` porównuje z tym czasem ostatni ruch na połączeniu.
        self.tick();
        let got = match got {
            Ok(Ok(Ok(code))) => Ok(Ok(code)),
            Ok(Ok(Err(t))) => return Did::Parked(t),
            Ok(Err(e)) => Ok(Err(e)),
            Err(p) => Err(p),
        };
        if let Some(c) = self.crew.filter(|_| !matches!(got, Ok(Ok(_)))) {
            if let Some(w) = c.want() {
                return Did::Blocked(w);
            }
            if c.broken() {
                return Did::Again;
            }
        }
        if GROUP.get() == Group::Open && !matches!(got, Ok(Ok(_))) {
            return Did::Again;
        }
        let code = self.code(got, r, had);
        let took = start.elapsed();
        if took > HTTP_HOLD && !self.held.is_empty() {
            // Gotowe odpowiedzi czekały na wolne żądanie. Takich może być więcej.
            self.alone = self.now + std::time::Duration::from_secs(1);
        }
        log(r, code, began.elapsed());
        Did::Reply
    }
    // Kod odpowiedzi, która jest już w `out`, a po błędzie programu: 500 (po limicie czasu 503) zamiast tego, co w `out` jest od `had`.
    fn code(&mut self, got: std::thread::Result<Result<u16, Ctl>>, r: &HttpReq, had: usize) -> u16 {
        let e = match got {
            Ok(Ok(code)) => return code,
            Ok(Err(e)) => Some(e),
            Err(_) => None,
        };
        if let Some(e) = e {
            say_error(&e, &self.hidden(r));
        }
        self.out.truncate(had);
        if TOO_LONG.take() {
            return self.reply(503, "", TEXT, tr("The request took too long.", "Żądanie trwało za długo.").as_bytes(), Some(r));
        }
        self.reply(500, "", TEXT, tr("Program error.", "Błąd programu.").as_bytes(), Some(r))
    }

    // Nagłówki i ciasteczka, które program czyta. Tylko one mogą trafić do opisu błędu.
    fn hidden(&self, r: &HttpReq) -> Hidden {
        let mut h = Hidden::default();
        let Ty::Rec(_, fs) = &*self.req else { return h };
        for (k, t) in fs.iter() {
            let find: &dyn Fn(&str) -> Option<String> = match *k {
                "headers" => &|k| r.header(k),
                "cookies" => &|k| r.cookie(k),
                _ => continue,
            };
            let Some((n, fs)) = record_of(t) else { continue };
            h.types.push(n);
            for v in fs.iter().filter_map(|(k, _)| find(k)) {
                // W `Authorization: Bearer klucz` program używa samego klucza.
                h.texts.extend(v.split_once(' ').map(|(_, key)| key.trim().into()));
                h.texts.push(v);
            }
        }
        h.texts.retain(|t| !t.is_empty());
        h.texts.sort_by_key(|t| std::cmp::Reverse(t.len()));
        h
    }

    // Err: żądanie czeka na sieć w zadaniu o tym numerze.
    fn respond(&mut self, r: &HttpReq) -> Result<Result<u16, usize>, Ctl> {
        let method = match r.method {
            "GET" | "HEAD" => "Get",
            "POST" => "Post",
            "PUT" => "Put",
            "PATCH" => "Patch",
            "DELETE" => "Delete",
            // Przeglądarka pyta tak o zgodę, zanim wyśle żądanie ze strony spod innego adresu.
            "OPTIONS" if self.site.cors.is_some() => {
                let more = "Access-Control-Allow-Methods: GET, POST, PUT, PATCH, DELETE\r\n\
                    Access-Control-Max-Age: 600\r\nAccess-Control-Allow-Headers: Content-Type";
                let more = format!("{}{}\r\n", more, self.reads);
                return Ok(Ok(self.reply(204, &more, "", b"", Some(r))));
            }
            _ => return Ok(Ok(self.reply(405, "Allow: GET, HEAD, POST, PUT, PATCH, DELETE\r\n", "", b"", Some(r)))),
        };
        if method != "Get" && r.foreign(self.site.cors) {
            let why = tr("This request comes from a page at another address. To let it in, set cors in sowa.toml.",
                "To żądanie przyszło ze strony spod innego adresu. Żeby ją wpuścić, ustaw cors w sowa.toml.");
            return Ok(Ok(self.reply(403, "", TEXT, why.as_bytes(), Some(r))));
        }
        if method == "Get" {
            if let Some((ctype, data)) = self.site.public.and_then(|p| p.file(r.path)) {
                return Ok(Ok(self.reply(200, "", ctype, &data, Some(r))));
            }
        }
        let mut json = std::mem::take(&mut self.json);
        json.clear();
        let code = self.program(method, r, &mut json);
        if json.capacity() <= 1 << 20 {
            self.json = json;
        }
        code
    }

    // Woła program.
    fn program(&mut self, method: &str, r: &HttpReq, json: &mut String) -> Result<Result<u16, usize>, Ctl> {
        let req = self.req.clone();
        let Ty::Rec(n, fs) = &*req else { return terr(tr("Request is not a record", "Request nie jest rekordem")) };
        let mut given = Vec::with_capacity(fs.len());
        for (k, t) in fs.iter() {
            given.push((*k, match *k {
                "method" => vsing(method),
                "path" => s(r.path),
                "query" => s(r.query),
                "body" => match &r.body {
                    Body::Text(x) => s(if method == "Get" { "" } else { x }),
                    Body::Raw(x) => V::Bytes(Rc::new(if method == "Get" { vec![] } else { x.to_vec() })),
                },
                "headers" => found(t, |k| r.header(k))?,
                "cookies" => found(t, |k| r.cookie(k))?,
                k => return terr(t!("the server does not know the field {}.{} (it has method, path, query, body, headers and cookies)",
                    "serwer nie zna pola {}.{} (są method, path, query, body, headers i cookies)", n, k)),
            }));
        }
        let v = V::Rec(Rc::new(Obj { n, f: build(n, fs, given)? }));
        let res = match self.crew {
            None => {
                tcp::over(crew::me());
                apply(self.handler, v)
            }
            Some(c) => match c.run(self.handler, v) {
                crew::Ran::Done(r) => r.unwrap_or_else(|p| std::panic::resume_unwind(p)),
                crew::Ran::Parked(t) => return Ok(Err(t)),
            },
        };
        self.result(res?, r, json).map(Ok)
    }
    // Odpowiedź z wyniku programu. O rodzaju treści decyduje jej typ: Html to strona, String to zwykły tekst, więc znaczniki
    // z danych nie zadziałają w przeglądarce, a pozostałe wartości wychodzą jako JSON.
    fn result(&mut self, res: V, r: &HttpReq, json: &mut String) -> Result<u16, Ctl> {
        let code = match &res {
            V::Var(o) => RESPONSES.iter().find(|(v, _)| *v == own_name(o.n)).map(|(_, code)| (o, *code)),
            _ => None,
        };
        let Some((o, code)) = code else { return terr(t!("the server does not know the response {}", "serwer nie zna odpowiedzi {}", show(&res))) };
        let mut more = String::new();
        r.set_cookies(o, &mut more)?;
        if code == 303 {
            let to = o.get("to").map(disp).unwrap_or_default();
            // Przeglądarka czyta `\` jak `/`, a adres po `//` to inna strona, choć wygląda jak ścieżka w tej aplikacji.
            if let [b'/' | b'\\', b'/' | b'\\', ..] = to.as_bytes() {
                return terr(t!("the redirect to {} would leave this site; start a full address with https://",
                    "przekierowanie na {} prowadzi na inną stronę; pełny adres zacznij od https://", js_quote(&no_query(&to))));
            }
            // Znaki, które w nagłówku są niedozwolone, w tym koniec wiersza, idą jako %XX.
            more.push_str("Location: ");
            pct_into(&mut more, &to, |b| matches!(b, b'!'..=b'~'));
            more.push_str("\r\n");
        }
        if code == 401 {
            more.push_str("WWW-Authenticate: Bearer\r\n");
        }
        if let (405, Some(V::List(all))) = (code, o.get("allow")) {
            let names = all.iter().map(|m| match disp(m).to_ascii_uppercase() {
                m if m == "GET" => "GET, HEAD".into(),
                m => m,
            });
            let _ = write!(more, "Allow: {}\r\n", names.collect::<Vec<String>>().join(", "));
        }
        Ok(match o.get("body").filter(|_| code != 303) {
            None => self.reply(code, &more, "", b"", Some(r)),
            Some(V::Html(h)) => self.reply(code, &more, HTML, h.as_bytes(), Some(r)),
            Some(V::Str(t)) => self.reply(code, &more, TEXT, t.as_bytes(), Some(r)),
            Some(V::Rec(f)) if f.n == "File" => {
                let f = out_file(f)?;
                let _ = write!(more, "X-Content-Type-Options: nosniff\r\nContent-Disposition: {}; ", if f.shown { "inline" } else { "attachment" });
                // Obok nazwy z %XX idzie prosta, dla programów, które tej pierwszej nie znają.
                let simple = |c: char| if plain_name(c.encode_utf8(&mut [0; 4])) { c } else { '_' };
                let _ = write!(more, "filename=\"{}\"", f.name.chars().map(simple).collect::<String>());
                if !plain_name(&f.name) {
                    let _ = write!(more, "; {}", coded_name(&f.name));
                }
                more.push_str("\r\n");
                self.reply(code, &more, f.ctype, &f.content, Some(r))
            }
            Some(v) => {
                json_into(json, v)?;
                self.reply(code, &more, JSON, json.as_bytes(), Some(r))
            }
        })
    }

    // Dopisuje odpowiedź do `out`. Bez żądania (było niepoprawne) połączenie się po niej kończy.
    fn reply(&mut self, code: u16, more: &str, ctype: &str, body: &[u8], r: Option<&HttpReq>) -> u16 {
        use std::io::Write;
        let o = &mut self.out;
        let _ = write!(o, "HTTP/1.1 {} {}\r\n{}{}{}", code, http_reason(code), self.date, self.cors, more);
        if !ctype.is_empty() {
            let _ = write!(o, "Content-Type: {}\r\n", ctype);
        }
        if code != 204 {
            let _ = write!(o, "Content-Length: {}\r\n", body.len());
        }
        o.extend_from_slice(match r {
            Some(r) if r.keep && r.v11 && !self.stopping => b"\r\n",
            Some(r) if r.keep && !self.stopping => b"Connection: keep-alive\r\n\r\n",
            _ => b"Connection: close\r\n\r\n",
        });
        if code != 204 && r.is_none_or(|r| r.method != "HEAD") {
            o.extend_from_slice(body);
        }
        code
    }
}

// Rekord, do którego prowadzi typ.
#[cfg(not(sowa_mini))]
fn record_of(t: &T) -> Option<(&'static str, &Fields)> {
    match &**t {
        Ty::Ref(n, t) => record_of(known(n, t).ok()?),
        Ty::Named(_, t) => record_of(t),
        Ty::Rec(n, fs) => Some((n, fs)),
        _ => None,
    }
}
// Request.headers albo Request.cookies: rekord z tym, co znajdzie `find`. Reszta pól to NoField.
#[cfg(not(sowa_mini))]
fn found(t: &T, find: impl Fn(&str) -> Option<String>) -> R {
    let Some((n, fs)) = record_of(t) else { return terr(t!("{} is not a record", "{} nie jest rekordem", tname(t))) };
    Ok(V::Rec(Rc::new(Obj { n, f: fs.iter().map(|(k, _)| (*k, find(k).map_or_else(|| vsing(NO_FIELD), |x| s(&x)))).collect() })))
}

// Błąd programu, który kończy tylko jedno żądanie albo jedno wywołanie pracy w tle.
#[cfg(not(sowa_mini))]
fn say_error(e: &Ctl, hidden: &Hidden) {
    out_flush();
    eprintln!("{}{}", if e.0.trace.is_some() { "" } else { "[sowa] " }, report(e, hidden));
}

// `log = false` w sowa.toml.
#[cfg(not(sowa_mini))]
pub static QUIET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

// Wiersz w logu serwera.
#[cfg(not(sowa_mini))]
fn log(r: &HttpReq, code: u16, took: std::time::Duration) {
    if QUIET.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let t = (took.as_micros() + 50) / 100;
    OUT.with(|o| {
        let mut o = o.borrow_mut();
        o.push_str(r.method);
        o.push(' ');
        if r.path.is_ascii() {
            o.push_str(r.path);
        } else {
            // Znaki sterujące spoza ASCII niektóre terminale wykonują jak polecenia.
            o.extend(r.path.chars().map(|c| if c.is_control() { '\u{fffd}' } else { c }));
        }
        let _ = writeln!(o, " → {} ({}.{} ms)", code, t / 10, t % 10);
    });
}

// Nagłówek Date z sekund od 1970 roku, np. „Date: Mon, 28 Dec 2026 01:16:00 GMT”.
fn http_date(t: i64) -> String {
    unsafe extern "C" {
        fn gmtime_r(t: *const i64, tm: *mut Tm) -> *mut Tm;
    }
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mut m: Tm = unsafe { std::mem::zeroed() };
    unsafe { gmtime_r(&t, &mut m) };
    let (day, month) = (DAYS[m.wday as usize % 7], MONTHS[m.mon as usize % 12]);
    format!("Date: {}, {:02} {} {} {:02}:{:02}:{:02} GMT\r\n", day, m.mday, month, m.year + 1900, m.hour, m.min, m.sec)
}

// Każde połączenie to otwarty plik, a system pozwala programowi na 256 (macOS) albo 1024 (Linux), dopóki
// ten sam nie poprosi o więcej.
#[cfg(not(sowa_mini))]
fn more_files() {
    unsafe extern "C" {
        fn getrlimit(what: c_int, l: *mut [u64; 2]) -> c_int;
        fn setrlimit(what: c_int, l: *const [u64; 2]) -> c_int;
    }
    const NOFILE: c_int = if cfg!(target_os = "linux") { 7 } else { 8 };
    let mut l = [0; 2];
    unsafe {
        if getrlimit(NOFILE, &mut l) == 0 && l[0] < l[1].min(10240) {
            l[0] = l[1].min(10240);
            setrlimit(NOFILE, &l);
        }
    }
}

// SIGINT i SIGTERM zatrzymują serwer dopiero wtedy, gdy skończy to, co zaczął. Sygnał może trafić do dowolnego wątku i
// w dowolnej chwili, więc jego obsługa tylko budzi pętlę serwera przez potok. Drugi sygnał działa już jak zwykle, czyli
// kończy program od razu. Sygnał, który ktoś kazał pominąć (np. `nohup`), dalej jest pomijany.
#[cfg(not(sowa_mini))]
mod quiet {
    use super::*;
    use core::sync::atomic::{AtomicI32, Ordering::SeqCst};
    use std::os::fd::IntoRawFd;
    unsafe extern "C" {
        fn signal(sig: c_int, on: usize) -> usize;
        fn raise(sig: c_int) -> c_int;
        fn write(fd: c_int, from: *const std::ffi::c_void, n: usize) -> isize;
    }
    const ENDS: [c_int; 2] = [2, 15];
    // Tym sygnałem proces nadrzędny zatrzymuje pozostałe (`processes`): SIGUSR1.
    pub const STOP: c_int = if cfg!(target_os = "macos") { 30 } else { 10 };
    const USUAL: usize = 0;
    const IGNORED: usize = 1;
    static PIPE: AtomicI32 = AtomicI32::new(-1);
    static WHICH: AtomicI32 = AtomicI32::new(0);

    // Ctrl+C i systemd dają sygnał wszystkim procesom naraz. Jeden z kilku słucha więc tylko nadrzędnego, bo inaczej
    // dostałby dwa i skończył od razu.
    extern "C" fn on_shared(_: c_int) {}
    extern "C" fn on_stop(sig: c_int) {
        WHICH.store(sig, SeqCst);
        // SAFETY: w obsłudze sygnału wolno wołać write.
        unsafe { write(PIPE.load(SeqCst), b"!".as_ptr().cast(), 1) };
    }
    extern "C" fn on_end(sig: c_int) {
        WHICH.store(sig, SeqCst);
        // SAFETY: w obsłudze sygnału wolno wołać signal i write.
        unsafe {
            for s in ENDS {
                if signal(s, USUAL) == IGNORED {
                    signal(s, IGNORED);
                }
            }
            write(PIPE.load(SeqCst), b"!".as_ptr().cast(), 1);
        }
    }
    // Deskryptor, na którym będzie co czytać po sygnale. None: sygnał kończy program od razu, jak dotąd.
    pub fn start(poll: &Poll) -> Option<c_int> {
        let (read, write) = std::io::pipe().ok()?;
        // Oba końce są otwarte do końca programu.
        let read = read.into_raw_fd();
        if !poll.watch(read, false, true) {
            return None;
        }
        PIPE.store(write.into_raw_fd(), SeqCst);
        let mut on: extern "C" fn(c_int) = on_end;
        if processes::split() {
            on = on_shared;
            // SAFETY: on_stop woła tylko to, co wolno w obsłudze sygnału.
            unsafe { signal(STOP, on_stop as extern "C" fn(c_int) as usize) };
        }
        for s in ENDS {
            // SAFETY: on_end woła tylko to, co wolno w obsłudze sygnału, a on_shared nic.
            unsafe {
                if signal(s, on as usize) == IGNORED {
                    signal(s, IGNORED);
                }
            }
        }
        Some(read)
    }
    // Kończy program tak, jak zrobiłby to sam sygnał, więc kod wyjścia jest ten sam co bez obsługi.
    pub fn end() -> ! {
        out_flush();
        let sig = WHICH.load(SeqCst);
        // SAFETY: bez wskaźników.
        unsafe { raise(sig) };
        // Pierwszy proces w kontenerze takiego sygnału nie dostaje, a jeden z kilku ma na STOP własną obsługę.
        std::process::exit(128 + sig)
    }
}

// `work`: praca w tle albo V::Unit.
#[cfg(not(sowa_mini))]
pub(super) fn serve(site: Site, handler: &V, work: &V) -> R {
    use std::os::fd::AsRawFd;
    let listen = site.listen;
    let bad = |e: std::io::Error| terr(t!("Server: cannot listen on {}: {}", "Server: nie da się słuchać na {}: {}", listen, e));
    // Kolejny proces słucha tam, gdzie pierwszy.
    let given = processes::listener();
    let first = given.is_none();
    let (l, poll) = match (given.map_or_else(|| std::net::TcpListener::bind(listen), Ok), Poll::new()) {
        (Ok(l), Ok(p)) => (l, p),
        (Err(e), _) | (_, Err(e)) => return bad(e),
    };
    let fd = l.as_raw_fd();
    if l.set_nonblocking(true).is_err() || !(if processes::split() { poll.listen(fd) } else { poll.watch(fd, false, true) }) {
        return bad(std::io::Error::last_os_error());
    }
    more_files();
    if first {
        let host = listen.rsplit_once(':').map(|(h, _)| h).unwrap_or("");
        let host = if host == "0.0.0.0" || host.is_empty() { "localhost" } else { host };
        out_write(&t!("Sowa: server at http://{}:{}\n", "Sowa: serwer na http://{}:{}\n", host, l.local_addr().map(|a| a.port()).unwrap_or(0)));
        out_flush();
        processes::share(&l);
    }
    // Program z własnym rekordem Request dostaje go zamiast wbudowanego HttpRequest.
    let own = lookup("Request").ok().filter(|t| matches!(**t, Ty::Rec(..)));
    let req = match own {
        Some(t) => t,
        None => lookup("HttpRequest")?,
    };
    let (mut reads, mut raw) = (String::new(), false);
    if let Ty::Rec(_, fs) = &*req {
        if let Some((_, t)) = fs.iter().find(|(k, _)| *k == "body") {
            raw = matches!(**t, Ty::Prim(P::Bytes)) || matches!(*target(t)?, Ty::Prim(P::Bytes));
        }
        let headers = fs.iter().find(|(k, _)| *k == "headers").and_then(|(_, t)| record_of(t));
        for (k, _) in headers.map(|r| r.1).into_iter().flatten() {
            reads = reads + ", " + &k.replace('_', "-");
        }
    }
    SERVING.set(true);
    // Połączenie, którego program używał przed `serve`, dostaną żądania.
    tcp::over(crew::me());
    let crew = crew::start(site.late, poll.fd);
    #[cfg(sowa_back)]
    par::back::serving();
    let now = std::time::Instant::now();
    let bell = quiet::start(&poll).unwrap_or(-1);
    let mut srv = Srv {
        site,
        handler,
        work,
        // Dwa wywołania nie trwają naraz także wtedy, gdy procesów jest kilka.
        job: if matches!(work, V::Unit) || processes::number() != 0 { Job::Off } else { Job::Rest(now) },
        bell,
        stopping: false,
        req,
        raw,
        poll,
        conns: vec![],
        open: 0,
        now,
        swept: now,
        buf: vec![0; 64 << 10],
        out: vec![],
        json: String::new(),
        sec: -1,
        date: String::new(),
        reads,
        cors: site.cors.map(|a| format!("Access-Control-Allow-Origin: {}\r\n", a)).unwrap_or_default(),
        held: vec![],
        since: now,
        log: 0,
        alone: now,
        left: 0,
        single: false,
        crew,
        parked: Default::default(),
        blocked: vec![],
    };
    srv.run(l);
    quiet::end()
}

// Kilka procesów serwera (`processes` w sowa.toml), każdy na swoim rdzeniu.
//
// Proces nadrzędny rozdziela je, zanim program zacznie wątki i otworzy cokolwiek, a potem tylko ich pilnuje. Każdy
// wykonuje całe main, więc ma własne połączenia z bazą. Pierwszy dochodzi do `serve`, zajmuje adres i oddaje gniazdo
// nadrzędnemu, a dopiero wtedy ruszają pozostałe i słuchają na tym samym gnieździe. Dzięki temu to, co main robi przed
// `serve`, pierwszy raz dzieje się w jednym procesie, a program, który tym razem nie doszedł do `serve`, robi to raz.
//
// Program na macOS, który dzieli się, gdy ma już wątki, pada potem w bibliotekach systemu: woła je libcurl. Dlatego
// `sowa run` zostaje przy jednym procesie, bo kompilator ma wtedy wątki.
//
// Koniec jednego procesu kończy wszystkie, z jego kodem, tak jak w programie z jednym.
#[cfg(not(any(sowa_mini, target_family = "wasm")))]
pub(super) mod processes {
    use super::*;
    use core::ffi::c_void;
    use std::os::fd::{AsRawFd, FromRawFd, IntoRawFd, OwnedFd};
    use std::os::unix::net::UnixStream;
    use std::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, AtomicU32, Ordering::SeqCst};

    unsafe extern "C" {
        fn fork() -> c_int;
        fn waitpid(pid: c_int, status: *mut c_int, how: c_int) -> c_int;
        fn kill(pid: c_int, sig: c_int) -> c_int;
        fn raise(sig: c_int) -> c_int;
        fn signal(sig: c_int, on: usize) -> usize;
        fn sigfillset(set: *mut [u64; 32]) -> c_int;
        fn pthread_sigmask(how: c_int, new: *const [u64; 32], old: *mut [u64; 32]) -> c_int;
        fn sendmsg(fd: c_int, m: *const Msg, flags: c_int) -> isize;
        fn recvmsg(fd: c_int, m: *mut Msg, flags: c_int) -> isize;
        fn mmap(x: *mut u8, n: usize, prot: c_int, flags: c_int, file: c_int, at: i64) -> *mut u8;
        fn _exit(code: c_int) -> !;
        #[cfg(target_os = "macos")]
        fn sigaltstack(new: *const AltStack, old: *mut AltStack) -> c_int;
    }
    #[cfg(target_os = "macos")]
    #[repr(C)]
    struct AltStack {
        at: *mut u8,
        size: usize,
        flags: c_int,
    }

    // Tyle najwyżej przyjmuje sowa.toml (check.rs).
    pub const MOST: usize = 256;
    // Procesy, które działają. Nadrzędny czyta je też w obsłudze sygnału.
    static PIDS: [AtomicI32; MOST] = [const { AtomicI32::new(0) }; MOST];
    // Sygnał, którym ktoś kończy program. 0: nikt.
    static ASKED: AtomicI32 = AtomicI32::new(0);
    // Ile ich jest i który to (od 0). Przy jednym oba to 0.
    static COUNT: AtomicU32 = AtomicU32::new(0);
    static NUMBER: AtomicU32 = AtomicU32::new(0);
    // Gniazdo pierwszego procesu. -1: jeszcze go nie ma.
    static LISTENER: AtomicI32 = AtomicI32::new(-1);
    // Połączenie z procesem nadrzędnym.
    static PARENT: AtomicI32 = AtomicI32::new(-1);

    // Pamięć wspólna dla wszystkich procesów: czy któryś napisał już, że kończy to, co zaczęte.
    static SAID: AtomicPtr<AtomicBool> = AtomicPtr::new(std::ptr::null_mut());

    const HUP: c_int = 1;
    const INT: c_int = 2;
    const KILL: c_int = 9;
    const TERM: c_int = 15;
    const IGNORED: usize = 1;

    pub fn split() -> bool {
        COUNT.load(SeqCst) > 1
    }
    pub fn number() -> u32 {
        NUMBER.load(SeqCst)
    }

    // Wiersz o zatrzymaniu ma być jeden, a nie po jednym z każdego procesu.
    pub fn first_to_say() -> bool {
        // SAFETY: pamięć z `start` jest do końca programu.
        unsafe { SAID.load(SeqCst).as_ref() }.is_none_or(|said| !said.swap(true, SeqCst))
    }

    // Dzieli program na `n` procesów i wraca w każdym z nich, a w nadrzędnym nigdy. Przy jednym nic nie robi.
    pub fn start(n: u32) {
        if n < 2 || std::env::var("SOWA_THREADS").is_ok_and(|x| x == "1") {
            return;
        }
        COUNT.store(n, SeqCst);
        // SAFETY: nowa pamięć z zerami, wspólna po fork (MAP_SHARED | MAP_ANON). Bez niej każdy napisze swoje.
        let said = unsafe { mmap(std::ptr::null_mut(), size_of::<AtomicBool>(), 3, if cfg!(target_os = "macos") { 0x1001 } else { 0x21 }, -1, 0) };
        if said as isize != -1 {
            SAID.store(said.cast(), SeqCst);
        }
        // Sygnał do nadrzędnego dostają wszystkie procesy. Ten, który program miał pomijać (nohup), pomija dalej.
        let stops = [HUP, INT, TERM].map(|sig| {
            // SAFETY: pass woła tylko funkcje, które wolno wołać w obsłudze sygnału.
            let before = unsafe { signal(sig, pass as extern "C" fn(c_int) as usize) };
            if before == IGNORED {
                unsafe { signal(sig, IGNORED) };
            }
            (sig, before)
        });
        // Stos, na którym działa obsługa przepełnionego stosu.
        #[cfg(target_os = "macos")]
        let spare = {
            let mut spare = AltStack { at: std::ptr::null_mut(), size: 0, flags: 0 };
            // SAFETY: tylko odczyt.
            unsafe { sigaltstack(std::ptr::null(), &mut spare) };
            spare
        };
        // Koniec nadrzędnego zamyka te połączenia, po czym kończą się procesy (child).
        let mut links = vec![];
        let mut failed = None;
        for i in 0..(n as usize).min(MOST) {
            let (mine, theirs) = match UnixStream::pair() {
                Ok(p) => p,
                Err(e) => {
                    failed = Some(e);
                    break;
                }
            };
            // Sygnał między sprawdzeniem ASKED a zapisaniem numeru procesu czeka, aż będzie wiadomo, komu go podać.
            // SAFETY: zestawy sygnałów mają najwyżej tyle miejsca, a program nie ma jeszcze wątków.
            let pid = unsafe {
                let (mut all, mut before) = ([0; 32], [0; 32]);
                sigfillset(&mut all);
                let (block, restore) = if cfg!(target_os = "macos") { (1, 3) } else { (0, 2) };
                pthread_sigmask(block, &all, &mut before);
                let pid = if ASKED.load(SeqCst) == 0 { Some(fork()) } else { None };
                if pid == Some(0) {
                    // Na macOS nowy proces go nie ma, więc za głęboka rekurencja kończyłaby go bez komunikatu.
                    #[cfg(target_os = "macos")]
                    sigaltstack(&spare, std::ptr::null_mut());
                    for (sig, before) in stops {
                        signal(sig, before);
                    }
                    // Zanim serwer ruszy, nie ma czego kończyć.
                    signal(quiet::STOP, 0);
                }
                PIDS[i].store(pid.unwrap_or(0).max(0), SeqCst);
                pthread_sigmask(restore, &before, std::ptr::null_mut());
                pid
            };
            let Some(pid) = pid else { break };
            if pid == 0 {
                drop((links, mine));
                NUMBER.store(i as u32, SeqCst);
                return child(theirs);
            }
            if pid < 0 {
                failed = Some(std::io::Error::last_os_error());
                break;
            }
            drop(theirs);
            if i == 0 {
                match receive(&mine) {
                    Some(l) => LISTENER.store(l, SeqCst),
                    // Skończył się przed `serve`, np. program dostał inne polecenie.
                    None => break,
                }
            }
            links.push(mine);
        }
        // Zatrzymany serwer przestaje słuchać dopiero wtedy, gdy gniazda nie ma nikt.
        drop(listener());
        let code = supervise(failed.is_some());
        if let Some(e) = failed {
            eprintln!("{}", t!("program error: cannot start {} processes (processes in sowa.toml): {}", "błąd programu: nie da się uruchomić {} procesów (processes w sowa.toml): {}", n, e));
        }
        let asked = ASKED.load(SeqCst);
        if asked != 0 {
            // Kto czeka na program, widzi, że skończył go sygnał, tak jak przy jednym procesie.
            unsafe {
                signal(asked, 0);
                raise(asked);
            }
            // Pierwszy proces w kontenerze takiego sygnału nie dostaje.
            std::process::exit(128 + asked);
        }
        std::process::exit(code)
    }

    // Czeka na koniec wszystkich procesów. Gdy któryś skończy się sam, kończy też pozostałe, a program ma jego kod. Po
    // sygnale każdy kończy w swoim czasie.
    fn supervise(stop: bool) -> c_int {
        let mut code = stop.then_some(1);
        if stop {
            pass_on(KILL);
        }
        while PIDS.iter().any(|p| p.load(SeqCst) != 0) {
            let mut status = 0;
            // SAFETY: czeka na dowolny proces potomny.
            let pid = unsafe { waitpid(-1, &mut status, 0) };
            if pid < 0 {
                if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                break;
            }
            // Proces numer 1 w kontenerze dostaje też cudze.
            let Some(p) = PIDS.iter().find(|p| p.load(SeqCst) == pid) else { continue };
            p.store(0, SeqCst);
            if code.is_none() {
                code = Some(if status & 127 == 0 { status >> 8 & 255 } else { 128 + (status & 127) });
                if ASKED.load(SeqCst) == 0 {
                    pass_on(KILL);
                }
            }
        }
        code.unwrap_or(1)
    }

    // Pierwszy sygnał pozwala dokończyć to, co zaczęte, a drugi kończy od razu, tak jak przy jednym procesie (`quiet`).
    extern "C" fn pass(sig: c_int) {
        let again = ASKED.swap(sig, SeqCst) != 0;
        pass_on(if again || sig == HUP { KILL } else { quiet::STOP });
    }
    fn pass_on(sig: c_int) {
        for p in PIDS.iter().map(|p| p.load(SeqCst)).filter(|p| *p != 0) {
            // SAFETY: proces potomny, na którego koniec nadrzędny jeszcze czeka, więc numeru nie ma nikt inny.
            unsafe { kill(p, sig) };
        }
    }

    fn child(link: UnixStream) {
        PARENT.store(link.as_raw_fd(), SeqCst);
        // Nadrzędny nic nie pisze, więc odczyt kończy się dopiero razem z nim.
        let watch = std::thread::Builder::new().stack_size(64 << 10).spawn(move || {
            use std::io::Read;
            while (&link).read(&mut [0]).is_err_and(|e| e.kind() == std::io::ErrorKind::Interrupted) {}
            // SAFETY: kończy proces razem ze wszystkimi wątkami.
            unsafe { _exit(128 + TERM) }
        });
        if let Err(e) = watch {
            panic!("{}", e);
        }
    }

    // Gniazdo dla kolejnego procesu.
    pub fn listener() -> Option<std::net::TcpListener> {
        let fd = LISTENER.swap(-1, SeqCst);
        // SAFETY: proces ma własny deskryptor tego gniazda i bierze go raz.
        (fd >= 0).then(|| unsafe { std::net::TcpListener::from_raw_fd(fd) })
    }

    #[cfg(target_os = "linux")]
    type Size = usize;
    #[cfg(not(target_os = "linux"))]
    type Size = u32;
    #[repr(C)]
    struct Msg {
        name: *mut c_void,
        name_len: u32,
        parts: *mut Part,
        count: Size,
        control: *mut Control,
        control_len: Size,
        flags: c_int,
    }
    #[repr(C)]
    struct Part(*mut u8, usize);
    // cmsghdr z jednym deskryptorem.
    #[repr(C)]
    struct Control {
        len: Size,
        level: c_int,
        kind: c_int,
        fd: c_int,
    }
    // Deskryptor idzie razem z jednym bajtem. SOL_SOCKET i SCM_RIGHTS.
    fn message<X>(fd: c_int, f: impl FnOnce(&mut Msg) -> X) -> (X, Control) {
        let mut byte = 0;
        let mut part = Part(&mut byte, 1);
        let len = core::mem::offset_of!(Control, fd) + 4;
        let mut control = Control { len: len as Size, level: if cfg!(target_os = "linux") { 1 } else { 0xffff }, kind: 1, fd };
        let control_len = size_of::<Control>() as Size;
        let mut m = Msg { name: std::ptr::null_mut(), name_len: 0, parts: &mut part, count: 1, control: &mut control, control_len, flags: 0 };
        let x = f(&mut m);
        (x, control)
    }

    // Pierwszy proces słucha: oddaje gniazdo, a nadrzędny uruchamia pozostałe.
    pub fn share(l: &std::net::TcpListener) {
        let parent = PARENT.load(SeqCst);
        if parent < 0 || number() != 0 {
            return;
        }
        // SAFETY: message wypełnia całą strukturę, a bufory żyją do końca wywołania.
        let (sent, _) = message(l.as_raw_fd(), |m| unsafe { sendmsg(parent, m, 0) });
        if sent != 1 {
            panic!("sendmsg: {}", std::io::Error::last_os_error());
        }
    }

    // None: pierwszy proces skończył się i nie słucha.
    fn receive(from: &UnixStream) -> Option<c_int> {
        loop {
            // SAFETY: jak w share.
            let (got, control) = message(-1, |m| unsafe { recvmsg(from.as_raw_fd(), m, 0) });
            if got < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            if got != 1 || control.fd < 0 {
                return None;
            }
            // Kopia ma FD_CLOEXEC, więc nie dostaną jej programy, które uruchamia serwer.
            // SAFETY: deskryptor przyszedł przed chwilą i nikt inny go nie ma.
            return unsafe { OwnedFd::from_raw_fd(control.fd) }.try_clone().ok().map(|l| l.into_raw_fd());
        }
    }
}
// WebAssembly nie ma procesów, a mały runtime serwera.
#[cfg(all(not(sowa_mini), target_family = "wasm"))]
mod processes {
    pub fn split() -> bool {
        false
    }
    pub fn number() -> u32 {
        0
    }
    pub fn first_to_say() -> bool {
        true
    }
    pub fn listener() -> Option<std::net::TcpListener> {
        None
    }
    pub fn share(_: &std::net::TcpListener) {}
}
