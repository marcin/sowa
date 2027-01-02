// Biblioteki: projekty Sowy, które aplikacja wymienia w [libraries] w sowa.toml.
//
// Biblioteka to projekt bez main i bez zasobów (może mieć tylko [resources.test] dla swoich testów), a jej publiczne funkcje i typy stoją w src/<nazwa>.sowa.
// Aplikacja pisze je zawsze z nazwą biblioteki: slownie.amount(x), slownie.Currency. Wywołanie parser czyta
// jako metodę, a tutaj, zaraz po wczytaniu, zamienia się to na zwykłe wywołanie funkcji o nazwie
// "slownie.amount". Kopie funkcji i typów biblioteki dostają takie same nazwy i trafiają do Env aplikacji,
// więc check i generatory kodu nie wiedzą, że to biblioteka. Kropka nie może stać w nazwie z programu,
// więc te nazwy nie kolidują. Do tekstu i JSON-a idzie nazwa bez biblioteki (own_name w runtime).
//
// Biblioteka może używać innych bibliotek i też wymienia je w [libraries]. Bierze je jednak z wpisów aplikacji,
// a nie z własnych: aplikacja ma w sowa.toml wszystkie, każdą w jednej wersji (uses). Dlatego typ z postgres
// jest ten sam w aplikacji i w bibliotece, która go oddaje, a nową bibliotekę zawsze widać w PR.

use crate::runtime::{pl, tr};
use crate::ast::*;
use crate::dirs;
use crate::env::{Env, is_cap};
use crate::gitlib;
use crate::names;
use crate::parser::KEYWORDS;
use crate::project::{self, Project};
use crate::rustlib;
use crate::toml::{Entry, Value};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const SECTION: &str = "libraries";

// Stoi w kodzie przed biblioteką w Ruście: `rust.gzip.pack(data)`. Czytający widzi przy każdym użyciu, że
// tego kodu Sowa nie sprawdza.
pub const RUST: &str = "rust";

