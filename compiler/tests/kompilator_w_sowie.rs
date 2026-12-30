// Kompilator napisany w Sowie (compiler-sowa/) musi robić to samo co ten w Ruście: zbudować sam siebie
// i przykłady, z tym samym plikiem programu co do bajtu i z tymi samymi komunikatami.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const RUST: &str = env!("CARGO_BIN_EXE_sowa");

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn run(program: &Path, args: &[&str], dir: &Path) -> Output {
    Command::new(program).args(args).current_dir(dir).output().unwrap_or_else(|e| panic!("{}: {e}", program.display()))
}

fn text(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

#[test]
fn sprawdzenie_i_przyklady() {
    for command in ["check", "test"] {
        let o = run(Path::new(RUST), &[command, "compiler-sowa"], &repo());
        assert!(o.status.success(), "sowa {command} compiler-sowa:\n{}", text(&o));
    }
}

// Własny generator kodu działa na razie tylko na macOS na Apple Silicon.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod bootstrap {
    use super::*;
    use std::fs;

    fn copy(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap().map(|e| e.unwrap()) {
            if entry.file_name() == ".sowa" {
                continue;
            }
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy(&entry.path(), &target);
            } else {
                fs::copy(entry.path(), &target).unwrap();
            }
        }
    }

    // Buduje projekt i oddaje program (albo nic, gdy się nie zbudował), kod i komunikaty.
    fn build(compiler: &Path, project: &str, dir: &Path) -> (Option<Vec<u8>>, Option<i32>, String) {
        let app = dir.join(project).join(".sowa/app");
        let _ = fs::remove_file(&app);
        let o = run(compiler, &["build", "--native", project], dir);
        (fs::read(&app).ok(), o.status.code(), String::from_utf8_lossy(&o.stderr).into_owned())
    }

    #[test]
    fn buduje_sam_siebie_i_przyklady() {
        let dir = std::env::temp_dir().join(format!("sowa-bootstrap-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        copy(&repo().join("compiler-sowa"), &dir.join("compiler-sowa"));
        copy(&repo().join("examples"), &dir.join("examples"));
        let templates = dir.join("compiler-sowa/impl/templates");
        fs::create_dir_all(&templates).unwrap();
        let o = run(Path::new(RUST), &["dump", "template", "compiler-sowa/impl/templates"], &dir);
        assert!(o.status.success(), "sowa dump template:\n{}", text(&o));

        // Etap 1 buduje kompilator w Ruście, a etap 2 etap 1. Gdy są równe, każdy następny też będzie taki sam.
        let (first, _, said) = build(Path::new(RUST), "compiler-sowa", &dir);
        let first = first.unwrap_or_else(|| panic!("etap 1 się nie zbudował:\n{said}"));
        let sowa = dir.join("etap1");
        fs::copy(dir.join("compiler-sowa/.sowa/app"), &sowa).unwrap();
        let (second, _, said) = build(&sowa, "compiler-sowa", &dir);
        let second = second.unwrap_or_else(|| panic!("etap 2 się nie zbudował:\n{said}"));
        assert!(first == second, "etapy 1 i 2 się różnią");

        let mut examples: Vec<String> = fs::read_dir(dir.join("examples"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.join("sowa.toml").is_file())
            .map(|p| format!("examples/{}", p.file_name().unwrap().to_str().unwrap()))
            .collect();
        examples.sort();
        assert!(!examples.is_empty());
        for e in &examples {
            let want = build(Path::new(RUST), e, &dir);
            let got = build(&sowa, e, &dir);
            assert_eq!(got.1, want.1, "{e}: kod wyjścia\n{}", got.2);
            assert_eq!(got.2, want.2, "{e}: komunikaty");
            assert!(got.0 == want.0, "{e}: inny plik programu");
        }
        fs::remove_dir_all(&dir).unwrap();
    }
}
