// Biblioteki z gita: iban = { git = "https://…", version = "1.0.0", commit = "91e0…", hash = "sha384-…" }.
//
// W repozytorium aplikacji jest tylko ten wpis. Źródła leżą poza gitem, w .sowa/libs/<klucz>-<wersja>/, a gdy ich
// tam nie ma, pobiera je z podanego commita pierwsze polecenie, które wczytuje projekt. Dalej sieć nie jest
// potrzebna. Przy każdym wczytaniu liczy się hash plików i porównuje z sowa.toml: commit z gita to SHA-1, więc sam
// nie wystarczy. sowa check --ci pobiera wersję jeszcze raz, po tagu: commit i hash w sowa.toml mógł zmienić ktoś,
// kto podstawił inny kod, a GitHub pod adresem repozytorium oddaje też commity z jego forków.
//
// W czasie pracy nad programem wpis może wskazywać gałąź: iban = { git = "https://…", branch = "main" }. Bierze się
// z niej najnowszy kod, a wpis się nie zmienia. Nie ma w nim commita, więc taki program się nie zbuduje (unreleased).

use crate::runtime::{pl, tr};
use crate::ast::{Diag, quote};
use crate::library::{self, SECTION};
use crate::plural;
use crate::project::{self, Project};
use crate::rustlib;
use crate::sha384::{hex, sha384};
use crate::toml::{self, Entry, Value};
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

// Katalog w projekcie na źródła bibliotek z gita. Nie trafia do repozytorium, bo .sowa/ nie może w nim być.
pub const DIR: &str = ".sowa/libs";

// Tu leżały źródła, zanim wpis miał commit. Wtedy były w repozytorium aplikacji.
const OLD_DIR: &str = "libs";

// Nazwa algorytmu stoi w hashu, żeby dało się go kiedyś wymienić.
const ALGORITHM: &str = "sha384-";

// Przed wersją młodszą niż tyle dni sowa add ostrzega.
const WEEK: u64 = 7;

// Plik przy źródłach z gałęzi: adres z gałęzią, commit i hash, każde w swojej linii. W sowa.toml jest tylko gałąź.
const MARK: &str = ".branch";

pub struct Pin<'a> {
    pub url: &'a str,
    // Numer wersji albo nazwa gałęzi. Gałąź z sowa.toml ma commit i hash puste.
    pub version: &'a str,
    pub commit: &'a str,
    pub hash: &'a str,
}

impl Pin<'_> {
    pub fn is_branch(&self) -> bool {
        !is_version(self.version)
    }
}

pub fn is_git(e: &Entry) -> bool {
    e.value.get("git").is_some()
}

// Pola wpisu bez name, tak jak stoją w sowa.toml.
pub fn fields(p: &Pin) -> String {
    if p.is_branch() {
        return format!("git = {}, branch = {}", quote(p.url), quote(p.version));
    }
    format!("git = {}, version = {}, commit = {}, hash = {}", quote(p.url), quote(p.version), quote(p.commit), quote(p.hash))
}

// Miejsce na źródła. Wersja w nazwie: po zmianie gałęzi stare i nowe źródła leżą obok siebie.
pub fn place(e: &Entry) -> String {
    match pin(e) {
        Ok(p) => sources(&e.key, p.version),
        Err(_) => format!("{}/{}", DIR, e.key),
    }
}

// Gałąź może mieć w nazwie `/`, ale nie `~`, więc dwie różne nie trafią do jednego katalogu.
fn sources(key: &str, version: &str) -> String {
    format!("{}/{}-{}", DIR, key, version.replace('/', "~"))
}

// Wpis albo powód, dla którego jest zły.
pub fn pin(e: &Entry) -> Result<Pin<'_>, String> {
    let branch = e.value.get("branch").is_some();
    let form = || if branch {
        t!("a library from a branch has the entry {} = {{ git = \"https://…\", branch = \"main\" }}", "biblioteka z gałęzi ma wpis {} = {{ git = \"https://…\", branch = \"main\" }}", e.key)
    } else {
        t!("a git library has the entry {} = {{ git = \"https://…\", version = \"1.0.0\", commit = \"…\", hash = \"{}…\" }}; sowa add ADDRESS writes it",
        "biblioteka z gita ma wpis {} = {{ git = \"https://…\", version = \"1.0.0\", commit = \"…\", hash = \"{}…\" }}; dopisuje go sowa add ADRES", e.key, ALGORITHM)
    };
    let named = e.value.str("name").is_some() as usize;
    let Value::Table(kv) = &e.value else { return Err(form()) };
    let (version, hash) = if branch { ("branch", None) } else { ("version", Some("hash")) };
    let (Some(url), Some(version), Some(hash)) = (e.value.str("git"), e.value.str(version), hash.map_or(Some(""), |k| e.value.str(k))) else { return Err(form()) };
    let commit = e.value.str("commit");
    if kv.len() != if branch { 2 } else { 3 + commit.is_some() as usize } + named {
        return Err(form());
    }
    if !library::good_name(&e.key) {
        return Err(t!("library name {} must use only lowercase letters a-z, digits and _, because it stands before a dot in the code",
            "nazwa biblioteki {} musi składać się z małych liter a-z, cyfr i _, bo stoi w kodzie przed kropką", quote(&e.key)));
    }
    if !url.starts_with("https://") {
        return Err(tr("the library address must start with https://", "adres biblioteki musi zaczynać się od https://").into());
    }
    if branch {
        return branch_name(version).map(|_| Pin { url, version, commit: "", hash: "" });
    }
    if numbers(version).is_none() {
        return Err(tr("version is three numbers, e.g. \"1.0.0\"", "version to trzy liczby, np. \"1.0.0\"").into());
    }
    if !hash.starts_with(ALGORITHM) {
        return Err(t!("unknown kind of hash; this compiler knows only {}…", "nieznany rodzaj hasha; ten kompilator zna tylko {}…", ALGORITHM));
    }
    let Some(commit) = commit else {
        return Err(t!("the entry has no commit; sowa add {} {} writes it", "wpis nie ma pola commit; dopisze je sowa add {} {}", url, version));
    };
    if !is_commit(commit) {
        return Err(tr("commit is the full commit hash: 40 digits 0-9 and letters a-f", "commit to pełny skrót commita: 40 cyfr 0-9 i liter a-f").into());
    }
    Ok(Pin { url, version, commit, hash })
}

// Nazwa gałęzi staje się nazwą katalogu, a z numerem wersji pomyliłby ją czytający i `is_branch`.
pub fn branch_name(s: &str) -> Result<(), String> {
    let good = !s.is_empty() && !is_version(s) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"_./-".contains(&b));
    if good { Ok(()) } else {
        Err(t!("bad branch name {}; it can have only letters a-z, digits and _ . / -, and it cannot be a version number",
            "zła nazwa gałęzi {}; może mieć tylko litery a-z, cyfry i _ . / -, a nie może być numerem wersji", quote(s)))
    }
}

