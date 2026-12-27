// Biblioteki: projekty Sowy, które aplikacja wymienia w [libraries] w sowa.toml.
//
// Biblioteka to projekt bez main i bez zasobów, a jej publiczne funkcje stoją w src/<nazwa>.sowa.
// Aplikacja woła je zawsze z nazwą biblioteki: slownie.amount(x). Parser czyta to jako metodę, a tutaj,
// zaraz po wczytaniu, zamienia się to na zwykłe wywołanie funkcji o nazwie "slownie.amount". Kopie
// funkcji biblioteki dostają takie same nazwy i trafiają do Env aplikacji, więc check i generatory kodu
// nie wiedzą, że to biblioteka. Kropka nie może stać w nazwie z programu, więc te nazwy nie kolidują.

use crate::ast::*;
use crate::codegen::{is_cap, Gen};
use crate::env::Env;
use crate::parser::KEYWORDS;
use crate::project::{self, Project};
use crate::toml::{Entry, Value};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

pub const SECTION: &str = "libraries";

pub struct Library {
    // Ścieżka z sowa.toml aplikacji: stoi przed ścieżkami plików w komunikatach.
    pub path: String,
    // Projekt biblioteki tak, jak sprawdza go sowa check w jej katalogu.
    pub proj: Project,
}

// Ścieżki z [libraries]; złe wpisy zgłasza attach.
pub fn paths(toml: &crate::toml::Doc) -> Vec<&str> {
    toml.get(SECTION).into_iter().flatten().filter_map(|e| e.value.str("path")).collect()
}

// Funkcja z biblioteki, a nie z tego projektu.
pub fn is_foreign(name: &str) -> bool {
    name.contains('.')
}

fn fns(p: &Project) -> impl Iterator<Item = (&SourceFile, &FnDecl)> {
    p.files.iter().flat_map(|f| {
        f.items.iter().filter_map(move |it| match it {
            Item::Fn(d) => Some((f, d)),
            _ => None,
        })
    })
}

// Dlaczego projekt nie jest biblioteką; None, gdy jest.
fn why_not(p: &Project) -> Option<String> {
    if fns(p).any(|(_, d)| d.name == "main") {
        return Some("ma funkcję main, więc to program".into());
    }
    if let Some(s) = ["resources", "resources.test"].iter().find(|s| p.toml.contains_key(**s)) {
        return Some(format!("ma [{}], a biblioteka nie ma zasobów", s));
    }
    let main_file = p.files.iter().any(|f| !f.is_impl && f.module == p.name);
    (!main_file).then(|| format!("nie ma {}/{}.sowa z publicznymi funkcjami", p.src_dir, p.name))
}

pub fn is_library(p: &Project) -> bool {
    why_not(p).is_none()
}

// Nazwa stoi w kodzie przed kropką, więc musi dać się tam zapisać.
fn good_name(n: &str) -> bool {
    n.starts_with(|c: char| c.is_ascii_lowercase())
        && n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !KEYWORDS.contains(&n)
}

// Czego biblioteka jeszcze nie może mieć. Zgłasza to sowa check w bibliotece i w aplikacji.
pub fn rules(p: &Project) -> Vec<Diag> {
    let mut out = vec![];
    if !good_name(&p.name) {
        let m = format!("nazwa biblioteki {} musi składać się z małych liter a-z, cyfr i _, bo stoi w kodzie przed kropką", quote(&p.name));
        out.push(Diag::new("sowa.toml", 0, m));
    }
    if let Some(e) = p.toml.get(SECTION).and_then(|es| es.first()) {
        out.push(Diag::new("sowa.toml", e.line, "biblioteka nie może jeszcze używać innych bibliotek"));
    }
    for f in &p.files {
        for it in &f.items {
            match it {
                Item::Type(t) => {
                    let m = format!("biblioteka nie może jeszcze definiować typów, a {} to typ; warunek zapisz w sygnaturze funkcji", t.name);
                    out.push(Diag::new(&f.path, t.line, m));
                }
                Item::Fn(d) => {
                    for x in d.params.iter().filter(|x| is_cap(&x.ty)) {
                        let m = format!("biblioteka nie może jeszcze brać uprawnień, a {} ma typ {}", x.name, x.ty);
                        out.push(Diag::new(&f.path, x.line, m));
                    }
                }
            }
        }
    }
    out
}

// Pełne sprawdzenie biblioteki, ze ścieżkami widzianymi z aplikacji.
pub fn errors(l: &Library) -> Vec<Diag> {
    let env = Env::of(&l.proj);
    let mut out: Vec<Diag> = env.diags.iter().map(|d| Diag::new(&d.file, d.line, d.msg.clone())).collect();
    let mut g = Gen::new(&env);
    g.program();
    g.tests(&l.proj, &[]);
    out.append(&mut g.diags);
    out.append(&mut crate::check::check(&l.proj, &env).0);
    out.into_iter().map(|d| prefixed(&l.path, d)).collect()
}

fn prefixed(path: &str, d: Diag) -> Diag {
    Diag::new(&format!("{}/{}", path, d.file), d.line, d.msg)
}

