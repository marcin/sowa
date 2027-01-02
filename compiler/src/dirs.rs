// Katalogi w src/: nazwa w kodzie to ścieżka do pliku. Funkcja find z src/billing/invoice.sowa stoi w reszcie
// programu jako billing.invoice.find, a z src/billing/old/invoice.sowa jako billing.old.invoice.find. Typ, który
// nazywa się jak plik, go nie powtarza: Invoice z tego samego pliku to billing.Invoice. Dłuższe
// billing.invoice.Invoice znaczy to samo.
//
// Działa jak nazwa biblioteki, tylko bez wpisu w sowa.toml: zaraz po wczytaniu definicje z katalogu
// dostają nazwę z kropką, a check i generatory kodu widzą zwykłe funkcje i typy. Bez przedrostka pisze się
// nazwy z własnego pliku i z plików, które leżą wprost w src/.

use crate::runtime::{pl, tr};
use crate::ast::*;
use crate::env::Env;
use crate::library::{self, Names};
use crate::project::Project;
use std::collections::BTreeMap;

// Co stoi w kodzie przed nazwą z pliku: `billing.invoice`. None, gdy plik leży wprost w src/ albo impl/.
pub fn of(f: &SourceFile) -> Option<String> {
    f.module.contains('/').then(|| f.module.replace('/', "."))
}

// Nazwa z pliku tak, jak widzi ją reszta programu.
pub fn full(f: &SourceFile, name: &str) -> String {
    of(f).map_or_else(|| name.to_string(), |place| joined(&place, name))
}

// Nazwa z pliku `place`, np. `billing.invoice`. Bez powtórzenia, gdy typ nazywa się jak ten plik.
pub fn joined(place: &str, name: &str) -> String {
    match place.rsplit_once('.') {
        Some((dir, file)) if is_main(file, name) => format!("{}.{}", dir, name),
        _ => format!("{}.{}", place, name),
    }
}

// Cała nazwa bez powtórzenia: `billing.invoice.Invoice` to `billing.Invoice`.
pub fn short(name: &str) -> String {
    name.rsplit_once('.').map_or_else(|| name.to_string(), |(place, n)| joined(place, n))
}

// Czy typ albo wariant nazywa się jak plik: InvoiceLine i invoice_line.
fn is_main(file: &str, name: &str) -> bool {
    name.starts_with(char::is_uppercase) && name.to_lowercase() == file.replace('_', "")
}

