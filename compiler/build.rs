// Runtime wygenerowanych programów jako gotowa biblioteka wewnątrz `sowa`. Dzięki temu pierwsze
// `sowa build` nie kompiluje runtime. Biblioteka działa tylko z tym samym rustc, więc obok jest zapisana
// jego wersja; przy innym rustc runtime kompiluje sowa (src/rust.rs).

#[path = "src/rtlib.rs"]
mod rtlib;

use std::path::Path;
use std::process::Command;

fn main() {
    println!("cargo::rustc-check-cfg=cfg(sowa_mini)");
    for f in ["build.rs", "src/rtlib.rs", "src/runtime.rs", "src/ministd.rs"] {
        println!("cargo::rerun-if-changed={f}");
    }
    let rustc = std::env::var("RUSTC").unwrap();
    let out = std::env::var("OUT_DIR").unwrap();
    let ver = Command::new(&rustc).arg("-vV").output().expect("rustc -vV");
    std::fs::write(Path::new(&out).join("rustc.txt"), ver.stdout).unwrap();
    std::thread::scope(|s| {
        for kind in rtlib::KINDS {
            let (rustc, dir) = (Path::new(&rustc), Path::new(&out).join(kind));
            s.spawn(move || {
                let mut have = vec![];
                if kind != "mini" || rtlib::HAS_MINI {
                    rtlib::build(rustc, &dir, kind).unwrap();
                    have = rtlib::crates(kind);
                }
                // Biblioteka, której dany rodzaj nie ma, to pusty plik.
                std::fs::create_dir_all(&dir).unwrap();
                for name in ["sowa_std", "sowa_rt"] {
                    if !have.iter().any(|c| c.0 == name) {
                        std::fs::write(dir.join(format!("lib{name}.rlib")), "").unwrap();
                    }
                }
            });
        }
    });
}
