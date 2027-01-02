// Szybkie funkcje z runtime.rs na losowych tekstach: wynik ma być taki jak z prostego kodu na `std`.
use crate::runtime::*;

struct Dice(u64);
impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
    // Tekst z niewielu różnych znaków, żeby separatory i powtórzenia zdarzały się często. Co trzeci to samo ASCII.
    fn text(&mut self, most: usize) -> String {
        const ALL: [&str; 14] = ["a", "b", ",", "\n", " ", "\"", "ż", "ó", "€", "𝄞", "aaaaaaaaaaaaaaaaaaaa", "Z", "0", "-"];
        let kinds = if self.roll(3) == 0 { 6 } else { ALL.len() };
        let n = self.roll(most + 1);
        (0..n).map(|_| ALL[self.roll(kinds)]).collect()
    }
}
fn texts(xs: impl Iterator<Item = Str>) -> Vec<String> {
    xs.map(|x| x.to_string()).collect()
}
fn ok<T>(x: Result<T, Ctl>) -> T {
    x.unwrap_or_else(|_| panic!("błąd"))
}

#[test]
fn losowy_podzial_tekstu() {
    let mut d = Dice(0x9e37_79b9_7f4a_7c15);
    for _ in 0..20_000 {
        let t = d.text(200);
        let s = Str::new(&t);
        for p in [",", "\n", "ż", "€", ", ", "aa"] {
            let want: Vec<String> = t.split(p).map(String::from).collect();
            assert_eq!(texts(pieces_(&s, p)), want, "{t:?} {p:?}");
            assert_eq!(texts(split_(&s, p).iter()), want, "{t:?} {p:?}");
            assert_eq!(join_(&split_(&s, p), "+").as_str(), want.join("+"), "{t:?} {p:?}");
            let empty: Vec<bool> = holes_(&s, p).map(|x| x.is_empty()).collect();
            assert_eq!(empty, want.iter().map(|x| x.is_empty()).collect::<Vec<_>>(), "{t:?} {p:?}");
            assert_eq!(starts_(&t, p), t.starts_with(p));
            assert_eq!(str_contains(&t, p), t.contains(p));
        }
        assert!(starts_(&t, "") && starts_(&t, &t) && !starts_("", ","));
    }
}

#[test]
fn losowe_znaki() {
    let mut d = Dice(0xd1b5_4a32_d192_ed03);
    fn letter(c: Str) -> Result<bool, Ctl> {
        Ok(matches!(c.as_str(), "a" | "b" | " " | "ż" | "€"))
    }
    for _ in 0..20_000 {
        let t = d.text(120);
        let all: Vec<String> = t.chars().map(String::from).collect();
        let (s, n) = (Str::new(&t), all.len());
        let xs = chars_(&s);
        assert_eq!(texts(xs.iter()), all);
        assert_eq!(texts(each_(&s)), all);
        // Zbiór znanych znaków zostaje na dwa przejścia, więc drugie korzysta z pierwszego.
        let known = table();
        for _ in 0..2 {
            let i = d.roll(n + 2);
            let mut to = i;
            while to < n && letter(Str::new(&all[to])).is_ok_and(|x| x) {
                to += 1;
            }
            assert_eq!(ok(skip_ascii(&xs, i as i64, &known, letter)), to as i64, "{t:?} od {i}");
            assert_eq!(ok(skip_(&xs, i as i64, letter)), to as i64, "{t:?} od {i}");
        }
        if n > 0 {
            let from = d.roll(n);
            let to = from + 1 + d.roll(n - from);
            for start in ["", "ą", "dłuższy początek tekstu"] {
                let mut i = from as i64;
                let out = ok(scut(Str::new(start), &xs, &mut i, to as i64));
                assert_eq!(out.as_str(), format!("{start}{}", all[from..to].concat()));
                assert_eq!(i, to as i64);
            }
        }
    }
}

