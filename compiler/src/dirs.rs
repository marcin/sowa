// Katalogi w src/: nazwa z pliku src/orders/total.sowa stoi w reszcie programu jako orders.total.
//
// Działa jak nazwa biblioteki, tylko bez wpisu w sowa.toml: zaraz po wczytaniu definicje z katalogu
// dostają nazwę z kropką, a check i generatory kodu widzą zwykłe funkcje i typy. Bez przedrostka pisze się
// nazwy z własnego katalogu i z plików, które leżą wprost w src/.

use crate::runtime::{pl, tr};
use crate::ast::*;
use crate::env::Env;
use crate::library::{self, Names};
use crate::project::Project;
use std::collections::BTreeMap;

// Katalog, w którym leży plik; None, gdy leży wprost w src/ albo impl/.
pub fn of(f: &SourceFile) -> Option<&str> {
    f.module.split_once('/').map(|(d, _)| d)
}

// Nazwa z pliku tak, jak widzi ją reszta programu.
pub fn full(f: &SourceFile, name: &str) -> String {
    of(f).map_or_else(|| name.to_string(), |d| format!("{}.{}", d, name))
}

// Podpowiedź do nieznanej nazwy, gdy jest ona w którymś katalogu albo bibliotece, także gdy brakuje `rust.` lub
// stoi ono niepotrzebnie.
pub fn hint<'a>(name: &str, known: impl Iterator<Item = &'a String>) -> String {
    let rust = |long: &str, short: &str| long.strip_prefix("rust.") == Some(short);
    let fits = |k: &&String| library::split(k).is_some_and(|(_, n)| n == name) || rust(k, name) || rust(name, k);
    let mut all: Vec<&str> = known.filter(fits).map(|k| k.as_str()).collect();
    all.sort_unstable();
    all.dedup();
    if all.is_empty() { String::new() } else { t!("; found {}", "; jest {}", all.join(tr(" and ", " i "))) }
}

// To samo dla nieznanego typu. Poczta była wbudowana do Sowy 0.3.1.
pub fn type_hint(env: &Env, name: &str) -> String {
    if name == "Mailer" {
        return tr("; mail is sent by a library: sowa add https://github.com/sowalang/mailer", "; pocztę wysyła biblioteka: sowa add https://github.com/sowalang/mailer").into();
    }
    hint(name, env.types.keys().chain(env.variants.keys()))
}

