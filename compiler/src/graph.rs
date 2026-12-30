// Graf wywołań i typów całego programu, z bibliotekami: kto czego używa i co się zmieniło między wersjami.
// Korzystają z niego zmienione wyniki (results.rs) i użycie zasobów (uses.rs) w sowa review.

use crate::ast::{Expr, ExprKind, FnDecl, Item, SourceFile, TypeBody, TypeExpr, each_node_file};
use crate::env::Env;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

// Kod funkcji albo typu bez pustych linii i linii z samym komentarzem.
fn slice(f: &SourceFile, line: usize) -> String {
    let lines = f.items.iter().map(|it| match it {
        Item::Type(t) => t.line,
        Item::Fn(d) => d.line,
    });
    let next = lines.filter(|l| *l > line).min().unwrap_or(usize::MAX);
    let own = f.text.lines().skip(line.saturating_sub(1)).take(next.saturating_sub(line.max(1)));
    own.map(str::trim_end)
        .filter(|l| !l.is_empty() && !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

// Funkcja albo typ: kod do porównania, miejsce i to, czego używa.
pub struct Node {
    pub text: String,
    pub at: String,
    pub uses: BTreeSet<String>,
}

pub fn nodes(env: &Env) -> BTreeMap<String, Node> {
    // Wariant należy do typu, w którym stoi, więc jego użycie to użycie tego typu.
    let mut owner: HashMap<&str, &str> = HashMap::new();
    for (name, (t, _)) in &env.types {
        if let TypeBody::Rhs(ts) = &t.body {
            let alts = ts
                .iter()
                .filter_map(|t| if let TypeExpr::Name { name, .. } = t { Some(name.as_str()) } else { None });
            owner.extend(alts.filter(|v| env.variants.contains_key(*v)).map(|v| (v, name.as_str())));
        }
    }
    let uses = |item: Item, path: &str| {
        let mut out = BTreeSet::new();
        let mut f = SourceFile::new(path, "", false);
        f.items.push(item);
        each_node_file(&mut f, &mut |n| {
            let name = match &n {
                crate::ast::Node::Expr(Expr {
                    kind: ExprKind::Call { name, .. } | ExprKind::Ident(name),
                    ..
                }) => name,
                crate::ast::Node::Type(TypeExpr::Name { name, .. }) => name,
                _ => return,
            };
            let name = owner.get(name.as_str()).copied().unwrap_or(name);
            if env.fns.contains_key(name) || env.types.contains_key(name) {
                out.insert(name.to_string());
            }
        });
        out
    };
    let mut all = BTreeMap::new();
    for (name, (t, f)) in &env.types {
        let uses = uses(Item::Type((*t).clone()), &f.path);
        all.insert(
            name.clone(),
            Node {
                text: slice(f, t.line),
                at: format!("{}:{}", f.path, t.line),
                uses,
            },
        );
    }
    for (name, i) in &env.fns {
        // Testy pod sygnaturą nie zmieniają wyniku.
        let bare = |d: &FnDecl| {
            Item::Fn(FnDecl {
                examples: vec![],
                properties: vec![],
                ..d.clone()
            })
        };
        let (d, f) = i.imp.or(i.spec).unwrap();
        let mut us = uses(bare(d), &f.path);
        us.extend(uses(bare(i.decl()), &f.path));
        let text = format!("{}\n{}", i.decl().signature(), i.imp.map(|(d, f)| slice(f, d.line)).unwrap_or_default());
        all.insert(
            name.clone(),
            Node {
                text,
                at: format!("{}:{}", f.path, d.line),
                uses: us,
            },
        );
    }
    all
}

// Zmienione funkcje i typy, do których sięga `from`, z pominięciem drogi przez `avoid`.
pub fn reach<'a>(from: &'a str, graph: [&'a BTreeMap<String, Node>; 2], changed: &BTreeSet<&'a str>, avoid: &HashSet<&str>) -> Vec<&'a str> {
    let mut seen = HashSet::from([from]);
    let mut next = vec![from];
    while let Some(n) = next.pop() {
        for u in graph.iter().filter_map(|g| g.get(n)).flat_map(|n| &n.uses) {
            if !avoid.contains(u.as_str()) && seen.insert(u) {
                next.push(u);
            }
        }
    }
    changed.iter().filter(|c| seen.contains(*c)).copied().collect()
}

// Funkcje i typy, których kod jest inny, nowy albo usunięty.
pub fn changed<'a>(old: &'a BTreeMap<String, Node>, new: &'a BTreeMap<String, Node>) -> BTreeSet<&'a str> {
    let text = |g: &'a BTreeMap<String, Node>, n: &str| g.get(n).map(|x| &x.text);
    old.keys()
        .chain(new.keys())
        .filter(|n| text(old, n) != text(new, n))
        .map(String::as_str)
        .collect()
}
