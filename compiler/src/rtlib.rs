// Runtime gotowych programów jako biblioteka Rusta. Kompiluje ją build.rs (wtedy jest wbudowana w `sowa`)
// albo rust.rs, gdy rustc jest inny niż ten, który zbudował `sowa`. Wspólny kod daje w obu ten sam wynik.

use std::path::Path;
use std::process::Command;

pub const RUNTIME: &str = include_str!("runtime.rs");
pub const MINISTD: &str = include_str!("ministd.rs");

// Rodzaje biblioteki:
// - unwind: rozwija stos przy panice, bo panika w obsłudze żądania nie zatrzymuje serwera (Server),
// - abort: bez rozwijania stosu, bo panika i tak kończy program,
// - mini: jak abort, a w miejscu `std` jest ministd.rs. Tylko na macOS (na innych systemach nie było to
//   sprawdzone) i tylko dla programów bez zasobów Server i Files, które potrzebują więcej ze `std`.
pub const KINDS: [&str; 3] = ["unwind", "abort", "mini"];
pub const HAS_MINI: bool = cfg!(target_os = "macos");

// Biblioteki w kolejności kompilacji: nazwa, kod i flagi rustc.
pub fn crates(kind: &str) -> Vec<(&'static str, String, String)> {
    let panic = if kind == "unwind" { "unwind" } else { "abort" };
    let flags = |name: &str| {
        format!("--edition=2021 -O -C codegen-units=1 -C embed-bitcode=no -C panic={panic} --crate-type=rlib --crate-name {name}")
    };
    if kind != "mini" {
        return vec![("sowa_rt", RUNTIME.into(), flags("sowa_rt"))];
    }
    let code = format!("#![no_std]\n{RUNTIME}\n#[macro_use]\nextern crate sowa_std as std;\nuse std::prelude::v1::*;\n");
    vec![("sowa_std", MINISTD.into(), flags("sowa_std")), ("sowa_rt", code, flags("sowa_rt") + " --cfg sowa_mini -L .")]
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
            return Err(format!("rustc nie skompilował {}", src.display()));
        }
    }
    Ok(())
}
