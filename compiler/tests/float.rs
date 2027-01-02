// Float: te same liczby w programie wykonanym od razu, przez rustc i w f64 Rusta.
mod wspolne;
use wspolne::*;

#[test]
fn testy_daja_to_samo_co_przez_rustc() {
    let dir = project("float", "testy");
    let fast = sowa(&dir, &["test"], b"");
    assert_eq!(fast.code, Some(1), "{}", fast.stderr);
    let text = fast.text();
    assert!(text.contains("23 z 95 testów nie przechodzi"), "{}", text);
    for part in [
        "sqrt z liczby ujemnej: -1\n",
        "liczba poza zakresem Int: 1000000000000000000000\n",
        "kwota poza zakresem: 1000000000000000000000\n",
        "dzielenie przez zero\n",
        "parametr x: 200 nie jest Angle\n",
    ] {
        assert!(text.contains(part), "brak {:?} w:\n{}", part, text);
    }
    same("sowa test", &fast, &sowa(&dir, &["test", "--release"], b""));
    std::fs::remove_dir_all(dir).unwrap();
}

// Połowa dowolnych liczb, reszta takich, jakie pisze człowiek, w tym z piątką na końcu.
fn float(g: &mut Rng) -> f64 {
    let x = match g.below(8) {
        0..=1 => f64::from_bits(g.next()),
        2 => (g.below(2_000_001) - 1_000_000) as f64 / 1000.0,
        3 => (g.below(200_001) - 100_000) as f64 / 1000.0 + 0.005,
        4 => (g.below(2_001) - 1_000) as f64,
        5 => (g.next() as i64 / 1024) as f64,
        6 => g.below(1 << 53) as f64 / (1u64 << 53) as f64,
        _ => (g.below(1 << 53) as f64) * 10f64.powi(g.below(60) as i32 - 40),
    };
    if x.is_finite() { x } else { 0.5 }
}

const EDGES: [f64; 24] = [
    0.0,
    -0.0,
    1.0,
    -1.0,
    0.1,
    0.2,
    0.5,
    -2.5,
    1.005,
    2.675,
    99.995,
    1e21,
    1e-7,
    5e-324,
    2.2250738585072014e-308,
    f64::MAX,
    -f64::MAX,
    9007199254740991.0,
    9007199254740992.0,
    9007199254740994.0,
    -9007199254740991.0,
    123456789.125,
    1e100,
    0.30000000000000004,
];

// Cyfry i wykładnik najkrótszego zapisu, z osobnego formatowania Rusta: x = 0.CYFRY * 10^exp.
fn digits(x: f64) -> (String, i32) {
    let t = format!("{:e}", x.abs());
    let (m, e) = t.split_once('e').unwrap();
    (m.replace('.', ""), e.parse::<i32>().unwrap() + 1)
}

fn plain(neg: bool, d: &str, exp: i32) -> String {
    let d = d.trim_end_matches('0');
    if d.is_empty() {
        return "0".into();
    }
    let t = if exp <= 0 {
        format!("0.{}{}", "0".repeat(-exp as usize), d)
    } else if d.len() as i32 <= exp {
        format!("{}{}", d, "0".repeat(exp as usize - d.len()))
    } else {
        format!("{}.{}", &d[..exp as usize], &d[exp as usize..])
    };
    if neg { format!("-{}", t) } else { t }
}

fn text(x: f64) -> String {
    let (d, e) = digits(x);
    plain(x < 0.0, &d, e)
}

// Zaokrąglenie na liczbie całkowitej z cyfr zapisu; połówki od zera.
fn rounded(x: f64, places: i32) -> String {
    let (d, e) = digits(x);
    let cut = d.len() as i32 - e - places;
    if cut <= 0 {
        return text(x);
    }
    let n: u128 = d.parse().unwrap();
    let r = if cut > 20 { 0 } else { (n + 10u128.pow(cut as u32) / 2) / 10u128.pow(cut as u32) };
    let r = r.to_string();
    plain(x < 0.0, &r, r.len() as i32 - places)
}

