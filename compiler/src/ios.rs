// `sowa build --target ios`: aplikacja na iPhone'a bez rustc i bez Xcode. Kod maszynowy na iOS i na macOS jest ten
// sam, a runtime sam rozpoznaje, gdzie działa (moduł phone w runtime.rs). Aplikacja to więc zwykły program z
// `--native`, w którym zmienia się zapisana platforma, obok Info.plist z opisem dla systemu.

use crate::env::Env;
use crate::project::Project;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq)]
pub enum Where {
    Phone,
    Simulator,
}

#[cfg(not(sowa_native))]
pub fn build(_: &Project, _: &Env, _: &[String], _: &[String], _: &Path, _: Where) -> Result<PathBuf, String> {
    Err(crate::runtime::tr("--target ios works only on macOS on Apple Silicon", "--target ios działa tylko na macOS na Apple Silicon").into())
}

#[cfg(sowa_native)]
pub fn build(proj: &Project, env: &Env, res: &[String], fakes: &[String], out: &Path, at: Where) -> Result<PathBuf, String> {
    use crate::runtime::{pl, tr};
    let window = proj.toml.get("resources").is_some_and(|all| all.iter().any(|e| crate::kind_of(e) == "Window"));
    if !window {
        return Err(tr("--target ios: an app needs the Window resource", "--target ios: aplikacja potrzebuje zasobu Window").into());
    }
    let all = proj.toml.get("resources").into_iter().flatten();
    for (e, kind) in all.map(|e| (e, crate::kind_of(e))) {
        if ["ExecutableFiles", "Server", "Tcp"].contains(&kind) {
            return Err(t!("--target ios: {} does not work on the iPhone yet", "--target ios: {} jeszcze nie działa na iPhonie", kind));
        }
        // Katalog leży w danych aplikacji, a nie na dysku telefonu.
        let outside = |d: &str| Path::new(d).components().any(|c| !matches!(c, std::path::Component::Normal(_) | std::path::Component::CurDir));
        if kind == "Files" && e.value.str("dir").is_some_and(outside) {
            return Err(t!("--target ios: dir of {} must lie inside the app, e.g. dir = \"data\"", "--target ios: dir zasobu {} musi leżeć w aplikacji, np. dir = \"dane\"", e.key));
        }
    }
    let app = out.join("ios").join(format!("{}.app", proj.name));
    let say = |p: &Path, e: std::io::Error| format!("{}: {}", p.display(), e);
    std::fs::create_dir_all(&app).map_err(|e| say(&app, e))?;
    let exe = app.join(&proj.name);
    crate::native::build::build(proj, env, res, fakes, &exe)?;
    let mut b = std::fs::read(&exe).map_err(|e| say(&exe, e))?;
    crate::native::image::for_phone(&mut b, at == Where::Simulator)?;
    // Nowy plik, a nie zmiana starego: system pamięta podpis starego.
    std::fs::remove_file(&exe).map_err(|e| say(&exe, e))?;
    crate::native::image::write(&exe, &b)?;
    let plist = app.join("Info.plist");
    let icons = icons(proj, &app)?;
    std::fs::write(&plist, info(&proj.name, at, icons)).map_err(|e| say(&plist, e))?;
    // Podpis bez konta Apple wystarcza symulatorowi. Na telefon aplikację podpisuje się jeszcze raz, własnym kontem.
    let sign = std::process::Command::new("codesign").args(["-f", "-s", "-"]).arg(&app).output().map_err(|e| format!("codesign: {}", e))?;
    if !sign.status.success() {
        return Err(format!("codesign: {}", String::from_utf8_lossy(&sign.stderr).trim()));
    }
    Ok(app)
}

