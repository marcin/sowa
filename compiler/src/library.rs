// Biblioteki: projekty Sowy, które aplikacja wymienia w [libraries] w sowa.toml.
//
// Biblioteka to projekt bez main i bez zasobów (może mieć tylko [resources.test] dla swoich testów), a jej publiczne funkcje i typy stoją w src/<nazwa>.sowa.
// Aplikacja pisze je zawsze z nazwą biblioteki: slownie.amount(x), slownie.Currency. Wywołanie parser czyta
// jako metodę, a tutaj, zaraz po wczytaniu, zamienia się to na zwykłe wywołanie funkcji o nazwie
// "slownie.amount". Kopie funkcji i typów biblioteki dostają takie same nazwy i trafiają do Env aplikacji,
// więc check i generatory kodu nie wiedzą, że to biblioteka. Kropka nie może stać w nazwie z programu,
// więc te nazwy nie kolidują. Do tekstu i JSON-a idzie nazwa bez biblioteki (own_name w runtime).

use crate::runtime::{pl, tr};
use crate::ast::*;
use crate::codegen::{is_cap, Gen};
use crate::env::Env;
use crate::gitlib;
use crate::parser::KEYWORDS;
use crate::project::{self, Project};
use crate::rustlib;
use crate::toml::{Entry, Value};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

pub const SECTION: &str = "libraries";

// Stoi w kodzie przed biblioteką w Ruście: `rust.gzip.pack(data)`. Czytający widzi przy każdym użyciu, że
// tego kodu Sowa nie sprawdza.
pub const RUST: &str = "rust";

pub struct Library {
    // Klucz z [libraries]; proj.name to własna nazwa biblioteki.
    pub name: String,
    // Ścieżka z sowa.toml aplikacji: stoi przed ścieżkami plików w komunikatach.
    pub path: String,
    // Projekt biblioteki tak, jak sprawdza go sowa check w jej katalogu.
    pub proj: Project,
}

// Co stoi w kodzie przed nazwą z biblioteki: `slownie` albo `rust.gzip`.
fn place(key: &str, rust: bool) -> String {
    if rust { format!("{}.{}", RUST, key) } else { key.to_string() }
}

// Dzieli `slownie.amount` na `slownie` i `amount`, a `rust.gzip.pack` na `rust.gzip` i `pack`.
pub fn split(name: &str) -> Option<(&str, &str)> {
    let skip = name.strip_prefix("rust.").filter(|rest| rest.contains('.')).map_or(0, |_| RUST.len() + 1);
    let dot = skip + name[skip..].find('.')?;
    Some((&name[..dot], &name[dot + 1..]))
}

// Czy wpis jest dla biblioteki w Ruście. Ona stoi w kodzie za `rust.`, więc nie zajmuje swojej nazwy.
pub fn is_rust(e: &Entry) -> bool {
    dir(e).is_some_and(|(rust, _)| rust)
}

// Czy program używa biblioteki w Ruście: wtedy `rust` jest zajęte.
pub fn any_rust(p: &Project) -> bool {
    p.toml.get(SECTION).into_iter().flatten().any(is_rust)
}

// Czy kod biblioteki ma być w Ruście i jej katalog: `path = "…"`, `rust = "…"`, a przy `git = "…"` miejsce w libs/.
pub fn dir(e: &Entry) -> Option<(bool, String)> {
    if gitlib::is_git(e) {
        return Some((false, format!("{}/{}", gitlib::DIR, e.key)));
    }
    let path = |k: &str| e.value.str(k).map(str::to_string);
    path("path").map(|p| (false, p)).or_else(|| Some((true, path("rust")?)))
}

// Ścieżki z [libraries]; złe wpisy zgłasza attach.
pub fn paths(toml: &crate::toml::Doc) -> Vec<String> {
    toml.get(SECTION).into_iter().flatten().filter_map(|e| Some(dir(e)?.1)).collect()
}

fn fns(p: &Project) -> impl Iterator<Item = (&SourceFile, &FnDecl)> {
    p.files.iter().flat_map(|f| {
        f.items.iter().filter_map(move |it| match it {
            Item::Fn(d) => Some((f, d)),
            _ => None,
        })
    })
}

