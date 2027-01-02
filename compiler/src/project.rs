// Wczytanie projektu: sowa.toml, specyfikacja z src/ (.sowa), kod z impl/ (.impl.sowa), testy z tests/ (.test.sowa), dokumentacja z docs/.

use crate::runtime::{pl, tr};
use crate::ast::*;
use crate::library::{self, Library};
use crate::parser::{parse_block_src, parse_file, parse_tests};
use crate::{gitlib, rustlib};
use crate::toml;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

#[derive(Clone)]
pub struct MdFile {
    pub rel: String,
    pub anchors: Vec<String>,
    // (kotwica, linia nagłówka) w kolejności z pliku
    pub headings: Vec<(String, usize)>,
    pub refs: Vec<(String, usize)>,
    // (linia pierwszej linii kodu, kod)
    pub blocks: Vec<(usize, String)>,
    // Te same bloki po parsowaniu, w tej samej kolejności.
    pub stmts: Vec<Result<Vec<Stmt>, Diag>>,
}

#[derive(Clone)]
pub struct Project {
    pub root: PathBuf,
    pub name: String,
    pub toml: toml::Doc,
    pub src_dir: String,
    pub impl_dir: String,
    pub docs_dir: String,
    pub tests_dir: String,
    pub files: Vec<SourceFile>,
    // Pliki z tests/. Osobno, bo niczego nie definiują: same testy funkcji z src/ i bloki `test`.
    pub tests: Vec<SourceFile>,
    pub docs: Vec<MdFile>,
    // (wzorzec ścieżki, właściciele) z CODEOWNERS
    pub codeowners: Vec<(String, Vec<String>)>,
    // Biblioteki z [libraries] i ich pliki z nazwami funkcji `biblioteka.funkcja` (library.rs).
    pub libs: Vec<Library>,
    pub lib_files: Vec<SourceFile>,
    // Biblioteka z kodem w Ruście: ma rust/ zamiast impl/ (rustlib.rs).
    pub rust: bool,
    // Katalogi w src/ i impl/, czyli przedrostki nazw (dirs.rs).
    pub dirs: Vec<String>,
    // W bibliotece typy z katalogów, które dostały nazwę w jej publicznym pliku: forms.Form → Form (short.rs).
    pub public: BTreeMap<String, String>,
    // Na ilu losowych danych sowa test sprawdza każdy warunek wyniku: [test] cases albo --cases.
    pub cases: usize,
}

// Gdy ani sowa.toml, ani --cases nie podaje liczby. Funkcja może być wolna, a te wywołania są automatyczne.
const CASES: usize = 10;

pub fn find_root(start: &Path) -> Option<PathBuf> {
    let mut p = fs::canonicalize(start).ok()?;
    loop {
        if p.join("sowa.toml").is_file() {
            return Some(p);
        }
        if !p.pop() {
            return None;
        }
    }
}

// Specyfikacja, kod i testy modułu mają tę samą nazwę, więc różnią się rozszerzeniem.
pub const SPEC: &str = ".sowa";
pub const CODE: &str = ".impl.sowa";
pub const TESTS: &str = ".test.sowa";
const DOCS: &str = ".md";

// Rozszerzenie pliku albo "", gdy to nie plik Sowy. Kod i testy też kończą się na .sowa, więc one są pierwsze.
fn ext_of(path: &str) -> &'static str {
    let name = path.rsplit('/').next().unwrap_or(path);
    [CODE, TESTS, SPEC, DOCS].into_iter().find(|e| name.len() > e.len() && name.ends_with(e)).unwrap_or("")
}

pub fn without_ext(path: &str) -> &str {
    &path[..path.len() - ext_of(path).len()]
}

// Pliki z rozszerzeniem `ext` z katalogu i podkatalogów.
pub fn walk(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            walk(&p, ext, out);
        } else if ext_of(&rel(dir, &p)) == ext {
            out.push(p);
        }
    }
}

fn rel(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/")
}

