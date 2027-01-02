// Runtime gotowych programów jako biblioteka Rusta. Kompiluje ją build.rs (wtedy jest wbudowana w `sowa`)
// albo rust.rs, gdy rustc jest inny niż ten, który zbudował `sowa`. Wspólny kod daje w obu ten sam wynik.

use std::path::Path;
use std::process::Command;

// runtime.rs, a w nim, w miejscu `mod server;`, treść tego modułu. Biblioteka i szablon programu to jeden plik,
// więc kod nie zależy od tego, na ile plików jest podzielony tutaj.
pub fn runtime() -> &'static str {
    static TEXT: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        let server = format!("\nmod server {{\n{}}}\n", include_str!("runtime/server.rs"));
        include_str!("runtime.rs").replacen("\nmod server;\n", &server, 1)
    });
    &TEXT
}
pub const MINISTD: &str = include_str!("ministd.rs");

// Rodzaje biblioteki:
// - unwind: rozwija stos przy panice, bo panika w obsłudze żądania nie zatrzymuje serwera (Server),
// - back: jak unwind, a `threads.map` liczy na osobnych wątkach, gdy serwer obsługuje inne żądania. Tylko dla
//   serwerów, które go używają, bo liczniki odwołań są tu trochę droższe,
// - abort: bez rozwijania stosu, bo panika i tak kończy program,
// - mini: jak abort, a w miejscu `std` jest ministd.rs. Tylko na macOS (na innych systemach nie było to
//   sprawdzone) i tylko dla programów bez zasobów Server, Files i ExecutableFiles, które potrzebują więcej ze `std`,
// - wasm: jak abort, dla `sowa build --target wasm`. Nie ma go na tej liście, bo nie jest wbudowany w `sowa`:
//   rustc, który buduje `sowa`, nie musi mieć biblioteki standardowej dla WebAssembly. Kompiluje się w .sowa/.
pub const KINDS: [&str; 4] = ["unwind", "back", "abort", "mini"];
pub const HAS_MINI: bool = cfg!(target_os = "macos");
pub const WASM: &str = "wasm32-wasip1";

// Czy program z tą biblioteką rozwija stos przy panice.
pub fn unwinds(kind: &str) -> bool {
    matches!(kind, "unwind" | "back")
}

// Biblioteki w kolejności kompilacji: nazwa, kod i flagi rustc.
pub fn crates(kind: &str) -> Vec<(&'static str, String, String)> {
    let panic = if unwinds(kind) { "unwind" } else { "abort" };
    let flags = |name: &str| {
        format!("--edition=2021 -O -C codegen-units=1 -C embed-bitcode=no -C panic={panic} --crate-type=rlib --crate-name {name}")
    };
    if kind != "mini" {
        let more = match kind {
            "abort" => " --cfg sowa_par".to_string(),
            "back" => " --cfg sowa_par --cfg sowa_back".to_string(),
            "wasm" => format!(" --target {WASM}"),
            // W serwerze pętle równoległe zabierałyby czas innym żądaniom.
            _ => String::new(),
        };
        return vec![("sowa_rt", runtime().into(), flags("sowa_rt") + &more)];
    }
    let code = format!("#![no_std]\n{}\n#[macro_use]\nextern crate sowa_std as std;\nuse std::prelude::v1::*;\n", runtime());
    vec![("sowa_std", MINISTD.into(), flags("sowa_std")), ("sowa_rt", code, flags("sowa_rt") + " --cfg sowa_mini --cfg sowa_par -L .")]
}

