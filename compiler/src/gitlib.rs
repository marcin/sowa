// Biblioteki z gita: iban = { git = "https://…", version = "1.0.0", hash = "sha384-…" }.
//
// Źródła leżą w projekcie, w libs/<klucz>/, więc check, build i test nie potrzebują sieci. Przy każdym wczytaniu
// liczy się ich hash i porównuje z sowa.toml. Commit z gita to SHA-1, a tag można przesunąć, więc git służy tylko
// do pobierania. Z siecią łączy się sowa add i sowa check --ci, które pobiera wersję jeszcze raz i porównuje ją
// z hashem: hash z sowa.toml mógł policzyć ktoś, kto zmienił też pliki.

use crate::runtime::{pl, tr};
use crate::ast::quote;
use crate::library::{self, Library, SECTION};
use crate::project::{self, Project};
use crate::rustlib;
use crate::sha384::{hex, sha384};
use crate::toml::{self, Entry, Value};
use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

// Katalog w projekcie na źródła bibliotek z gita.
pub const DIR: &str = "libs";

// Nazwa algorytmu stoi w hashu, żeby dało się go kiedyś wymienić.
const ALGORITHM: &str = "sha384-";

pub struct Pin<'a> {
    pub url: &'a str,
    pub version: &'a str,
    pub hash: &'a str,
}

pub fn is_git(e: &Entry) -> bool {
    e.value.get("git").is_some()
}

// Pola wpisu bez name, tak jak stoją w sowa.toml.
pub fn fields(p: &Pin) -> String {
    format!("git = {}, version = {}, hash = {}", quote(p.url), quote(p.version), quote(p.hash))
}

// Wpis albo powód, dla którego jest zły.
pub fn pin(e: &Entry) -> Result<Pin<'_>, String> {
    let form = || t!("a git library has the entry {} = {{ git = \"https://…\", version = \"1.0.0\", hash = \"{}…\" }}; sowa add ADDRESS writes it",
        "biblioteka z gita ma wpis {} = {{ git = \"https://…\", version = \"1.0.0\", hash = \"{}…\" }}; dopisuje go sowa add ADRES", e.key, ALGORITHM);
    let named = e.value.str("name").is_some() as usize;
    let Value::Table(kv) = &e.value else { return Err(form()) };
    let (Some(url), Some(version), Some(hash)) = (e.value.str("git"), e.value.str("version"), e.value.str("hash")) else { return Err(form()) };
    if kv.len() != 3 + named {
        return Err(form());
    }
    if !library::good_name(&e.key) {
        return Err(t!("library name {} must use only lowercase letters a-z, digits and _, because it stands before a dot in the code",
            "nazwa biblioteki {} musi składać się z małych liter a-z, cyfr i _, bo stoi w kodzie przed kropką", quote(&e.key)));
    }
    if !url.starts_with("https://") {
        return Err(tr("the library address must start with https://", "adres biblioteki musi zaczynać się od https://").into());
    }
    if numbers(version).is_none() {
        return Err(tr("version is three numbers, e.g. \"1.0.0\"", "version to trzy liczby, np. \"1.0.0\"").into());
    }
    if !hash.starts_with(ALGORITHM) {
        return Err(t!("unknown kind of hash; this compiler knows only {}…", "nieznany rodzaj hasha; ten kompilator zna tylko {}…", ALGORITHM));
    }
    Ok(Pin { url, version, hash })
}

// 1.20.3 jako liczby, żeby 1.10.0 było nowsze niż 1.9.0.
pub fn numbers(version: &str) -> Option<[u32; 3]> {
    let part = |s: &str| s.parse::<u32>().ok().filter(|n| s.len() <= 9 && n.to_string() == s);
    let all: Vec<u32> = version.split('.').map(part).collect::<Option<_>>()?;
    all.try_into().ok()
}

// Hash plików biblioteki. Ten sam wynik da w jej katalogu, po pominięciu nazw od kropki:
//   find . -type f | sed 's|^\./||' | LC_ALL=C sort | xargs shasum -a 384 | shasum -a 384
fn hash(files: &[(String, Vec<u8>)]) -> String {
    let mut lines: Vec<(&String, String)> = files.iter().map(|(name, data)| (name, hex(&sha384(data)))).collect();
    lines.sort();
    let text: String = lines.iter().map(|(name, h)| format!("{}  {}\n", h, name)).collect();
    format!("{}{}", ALGORITHM, hex(&sha384(text.as_bytes())))
}