// Podpowiedź do nieznanej nazwy, gdy jest ona w którymś katalogu albo bibliotece, także gdy brakuje `rust.` lub
// stoi ono niepotrzebnie.
pub fn hint<'a>(name: &str, known: impl Iterator<Item = &'a String>) -> String {
    let rust = |long: &str, short: &str| long.strip_prefix("rust.") == Some(short);
    let fits = |k: &&String| k.rsplit_once('.').is_some_and(|(_, n)| n == name) || rust(k, name) || rust(name, k);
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
    let mut bad: Vec<&str> = vec![];
    for f in &p.files {
        let root = match (f.is_test, f.is_impl) {
            (true, _) => &p.tests_dir,
            (_, true) => &p.impl_dir,
            _ => &p.src_dir,
        };
        // Także katalogi wyżej: src/orders/old/total.sowa zajmuje nazwę orders, choćby nic innego tam nie było.
        for (i, _) in f.module.match_indices('/') {
            let d = &f.module[..i];
            if dirs.iter().any(|x| x == d) {
                continue;
            }
            let name = d.rsplit('/').next().unwrap();
            if !library::good_name(name) {
                let m = t!("directory name {} must use only lowercase letters a-z, digits and _, because it stands before a dot in the code",
                    "nazwa katalogu {} musi składać się z małych liter a-z, cyfr i _, bo stoi w kodzie przed kropką", quote(name));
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
        // Plik wprost w src/ nie wchodzi do nazwy, więc może nazywać się dowolnie. W src/ i impl/ to ta sama nazwa.
        let name = f.module.rsplit_once('/').map(|(_, n)| n).filter(|n| !library::good_name(n) && !bad.contains(&&f.module[..]));
        if let Some(name) = name {
            bad.push(&f.module);
            let m = t!("file name {} must use only lowercase letters a-z, digits and _, because it stands before a dot in the code",
                "nazwa pliku {} musi składać się z małych liter a-z, cyfr i _, bo stoi w kodzie przed kropką", quote(name));
            diags.push(Diag::new(&f.path, 0, m));
        }
    }
    let dirs: Vec<String> = dirs.iter().map(|d| d.replace('/', ".")).collect();
    for md in &mut p.docs {
        // `{orders.total}` to odnośnik tylko wtedy, gdy jest katalog orders.
        md.refs.retain(|(n, _)| n.split_once('.').is_none_or(|(d, _)| dirs.iter().any(|x| x == d)));
    }
    if !diags.is_empty() || dirs.is_empty() {
        return diags;
    }

    let root = Names::of_files(p.files.iter().filter(|f| !f.module.contains('/')), &|f| !f.is_impl);
    // `type Client = crm.Client` wprost w src/ to nie druga definicja, tylko krótka nazwa typu z crm.
    let targets = crate::short::targets(&p.files, &|f, t, to| (full(f, &t.name), short(to)));
    let same = |name: &str, full: &String| targets.get(name).is_some_and(|to| to == targets.get(full).unwrap_or(full));
    let mut places: BTreeMap<String, Vec<&SourceFile>> = BTreeMap::new();
    for f in &p.files {
        if let Some(place) = of(f) {
            places.entry(place).or_default().push(f);
        }
    }
    // Nazwy z jednego pliku: w nim samym stoją bez przedrostka.
    let mut own: BTreeMap<String, Names> = BTreeMap::new();
    for (place, files) in &places {
        let mut names = Names::of_files(files.iter().copied(), &|_| true);
        names.only_new_variants(&root, &|n| same(n, &joined(place, n)));
        names.dir = Some(files[0].path.clone());
        names.shorten(place);
        own.insert(place.clone(), names);
    }
    // To, co można napisać po nazwie pliku albo katalogu. W katalogu są typy, które nazywają się jak ich plik.
    let mut all = own.clone();
    for d in &dirs {
        all.entry(d.clone()).or_default().dir.get_or_insert_with(|| format!("{}/{}", p.src_dir, d.replace('.', "/")));
        if let Some((up, name)) = d.rsplit_once('.') {
            all.entry(up.to_string()).or_default().inside.insert(name.to_string());
        }
    }
    // Skrócona nazwa → plik, z którego jest.
    let mut short: BTreeMap<String, &str> = BTreeMap::new();
    for (place, names) in &own {
        let (dir, file) = place.rsplit_once('.').unwrap();
        let at = all.get_mut(dir).unwrap();
        at.inside.insert(file.to_string());
        for name in names.main() {
            let (path, line) = places[place].iter().find_map(|f| Some((&f.path[..], type_line(f, name)?))).unwrap();
            let full = format!("{}.{}", dir, name);
            if at.add_main(name, file, names) {
                short.insert(full, path);
                continue;
            }
            // Zajął ją drugi plik o podobnej nazwie (in_voice i invoice) albo plik o nazwie katalogu.
            let taken = short.get(&full).map_or_else(|| at.dir.clone().unwrap(), |p| p.to_string());
            diags.push(Diag::new(path, line, t!("{} is already in {}; use another name", "{} jest już w {}; zmień nazwę", full, taken)));
        }
    }
    // Krótką nazwę, która nie prowadzi do żadnego typu, zgłosi dopiero library::resolve albo short::attach.
    let broken = |name: &str| {
        targets.get(name).is_some_and(|to| {
            let (place, n) = to.rsplit_once('.').unwrap();
            let head = place.split('.').next().unwrap();
            let lib = head == library::RUST || p.toml.get(library::SECTION).is_some_and(|es| es.iter().any(|e| e.key == head));
            targets.contains_key(to) || !lib && all.get(place).is_none_or(|names| !names.has_type(n))
        })
    };
    let taken = |name: &str, full: &String| root.is_public(name) && !same(name, full) && !broken(name);
    for f in &p.files {
        let Some(d) = of(f) else { continue };
        let here = f.module.rsplit_once('/').unwrap().0;
        for it in &f.items {
            let (name, line) = match it {
                Item::Type(t) => (&t.name, t.line),
                Item::Fn(x) => (&x.name, x.line),
            };
            if taken(name, &full(f, name)) {
                let m = t!("{} is already directly in {}/, so in directory {} it needs another name", "{} jest już wprost w {}/, więc w katalogu {} musi nazywać się inaczej", name, p.src_dir, here);
                diags.push(Diag::new(&f.path, line, m));
            }
        }
        for (v, line) in variants(f) {
            if own[&d].variants.contains_key(v) && taken(v, &joined(&d, v)) {
                let m = t!("variant {} is already directly in {}/, so in directory {} it needs another name",
                    "wariant {} jest już wprost w {}/, więc w katalogu {} musi nazywać się inaczej", v, p.src_dir, here);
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
        // W tests/ może być plik, którego nie ma w src/, np. z samymi blokami `test`.
        if let Some((d, names)) = of(f).and_then(|d| own.get_key_value(&d)) {
            library::rename_all(f, d, names, &BTreeMap::new(), &mut BTreeMap::new());
        }
    }
    for md in &mut p.docs {
        for (name, _) in &mut md.refs {
            if let Some((place, n)) = name.rsplit_once('.').filter(|(d, _)| all.contains_key(*d)) {
                *name = all[place].full(place, n);
            }
        }
        let path = format!("{}/{}", p.docs_dir, md.rel);
        for b in md.stmts.iter_mut().flatten() {
            each_node(b, &mut |n| library::resolve(n, &path, &all, &mut diags));
        }
    }
    diags.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    p.dirs = dirs;
    diags
}

// Linia, w której plik definiuje typ albo wariant.
fn type_line(f: &SourceFile, name: &str) -> Option<usize> {
    let types = f.items.iter().filter_map(|it| if let Item::Type(t) = it { Some((t.name.as_str(), t.line)) } else { None });
    types.chain(variants(f)).find(|(n, _)| *n == name).map(|(_, line)| line)
}

// Człony unii z pliku, razem z typami.
fn variants(f: &SourceFile) -> impl Iterator<Item = (&str, usize)> {
    f.items.iter().filter_map(|it| if let Item::Type(TypeDecl { body: TypeBody::Rhs(ts), .. }) = it { Some(ts) } else { None }).flatten().filter_map(
        |t| if let TypeExpr::Name { name, line, .. } = t { Some((name.as_str(), *line)) } else { None },
    )
}