#[test]
fn losowe_przeskakiwanie_bajtow() {
    let mut d = Dice(0x8f3a_91c4_07d2_6eb5);
    const ENDS: [i64; 10] = [i64::MIN, -1, 0, 1, 2, 127, 128, 254, 255, i64::MAX];
    for _ in 0..60_000 {
        // Długie odcinki podobnych bajtów, bo krok po 64 działa dopiero za ósmym.
        let (few, n) = (1 + d.roll(4), d.roll(300));
        let mut b: Vec<u8> = (0..n).map(|_| d.roll(few) as u8).collect();
        for _ in 0..d.roll(3) {
            if n > 0 {
                b[d.roll(n)] = d.roll(256) as u8;
            }
        }
        let i = d.roll(n + 3) as i64;
        let (from, to) = (ENDS[d.roll(ENDS.len())], ENDS[d.roll(ENDS.len())]);
        for inside in [false, true] {
            let mut want = i;
            while (want as usize) < n && (from..=to).contains(&(b[want as usize] as i64)) == inside {
                want += 1;
            }
            assert_eq!(ok(skip_bytes(&b, i, from, to, inside)), want, "{b:?} od {i}, {from}..={to}, {inside}");
        }
        // `-1 < len(b)` jest prawdą także dla pustej listy, więc `at(b, -1)` zawsze zgłasza błąd.
        assert!(skip_bytes(&b, -1, from, to, true).is_err());
    }
}

#[test]
fn losowe_szukanie_na_liscie() {
    let mut d = Dice(0xa076_1d64_78bd_642f);
    // Krótkie, na granicy 15 i 16 bajtów i dłuższe, które różnią się tylko końcem.
    let long = |k: usize| format!("{}{k}", "długi tekst ".repeat(3));
    let words: Vec<String> = ["", "a", "ż", "123456789012345", "1234567890123456"].iter().map(|x| x.to_string()).chain((0..3).map(long)).collect();
    for _ in 0..20_000 {
        let n = d.roll(70);
        let few = 1 + d.roll(words.len());
        let list: Vec<String> = (0..n).map(|_| words[d.roll(few)].clone()).collect();
        let x = &words[d.roll(words.len())];
        // Ta sama lista w każdej postaci, jaką może mieć.
        let mut forms = vec![Strs::of(list.iter().map(|x| Str::new(x)).collect())];
        if n > 1 {
            forms.push(split_(&Str::new(&list.join("|")), "|"));
        }
        for xs in forms {
            assert_eq!(shas(&xs, x), list.contains(x), "{list:?} {x:?}");
            for back in [false, true] {
                let i = d.roll(n + 3) as i64 - 1;
                let mut want = i;
                while want >= 0 && (want as usize) < n && list[want as usize] != *x {
                    want += if back { -1 } else { 1 };
                }
                assert_eq!(seek(&xs, i, back, x), want, "{list:?} {x:?} od {i}");
            }
            if n > 0 {
                let i = d.roll(n);
                assert_eq!(ok(sat_eq(&xs, i as i64, &Str::new(x))), list[i] == *x);
            }
        }
    }
}

#[test]
fn losowe_liczby_z_tekstu() {
    let mut d = Dice(0xe703_7ed1_a0b4_28db);
    let digits = |d: &mut Dice, most: usize| -> String { (0..1 + d.roll(most)).map(|_| char::from(b'0' + d.roll(10) as u8)).collect() };
    for _ in 0..300_000 {
        let mut t = String::new();
        if d.roll(4) == 0 {
            t.push('-');
        }
        t += &digits(&mut d, 19);
        if d.roll(3) > 0 {
            t = format!("{t}.{}", digits(&mut d, 24));
        }
        if d.roll(8) == 0 {
            t = format!("{t}e{}{}", ["", "-", "+"][d.roll(3)], digits(&mut d, 3));
        }
        let want = t.parse::<f64>().ok().filter(|x| x.is_finite()).map(|x| (x + 0.0).to_bits());
        assert_eq!(float_(&t).map(f64::to_bits), want, "{t}");
    }
    // Krótkie teksty z niewielu znaków: liczby do 8 znaków mają osobną drogę.
    for _ in 0..500_000 {
        let few = d.roll(3) > 0;
        let t: String = (0..1 + d.roll(9)).map(|_| if few { "0123456789." } else { "0129.-/:e ż" }.chars().nth(d.roll(11)).unwrap()).collect();
        let ok = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
        let u = t.trim();
        let (m, e) = u.strip_prefix('-').unwrap_or(u).split_once('e').map_or((u.strip_prefix('-').unwrap_or(u), "1"), |x| x);
        let good = m.split_once('.').map_or(ok(m), |(a, b)| ok(a) && ok(b)) && ok(e.strip_prefix('-').unwrap_or(e));
        let want = u.parse::<f64>().ok().filter(|x| good && x.is_finite()).map(|x| (x + 0.0).to_bits());
        assert_eq!(float_(&t).map(f64::to_bits), want, "{t:?}");
    }
    for t in ["", "-", ".", "1.", ".5", "1e", "1e+", "+1", "inf", "NaN", "1_0", "0x1", "1 2", "--1", "1.2.3", "ż", "1234567890123456."] {
        assert_eq!(float_(t), None, "{t}");
    }
}

