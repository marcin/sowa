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
    use crate::runtime::tr;
    let window = proj.toml.get("resources").is_some_and(|all| all.iter().any(|e| crate::kind_of(e) == "Window"));
    if !window {
        return Err(tr("--target ios: an app needs the Window resource", "--target ios: aplikacja potrzebuje zasobu Window").into());
    }
    // Te programy działają poza głównym wątkiem, a na iPhonie okno musi być w głównym.
    if crate::native::build::kind(proj) == crate::native::image::Kind::Full {
        return Err(tr("--target ios: Files, ExecutableFiles, Server and Tcp do not work on the iPhone yet",
            "--target ios: Files, ExecutableFiles, Server i Tcp jeszcze nie działają na iPhonie").into());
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
    std::fs::write(&plist, info(&proj.name, at)).map_err(|e| say(&plist, e))?;
    // Podpis bez konta Apple wystarcza symulatorowi. Na telefon aplikację podpisuje się jeszcze raz, własnym kontem.
    let sign = std::process::Command::new("codesign").args(["-f", "-s", "-"]).arg(&app).output().map_err(|e| format!("codesign: {}", e))?;
    if !sign.status.success() {
        return Err(format!("codesign: {}", String::from_utf8_lossy(&sign.stderr).trim()));
    }
    Ok(app)
}

// Nazwa projektu ma tylko litery, cyfry i znaki, które w XML i w identyfikatorze nic nie znaczą, poza `_`.
#[cfg(sowa_native)]
fn info(name: &str, at: Where) -> String {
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
  <key>LSRequiresIPhoneOS</key><true/>
  <key>UIDeviceFamily</key><array><integer>1</integer><integer>2</integer></array>
  <key>UIRequiredDeviceCapabilities</key><array><string>arm64</string></array>
  <key>UILaunchScreen</key><dict/>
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
        id = name.replace('_', "-")
    )
}