// Co definiuje biblioteka, a pod kluczem: czy to publiczne, czyli stoi w src/<nazwa>.sowa.
#[derive(Default)]
pub struct Names {
    fns: BTreeMap<String, bool>,
    types: BTreeMap<String, bool>,
    // Nazwa biblioteki z jej sowa.toml: w aplikacji może mieć inną, a plik nazywa się po staremu.
    own: String,
    // Katalog projektu, np. src/orders (dirs.rs); None, gdy to biblioteka.
    pub dir: Option<String>,
    // Wariant → także typ, w którym go zapisano.
    pub variants: BTreeMap<String, (bool, String)>,
}

impl Names {
    fn of(p: &Project) -> Names {
        Names { own: p.name.clone(), ..Names::of_files(&p.files, &|f| !f.is_impl && f.module == p.name) }
    }

    pub fn of_files<'a>(files: impl IntoIterator<Item = &'a SourceFile>, public: &dyn Fn(&SourceFile) -> bool) -> Names {
        let env = Env::build(files);
        let mut out = Names::default();
        for (n, info) in &env.fns {
            out.fns.insert(n.clone(), [info.spec, info.imp].into_iter().flatten().any(|(_, f)| public(f)));
        }
        for (n, (t, f)) in &env.types {
            out.types.insert(n.clone(), public(f));
            let TypeBody::Rhs(terms) = &t.body else { continue };
            for x in terms {
                let TypeExpr::Name { name, .. } = x else { continue };
                // Linia 0 to wariant wbudowany: w unii biblioteki zostaje sobą.
                if env.variants.get(name).is_some_and(|v| v.line != 0) {
                    out.variants.insert(name.clone(), (public(f), n.clone()));
                }
            }
        }
        out
    }

    // Zostawia to, co jest w `own`, bez typów z `root`, które stoją tam w uniach.
    pub fn keep(&mut self, own: &Names, root: &Names) {
        self.fns.retain(|n, _| own.fns.contains_key(n));
        self.types.retain(|n, _| own.types.contains_key(n));
        // Nazwa z kropką w unii to typ z innego katalogu albo biblioteki.
        self.variants.retain(|n, _| own.variants.contains_key(n) && !root.types.contains_key(n) && !n.contains('.'));
    }

    pub fn is_public(&self, n: &str) -> bool {
        self.fns.get(n) == Some(&true) || self.ty(n) == Some(true)
    }

    // Typ albo wariant: czy publiczny; None, gdy biblioteka go nie definiuje.
    fn ty(&self, n: &str) -> Option<bool> {
        self.types.get(n).copied().or_else(|| self.variants.get(n).map(|(p, _)| *p))
    }

    // Błąd, gdy aplikacja nie może użyć nazwy `n` z biblioteki `lib`.
    fn denied(&self, lib: &str, n: &str) -> Option<String> {
        let is_type = self.ty(n).is_some() || (!self.fns.contains_key(n) && n.starts_with(char::is_uppercase));
        let found = if is_type { self.ty(n) } else { self.fns.get(n).copied() };
        let (what, internal, only) = if is_type { (tr("type", "typu"), tr("internal", "wewnętrzny"), tr("types", "typy")) } else { (tr("function", "funkcji"), tr("internal", "wewnętrzna"), tr("functions", "funkcje")) };
        match found {
            Some(true) => None,
            Some(false) => Some(t!("{} is {} in library {}; only {} from its src/{}.sowa are public", "{} jest {} w bibliotece {}; publiczne są tylko {} z jej src/{}.sowa", n, internal, lib, only, self.own)),
            None => {
                let of = if is_type { &self.types } else { &self.fns };
                let has: Vec<&str> = of.iter().filter(|(_, p)| **p).map(|(n, _)| n.as_str()).collect();
                if let Some(dir) = &self.dir {
                    let has = if has.is_empty() { tr("it has none", "nie ma tam żadnych").to_string() } else { t!("it has: {}", "są: {}", has.join(", ")) };
                    return Some(t!("{} has no {} {} ({}); a variable cannot have the same name as a directory", "w {} nie ma {} {} ({}); zmienna nie może nazywać się jak katalog", dir, what, n, has));
                }
                let has = if has.is_empty() { tr("it has no public ones", "nie ma żadnych publicznych").to_string() } else { t!("it has: {}", "ma: {}", has.join(", ")) };
                Some(t!("library {} has no {} {} ({})", "biblioteka {} nie ma {} {} ({})", lib, what, n, has))
            }
        }
    }
}

