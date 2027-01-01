// Bytes i działania na bitach: od razu (vm.rs) i przez rustc. Sumy kontrolne napisane w Sowie muszą dać
// wyniki policzone wcześniej innym programem (hashlib i zlib w Pythonie).
mod wspolne;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use wspolne::*;

fn built(dir: PathBuf) -> PathBuf {
    build(&dir);
    dir
}

fn both(p: &Path, args: &[&str]) -> Out {
    let vm = sowa_args(p, &["run"], args, b"");
    for exe in EXES {
        let mut c = Command::new(p.join(".sowa").join(exe));
        c.args(args).current_dir(p);
        let built = run(c, b"");
        same(&format!("{}: {}", exe, args.join(" ")), &vm, &built);
    }
    vm
}

// Plik o długości n ma bajty (i * 31 + 7) % 256. Nazwa, długość, CRC-32, FNV-1a i SHA-256.
// Długości 55, 56, 63, 64, 65, 119 i 120 to granice bloku SHA-256.
const SUMS: &[&str] = &[
    "p0 0 00000000 811c9dc5 e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
    "p1 1 4c667a2e 020c5866 ca358758f6d27e6cf45272937977a748fd88391db679ceda7dc7bf1f005ee879",
    "p55 55 7bce8a99 dcd14747 8aa994584139d128848eeebc4e815639ba5ab6e6e39574195a63ac4f14f7c43b",
    "p56 56 90cbb96b 947449d5 ad574708f75c044c9b85de64cb568ee7711ff4f36448c6242f053ba8f6cc2b63",
    "p63 63 794b269d 594b656f 280ed3e8ff1df845b2e7dfe6ac6cee817bef20e783cc65abc41b818b4d2fe076",
    "p64 64 84c86088 58b13845 c6ab9724ade5b6a7a1edfffb12f3aa9181351355af8fd08c919952ad211339dd",
    "p65 65 34e57bec 20fbf4a6 788367c73c7ddf4c53f65e68cc0d943e6227ab55b0e78ba63ace822b1c6301c0",
    "p119 119 ffdaf9f5 68846687 3d610547d68216dedf7435a4fb6260353911f6b3fd3f18805ddb8be285d726fe",
    "p120 120 4f2f42db 7f6e16d5 1f80156a804cb7862ad113e8200e9d74499723e7c7854d5f48776d3148e09656",
    "p1000 1000 8902161e a33b1355 5097e7d587352f5097062ae679f37bda5802d9f875aba14c8cb4d1a188ada179",
];

