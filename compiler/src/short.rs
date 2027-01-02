// Krótkie nazwy: po `type Form = soweb.Form` w src/ można pisać `Form` zamiast `soweb.Form`, także w
// `Form(fields: …)` i we wzorcu. To druga nazwa tego samego typu albo wariantu, a nie nowy typ. Dlatego zaraz po
// podpięciu katalogów i bibliotek zostaje z nich jedna, a check i generatory kodu drugiej już nie widzą.
//
// Gdzie krótka nazwa obowiązuje, mówi plik, w którym stoi, jak przy każdym typie: wprost w src/ w całym programie,
// a w pliku z katalogu w tym pliku.
//
// Zostaje pełna nazwa, a w bibliotece ta z jej publicznego pliku: po `type Form = forms.Form` w src/soweb.sowa typ
// z katalogu forms nazywa się Form, czyli dla aplikacji soweb.Form. Przeniesienie go do innego katalogu niczego więc
// nie zmienia ani w aplikacji, ani w sowa review.

use crate::runtime::pl;
use crate::ast::*;
use crate::env::Env;
use crate::library;
use crate::project::Project;
use std::collections::BTreeMap;

// Krótkie nazwy z plików, każda z typem, który na końcu znaczy: `type A = x.B` przy `type B = lib.C` to lib.C.
pub fn targets(files: &[SourceFile], of: &dyn Fn(&SourceFile, &TypeDecl, &str) -> (String, String)) -> BTreeMap<String, String> {
    let mut direct: BTreeMap<String, String> = BTreeMap::new();
    for f in files {
        for it in &f.items {
            let Item::Type(t) = it else { continue };
            if let Some((name, to)) = t.target().map(|to| of(f, t, to)) {
                direct.entry(name).or_insert(to);
            }
        }
    }
    let mut out = BTreeMap::new();
    for (name, to) in &direct {
        let mut last = to;
        // W kółku nie ma żadnego typu. Zostaje w nim krótka nazwa, więc attach zgłosi nieznany typ.
        for _ in 0..direct.len() {
            let Some(next) = direct.get(last) else { break };
            last = next;
        }
        out.insert(name.clone(), last.clone());
    }
    out
}

pub fn attach(p: &mut Project) -> Vec<Diag> {
    let mut all = targets(&p.files, &|_, t, to| (t.name.clone(), to.to_string()));
    if all.is_empty() {
        return vec![];
    }
    let env = Env::of(p);
    // Powtórzoną nazwę i nazwę typu wbudowanego zgłosi Env.
    all.retain(|n, _| env.short.contains_key(n));
    let mut diags = vec![];
    for (name, to) in &all {
        if !env.is_type(to) && !env.variants.contains_key(to) {
            let (t, f) = env.short[name];
            let to = t.target().unwrap();
            diags.push(Diag::new(&f.path, t.line, t!("unknown type {}{}", "nieznany typ {}{}", to, crate::dirs::type_hint(&env, to))));
        }
    }
    // Człon unii, który nie jest typem, definiuje nowy wariant, więc nie może nim być cudzy.
    for f in &p.files {
        for it in &f.items {
            let Item::Type(TypeDecl { short: false, body: TypeBody::Rhs(terms), .. }) = it else { continue };
            for t in terms {
                let TypeExpr::Name { name, line, .. } = t else { continue };
                let Some(ty) = all.get(name).filter(|to| !env.is_type(to)).and_then(|to| env.owner(to)) else { continue };
                diags.push(Diag::new(&f.path, *line, library::foreign_variant(name, ty)));
            }
        }
    }
    if !diags.is_empty() {
        diags.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
        return diags;
    }
    let public = published(p, &env, &all);
    // Nazwa z kodu → ta, która zostaje, i czy to wariant.
    let mut names: BTreeMap<String, (String, bool)> = BTreeMap::new();
    for (name, to) in all.iter().chain(&public) {
        let full = all.get(name).unwrap_or(name);
        names.insert(name.clone(), (public.get(to).unwrap_or(to).clone(), !env.is_type(full)));
    }
    // `place` to plik z katalogu, w którym stoi kod, np. `billing.invoice`.
    let change = |place: Option<String>| {
        let names = &names;
        move |n: Node| match n {
            Node::Type(TypeExpr::Name { name, .. }) | Node::Pat(Pat::Name { name, .. }, _) | Node::Expr(Expr { kind: ExprKind::Call { name, .. }, .. }) => {
                if let Some((to, _)) = names.get(name) {
                    *name = to.clone();
                }
            }
            // Typ nie jest wartością, więc to może być zmienna o tej samej nazwie. Krótka nazwa z pliku w katalogu
            // stoi bez przedrostka: dirs.rs dały go typom, wzorcom i wywołaniom, a wartości tylko wtedy, gdy plik
            // sam definiuje ten wariant.
            Node::Expr(Expr { kind: ExprKind::Ident(name), .. }) => {
                let here = || place.as_deref().and_then(|place| names.get(&crate::dirs::joined(place, name)));
                if let Some((to, true)) = names.get(name).or_else(here) {
                    *name = to.clone();
                }
            }
            _ => {}
        }
    };
    for f in p.files.iter_mut().chain(&mut p.tests) {
        each_node_file(f, &mut change(crate::dirs::of(f)));
        for it in &mut f.items {
            if let Item::Type(t) = it {
                t.name = public.get(&t.name).unwrap_or(&t.name).clone();
            }
        }
    }
    for md in &mut p.docs {
        let change = &mut change(None);
        md.stmts.iter_mut().flatten().for_each(|b| each_node(b, change));
        for (name, _) in &mut md.refs {
            if let Some((to, _)) = names.get(name) {
                *name = to.clone();
            }
        }
    }
    p.public = public;
    diags
}