// Dlaczego projekt nie jest biblioteką; None, gdy jest.
pub fn why_not(p: &Project) -> Option<String> {
    if fns(p).any(|(_, d)| d.name == "main") {
        return Some(tr("it has a main function, so it is a program", "ma funkcję main, więc to program").into());
    }
    if p.toml.contains_key("resources") {
        return Some(tr("it has [resources], and a library has no resources", "ma [resources], a biblioteka nie ma zasobów").into());
    }
    let main_file = p.files.iter().any(|f| !f.is_impl && f.module == p.name);
    (!main_file).then(|| t!("there is no {}/{}.sowa with what the library provides", "nie ma {}/{}.sowa z tym, co biblioteka udostępnia", p.src_dir, p.name))
}

pub fn is_library(p: &Project) -> bool {
    why_not(p).is_none()
}

// Nazwa stoi w kodzie przed kropką, więc musi dać się tam zapisać.
pub fn good_name(n: &str) -> bool {
    n.starts_with(|c: char| c.is_ascii_lowercase())
        && n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !KEYWORDS.contains(&n)
}

// Uprawnienia, które biblioteka może brać w parametrach. Każde prowadzi pod jeden adres z sowa.toml aplikacji albo
// tylko czyta zegar. Db dawałoby bibliotece wszystkie tabele naraz.
const LIBRARY_CAPS: [&str; 3] = ["Http", "Tcp", "Clock"];

// Czego biblioteka jeszcze nie może mieć. Zgłasza to sowa check w bibliotece i w aplikacji.
pub fn rules(p: &Project) -> Vec<Diag> {
    let mut out = vec![];
    if !good_name(&p.name) {
        let m = t!("library name {} must use only lowercase letters a-z, digits and _, because it stands before a dot in the code",
            "nazwa biblioteki {} musi składać się z małych liter a-z, cyfr i _, bo stoi w kodzie przed kropką", quote(&p.name));
        out.push(Diag::new("sowa.toml", 0, m));
    }
    if let Some(e) = p.toml.get(SECTION).and_then(|es| es.first()) {
        out.push(Diag::new("sowa.toml", e.line, tr("a library cannot use other libraries yet", "biblioteka nie może jeszcze używać innych bibliotek")));
    }
    for (f, d) in fns(p) {
        // Kodu w Ruście Sowa nie sprawdza, więc nie dostaje on żadnych uprawnień.
        for x in d.params.iter().filter(|x| is_cap(&x.ty) && (p.rust || !LIBRARY_CAPS.contains(&x.ty.to_string().as_str()))) {
            let m = if p.rust {
                t!("a Rust library cannot take permissions, and {} has type {}", "biblioteka w Ruście nie może brać uprawnień, a {} ma typ {}", x.name, x.ty)
            } else {
                t!("a library can take only {}, and {} has type {}", "biblioteka może brać tylko {}, a {} ma typ {}", LIBRARY_CAPS.join(", "), x.name, x.ty)
            };
            out.push(Diag::new(&f.path, x.line, m));
        }
    }
    if p.rust {
        out.append(&mut rustlib::rules(p));
    }
    // Aplikacja nie zapisze typu, którego nie widzi, więc nie może go dostać z publicznej funkcji.
    let names = Names::of(p);
    for f in p.files.iter().filter(|f| !f.is_impl && f.module == p.name) {
        let mut f = f.clone();
        untested(&mut f);
        let path = f.path.clone();
        each_node_file(&mut f, &mut |n| {
            let Node::Type(TypeExpr::Name { name, line, .. }) = n else { return };
            if names.ty(name) == Some(false) {
                let m = t!("{} is internal, but the public spec of the library uses it; move it to {}",
                    "{} jest wewnętrzny, a używa go publiczna specyfikacja biblioteki; przenieś go do {}", name, path);
                out.push(Diag::new(&path, *line, m));
            }
        });
    }
    out
}

// Bez przykładów i property.
fn untested(f: &mut SourceFile) {
    for it in &mut f.items {
        if let Item::Fn(d) = it {
            d.examples.clear();
            d.properties.clear();
            d.order.clear();
        }
    }
}

