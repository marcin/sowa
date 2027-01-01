// Użycie zasobów w sowa review --base REF: co kod robi z siecią, plikami, bazą i pocztą, a czego nie robił.
//
// Adres i katalog ustala sowa.toml, więc kod nie połączy się z innym serwerem. Może jednak wysłać inne dane
// albo pod inną ścieżkę, także w funkcji z impl/, której człowiek nie czyta. Uprawnienia nie da się zapisać
// w rekordzie ani zwrócić z funkcji, więc wystarczy spojrzeć na funkcje, które mają je w parametrach: na
// wywołania metod zasobów, na wywołania funkcji, które zasób dostają, i na miejsca, w których zasób dostaje
// drugą nazwę (`kopia = ksef`; check tego zabrania, ale raport powstaje też dla kodu z błędem). To pełna
// lista, a nie próba.

use crate::runtime::{pl, tr};
use crate::ast::*;
use crate::env::{CAP_METHODS, Env};
use crate::graph::{self, reach};
use crate::review::first_field;
use crate::toml::Entry;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

// Zasoby, przez które program sięga poza siebie, od tych, które wysyłają. Zegar, losowość, terminal i okno
// nie wynoszą danych ani nic trwale nie zmieniają.
const WATCHED: [&str; 8] = ["Http", "Tcp", "Mailer", "Server", "ExecutableFiles", "Files", "Db", "DbRead"];

const LINE: usize = 160;

type Graph = BTreeMap<String, graph::Node>;

struct Use {
    func: String,
    at: String,
    // Miejsce w WATCHED i parametry, z których może pochodzić zasób: kilka, gdy ma w kodzie drugą nazwę.
    cap: usize,
    params: Vec<(usize, String)>,
    // Metoda albo funkcja, która dostaje zasób.
    callee: String,
    text: String,
}

fn cap_of(t: &TypeExpr) -> Option<usize> {
    let TypeExpr::Name { name, .. } = t else { return None };
    WATCHED.iter().position(|c| c == name)
}

// Parametry funkcji, które są obserwowanymi zasobami.
fn caps(d: &FnDecl) -> HashMap<String, usize> {
    d.params.iter().filter_map(|p| Some((p.name.clone(), cap_of(&p.ty)?))).collect()
}

// `db.transaction(tx => …)`: tx to ta sama baza.
fn transactions(body: &mut [Stmt]) -> Vec<String> {
    let mut out = vec![];
    each_expr(body, &mut |e| {
        if let ExprKind::Method { name, args, .. } = &e.kind
            && name == "transaction"
            && let Some(ExprKind::Lambda { param, .. }) = args.first().map(|a| &a.value.kind)
        {
            out.push(param.clone());
        }
    });
    out
}

// Wszystkie nazwy, pod którymi funkcja ma bazę.
pub fn databases(d: &FnDecl, body: &mut [Stmt]) -> HashSet<String> {
    let own = caps(d).into_iter().filter(|(_, c)| matches!(WATCHED[*c], "Db" | "DbRead")).map(|(n, _)| n);
    let own: HashSet<String> = own.collect();
    if own.is_empty() { own } else { own.into_iter().chain(transactions(body)).collect() }
}

fn methods(cap: usize) -> &'static [&'static str] {
    CAP_METHODS.iter().find(|(c, _)| *c == WATCHED[cap]).unwrap().1
}

fn uses(env: &Env) -> Vec<Use> {
    let mut out = vec![];
    for (func, i) in &env.fns {
        let Some((d, f)) = i.imp else { continue };
        let mut caps = caps(d);
        let mut body = d.body.clone().unwrap_or_default();
        if caps.is_empty() {
            continue;
        }
        let db = WATCHED.iter().position(|c| *c == "Db").unwrap();
        caps.extend(transactions(&mut body).into_iter().map(|tx| (tx, db)));
        let known = |e: &Expr| if let ExprKind::Ident(n) = &e.kind { Some(n.clone()) } else { None };
        let cap = |e: &Expr| known(e).and_then(|n| Some((*caps.get(&n)?, n)));
        // Metody mają tylko listy i uprawnienia, więc `x.post(…)` to zasób, także gdy x to jego druga nazwa.
        let by_method = |obj: &Expr, name: &str| {
            let own = known(obj).is_some_and(|n| d.params.iter().any(|p| p.name == n));
            let mut all: Vec<_> = caps
                .iter()
                .filter(|(_, c)| methods(**c).contains(&name))
                .map(|(n, c)| (*c, n.clone()))
                .collect();
            all.sort();
            if own { vec![] } else { all }
        };
        let mut add = |line: usize, params: Vec<(usize, String)>, callee: &str, text: String| {
            let Some(cap) = params.iter().map(|p| p.0).min() else { return };
            let at = format!("{}:{}", f.path, line);
            out.push(Use {
                func: func.clone(),
                at,
                cap,
                params,
                callee: callee.into(),
                text,
            });
        };
        // Miejsca, w których stoi sam zasób, i te z nich, które opisuje już wywołanie.
        let (mut places, mut seen) = (vec![], vec![]);
        each_expr(&mut body, &mut |e| match &e.kind {
            ExprKind::Ident(_) => places.extend(cap(e).map(|c| (e.line, c))),
            ExprKind::Method { obj, name, args, .. } => {
                seen.extend(cap(obj).map(|c| (obj.line, c)));
                // Wywołania w środku serve i transaction są na liście osobno.
                let lambda = args.iter().any(|a| matches!(a.value.kind, ExprKind::Lambda { .. }));
                if !lambda {
                    add(e.line, cap(obj).map_or_else(|| by_method(obj, name), |c| vec![c]), name, e.to_string());
                }
            }
            ExprKind::Call { name, args } => {
                let found: Vec<_> = args.iter().filter_map(|a| Some((a.value.line, cap(&a.value)?))).collect();
                add(e.line, found.iter().map(|(_, c)| c.clone()).collect(), name, e.to_string());
                seen.extend(found);
            }
            _ => {}
        });
        for s in seen {
            places.iter().position(|p| *p == s).map(|i| places.remove(i));
        }
        places.sort();
        places.dedup();
        for (line, c) in places {
            let text = t!("{} gets a second name in the code", "{} dostaje w kodzie drugą nazwę", c.1);
            add(line, vec![c], "", text);
        }
    }
    out
}

