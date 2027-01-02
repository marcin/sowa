// `sowa build --target android`: aplikacja na Androida bez rustc, bez NDK i bez Android Studio. Kod maszynowy jest
// taki jak z `--native`, a runtime pochodzi z osobnego szablonu (build.rs), w którym okno, dotyk i dźwięk daje
// runtime/android.rs. Plik APK składają narzędzia z Android SDK.

use crate::env::Env;
use crate::project::Project;
use std::path::{Path, PathBuf};

#[cfg(not(sowa_native))]
pub fn build(_: &Project, _: &Env, _: &[String], _: &[String], _: &Path) -> Result<PathBuf, String> {
    Err(crate::runtime::tr("--target android works only on macOS on Apple Silicon", "--target android działa tylko na macOS na Apple Silicon").into())
}

#[cfg(sowa_native)]
pub fn build(proj: &Project, env: &Env, res: &[String], fakes: &[String], out: &Path) -> Result<PathBuf, String> {
    use crate::native::image;
    use crate::runtime::{pl, tr};
    use crate::sdk::newest;
    let used: Vec<&str> = proj.toml.get("resources").into_iter().flatten().map(|e| crate::kind_of(e)).collect();
    if !used.contains(&"Window") {
        return Err(tr("--target android: an app needs the Window resource", "--target android: aplikacja potrzebuje zasobu Window").into());
    }
    let missing = ["Files", "ExecutableFiles", "Server", "Tcp", "Http", "Db", "DbRead"];
    if let Some(x) = missing.iter().find(|x| used.contains(x)) {
        return Err(t!("--target android: {} does not work on Android yet", "--target android: {} jeszcze nie działa na Androidzie", x));
    }
    if let Some(why) = image::no_android() {
        return Err(t!("--target android: this sowa was built without it, because something was missing: {}",
            "--target android: ta sowa jest zbudowana bez niego, bo czegoś zabrakło: {}", why));
    }
    // Starsza platforma nie zna wszystkich nazw z configChanges w manifeście.
    let known = |p: &PathBuf| {
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        name.split(['-', '.']).nth(1).and_then(|n| n.parse().ok()).is_some_and(|n: u32| n >= 36)
    };
    let (Some(tools), Some(platform)) = (newest("build-tools", "aapt2"), newest("platforms", "android.jar").filter(known)) else {
        return Err(tr("--target android needs the Android SDK with build-tools and platform 36 or newer; ANDROID_HOME says where it is",
            "--target android potrzebuje Android SDK z build-tools i platformą 36 albo nowszą; gdzie jest, mówi ANDROID_HOME").into());
    };
    let code = crate::native::build::android(proj, env, res, fakes)?;

    // Części aplikacji, od nowa za każdym razem, żeby nie została stara ikona.
    let dir = out.join("android");
    let parts = dir.join("parts");
    let say = |p: &Path, e: std::io::Error| format!("{}: {}", p.display(), e);
    if parts.exists() {
        std::fs::remove_dir_all(&parts).map_err(|e| say(&parts, e))?;
    }
    let save = |name: &str, b: &[u8]| {
        let p = parts.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).and_then(|_| std::fs::write(&p, b)).map_err(|e| say(&p, e))
    };
    save(&format!("lib/arm64-v8a/lib{}.so", proj.name), &code)?;
    let icon = crate::ios::icon(proj)?;
    save("AndroidManifest.xml", manifest(&proj.name, icon.is_some()).as_bytes())?;
    let run = |program: &Path, args: &[&str]| {
        let done = std::process::Command::new(program).current_dir(&parts).args(args).output();
        let done = done.map_err(|e| format!("{}: {}", program.display(), e))?;
        if done.status.success() {
            return Ok(());
        }
        let said = [done.stderr, done.stdout].concat();
        Err(format!("{}: {}", program.file_name().unwrap_or_default().to_string_lossy(), String::from_utf8_lossy(&said).trim()))
    };
    let jar = platform.join("android.jar");
    let mut link = vec!["link", "-o", "app.zip", "-I", jar.to_str().unwrap_or_default(), "--manifest", "AndroidManifest.xml"];
    if let Some(from) = icon {
        save("res/drawable-nodpi/picture.png", b"")?;
        crate::ios::resize(&from, &parts.join("res/drawable-nodpi/picture.png"), 432)?;
        save("res/mipmap-anydpi/icon.xml", ICON.as_bytes())?;
        run(&tools.join("aapt2"), &["compile", "--dir", "res", "-o", "res.zip"])?;
        link.push("res.zip");
    }
    run(&tools.join("aapt2"), &link)?;
    // Bez kompresji, bo system czyta bibliotekę prosto z APK. Dlatego musi też leżeć na granicy strony.
    run(Path::new("zip"), &["-q", "-0", "-X", "-r", "app.zip", "lib"])?;
    let apk = dir.join(format!("{}.apk", proj.name));
    let apk = std::path::absolute(&apk).map_err(|e| say(&apk, e))?;
    let to = apk.to_str().unwrap_or_default();
    run(&tools.join("zipalign"), &["-f", "-P", "16", "4", "app.zip", to])?;
    // Klucz do prób, wspólny dla wszystkich narzędzi Androida. Jego hasło jest jawne i wszędzie takie samo.
    let home = std::env::var("HOME").unwrap_or_default();
    let key = format!("{home}/.android/debug.keystore");
    if !Path::new(&key).exists() {
        std::fs::create_dir_all(format!("{home}/.android")).map_err(|e| say(Path::new(&key), e))?;
        run(Path::new("keytool"), &["-genkeypair", "-keystore", &key, "-storepass", "android", "-keypass", "android", "-alias", "androiddebugkey",
            "-dname", "CN=Android Debug,O=Android,C=US", "-keyalg", "RSA", "-keysize", "2048", "-validity", "10000"])?;
    }
    run(&tools.join("apksigner"), &["sign", "--ks", &key, "--ks-pass", "pass:android", "--ks-key-alias", "androiddebugkey", to])?;
    Ok(dir.join(format!("{}.apk", proj.name)))
}