// Pliki z katalogu biblioteki bez nazw od kropki: .DS_Store i .sowa/ powstają same.
fn read(dir: &Path, prefix: &str, out: &mut Vec<(String, Vec<u8>)>) -> Result<(), String> {
    let mut names: Vec<String> = fs::read_dir(dir).map_err(|_| prefix.to_string())?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    for n in names.into_iter().filter(|n| !n.starts_with('.')) {
        let (path, name) = (dir.join(&n), format!("{}{}", prefix, n));
        if path.is_dir() && !path.is_symlink() {
            read(&path, &format!("{}/", name), out)?;
        } else if name.contains('\n') {
            // Nowa linia w nazwie pozwoliłaby jednemu plikowi udawać w liście do hasha dwa.
            return Err(quote(&name));
        } else {
            let data = fs::read(&path).map_err(|_| name.clone())?;
            out.push((name, data));
        }
    }
    Ok(())
}

// Nazwy plików biblioteki, gdy jej katalog `path` ma treść z hasha.
pub fn verified(dir: &Path, path: &str, p: &Pin) -> Result<Vec<String>, String> {
    let mut files = vec![];
    read(dir, "", &mut files).map_err(|name| t!("cannot read {}/{}", "nie da się przeczytać {}/{}", path, name))?;
    if hash(&files) != p.hash {
        return Err(t!("the files in {} do not match the hash of version {}; fetch them again: delete {} and run sowa add {} {}",
            "pliki w {} nie zgadzają się z hashem wersji {}; pobierz je od nowa: usuń {} i uruchom sowa add {} {}", path, p.version, path, p.url, p.version));
    }
    Ok(files.into_iter().map(|(name, _)| name).collect())
}

// Kod spoza policzonych plików, np. przy src = "../..", nie byłby objęty hashem.
pub fn outside(proj: &Project, names: &[String]) -> Option<String> {
    proj.files.iter().map(|f| &f.path).find(|p| !names.contains(p)).cloned()
}

// ---------- pobieranie ----------

// git bez pytań o hasło i tylko przez https; ssh zostaje dla osób, które w ustawieniach gita zamieniają na nie https.
fn git(args: &[&str], stdin: Option<&Path>) -> Result<Vec<u8>, String> {
    let mut cmd = Command::new("git");
    cmd.args(["-c", "protocol.allow=never", "-c", "protocol.https.allow=always", "-c", "protocol.ssh.allow=always"]).args(args);
    cmd.env("GIT_TERMINAL_PROMPT", "0").stdin(Stdio::null());
    for v in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
        cmd.env_remove(v);
    }
    if let Some(p) = stdin {
        cmd.stdin(fs::File::open(p).map_err(|e| format!("{}: {}", p.display(), e))?);
    }
    let out = cmd.output().map_err(|e| format!("git: {}", e))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(out.stdout)
}

fn latest(url: &str) -> Result<String, String> {
    let out = git(&["ls-remote", "--tags", "--refs", "--", url], None).map_err(|e| t!("cannot fetch the list of versions from {}:\n  {}", "nie da się pobrać listy wersji z {}:\n  {}", url, e))?;
    let out = String::from_utf8_lossy(&out);
    let versions = out.lines().filter_map(|l| numbers(l.split_once("refs/tags/v")?.1));
    let [a, b, c] = versions.max().ok_or_else(|| t!("{} has no version; a version is a tag, e.g. v0.1.0", "{} nie ma żadnej wersji; wersja to tag, np. v0.1.0", url))?;
    Ok(format!("{}.{}.{}", a, b, c))
}

// Katalog tymczasowy, który znika razem z wartością.
pub struct Temp(pub PathBuf);