// Kompiluje biblioteki do katalogu `dir`. Względne nazwy plików: biblioteka nie zawiera ścieżek z dysku.
pub fn build(rustc: &Path, dir: &Path, kind: &str) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
    for (name, code, flags) in crates(kind) {
        let src = dir.join(format!("{name}.rs"));
        std::fs::write(&src, code).map_err(|e| format!("{}: {}", src.display(), e))?;
        let mut cmd = Command::new(rustc);
        cmd.current_dir(dir).args(flags.split(' ')).arg(format!("{name}.rs"));
        if !cmd.status().map_err(|e| format!("rustc: {}", e))?.success() {
            // Ten plik czyta też build.rs, więc nie ma tu t! z runtime.rs.
            let pl = std::env::var("SOWA_LANG").is_ok_and(|l| l == "pl");
            return Err(format!("rustc {} {}", if pl { "nie skompilował" } else { "did not compile" }, src.display()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::runtime::{Str, sha_blocks, sha_plain, split_, utf8};

    // Na procesorze bez instrukcji SHA-256 liczy zwykły kod, a testy programów go wtedy nie sprawdzają.
    #[test]
    fn sha256_bez_instrukcji_procesora() {
        let data: Vec<u8> = (0..64 * 9).map(|i| (i * 7 % 251) as u8).collect();
        for n in 0..=9 {
            let (mut a, mut b) = ([7u32; 8], [7u32; 8]);
            sha_blocks(&mut a, &data[..64 * n]);
            sha_plain(&mut b, &data[..64 * n]);
            assert_eq!(a, b, "{n}");
        }
        let (mut s, mut abc) = ([0x6a09e667u32, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19], [0; 64]);
        abc[..4].copy_from_slice(b"abc\x80");
        abc[63] = 24;
        sha_plain(&mut s, &abc);
        assert_eq!(s, [0xba7816bf, 0x8f01cfea, 0x414140de, 0x5dae2223, 0xb00361a3, 0x96177a9c, 0xb410ff61, 0xf20015ad]);
    }

    // Kawałki poprawnych i zepsutych znaków w losowej kolejności: utf8 musi dać to samo co biblioteka Rusta.
    #[test]
    fn utf8_jak_w_ruscie() {
        let bits: [&[u8]; 24] = [
            b"a", b"zwykly tekst ", b"0123456789abcdefghijklmnopqrstuvwxyz", "ą".as_bytes(), "€".as_bytes(), "😀".as_bytes(),
            "\u{7ff}\u{800}".as_bytes(), "\u{ffff}\u{10000}".as_bytes(), "\u{10ffff}".as_bytes(), "\u{d7ff}\u{e000}".as_bytes(),
            b"\x80", b"\xc0\x80", b"\xc1\xbf", b"\xc3", b"\xe0\x80\x80", b"\xe0\x9f\xbf", b"\xe2\x82", b"\xed\xa0\x80", b"\xf0\x80\x80\x80",
            b"\xf0\x9f\x98", b"\xf4\x90\x80\x80", b"\xf5\x80\x80\x80", b"\xff", b"\xe2\x82\xac\x80",
        ];
        let mut r = 7u64;
        let mut next = |n: usize| {
            r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (r >> 33) as usize % n
        };
        let (mut good, mut bad) = (0, 0);
        for round in 0..40_000 {
            let mut b = vec![b' '; next(70)];
            // Najwyżej jeden zepsuty kawałek, żeby wynik zależał właśnie od niego.
            let at = next(40);
            for k in 0..40 {
                b.extend_from_slice(if k == at && round % 2 == 0 { bits[next(24)] } else { bits[next(10)] });
            }
            b.truncate(b.len() - next(6));
            let want = std::str::from_utf8(&b).is_ok();
            assert_eq!(utf8(&b), want, "{b:?}");
            *if want { &mut good } else { &mut bad } += 1;
        }
        assert!(good > 5_000 && bad > 5_000);
    }

    #[test]
    fn split_jak_w_ruscie() {
        for n in 0..300 {
            for step in [1, 2, 7, 40] {
                let t: String = (0..n).map(|i| if i % step == step - 1 { ',' } else { 'x' }).collect();
                let got: Vec<String> = split_(&Str::new(&t), ",").iter().map(|x| x.to_string()).collect();
                assert_eq!(got, t.split(',').collect::<Vec<_>>());
            }
        }
    }
}