// Telefon przycina ikonę do koła albo innego kształtu i pokazuje jej środkowe dwie trzecie. Obraz ma się w nich
// zmieścić cały, a pod spodem jest jeszcze raz, większy, bo niektóre telefony poruszają warstwami.
#[cfg(sowa_native)]
const ICON: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
  <background android:drawable="@drawable/picture"/>
  <foreground><inset android:drawable="@drawable/picture" android:inset="16.7%"/></foreground>
</adaptive-icon>
"#;

// Android 11 to pierwszy, w którym można ukryć paski tak, jak robi to runtime/android.rs. Po zmianie
// z configChanges, np. po obróceniu telefonu albo po zmianie tapety (assetsPaths), aplikacja działa dalej. Po każdej
// innej system zamyka okno i otwiera nowe, a to kończy program, więc są tu wszystkie.
#[cfg(sowa_native)]
fn manifest(name: &str, icon: bool) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="app.sowa.{id}" android:versionCode="1" android:versionName="1.0">
  <uses-sdk android:minSdkVersion="30" android:targetSdkVersion="36"/>
  <application android:label="{name}"{icon} android:hasCode="false" android:extractNativeLibs="false" android:allowNativeHeapPointerTagging="false" android:isGame="true">
    <activity android:name="android.app.NativeActivity" android:exported="true"
      android:theme="@android:style/Theme.Black.NoTitleBar.Fullscreen"
      android:configChanges="orientation|screenSize|smallestScreenSize|screenLayout|density|keyboard|keyboardHidden|navigation|touchscreen|uiMode|locale|layoutDirection|fontScale|fontWeightAdjustment|colorMode|grammaticalGender|mcc|mnc|assetsPaths">
      <meta-data android:name="android.app.lib_name" android:value="{name}"/>
      <intent-filter>
        <action android:name="android.intent.action.MAIN"/>
        <category android:name="android.intent.category.LAUNCHER"/>
      </intent-filter>
      <intent-filter>
        <action android:name="android.intent.action.VIEW"/>
        <category android:name="android.intent.category.DEFAULT"/>
        <category android:name="android.intent.category.BROWSABLE"/>
        <data android:scheme="{scheme}"/>
      </intent-filter>
    </activity>
  </application>
</manifest>
"#,
        id = name.replace('-', "_"),
        scheme = crate::ios::scheme(name),
        icon = if icon { " android:icon=\"@mipmap/icon\"" } else { "" },
    )
}