#[derive(Clone)]
pub struct Library {
    // Klucz z [libraries]; proj.name to własna nazwa biblioteki.
    pub name: String,
    // Ścieżka z sowa.toml aplikacji: stoi przed ścieżkami plików w komunikatach.
    pub path: String,
    // Projekt biblioteki tak, jak sprawdza go sowa check w jej katalogu. Wspólny, bo używają go też inne biblioteki.
    pub proj: Arc<Project>,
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

// Czy kod biblioteki ma być w Ruście i jej katalog: `path = "…"`, `rust = "…"`, a przy `git = "…"` miejsce w .sowa/libs/.
pub fn dir(e: &Entry) -> Option<(bool, String)> {
    if gitlib::is_git(e) {
        return Some((false, gitlib::place(e)));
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
#[derive(Clone, Default)]
pub struct Names {
    fns: BTreeMap<String, bool>,
    types: BTreeMap<String, bool>,
    // Nazwa biblioteki z jej sowa.toml: w aplikacji może mieć inną, a plik nazywa się po staremu.
    own: String,
    // Plik albo katalog projektu, np. src/orders (dirs.rs); None, gdy to biblioteka.
    pub dir: Option<String>,
    // Pliki i katalogi w tym katalogu.
    pub inside: BTreeSet<String>,
    // Typy, które nazywają się jak plik, i ich nazwa bez powtórzenia: Invoice to billing.Invoice.
    short: BTreeMap<String, String>,
    // Wariant → także typ, w którym go zapisano.
    pub variants: BTreeMap<String, (bool, String)>,
}

impl Names {
    fn of(p: &Project) -> Names {
        let mut out = Names { own: p.name.clone(), ..Names::of_files(&p.files, &|f| is_public(p, f)) };
        for n in p.public.values() {
            match out.variants.get_mut(n) {
                Some((public, _)) => *public = true,
                None => _ = out.types.insert(n.clone(), true),
            }
        }
        // Typ z innej biblioteki w unii nie jest nowym wariantem.
        out.variants.retain(|n, _| !split(n).is_some_and(|(from, _)| p.libs.iter().any(|l| place(&l.name, l.proj.rust) == from)));
        out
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
        for (n, (_, f)) in &env.short {
            out.types.insert(n.clone(), public(f));
        }
        out
    }

    // Nazwa w unii to nowy wariant, chyba że jest typem z `root` albo ma kropkę, czyli jest z innego pliku albo biblioteki.
    // `same` mówi, że nazwa z `root` to krótka nazwa tego właśnie wariantu.
    pub fn only_new_variants(&mut self, root: &Names, same: &dyn Fn(&str) -> bool) {
        self.variants.retain(|n, _| !n.contains('.') && (!root.types.contains_key(n) || same(n)));
    }

    // Krótkie nazwy z publicznego pliku, których typ ma inną nazwę: jest z innej biblioteki albo ma tu już jedną.
    fn add_short(&mut self, p: &Project, place: &str, links: &BTreeMap<String, String>) {
        let files = p.files.iter().filter(|f| is_public(p, f));
        let found: Vec<(&String, &str)> = files.flat_map(|f| &f.items).filter_map(|it| if let Item::Type(t) = it { Some((&t.name, t.target()?)) } else { None }).collect();
        if found.iter().all(|(n, to)| n == to) {
            return;
        }
        let env = Env::of(p);
        for (n, to) in found.into_iter().filter(|(n, to)| n != to) {
            let full = |x: &str| linked(x, links).unwrap_or_else(|| self.full(place, x));
            let (here, ty) = (full(to), env.owner(to).filter(|_| !env.is_type(to)).map(|ty| (ty, full(ty))));
            self.short.insert(n.clone(), here);
            if let Some((ty, here)) = ty {
                self.variants.insert(n.clone(), (true, ty.clone()));
                self.short.insert(ty.clone(), here);
            }
        }
    }

    // Nazwa `n` z tego miejsca tak, jak widzi ją reszta programu.
    pub fn full(&self, place: &str, n: &str) -> String {
        self.short.get(n).cloned().unwrap_or_else(|| format!("{}.{}", place, n))
    }

    // Zapamiętuje typy, które nazywają się jak plik `place`.
    pub fn shorten(&mut self, place: &str) {
        let named = self.types.keys().chain(self.variants.keys()).map(|n| (n.clone(), dirs::joined(place, n)));
        self.short = named.filter(|(n, full)| *full != format!("{}.{}", place, n)).collect();
    }

    pub fn main(&self) -> impl Iterator<Item = &String> {
        self.short.keys()
    }

    // Dopisuje do katalogu typ, który nazywa się jak plik `file`. false, gdy ta nazwa jest już zajęta.
    pub fn add_main(&mut self, name: &str, file: &str, from: &Names) -> bool {
        if self.ty(name).is_some() {
            return false;
        }
        match from.variants.get(name) {
            Some((public, ty)) => _ = self.variants.insert(name.into(), (*public, format!("{}.{}", file, ty))),
            None => _ = self.types.insert(name.into(), true),
        }
        true
    }

    pub fn is_public(&self, n: &str) -> bool {
        self.fns.get(n) == Some(&true) || self.ty(n) == Some(true)
    }

    pub fn has_type(&self, n: &str) -> bool {
        self.ty(n).is_some()
    }

    // Typ albo wariant: czy publiczny; None, gdy biblioteka go nie definiuje.
    fn ty(&self, n: &str) -> Option<bool> {
        self.types.get(n).copied().or_else(|| self.variants.get(n).map(|(p, _)| *p))
    }

    // Błąd, gdy aplikacja nie może użyć nazwy `n` z biblioteki `lib`.
    fn denied(&self, lib: &str, n: &str, all: &BTreeMap<String, Names>) -> Option<String> {
        let last = n.rsplit('.').next().unwrap();
        let is_type = self.ty(n).is_some() || (!self.fns.contains_key(n) && last.starts_with(char::is_uppercase));
        let found = if is_type { self.ty(n) } else { self.fns.get(n).copied() };
        let (what, internal, only) = if is_type { (tr("type", "typu"), tr("internal", "wewnętrzny"), tr("types", "typy")) } else { (tr("function", "funkcji"), tr("internal", "wewnętrzna"), tr("functions", "funkcje")) };
        match found {
            Some(true) => None,
            Some(false) => Some(t!("{} is {} in library {}; only {} from its src/{}.sowa are public", "{} jest {} w bibliotece {}; publiczne są tylko {} z jej src/{}.sowa", n, internal, lib, only, self.own)),
            None => {
                let of = if is_type { &self.types } else { &self.fns };
                let has: Vec<&str> = of.iter().filter(|(_, p)| **p).map(|(n, _)| n.as_str()).collect();
                if let Some(dir) = &self.dir {
                    // Ta sama nazwa w innym pliku, najpierw w tym katalogu: orders.count to orders.status.count.
                    let other = |l: &Names| if is_type { l.ty(last).is_some() } else { l.fns.contains_key(last) };
                    let found: BTreeSet<String> = all.iter().filter(|(_, l)| other(l)).map(|(place, l)| l.full(place, last)).collect();
                    let near: Vec<&str> = found.iter().filter(|x| x.strip_prefix(lib).is_some_and(|x| x.starts_with('.'))).map(|x| x.as_str()).collect();
                    let found = if near.is_empty() { found.iter().map(|x| x.as_str()).collect() } else { near };
                    let inside: Vec<&str> = self.inside.iter().map(|x| x.as_str()).collect();
                    let has = if !found.is_empty() {
                        t!("found {}", "jest {}", found.join(tr(" and ", " i ")))
                    } else if !has.is_empty() {
                        t!("it has: {}", "są: {}", has.join(", "))
                    } else if !inside.is_empty() {
                        t!("it has: {}", "są: {}", inside.join(", "))
                    } else {
                        tr("it has none", "nie ma tam żadnych").to_string()
                    };
                    // W samym katalogu nie ma funkcji, więc mogła to być też zła nazwa pliku.
                    if !is_type && self.fns.is_empty() && !self.inside.is_empty() {
                        return Some(t!("{} has no {} ({}); a variable cannot have the same name as a directory", "w {} nie ma {} ({}); zmienna nie może nazywać się jak katalog", dir, n, has));
                    }
                    return Some(t!("{} has no {} {} ({}); a variable cannot have the same name as a directory", "w {} nie ma {} {} ({}); zmienna nie może nazywać się jak katalog", dir, what, n, has));
                }
                let has = if has.is_empty() { tr("it has no public ones", "nie ma żadnych publicznych").to_string() } else { t!("it has: {}", "ma: {}", has.join(", ")) };
                Some(t!("library {} has no {} {} ({})", "biblioteka {} nie ma {} {} ({})", lib, what, n, has))
            }
        }
    }
}

// Czy to ten jeden plik biblioteki, z którego aplikacja widzi typy i funkcje.
pub fn is_public(p: &Project, f: &SourceFile) -> bool {
    !f.is_impl && f.module == p.name
}

// Nazwa z biblioteki, której używa inna biblioteka, tak jak widzi ją aplikacja: pg.Query to u niej może być postgres.Query.
fn linked(name: &str, links: &BTreeMap<String, String>) -> Option<String> {
    let (from, n) = name.rsplit_once('.')?;
    Some(format!("{}.{}", links.get(from)?, n))
}

// Dlaczego projekt nie jest biblioteką; None, gdy jest.
pub fn why_not(p: &Project) -> Option<String> {
    if fns(p).any(|(_, d)| d.name == "main") {
        return Some(tr("it has a main function, so it is a program", "ma funkcję main, więc to program").into());
    }
    if p.toml.contains_key("resources") {
        return Some(tr("it has [resources], and a library has no resources", "ma [resources], a biblioteka nie ma zasobów").into());
    }
    let main_file = p.files.iter().any(|f| is_public(p, f));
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
    if let Some(e) = p.toml.get(SECTION).and_then(|es| es.first()).filter(|_| p.rust) {
        out.push(Diag::new("sowa.toml", e.line, tr("a Rust library cannot use Sowa libraries", "biblioteka w Ruście nie może używać bibliotek Sowy")));
    }
    for e in p.toml.get(SECTION).into_iter().flatten().filter(|e| gitlib::is_git(e)) {
        if let Some(b) = gitlib::pin(e).ok().filter(gitlib::Pin::is_branch) {
            out.push(wrong_entry(e, gitlib::only_released(&b)));
        }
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
    for f in p.files.iter().filter(|f| is_public(p, f)) {
        let mut f = f.clone();
        untested(&mut f);
        let path = f.path.clone();
        let mut check = |n: Node, at: Option<usize>| {
            let Node::Type(TypeExpr::Name { name, line, .. }) = n else { return };
            if names.ty(name) == Some(false) {
                let m = match name.rsplit_once('.') {
                    // Typ z katalogu może w nim zostać.
                    Some((_, n)) => t!("{0} is internal, but the public spec of the library uses it; add to {1}: type {2} = {0}",
                        "{0} jest wewnętrzny, a używa go publiczna specyfikacja biblioteki; dopisz w {1}: type {2} = {0}", name, path, n),
                    None => t!("{} is internal, but the public spec of the library uses it; move it to {}",
                        "{} jest wewnętrzny, a używa go publiczna specyfikacja biblioteki; przenieś go do {}", name, path),
                };
                out.push(Diag::new(&path, at.unwrap_or(*line), m));
            }
        };
        each_node_file(&mut f, &mut |n| check(n, None));
        // Publiczny jest też typ z katalogu, który ma tu krótką nazwę, razem z typami swoich pól i wariantów.
        for it in &f.items {
            let Item::Type(t) = it else { continue };
            if t.is_published() {
                inside(p, &t.name).iter_mut().for_each(|x| node_ty(x, &mut |n| check(n, Some(t.line))));
            }
        }
    }
    out
}

// Typy pól i człony unii z definicji typu `name`, a gdy to wariant, on sam.
fn inside(p: &Project, name: &str) -> Vec<TypeExpr> {
    let of = |t: &TypeDecl| match &t.body {
        TypeBody::Record(fs) if t.name == name => fs.iter().map(|x| x.ty.clone()).collect(),
        TypeBody::Record(_) => vec![],
        TypeBody::Rhs(ts) => ts.iter().filter(|x| t.name == name || matches!(x, TypeExpr::Name { name: n, .. } if n == name)).cloned().collect(),
    };
    p.files.iter().flat_map(|f| &f.items).flat_map(|it| if let Item::Type(t) = it { of(t) } else { vec![] }).collect()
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
    out.extend(names::uses(&env));
    out.extend(names::test_uses(&l.proj, &env, &crate::check::resource_names(&l.proj, "resources.test")));
    out.append(&mut crate::check::check(&l.proj, &env).0);
    // Błędy w bibliotekach, których używa, zgłaszają one same.
    let other: HashSet<&str> = l.proj.lib_files.iter().filter(|f| f.is_lib).map(|f| f.path.as_str()).collect();
    // Biblioteka w Ruście ma deklaracje dwa razy: ze specyfikacji i z dopisanym ciałem.
    let mut seen = HashSet::new();
    out.retain(|d| !other.contains(d.file.as_str()) && seen.insert(d.to_string()));
    out.into_iter().map(|d| prefixed(&l.path, d)).collect()
}

// Wartości w kodzie biblioteki, które nigdy nie pasują do warunku w typie, np. po zmianie biblioteki, której używa.
pub fn misfits(l: &Library) -> Vec<Diag> {
    crate::prove::misfits(&Env::of(&l.proj)).broken.into_iter().map(|d| prefixed(&l.path, d)).collect()
}

pub fn prefixed(path: &str, d: Diag) -> Diag {
    // sowa add sprawdza bibliotekę, której nie ma jeszcze w projekcie.
    if path.is_empty() {
        return d;
    }
    Diag::new(&format!("{}/{}", path, d.file), d.line, d.msg)
}

// Jak biblioteka nazywa się u siebie: `name`, a bez niego klucz.
pub fn own(e: &Entry) -> &str {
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

// Biblioteka wczytana z dysku, zanim dostanie biblioteki, których sama używa.
struct Part {
    path: String,
    from: From,
    proj: Project,
    reals: bool,
}

// Po czym poznać, że dwa wpisy mówią o tej samej bibliotece.
#[derive(Clone, PartialEq)]
enum From {
    Git(String),
    Dir(PathBuf),
}

// `path` to ścieżka od aplikacji.
fn from(e: &Entry, path: &str, at: &dyn Fn(&str) -> PathBuf) -> From {
    match gitlib::pin(e) {
        Ok(p) => From::Git(gitlib::same_url(p.url).to_string()),
        Err(_) => {
            let root = at(path);
            From::Dir(std::fs::canonicalize(&root).unwrap_or(root))
        }
    }
}

pub fn wrong_entry(e: &Entry, m: String) -> Diag {
    Diag::new("sowa.toml", e.line, format!("[{}] {}: {}", SECTION, e.key, m))
}

fn bad(e: &Entry, m: String) -> Vec<Diag> {
    vec![wrong_entry(e, m)]
}

// Czy kod ma być w Ruście i katalog z poprawnego wpisu.
fn directory(e: &Entry) -> Result<(bool, String), Vec<Diag>> {
    let pin = gitlib::is_git(e).then(|| gitlib::pin(e).map_err(|m| bad(e, m))).transpose()?;
    let path = match &e.value {
        Value::Table(kv) if pin.is_some() || kv.len() == 1 + e.value.str("name").is_some() as usize => dir(e),
        _ => None,
    };
    path.map(|(r, p)| (r, p.trim_end_matches('/').to_string()))
        .filter(|(_, p)| !p.is_empty())
        .ok_or_else(|| bad(e, t!("give the library directory: {} = {{ path = \"../{}\" }}", "podaj katalog biblioteki: {} = {{ path = \"../{}\" }}", e.key, e.key)))
}

fn read(p: &Project, e: &Entry, at: &dyn Fn(&str) -> PathBuf) -> Result<Part, Vec<Diag>> {
    let (rust, path) = directory(e)?;
    let pin = gitlib::pin(e).ok().filter(|_| gitlib::is_git(e));
    let root = at(&path);
    if let Some(p) = pin.as_ref().filter(|_| !root.exists()) {
        gitlib::download(&root, &e.key, p).map_err(|m| bad(e, m))?;
    }
    if !root.join("sowa.toml").is_file() {
        return Err(bad(e, t!("there is no {}/sowa.toml", "nie ma {}/sowa.toml", path)));
    }
    let hashed = pin.as_ref().map(|p| gitlib::verified(&root, &path, p).map_err(|m| bad(e, m))).transpose()?;
    let (proj, reals) = project::parse(&root).map_err(|ds| ds.into_iter().map(|d| prefixed(&path, d)).collect::<Vec<_>>())?;
    if let Some(why) = why_not(&proj) {
        return Err(bad(e, t!("{} is not a library: {}", "{} nie jest biblioteką: {}", path, why)));
    }
    named(p, e, rust, &path, &proj)?;
    if let Some(f) = hashed.and_then(|names| gitlib::outside(&proj, &names)) {
        return Err(bad(e, t!("the library reads a file that the hash does not cover: {}/{}", "biblioteka czyta plik, którego nie obejmuje hash: {}/{}", path, f)));
    }
    Ok(Part { from: from(e, &path, at), path, proj, reals })
}

// Czy wpis `e` w projekcie `p` nazywa bibliotekę `proj` tak, jak trzeba.
fn named(p: &Project, e: &Entry, rust: bool, path: &str, proj: &Project) -> Result<(), Vec<Diag>> {
    let entry = |name: &str| format!("{} = {{ {}{} }}", e.key, origin(e, proj.rust, path), name);
    if proj.rust && gitlib::is_git(e) {
        return Err(bad(e, gitlib::rust_code(&proj.name)));
    } else if proj.rust && !rust {
        let name = e.value.str("name").map_or(String::new(), |n| format!(", name = {}", quote(n)));
        return Err(bad(e, t!("the code of this library is in Rust, and that has to be written out: {}", "kod tej biblioteki jest w Ruście, a to trzeba napisać: {}", entry(&name))));
    } else if rust && !proj.rust {
        let name = e.value.str("name").map_or(String::new(), |n| format!(", name = {}", quote(n)));
        return Err(bad(e, t!("the library in {} has no {}, so it is in Sowa; write {}", "biblioteka w {} nie ma {}, więc jest w Sowie; napisz {}", path, rustlib::MANIFEST, entry(&name))));
    }
    let plain = format!("{} = {{ {} }}", proj.name, origin(e, rust, path));
    if e.value.str("name").is_none() {
        if proj.name != e.key {
            let fix = if taken(p, e, &proj.name) {
                t!("; {} is already taken, so write {} = {{ {}, name = {} }}", "; {} jest już zajęte, więc napisz {} = {{ {}, name = {} }}", proj.name, e.key, origin(e, rust, path), quote(&proj.name))
            } else {
                String::new()
            };
            return Err(bad(e, t!("the library in {} is named {}, and in [{}] it must have the same name{}", "biblioteka w {} nazywa się {}, a w [{}] musi mieć tę samą nazwę{}", path, proj.name, SECTION, fix)));
        }
    } else if proj.name != own(e) {
        return Err(bad(e, t!("the library in {} is named {}, not {}", "biblioteka w {} nazywa się {}, a nie {}", path, proj.name, own(e))));
    } else if proj.name == e.key {
        return Err(bad(e, t!("name is not needed here; write {}", "name jest tu zbędne; napisz {}", plain)));
    } else if !taken(p, e, &proj.name) {
        // Bez tego ta sama biblioteka nazywałaby się w każdej aplikacji inaczej.
        return Err(bad(e, t!("another name is only for conflicts, and {} is free; write {}", "inną nazwę daje się tylko przy konflikcie, a {} jest wolne; napisz {}", proj.name, plain)));
    } else if !good_name(&e.key) {
        return Err(bad(e, t!("library name {} must use only lowercase letters a-z, digits and _, because it stands before a dot in the code",
            "nazwa biblioteki {} musi składać się z małych liter a-z, cyfr i _, bo stoi w kodzie przed kropką", quote(&e.key))));
    }
    Ok(())
}

// Wpis z [libraries] i numer jego biblioteki na liście wczytanych.
type Use = (Entry, usize);

// Wpisy z [libraries] projektu `p`. `find` oddaje numer biblioteki.
fn entries(p: &Project, find: &mut dyn FnMut(&Entry) -> Result<usize, Vec<Diag>>) -> (Vec<Use>, Vec<Diag>) {
    let mut diags = vec![];
    let mut out: Vec<Use> = vec![];
    let mut keys: HashSet<&str> = HashSet::new();
    for e in p.toml.get(SECTION).into_iter().flatten() {
        if !keys.insert(&e.key) {
            let m = t!("[{}] {} repeats; if it is another library, write {}", "[{}] {} powtarza się; jeśli to inna biblioteka, napisz {}", SECTION, e.key, renamed(p, e));
            diags.push(Diag::new("sowa.toml", e.line, m));
            continue;
        }
        if e.key == RUST && !is_rust(e) && any_rust(p) {
            diags.extend(bad(e, t!("{}. in the code stands before Rust libraries; give this library another name: {}",
                "w kodzie {}. stoi przed bibliotekami w Ruście; nazwij tę bibliotekę inaczej: {}", RUST, renamed(p, e))));
            continue;
        }
        match find(e) {
            Ok(i) => {
                // Dwie nazwy jednej biblioteki to dwa różne typy tam, gdzie czytający widzi jeden.
                if let Some((first, _)) = out.iter().find(|(_, x)| *x == i) {
                    diags.extend(bad(e, t!("this is the same library as {}; keep one entry", "to ta sama biblioteka co {}; zostaw jeden wpis", first.key)));
                }
                out.push((e.clone(), i));
            }
            Err(mut ds) => diags.append(&mut ds),
        }
    }
    (out, diags)
}

// Wczytuje biblioteki z sowa.toml i zamienia w aplikacji `slownie.amount(x)` na wywołanie ich funkcji.
// `at` mówi, gdzie na dysku leży ścieżka z sowa.toml.
pub fn attach(p: &mut Project, at: &dyn Fn(&str) -> PathBuf) -> Vec<Diag> {
    let mut parts: Vec<Part> = vec![];
    let (own, diags) = entries(p, &mut |e| {
        let part = read(p, e, at)?;
        Ok(parts.iter().position(|x| x.from == part.from).unwrap_or_else(|| {
            parts.push(part);
            parts.len() - 1
        }))
    });
    if !diags.is_empty() || own.is_empty() {
        return diags;
    }
    let (uses, mut diags) = uses(p, &own, &parts, at);
    if !diags.is_empty() {
        return diags;
    }
    let order = match order(&uses) {
        Ok(o) => o,
        Err(round) => {
            let key = |i: &usize| own[*i].0.key.as_str();
            let round: Vec<&str> = round.iter().map(key).collect();
            let m = t!("libraries cannot use each other in a circle: {}", "biblioteki nie mogą używać się w kółko: {}", round.join(" → "));
            return bad(&own.iter().find(|(e, _)| e.key == round[0]).unwrap().0, m);
        }
    };
    // Najpierw te, których używają inne.
    let mut parts: Vec<Option<Part>> = parts.into_iter().map(Some).collect();
    let mut done: Vec<Option<Library>> = parts.iter().map(|_| None).collect();
    for i in order {
        let Part { path, mut proj, reals, .. } = parts[i].take().unwrap();
        let mut found = link(&mut proj, deps(&uses[i], &uses, &done));
        if found.is_empty() {
            found = project::finish(&mut proj, reals);
        }
        diags.extend(found.into_iter().map(|d| prefixed(&path, d)));
        done[i] = Some(Library { name: own[i].0.key.clone(), path, proj: Arc::new(proj) });
    }
    if diags.is_empty() {
        diags = link(p, deps(&own, &uses, &done));
    }
    diags
}

// Których bibliotek aplikacji używa każda z nich. Aplikacja musi mieć wszystkie, w wersjach, które im wystarczają.
fn uses(p: &Project, own: &[Use], parts: &[Part], at: &dyn Fn(&str) -> PathBuf) -> (Vec<Vec<Use>>, Vec<Diag>) {
    let (mut out, mut diags) = (vec![], vec![]);
    // Skąd jest biblioteka → kto jej używa i z jakim wpisem.
    let mut wanted: Vec<(From, Vec<(usize, Entry)>)> = vec![];
    for (i, part) in parts.iter().enumerate() {
        // Wpisy biblioteki w Ruście zgłasza rules.
        if part.proj.rust {
            out.push(vec![]);
            continue;
        }
        let (found, ds) = entries(&part.proj, &mut |e| {
            let (rust, path) = directory(e)?;
            if matches!(part.from, From::Git(_)) && !gitlib::is_git(e) {
                return Err(bad(e, t!("a library from git can use only libraries from git, and this one is in the directory {}",
                    "biblioteka z gita może używać tylko bibliotek z gita, a ta jest w katalogu {}", path)));
            }
            if let Some(b) = gitlib::pin(e).ok().filter(gitlib::Pin::is_branch) {
                return Err(bad(e, gitlib::only_released(&b)));
            }
            let from = from(e, &joined(&part.path, &path), at);
            match wanted.iter_mut().find(|(f, _)| *f == from) {
                Some((_, who)) => who.push((i, e.clone())),
                None => wanted.push((from.clone(), vec![(i, e.clone())])),
            }
            // Brak w aplikacji zgłasza pętla niżej, raz dla wszystkich, które jej używają.
            let k = parts.iter().position(|x| x.from == from).ok_or_else(Vec::new)?;
            named(&part.proj, e, rust, &path, &parts[k].proj)?;
            Ok(k)
        });
        diags.extend(ds.into_iter().map(|d| prefixed(&part.path, d)));
        out.push(found);
    }
    for (from, who) in &wanted {
        let here = parts.iter().position(|x| x.from == *from).map(|k| &own[k].0);
        diags.extend(unmet(p, own, parts, here, who));
    }
    diags.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    (out, diags)
}

// Dlaczego wpis aplikacji `here` nie wystarcza bibliotekom `who`, które używają tej samej biblioteki.
fn unmet(p: &Project, own: &[Use], parts: &[Part], here: Option<&Entry>, who: &[(usize, Entry)]) -> Vec<Diag> {
    let user = |i: usize| &own[i].0;
    let (first, e) = &who[0];
    let Ok(pin) = gitlib::pin(e) else {
        // Biblioteka z katalogu nie ma wersji.
        if here.is_some() {
            return vec![];
        }
        let (rust, path) = dir(e).unwrap();
        let used = |k: &str| p.dirs.iter().any(|d| d == k) || own.iter().any(|(x, _)| x.key == k);
        let (key, path) = (free_key(self::own(e), &used), joined(&parts[*first].path, &path));
        let name = if key == self::own(e) { String::new() } else { format!(", name = {}", quote(self::own(e))) };
        return bad(user(*first), t!("it uses the library {}, and sowa.toml does not have it; add {} = {{ {}{} }}", "używa biblioteki {}, a nie ma jej w sowa.toml; dopisz {} = {{ {}{} }}",
            self::own(e), key, origin(e, rust, &path), name));
    };
    let pins: Vec<(usize, gitlib::Pin)> = who.iter().filter_map(|(i, e)| Some((*i, gitlib::pin(e).ok()?))).collect();
    let name = here.map_or(self::own(e), |h| &h.key);
    if let Some((i, other)) = pins.iter().find(|(_, x)| gitlib::series(x.version) != gitlib::series(pin.version)) {
        return bad(here.unwrap_or(user(*i)), t!("{} uses {} {} and {} uses {}, and these versions do not fit together; an app has one version of a library, so change the version of {} or {}",
            "{} używa {} {}, a {} używa {}, i te wersje do siebie nie pasują; aplikacja ma jedną wersję biblioteki, więc zmień wersję {} albo {}",
            user(*first).key, name, pin.version, user(*i).key, other.version, user(*first).key, user(*i).key));
    }
    let (i, need) = pins.iter().rev().max_by_key(|(_, x)| gitlib::numbers(x.version)).unwrap();
    let Some(here) = here else {
        return bad(user(*i), t!("it uses {} {}, and sowa.toml does not have it; run sowa add {} {}", "używa {} {}, a nie ma jej w sowa.toml; uruchom sowa add {} {}", name, need.version, need.url, need.version));
    };
    let have = gitlib::pin(here).unwrap();
    if !gitlib::enough(have.version, need.version) {
        return bad(here, t!("{} needs version {} or a newer {}, and this is {}; run sowa add {} {}", "{} potrzebuje wersji {} albo nowszej {}, a tu jest {}; uruchom sowa add {} {}",
            user(*i).key, need.version, gitlib::series(need.version), have.version, need.url, need.version));
    }
    // Autor biblioteki miał pod tym samym numerem inne pliki, więc ktoś przesunął tag albo podmienił wpis.
    pins.iter().find(|(_, x)| x.version == have.version && x.hash != have.hash).map_or(vec![], |(i, _)| {
        bad(here, t!("version {} has a different hash here than in the sowa.toml of {}; someone moved the tag or changed the entry", "wersja {} ma tu inny hash niż w sowa.toml biblioteki {}; ktoś przesunął tag albo zmienił wpis", have.version, user(*i).key))
    })
}

// Ścieżka `path` z biblioteki, która leży w `base`, widziana z aplikacji.
fn joined(base: &str, path: &str) -> String {
    let mut out: Vec<&str> = vec![];
    if path.starts_with('/') {
        return path.to_string();
    }
    for s in base.split('/').chain(path.split('/')).filter(|s| *s != ".") {
        if s == ".." && out.last().is_some_and(|l| !matches!(*l, ".." | "")) {
            out.pop();
        } else {
            out.push(s);
        }
    }
    out.join("/")
}

// Numery bibliotek w takiej kolejności, że każda stoi po tych, których używa. Err to kółko.
fn order(uses: &[Vec<Use>]) -> Result<Vec<usize>, Vec<usize>> {
    fn visit(i: usize, uses: &[Vec<Use>], open: &mut Vec<usize>, out: &mut Vec<usize>) -> Result<(), Vec<usize>> {
        if out.contains(&i) {
            return Ok(());
        }
        if let Some(k) = open.iter().position(|x| *x == i) {
            return Err(open[k..].iter().copied().chain([i]).collect());
        }
        open.push(i);
        uses[i].iter().try_for_each(|(_, j)| visit(*j, uses, open, out))?;
        open.pop();
        out.push(i);
        Ok(())
    }
    let mut out = vec![];
    (0..uses.len()).try_for_each(|i| visit(i, uses, &mut vec![], &mut out))?;
    Ok(out)
}

// Biblioteka podpinana do projektu.
struct Dep {
    lib: Library,
    // Co stoi w tym projekcie przed jej nazwami.
    place: String,
    // Jak nazywają się tu biblioteki, których ona używa.
    links: BTreeMap<String, String>,
    // Czy ten projekt ma ją w [libraries]. Nowsza wersja biblioteki może używać innej, której on jeszcze nie ma.
    listed: bool,
}

fn deps(own: &[Use], uses: &[Vec<Use>], done: &[Option<Library>]) -> Vec<Dep> {
    let lib = |i: usize| done[i].as_ref().unwrap();
    let named = |(e, i): &Use| place(&e.key, lib(*i).proj.rust);
    let places = |own: &[Use]| {
        let mut all: Vec<(usize, String)> = own.iter().map(|u| (u.1, named(u))).collect();
        let mut k = 0;
        while let Some((i, place)) = all.get(k).cloned() {
            for u in &uses[i] {
                if !all.iter().any(|(j, _)| *j == u.1) {
                    // Takiej nazwy nie da się napisać w programie, więc z niczym nie koliduje.
                    all.push((u.1, format!("{}.{}", place, named(u))));
                }
            }
            k += 1;
        }
        all
    };
    let all = places(own);
    let here = |i: usize| all.iter().find(|(j, _)| *j == i).unwrap().1.clone();
    let dep = |(k, (i, place)): (usize, &(usize, String))| Dep {
        lib: Library { name: own.get(k).map_or(place, |(e, _)| &e.key).clone(), path: lib(*i).path.clone(), proj: lib(*i).proj.clone() },
        place: place.clone(),
        // Także tych, których ona nie ma w [libraries]: `type Conn = pg.Conn` może prowadzić do biblioteki, której używa pg.
        links: places(&uses[*i]).into_iter().map(|(j, name)| (name, here(j))).collect(),
        listed: k < own.len(),
    };
    all.iter().enumerate().map(dep).collect()
}

// Dopisuje do projektu kopie funkcji i typów z bibliotek i zamienia w nim nazwy, które ich używają.
fn link(p: &mut Project, deps: Vec<Dep>) -> Vec<Diag> {
    let mut diags = vec![];
    let mut libs: BTreeMap<String, Names> = BTreeMap::new();
    let mut builtin: BTreeMap<String, String> = BTreeMap::new();
    for Dep { lib, place, links, listed } in deps {
        let mut names = Names::of(&lib.proj);
        names.add_short(&lib.proj, &place, &links);
        // Kopie bibliotek, których ona używa, ma już ten projekt.
        for f in lib.proj.files.iter().chain(lib.proj.lib_files.iter().filter(|f| !f.is_lib)).filter(|f| !f.is_test) {
            let mut f = f.clone();
            f.path = format!("{}/{}", lib.path, f.path);
            f.is_lib = true;
            f.module = format!("{}.{}", place, f.module);
            // Krótkich nazw nie ma już w kodzie, a aplikacja widzi je w `names`.
            f.items.retain(|it| !matches!(it, Item::Type(t) if t.short));
            // Testy biblioteki uruchamia sowa test w jej katalogu.
            untested(&mut f);
            rename_all(&mut f, &place, &names, &links, &mut builtin);
            p.lib_files.push(f);
        }
        if listed {
            libs.insert(place, names);
            p.libs.push(lib);
        }
    }
    if libs.is_empty() {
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
// `links` mówi, jak biblioteki używane przez tę bibliotekę nazywają się tutaj: pg w niej to może być postgres w aplikacji.
pub fn rename_all(f: &mut SourceFile, lib: &str, names: &Names, links: &BTreeMap<String, String>, builtin: &mut BTreeMap<String, String>) {
    let full = |n: &mut String| *n = names.full(lib, n);
    for it in &mut f.items {
        match it {
            Item::Type(t) => full(&mut t.name),
            Item::Fn(d) => full(&mut d.name),
        }
    }
    each_node_file(f, &mut |n| match n {
        Node::Type(TypeExpr::Name { name, .. }) | Node::Pat(Pat::Name { name, .. }, _) | Node::Expr(Expr { kind: ExprKind::Ident(name) | ExprKind::Call { name, .. }, .. })
            if let Some(new) = linked(name, links) => *name = new,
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
        let Item::Type(TypeDecl { short: false, body: TypeBody::Rhs(terms), .. }) = it else { continue };
        for t in terms {
            let TypeExpr::Name { name, line, .. } = t else { continue };
            let Some((lib, n)) = name.rsplit_once('.') else { continue };
            let Some(names) = libs.get(lib) else { continue };
            if let Some((true, ty)) = names.variants.get(n) {
                diags.push(Diag::new(&f.path, *line, foreign_variant(name, &names.full(lib, ty))));
            }
        }
    }
}

pub fn foreign_variant(name: &str, ty: &str) -> String {
    t!("{} is a variant from elsewhere; for your own type write the whole type {}", "{} to wariant z innego miejsca; do własnego typu wpisz cały typ {}", name, ty)
}

// Nazwa z kropkami w wyrażeniu, np. `orders.old`; None, gdy to coś innego.
fn dotted(e: &Expr) -> Option<String> {
    match &e.kind {
        ExprKind::Ident(n) => Some(n.clone()),
        ExprKind::Field { obj, name } => Some(format!("{}.{}", dotted(obj)?, name)),
        _ => None,
    }
}

// Nazwa z biblioteki albo katalogu w kodzie aplikacji: zamienia `lib.nazwa` w wyrażeniu na jedną nazwę i sprawdza,
// czy biblioteka ją udostępnia.
pub fn resolve(n: Node, file: &str, libs: &BTreeMap<String, Names>, diags: &mut Vec<Diag>) {
    let (name, line) = match &n {
        Node::Type(TypeExpr::Name { name, line, .. }) => (name.clone(), *line),
        Node::Pat(Pat::Name { name, .. }, line) => (name.clone(), *line),
        Node::Expr(x) => match &x.kind {
            ExprKind::Method { obj, name, .. } | ExprKind::Field { obj, name } => match dotted(obj) {
                Some(lib) => (format!("{}.{}", lib, name), x.line),
                None => return,
            },
            _ => return,
        },
        _ => return,
    };
    let Some((mut lib, _)) = name.rsplit_once('.') else { return };
    // W wyrażeniu zły środek nazwy jest osobnym węzłem, a typ i wzorzec to od razu cała nazwa.
    while !matches!(n, Node::Expr(_)) && !libs.contains_key(lib) {
        let Some((start, _)) = lib.rsplit_once('.') else { return };
        lib = start;
    }
    let Some(names) = libs.get(lib) else { return };
    let own = &name[lib.len() + 1..];
    let is_fn = names.ty(own).is_none();
    // Początek dłuższej nazwy, np. `orders.old` z `orders.old.total(x)`. W `orders.old(x)` to już funkcja.
    let start = matches!(&n, Node::Expr(Expr { kind: ExprKind::Field { .. }, .. })) && libs.contains_key(&name);
    let msg = if start { None } else { names.denied(lib, own, libs) };
    let msg = msg.or_else(|| match &n {
        _ if start => None,
        Node::Expr(x) => match &x.kind {
            ExprKind::Method { targs, .. } => (!targs.is_empty()).then(|| t!("{} does not take a type in < >", "{} nie bierze typu w < >", name)),
            _ => is_fn.then(|| t!("{} is a function{}: call it with arguments in parentheses", "{} to funkcja{}: wywołaj ją z argumentami w nawiasach", name, if names.dir.is_none() { tr(" from the library", " z biblioteki") } else { "" })),
        },
        _ => is_fn.then(|| t!("{} is a function, not a type", "{} to funkcja, a nie typ", name)),
    });
    if let Some(m) = msg {
        return diags.push(Diag::new(file, line, m));
    }
    let full = if start { name } else { names.full(lib, own) };
    match n {
        Node::Type(TypeExpr::Name { name, .. }) | Node::Pat(Pat::Name { name, .. }, _) => *name = full,
        Node::Expr(x) => {
            x.kind = match &mut x.kind {
                ExprKind::Method { args, .. } => ExprKind::Call { name: full, args: std::mem::take(args) },
                _ => ExprKind::Ident(full),
            }
        }
        _ => {}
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
