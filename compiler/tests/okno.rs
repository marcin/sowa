// Uprawnienie Window. Prawdziwego okna te testy nie otwierają: `sowa test` ma okno, którego nie widać,
// a program kończy się błędem, zanim cokolwiek pokaże.
mod wspolne;
use std::fs;
use std::path::{Path, PathBuf};
use wspolne::*;

const TOML: &str = "[project]\nname = \"okno\"\n";
const MAIN: &str = "fn main(window: Window, terminal: Terminal)\n";

fn project_with(name: &str, toml: &str, body: &str, tests: &str) -> PathBuf {
    let code = format!("{}{}", MAIN, body);
    let mut all = vec![("sowa.toml", toml), ("src/main.sowa", MAIN), ("impl/main.impl.sowa", &code), ("docs/README.md", "# O\n")];
    if !tests.is_empty() {
        all.push(("tests/main.test.sowa", tests));
    }
    files(name, &all)
}

fn check(dir: &Path) -> (Option<i32>, Vec<String>) {
    let out = sowa(dir, &["check"], b"");
    (out.code, out.stderr.lines().filter_map(|l| l.strip_prefix("błąd: ")).map(String::from).collect())
}

#[test]
fn w_testach_petla_przechodzi_raz() {
    let body = r#"  window.set_title("Próba")
  var frames = 0
  while window.is_open()
    window.show([255, 0, 16777215, 1, 2, 3], 3)
    frames = frames + 1
    terminal.write(join(window.pressed() + window.held(), ",") + to_string(frames + len(window.touched() + window.fingers())))
  size = window.size()
  terminal.write(" koniec " + to_string(size.width) + "x" + to_string(size.height) + " " + window.language())
  window.share("https://webid.pl/graj#abc")
  terminal.write("[" + window.opened_link() + "]")
"#;
    let tests = "test Jedna klatka\n  r = run_main()\n  r.code == 0\n  r.output == \"1 koniec 1280x720 en[]\"\n";
    let dir = project_with("okno-testy", TOML, body, tests);
    assert_eq!(check(&dir), (Some(0), vec![]));
    for args in [&["test"][..], &["test", "--release"]] {
        let out = sowa(&dir, args, b"");
        assert_eq!(out.code, Some(0), "{:?}: {}{}", args, out.text(), out.stderr);
    }
    fs::remove_dir_all(dir).unwrap();
}

