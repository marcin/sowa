// Gdzie na tym komputerze są narzędzia Androida (Android SDK). Używa tego `sowa` i build.rs.
use std::path::PathBuf;

pub fn root() -> Option<PathBuf> {
    let named = ["ANDROID_HOME", "ANDROID_SDK_ROOT"].into_iter().filter_map(std::env::var_os).map(PathBuf::from);
    let home = std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Android/sdk"));
    let brew = ["/opt/homebrew", "/usr/local"].map(|b| PathBuf::from(b).join("share/android-commandlinetools"));
    named.chain(home).chain(brew).find(|p| p.join("build-tools").is_dir())
}

// Najnowszy podkatalog, w którym jest `file`: z `build-tools` (np. 36.0.0) albo z `platforms` (np. android-36).
pub fn newest(kind: &str, file: &str) -> Option<PathBuf> {
    let all = std::fs::read_dir(root()?.join(kind)).ok()?;
    let version = |p: &PathBuf| -> Vec<u32> {
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        name.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect()
    };
    all.filter_map(|e| Some(e.ok()?.path())).filter(|p| p.join(file).exists()).max_by_key(version)
}