// Skrócony skrót może kiedyś wskazać dwa commity, a nazwa gałęzi wskazuje co chwila inny.
fn is_commit(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

// Strona z kodem dokładnie tego commita, a przy zmianie wersji z różnicą dwóch. Tylko GitHub, bo gdzie indziej
// adresy wyglądają inaczej.
pub fn link(p: &Pin, old: Option<&Pin>) -> Option<String> {
    let url = p.url.strip_suffix(".git").unwrap_or(p.url);
    let now = if p.commit.is_empty() { p.version } else { p.commit };
    url.starts_with("https://github.com/").then(|| match old {
        Some(o) if o.url == p.url && !o.commit.is_empty() && o.commit != now => format!("{}/compare/{}...{}", url, o.commit, now),
        _ => format!("{}/tree/{}", url, now),
    })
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

// Skąd są źródła pobrane z gałęzi.
struct Mark {
    from: String,
    commit: String,
    hash: String,
}

// Puste pola, gdy w `dir` nie ma pliku MARK.
fn mark(dir: &Path) -> Mark {
    let text = fs::read_to_string(dir.join(MARK)).unwrap_or_default();
    let mut lines = text.lines().map(str::to_string);
    let mut next = || lines.next().unwrap_or_default();
    Mark { from: next(), commit: next(), hash: next() }
}

fn marked(p: &Pin) -> String {
    format!("{} {}", same_url(p.url), p.version)
}

// Plik MARK, a przy wydanej wersji nic.
fn note(p: &Pin, got: &Fetched) -> Vec<(String, Vec<u8>)> {
    let text = || format!("{}\n{}\n{}\n", marked(p), got.commit, hash(&got.files)).into_bytes();
    if p.is_branch() { vec![(MARK.to_string(), text())] } else { vec![] }
}

// Nazwy plików biblioteki, gdy jej katalog `path` ma treść z hasha.
pub fn verified(dir: &Path, path: &str, p: &Pin) -> Result<Vec<String>, String> {
    let mut files = vec![];
    read(dir, "", &mut files).map_err(|name| t!("cannot read {}/{}", "nie da się przeczytać {}/{}", path, name))?;
    if p.is_branch() {
        let m = mark(dir);
        if hash(&files) != m.hash {
            return Err(t!("someone changed the files in {}; delete this directory and sowa will fetch them again",
                "ktoś zmienił pliki w {}; usuń ten katalog, a sowa pobierze je od nowa", path));
        }
        if marked(p) != m.from {
            return Err(t!("{} has code from another address; run sowa add {} --branch {}", "w {} jest kod z innego adresu; uruchom sowa add {} --branch {}", path, p.url, p.version));
        }
    } else if hash(&files) != p.hash {
        return Err(t!("the files in {} do not match the hash of version {}; delete this directory and sowa will fetch them again",
            "pliki w {} nie zgadzają się z hashem wersji {}; usuń ten katalog, a sowa pobierze je od nowa", path, p.version));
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
    // W starszym protokole serwer może odmówić commita, na który nie wskazuje żaden tag ani gałąź.
    cmd.args(["-c", "protocol.version=2", "-c", "protocol.allow=never", "-c", "protocol.https.allow=always", "-c", "protocol.ssh.allow=always"]).args(args);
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

// Jedno polecenie próbuje kilku zestawów wersji. Każdą listę i każdą wersję pobiera raz.
static LISTS: Mutex<BTreeMap<String, Vec<String>>> = Mutex::new(BTreeMap::new());
static RELEASES: Mutex<BTreeMap<(String, String), Fetched>> = Mutex::new(BTreeMap::new());

// Wszystkie wydane wersje, od najstarszej.
fn versions(url: &str) -> Result<Vec<String>, String> {
    if let Some(all) = LISTS.lock().unwrap().get(url) {
        return Ok(all.clone());
    }
    let out = git(&["ls-remote", "--tags", "--refs", "--", url], None).map_err(|e| t!("cannot fetch the list of versions from {}:\n  {}", "nie da się pobrać listy wersji z {}:\n  {}", url, e))?;
    let out = String::from_utf8_lossy(&out);
    let mut all: Vec<&str> = out.lines().filter_map(|l| Some(l.split_once("refs/tags/v")?.1)).filter(|v| is_version(v)).collect();
    all.sort_by_key(|v| numbers(v));
    let all: Vec<String> = all.into_iter().map(str::to_string).collect();
    LISTS.lock().unwrap().insert(url.to_string(), all.clone());
    Ok(all)
}

fn latest(url: &str) -> Result<String, String> {
    versions(url)?.pop().ok_or_else(|| t!("{} has no version; a version is a tag, e.g. v0.0.1", "{} nie ma żadnej wersji; wersja to tag, np. v0.0.1", url))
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

#[derive(Clone)]
struct Fetched {
    commit: String,
    // Kiedy powstał tag albo commit, w sekundach od 1970.
    at: u64,
    files: Vec<(String, Vec<u8>)>,
}

// Wydana wersja, czyli to, na co wskazuje dziś jej tag.
fn release(url: &str, version: &str) -> Result<Fetched, String> {
    let key = (url.to_string(), version.to_string());
    if let Some(got) = RELEASES.lock().unwrap().get(&key) {
        return Ok(got.clone());
    }
    let got = fetch(url, &format!("refs/tags/v{}", version))
        .map_err(|e| t!("cannot fetch version {} (tag v{}) from {}:\n  {}", "nie da się pobrać wersji {} (tag v{}) z {}:\n  {}", version, version, url, e))?;
    RELEASES.lock().unwrap().insert(key, got.clone());
    Ok(got)
}

// Najnowszy commit gałęzi.
fn newest(url: &str, branch: &str) -> Result<Fetched, String> {
    fetch(url, &format!("refs/heads/{}", branch))
        .map_err(|e| t!("cannot fetch branch {} from {}:\n  {}", "nie da się pobrać gałęzi {} z {}:\n  {}", branch, url, e))
}

// Pliki commita albo tagu prosto z bazy gita. Bez checkoutu .gitattributes i ustawienia użytkownika nie zmienią
// treści, a z cudzego repozytorium nic się nie uruchamia.
fn fetch(url: &str, what: &str) -> Result<Fetched, String> {
    let tmp = Temp::new()?;
    let repo = tmp.0.join("repo").to_string_lossy().into_owned();
    git(&["init", "--quiet", "--bare", "--template=", &repo], None)?;
    git(&["-C", &repo, "fetch", "--quiet", "--depth=1", "--no-tags", "--no-recurse-submodules", "--", url, what], None)?;
    let commit = git(&["-C", &repo, "rev-parse", "--verify", "FETCH_HEAD^{commit}"], None)?;
    let commit = String::from_utf8_lossy(&commit).trim().to_string();
    let object = |id: &str| git(&["-C", &repo, "cat-file", "-p", id], None).map(|o| made(&String::from_utf8_lossy(&o)));
    let at = object("FETCH_HEAD")?.max(object(&commit)?);
    let tree = git(&["-C", &repo, "ls-tree", "-r", "-z", "FETCH_HEAD^{tree}"], None)?;
    let (mut names, mut ids) = (vec![], String::new());
    for l in tree.split(|b| *b == 0).filter(|l| !l.is_empty()) {
        let l = std::str::from_utf8(l).map_err(|_| tr("a file name is not UTF-8 text", "nazwa pliku nie jest tekstem UTF-8"))?;
        let (info, name) = l.split_once('\t').ok_or(tr("git ls-tree: unknown output", "git ls-tree: nieznany wynik"))?;
        if name.split('/').any(|x| x.starts_with('.')) {
            continue;
        }
        if name.split('/').any(|x| x.is_empty()) || name.contains(|c: char| c.is_control() || c == '\\') {
            return Err(t!("bad file name {}", "zła nazwa pliku {}", quote(name)));
        }
        let info: Vec<&str> = info.split(' ').collect();
        if !matches!(info[0], "100644" | "100755") {
            return Err(t!("{} is a link or another repository, and a library can have only regular files",
                "{} to dowiązanie albo inne repozytorium, a biblioteka może mieć tylko zwykłe pliki", name));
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
    Ok(Fetched { commit, at, files })
}

// Sekundy od 1970 z nagłówka tagu (`tagger Imię <adres> 1767225600 +0100`) albo commita (`committer …`).
// Po pustej linii stoi już opis.
fn made(object: &str) -> u64 {
    let who = |l: &&str| l.starts_with("tagger ") || l.starts_with("committer ");
    let line = object.lines().take_while(|l| !l.is_empty()).find(who);
    line.and_then(|l| l.rsplit(' ').nth(1)?.parse().ok()).unwrap_or(0)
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

// Zapisuje źródła i plik od `note` w `dir` jednym krokiem: inne polecenie w tym samym projekcie nie zobaczy połowy plików.
fn store(files: &[(String, Vec<u8>)], note: &[(String, Vec<u8>)], dir: &Path) -> Result<(), String> {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let new = dir.with_file_name(format!(".new-{}-{}", std::process::id(), n));
    let err = |e: std::io::Error| format!("{}: {}", dir.display(), e);
    let done = write(files, &new).and_then(|_| write(note, &new)).and_then(|_| fs::rename(&new, dir).map_err(err));
    // Także w projekcie bez .sowa/ w .gitignore źródła nie trafią do gita.
    let _ = fs::write(dir.with_file_name(".gitignore"), "*\n");
    if done.is_err() {
        let _ = fs::remove_dir_all(&new);
    }
    // Drugie polecenie mogło zdążyć pierwsze; treść i tak sprawdza potem verified.
    if dir.is_dir() { Ok(()) } else { done }
}

// Pobiera do `dir` brakujące źródła z commita z sowa.toml albo najnowsze z gałęzi.
pub fn download(dir: &Path, key: &str, p: &Pin) -> Result<(), String> {
    eprintln!("{}", t!("fetching {} {} from {}", "pobieram {} {} z {}", key, p.version, p.url));
    if p.is_branch() {
        let got = newest(p.url, p.version)?;
        return store(&got.files, &note(p, &got), dir);
    }
    let got = fetch(p.url, p.commit).map_err(|e| t!("cannot fetch version {} (commit {}) from {}:\n  {}", "nie da się pobrać wersji {} (commit {}) z {}:\n  {}", p.version, p.commit, p.url, e))?;
    same_files(&got, p)?;
    store(&got.files, &[], dir)
}

fn same_files(got: &Fetched, p: &Pin) -> Result<(), String> {
    if hash(&got.files) != p.hash {
        return Err(t!("commit {} from {} has other files than the hash in sowa.toml says", "commit {} z {} ma inne pliki, niż mówi hash w sowa.toml", p.commit, p.url));
    }
    Ok(())
}

// Dla sowa review: projekt w `to`, rozpakowany z gita, dostaje źródła, które ma już `from`. Resztę się pobiera.
pub fn reuse(from: &Path, to: &Path) {
    for e in entries(to) {
        let (path, Ok(p)) = (place(&e), pin(&e)) else { continue };
        let (mut files, dir) = (vec![], from.join(&path));
        if !to.join(&path).exists() && verified(&dir, &path, &p).is_ok() && read(&dir, "", &mut files).is_ok() {
            let note = fs::read(dir.join(MARK)).ok().filter(|_| p.is_branch()).map(|t| (MARK.to_string(), t));
            let _ = store(&files, note.as_slice(), &to.join(&path));
        }
    }
}

fn entries(root: &Path) -> Vec<Entry> {
    let doc = fs::read_to_string(root.join("sowa.toml")).ok().and_then(|s| toml::parse(&s).ok());
    doc.and_then(|mut d| d.remove(SECTION)).unwrap_or_default().into_iter().filter(is_git).collect()
}

// Czy projekt ma w sowa.toml biblioteki z gita.
pub fn uses_any(root: &Path) -> bool {
    !entries(root).is_empty()
}

// Commit w bazie, w której wpis go nie miał.
const NO_COMMIT: &str = "0000000000000000000000000000000000000000";

// Stare commity aplikacji mają wpis bez pola commit, a źródła w libs/. sowa review zmienia je tu w rozpakowanym
// katalogu na dzisiejszy układ, żeby porównać te same biblioteki.
pub fn rename_old(root: &Path) {
    let file = root.join("sowa.toml");
    let Ok(mut text) = fs::read_to_string(&file) else { return };
    for mut e in entries(root) {
        let old = root.join(OLD_DIR).join(&e.key);
        let Value::Table(kv) = &mut e.value else { continue };
        if kv.iter().any(|(k, _)| k == "commit") || !library::good_name(&e.key) || !old.join("sowa.toml").is_file() {
            continue;
        }
        kv.push(("commit".into(), Value::Str(NO_COMMIT.into())));
        let (path, Ok(p)) = (root.join(place(&e)), pin(&e)) else { continue };
        let alias = e.value.str("name").map_or(String::new(), |n| format!(", name = {}", quote(n)));
        text = with_line(&text, Some(e.line), true, &format!("{} = {{ {}{} }}", e.key, fields(&p), alias));
        let _ = fs::create_dir_all(root.join(DIR)).and_then(|_| fs::rename(&old, path));
    }
    let _ = fs::write(&file, text);
}

// Aplikacja i wpis biblioteki, której źródła leżą w `root`, czyli w .sowa/libs/ tej aplikacji.
pub fn used_by(root: &Path) -> Option<(PathBuf, String)> {
    let root = fs::canonicalize(root).ok()?;
    let app = root.parent().filter(|d| d.ends_with(DIR))?.parent()?.parent()?.to_path_buf();
    let key = entries(&app).iter().find(|e| app.join(place(e)) == root)?.key.clone();
    Some((app, key))
}

// Wersje zgodne według numerów mają tę samą pierwszą liczbę. Środkowa nic tu nie znaczy: rośnie co dziesiąte wydanie.
pub fn series(v: &str) -> String {
    numbers(v).map_or(v.to_string(), |[major, ..]| format!("{}.x", major))
}

// Numer następnego wydania: po 0.0.8 jest 0.0.9, a po nim 0.1.0. Pierwszą liczbę zmienia tylko człowiek, więc po 0.9.9
// jest 0.10.0.
pub fn following([a, b, c]: [u32; 3]) -> [u32; 3] {
    if c < 9 { [a, b, c + 1] } else { [a, b + 1, 0] }
}

// Czy wersja `have` wystarcza bibliotece, która potrzebuje `need`. Gałąź wystarcza zawsze: kto ją wpisał, próbuje
// nowego kodu, a czy on pasuje, powie sprawdzanie typów.
pub fn enough(have: &str, need: &str) -> bool {
    !is_version(have) || series(have) == series(need) && numbers(have) >= numbers(need)
}

// Adres bez różnic w zapisie, które prowadzą do tego samego repozytorium.
pub fn same_url(url: &str) -> &str {
    let url = url.trim_end_matches('/');
    url.strip_suffix(".git").unwrap_or(url)
}

// Dla sowa check --ci: czy wersje z sowa.toml są pod swoimi adresami tym samym commitem i mają tę samą treść.
pub fn confirm(p: &Project) -> Result<(), String> {
    for e in p.toml.get(SECTION).into_iter().flatten().filter(|e| is_git(e)) {
        let pin = pin(e)?;
        if let Some(d) = unreleased(p).into_iter().next() {
            return Err(t!("error: {}", "błąd: {}", d));
        }
        let now = release(pin.url, pin.version)?;
        if now.commit != pin.commit {
            return Err(t!(
                "error: sowa.toml:{}: {} is not version {} from {}\n      the tag v{} points to commit {}, and sowa.toml has {}\n      someone changed the entry in the project or moved the tag",
                    "błąd: sowa.toml:{}: {} to nie jest wersja {} z {}\n      tag v{} wskazuje commit {}, a w sowa.toml jest {}\n      ktoś zmienił wpis w projekcie albo przesunął tag",
                e.line, e.key, pin.version, pin.url, pin.version, now.commit, pin.commit
            ));
        }
        same_files(&now, &pin).map_err(|m| t!("error: sowa.toml:{}: {}: {}", "błąd: sowa.toml:{}: {}: {}", e.line, e.key, m))?;
    }
    Ok(())
}

fn branches(p: &Project) -> impl Iterator<Item = (&Entry, Pin<'_>)> {
    p.toml.get(SECTION).into_iter().flatten().filter(|e| is_git(e)).filter_map(|e| Some((e, pin(e).ok().filter(Pin::is_branch)?)))
}

// Biblioteki z gałęzi, z którymi programu nie da się zbudować: jutro z tego samego sowa.toml wyszedłby inny.
pub fn unreleased(p: &Project) -> Vec<Diag> {
    branches(p).map(|(e, b)| library::wrong_entry(e, t!("branch {} is only for development, because its code can change any time; write a released version: sowa add {}",
        "gałąź {} jest tylko na czas pracy, bo jej kod może się w każdej chwili zmienić; wpisz wydaną wersję: sowa add {}", b.version, b.url))).collect()
}

fn short(commit: &str) -> &str {
    commit.get(..7).unwrap_or(commit)
}

pub fn warnings(p: &Project) -> Vec<Diag> {
    // Bibliotece zgłasza to jako błąd library::rules.
    branches(p).filter(|_| !library::is_library(p)).map(|(e, b)| {
        let commit = mark(&p.root.join(place(e))).commit;
        library::wrong_entry(e, t!("code from branch {} (commit {}), only for development; sowa build needs a released version",
            "kod z gałęzi {} (commit {}), tylko na czas pracy; sowa build wymaga wydanej wersji", b.version, short(&commit)))
    }).collect()
}

// Aplikacja dostaje bibliotekę razem z tymi, których ona używa, więc niewydany kod trafiłby do cudzych programów.
pub fn only_released(p: &Pin) -> String {
    t!("a library can use only released versions of other libraries, and this is branch {}; run sowa add {}",
        "biblioteka może używać tylko wydanych wersji innych bibliotek, a to gałąź {}; uruchom sowa add {}", p.version, p.url)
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

// Biblioteka, którą sowa add pobrało do katalogu tymczasowego i chce wpisać do sowa.toml.
struct New {
    url: String,
    // Numer albo nazwa gałęzi.
    version: String,
    hash: String,
    got: Fetched,
    dir: Temp,
    name: String,
    src: String,
    key: String,
    // Dzisiejszy wpis, gdy biblioteka w nim jest.
    old: Option<Entry>,
    // Biblioteka, która jej potrzebuje. Pusta przy tej, którą podał człowiek.
    user: String,
    // Zmieniana biblioteka, z którą dotychczasowa wersja tej nie działa. Pusta, gdy powód jest inny.
    uses: String,
    // Commit źródeł z tej samej gałęzi, które leżały tu do tej pory.
    had: String,
}

impl New {
    fn pin(&self) -> Pin<'_> {
        Pin { url: &self.url, version: &self.version, commit: &self.got.commit, hash: &self.hash }
    }

    fn line(&self, key: &str) -> String {
        let alias = if key == self.name { String::new() } else { format!(", name = {}", quote(&self.name)) };
        format!("{} = {{ {}{} }}", key, fields(&self.pin()), alias)
    }

    fn before(&self) -> Option<&str> {
        self.old.as_ref().and_then(|e| e.value.str("version").or(e.value.str("branch"))).filter(|v| *v != self.version)
    }

    fn because(&self) -> String {
        if self.uses.is_empty() { t!("because {} uses it", "bo używa jej {}", self.user) } else { t!("because it uses {}", "bo używa {}", self.uses) }
    }

    fn what(&self) -> String {
        self.before().map_or(format!("{} {}", self.key, self.version), |v| format!("{} {} → {}", self.key, v, self.version))
    }
}

// Pobiera wydaną wersję albo gałąź poza projekt, żeby zła biblioteka nic w nim nie zmieniła.
fn fetch_new(url: &str, version: &str, user: &str, old: Option<&Entry>) -> Result<New, String> {
    let got = if is_version(version) { release(url, version)? } else { newest(url, version)? };
    let dir = Temp::new()?;
    write(&note(&Pin { url, version, commit: "", hash: "" }, &got), &dir.0)?;
    write(&got.files, &dir.0)?;
    if !dir.0.join("sowa.toml").is_file() {
        return Err(t!("{} {} has no sowa.toml, so it is not a Sowa library", "{} {} nie ma sowa.toml, więc to nie jest biblioteka w Sowie", url, version));
    }
    let (proj, _) = project::parse(&dir.0).map_err(|ds| errors(url, version, &ds))?;
    if let Some(why) = library::why_not(&proj) {
        return Err(t!("{} {} is not a library: {}", "{} {} nie jest biblioteką: {}", url, version, why));
    }
    if proj.rust {
        return Err(format!("{}: {}", url, rust_code(&proj.name)));
    }
    let (url, version, hash, key) = (url.to_string(), version.to_string(), hash(&got.files), String::new());
    Ok(New { url, version, hash, got, dir, name: proj.name, src: proj.src_dir, key, old: old.cloned(), user: user.to_string(), uses: String::new(), had: String::new() })
}

fn errors(url: &str, version: &str, ds: &[Diag]) -> String {
    let ds: Vec<String> = ds.iter().map(|d| format!("\n  {}", d)).collect();
    t!("{} {} has errors:{}", "{} {} ma błędy:{}", url, version, ds.concat())
}

fn read_toml(root: &Path) -> Result<String, String> {
    fs::read_to_string(root.join("sowa.toml")).map_err(|e| format!("sowa.toml: {}", e))
}

fn write_toml(root: &Path, text: &str) -> Result<(), String> {
    fs::write(root.join("sowa.toml"), text).map_err(|e| format!("sowa.toml: {}", e))
}

fn parsed(text: &str) -> Result<toml::Doc, String> {
    toml::parse(text).map_err(|(l, m)| format!("sowa.toml:{}: {}", l, m))
}

// Pobiera wersję biblioteki (bez podanej najnowszą) albo gałąź i dopisuje ją do sowa.toml albo zmienia wpis. Razem z nią
// wpisuje biblioteki, których ona używa: aplikacja ma wszystkie u siebie (library.rs).
pub fn add(root: &Path, url: &str, version: Option<&str>) -> Result<String, String> {
    let url = checked_url(url)?;
    let text = read_toml(root)?;
    parsed(&text)?;
    let version = match version {
        Some(v) => v.to_string(),
        None => latest(url)?,
    };
    let (text, new) = plan(root, &text, url, &version)?;
    for n in &new {
        place_sources(root, n)?;
    }
    write_toml(root, &text)?;
    Ok(said(root, &new))
}

// Biblioteka, którą trzeba zmienić, i ta, z którą jej dotychczasowa wersja nie działa (albo nic).
struct Target {
    url: String,
    version: String,
    uses: String,
}

// Dlaczego zmiana się nie udała. `by` to wpis, który ją blokuje, i zmieniana biblioteka, której on używa.
struct Stop {
    why: String,
    by: Option<(Entry, String)>,
}

impl From<String> for Stop {
    fn from(why: String) -> Stop {
        Stop { why, by: None }
    }
}

// Sprawdzona zmiana, której nie ma jeszcze w projekcie: sowa.toml z nowymi wpisami i biblioteki do zapisania.
// Pierwsza to ta spod `url`, a reszta to te, których ona potrzebuje, i te, których dotychczasowe wersje z nią nie
// działają. Takie podnosi się razem z nią do najnowszej zgodnej.
fn plan(root: &Path, text: &str, url: &str, version: &str) -> Result<(String, Vec<New>), String> {
    let mut targets = vec![Target { url: url.to_string(), version: version.to_string(), uses: String::new() }];
    let mut blocked = None;
    loop {
        let stop = match plan_all(root, text, &targets) {
            Ok(done) => return Ok(done),
            Err(stop) => stop,
        };
        // Gdy nie pasuje dopiero nowa wersja blokującej, człowiek ma wiedzieć i co blokuje, i co z tą nową jest nie tak.
        let Some((e, uses)) = stop.by else { return Err(blocked.map_or(stop.why.clone(), |b: String| format!("{}\n{}", b, stop.why))) };
        let Some((url, version)) = newer(&e)? else { return Err(stop.why) };
        targets.push(Target { url, version, uses });
        blocked = Some(stop.why);
    }
}

// Adres i najnowsza zgodna wersja biblioteki, jeśli jest nowsza niż we wpisie.
fn newer(e: &Entry) -> Result<Option<(String, String)>, String> {
    let Some(p) = pin(e).ok().filter(|p| is_git(e) && !p.is_branch()) else { return Ok(None) };
    Ok(versions(p.url)?.into_iter().rfind(|v| enough(v, p.version) && v != p.version).map(|v| (p.url.to_string(), v)))
}

fn plan_all(root: &Path, text: &str, targets: &[Target]) -> Result<(String, Vec<New>), Stop> {
    let doc = parsed(text)?;
    let none = vec![];
    let entries = doc.get(SECTION).unwrap_or(&none);
    let first = targets.iter().map(|t| Ok(New { uses: t.uses.clone(), ..fetch_new(&t.url, &t.version, "", find(entries, &t.url))? }));
    let mut new = needed(entries, first.collect::<Result<_, String>>()?)?;
    let users = users(root, entries, &new)?;
    try_out(root, &new, &users)?;

    for i in 0..new.len() {
        let used = |k: &str| {
            let entry = entries.iter().any(|e| e.key == k || e.value.str("name") == Some(k));
            let dir = ["src", "impl"].iter().any(|d| root.join(project::setting(&doc, d, d)).join(k).is_dir());
            entry || dir || new.iter().any(|n| n.key == k) || k == library::RUST && entries.iter().any(library::is_rust)
        };
        new[i].key = new[i].old.as_ref().map_or_else(|| library::free_key(&new[i].name, &used), |e| e.key.clone());
        new[i].had = mark(&root.join(sources(&new[i].key, &new[i].version))).commit;
    }
    let mut text = text.to_string();
    for n in &new {
        // Poprzedni wpis mógł przesunąć linie.
        let doc = parsed(&text)?;
        let at = |k: &str| doc.get(SECTION)?.iter().find(|e| e.key == k).map(|e| e.line);
        let last = doc.get(SECTION).and_then(|es| es.last()).map(|e| e.line);
        text = with_line(&text, at(&n.key).or(last), n.old.is_some(), &n.line(&n.key));
    }
    Ok((text, new))
}

fn find<'a>(entries: &'a [Entry], url: &str) -> Option<&'a Entry> {
    entries.iter().find(|e| e.value.str("git").is_some_and(|u| same_url(u) == same_url(url)))
}

// Biblioteki z polecenia i wszystkie, których używają, a których nie ma jeszcze w sowa.toml albo są za stare.
fn needed(entries: &[Entry], mut new: Vec<New>) -> Result<Vec<New>, String> {
    let first = new.len();
    let mut i = 0;
    while i < new.len() {
        let user = (new[i].name.clone(), new[i].version.clone());
        for e in self::entries(&new[i].dir.0) {
            let need = pin(&e).map_err(|m| errors(&new[i].url, &new[i].version, &[library::wrong_entry(&e, m)]))?;
            if need.is_branch() {
                return Err(errors(&new[i].url, &new[i].version, &[library::wrong_entry(&e, only_released(&need))]));
            }
            let name = library::own(&e);
            let apart = |have: &str, whose: String| {
                t!("{} {} needs {} {}, and {} {}, and these versions do not fit together; choose another version of {} or {}",
                    "{} {} potrzebuje {} {}, a {} {}, i te wersje do siebie nie pasują; wybierz inną wersję {} albo {}", user.0, user.1, name, need.version, whose, have, user.0, name)
            };
            let mut old = find(entries, need.url);
            if let Some(k) = new.iter().position(|n| same_url(&n.url) == same_url(need.url)) {
                if enough(&new[k].version, need.version) {
                    continue;
                }
                if k < first || k == i || series(&new[k].version) != series(need.version) {
                    let whose = if k < first { tr("this command adds", "to polecenie dodaje").to_string() } else { t!("{} needs", "{} potrzebuje", new[k].user) };
                    return Err(apart(&new[k].version, whose));
                }
                // Nowsza wersja może używać innych bibliotek niż ta, więc jej wpisy też trzeba przejrzeć.
                old = new.remove(k).old.as_ref().and_then(|o| find(entries, o.value.str("git")?));
                i -= (k < i) as usize;
            } else if let Some(have) = old {
                let have = pin(have).map_err(|m| format!("sowa.toml:{}: [{}] {}: {}", have.line, SECTION, have.key, m))?.version;
                if enough(have, need.version) {
                    continue;
                }
                // Starszą podnosi się sama, ale nowszej nikt nie cofnie bez decyzji człowieka.
                if numbers(have) > numbers(need.version) {
                    return Err(apart(have, tr("sowa.toml has", "w sowa.toml jest").to_string()));
                }
            }
            let got = fetch_new(need.url, need.version, &user.0, old)?;
            if got.got.commit != need.commit || got.hash != need.hash {
                return Err(t!("version {} from {} is not the one that {} {} was made with: tag v{} points to commit {}, and its sowa.toml has {}; someone moved the tag",
                    "wersja {} z {} to nie ta, z którą powstało {} {}: tag v{} wskazuje commit {}, a w jej sowa.toml jest {}; ktoś przesunął tag",
                    need.version, need.url, user.0, user.1, need.version, got.got.commit, need.commit));
            }
            new.push(got);
        }
        i += 1;
    }
    // Biblioteka, której używała tylko zastąpiona wersja innej, nie jest już potrzebna.
    let mut keep: Vec<usize> = (0..first).collect();
    let mut i = 0;
    while i < keep.len() {
        for e in self::entries(&new[keep[i]].dir.0) {
            let k = new.iter().position(|n| e.value.str("git").is_some_and(|u| same_url(u) == same_url(&n.url)));
            keep.extend(k.filter(|k| !keep.contains(k)));
        }
        i += 1;
    }
    Ok(new.into_iter().enumerate().filter(|(k, _)| keep.contains(k)).map(|(_, n)| n).collect())
}

// Pobiera źródła wpisu z gita, gdy ich nie ma. Wpis, którego nie da się wczytać, zgłosi sowa check. Tu nie może
// przeszkodzić w zmianie innej biblioteki.
fn fill(dir: &Path, e: &Entry) {
    if let (true, Ok(p), false) = (is_git(e), pin(e), dir.exists()) {
        let _ = download(dir, &e.key, &p);
    }
}

// Wpisy, których to polecenie nie zmienia, a które używają zmienianych bibliotek albo są przez nie używane.
fn users(root: &Path, entries: &[Entry], new: &[New]) -> Result<Vec<Entry>, Stop> {
    let is_new = |url: &str| new.iter().find(|n| same_url(&n.url) == same_url(url));
    let mut out: Vec<Entry> = vec![];
    for e in entries.iter().filter(|e| e.value.str("git").is_none_or(|u| is_new(u).is_none())) {
        let Some((false, path)) = library::dir(e) else { continue };
        let dir = root.join(&path);
        fill(&dir, e);
        for need in self::entries(&dir) {
            let (Ok(need), Some(n)) = (pin(&need), need.value.str("git").and_then(is_new)) else { continue };
            if !need.is_branch() && !enough(&n.version, need.version) {
                let next = if is_git(e) {
                    t!("the newest compatible version of {} does not work with it", "najnowsza zgodna wersja {} z nią nie działa", e.key)
                } else {
                    t!("first run sowa add {} {} {}", "najpierw uruchom sowa add {} {} {}", n.url, n.version, path)
                };
                let why = t!("{} uses {} {}, and this command would change it to {}; {}", "{} używa {} {}, a to polecenie zmieniłoby ją na {}; {}", e.key, n.name, need.version, n.version, next);
                return Err(Stop { why, by: Some((e.clone(), n.name.clone())) });
            }
            // Biblioteka z katalogu może używać innych z katalogu. Sprawdzi ją sowa check.
            if is_git(e) && !out.iter().any(|x| x.key == e.key) {
                out.push(e.clone());
            }
        }
    }
    // Ich biblioteki, także te, których używają biblioteki dopiero dodawane.
    let mut todo: Vec<PathBuf> = new.iter().map(|n| n.dir.0.clone()).chain(out.iter().filter_map(|e| Some(root.join(library::dir(e)?.1)))).collect();
    while let Some(dir) = todo.pop() {
        for need in self::entries(&dir) {
            let Some(url) = need.value.str("git").filter(|u| is_new(u).is_none()) else { continue };
            if let Some(e) = find(entries, url).filter(|e| !out.iter().any(|x| x.key == e.key)) {
                out.push(e.clone());
                todo.push(root.join(place(e)));
            }
        }
    }
    Ok(out)
}

// Sprawdza nowe biblioteki razem z tymi, które z nimi działają, zanim cokolwiek trafi do projektu.
fn try_out(root: &Path, new: &[New], users: &[Entry]) -> Result<(), Stop> {
    let mut dirs: Vec<(String, PathBuf)> = vec![];
    let (mut keys, mut text): (Vec<String>, String) = (vec![], format!("[project]\nname = \"app\"\n\n[{}]\n", SECTION));
    let mut free = |name: &str| {
        keys.push(library::free_key(name, &|k| keys.iter().any(|x| x == k)));
        keys.last().unwrap().clone()
    };
    for n in new {
        let key = free(&n.name);
        dirs.push((sources(&key, &n.version), n.dir.0.clone()));
        text += &format!("{}\n", n.line(&key));
    }
    for e in users {
        let (name, Ok(p)) = (library::own(e), pin(e)) else { continue };
        let key = free(name);
        let alias = if key == name { String::new() } else { format!(", name = {}", quote(name)) };
        dirs.push((sources(&key, p.version), root.join(place(e))));
        text += &format!("{} = {{ {}{} }}\n", key, fields(&p), alias);
    }
    let tmp = Temp::new()?;
    fs::write(tmp.0.join("sowa.toml"), text).map_err(|e| format!("{}: {}", tmp.0.display(), e))?;
    let at = |path: &str| dirs.iter().find(|(p, _)| p == path).map_or_else(|| root.join(path), |(_, d)| d.clone());
    // Błąd podaje plik w bibliotece, bo w projekcie jej jeszcze nie ma.
    let report = |ds: Vec<Diag>| {
        let inside = |d: &Diag| new.iter().zip(&dirs).find(|(_, (path, _))| d.file.starts_with(&format!("{}/", path)));
        let Some((n, (path, _))) = ds.iter().find_map(inside) else {
            let why = ds.iter().map(|d| if d.file == "sowa.toml" { d.msg.clone() } else { d.to_string() }).collect::<Vec<_>>().join("\n");
            // Dotychczasowa wersja nie działa z nową biblioteką, której używa.
            let old = |d: &Diag| users.iter().find(|e| dirs.iter().any(|(path, at)| *at == root.join(place(e)) && d.file.starts_with(&format!("{}/", path))));
            let by = ds.iter().find_map(old).and_then(|e| {
                let used = self::entries(&root.join(place(e)));
                let n = new.iter().find(|n| used.iter().any(|u| u.value.str("git").is_some_and(|u| same_url(u) == same_url(&n.url))))?;
                Some((e.clone(), n.name.clone()))
            });
            return Stop { why, by };
        };
        let own = ds.iter().filter_map(|d| Some(Diag { file: d.file.strip_prefix(&format!("{}/", path))?.to_string(), ..d.clone() }));
        errors(&n.url, &n.version, &own.collect::<Vec<_>>()).into()
    };
    let p = project::load_with(&tmp.0, &at).map_err(report)?;
    let bad: Vec<Diag> = p.libs.iter().flat_map(|l| library::rules(&l.proj).into_iter().map(|d| library::prefixed(&l.path, d)).chain(library::errors(l))).collect();
    if bad.is_empty() { Ok(()) } else { Err(report(bad)) }
}

// Kładzie źródła w .sowa/libs/ projektu.
fn place_sources(root: &Path, n: &New) -> Result<(), String> {
    let path = sources(&n.key, &n.version);
    let dir = root.join(&path);
    if dir.exists() && n.pin().is_branch() {
        // Zmiany zrobione ręcznie nie mogą zniknąć bez pytania, ale kod z innego adresu można wymienić.
        let m = mark(&dir);
        let (url, version) = m.from.rsplit_once(' ').unwrap_or((&n.url, &n.version));
        verified(&dir, &path, &Pin { url, version, ..n.pin() })?;
        fs::remove_dir_all(&dir).map_err(|e| format!("{}: {}", path, e))?;
    } else if dir.exists() && verified(&dir, &path, &n.pin()).is_err() {
        // Zmiany zrobione ręcznie nie mogą zniknąć bez pytania.
        let was = n.old.as_ref().and_then(|e| pin(e).ok());
        if !was.is_some_and(|p| verified(&dir, &path, &p).is_ok()) {
            return Err(t!("{} already exists and has other files than the version in sowa.toml; delete this directory and try again",
                "{} już istnieje i ma inne pliki niż wersja z sowa.toml; usuń ten katalog i powtórz", path));
        }
        fs::remove_dir_all(&dir).map_err(|e| format!("{}: {}", path, e))?;
    }
    if !dir.exists() {
        store(&n.got.files, &note(&n.pin(), &n.got), &dir)?;
    }
    // Na dysku, który nie rozróżnia wielkości liter, a.sowa i A.sowa to jeden plik.
    verified(&dir, &path, &n.pin()).map(|_| ())
}

fn said(root: &Path, new: &[New]) -> String {
    let n = &new[0];
    let (path, branch) = (sources(&n.key, &n.version), n.pin().is_branch());
    let at = match &n.had {
        _ if !branch => tr("commit and hash: sowa.toml", "commit i hash: sowa.toml").to_string(),
        had if had.is_empty() => format!("commit: {}", short(&n.got.commit)),
        had if *had == n.got.commit => t!("commit: {}, the same as before", "commit: {}, ten sam co dotąd", short(had)),
        had => format!("commit: {} → {}", short(had), short(&n.got.commit)),
    };
    let mut said = t!("{} from {}\n{}, sources: {}/ (outside git)\nwhat it provides: {}/{}/{}.sowa",
        "{} z {}\n{}, źródła: {}/ (poza gitem)\nco udostępnia: {}/{}/{}.sowa", n.what(), n.url, at, path, path, n.src, n.name);
    let had = Pin { commit: &n.had, ..n.pin() };
    let was = if branch && !n.had.is_empty() { Some(had) } else { n.old.as_ref().and_then(|e| pin(e).ok()).filter(|_| n.before().is_some()) };
    if let Some(l) = link(&n.pin(), was.as_ref()) {
        said += &t!("\non GitHub: {}", "\nna GitHubie: {}", l);
    }
    for n in &new[1..] {
        said += &t!("\nalso {} from {}, {}", "\ntakże {} z {}, {}", n.what(), n.url, n.because());
    }
    if n.before().is_some() {
        said += &t!("\nwhat changed: sowa review --base HEAD {}", "\nco się zmieniło: sowa review --base HEAD {}", path);
    }
    let copy = format!("{}/{}", OLD_DIR, n.key);
    if n.old.as_ref().is_some_and(|e| e.value.get("commit").is_none() && e.value.get("branch").is_none()) && root.join(&copy).join("sowa.toml").is_file() {
        said += &t!("\nthe sources in {}/ are no longer needed: git rm -r {}", "\nźródła w {}/ nie są już potrzebne: git rm -r {}", copy, copy);
    }
    if branch {
        said += &t!("\nonly for development: this command run again fetches newer code, and sowa build needs a released version: sowa add {}",
            "\ntylko na czas pracy: nowszy kod pobierze to samo polecenie, a sowa build wymaga wydanej wersji: sowa add {}", n.url);
    }
    said + &recent(new, now())
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

// Ostrzega przed wersją, w której nikt nie zdążył jeszcze znaleźć złego kodu. Datę ustawia autor, więc ten, kto
// przejął jego konto, może ją cofnąć. To pomoc, a nie zabezpieczenie.
fn recent(new: &[New], now: u64) -> String {
    let had = |n: &New| n.old.as_ref().and_then(|e| pin(e).ok()).is_some_and(|p| p.hash == n.hash);
    // Gałąź nie jest wydaniem i ma własne ostrzeżenie.
    let all: Vec<String> = new.iter().filter(|n| !n.pin().is_branch() && !had(n)).filter_map(|n| Some(format!("{} {} ({})", n.key, n.version, age(n.got.at, now)?))).collect();
    if all.is_empty() {
        return String::new();
    }
    t!("\nwarning: released recently: {}; a malicious version is usually found within a week, so wait if you can",
        "\nuwaga: wydane niedawno: {}; złośliwą wersję wykrywa się zwykle w ciągu tygodnia, więc jeśli możesz, poczekaj", all.join(", "))
}

// Jak dawno, jeśli to mniej niż tydzień. Data z przyszłości też jest świeża.
fn age(at: u64, now: u64) -> Option<String> {
    match now.saturating_sub(at) / 86_400 {
        0 => Some(tr("less than a day ago", "mniej niż dzień temu").to_string()),
        days @ 1..WEEK => Some(t!("{} ago", "{} temu", plural(days as usize, ["day", "days"], ["dzień", "dni", "dni"]))),
        _ => None,
    }
}

// ---------- sowa update ----------

// Podnosi każdą bibliotekę z wydaną wersją do najnowszej zgodnej według numeru. Wersja, która ma błędy albo nie pasuje
// do pozostałych, zostaje stara i nie zatrzymuje reszty. sowa.toml zapisuje się raz, na końcu.
pub fn update(root: &Path) -> Result<String, String> {
    let first = read_toml(root)?;
    let doc = parsed(&first)?;
    let none = vec![];
    let entries = doc.get(SECTION).unwrap_or(&none);
    let mut pins = vec![];
    for e in used_first(root, entries) {
        pins.push((&e.key, pin(e).map_err(|m| library::wrong_entry(e, m).to_string())?));
    }
    if pins.is_empty() {
        return Ok(tr("sowa.toml has no libraries from git", "w sowa.toml nie ma bibliotek z gita").to_string());
    }
    let (branches, pins): (Vec<_>, Vec<_>) = pins.into_iter().partition(|(_, p)| p.is_branch());
    let all = std::thread::scope(|s| {
        let lists: Vec<_> = pins.iter().map(|(_, p)| s.spawn(|| versions(p.url))).collect();
        lists.into_iter().map(|l| l.join().unwrap()).collect::<Result<Vec<_>, _>>()
    })?;

    let mut todo: Vec<(&str, &str)> = pins.iter().zip(&all).filter_map(|((_, p), all)| Some((p.url, &all.iter().rfind(|v| enough(v, p.version))?[..]))).collect();
    let (mut text, mut done) = (first.clone(), vec![]);
    // Wersja, która dziś nie pasuje, może pasować po zmianie innej, więc próbuje się tak długo, jak coś się zmienia.
    let kept = loop {
        let (before, mut kept) = (todo.len(), vec![]);
        for (url, version) in todo {
            match raise(root, &text, url, version) {
                Ok((t, new)) => {
                    text = t;
                    done.extend(new);
                }
                Err(why) => kept.push((url, version, why)),
            }
        }
        if kept.is_empty() || kept.len() == before {
            break kept;
        }
        todo = kept.iter().map(|k| (k.0, k.1)).collect();
    };
    if text != first {
        write_toml(root, &text)?;
    }

    let after = parsed(&text)?.remove(SECTION).unwrap_or_default();
    // Jedną bibliotekę mogły zmienić dwa kroki. Liczy się ostatni, a poprzednia wersja to ta sprzed polecenia.
    let mut new: Vec<New> = vec![];
    for n in done.into_iter().rev() {
        if !new.iter().any(|x| x.key == n.key) {
            new.push(New { old: find(entries, &n.url).cloned(), ..n });
        }
    }
    new.sort_by_key(|n| after.iter().position(|e| e.key == n.key));
    let mut said: Vec<String> = new.iter().map(raised).collect();
    if new.is_empty() && kept.is_empty() {
        said.push(tr("no library has a newer compatible version", "żadna biblioteka nie ma nowszej zgodnej wersji").to_string());
    }
    let current = |url: &str| find(&after, url).and_then(|e| Some((&e.key[..], e.value.str("version")?))).unwrap_or_default();
    for (url, _, why) in &kept {
        let (key, version) = current(url);
        said.push(t!("{} stays at {}: {}", "{} zostaje w wersji {}: {}", key, version, why));
    }
    for ((key, p), all) in pins.iter().zip(&all) {
        if let Some(v) = all.last().filter(|v| numbers(v) > numbers(current(p.url).1) && series(v) != series(current(p.url).1)) {
            said.push(t!("newer but not compatible: {} {} (now {}); the program may need changes: sowa add {} {}",
                "nowsza, ale niezgodna: {} {} (jest {}); program może wymagać zmian: sowa add {} {}", key, v, current(p.url).1, p.url, v));
        }
    }
    for (key, p) in &branches {
        said.push(t!("{} comes from branch {}; newer code: sowa add {} --branch {}", "{} jest z gałęzi {}; nowszy kod: sowa add {} --branch {}", key, p.version, p.url, p.version));
    }
    if !new.is_empty() {
        said.push(tr("does the program work with the new versions: sowa test", "czy program działa z nowymi wersjami: sowa test").to_string());
    }
    Ok(said.join("\n") + &recent(&new, now()))
}

// Wpisy z gita, każdy po tych, których używa. Nowa wersja biblioteki zastaje wtedy najnowsze, więc nie dopisuje
// innych tylko po to, żeby następny krok je zmienił.
fn used_first<'a>(root: &Path, entries: &'a [Entry]) -> Vec<&'a Entry> {
    fn visit<'a>(root: &Path, entries: &'a [Entry], e: &'a Entry, seen: &mut Vec<&'a str>, out: &mut Vec<&'a Entry>) {
        if seen.contains(&&e.key[..]) {
            return;
        }
        seen.push(&e.key);
        let dir = root.join(place(e));
        fill(&dir, e);
        for need in self::entries(&dir) {
            if let Some(e) = need.value.str("git").and_then(|u| find(entries, u)) {
                visit(root, entries, e, seen, out);
            }
        }
        out.push(e);
    }
    let (mut seen, mut out) = (vec![], vec![]);
    for e in entries.iter().filter(|e| is_git(e)) {
        visit(root, entries, e, &mut seen, &mut out);
    }
    out
}

// Czy kod projektu woła bibliotekę sam. Jej nazwa jest w nim zajęta, więc nie oznacza niczego innego.
fn calls(root: &Path, doc: &toml::Doc, key: &str) -> bool {
    let mut files = vec![];
    for (dir, ext) in [("src", project::SPEC), ("impl", project::CODE), ("tests", project::TESTS)] {
        project::walk(&root.join(project::setting(doc, dir, dir)), ext, &mut files);
    }
    let name = |c: char| c.is_alphanumeric() || c == '_' || c == '.';
    files.iter().any(|f| fs::read_to_string(f).is_ok_and(|s| s.match_indices(&format!("{}.", key)).any(|(i, _)| !s[..i].ends_with(name))))
}

// Jeden krok: podnosi bibliotekę i te, które trzeba zmienić razem z nią. Niezgodną wersję może dostać tylko
// biblioteka, której program sam nie woła. Czy inne biblioteki z nią działają, sprawdza plan.
fn raise(root: &Path, text: &str, url: &str, version: &str) -> Result<(String, Vec<New>), String> {
    let doc = parsed(text)?;
    if doc.get(SECTION).and_then(|es| pin(find(es, url)?).ok()).is_some_and(|p| enough(p.version, version)) {
        return Ok((text.to_string(), vec![]));
    }
    let (text, new) = plan(root, text, url, version)?;
    for n in &new {
        if let Some(had) = n.before().filter(|had| series(had) != series(&n.version) && calls(root, &doc, &n.key)) {
            return Err(t!("{} {} needs {} {}, which is not compatible with {}, and the program uses {} itself, so it may need changes: sowa add {} {}",
                "{} {} potrzebuje {} {}, a ta wersja jest niezgodna z {}; program sam używa {}, więc może wymagać zmian: sowa add {} {}", new[0].key, version, n.key, n.version, had, n.key, url, version));
        }
    }
    for n in &new {
        place_sources(root, n)?;
    }
    Ok((text, new))
}

fn raised(n: &New) -> String {
    let same = n.before().is_some_and(|had| series(had) == series(&n.version));
    let why = if same { String::new() } else { format!(", {}", n.because()) };
    let mut said = t!("{} from {}{}", "{} z {}{}", n.what(), n.url, why);
    let was = n.old.as_ref().and_then(|e| pin(e).ok());
    if let Some(l) = link(&n.pin(), was.as_ref()) {
        said += &t!("\n  on GitHub: {}", "\n  na GitHubie: {}", l);
    }
    if was.is_some() {
        said += &t!("\n  what changed: sowa review --base HEAD {}", "\n  co się zmieniło: sowa review --base HEAD {}", sources(&n.key, &n.version));
    }
    said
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
    fn branch_entry() {
        for good in ["main", "fix/x-1", "v2", "1.0"] {
            assert!(branch_name(good).is_ok(), "{}", good);
        }
        for bad in ["", "1.0.0", "a b", "a~b", "a\"b", "ż"] {
            assert!(branch_name(bad).is_err(), "{}", bad);
        }
        assert_ne!(sources("a", "fix/x"), sources("a", "fix-x"));
        // Wpis z gałęzią nie ma commita, więc link prowadzi do gałęzi, a po odświeżeniu do różnicy dwóch commitów.
        let pin = |commit| Pin { url: "https://github.com/a/b", version: "main", commit, hash: "" };
        let to = |p: &Pin, old: Option<&Pin>| link(p, old).unwrap();
        assert_eq!(to(&pin(""), None), "https://github.com/a/b/tree/main");
        assert_eq!(to(&pin("2"), Some(&pin("1"))), "https://github.com/a/b/compare/1...2");
        assert_eq!(to(&pin("2"), Some(&pin("2"))), "https://github.com/a/b/tree/2");
    }

    #[test]
    fn toml_line() {
        let l = "a = { x = 1 }";
        assert_eq!(with_line("[project]\nname = \"p\"\n", None, false, l), "[project]\nname = \"p\"\n\n[libraries]\na = { x = 1 }\n");
        assert_eq!(with_line("[libraries] # cudze\n\n[test]\n", None, false, l), "[libraries] # cudze\na = { x = 1 }\n\n[test]\n");
        assert_eq!(with_line("[libraries]\nb = 1\n\n[test]\n", Some(2), false, l), "[libraries]\nb = 1\na = { x = 1 }\n\n[test]\n");
        assert_eq!(with_line("[libraries]\na = 1 # po co\n", Some(2), true, l), "[libraries]\na = { x = 1 } # po co\n");
    }

    // Linia z opisu nie udaje daty, a imię autora może mieć spacje.
    #[test]
    fn dates() {
        let commit = "tree 1\nauthor A <a@b> 5 +0100\ncommitter Ala Ma Kota <a@b> 1767225600 -0130\n\ncommitter x <x> 7 +0000\n";
        assert_eq!(made(commit), 1_767_225_600);
        assert_eq!(made("object 1\ntype commit\ntag v1.0.0\ntagger A <a@b> 9 +0000\n\nopis\n"), 9);
        assert_eq!(made("object 1\n\ntagger A <a@b> 9 +0000\n"), 0);
        let day = 86_400;
        assert!(age(0, 7 * day).is_none() && age(1, 7 * day).is_some() && age(9 * day, 7 * day).is_some());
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