// Ikona aplikacji, jeśli projekt ją ma. iPhone i iPad czytają ją w kilku rozmiarach, a zmniejsza ją program z macOS.
#[cfg(sowa_native)]
const ICONS: [(&str, u32); 4] = [("icon60x60@2x", 120), ("icon60x60@3x", 180), ("icon76x76@2x~ipad", 152), ("icon83.5x83.5@2x~ipad", 167)];
#[cfg(sowa_native)]
fn icons(proj: &Project, app: &Path) -> Result<bool, String> {
    for (name, _) in ICONS {
        // Z poprzedniego budowania, gdy projekt miał jeszcze ikonę.
        let _ = std::fs::remove_file(app.join(format!("{name}.png")));
    }
    let Some(from) = icon(proj)? else { return Ok(false) };
    for (name, size) in ICONS {
        resize(&from, &app.join(format!("{name}.png")), size)?;
    }
    Ok(true)
}
// Ikona projektu, jeśli ją ma. Korzysta z niej też android.rs.
#[cfg(sowa_native)]
pub fn icon(proj: &Project) -> Result<Option<PathBuf>, String> {
    let from = proj.root.join("assets/icon.png");
    let Ok(b) = std::fs::read(&from) else { return Ok(None) };
    // Szerokość i wysokość stoją na początku każdego pliku PNG.
    let side = |at: usize| b.get(at..at + 4).map_or(0, |x| u32::from_be_bytes(x.try_into().unwrap()));
    if !b.starts_with(b"\x89PNG") || side(16) != side(20) || side(16) < 180 {
        return Err(crate::runtime::tr("assets/icon.png: the app icon must be a square PNG, at least 180 by 180, best 1024 by 1024",
            "assets/icon.png: ikona aplikacji musi być kwadratowym PNG, co najmniej 180 na 180, a najlepiej 1024 na 1024").into());
    }
    Ok(Some(from))
}
#[cfg(sowa_native)]
pub fn resize(from: &Path, to: &Path, size: u32) -> Result<(), String> {
    use crate::runtime::pl;
    let size = size.to_string();
    let out = std::process::Command::new("sips").args(["-z", &size, &size]).arg(from).arg("--out").arg(to).output();
    let out = out.map_err(|e| format!("sips: {}", e))?;
    if !out.status.success() {
        return Err(t!("assets/icon.png: cannot resize the icon: {}", "assets/icon.png: nie udało się zmniejszyć ikony: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(())
}

// Aplikację otwiera link `moja-gra://…`, gdy projekt nazywa się moja_gra: w tej części linku nie może być `_`, a wielkich
// liter nie widać. Korzysta z niej też android.rs.
#[cfg(sowa_native)]
pub fn scheme(name: &str) -> String {
    name.replace('_', "-").to_lowercase()
}

// Nazwa projektu ma tylko litery, cyfry i znaki, które w XML i w identyfikatorze nic nie znaczą, poza `_`.
#[cfg(sowa_native)]
fn info(name: &str, at: Where, icons: bool) -> String {
    let icon = |key: &str, files: &str| format!("  <key>{key}</key><dict><key>CFBundlePrimaryIcon</key><dict><key>CFBundleIconFiles</key><array>{files}</array></dict></dict>\n");
    let icons = if icons {
        let phone = "<string>icon60x60</string>";
        icon("CFBundleIcons", phone) + &icon("CFBundleIcons~ipad", &format!("{phone}<string>icon76x76</string><string>icon83.5x83.5</string>"))
    } else {
        String::new()
    };
    let platform = if at == Where::Phone { "iPhoneOS" } else { "iPhoneSimulator" };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>{name}</string>
  <key>CFBundleIdentifier</key><string>app.sowa.{id}</string>
  <key>CFBundleName</key><string>{name}</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleVersion</key><string>1</string>
  <key>CFBundleShortVersionString</key><string>1.0</string>
  <key>CFBundleSupportedPlatforms</key><array><string>{platform}</string></array>
  <key>MinimumOSVersion</key><string>17.0</string>
  <key>CFBundleURLTypes</key><array><dict><key>CFBundleURLSchemes</key><array><string>{scheme}</string></array></dict></array>
  <key>LSRequiresIPhoneOS</key><true/>
  <key>UIDeviceFamily</key><array><integer>1</integer><integer>2</integer></array>
  <key>UIRequiredDeviceCapabilities</key><array><string>arm64</string></array>
{icons}  <key>UILaunchScreen</key><dict/>
  <key>UIStatusBarHidden</key><true/>
  <key>UIViewControllerBasedStatusBarAppearance</key><false/>
  <key>UISupportedInterfaceOrientations</key><array>
    <string>UIInterfaceOrientationPortrait</string>
    <string>UIInterfaceOrientationLandscapeLeft</string>
    <string>UIInterfaceOrientationLandscapeRight</string>
  </array>
</dict>
</plist>
"#,
        id = name.replace('_', "-"),
        scheme = scheme(name)
    )
}