// Sama budowa: uruchamia ją dopiero symulator albo telefon.
#[cfg(sowa_native)]
#[test]
fn aplikacja_na_iphone() {
    let dir = project_with("okno-ios", "[project]\nname = \"Moje_okno\"\n", "  window.show([0], 1)\n  terminal.write(\"x\")\n", "");
    for (target, platform) in [("ios", 2), ("ios-simulator", 7)] {
        let out = sowa(&dir, &["build", "--target", target], b"");
        assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
        let app = dir.join(".sowa/ios/Moje_okno.app");
        let plist = fs::read_to_string(app.join("Info.plist")).unwrap();
        // Identyfikator i początek linku, którym można otworzyć aplikację.
        assert!(plist.contains("<string>app.sowa.Moje-okno</string>") && plist.contains("<array><string>moje-okno</string></array>"), "{}", plist);
        // LC_BUILD_VERSION: numer polecenia, jego długość i platforma.
        let exe = fs::read(app.join("Moje_okno")).unwrap();
        let wanted: Vec<u8> = [0x32u32, 32, platform].iter().flat_map(|x| x.to_le_bytes()).collect();
        assert!(exe[..4096].windows(12).any(|w| w == wanted), "{}", target);
        let sign = std::process::Command::new("codesign").arg("--verify").arg(&app).output().unwrap();
        assert!(sign.status.success(), "{}", String::from_utf8_lossy(&sign.stderr));
    }
    // Ikona z assets/: w aplikacji jest w kilku rozmiarach, a zła to błąd.
    let app = dir.join(".sowa/ios/Moje_okno.app");
    let plist = || fs::read_to_string(app.join("Info.plist")).unwrap().contains("CFBundleIcons");
    assert!(!plist());
    let tetris = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/tetris/assets/icon.png");
    fs::create_dir(dir.join("assets")).unwrap();
    fs::copy(&tetris, dir.join("assets/icon.png")).unwrap();
    let out = sowa(&dir, &["build", "--target", "ios"], b"");
    assert_eq!((out.code, plist()), (Some(0), true), "{}", out.stderr);
    for (name, side) in [("icon60x60@2x", 120u32), ("icon60x60@3x", 180), ("icon76x76@2x~ipad", 152), ("icon83.5x83.5@2x~ipad", 167)] {
        let b = fs::read(app.join(format!("{name}.png"))).unwrap();
        assert_eq!([&b[16..20], &b[20..24]], [side.to_be_bytes(); 2], "{}", name);
    }
    let mut wide = fs::read(&tetris).unwrap();
    wide[16..20].copy_from_slice(&1023u32.to_be_bytes());
    for bad in [&wide[..], b"GIF89a", b""] {
        fs::write(dir.join("assets/icon.png"), bad).unwrap();
        let out = sowa(&dir, &["build", "--target", "ios"], b"");
        assert_eq!((out.code, out.stderr.contains("ikona aplikacji musi być kwadratowym PNG")), (Some(1), true), "{}", out.stderr);
    }
    fs::remove_file(dir.join("assets/icon.png")).unwrap();
    assert_eq!(sowa(&dir, &["build", "--target", "ios"], b"").code, Some(0));
    assert_eq!((plist(), app.join("icon60x60@2x.png").exists()), (false, false));
    fs::remove_dir_all(&dir).unwrap();
    let dir = files("okno-ios-bez", &[("sowa.toml", TOML), ("src/main.sowa", "fn main(terminal: Terminal)\n"), ("impl/main.impl.sowa", "fn main(terminal: Terminal)\n  terminal.write(\"x\")\n"), ("docs/README.md", "# O\n")]);
    let out = sowa(&dir, &["build", "--target", "ios"], b"");
    assert_eq!((out.code, out.stderr.contains("--target ios: aplikacja potrzebuje zasobu Window")), (Some(1), true), "{}", out.stderr);
    fs::remove_dir_all(dir).unwrap();
    // Files zapisuje w danych aplikacji, więc dir nie może z nich wychodzić. Innych zasobów jeszcze nie ma.
    for (ty, settings, text, error) in [
        ("Files", "dir = \"dane\"", "\"b\"", ""),
        ("Files", "dir = \"../dane\"", "\"b\"", "dir zasobu own musi leżeć w aplikacji, np. dir = \"dane\""),
        ("Files", "dir = \"/dane\"", "\"b\"", "dir zasobu own musi leżeć w aplikacji"),
        ("ExecutableFiles", "dir = \"dane\"", "to_bytes(\"b\")", "ExecutableFiles jeszcze nie działa na iPhonie"),
    ] {
        let toml = format!("{}\n[resources]\nown = {{ type = \"{}\", {} }}\n", TOML, ty, settings);
        let main = format!("fn main(window: Window, own: {})\n", ty);
        let code = format!("{}  if own.write(\"a\", {}) is FileSaved\n    window.show([0], 1)\n", main, text);
        let dir = files("okno-ios-pliki", &[("sowa.toml", &toml), ("src/main.sowa", &main), ("impl/main.impl.sowa", &code), ("docs/README.md", "# O\n")]);
        let out = sowa(&dir, &["build", "--target", "ios"], b"");
        assert_eq!((out.code, out.stderr.contains(error)), (Some(!error.is_empty() as i32), true), "{}", out.stderr);
        fs::remove_dir_all(dir).unwrap();
    }
}