// Wynik działania w f64 albo None, gdy program ma się zatrzymać z błędem.
fn expected(op: &str, a: f64, b: f64) -> Option<String> {
    let (a, b) = (a + 0.0, b + 0.0);
    let num = |x: f64| x.is_finite().then(|| text(x));
    let safe = |x: f64| x.abs() <= 9007199254740991.0;
    Some(match op {
        "+" => num(a + b)?,
        "-" => num(a - b)?,
        "*" => num(a * b)?,
        "/" => num(if b == 0.0 { f64::NAN } else { a / b })?,
        "cmp" => format!("{:?}", [a < b, a <= b, a == b, a != b, a >= b, a > b]).replace(' ', ""),
        "round" => rounded(a, b as i32),
        "floor" => safe(a.floor()).then(|| text(a.floor()))?,
        "money" if a.abs() < 1e18 => {
            let t = rounded(a, b as i32);
            // Zapis kwoty ma co najmniej dwa miejsca po kropce.
            let frac = t.split_once('.').map_or(0, |(_, f)| f.len());
            let t = if frac == 0 { format!("{}.00", t) } else { format!("{}{}", t, "0".repeat(2usize.saturating_sub(frac))) };
            if t.bytes().any(|c| (b'1'..=b'9').contains(&c)) { t } else { t.replace('-', "") }
        }
        "sqrt" => num(a.sqrt())?,
        "abs" => text(a.abs()),
        "neg" => format!("{} {}", text(-a), text(0.0 - a)),
        "text" => text(a),
        "json" => format!("[{},{}]", text(a), text(b)),
        // Iloraz w środku działania: poza zakresem jest błędem także wtedy, gdy dalej mnoży się go przez zero.
        "ratio" => {
            let x = if b == 0.0 { f64::NAN } else { a / b };
            num(x)?;
            let all = [x * b, x + a, a - x, 0.0 * x, x - b / 2.0].map(num);
            format!("[{}]", all.into_iter().collect::<Option<Vec<_>>>()?.join(","))
        }
        "sum" => {
            let (x, y) = (a + b + a, 1.0 + a + b);
            if !(a + b).is_finite() {
                return None;
            }
            format!("{} {}", num(x)?, num(y)?)
        }
        "int" => {
            let (x, y) = (a.floor(), b.floor());
            if !safe(x) || !safe(y) {
                return None;
            }
            format!("[{},{},{}][{},{},{}]", num(x + b)?, num(a - y)?, num(x * b)?, x < b, a == x, x >= b)
        }
        _ => return None,
    })
}

const OPS: [&str; 16] = ["+", "-", "*", "/", "cmp", "round", "floor", "money", "sqrt", "abs", "neg", "text", "json", "ratio", "sum", "int"];

#[test]
fn liczby_jak_w_f64() {
    let dir = project("float", "liczby");
    let mut g = Rng(0x9e3779b97f4a7c15);
    let mut cases: Vec<(&str, f64, f64)> = vec![];
    for op in OPS {
        for a in EDGES {
            for b in EDGES {
                cases.push((op, a, b));
            }
        }
        for _ in 0..3000 {
            cases.push((op, float(&mut g), float(&mut g)));
        }
    }
    // Wejście też w zapisie z wykładnikiem, bo parse_float ma go przyjmować.
    let mut input = String::new();
    let mut want = String::new();
    let mut n = 0;
    let mut errors = vec![];
    for (i, (op, a, b)) in cases.iter().enumerate() {
        let b = if matches!(*op, "round" | "money") { (i % 12) as f64 } else { *b };
        let line = if i % 2 == 0 { format!("{} {} {}\n", op, a, b) } else { format!("{} {:e} {:e}\n", op, a, b) };
        match expected(op, *a, b) {
            Some(t) => {
                input.push_str(&line);
                want.push_str(&t);
                want.push('\n');
                n += 1;
            }
            None if !errors.iter().any(|(o, _): &(&str, String)| o == op) => errors.push((*op, line)),
            None => {}
        }
    }
    assert!(n > 40_000, "za mało przypadków: {}", n);
    let fast = sowa(&dir, &["run"], input.as_bytes());
    assert_eq!(fast.code, Some(0), "{}", fast.stderr);
    let got = fast.text();
    for ((line, w), g) in input.lines().zip(want.lines()).zip(got.lines()) {
        assert_eq!(g, w, "{}", line);
    }
    assert_eq!(got.lines().count(), n);
    same("sowa run", &fast, &sowa(&dir, &["run", "--release"], input.as_bytes()));
    // Działania bez wyniku w f64 zatrzymują program tym samym komunikatem.
    assert!(errors.len() >= 8, "{:?}", errors);
    for (op, line) in errors {
        let fast = sowa(&dir, &["run"], line.as_bytes());
        assert_eq!(fast.code, Some(1), "{}: {}", op, fast.text());
        same(&line, &fast, &sowa(&dir, &["run", "--release"], line.as_bytes()));
    }
    std::fs::remove_dir_all(dir).unwrap();
}