impl Temp {
    // create_dir odmawia, gdy katalog już jest, więc nikt inny na tym komputerze nie podstawi swojego.
    pub fn new() -> Result<Temp, String> {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        loop {
            let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("sowa-tmp-{}-{}", std::process::id(), n));
            match fs::DirBuilder::new().mode(0o700).create(&dir) {
                Ok(()) => return Ok(Temp(dir)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 1000 => {}
                Err(e) => return Err(format!("{}: {}", dir.display(), e)),
            }
        }
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

// Pliki wersji prosto z bazy gita. Bez checkoutu .gitattributes i ustawienia użytkownika nie zmienią treści,
// a z cudzego repozytorium nic się nie uruchamia.
fn fetch(url: &str, version: &str) -> Result<Vec<(String, Vec<u8>)>, String> {
    let tmp = Temp::new()?;
    let repo = tmp.0.join("repo").to_string_lossy().into_owned();
    git(&["init", "--quiet", "--bare", "--template=", &repo], None)?;
    let tag = format!("refs/tags/v{}", version);
    git(&["-C", &repo, "fetch", "--quiet", "--depth=1", "--no-tags", "--no-recurse-submodules", "--", url, &tag], None)
        .map_err(|e| t!("cannot fetch version {} (tag v{}) from {}:\n  {}", "nie da się pobrać wersji {} (tag v{}) z {}:\n  {}", version, version, url, e))?;
    let tree = git(&["-C", &repo, "ls-tree", "-r", "-z", "FETCH_HEAD^{tree}"], None)?;
    let (mut names, mut ids) = (vec![], String::new());
    for l in tree.split(|b| *b == 0).filter(|l| !l.is_empty()) {
        let l = std::str::from_utf8(l).map_err(|_| t!("{}: a file name is not UTF-8 text", "{}: nazwa pliku nie jest tekstem UTF-8", url))?;
        let (info, name) = l.split_once('\t').ok_or(tr("git ls-tree: unknown output", "git ls-tree: nieznany wynik"))?;
        if name.split('/').any(|x| x.starts_with('.')) {
            continue;
        }
        if name.split('/').any(|x| x.is_empty()) || name.contains(|c: char| c.is_control() || c == '\\') {
            return Err(t!("{}: bad file name {}", "{}: zła nazwa pliku {}", url, quote(name)));
        }
        let info: Vec<&str> = info.split(' ').collect();
        if !matches!(info[0], "100644" | "100755") {
            return Err(t!("{}: {} is a link or another repository, and a library can have only regular files",
                "{}: {} to dowiązanie albo inne repozytorium, a biblioteka może mieć tylko zwykłe pliki", url, name));
        }
        names.push(name.to_string());
        ids += &format!("{}\n", info[2]);
    }
    let list = tmp.0.join("ids");
    fs::write(&list, ids).map_err(|e| format!("{}: {}", list.display(), e))?;
    let all = git(&["-C", &repo, "cat-file", "--batch"], Some(&list))?;
    let (mut rest, mut files) = (&all[..], vec![]);
    for name in names {
        // `<skrót> blob <długość>`, treść i nowa linia.
        let part = || -> Option<(&[u8], &[u8])> {
            let end = rest.iter().position(|b| *b == b'\n')?;
            let size: usize = std::str::from_utf8(&rest[..end]).ok()?.rsplit(' ').next()?.parse().ok()?;
            Some((rest.get(end + 1..end + 1 + size)?, rest.get(end + 2 + size..)?))
        };
        let (data, after) = part().ok_or(tr("git cat-file: unknown output", "git cat-file: nieznany wynik"))?;
        files.push((name, data.to_vec()));
        rest = after;
    }
    Ok(files)
}

fn write(files: &[(String, Vec<u8>)], dir: &Path) -> Result<(), String> {
    for (name, data) in files {
        let path = dir.join(name);
        let err = |e: std::io::Error| format!("{}: {}", path.display(), e);
        fs::create_dir_all(path.parent().unwrap()).map_err(err)?;
        fs::write(&path, data).map_err(err)?;
    }
    Ok(())
}

// Dla sowa check --ci: czy wersje z sowa.toml mają pod swoimi adresami tę samą treść co w projekcie.
pub fn confirm(p: &Project) -> Result<(), String> {
    for e in p.toml.get(SECTION).into_iter().flatten().filter(|e| is_git(e)) {
        let pin = pin(e)?;
        if hash(&fetch(pin.url, pin.version)?) != pin.hash {
            return Err(t!(
                "error: sowa.toml:{}: {}/{} is not version {} from {}\n      someone changed the files and the hash in the project or moved the tag v{}",
                    "błąd: sowa.toml:{}: {}/{} to nie jest wersja {} z {}\n      ktoś zmienił pliki i hash w projekcie albo przesunął tag v{}",
                e.line, DIR, e.key, pin.version, pin.url, pin.version
            ));
        }
    }
    Ok(())
}

// ---------- sowa add ----------

fn checked_url(url: &str) -> Result<&str, String> {
    let url = url.trim_end_matches('/');
    let host = url.strip_prefix("https://").ok_or(tr("the library address must start with https://, e.g. https://github.com/sowalang/iban",
        "adres biblioteki musi zaczynać się od https://, np. https://github.com/sowalang/iban"))?;
    if host.is_empty() || url.contains(|c: char| c.is_whitespace() || c.is_control() || "\"\\{}#".contains(c)) {
        return Err(t!("bad address {}", "zły adres {}", quote(url)));
    }
    if host.split('/').next().unwrap().contains('@') {
        return Err(tr("an address with a password or token would end up in sowa.toml; save it in git (git credential) and give only the address",
            "adres z hasłem albo tokenem trafiłby do sowa.toml; zapisz je w gicie (git credential) i podaj sam adres").into());
    }
    Ok(url)
}

pub fn is_version(s: &str) -> bool {
    numbers(s).is_some()
}

// Pobiera wersję biblioteki (bez podanej najnowszą) do libs/ i dopisuje ją do sowa.toml albo zmienia wpis.
pub fn add(root: &Path, url: &str, version: Option<&str>) -> Result<String, String> {
    let url = checked_url(url)?;
    let file = root.join("sowa.toml");
    let text = fs::read_to_string(&file).map_err(|e| format!("sowa.toml: {}", e))?;
    let doc = toml::parse(&text).map_err(|(l, m)| format!("sowa.toml:{}: {}", l, m))?;
    let none = vec![];
    let entries = doc.get(SECTION).unwrap_or(&none);
    let version = match version {
        Some(v) => v.to_string(),
        None => latest(url)?,
    };
    let files = fetch(url, &version)?;
    let hash = hash(&files);
    let old = entries.iter().find(|e| e.value.str("git") == Some(url));

    // Najpierw poza projektem, żeby zła biblioteka nic w nim nie zmieniła.
    let tmp = Temp::new()?;
    write(&files, &tmp.0)?;
    if !tmp.0.join("sowa.toml").is_file() {
        return Err(t!("{} {} has no sowa.toml, so it is not a Sowa library", "{} {} nie ma sowa.toml, więc to nie jest biblioteka w Sowie", url, version));
    }
    let list = |ds: Vec<crate::ast::Diag>| {
        let ds: Vec<String> = ds.iter().map(|d| format!("\n  {}", d)).collect();
        t!("{} {} has errors:{}", "{} {} ma błędy:{}", url, version, ds.concat())
    };
    let proj = project::load(&tmp.0).map_err(list)?;
    if let Some(why) = library::why_not(&proj) {
        return Err(t!("{} {} is not a library: {}", "{} {} nie jest biblioteką: {}", url, version, why));
    }
    if proj.rust {
        return Err(format!("{}: {}", url, rust_code(&proj.name)));
    }
    let name = proj.name.clone();
    let lib = Library { name: name.clone(), path: String::new(), proj };
    let bad = library::rules(&lib.proj).into_iter().chain(library::errors(&lib)).collect::<Vec<_>>();
    if !bad.is_empty() {
        return Err(list(bad));
    }

    let used = |k: &str| {
        let entry = entries.iter().any(|e| e.key == k || e.value.str("name") == Some(k));
        let dir = ["src", "impl"].iter().any(|d| root.join(project::setting(&doc, d, d)).join(k).is_dir());
        entry || dir || k == library::RUST && entries.iter().any(library::is_rust)
    };
    let key = match old {
        Some(e) => e.key.clone(),
        None => library::free_key(&name, &used),
    };
    let pin = Pin { url, version: &version, hash: &hash };
    let path = format!("{}/{}", DIR, key);
    let dir = root.join(&path);
    if dir.exists() {
        // Cudze pliki albo zmiany zrobione ręcznie nie mogą zniknąć bez pytania.
        let same = old.and_then(|e| verified(&dir, &path, &self::pin(e).ok()?).ok()).is_some();
        if !same {
            return Err(t!("{} already exists and has other files than the version in sowa.toml; delete this directory and try again",
                "{} już istnieje i ma inne pliki niż wersja z sowa.toml; usuń ten katalog i powtórz", path));
        }
        fs::remove_dir_all(&dir).map_err(|e| format!("{}: {}", path, e))?;
    }
    write(&files, &dir)?;
    // Na dysku, który nie rozróżnia wielkości liter, a.sowa i A.sowa to jeden plik.
    verified(&dir, &path, &pin)?;
    let alias = if key == name { String::new() } else { format!(", name = {}", quote(&name)) };
    let line = format!("{} = {{ {}{} }}", key, fields(&pin), alias);
    fs::write(&file, with_line(&text, old.or(entries.last()).map(|e| e.line), old.is_some(), &line)).map_err(|e| format!("sowa.toml: {}", e))?;

    let before = old.and_then(|e| e.value.str("version")).filter(|v| *v != version);
    let what = before.map_or(format!("{} {}", key, version), |v| format!("{} {} → {}", key, v, version));
    let spec = format!("{}/{}/{}.sowa", path, lib.proj.src_dir, name);
    let more = if before.is_some() { t!("\nwhat changed: sowa review --base HEAD {}", "\nco się zmieniło: sowa review --base HEAD {}", path) } else { String::new() };
    Ok(t!("{} from {}\nsources: {}/, hash: sowa.toml\nwhat it provides: {}{}", "{} z {}\nźródła: {}/, hash: sowa.toml\nco udostępnia: {}{}", what, url, path, spec, more))
}

pub fn rust_code(name: &str) -> String {
    t!("a library with Rust code cannot come from git yet, because nobody checks {}; point to its directory: {} = {{ rust = \"../{}\" }}",
        "biblioteka z kodem w Ruście nie może być jeszcze z gita, bo {} nikt nie sprawdza; wskaż jej katalog: {} = {{ rust = \"../{}\" }}", rustlib::MANIFEST, name, name)
}

// sowa.toml z wpisem zamiast linii `at` (replace) albo pod nią; bez `at` w [libraries], a gdy jej nie ma, na końcu.
fn with_line(text: &str, at: Option<usize>, replace: bool, line: &str) -> String {
    let mut ls: Vec<String> = text.split('\n').map(str::to_string).collect();
    let header = format!("[{}]", SECTION);
    if let Some(i) = at {
        if replace {
            // Komentarz za wpisem zostaje.
            let kept = toml::strip_comment(&ls[i - 1]).len();
            let comment = ls[i - 1][kept..].to_string();
            ls[i - 1] = if comment.is_empty() { line.to_string() } else { format!("{} {}", line, comment) };
        } else {
            ls.insert(i, line.to_string());
        }
        return ls.join("\n");
    }
    if let Some(i) = ls.iter().position(|l| toml::strip_comment(l).trim() == header) {
        ls.insert(i + 1, line.to_string());
        return ls.join("\n");
    }
    format!("{}\n\n{}\n{}\n", text.trim_end(), header, line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(numbers("1.10.0"), Some([1, 10, 0]));
        assert!(numbers("1.10.0") > numbers("1.9.9"));
        for bad in ["1.0", "1.0.0.0", "01.0.0", "1.0.0-beta", "+1.0.0", "", "1..0"] {
            assert_eq!(numbers(bad), None, "{}", bad);
        }
    }

    #[test]
    fn toml_line() {
        let l = "a = { x = 1 }";
        assert_eq!(with_line("[project]\nname = \"p\"\n", None, false, l), "[project]\nname = \"p\"\n\n[libraries]\na = { x = 1 }\n");
        assert_eq!(with_line("[libraries] # cudze\n\n[test]\n", None, false, l), "[libraries] # cudze\na = { x = 1 }\n\n[test]\n");
        assert_eq!(with_line("[libraries]\nb = 1\n\n[test]\n", Some(2), false, l), "[libraries]\nb = 1\na = { x = 1 }\n\n[test]\n");
        assert_eq!(with_line("[libraries]\na = 1 # po co\n", Some(2), true, l), "[libraries]\na = { x = 1 } # po co\n");
    }

    // Kolejność i granice plików należą do hasha.
    #[test]
    fn content() {
        let f = |n: &str, d: &str| (n.to_string(), d.as_bytes().to_vec());
        let h = hash(&[f("b", "2"), f("a", "1")]);
        assert_eq!(h, hash(&[f("a", "1"), f("b", "2")]));
        assert_ne!(h, hash(&[f("a", "12"), f("b", "")]));
        assert_ne!(h, hash(&[f("a", "1"), f("c", "2")]));
    }
}