pub fn attach(p: &mut Project) -> Vec<Diag> {
    let mut diags = vec![];
    let mut dirs: Vec<String> = vec![];
    for f in &p.files {
        let Some(d) = of(f) else { continue };
        let root = match (f.is_test, f.is_impl) {
            (true, _) => &p.tests_dir,
            (_, true) => &p.impl_dir,
            _ => &p.src_dir,
        };
        if f.module.matches('/').count() > 1 {
            // Ten sam plik jest też wśród testów, niżej.
            if f.is_test {
                continue;
            }
            let m = t!("{}/ has only one level of directories; move the file to {}/{}/", "w {}/ jest tylko jeden poziom katalogów; przenieś plik do {}/{}/", root, root, d);
            diags.push(Diag::new(&f.path, 0, m));
        } else if !dirs.iter().any(|x| x == d) {
            if !library::good_name(d) {
                let m = t!("directory name {} must use only lowercase letters a-z, digits and _, because it stands before a dot in the code",
                    "nazwa katalogu {} musi składać się z małych liter a-z, cyfr i _, bo stoi w kodzie przed kropką", quote(d));
                diags.push(Diag::new(&f.path, 0, m));
            }
            if d == library::RUST && library::any_rust(p) {
                let m = t!("directory {}/{} needs another name, because {}. in the code stands before Rust libraries",
                    "katalog {}/{} musi nazywać się inaczej, bo w kodzie {}. stoi przed bibliotekami w Ruście", root, d, d);
                diags.push(Diag::new(&f.path, 0, m));
            }
            if let Some(e) = p.toml.get(library::SECTION).and_then(|es| es.iter().find(|e| e.key == d && !library::is_rust(e))) {
                let m = t!("{} is also the directory {}/{}; give the library another name: {}", "{} to także katalog {}/{}; nazwij bibliotekę inaczej: {}", d, root, d, library::renamed(p, e));
                diags.push(Diag::new("sowa.toml", e.line, m));
            }
            dirs.push(d.to_string());
        }
    }
    for f in &p.tests {
        if f.module.matches('/').count() > 1 {
            let m = t!("{}/ has only one level of directories, like {}/", "w {}/ jest tylko jeden poziom katalogów, tak jak w {}/", p.tests_dir, p.src_dir);
            diags.push(Diag::new(&f.path, 0, m));
        }
    }
    for md in &mut p.docs {
        // `{orders.total}` to odnośnik tylko wtedy, gdy jest katalog orders.
        md.refs.retain(|(n, _)| n.split_once('.').is_none_or(|(d, _)| dirs.iter().any(|x| x == d)));
    }
    if !diags.is_empty() || dirs.is_empty() {
        return diags;
    }

    let root = Names::of_files(p.files.iter().filter(|f| of(f).is_none()), &|f| !f.is_impl);
    let mut all: BTreeMap<String, Names> = BTreeMap::new();
    for d in &dirs {
        // Typy z src/ są potrzebne, żeby odróżnić je w unii od nowych wariantów.
        let own = |f: &&SourceFile| of(f) == Some(d);
        let mut names = Names::of_files(p.files.iter().filter(own).chain(p.files.iter().filter(|f| of(f).is_none())), &|_| true);
        let defined = Names::of_files(p.files.iter().filter(own), &|_| true);
        names.keep(&defined, &root);
        names.dir = Some(format!("{}/{}", p.src_dir, d));
        all.insert(d.clone(), names);
    }
    for f in &p.files {
        let Some(d) = of(f) else { continue };
        for it in &f.items {
            let (name, line) = match it {
                Item::Type(t) => (&t.name, t.line),
                Item::Fn(x) => (&x.name, x.line),
            };
            if root.is_public(name) {
                let m = t!("{} is already directly in {}/, so in directory {} it needs another name", "{} jest już wprost w {}/, więc w katalogu {} musi nazywać się inaczej", name, p.src_dir, d);
                diags.push(Diag::new(&f.path, line, m));
            }
        }
        for (v, line) in variants(f) {
            if root.is_public(v) && all[d].variants.contains_key(v) {
                let m = t!("variant {} is already directly in {}/, so in directory {} it needs another name",
                    "wariant {} jest już wprost w {}/, więc w katalogu {} musi nazywać się inaczej", v, p.src_dir, d);
                diags.push(Diag::new(&f.path, line, m));
            }
        }
    }
    if !diags.is_empty() {
        return diags;
    }

    for f in p.files.iter_mut().chain(&mut p.tests) {
        library::foreign_variants(f, &all, &mut diags);
        let path = f.path.clone();
        each_node_file(f, &mut |n| library::resolve(n, &path, &all, &mut diags));
        // W tests/ może być katalog, którego nie ma w src/, np. z samymi blokami `test`.
        if let Some(d) = of(f).map(str::to_string).filter(|d| all.contains_key(d)) {
            library::rename_all(f, &d, &all[&d], &BTreeMap::new(), &mut BTreeMap::new());
        }
    }
    for md in &mut p.docs {
        let path = format!("{}/{}", p.docs_dir, md.rel);
        for b in md.stmts.iter_mut().flatten() {
            each_node(b, &mut |n| library::resolve(n, &path, &all, &mut diags));
        }
    }
    diags.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    p.dirs = dirs;
    diags
}

// Człony unii z pliku, razem z typami.
fn variants(f: &SourceFile) -> impl Iterator<Item = (&str, usize)> {
    f.items.iter().filter_map(|it| if let Item::Type(TypeDecl { body: TypeBody::Rhs(ts), .. }) = it { Some(ts) } else { None }).flatten().filter_map(
        |t| if let TypeExpr::Name { name, line, .. } = t { Some((name.as_str(), *line)) } else { None },
    )
}
