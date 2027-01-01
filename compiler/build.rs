// Runtime wygenerowanych programów jako gotowa biblioteka wewnątrz `sowa`. Dzięki temu pierwsze
// `sowa build` nie kompiluje runtime. Biblioteka działa tylko z tym samym rustc, więc obok jest zapisana
// jego wersja; przy innym rustc runtime kompiluje sowa (src/rust.rs).

#[path = "src/rtlib.rs"]
mod rtlib;

use std::path::Path;
use std::process::Command;

fn main() {
    println!("cargo::rustc-check-cfg=cfg(sowa_mini)");
    println!("cargo::rustc-check-cfg=cfg(sowa_openssl)");
    println!("cargo::rustc-check-cfg=cfg(sowa_native)");
    println!("cargo::rustc-check-cfg=cfg(sowa_guard)");
    println!("cargo::rustc-check-cfg=cfg(sowa_par)");
    println!("cargo::rustc-check-cfg=cfg(sowa_back)");
    for f in ["build.rs", "src/rtlib.rs", "src/runtime.rs", "src/runtime/server.rs", "src/ministd.rs", "src/native/help.rs", "src/native/template.rs"] {
        println!("cargo::rerun-if-changed={f}");
    }
    let rustc = std::env::var("RUSTC").unwrap();
    let out = std::env::var("OUT_DIR").unwrap();
    let ver = Command::new(&rustc).arg("-vV").output().expect("rustc -vV");
    std::fs::write(Path::new(&out).join("rustc.txt"), ver.stdout).unwrap();
    // Własny generator kodu zna na razie tylko ten system i procesor. Szablony trzeba tu też uruchomić.
    let target = |k: &str| std::env::var(format!("CARGO_CFG_TARGET_{k}")).unwrap_or_default();
    let native = target("OS") == "macos" && target("ARCH") == "aarch64" && std::env::var("HOST") == std::env::var("TARGET");
    if native {
        println!("cargo::rustc-cfg=sowa_native");
    }
    std::thread::scope(|s| {
        if native {
            for mini in [true, false] {
                let (rustc, out) = (Path::new(&rustc), Path::new(&out));
                s.spawn(move || template(rustc, out, mini));
            }
        }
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

// Szablon programu dla native/image.rs: `OUT_DIR/{mini,full}.bin` i obok `.tab` z adresami (u64): początek
// kodu, a potem pomocnicy w kolejności help::TABLE.
fn template(rustc: &Path, out: &Path, mini: bool) {
    let name = if mini { "mini" } else { "full" };
    let dir = out.join(format!("tpl-{name}"));
    std::fs::create_dir_all(dir.join("native")).unwrap();
    std::fs::copy("src/native/help.rs", dir.join("native/help.rs")).unwrap();
    std::fs::copy("src/native/template.rs", dir.join("template.rs")).unwrap();
    let run = |args: &[&str]| {
        let status = Command::new(rustc).current_dir(&dir).args(args).status().expect("rustc");
        assert!(status.success(), "rustc nie skompilował szablonu {name}");
    };
    let common = ["--edition=2021", "-C", "opt-level=3", "-C", "codegen-units=1", "--cfg", "sowa_native"];
    // Stos taki jak w programach z rust.rs: rekurencja działa tak samo głęboko.
    let link = ["-C", "lto=fat", "-C", "strip=symbols", "-C", "link-arg=-Wl,-stack_size,0x20000000", "-o", "../"];
    let module = "#[path = \"template.rs\"]\nmod template;";
    let bin = format!("../{name}.bin");
    let mut args: Vec<&str> = common.to_vec();
    args.extend(&link[..link.len() - 1]);
    args.extend([bin.as_str(), "--crate-name", "sowa_program", "main.rs"]);
    let code = if mini {
        std::fs::write(dir.join("ministd.rs"), rtlib::MINISTD).unwrap();
        let mut lib: Vec<&str> = common.to_vec();
        lib.extend(["-C", "panic=abort", "--crate-type=rlib", "--crate-name", "sowa_std", "ministd.rs"]);
        run(&lib);
        args.extend(["-C", "panic=abort", "--cfg", "sowa_mini", "-L", "."]);
        format!(
            "#![no_std]\n#![no_main]\n{}\n#[macro_use]\nextern crate sowa_std as std;\nuse std::prelude::v1::*;\n\
             {module}\nstd::start!(template::run);\n",
            rtlib::runtime()
        )
    } else {
        args.extend(["-C", "panic=unwind"]);
        format!("{}\n{module}\nfn main() {{\n    template::run()\n}}\n", rtlib::runtime())
    };
    std::fs::write(dir.join("main.rs"), code).unwrap();
    run(&args);
    let got = Command::new(out.join(format!("{name}.bin"))).output().expect("szablon");
    assert!(got.status.success(), "szablon {name} nie wypisał adresów: {:?}", got);
    let table: Vec<u8> = String::from_utf8(got.stdout).unwrap().lines().flat_map(|l| l.parse::<u64>().unwrap().to_le_bytes()).collect();
    std::fs::write(out.join(format!("{name}.tab")), table).unwrap();
}