// Pełne sprawdzenie biblioteki, ze ścieżkami widzianymi z aplikacji.
pub fn errors(l: &Library) -> Vec<Diag> {
    let env = Env::of(&l.proj);
    let mut out: Vec<Diag> = env.diags.iter().map(|d| Diag::new(&d.file, d.line, d.msg.clone())).collect();
    let mut g = Gen::new(&env);
    g.program();
    g.tests(&l.proj, &crate::check::resource_names(&l.proj, "resources.test"));
    out.append(&mut g.diags);
    out.append(&mut crate::check::check(&l.proj, &env, false).0);
    // Biblioteka w Ruście ma deklaracje dwa razy: ze specyfikacji i z dopisanym ciałem.
    let mut seen = HashSet::new();
    out.retain(|d| seen.insert(d.to_string()));
    out.into_iter().map(|d| prefixed(&l.path, d)).collect()
}

fn prefixed(path: &str, d: Diag) -> Diag {
    // sowa add sprawdza bibliotekę, której nie ma jeszcze w projekcie.
    if path.is_empty() {
        return d;
    }
    Diag::new(&format!("{}/{}", path, d.file), d.line, d.msg)
}

// Jak biblioteka nazywa się u siebie: `name`, a bez niego klucz.
fn own(e: &Entry) -> &str {
    e.value.str("name").unwrap_or(&e.key)
}

// Czy nazwę `name` ma w aplikacji coś poza wpisem `e`: katalog w src/, inna biblioteka albo `rust.`.
fn taken(p: &Project, e: &Entry, name: &str) -> bool {
    let others = p.toml.get(SECTION).into_iter().flatten().filter(|x| x.line != e.line);
    let in_code = !is_rust(e) && (p.dirs.iter().any(|d| d == name) || name == RUST && any_rust(p));
    in_code || others.into_iter().any(|x| x.key == name || own(x) == name)
}

// Wpis bez nazw: skąd jest biblioteka.
fn origin(e: &Entry, rust: bool, path: &str) -> String {
    match gitlib::pin(e) {
        Ok(p) if gitlib::is_git(e) => gitlib::fields(&p),
        _ => format!("{} = {}", if rust { "rust" } else { "path" }, quote(path)),
    }
}

// Pierwsza wolna nazwa dla biblioteki `name`: sales_lib, sales_lib2 i tak dalej.
fn other_key(name: &str, used: &dyn Fn(&str) -> bool) -> String {
    std::iter::once(format!("{}_lib", name)).chain((2..).map(|i| format!("{}_lib{}", name, i))).find(|k| !used(k)).unwrap()
}

// Klucz dla nowej biblioteki: jej nazwa, a gdy jest zajęta, inna.
pub fn free_key(name: &str, used: &dyn Fn(&str) -> bool) -> String {
    if used(name) { other_key(name, used) } else { name.to_string() }
}

// Wpis z inną nazwą dla biblioteki, której nazwa jest zajęta: `sales_lib = { path = "../sales", name = "sales" }`.
pub fn renamed(p: &Project, e: &Entry) -> String {
    let used = |k: &str| p.toml.get(SECTION).into_iter().flatten().any(|x| x.key == k);
    let name = own(e);
    let (rust, path) = dir(e).unwrap_or((false, "...".into()));
    format!("{} = {{ {}, name = {} }}", other_key(name, &used), origin(e, rust, &path), quote(name))
}

