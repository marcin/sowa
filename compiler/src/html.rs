// Miejsca wartości w literale html"...". Escapowanie chroni treść i atrybut w cudzysłowie, a nie chroni
// skryptu, nazwy atrybutu ani wartości bez cudzysłowu. Tam wartości wstawić nie można i mówi o tym
// sowa check. Jak wstawia się wartość w pozostałych miejscach, mówi Spot: zna go każdy backend,
// a wstawiają funkcje html_* z runtime.rs. To samo robi compiler-sowa/impl/syntax/markup.impl.sowa.

use crate::ast::HtmlSeg;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Spot {
    Text = 1, // treść strony
    Attr,     // atrybut w cudzysłowie
    Url,      // początek adresu w href, src, action...
    Tag,      // między atrybutami: całe atrybuty jako Html
}

// Błąd: numer kawałka, przy którym się kończy (albo ich liczba, gdy tag nie jest zamknięty), i opis.
pub type Wrong = (usize, String);

enum At {
    Text,
    // Ile `-` stoi na końcu (najwyżej 2), 3 to `--!`, 4 to samo `<!--`, a 5 to `<!---`.
    Comment(u8),
    // <!doctype ...>, <?...> i </ ...>: przeglądarka pomija wszystko do `>`.
    Skipped,
    // Treść <script> albo <style>. Tekst to początek jej zamknięcia, np. `</scr`.
    Code(String),
    // Po `<`: co dotąd stoi za nim.
    Open(String),
    Name(String),
    Gap,
    Attr(String),
    AfterAttr(String),
    Equals(String),
    Bare(String),
    Quoted(String, char, Start),
    // Zaraz za wartością, która jest całymi atrybutami.
    AfterValue,
}

// Co wiadomo o adresie z tekstu, który dotąd stoi w atrybucie.
enum Start {
    // Jeszcze bez schematu: może go dać wartość, która tu stoi. Wartości to \0.
    Unknown(String),
    // javascript:
    Code,
    // Schemat albo adres bez schematu, np. `/faktury/`. Także atrybut, który nie jest adresem.
    Known,
}

// Atrybuty, w których javascript:... to kod.
const URLS: [&str; 6] = ["href", "src", "action", "formaction", "data", "xlink:href"];

pub fn places(segs: &[HtmlSeg]) -> Result<Vec<Spot>, Wrong> {
    let mut at = At::Text;
    // Tag, w którym stoimy, albo którego treść to kod: "a", "script", "/p".
    let mut tag = String::new();
    let mut found = vec![];
    for (k, seg) in segs.iter().enumerate() {
        match seg {
            HtmlSeg::Lit(t) => {
                for c in t.chars() {
                    at = step(at, c, &mut tag).map_err(|m| (k, m))?;
                }
            }
            HtmlSeg::Expr(_) => {
                let (place, next) = value(at, &mut tag).map_err(|m| (k, m))?;
                found.push(place);
                at = next;
            }
        }
    }
    let open = match &at {
        At::Text => return Ok(found),
        At::Comment(_) => "komentarz <!--".to_string(),
        At::Code(_) => format!("<{}>", tag),
        At::Open(_) => "znak <".to_string(),
        At::Skipped => "znacznik <!".to_string(),
        At::Name(n) => format!("tag <{}", n),
        _ => format!("tag <{}", tag),
    };
    let hint = if matches!(at, At::Open(_)) { "; zwykły znak < to &lt;" } else { "" };
    Err((segs.len(), format!("{} nie kończy się w tym samym literale html\"{}", open, hint)))
}

// To samo dla kodu, który sowa check już sprawdził. Gdyby nie sprawdził, wartość nie będzie Html i program zgłosi błąd.
pub fn known_places(segs: &[HtmlSeg]) -> Vec<Spot> {
    places(segs).unwrap_or_else(|_| vec![Spot::Tag; segs.len()])
}