// Wycinki jednego tekstu na liście: po jej zwolnieniu zostają tylko te, które ktoś jeszcze trzyma.
#[test]
fn zwolnienie_listy_wycinkow() {
    let line = "wiersz dłuższy niż piętnaście bajtów\n";
    let t = Str::new(&line.repeat(200_000));
    let (a, b) = (split_(&t, "\n").list(), Strs::of(vec![Str::new(line), Str::new("x")]).list());
    let kept = a[150_000].clone();
    let mut mixed = a.to_vec();
    mixed.extend(b.iter().cloned());
    mixed.extend(a[..10].iter().cloned());
    drop((t, a, b));
    drop(Rc::new(mixed));
    assert_eq!(kept.as_str(), line.trim_end());
}

// Tekst z dużych bajtów dzieli z nimi pamięć. Losowe działania na jednych i drugich, a obok zwykłe kopie: każda
// wartość ma być zawsze taka jak jej kopia.
#[test]
fn losowy_tekst_z_bajtow() {
    let mut d = Dice(0x5851_f42d_4c95_7f2d);
    let (mut bytes, mut texts): (Vec<(Rc<Vec<u8>>, Vec<u8>)>, Vec<(Str, String)>) = (vec![], vec![]);
    let near = |t: &str, mut i: usize| {
        while !t.is_char_boundary(i) {
            i -= 1;
        }
        i
    };
    for step in 0..6000 {
        let (b, t) = (d.roll(bytes.len().max(1)), d.roll(texts.len().max(1)));
        match d.roll(9) {
            0 if bytes.len() < 6 => {
                // Rozmiary przy granicy, od której tekst dzieli pamięć, a czasem ponad 4 MB, gdy wycinki się kopiuje.
                let n = match d.roll(12) {
                    0 => 5 << 20,
                    1 => 0,
                    _ => (64 << 10) - 40 + d.roll(80) + d.roll(3) * 70_000,
                };
                let part = d.text(400) + "x";
                let all = part.repeat(n / part.len() + 1);
                let mut v = all[..near(&all, n)].as_bytes().to_vec();
                match d.roll(4) {
                    0 => v.shrink_to_fit(),
                    1 => v.reserve(d.roll(200_000)),
                    2 if !v.is_empty() => {
                        let i = d.roll(v.len());
                        v[i] = 0xff;
                    }
                    _ => {}
                }
                bytes.push((Rc::new(v.clone()), v));
            }
            1 if bytes.len() > 0 => drop(bytes.swap_remove(b)),
            2 if texts.len() > 0 => drop(texts.swap_remove(t)),
            3 if bytes.len() > 0 => {
                let (x, copy) = &mut bytes[b];
                if !copy.is_empty() {
                    let i = d.roll(copy.len());
                    (Rc::make_mut(x)[i], copy[i]) = (b'#', b'#');
                }
                if d.roll(3) == 0 {
                    Rc::make_mut(x).extend_from_slice(b"dalej");
                    copy.extend_from_slice(b"dalej");
                }
            }
            4 if texts.len() > 0 => {
                let more = d.text(30);
                let (x, copy) = texts[t].clone();
                texts.push((sadd(x, &[&more]), copy + &more));
            }
            5 if texts.len() > 0 => {
                let more = d.text(30);
                let (x, copy) = texts.swap_remove(t);
                texts.push((sadd(x, &[&more]), copy + &more));
            }
            6 if texts.len() > 0 => {
                let (x, copy) = &texts[t];
                let (i, j) = (d.roll(copy.len() + 1), d.roll(copy.len() + 1));
                let (i, j) = (near(copy, i.min(j)), near(copy, i.max(j)));
                let new = (x.cut(i, j), copy[i..j].to_string());
                texts.push(new);
            }
            _ if bytes.len() > 0 => {
                let (x, copy) = &bytes[b];
                match (ok(b_to_text(V::Bytes(x.clone()))), std::str::from_utf8(copy)) {
                    (V::Str(new), Ok(want)) => texts.push((new, want.to_string())),
                    (V::Str(_), Err(_)) => panic!("zły tekst przyjęty"),
                    (_, want) => assert!(want.is_err(), "dobry tekst odrzucony"),
                }
            }
            _ => {}
        }
        if texts.len() > 12 {
            texts.drain(..6);
        }
        if step % 4 == 0 {
            assert!(bytes.iter().all(|(x, copy)| **x == *copy), "bajty, krok {step}");
            assert!(texts.iter().all(|(x, copy)| x.as_str() == copy), "teksty, krok {step}");
        }
    }
}