fn load(e: &Entry, at: &dyn Fn(&str) -> PathBuf) -> Result<Library, Vec<Diag>> {
    let err = |m: String| vec![Diag::new("sowa.toml", e.line, format!("[{}] {}: {}", SECTION, e.key, m))];
    let path = match &e.value {
        Value::Table(kv) if kv.len() == 1 => e.value.str("path"),
        _ => None,
    };
    let Some(path) = path.map(|p| p.trim_end_matches('/')).filter(|p| !p.is_empty()) else {
        return Err(err(format!("podaj katalog biblioteki: {} = {{ path = \"../{}\" }}", e.key, e.key)));
    };
    let root = at(path);
    if !root.join("sowa.toml").is_file() {
        return Err(err(format!("nie ma {}/sowa.toml", path)));
    }
    let proj = project::load_library(&root).map_err(|ds| ds.into_iter().map(|d| prefixed(path, d)).collect::<Vec<_>>())?;
    if let Some(why) = why_not(&proj) {
        return Err(err(format!("{} nie jest biblioteką: {}", path, why)));
    }
    if proj.name != e.key {
        return Err(err(format!("biblioteka w {} nazywa się {}, a w [{}] musi mieć tę samą nazwę", path, proj.name, SECTION)));
    }
    Ok(Library { path: path.to_string(), proj })
}

// Wczytuje biblioteki z sowa.toml i zamienia w aplikacji `slownie.amount(x)` na wywołanie ich funkcji.
// `at` mówi, gdzie na dysku leży ścieżka z sowa.toml.
pub fn attach(p: &mut Project, at: &dyn Fn(&str) -> PathBuf) -> Vec<Diag> {
    let mut diags = vec![];
    let mut public: BTreeMap<String, HashSet<String>> = BTreeMap::new();
    let mut internal: HashSet<String> = HashSet::new();
    let mut builtin: BTreeMap<String, String> = BTreeMap::new();
    for e in p.toml.get(SECTION).cloned().unwrap_or_default() {
        if public.contains_key(&e.key) {
            diags.push(Diag::new("sowa.toml", e.line, format!("[{}] {} powtarza się", SECTION, e.key)));
            continue;
        }
        // Wpis z błędem też jest znany, żeby jego wywołania nie dawały kolejnych błędów.
        let known = public.entry(e.key.clone()).or_default();
        let lib = match load(&e, at) {
            Ok(l) => l,
            Err(mut ds) => {
                diags.append(&mut ds);
                continue;
            }
        };
        let all: HashSet<String> = fns(&lib.proj).map(|(_, d)| d.name.clone()).collect();
        known.extend(fns(&lib.proj).filter(|(f, _)| !f.is_impl && f.module == lib.proj.name).map(|(_, d)| d.name.clone()));
        internal.extend(all.difference(known).map(|n| format!("{}.{}", e.key, n)));
        for f in &lib.proj.files {
            let mut f = f.clone();
            f.path = format!("{}/{}", lib.path, f.path);
            f.module = format!("{}.{}", e.key, f.module);
            for it in &mut f.items {
                if let Item::Fn(d) = it {
                    d.name = format!("{}.{}", e.key, d.name);
                    // Testy biblioteki uruchamia sowa test w jej katalogu.
                    d.examples.clear();
                    d.properties.clear();
                    d.order.clear();
                }
            }
            each_expr_file(&mut f, &mut |x| {
                let ExprKind::Call { name, .. } = &mut x.kind else { return };
                if all.contains(name) {
                    *name = format!("{}.{}", e.key, name);
                } else {
                    builtin.entry(name.clone()).or_insert_with(|| e.key.clone());
                }
            });
            p.lib_files.push(f);
        }
        p.libs.push(lib);
    }
    if !diags.is_empty() || public.is_empty() {
        return diags;
    }
    // Funkcja aplikacji o nazwie wbudowanej zasłania wbudowaną w całym programie, także w bibliotece.
    for (f, d) in fns(p) {
        if let Some(l) = builtin.get(&d.name) {
            let m = format!("{} zasłania funkcję wbudowaną, której używa biblioteka {}; zmień nazwę", d.name, l);
            diags.push(Diag::new(&f.path, d.line, m));
        }
    }
    let mut call = |file: &str, x: &mut Expr| {
        let (obj, name) = match &x.kind {
            ExprKind::Method { obj, name, .. } | ExprKind::Field { obj, name } => (obj, name),
            _ => return,
        };
        let ExprKind::Ident(lib) = &obj.kind else { return };
        let Some(known) = public.get(lib) else { return };
        let full = format!("{}.{}", lib, name);
        let msg = if internal.contains(&full) {
            Some(format!("{} jest wewnętrzna w bibliotece {}; publiczne są tylko funkcje z jej src/{}.sowa", name, lib, lib))
        } else if !known.contains(name) {
            let mut names: Vec<&str> = known.iter().map(|n| n.as_str()).collect();
            names.sort();
            Some(format!("biblioteka {} nie ma funkcji {} (ma: {})", lib, name, names.join(", ")))
        } else {
            match &x.kind {
                ExprKind::Method { targs, .. } if targs.is_empty() => None,
                ExprKind::Method { .. } => Some(format!("{} nie bierze typu w < >", full)),
                _ => Some(format!("{} to funkcja z biblioteki: wywołaj ją z argumentami w nawiasach", full)),
            }
        };
        match msg {
            Some(m) => diags.push(Diag::new(file, x.line, m)),
            None => {
                if let ExprKind::Method { args, .. } = &mut x.kind {
                    x.kind = ExprKind::Call { name: full, args: std::mem::take(args) };
                }
            }
        }
    };
    for f in &mut p.files {
        let path = f.path.clone();
        each_expr_file(f, &mut |x| call(&path, x));
    }
    for md in &mut p.docs {
        let path = format!("{}/{}", p.docs_dir, md.rel);
        for b in md.stmts.iter_mut().flatten() {
            each_expr(b, &mut |x| call(&path, x));
        }
    }
    diags.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    diags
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