fn step(at: At, c: char, tag: &mut String) -> Result<At, String> {
    let white = c.is_ascii_whitespace();
    let low = c.to_ascii_lowercase();
    Ok(match at {
        At::Text if c == '<' => At::Open(String::new()),
        At::Text => At::Text,
        At::Comment(n) if n >= 2 && c == '>' => At::Text,
        At::Comment(n) if c == '-' => At::Comment(match n {
            0 | 3 => 1,
            4 => 5,
            _ => 2,
        }),
        At::Comment(2) if c == '!' => At::Comment(3),
        At::Comment(_) => At::Comment(0),
        At::Skipped if c == '>' => At::Text,
        At::Skipped => At::Skipped,
        At::Code(end) => {
            if (white || c == '/' || c == '>') && end.strip_prefix("</") == Some(tag.as_str()) {
                tag.insert(0, '/');
                return step(At::Gap, c, tag);
            }
            let end = if c == '<' { "<".into() } else { format!("{}{}", end, low) };
            At::Code(if format!("</{}", tag).starts_with(&end) { end } else { String::new() })
        }
        At::Open(so) => match (so.as_str(), c) {
            ("" | "/", 'a'..='z' | 'A'..='Z') => At::Name(format!("{}{}", so, low)),
            ("", '/' | '!') | ("!", '-') => At::Open(format!("{}{}", so, c)),
            ("!-", '-') => At::Comment(4),
            ("", '?') => At::Skipped,
            // `a < b` i `</>` to zwykły tekst.
            ("", _) => return step(At::Text, c, tag),
            ("/", '>') => At::Text,
            _ => return step(At::Skipped, c, tag),
        },
        At::Name(n) if white || c == '/' || c == '>' => {
            *tag = n;
            return step(At::Gap, c, tag);
        }
        At::Name(n) => At::Name(format!("{}{}", n, low)),
        At::Gap | At::AfterAttr(_) if c == '>' => match tag.as_str() {
            "script" | "style" => At::Code(String::new()),
            _ => At::Text,
        },
        At::AfterAttr(n) if c == '=' => At::Equals(n),
        At::AfterAttr(n) if white => At::AfterAttr(n),
        At::Gap | At::AfterAttr(_) if white || c == '/' => At::Gap,
        At::Gap | At::AfterAttr(_) => At::Attr(low.into()),
        At::Attr(n) if white => At::AfterAttr(n),
        At::Attr(n) if c == '=' => At::Equals(n),
        At::Attr(_) if c == '/' || c == '>' => return step(At::Gap, c, tag),
        At::Attr(n) => At::Attr(format!("{}{}", n, low)),
        At::Equals(n) if white => At::Equals(n),
        At::Equals(n) if c == '"' || c == '\'' => {
            let start = if URLS.contains(&n.as_str()) { Start::Unknown(String::new()) } else { Start::Known };
            At::Quoted(n, c, start)
        }
        At::Equals(_) | At::Bare(_) if c == '>' => return step(At::Gap, c, tag),
        At::Bare(_) if white => At::Gap,
        At::Equals(n) | At::Bare(n) => At::Bare(n),
        At::Quoted(_, q, _) if c == q => At::Gap,
        At::Quoted(n, q, Start::Unknown(url)) => match c {
            '/' | '?' | '#' => At::Quoted(n, q, Start::Known),
            ':' if url.contains('\0') => {
                return Err(format!("adres w {} zaczyna się od wartości, a za nią stoi `:`; napisz początek adresu w tekście, np. https:", n))
            }
            ':' if url == "javascript" || url == "vbscript" => At::Quoted(n, q, Start::Code),
            ':' => At::Quoted(n, q, Start::Known),
            // Przeglądarka pomija takie znaki.
            c if c <= ' ' => At::Quoted(n, q, Start::Unknown(url)),
            _ => At::Quoted(n, q, Start::Unknown(format!("{}{}", url, low))),
        },
        At::Quoted(..) => at,
        At::AfterValue if white || c == '/' || c == '>' => return step(At::Gap, c, tag),
        At::AfterValue => return Err("wartość w nazwie atrybutu; nazwa musi stać w tekście".into()),
    })
}

fn value(at: At, tag: &mut String) -> Result<(Spot, At), String> {
    let data = |what: String| format!("wartość w {}, czyli w kodzie; daj ją do atrybutu, np. data-name='{{...}}', a kod niech ją stamtąd odczyta", what);
    Ok(match at {
        At::Text => (Spot::Text, at),
        // Wartość `--` mogłaby zamknąć komentarz razem z `>` z tekstu.
        At::Comment(_) => return Err("wartość w komentarzu <!--; przeglądarka jej nie pokaże, więc ją usuń".into()),
        At::Skipped => return Err("wartość w znaczniku <!; przeglądarka jej nie pokaże, więc ją usuń".into()),
        At::Code(_) if tag == "style" => return Err("wartość w <style>; daj ją do atrybutu style='...' albo class='...'".into()),
        At::Code(_) => return Err(data(format!("<{}>", tag))),
        At::Open(_) => return Err("wartość w nazwie tagu; nazwa musi stać w tekście, a zwykły znak < to &lt;".into()),
        At::Name(n) => {
            *tag = n;
            (Spot::Tag, At::AfterValue)
        }
        At::Gap | At::AfterAttr(_) | At::AfterValue => (Spot::Tag, At::AfterValue),
        At::Attr(_) => return Err("wartość w nazwie atrybutu; nazwa musi stać w tekście".into()),
        At::Equals(n) | At::Bare(n) => return Err(format!("wartość atrybutu {} bez cudzysłowu; napisz {}='{{...}}'", n, n)),
        At::Quoted(n, ..) if n.starts_with("on") || n.starts_with("hx-on") => return Err(data(n)),
        At::Quoted(n, ..) if n == "srcdoc" => return Err("wartość w srcdoc, czyli w osobnej stronie; daj jej własny adres w src".into()),
        At::Quoted(n, _, Start::Code) => return Err(data(format!("{} z javascript:", n))),
        At::Quoted(n, q, Start::Unknown(url)) => (Spot::Url, At::Quoted(n, q, Start::Unknown(url + "\0"))),
        at => (Spot::Attr, at),
    })
}