#[test]
fn sumy_kontrolne_i_dzialania_na_bitach() {
    let p = built(project("bajty", "program"));
    fs::create_dir_all(p.join("dane/katalog")).unwrap();
    let names: Vec<&str> = SUMS.iter().map(|l| l.split(' ').next().unwrap()).collect();
    for name in &names {
        let n: usize = name[1..].parse().unwrap();
        fs::write(p.join("dane").join(name), (0..n).map(|i| (i * 31 + 7) as u8).collect::<Vec<u8>>()).unwrap();
    }
    let o = both(&p, &names);
    assert_eq!(o.text(), SUMS.join("\n") + "\n");
    assert_eq!((o.code, o.stderr.as_str()), (Some(0), ""));

    // Złe pliki idą na wyjście błędów, dobre są policzone, a kod wyjścia to 1.
    let o = both(&p, &["brak", "p1", "katalog", "../sowa.toml"]);
    assert_eq!(o.text(), format!("{}\n", SUMS[1]));
    assert_eq!(o.stderr, "sums: brak: brak pliku\nsums: katalog: nie można otworzyć\nsums: ../sowa.toml: nie można otworzyć\n");
    assert_eq!(o.code, Some(1));

    let max = "9007199254740991";
    let bits = |f: &str, a: &str, b: &str| format!("{} działa na Int od 0 w górę, a dostał {} i {}", f, a, b);
    let over = "liczba poza zakresem Int";
    // Działanie i jego wynik.
    for (x, want) in [
        ("bit_and|12|10", "8"),
        ("bit_or|12|10", "14"),
        ("bit_xor|12|10", "6"),
        ("bit_and|9007199254740991|4294967296", "4294967296"),
        ("bit_or|9007199254740990|1", max),
        ("bit_xor|9007199254740991|9007199254740991", "0"),
        ("bit_or|0|0", "0"),
        ("shift_left|1|0", "1"),
        ("shift_left|1|52", "4503599627370496"),
        ("shift_left|9007199254740991|0", max),
        ("shift_left|4503599627370495|1", "9007199254740990"),
        ("shift_left|0|9007199254740991", "0"),
        ("shift_right|9007199254740991|52", "1"),
        ("shift_right|9007199254740991|53", "0"),
        ("shift_right|5|62", "0"),
        ("shift_right|5|64", "0"),
        ("shift_right|5|9007199254740991", "0"),
        ("bytes|72,101,0,255", "Bytes(486500ff)"),
        ("bytes|", "Bytes()"),
        ("len|", "0"),
        ("len|1,2,3", "3"),
        ("at|7,8,255|2", "255"),
        ("same|1,2|1,2", "true"),
        ("same|1,2|1,2,3", "false"),
        ("same||", "true"),
        ("join|1,2|3", "Bytes(010203)"),
        ("join||", "Bytes()"),
        ("text|197,188", "tekst ż"),
        ("text|", "tekst "),
        ("text|197", "NotText"),
        ("text|237,160,128", "NotText"),
    ] {
        let o = both(&p, &["do", x]);
        assert_eq!((o.text().as_str(), o.stderr.as_str(), o.code), (&*format!("{}\n", want), "", Some(0)), "{}", x);
    }
    // Każdy nowy element liczy się z poprzedniego. Z kopią listy przy każdym kroku trwałoby to minuty.
    let start = std::time::Instant::now();
    let o = both(&p, &["do", "long|400000"]);
    assert_eq!((o.text().as_str(), o.code), ("570734 129 400001\n", Some(0)), "{}", o.stderr);
    assert!(start.elapsed().as_secs() < 60, "za wolno: {:?}", start.elapsed());
    // Błędy programu.
    for (x, want) in [
        ("bit_and|-1|3", bits("bit_and", "-1", "3")),
        ("bit_or|3|-1", bits("bit_or", "3", "-1")),
        ("bit_xor|-5|-6", bits("bit_xor", "-5", "-6")),
        ("shift_left|-1|1", bits("shift_left", "-1", "1")),
        ("shift_left|1|-1", bits("shift_left", "1", "-1")),
        ("shift_right|-8|1", bits("shift_right", "-8", "1")),
        ("shift_right|8|-1", bits("shift_right", "8", "-1")),
        ("shift_left|1|53", format!("{}: 9007199254740992", over)),
        ("shift_left|4503599627370496|1", format!("{}: 9007199254740992", over)),
        ("shift_left|1|62", format!("{}: 4611686018427387904", over)),
        ("shift_left|1|63", over.to_string()),
        ("shift_left|3|62", over.to_string()),
        ("shift_left|1|64", over.to_string()),
        ("shift_left|1|9007199254740991", over.to_string()),
        ("bytes|1,256", "bytes: 256 nie jest liczbą od 0 do 255".into()),
        ("bytes|-1", "bytes: -1 nie jest liczbą od 0 do 255".into()),
        ("at|7,8|2", "at: indeks 2 poza bajtami o długości 2".into()),
        ("at|7,8|-1", "at: indeks -1 poza bajtami o długości 2".into()),
        ("at||0", "at: indeks 0 poza bajtami o długości 0".into()),
    ] {
        let o = both(&p, &["do", x]);
        assert_eq!((o.text().as_str(), o.code), ("", Some(1)), "{}", x);
        assert_eq!(bare(&o.stderr), format!("błąd programu: {}\n", want), "{}", x);
    }
    let _ = fs::remove_dir_all(&p);
}