pub fn setting(doc: &toml::Doc, k: &str, def: &str) -> String {
    doc.get("project")
        .and_then(|es| es.iter().find(|e| e.key == k))
        .and_then(|e| if let toml::Value::Str(s) = &e.value { Some(s.clone()) } else { None })
        .unwrap_or_else(|| def.to_string())
}

// Sekcja [test]: ustawienia sowa test.
fn cases(doc: &toml::Doc, diags: &mut Vec<Diag>) -> usize {
    let mut n = CASES;
    for e in doc.get("test").into_iter().flatten() {
        let msg = match (e.key.as_str(), &e.value) {
            ("cases", toml::Value::Int(k)) if *k > 0 => {
                n = *k as usize;
                continue;
            }
            ("cases", _) => tr("[test] cases: expected a whole number from 1", "[test] cases: oczekiwano: liczba całkowita od 1").into(),
            (k, _) => t!("[test] {}: unknown key (cases)", "[test] {}: nieznany klucz (cases)", k),
        };
        diags.push(Diag::new("sowa.toml", e.line, msg));
    }
    n
}

// Sekcja [program]: ile czasu i pamięci może zająć gotowy program. Wynik: max_seconds, max_memory_mb
// i max_request_seconds, 0 gdy klucza nie ma. Sekcja [limits] to co innego: długość opisów.
pub fn program_limits(doc: &toml::Doc, diags: &mut Vec<Diag>) -> [u32; 3] {
    const KEYS: [&str; 3] = ["max_seconds", "max_memory_mb", "max_request_seconds"];
    let mut out = [0; 3];
    let server = doc.get("resources").into_iter().flatten().any(|e| e.value.str("type") == Some("Server"));
    for e in doc.get("program").into_iter().flatten() {
        let msg = match (KEYS.iter().position(|k| *k == e.key), &e.value) {
            (None, _) => t!("[program] {}: unknown key ({})", "[program] {}: nieznany klucz ({})", e.key, KEYS.join(", ")),
            (Some(2), _) if !server => tr("[program] max_request_seconds: needs a Server resource in [resources]", "[program] max_request_seconds: wymaga zasobu Server w [resources]").into(),
            (Some(i), toml::Value::Int(n)) if (1..=1_000_000_000).contains(n) => {
                out[i] = *n as u32;
                continue;
            }
            _ => t!("[program] {}: expected a whole number from 1 to 1000000000", "[program] {}: oczekiwano: liczba całkowita od 1 do 1000000000", e.key),
        };
        diags.push(Diag::new("sowa.toml", e.line, msg));
    }
    out
}

// `processes`, `log = false` i `max_body_mb` serwera z [resources]: liczba procesów, 0 gdy wystarczy jeden, 1, gdy program
// nie pisze wiersza o każdym zapytaniu, i limit treści, 0 gdy domyślny. Błędne wartości zgłasza check.
pub fn server_setup(doc: &toml::Doc) -> [u32; 3] {
    let mut out = [0; 3];
    for e in doc.get("resources").into_iter().flatten().filter(|e| e.value.str("type") == Some("Server")) {
        if let Some(toml::Value::Int(n @ 2..)) = e.value.get("processes") {
            out[0] = *n as u32;
        }
        if let Some(toml::Value::Bool(false)) = e.value.get("log") {
            out[1] = 1;
        }
        if let Some(toml::Value::Int(n @ 2..)) = e.value.get("max_body_mb") {
            out[2] = *n as u32;
        }
    }
    out
}

// Katalogi, z których czyta load, z rozszerzeniami plików, razem z katalogami bibliotek. Przy błędzie
// w sowa.toml domyślne.
pub fn dirs(root: &Path) -> Vec<(PathBuf, &'static str)> {
    let read = |root: &Path| {
        let doc = fs::read_to_string(root.join("sowa.toml")).ok().and_then(|s| toml::parse(&s).ok()).unwrap_or_default();
        let mut ds = [("src", SPEC), ("impl", CODE), ("tests", TESTS), ("docs", DOCS)].map(|(k, ext)| (root.join(setting(&doc, k, k)), ext)).to_vec();
        ds.extend([("rust/src", "rs"), (rustlib::MANIFEST, "toml"), ("rust/Cargo.lock", "lock")].map(|(p, ext)| (root.join(p), ext)));
        (doc, ds)
    };
    let (doc, mut out) = read(root);
    for path in library::paths(&doc) {
        let lib = root.join(path);
        out.extend(read(&lib).1);
        out.push((lib.join("sowa.toml"), "toml"));
    }
    out
}