fn load(p: &Project, e: &Entry, at: &dyn Fn(&str) -> PathBuf) -> Result<Library, Vec<Diag>> {
    let err = |m: String| vec![Diag::new("sowa.toml", e.line, format!("[{}] {}: {}", SECTION, e.key, m))];
    let pin = gitlib::is_git(e).then(|| gitlib::pin(e).map_err(err)).transpose()?;
    let path = match &e.value {
        Value::Table(kv) if pin.is_some() || kv.len() == 1 + e.value.str("name").is_some() as usize => dir(e),
        _ => None,
    };
    let Some((rust, path)) = path.map(|(r, p)| (r, p.trim_end_matches('/').to_string())).filter(|(_, p)| !p.is_empty()) else {
        return Err(err(t!("give the library directory: {} = {{ path = \"../{}\" }}", "podaj katalog biblioteki: {} = {{ path = \"../{}\" }}", e.key, e.key)));
    };
    let path = &path[..];
    let root = at(path);
    if !root.join("sowa.toml").is_file() {
        let fix = pin.as_ref().map_or(String::new(), |p| t!("; sowa add {} {} will fetch it", "; pobierze go sowa add {} {}", p.url, p.version));
        return Err(err(t!("there is no {}/sowa.toml{}", "nie ma {}/sowa.toml{}", path, fix)));
    }
    let hashed = pin.as_ref().map(|p| gitlib::verified(&root, path, p).map_err(err)).transpose()?;
    let proj = project::load_library(&root).map_err(|ds| ds.into_iter().map(|d| prefixed(path, d)).collect::<Vec<_>>())?;
    if let Some(why) = why_not(&proj) {
        return Err(err(t!("{} is not a library: {}", "{} nie jest biblioteką: {}", path, why)));
    }
    let entry = |name: &str| format!("{} = {{ {}{} }}", e.key, origin(e, proj.rust, path), name);
    if proj.rust && pin.is_some() {
        return Err(err(gitlib::rust_code(&proj.name)));
    } else if proj.rust && !rust {
        let name = e.value.str("name").map_or(String::new(), |n| format!(", name = {}", quote(n)));
        return Err(err(t!("the code of this library is in Rust, and that has to be written out: {}", "kod tej biblioteki jest w Ruście, a to trzeba napisać: {}", entry(&name))));
    } else if rust && !proj.rust {
        let name = e.value.str("name").map_or(String::new(), |n| format!(", name = {}", quote(n)));
        return Err(err(t!("the library in {} has no {}, so it is in Sowa; write {}", "biblioteka w {} nie ma {}, więc jest w Sowie; napisz {}", path, rustlib::MANIFEST, entry(&name))));
    }
    let plain = format!("{} = {{ {} }}", proj.name, origin(e, rust, path));
    if e.value.str("name").is_none() {
        if proj.name != e.key {
            let fix = if taken(p, e, &proj.name) {
                t!("; {} is already taken, so write {} = {{ {}, name = {} }}", "; {} jest już zajęte, więc napisz {} = {{ {}, name = {} }}", proj.name, e.key, origin(e, rust, path), quote(&proj.name))
            } else {
                String::new()
            };
            return Err(err(t!("the library in {} is named {}, and in [{}] it must have the same name{}", "biblioteka w {} nazywa się {}, a w [{}] musi mieć tę samą nazwę{}", path, proj.name, SECTION, fix)));
        }
    } else if proj.name != own(e) {
        return Err(err(t!("the library in {} is named {}, not {}", "biblioteka w {} nazywa się {}, a nie {}", path, proj.name, own(e))));
    } else if proj.name == e.key {
        return Err(err(t!("name is not needed here; write {}", "name jest tu zbędne; napisz {}", plain)));
    } else if !taken(p, e, &proj.name) {
        // Bez tego ta sama biblioteka nazywałaby się w każdej aplikacji inaczej.
        return Err(err(t!("another name is only for conflicts, and {} is free; write {}", "inną nazwę daje się tylko przy konflikcie, a {} jest wolne; napisz {}", proj.name, plain)));
    } else if !good_name(&e.key) {
        return Err(err(t!("library name {} must use only lowercase letters a-z, digits and _, because it stands before a dot in the code",
            "nazwa biblioteki {} musi składać się z małych liter a-z, cyfr i _, bo stoi w kodzie przed kropką", quote(&e.key))));
    }
    if let Some(f) = hashed.and_then(|names| gitlib::outside(&proj, &names)) {
        return Err(err(t!("the library reads a file that the hash does not cover: {}/{}", "biblioteka czyta plik, którego nie obejmuje hash: {}/{}", path, f)));
    }
    Ok(Library { name: e.key.clone(), path: path.to_string(), proj })
}

