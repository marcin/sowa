// Runtime wygenerowanych programów jako gotowa biblioteka wewnątrz `sowa`. Dzięki temu pierwsze
// `sowa build` nie kompiluje runtime. Biblioteka działa tylko z tym samym rustc, więc obok jest zapisana
// jego wersja; przy innym rustc runtime kompiluje sowa (src/rust.rs).

#[path = "src/rtlib.rs"]
mod rtlib;
#[path = "src/sdk.rs"]
mod sdk;

use std::path::Path;
use std::process::Command;

fn main() {
    for name in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        println!("cargo::rerun-if-env-changed={name}");
    }
    println!("cargo::rustc-check-cfg=cfg(sowa_mini)");
    println!("cargo::rustc-check-cfg=cfg(sowa_openssl)");
    println!("cargo::rustc-check-cfg=cfg(sowa_native)");
    println!("cargo::rustc-check-cfg=cfg(sowa_guard)");
    println!("cargo::rustc-check-cfg=cfg(sowa_par)");
    println!("cargo::rustc-check-cfg=cfg(sowa_back)");
    for f in ["build.rs", "src/rtlib.rs", "src/runtime.rs", "src/runtime/server.rs", "src/runtime/android.rs", "src/ministd.rs", "src/sdk.rs", "src/native/help.rs", "src/native/template.rs"] {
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
            s.spawn(|| {
                // Bez narzędzi Androida `sowa` działa, tylko nie ma `--target android`. Powód zostaje w pliku. Gdy
                // narzędzia są, a runtime się nie kompiluje, to błąd w tych plikach albo nowy Rust, więc go widać.
                let (bin, tab, why) = match android(Path::new(&rustc), Path::new(&out)) {
                    Ok((bin, tab)) => (bin, tab, String::new()),
                    Err(why) => {
                        if !MISSING.contains(&why.as_str()) {
                            println!("cargo::warning=--target android: {}", why.replace('\n', " "));
                        }
                        (vec![], vec![], why)
                    }
                };
                for (name, b) in [("android.bin", &bin[..]), ("android.tab", &tab), ("android.txt", why.as_bytes())] {
                    std::fs::write(Path::new(&out).join(name), b).unwrap();
                }
            });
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

// Czego może brakować do szablonu na Androida. Te same teksty zna tests/okno.rs.
const MISSING: [&str; 2] = ["rustup component add rust-src", "lld: Android SDK build-tools"];

// Szablon aplikacji na Androida: biblioteka, a obok tablica adresów jak w `template`, a za nimi miejsce sekcji
// sowa_tab w pliku i w pamięci. Nie potrzebuje NDK: `core` i `alloc` kompiluje ze źródeł Rusta (rust-src), linkuje
// lld z rustup albo z Android SDK, a biblioteki systemu zastępują puste pliki o tych samych nazwach, bo prawdziwe
// i tak są dopiero na telefonie.
fn android(rustc: &Path, out: &Path) -> Result<(Vec<u8>, Vec<u8>), String> {
    const TARGET: &str = "aarch64-linux-android";
    let root = Command::new(rustc).args(["--print", "sysroot"]).output().map_err(|e| e.to_string())?;
    let rust = Path::new(String::from_utf8_lossy(&root.stdout).trim()).join("lib/rustlib");
    let source = rust.join("src/rust/library");
    if !source.join("core/src/lib.rs").exists() {
        return Err(MISSING[0].into());
    }
    let linker = rust.join(std::env::var("HOST").unwrap()).join("bin/rust-lld");
    let linker = if linker.exists() { Some(linker) } else { sdk::newest("build-tools", "lld-bin/lld").map(|d| d.join("lld-bin/lld")) };
    let linker = linker.ok_or(MISSING[1])?;
    let dir = out.join("tpl-android");
    for d in ["native", "runtime"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    for (from, to) in [("native/help.rs", "native/help.rs"), ("native/template.rs", "template.rs"), ("runtime/android.rs", "runtime/android.rs"), ("ministd.rs", "ministd.rs")] {
        std::fs::copy(Path::new("src").join(from), dir.join(to)).unwrap();
    }
    std::fs::write(
        dir.join("main.rs"),
        format!(
            "#![no_std]\n{}\n#[macro_use]\nextern crate sowa_std as std;\nuse std::prelude::v1::*;\n\
             #[path = \"template.rs\"]\nmod template;\nstd::start!(template::run);\n",
            rtlib::runtime()
        ),
    )
    .unwrap();
    let run = |program: &Path, args: &[&str]| {
        // `core` i `alloc` używają tego, czego wydany Rust nie pozwala używać nikomu innemu.
        let done = Command::new(program).current_dir(&dir).args(args).env("RUSTC_BOOTSTRAP", "1").output();
        let done = done.map_err(|e| format!("{}: {e}", program.display()))?;
        let said = String::from_utf8_lossy(&done.stderr);
        if done.status.success() { Ok(()) } else { Err(format!("{}: {}", program.display(), said.trim())) }
    };
    let common = ["--target", TARGET, "-C", "opt-level=3", "-C", "codegen-units=1", "-C", "panic=abort", "-L", "."];
    let library = |name: &str, more: &[&str]| {
        let mut args = common.to_vec();
        args.extend(["--crate-type=rlib", "--crate-name", name]);
        args.extend(more);
        run(rustc, &args)
    };
    let rust_part = |name: &str, path: &str| {
        let path = source.join(path).join("src/lib.rs");
        let mut more = vec!["--edition=2024", "--cap-lints=allow", "-Z", "force-unstable-if-unmarked"];
        if name != "core" {
            more.extend(["--extern", "core"]);
        }
        if name == "alloc" {
            more.extend(["--extern", "compiler_builtins"]);
        }
        more.extend(["--cfg", "feature=\"compiler-builtins\"", "--cfg", "feature=\"unmangled-names\"", path.to_str().unwrap()]);
        library(name, &more)
    };
    rust_part("core", "core")?;
    rust_part("compiler_builtins", "compiler-builtins/compiler-builtins")?;
    rust_part("alloc", "alloc")?;
    library("sowa_std", &["--edition=2021", "ministd.rs"])?;
    std::fs::write(dir.join("empty.a"), "!<arch>\n").unwrap();
    for name in ["c", "m", "dl", "log", "android", "nativewindow", "aaudio"] {
        let (so, file) = (format!("-soname=lib{name}.so"), format!("lib{name}.so"));
        run(&linker, &["-flavor", "gnu", "-m", "aarch64elf", "-shared", &so, "-o", &file, "empty.a"])?;
    }
    let mut args = common.to_vec();
    let linker = format!("linker={}", linker.display());
    args.extend(["--edition=2021", "--cfg", "sowa_native", "--cfg", "sowa_mini", "--crate-type=cdylib", "--crate-name", "sowa_program"]);
    args.extend(["-C", "lto=fat", "-C", "strip=symbols", "-C", &linker, "-C", "linker-flavor=ld.lld"]);
    // Strony po 16 KB ma część nowych telefonów. Adresy w sowa_tab mają być od razu w pliku, a nie dopiero po
    // załadowaniu, bo czyta je `place`.
    // rustc podaje biblioteki po --as-needed, więc lld pominąłby atrapy, bo nic nie zawierają. Stąd powtórzenie.
    args.extend(["-C", "link-args=-z max-page-size=16384 --apply-dynamic-relocs --no-as-needed -lc -lm -ldl -llog -landroid -lnativewindow -laaudio", "-o", "../android.bin", "main.rs"]);
    run(rustc, &args)?;
    let bin = std::fs::read(out.join("android.bin")).unwrap();
    let tab = place(&bin).ok_or("sowa_tab")?;
    Ok((bin, tab))
}
// Adresy z biblioteki ELF: początek kodu, pomocnicy, wspólne bloki, a potem sekcja sowa_tab w pliku i w pamięci.
fn place(b: &[u8]) -> Option<Vec<u8>> {
    let word = |at: usize| Some(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?));
    let half = |at: usize| Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?) as usize);
    let (programs, sections) = (word(32)? as usize, word(40)? as usize);
    let section = |i: usize| sections + 64 * i;
    let names = word(section(half(62)?) + 24)? as usize;
    let table = (0..half(60)?).map(section).find(|at| {
        let name = names + u32::from_le_bytes(b[*at..at + 4].try_into().unwrap()) as usize;
        b[name..].starts_with(b"sowa_tab\0")
    })?;
    let (address, offset, size) = (word(table + 16)?, word(table + 24)?, word(table + 32)? as usize);
    // Program stanie za wszystkim, co system ładuje do pamięci (1 to PT_LOAD).
    let mut end = 0;
    for at in (0..half(56)?).map(|i| programs + 56 * i) {
        if b[at] == 1 && b[at + 1..at + 4] == [0; 3] {
            end = end.max(word(at + 16)? + word(at + 40)?);
        }
    }
    let mut out = (end.next_multiple_of(16384) + 16).to_le_bytes().to_vec();
    out.extend(b.get(offset as usize + 8..offset as usize + size)?);
    out.extend(offset.to_le_bytes());
    out.extend(address.to_le_bytes());
    Some(out)
}