// Plik z rozszerzeniem z innego katalogu nie wczytałby się i nic by o tym nie mówiło.
fn misplaced(root: &Path) -> Vec<Diag> {
    let mut out = vec![];
    for (dir, ext) in dirs(root) {
        if ext == DOCS || dir.is_file() {
            continue;
        }
        let mut paths = vec![];
        for other in [SPEC, CODE, TESTS].into_iter().filter(|e| *e != ext) {
            walk(&dir, other, &mut paths);
        }
        // Przy src = "." w środku mogą leżeć inne projekty; każdy sprawdza swoje pliki sam.
        paths.retain(|p| !p.ancestors().skip(1).take_while(|d| *d != dir).any(|d| d.join("sowa.toml").exists()));
        let name = Some(rel(root, &dir)).filter(|d| !d.is_empty()).unwrap_or(".".into());
        for p in paths {
            let path = rel(root, &p);
            let msg = t!("files in {}/ have the extension {}; change the name to {}{}", "pliki w {}/ mają rozszerzenie {}; zmień nazwę na {}{}", name, ext, without_ext(&path), ext);
            out.push(Diag::new(&path, 0, msg));
        }
    }
    out
}

// Stare commity mają kod w plikach .sw albo .sowa, a testy w .sowa. sowa review rozpakowuje taki commit
// i zmienia tu nazwy na dzisiejsze, żeby porównać te same pliki, a nie pokazać usunięte i nowe.
pub fn rename_old(root: &Path) {
    let doc = fs::read_to_string(root.join("sowa.toml")).ok().and_then(|s| toml::parse(&s).ok()).unwrap_or_default();
    for (key, ext) in [("impl", CODE), ("tests", TESTS)] {
        let dir = PathBuf::from(setting(&doc, key, key));
        // Tylko w rozpakowanym katalogu, nigdy poza nim.
        if dir.components().any(|c| !matches!(c, Component::Normal(_) | Component::CurDir)) {
            continue;
        }
        rename_in(&root.join(dir), ext);
    }
}

fn rename_in(dir: &Path, ext: &str) {
    for p in fs::read_dir(dir).into_iter().flatten().filter_map(|e| e.ok().map(|e| e.path())) {
        let path = p.to_string_lossy();
        let old = if ext_of(&path) == SPEC { Some(without_ext(&path)) } else { path.strip_suffix(".sw").filter(|_| ext == CODE) };
        if p.is_dir() && !p.is_symlink() {
            rename_in(&p, ext);
        } else if let Some(new) = old.map(|n| PathBuf::from(format!("{}{}", n, ext))).filter(|n| !n.exists()) {
            let _ = fs::rename(&p, new);
        }
    }
}

// Rozszerzenia sprawdza tylko tutaj, a nie w load_with, z którego korzysta też sowa review.
pub fn load(root: &Path) -> Result<Project, Vec<Diag>> {
    let wrong = misplaced(root);
    if !wrong.is_empty() {
        return Err(wrong);
    }
    // Biblioteka z .sowa/libs/ aplikacji dostaje inne biblioteki w tych wersjach, które ma ta aplikacja.
    if let Some((app, key)) = gitlib::used_by(root).filter(|_| gitlib::uses_any(root)) {
        let app = load(&app).map_err(|ds| ds.into_iter().map(|d| library::prefixed("../../..", d)).collect::<Vec<_>>())?;
        return Ok(Arc::unwrap_or_clone(app.libs.into_iter().find(|l| l.name == key).unwrap().proj));
    }
    load_with(root, &|path| root.join(path))
}