#[test]
fn przyklady_projektu() {
    let p = project("bajty", "przyklady");
    for args in [&["check"][..], &["test"], &["test", "--release"]] {
        let o = sowa(&p, args, b"");
        // W sha256 i round_all słowa przechodzą przez listę i pętlę, a tam `check` nie zna ich zakresu.
        let (notes, rest): (Vec<&str>, Vec<&str>) = o.stderr.lines().partition(|l| l.starts_with("uwaga: ") && l.contains(": rotr ma parametr x: Word32, a nie wiadomo, czy "));
        let want = if args == ["check"] { 4 } else { 0 };
        assert_eq!((o.code, notes.len(), rest), (Some(0), want, vec![]), "{:?}: {}", args, o.text());
    }
    let _ = fs::remove_dir_all(&p);
}

// JSON nie ma bajtów, więc to_json mówi, na co je zamienić, także gdy są w środku rekordu albo listy.
#[test]
fn bajty_w_json_to_blad_z_podpowiedzia() {
    let toml = "[project]\nname = \"json\"\nsrc = \"src\"\nimpl = \"impl\"\ndocs = \"docs\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n\n[resources.test]\nterminal = { type = \"Terminal\" }\n";
    let main = "type Photo\n  name: String\n  data: Bytes\n\nfn main(terminal: Terminal)\n";
    let code = r#"fn main(terminal: Terminal)
  match terminal.args()
    ["hex"] => terminal.write(to_json(to_hex(to_bytes("ż"))) + "\n")
    ["rekord"] => terminal.write(to_json(Photo(name: "x", data: to_bytes("a"))))
    ["lista"] => terminal.write(to_json([to_bytes("a")]))
    _ => terminal.write(to_json(to_bytes("a")))
"#;
    let p = built(files("bajty-json", &[("sowa.toml", toml), ("src/main.sowa", main), ("impl/main.impl.sowa", code), ("docs/README.md", "# JSON\n")]));
    let o = both(&p, &["hex"]);
    assert_eq!((o.text().as_str(), o.code), ("\"c5bc\"\n", Some(0)), "{}", o.stderr);
    for x in ["rekord", "lista", "same"] {
        let o = both(&p, &[x]);
        assert_eq!((o.text().as_str(), o.code), ("", Some(1)), "{}", x);
        assert_eq!(bare(&o.stderr), "błąd programu: Bytes nie da się zapisać w JSON (zamień przez to_hex albo to_text)\n", "{}", x);
    }
    let _ = fs::remove_dir_all(&p);
}

// slice: fragment od `from` do `to` (bez `to`); zły zakres kończy program.
#[test]
fn fragment_bajtow() {
    let imp = r#"fn main(terminal: Terminal)
  match terminal.args()
    [a, b] => terminal.write(shown(to_bytes("żółw"), parse_int(a) as Int or 0, parse_int(b) as Int or 0) + "\n")
    _ => terminal.write("?\n")

fn shown(b: Bytes, from: Int, to: Int) -> String
  part = slice(b, from, to)
  text = to_text(slice(b, from, to)) as String or "nie tekst"
  longer = bytes([1]) + slice(b, from, to)
  return to_hex(part) + " " + text + " " + to_hex(longer)
"#;
    let dir = built(files("slice", &[("sowa.toml", "[project]\nname = \"slice\"\n"), ("src/main.sowa", "fn main(terminal: Terminal)\n"), ("impl/main.impl.sowa", imp)]));
    for (args, want) in [(["0", "7"], "c5bcc3b3c58277 żółw 01c5bcc3b3c58277\n"), (["0", "2"], "c5bc ż 01c5bc\n"), (["1", "3"], "bcc3 nie tekst 01bcc3\n"), (["7", "7"], "  01\n")] {
        let o = both(&dir, &args);
        assert_eq!((o.text().as_str(), o.code), (want, Some(0)), "{}", o.stderr);
    }
    for args in [["3", "2"], ["0", "8"], ["8", "8"]] {
        assert_eq!(both(&dir, &args).code, Some(1), "{args:?}");
    }
}