// Sama budowa: uruchamia ją dopiero emulator albo telefon.
#[cfg(sowa_native)]
#[test]
fn aplikacja_na_androida() {
    let build = |dir: &Path| sowa(dir, &["build", "--target", "android"], b"");
    let dir = files("okno-android-bez", &[("sowa.toml", TOML), ("src/main.sowa", "fn main(terminal: Terminal)\n"), ("impl/main.impl.sowa", "fn main(terminal: Terminal)\n  terminal.write(\"x\")\n"), ("docs/README.md", "# O\n")]);
    let out = build(&dir);
    assert_eq!((out.code, out.stderr.contains("--target android: aplikacja potrzebuje zasobu Window")), (Some(1), true), "{}", out.stderr);
    fs::remove_dir_all(dir).unwrap();
    let toml = format!("{}\n[resources]\nown = {{ type = \"Files\", dir = \"dane\" }}\n", TOML);
    let main = "fn main(window: Window, own: Files)\n";
    let code = format!("{}  window.show([len(own.list(\"\") as List<String> or [])], 1)\n", main);
    let dir = files("okno-android-pliki", &[("sowa.toml", &toml), ("src/main.sowa", main), ("impl/main.impl.sowa", &code), ("docs/README.md", "# O\n")]);
    let out = build(&dir);
    assert_eq!((out.code, out.stderr.contains("--target android: Files jeszcze nie działa na Androidzie")), (Some(1), true), "{}", out.stderr);
    fs::remove_dir_all(dir).unwrap();

    let main = "fn main(window: Window, speaker: Speaker, terminal: Terminal)\n";
    let code = format!("{}  window.show([0], 1)\n  speaker.play([0])\n  terminal.write(\"x\")\n", main);
    let dir = files("okno-android", &[("sowa.toml", "[project]\nname = \"moje-okno\"\n"), ("src/main.sowa", main), ("impl/main.impl.sowa", &code), ("docs/README.md", "# O\n")]);
    let out = build(&dir);
    // Bez Android SDK albo źródeł Rusta nie ma czego dalej sprawdzać, a te komunikaty to dobry wynik. Każdy inny
    // powód, np. runtime, który się nie kompiluje (build.rs), to błąd.
    if ["rustup component add rust-src", "lld: Android SDK build-tools", "potrzebuje Android SDK"].iter().any(|m| out.stderr.contains(m)) {
        eprintln!("{}", out.stderr);
        return fs::remove_dir_all(dir).unwrap();
    }
    assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
    let unzip = |args: &[&str]| std::process::Command::new("unzip").args(args).current_dir(dir.join(".sowa/android")).output().unwrap().stdout;
    let list = || String::from_utf8(unzip(&["-Z1", "moje-okno.apk"])).unwrap();
    assert!(!list().contains("res/"), "{}", list());
    // Biblioteka dla procesora ARM64 (183), bez kompresji i od granicy strony, bo system czyta ją prosto z APK.
    let so = unzip(&["-p", "moje-okno.apk", "lib/arm64-v8a/libmoje-okno.so"]);
    assert_eq!((&so[..5], so[18]), (&b"\x7fELF\x02"[..], 183));
    let apk = fs::read(dir.join(".sowa/android/moje-okno.apk")).unwrap();
    let at = apk.windows(64).position(|w| w == &so[..64]).unwrap();
    assert_eq!(at % 16384, 0);
    // W nazwie pakietu nie może być `-`. Teksty manifestu są w UTF-16.
    let manifest = unzip(&["-p", "moje-okno.apk", "AndroidManifest.xml"]);
    // Nazwa pakietu i początek linku, którym można otworzyć aplikację.
    for text in ["app.sowa.moje_okno", "\u{9}moje-okno\0", "android.intent.action.VIEW"] {
        let wanted: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert!(manifest.windows(wanted.len()).any(|w| w == wanted), "{}", text);
    }
    // Żadna zmiana w telefonie nie zamyka aplikacji: wszystkie bity configChanges, każdy to jedna zmiana.
    assert!(manifest.windows(4).any(|w| w == 0xd000_ffffu32.to_le_bytes()));
    // Ikona z assets/: jest w aplikacji, zła to błąd, a po usunięciu znika.
    fs::create_dir(dir.join("assets")).unwrap();
    fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/tetris/assets/icon.png"), dir.join("assets/icon.png")).unwrap();
    let out = build(&dir);
    assert_eq!((out.code, list().contains("picture.png")), (Some(0), true), "{}{}", out.stderr, list());
    fs::write(dir.join("assets/icon.png"), b"GIF89a").unwrap();
    let out = build(&dir);
    assert_eq!((out.code, out.stderr.contains("ikona aplikacji musi być kwadratowym PNG")), (Some(1), true), "{}", out.stderr);
    fs::remove_file(dir.join("assets/icon.png")).unwrap();
    let out = build(&dir);
    assert_eq!((out.code, list().contains("res/")), (Some(0), false), "{}", out.stderr);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn zly_obraz_to_blad_programu() {
    let cases = [
        ("[\"a\"], 1", "kolor 0 to \"a\", a ma być liczbą od 0 do 16777215"),
        ("[], 1", "0 kolorów nie da się ułożyć w pełne wiersze o szerokości 1"),
        ("[1, 2, 3], 2", "3 kolorów nie da się ułożyć w pełne wiersze o szerokości 2"),
        ("[1], 0", "1 kolorów nie da się ułożyć w pełne wiersze o szerokości 0"),
        ("[1, 2], -1", "2 kolorów nie da się ułożyć w pełne wiersze o szerokości -1"),
        ("[0, 16777216], 1", "kolor 1 to 16777216, a ma być liczbą od 0 do 16777215"),
        ("[-1], 1", "kolor 0 to -1, a ma być liczbą od 0 do 16777215"),
    ];
    let mut body = String::from("  which = terminal.read()\n");
    for (i, (args, _)) in cases.iter().enumerate() {
        body += &format!("  if which == \"{}\"\n    window.show({})\n", i, args);
    }
    let dir = project_with("okno-obraz", TOML, &body, "");
    let exes = build(&dir);
    for (i, (args, want)) in cases.iter().enumerate() {
        let input = i.to_string();
        let mut all = vec![sowa(&dir, &["run"], input.as_bytes())];
        all.extend(exes.iter().map(|e| run(std::process::Command::new(e), input.as_bytes())));
        let want = format!("window.show: {}", want);
        for out in all {
            assert_eq!(bare(&out.stderr), format!("błąd programu: {}\n", want), "show({})", args);
            assert_eq!(out.code, Some(1), "show({})", args);
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

// Tytuł ustawia główny wątek, a okna nie ma, dopóki program niczego nie pokaże.
#[test]
fn okno_dziala_w_kazdym_trybie() {
    let dir = project_with("okno-tryby", TOML, "  window.set_title(\"Próba\")\n  terminal.write(\"po\")\n", "");
    let mut all: Vec<Out> = RUNS.iter().map(|args| sowa(&dir, args, b"")).collect();
    all.extend(build(&dir).iter().map(|e| run(std::process::Command::new(e), b"")));
    for out in all {
        assert_eq!((out.code, out.text(), out.stderr.as_str()), (Some(0), "po".into(), ""));
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn window_nie_ma_ustawien() {
    let cases: [(&str, &[&str]); 4] = [
        ("\n[resources]\nwindow = { type = \"Window\" }\n", &[]),
        ("\n[resources.test]\nwindow = { type = \"Window\" }\n", &[]),
        (
            "\n[resources]\nwindow = { type = \"Window\", title = \"Gra\" }\n",
            &["sowa.toml:5: [resources] window: title nie jest polem Window (jest tylko only)"],
        ),
        (
            "\n[resources.test]\nwindow = { type = \"Window\", width = 1 }\n",
            &["sowa.toml:5: [resources.test] window: width nie jest polem Window (jest tylko only)"],
        ),
    ];
    for (i, (section, want)) in cases.iter().enumerate() {
        let dir = project_with(&format!("okno-pola-{}", i), &format!("{}{}", TOML, section), "  window.set_title(\"a\")\n", "");
        let (code, errors) = check(&dir);
        assert_eq!(errors, *want, "{}", section);
        assert_eq!(code, Some(if want.is_empty() { 0 } else { 1 }), "{}", section);
        fs::remove_dir_all(dir).unwrap();
    }
}