// Jak load, ale `at` mówi, gdzie leżą biblioteki: sowa review rozpakowuje je z gita gdzie indziej.
pub fn load_with(root: &Path, at: &dyn Fn(&str) -> PathBuf) -> Result<Project, Vec<Diag>> {
    let (mut p, reals) = parse(root)?;
    let diags = library::attach(&mut p, at);
    if !diags.is_empty() {
        return Err(diags);
    }
    let diags = finish(&mut p, reals);
    if diags.is_empty() { Ok(p) } else { Err(diags) }
}

// Ostatni krok wczytania: dopiero z podpiętymi bibliotekami wiadomo, jaki typ ma `0.5` w argumencie ich funkcji.
pub fn finish(p: &mut Project, reals: bool) -> Vec<Diag> {
    let diags = crate::short::attach(p);
    if diags.is_empty() {
        let reals = reals || !p.libs.is_empty();
        literals(p, reals);
        rust_bodies(p);
    }
    diags
}

// Po literals: dopisane funkcje powtarzają typy ze specyfikacji, więc `0.5` musi w nich już być Float.
fn rust_bodies(p: &mut Project) {
    if p.rust {
        p.lib_files.extend(rustlib::bodies(p));
    }
}

// Funkcje z ciałem z pliku w tests/, np. atrapa serwera. Są zwykłym kodem, tylko program ich nie woła, więc
// przechodzą do osobnego pliku wśród `files`. W tests/ zostają testy funkcji z src/ i bloki `test`.
fn helpers(f: &mut SourceFile, files: &[SourceFile]) -> Option<SourceFile> {
    let known = |name: &str| {
        let full = crate::dirs::full(f, name);
        files.iter().any(|x| x.items.iter().any(|it| matches!(it, Item::Fn(d) if crate::dirs::full(x, &d.name) == full)))
    };
    // Ciało funkcji, która jest już w src/ albo w impl/, zgłosi check.
    let (own, rest): (Vec<Item>, Vec<Item>) = f.items.iter().cloned().partition(|it| matches!(it, Item::Fn(d) if d.body.is_some() && !known(&d.name)));
    f.items = rest;
    let file = SourceFile { is_test: true, text: std::mem::take(&mut f.text), items: own, ..SourceFile::new(&f.path, &f.module, true) };
    (!file.items.is_empty()).then_some(file)
}

// Wzorce ścieżek z CODEOWNERS z ich właścicielami.
pub type Owners = Vec<(String, Vec<String>)>;

pub fn codeowners(read: impl Fn(&str) -> Option<String>) -> Owners {
    let text = crate::ci::OWNERS.iter().find_map(|f| read(f)).unwrap_or_default();
    let lines = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
    lines
        .filter_map(|l| {
            let mut words = l.split_whitespace().map(str::to_string);
            Some((words.next()?, words.collect()))
        })
        .collect()
}

