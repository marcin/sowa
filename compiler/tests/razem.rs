// Testy krzyżowe: słowniki, liczby z przecinkiem, bajty, bity, pliki i terminal w jednym programie.
// Program od razu (vm.rs) i przez rustc musi dać to samo wyjście, błędy, kod wyjścia i pliki.
mod wspolne;
use std::path::Path;
use wspolne::*;

// Ścieżki i treści wszystkich plików w katalogu, po kolei.
fn pliki(dir: &Path, wzgledem: &Path, out: &mut Vec<(String, Vec<u8>)>) {
    let mut wpisy: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    wpisy.sort();
    for p in wpisy {
        if p.is_dir() {
            pliki(&p, wzgledem, out);
        } else {
            out.push((p.strip_prefix(wzgledem).unwrap().display().to_string(), std::fs::read(&p).unwrap()));
        }
    }
}

#[test]
fn testy_daja_to_samo_co_przez_rustc() {
    let dir = project("razem", "testy");
    let fast = sowa(&dir, &["test"], b"");
    assert_eq!(fast.code, Some(0), "{}{}", fast.text(), fast.stderr);
    same("sowa test", &fast, &sowa(&dir, &["test", "--release"], b""));
    std::fs::remove_dir_all(dir).unwrap();

    // Fałszywe property na Float, Map i Bytes: te same przypadki i ten sam kontrprzykład.
    let dir = files(
        "razem-property",
        &[
            ("sowa.toml", "[project]\nname = \"p\"\nsrc = \"src\"\nimpl = \"impl\"\ndocs = \"docs\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n"),
            ("docs/README.md", "# p\n"),
            (
                "src/main.sowa",
                "fn main(terminal: Terminal)\n\n\
                 type Waga = Float(value > 0.0 && value < 1.0)\n\n\
                 type Koszyk\n  nazwa: String\n  sztuki: Map<String, Int>\n  waga: Waga\n  dane: Bytes\n\n\
                 fn ulamek(w: Waga, v: Float) -> Float\n  property ulamek(w, v) <= v + 1.0\n\n\
                 fn ile(k: Koszyk) -> Int\n  property ile(k) == len(k.sztuki)\n  property ile(k) < 3\n  property len(k.dane) < 4\n\n\
                 fn suma(m: Map<String, Int>) -> Int\n  property suma(m) >= 0\n\n\
                 fn odwrotnie(a: Money, b: Float) -> Bool\n  property odwrotnie(a, b) == true\n",
            ),
            (
                "impl/main.impl.sowa",
                "fn main(terminal: Terminal)\n  terminal.write(\"ok\\n\")\n\n\
                 fn ulamek(w: Waga, v: Float) -> Float\n  return v * w\n\n\
                 fn ile(k: Koszyk) -> Int\n  return len(keys(k.sztuki))\n\n\
                 fn suma(m: Map<String, Int>) -> Int\n  var s = 0\n  for v in values(m)\n    s = s + v\n  return s\n\n\
                 fn odwrotnie(a: Money, b: Float) -> Bool\n  return b < 1000000.0 && a >= 0\n",
            ),
        ],
    );
    let fast = sowa(&dir, &["test"], b"");
    assert_eq!(fast.code, Some(1), "{}{}", fast.text(), fast.stderr);
    assert!(fast.text().contains("przypadek"), "{}{}", fast.text(), fast.stderr);
    same("sowa test, kontrprzykłady", &fast, &sowa(&dir, &["test", "--release"], b""));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn program_daje_to_samo_co_przez_rustc() {
    let dirs = [project("razem", "od-razu"), project("razem", "rustc")];
    let mut bajty: Vec<u8> = b"Wikipedia\0\xff\xc3\x28\r\n".to_vec();
    bajty.extend((0..3000u32).map(|i| (i * 7 % 256) as u8));
    let tekst = "ala ma kota\r\nkota ma ale\n\nżółw \"x\" 1 10 2 {a}\n\tbez końca";
    let json = "{\"stany\":{\"b\":1,\"a\":2,\"b\":3},\"ceny\":{\"ą\":[1,0.5]},\"razem\":2,\"udzial\":1}\n\
                {\"stany\":{},\"ceny\":{},\"razem\":0.5,\"udzial\":-0.0}\n\
                {\"stany\":{\"a\":null},\"ceny\":{},\"razem\":1,\"udzial\":1}\n\
                {\"stany\":{},\"ceny\":{},\"razem\":1,\"udzial\":1}\n";
    let przypadki: [(&[&str], &[u8], i32); 15] = [
        (&["raport"], tekst.as_bytes(), 0),
        (&["raport"], b"", 0),
        (&["raport"], b"a b\n\xc3\x28\nc\n", 1),
        (&["bajty"], &bajty, 0),
        (&["bajty"], b"", 0),
        (&["pliki"], b"", 0),
        (&["utf8"], b"", 1),
        (&["warunek"], b"10\n50\n99\n100\n20\n", 1),
        (&["warunek"], b"abc\n", 1),
        (&["wyjscie"], b"a\r\nb\na\nc\nd\n", 3),
        (&["wyjscie"], b"", 0),
        (&["zakres", "200"], b"", 1),
        (&["zakres", "240"], b"", 1),
        (&["json"], json.as_bytes(), 1),
        (&["nic"], b"", 2),
    ];
    for (args, input, code) in przypadki {
        let mut wyniki = vec![];
        for (dir, tryb) in dirs.iter().zip([&["run"][..], &["run", "--release"]]) {
            let dane = dir.join("dane");
            let _ = std::fs::remove_dir_all(&dane);
            std::fs::create_dir(&dane).unwrap();
            let out = sowa_args(dir, tryb, args, input);
            let mut po = vec![];
            pliki(&dane, &dane, &mut po);
            wyniki.push((out, po));
        }
        let co = format!("sowa run -- {:?}, wejście {} bajtów", args, input.len());
        let (fast, slow) = (&wyniki[0], &wyniki[1]);
        assert_eq!(fast.0.code, Some(code), "{}: {}{}", co, fast.0.text(), fast.0.stderr);
        same(&co, &fast.0, &slow.0);
        assert!(fast.1 == slow.1, "{}: różne pliki po programie: {:?} i {:?}", co, fast.1, slow.1);
    }
    for dir in dirs {
        std::fs::remove_dir_all(dir).unwrap();
    }
}