// Wczytuje biblioteki z sowa.toml i zamienia w aplikacji `slownie.amount(x)` na wywołanie ich funkcji.
// `at` mówi, gdzie na dysku leży ścieżka z sowa.toml.
pub fn attach(p: &mut Project, at: &dyn Fn(&str) -> PathBuf) -> Vec<Diag> {
    let mut diags = vec![];
    let mut libs: BTreeMap<String, Names> = BTreeMap::new();
    let mut keys: HashSet<String> = HashSet::new();
    let mut builtin: BTreeMap<String, String> = BTreeMap::new();
    let mut roots: BTreeMap<PathBuf, String> = BTreeMap::new();
    for e in p.toml.get(SECTION).cloned().unwrap_or_default() {
        if !keys.insert(e.key.clone()) {
            let m = t!("[{}] {} repeats; if it is another library, write {}", "[{}] {} powtarza się; jeśli to inna biblioteka, napisz {}", SECTION, e.key, renamed(p, &e));
            diags.push(Diag::new("sowa.toml", e.line, m));
            continue;
        }
        if e.key == RUST && !is_rust(&e) && any_rust(p) {
            let m = t!("[{}] {}: {}. in the code stands before Rust libraries; give this library another name: {}",
                "[{}] {}: w kodzie {}. stoi przed bibliotekami w Ruście; nazwij tę bibliotekę inaczej: {}", SECTION, e.key, RUST, renamed(p, &e));
            diags.push(Diag::new("sowa.toml", e.line, m));
            continue;
        }
        let lib = match load(p, &e, at) {
            Ok(l) => l,
            Err(mut ds) => {
                diags.append(&mut ds);
                continue;
            }
        };
        // Dwie nazwy jednej biblioteki to dwa różne typy tam, gdzie czytający widzi jeden.
        if let Some(first) = std::fs::canonicalize(at(&lib.path)).ok().and_then(|r| roots.insert(r, e.key.clone())) {
            let m = t!("[{}] {}: this is the same library as {}; keep one entry", "[{}] {}: to ta sama biblioteka co {}; zostaw jeden wpis", SECTION, e.key, first);
            diags.push(Diag::new("sowa.toml", e.line, m));
        }
        let names = Names::of(&lib.proj);
        let place = place(&e.key, lib.proj.rust);
        for f in lib.proj.files.iter().chain(&lib.proj.lib_files).filter(|f| !f.is_test) {
            let mut f = f.clone();
            f.path = format!("{}/{}", lib.path, f.path);
            f.is_lib = true;
            f.module = format!("{}.{}", place, f.module);
            // Testy biblioteki uruchamia sowa test w jej katalogu.
            untested(&mut f);
            rename_all(&mut f, &place, &names, &mut builtin);
            p.lib_files.push(f);
        }
        libs.insert(place, names);
        p.libs.push(lib);
    }
    if !diags.is_empty() || libs.is_empty() {
        return diags;
    }
    // Funkcja aplikacji o nazwie wbudowanej zasłania wbudowaną w całym programie, także w bibliotece.
    for (f, d) in fns(p) {
        if let Some(l) = builtin.get(&d.name) {
            let m = t!("{} hides a built-in function that library {} uses; change the name", "{} zasłania funkcję wbudowaną, której używa biblioteka {}; zmień nazwę", d.name, l);
            diags.push(Diag::new(&f.path, d.line, m));
        }
    }
    for f in p.files.iter_mut().chain(&mut p.tests) {
        foreign_variants(f, &libs, &mut diags);
        let path = f.path.clone();
        each_node_file(f, &mut |n| resolve(n, &path, &libs, &mut diags));
    }
    for md in &mut p.docs {
        let path = format!("{}/{}", p.docs_dir, md.rel);
        for b in md.stmts.iter_mut().flatten() {
            each_node(b, &mut |n| resolve(n, &path, &libs, &mut diags));
        }
    }
    diags.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    diags
}

// Dopisuje nazwę biblioteki albo katalogu do wszystkiego, co tam zdefiniowano, i zbiera funkcje wbudowane, które woła.
pub fn rename_all(f: &mut SourceFile, lib: &str, names: &Names, builtin: &mut BTreeMap<String, String>) {
    let full = |n: &mut String| *n = format!("{}.{}", lib, n);
    for it in &mut f.items {
        match it {
            Item::Type(t) => full(&mut t.name),
            Item::Fn(d) => full(&mut d.name),
        }
    }
    each_node_file(f, &mut |n| match n {
        Node::Type(TypeExpr::Name { name, .. }) | Node::Pat(Pat::Name { name, .. }, _) if names.ty(name).is_some() => full(name),
        Node::Expr(Expr { kind: ExprKind::Ident(name), .. }) if names.variants.contains_key(name) => full(name),
        Node::Expr(Expr { kind: ExprKind::Call { name, .. }, .. }) => {
            if let Some(f) = name.strip_prefix(rustlib::CALL) {
                *name = format!("{}{}.{}", rustlib::CALL, lib, f);
            } else if names.fns.contains_key(name) || names.ty(name).is_some() {
                full(name);
            } else {
                builtin.entry(name.clone()).or_insert_with(|| lib.to_string());
            }
        }
        _ => {}
    });
}