// Projekt bez podpiętych bibliotek i czy ma liczby, których typ ustala finish.
pub fn parse(root: &Path) -> Result<(Project, bool), Vec<Diag>> {
    let mut diags = vec![];
    let toml_src = fs::read_to_string(root.join("sowa.toml")).map_err(|e| vec![Diag::new("sowa.toml", 0, e.to_string())])?;
    let doc = toml::parse(&toml_src).map_err(|(l, m)| vec![Diag::new("sowa.toml", l, m)])?;
    let get = |k: &str, def: &str| setting(&doc, k, def);
    let name = get("name", "app");
    let src_dir = get("src", "src");
    let impl_dir = get("impl", "impl");
    let docs_dir = get("docs", "docs");
    let tests_dir = get("tests", "tests");
    let cases = cases(&doc, &mut diags);
    program_limits(&doc, &mut diags);

    let mut files = vec![];
    let mut tests = vec![];
    let mut reals = false;
    for (dir, ext) in [(&src_dir, SPEC), (&impl_dir, CODE), (&tests_dir, TESTS)] {
        let mut paths = vec![];
        walk(&root.join(dir), ext, &mut paths);
        for p in paths {
            let r = rel(root, &p);
            let module = without_ext(&rel(&root.join(dir), &p)).to_string();
            match fs::read_to_string(&p) {
                Ok(src) => {
                    reals |= has_real(&src);
                    let parsed = if dir == &tests_dir { parse_tests(&src, &r, &module) } else { parse_file(&src, &r, &module, dir == &impl_dir) };
                    match parsed {
                        Ok(f) if dir == &tests_dir => tests.push(SourceFile { text: src, ..f }),
                        Ok(f) => files.push(SourceFile { text: src, ..f }),
                        Err(d) => diags.push(d),
                    }
                }
                Err(e) => diags.push(Diag::new(&r, 0, e.to_string())),
            }
        }
    }

    let helpers: Vec<SourceFile> = tests.iter_mut().filter_map(|f| helpers(f, &files)).collect();
    files.extend(helpers);
    diags.extend(crate::ask::attach(root, &mut files, &mut tests));

    let mut docs = vec![];
    let mut mds = vec![];
    let docs_root = root.join(&docs_dir);
    walk(&docs_root, DOCS, &mut mds);
    for p in mds {
        let src = fs::read_to_string(&p).unwrap_or_default();
        let mut md = read_md(&rel(&docs_root, &p), &src);
        let path = format!("{}/{}", docs_dir, md.rel);
        md.stmts = md.blocks.iter().map(|(line, code)| parse_block_src(code, &path, *line)).collect();
        reals |= md.blocks.iter().any(|(_, code)| has_real(code));
        docs.push(md);
    }

    let codeowners = codeowners(|f| fs::read_to_string(root.join(f)).ok());

    if !diags.is_empty() {
        return Err(diags);
    }
    let mut p = Project {
        root: root.to_path_buf(),
        name,
        toml: doc,
        src_dir,
        impl_dir,
        docs_dir,
        tests_dir,
        files,
        tests,
        docs,
        codeowners,
        libs: vec![],
        lib_files: vec![],
        rust: false,
        dirs: vec![],
        public: BTreeMap::new(),
        cases,
    };
    let diags = crate::dirs::attach(&mut p);
    if !diags.is_empty() {
        return Err(diags);
    }
    implied_resources(&mut p);
    p.rust = library::is_library(&p) && root.join(rustlib::MANIFEST).is_file();
    Ok((p, reals))
}

// Zasób bez ustawień nie potrzebuje wpisu w sowa.toml: wystarcza parametr main w src/. Dopisany tu
// wpis ma linię 0. Main tylko z impl/ się nie liczy, bo jego uprawnień nikt nie zatwierdza.
fn implied_resources(p: &mut Project) {
    let main = p.files.iter().filter(|f| !f.is_impl).flat_map(|f| &f.items).find_map(|it| match it {
        Item::Fn(d) if d.name == "main" => Some(d),
        _ => None,
    });
    let Some(main) = main else { return };
    for (i, param) in main.params.iter().enumerate() {
        let ty = param.ty.to_string();
        // W testach zegar i losowanie potrzebują ustawień (now, seed), żeby wynik był zawsze ten sam.
        let sections: &[&str] = match ty.as_str() {
            "Terminal" | "Window" | "Speaker" | "Threads" => &["resources", "resources.test"],
            "Clock" | "Random" => &["resources"],
            _ => continue,
        };
        for s in sections {
            let es = p.toml.entry(s.to_string()).or_default();
            if !es.iter().any(|e| e.key == param.name) {
                let value = toml::Value::Table(vec![("type".into(), toml::Value::Str(ty.clone()))]);
                es.insert(i.min(es.len()), toml::Entry { key: param.name.clone(), value, line: 0 });
            }
        }
    }
}

fn each_expr_all(p: &mut Project, g: &mut dyn FnMut(&mut Expr)) {
    p.files.iter_mut().chain(&mut p.tests).for_each(|f| each_expr_file(f, g));
    p.docs.iter_mut().flat_map(|m| m.stmts.iter_mut().flatten()).for_each(|b| each_expr(b, g));
}