// Linia kodu z pełnymi nazwami zamiast krótkich. Po niej sowa review porównuje testy w kilku liniach, bo zamiana
// soweb.Form na Form niczego w teście nie zmienia. Tekstów w cudzysłowie nie rusza.
pub fn spelled(p: &Project, env: &Env, f: &SourceFile, line: &str) -> String {
    let full = |word: &str| -> Option<String> {
        if !word.rsplit('.').next()?.starts_with(char::is_uppercase) {
            return None;
        }
        let found = env.short.get(&crate::dirs::full(f, word)).or_else(|| env.short.get(word));
        found.and_then(|(t, _)| t.target()).or_else(|| p.public.get(&crate::dirs::short(word)).map(|n| n.as_str())).map(str::to_string)
    };
    let in_word = |c: char| c.is_alphanumeric() || c == '_' || c == '.';
    let (mut out, mut rest, mut quoted) = (String::new(), line, false);
    while let Some(c) = rest.chars().next() {
        let n = match c {
            '\\' if quoted => rest.chars().take(2).map(char::len_utf8).sum(),
            _ if !quoted && in_word(c) => rest.find(|c| !in_word(c)).unwrap_or(rest.len()),
            _ => c.len_utf8(),
        };
        quoted ^= c == '"';
        let (word, tail) = rest.split_at(n);
        match full(word).filter(|_| !quoted) {
            Some(name) => out.push_str(&name),
            None => out.push_str(word),
        }
        rest = tail;
    }
    out
}

// Typy i warianty z katalogów biblioteki, które mają nazwę w jej publicznym pliku: forms.Form → Form. Gdy mają dwie,
// zostaje pierwsza.
fn published(p: &Project, env: &Env, all: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if !library::is_library(p) {
        return out;
    }
    let own = |to: &String| env.types.get(to).or_else(|| env.types.get(env.owner(to)?)).is_some_and(|(_, f)| !f.is_lib);
    for it in p.files.iter().filter(|f| library::is_public(p, f)).flat_map(|f| &f.items) {
        let Item::Type(t) = it else { continue };
        if let Some(to) = all.get(&t.name).filter(|to| t.short && own(to)) {
            out.entry(to.clone()).or_insert(t.name.clone());
        }
    }
    out
}