// Człon unii, który nie jest typem, definiuje nowy wariant, więc wariant biblioteki nie może nim być.
pub fn foreign_variants(f: &SourceFile, libs: &BTreeMap<String, Names>, diags: &mut Vec<Diag>) {
    for it in &f.items {
        let Item::Type(TypeDecl { body: TypeBody::Rhs(terms), .. }) = it else { continue };
        for t in terms {
            let TypeExpr::Name { name, line, .. } = t else { continue };
            let Some((lib, n)) = split(name) else { continue };
            if let Some((true, ty)) = libs.get(lib).and_then(|l| l.variants.get(n)) {
                let m = t!("{} is a variant from elsewhere; for your own type write the whole type {}.{}", "{} to wariant z innego miejsca; do własnego typu wpisz cały typ {}.{}", name, lib, ty);
                diags.push(Diag::new(&f.path, *line, m));
            }
        }
    }
}

// Nazwa z biblioteki w kodzie aplikacji: zamienia `lib.nazwa` w wyrażeniu na jedną nazwę i sprawdza, czy
// biblioteka ją udostępnia.
pub fn resolve(n: Node, file: &str, libs: &BTreeMap<String, Names>, diags: &mut Vec<Diag>) {
    let (name, line) = match &n {
        Node::Type(TypeExpr::Name { name, line, .. }) => (name.clone(), *line),
        Node::Pat(Pat::Name { name, .. }, line) => (name.clone(), *line),
        Node::Expr(x) => match &x.kind {
            ExprKind::Method { obj, name, .. } | ExprKind::Field { obj, name } => match &obj.kind {
                ExprKind::Ident(lib) => (format!("{}.{}", lib, name), x.line),
                ExprKind::Field { obj, name: lib } if matches!(&obj.kind, ExprKind::Ident(r) if r == RUST) => (format!("{}.{}.{}", RUST, lib, name), x.line),
                _ => return,
            },
            _ => return,
        },
        _ => return,
    };
    let Some((lib, own)) = split(&name) else { return };
    let Some(names) = libs.get(lib) else { return };
    let is_fn = names.ty(own).is_none();
    let msg = names.denied(lib, own).or_else(|| match &n {
        Node::Expr(x) => match &x.kind {
            ExprKind::Method { targs, .. } => (!targs.is_empty()).then(|| t!("{} does not take a type in < >", "{} nie bierze typu w < >", name)),
            _ => is_fn.then(|| t!("{} is a function{}: call it with arguments in parentheses", "{} to funkcja{}: wywołaj ją z argumentami w nawiasach", name, if names.dir.is_none() { tr(" from the library", " z biblioteki") } else { "" })),
        },
        _ => is_fn.then(|| t!("{} is a function, not a type", "{} to funkcja, a nie typ", name)),
    });
    if let Some(m) = msg {
        diags.push(Diag::new(file, line, m));
    } else if let Node::Expr(x) = n {
        x.kind = match &mut x.kind {
            ExprKind::Method { args, .. } => ExprKind::Call { name, args: std::mem::take(args) },
            _ => ExprKind::Ident(name),
        };
    }
}

// Ścieżka z sowa.toml liczona od katalogu projektu `prefix` w repozytorium, bez `..`; None, gdy wychodzi
// poza repozytorium.
pub fn in_repo(prefix: &str, path: &str) -> Option<String> {
    if Path::new(path).is_absolute() {
        return None;
    }
    let mut out: Vec<&str> = vec![];
    for s in prefix.split('/').chain(path.split('/')) {
        match s {
            "" | "." => {}
            ".." => {
                out.pop()?;
            }
            s => out.push(s),
        }
    }
    Some(out.join("/"))
}