// Float i Money poza literałem z kropką biorą się z typu albo z funkcji.
fn has_real(src: &str) -> bool {
    ["Float", "to_float", "parse_float", "sqrt", "Money", "to_money", "parse_money"].iter().any(|w| src.contains(w))
}

// `0.5` to Float, chyba że typ obok wymaga Money (check::money_literals). `1` w miejscu na Float to Float,
// a w miejscu na Money kwota.
fn literals(p: &mut Project, reals: bool) {
    let mut any = reals;
    each_expr_all(p, &mut |e| any |= matches!(e.kind, ExprKind::Dec(_)));
    if !any {
        return;
    }
    let found = crate::check::money_literals(p);
    each_expr_all(p, &mut |e| {
        let at = &raw const *e as usize;
        match &mut e.kind {
            ExprKind::Dec(s) if !found.money.contains(&at) => e.kind = ExprKind::Float(std::mem::take(s)),
            ExprKind::Int(n) if found.int_float.contains(&at) => e.kind = ExprKind::Float(n.to_string()),
            ExprKind::Int(n) if found.int_money.contains(&at) => e.kind = ExprKind::Dec(n.to_string()),
            _ => {}
        }
    });
    // `[3, 0.5]` to lista Float: bez tego `at(xs, 0) / n` dzieliłoby całkowicie. W List<Int | Float> 3 zostaje.
    fn number(e: &mut Expr) -> &mut Expr {
        match e.kind {
            ExprKind::Neg(ref mut x) => number(x),
            _ => e,
        }
    }
    each_expr_all(p, &mut |e| {
        let ExprKind::List(xs) = &mut e.kind else { return };
        if xs.iter_mut().any(|x| matches!(number(x).kind, ExprKind::Float(_))) {
            for x in xs.iter_mut().map(number) {
                match x.kind {
                    ExprKind::Int(n) if !found.kept.contains(&(&raw const *x as usize)) => x.kind = ExprKind::Float(n.to_string()),
                    _ => {}
                }
            }
        }
    });
}

// Kotwica jak na GitHubie: małe litery, bez interpunkcji, spacje na `-`. Polskie litery zostają.
pub fn slug(title: &str) -> String {
    let mut s = String::new();
    for c in title.trim().chars() {
        if c.is_alphanumeric() || c == '_' || c == '-' {
            s.extend(c.to_lowercase());
        } else if c == ' ' {
            s.push('-');
        }
    }
    s
}

fn read_md(rel: &str, src: &str) -> MdFile {
    let mut md = MdFile {
        rel: rel.to_string(),
        anchors: vec![],
        headings: vec![],
        refs: vec![],
        blocks: vec![],
        stmts: vec![],
    };
    let mut in_code: Option<(bool, usize, String)> = None;
    for (i, line) in src.lines().enumerate() {
        let n = i + 1;
        let t = line.trim_start();
        if t.starts_with("```") {
            match in_code.take() {
                Some((is_sowa, start, code)) => {
                    if is_sowa {
                        md.blocks.push((start, code));
                    }
                }
                None => in_code = Some((t[3..].trim() == "sowa", n + 1, String::new())),
            }
            continue;
        }
        if let Some((_, _, code)) = in_code.as_mut() {
            code.push_str(line);
            code.push('\n');
            continue;
        }
        if t.starts_with('#') {
            let title = t.trim_start_matches('#');
            md.anchors.push(slug(title));
            md.headings.push((slug(title), n));
        }
        // Odnośniki {Symbol} poza `kodem`.
        let mut in_tick = false;
        let cs: Vec<char> = line.chars().collect();
        let mut j = 0;
        while j < cs.len() {
            if cs[j] == '`' {
                in_tick = !in_tick;
            } else if cs[j] == '{' && !in_tick {
                let mut k = j + 1;
                let mut name = String::new();
                while k < cs.len() && (cs[k].is_alphanumeric() || matches!(cs[k], '_' | '.')) {
                    name.push(cs[k]);
                    k += 1;
                }
                if k < cs.len() && cs[k] == '}' && !name.is_empty() {
                    md.refs.push((name, n));
                }
            }
            j += 1;
        }
    }
    md
}