// Zasoby z sowa.toml, na które wskazują parametry. Gdy nazwa parametru nic nie mówi, wszystkie tego typu.
fn resource(u: &Use, res: &[Entry]) -> String {
    let show = |e: &Entry| first_field(&e.value).map_or(e.key.clone(), |v| format!("{}: {}", e.key, v));
    let mut out: Vec<String> = vec![];
    for (cap, param) in &u.params {
        let ty = if WATCHED[*cap] == "DbRead" { "Db" } else { WATCHED[*cap] };
        let all: Vec<&Entry> = res.iter().filter(|e| e.value.str("type") == Some(ty)).collect();
        match all.iter().find(|e| e.key == *param) {
            Some(e) => out.push(show(e)),
            None if all.is_empty() => out.push(ty.into()),
            None => out.extend(all.into_iter().map(show)),
        }
    }
    let mut once = HashSet::new();
    out.retain(|x| once.insert(x.clone()));
    out.join(", ")
}

fn cut(s: &str) -> String {
    if s.chars().count() <= LINE {
        s.into()
    } else {
        s.chars().take(LINE - 1).collect::<String>() + "…"
    }
}

// Część raportu o zasobach albo nic, gdy kod się nie zmienił albo program nie sięga poza siebie.
pub fn text((oenv, og): (&Env, &Graph), (nenv, ng): (&Env, &Graph), changed: &BTreeSet<&str>, res: &[Entry]) -> String {
    let (mut gone, mut fresh) = (uses(oenv), uses(nenv));
    if changed.is_empty() || (gone.is_empty() && fresh.is_empty()) {
        return String::new();
    }
    // To samo wywołanie w innym miejscu to nie jest nowe użycie. Najpierw pary z tej samej funkcji.
    for same_fn in [true, false] {
        fresh.retain(|n| {
            let same = |o: &Use| o.cap == n.cap && o.text == n.text && (!same_fn || o.func == n.func);
            gone.iter().position(same).map(|i| gone.remove(i)).is_none()
        });
    }
    fresh.sort_by_key(|u| u.cap);
    let mut lines = vec![];
    for u in &fresh {
        let old = gone
            .iter()
            .position(|o| (&o.func, &o.callee, o.cap) == (&u.func, &u.callee, u.cap))
            .map(|i| gone.remove(i));
        let what = if old.is_some() { tr("changed", "zmienione") } else { tr("new    ", "nowe     ") };
        lines.push(format!("  {}  {}  {}  ({})\n", what, u.func, u.at, resource(u, res)));
        match old {
            Some(o) => lines.push(t!("        was: {}\n        now: {}\n", "        było: {}\n        jest: {}\n", cut(&o.text), cut(&u.text))),
            None => lines.push(format!("        {}\n", cut(&u.text))),
        }
    }
    for u in &gone {
        lines.push(t!("  deleted  {}  {}\n        {}\n", "  usunięte   {}  {}\n        {}\n", u.func, u.at, cut(&u.text)));
    }

    // Wywołanie jest to samo, ale ścieżkę albo dane liczy już inny kod. Droga przez funkcję, która sama ma
    // zasób, się nie liczy, bo ta funkcja jest sprawdzana osobno.
    let owners: HashSet<&str> = nenv
        .fns
        .iter()
        .filter(|(_, i)| i.imp.is_some_and(|(d, _)| !caps(d).is_empty()))
        .map(|(n, _)| n.as_str())
        .collect();
    let listed: HashSet<&str> = fresh.iter().chain(&gone).map(|u| u.func.as_str()).collect();
    let mut indirect = vec![];
    for (n, x) in ng.iter().filter(|(n, _)| owners.contains(n.as_str()) && !listed.contains(n.as_str())) {
        let others = owners.iter().filter(|o| *o != n).copied().collect();
        let why = reach(n, [og, ng], changed, &others);
        if !why.is_empty() {
            let via: Vec<&str> = why.into_iter().filter(|w| w != n).collect();
            let via = if via.is_empty() {
                String::new()
            } else {
                t!(", through: {}", ", przez: {}", via.join(", "))
            };
            indirect.push(format!("        {}  {}{}\n", n, x.at, via));
        }
    }

    let count = fresh.len() + gone.len();
    let mut o = match count {
        0 => tr("\nResource use (network, files, database, mail): the same calls\n", "\nUżycie zasobów (sieć, pliki, baza, poczta): te same wywołania\n").into(),
        n => t!(
            "\nResource use (network, files, database, mail): {}\n\n", "\nUżycie zasobów (sieć, pliki, baza, poczta): {}\n\n",
            crate::plural(n, ["change", "changes"], ["zmiana", "zmiany", "zmian"])
        ),
    };
    o.extend(lines);
    if !indirect.is_empty() {
        o.push_str(tr("\n      the calls are the same, but code that their data may depend on has changed:\n",
            "\n      wywołania te same, ale zmienił się kod, od którego mogą zależeć ich dane:\n"));
        o.extend(indirect);
    }
    o
}
