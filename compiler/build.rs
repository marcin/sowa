// Runtime wygenerowanych programów jako gotowa biblioteka wewnątrz `sowa`. Dzięki temu pierwsze
// `sowa build` nie kompiluje runtime. Biblioteka działa tylko z tym samym rustc, więc obok jest zapisana
// jego wersja; przy innym rustc runtime kompiluje sowa (src/rust.rs) z tymi samymi flagami.

use std::path::Path;
use std::process::Command;

const FLAGS: &str = "--edition=2021 -O -C codegen-units=1 --crate-type=rlib --crate-name sowa_rt";

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=src/runtime.rs");
    println!("cargo::rustc-env=SOWA_RT_FLAGS={}", FLAGS);
    let rustc = std::env::var("RUSTC").unwrap();
    let out = std::env::var("OUT_DIR").unwrap();
    let ver = Command::new(&rustc).arg("-vV").output().expect("rustc -vV");
    std::fs::write(Path::new(&out).join("rustc.txt"), ver.stdout).unwrap();
    // Względna nazwa źródła i ten sam katalog co w rust.rs: biblioteka nie zawiera ścieżek z dysku.
    std::fs::copy("src/runtime.rs", Path::new(&out).join("sowa_rt.rs")).unwrap();
    let ok = Command::new(&rustc)
        .current_dir(&out)
        .args(FLAGS.split(' '))
        .args(["-o", "libsowa_rt.rlib", "sowa_rt.rs"])
        .status()
        .expect("rustc");
    assert!(ok.success(), "rustc nie skompilował src/runtime.rs");
}
