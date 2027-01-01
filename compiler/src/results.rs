// Zmienione wyniki w sowa review --base REF: te same dane w starej i w nowej wersji funkcji.
//
// Kodu z impl/ człowiek nie czyta, więc zmiana w nim może zmienić wynik, którego żaden test nie sprawdza.
// Dlatego dla funkcji ze specyfikacji, do których sięga zmiana, raport uruchamia obie wersje i pokazuje dane,
// przy których wynik jest inny. O tym, co pokazać, decyduje graf wywołań i typów, a nie miejsce, w którym
// agent położył kod. Dane i wywołanie daje proces potomny z ask.rs: uprawnienia to tylko zasoby testowe,
// które niczego nie zapisują poza programem.
//
// To losowe dane, a nie dowód: brak różnicy nie znaczy, że wyniki są takie same.

use crate::runtime::{pl, tr};
use crate::ask::{self, Case, Cases, Part};
use crate::ast::FnDecl;
use crate::env::Env;
use crate::graph::{Node, reach};
use crate::mutate::parallel;
use crate::plural;
use crate::project::Project;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::time::{Duration, Instant};

// Tyle funkcji raport opisuje z danymi, a resztę wymienia z nazwy.
const SHOWN: usize = 5;
// Po tym czasie kolejne funkcje już nie ruszają.
const TIME: Duration = Duration::from_secs(20);
const LINE: usize = 160;
const VALUE: usize = 80;

// Miejsce w wyniku, które się różni: najgłębsze pole rekordu, a z kilku to z najkrótszą wartością.
fn field<'a>(old: &'a BTreeMap<String, Part>, new: &'a BTreeMap<String, Part>) -> Option<(&'a str, &'a Part, &'a Part)> {
    let diff: Vec<_> = old
        .iter()
        .filter_map(|(p, a)| Some((p.as_str(), a, new.get(p)?)))
        .filter(|(_, a, b)| a.id != b.id)
        .collect();
    let inner = |p: &str| {
        diff.iter()
            .any(|(q, ..)| q.len() > p.len() && q.starts_with(p) && q[p.len()..].starts_with('.'))
    };
    diff.iter()
        .filter(|(p, ..)| !inner(p))
        .min_by_key(|(_, a, b)| a.shown.len() + b.shown.len())
        .copied()
}

pub fn cut(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.into()
    } else {
        s.chars().take(n - 1).collect::<String>() + "…"
    }
}

// Dwie wartości skrócone tak, żeby było widać miejsce, w którym się różnią.
fn window(a: &str, b: &str) -> (String, String) {
    let same = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
    if a.chars().count().max(b.chars().count()) <= VALUE || same < VALUE / 2 {
        return (cut(a, VALUE), cut(b, VALUE));
    }
    let from = same - VALUE / 4;
    let part = |s: &str| format!("…{}", cut(&s.chars().skip(from).collect::<String>(), VALUE));
    (part(a), part(b))
}

struct Diff {
    name: String,
    // Ile danych dało inny wynik i ile porównano.
    count: usize,
    of: usize,
    // Dane, wywołanie, stary i nowy wynik.
    lines: Vec<String>,
    call: String,
    was: String,
    is: String,
    // Funkcja zaczęła się kończyć błędem programu.
    crash: bool,
}

enum Outcome {
    Same(usize),
    Differs(Diff),
    Unknown,
}

fn compare(name: &str, old: &Cases, new: &Cases) -> Outcome {
    // Inne dane mimo tego samego ziarna: zmieniła się funkcja albo typ, z których powstają.
    let pairs: Vec<(&Case, &Case)> = old
        .iter()
        .filter_map(|(k, a)| Some((a, new.get(k)?)))
        .filter(|(a, b)| a.args == b.args)
        .collect();
    if pairs.is_empty() {
        return Outcome::Unknown;
    }
    let differ = |a: &Case, b: &Case| match (&a.out, &b.out) {
        (Ok(a), Ok(b)) => a[""].id != b[""].id,
        // Inny opis tego samego błędu to nie jest inny wynik.
        (Err(_), Err(_)) => false,
        _ => true,
    };
    let diffs: Vec<_> = pairs.iter().filter(|(a, b)| differ(a, b)).collect();
    let crash = |a: &Case, b: &Case| a.out.is_ok() && b.out.is_err();
    let Some((a, b)) = diffs.iter().min_by_key(|(a, b)| (!crash(a, b), a.cost)) else {
        return Outcome::Same(pairs.len());
    };
    let shown = |c: &Case| match &c.out {
        Ok(o) => o[""].shown.clone(),
        Err(m) => t!("program error: {}", "błąd programu: {}", m.trim_start_matches(tr("program error: ", "błąd programu: "))),
    };
    let (path, (was, is)) = match (&a.out, &b.out) {
        (Ok(x), Ok(y)) => field(x, y).map_or_else(|| ("", window(&shown(a), &shown(b))), |(p, x, y)| (p, window(&x.shown, &y.shown))),
        _ => ("", (cut(&shown(a), VALUE), cut(&shown(b), VALUE))),
    };
    Outcome::Differs(Diff {
        name: name.into(),
        count: diffs.len(),
        of: pairs.len(),
        lines: b.lines.clone(),
        call: format!("{}{}", b.call, path),
        crash: crash(a, b),
        was,
        is,
    })
}

fn names(ns: &[&str]) -> String {
    let more = if ns.len() > SHOWN {
        t!(" and {}", " i {}", plural(ns.len() - SHOWN, ["other", "others"], ["inna", "inne", "innych"]))
    } else {
        String::new()
    };
    ns.iter().take(SHOWN).copied().collect::<Vec<_>>().join(", ") + &more
}

// Wersja projektu z jej grafem wywołań i typów.
pub type Version<'a> = (&'a Project, &'a Env<'a>, &'a BTreeMap<String, Node>);

// Część raportu o wynikach albo nic, gdy zmiana nie sięga żadnej funkcji ze specyfikacji.
pub fn text((old, oenv, og): Version, (new, nenv, ng): Version, changed: &BTreeSet<&str>) -> String {
    let touched = |n: &'_ str| {
        ng.get_key_value(n)
            .is_some_and(|(n, _)| !reach(n, [og, ng], changed, &HashSet::new()).is_empty())
    };
    // Nowa funkcja nie ma starego wyniku, a usuniętą pokazują zmiany w specyfikacji.
    let spec = nenv
        .fns
        .iter()
        .filter(|(n, i)| i.spec.is_some() && *n != "main" && !i.is_foreign() && touched(n));
    let both: Vec<(&str, &FnDecl, &FnDecl)> = spec.filter_map(|(n, i)| Some((n.as_str(), oenv.fns.get(n)?.spec?.0, i.decl()))).collect();
    let Ok(exe) = std::env::current_exe() else { return String::new() };
    if both.is_empty() {
        return String::new();
    }
    let mut unknown: Vec<(&str, Vec<&str>)> = [
        tr("changed parameters", "zmienione parametry"),
        tr("returns nothing", "nic nie zwraca"),
        tr("could not be called on the same inputs", "nie dało się wywołać na tych samych danych"),
        tr("ran out of time", "zabrakło czasu"),
        tr("no body in impl/", "brak ciała w impl/"),
    ]
    .map(|r| (r, vec![]))
    .into();
    let types = |d: &FnDecl| d.params.iter().map(|p| p.ty.to_string()).collect::<Vec<_>>();
    let mut run = vec![];
    for (n, a, b) in both {
        match () {
            _ if [oenv, nenv].iter().any(|e| e.fns[n].imp.is_none()) => unknown[4].1.push(n),
            _ if types(a) != types(b) => unknown[0].1.push(n),
            _ if a.ret.is_none() || b.ret.is_none() => unknown[1].1.push(n),
            _ => run.push(n),
        }
    }
    let end = Instant::now() + TIME;
    let got = parallel(run.len(), |i| {
        (Instant::now() < end).then(|| {
            let (a, b) = ask::both(&exe, old, new, run[i]);
            compare(run[i], &a, &b)
        })
    });
    let mut diffs = vec![];
    let mut counts = vec![];
    for (n, o) in run.iter().zip(got) {
        match o {
            None => unknown[3].1.push(n),
            Some(Outcome::Unknown) => unknown[2].1.push(n),
            Some(Outcome::Same(k)) => counts.push(k),
            Some(Outcome::Differs(d)) => {
                counts.push(d.of);
                diffs.push(d);
            }
        }
    }

    let mut o = String::from("\n");
    match diffs.len() {
        0 if counts.is_empty() => o.push_str(tr("Results: could not compare with the previous version\n", "Wyniki: nie udało się porównać z poprzednią wersją\n")),
        0 => o.push_str(tr("Results: no differences on random inputs (this is not a proof)\n", "Wyniki: bez różnic na losowych danych (to nie dowód)\n")),
        1 => o.push_str(tr("Results: 1 function gives a different result for the same inputs\n", "Wyniki: 1 funkcja daje inny wynik dla tych samych danych\n")),
        n => o.push_str(&t!("Results: {} a different result for the same inputs\n", "Wyniki: {} inny wynik dla tych samych danych\n", {
            let few = (2..=4).contains(&(n % 10)) && !(12..=14).contains(&(n % 100));
            format!("{} {}", n, if few { tr("functions give", "funkcje dają") } else { tr("functions give", "funkcji daje") })
        })),
    }
    // Funkcja, której zmianę tłumaczy w całości inna z tej listy, nie potrzebuje własnego opisu.
    let all: HashSet<&str> = diffs.iter().map(|d| d.name.as_str()).collect();
    let cause = |d: &Diff| {
        let mut others = all.clone();
        others.remove(d.name.as_str());
        reach(ng.get_key_value(&d.name).unwrap().0, [og, ng], changed, &others)
    };
    let (mut own, rest): (Vec<&Diff>, Vec<&Diff>) = diffs.iter().partition(|d| !cause(d).is_empty());
    own.sort_by_key(|d| !d.crash);
    for d in own.iter().take(SHOWN) {
        let why = cause(d);
        let at = |n: &&str| match ng.get(*n) {
            Some(x) => format!("{} {}", n, x.at),
            None => t!("{} (deleted)", "{} (usunięte)", n),
        };
        let more = if why.len() > 3 {
            t!(" and {}", " i {}", plural(why.len() - 3, ["other place", "other places"], ["inne miejsce", "inne miejsca", "innych miejsc"]))
        } else {
            String::new()
        };
        o.push_str(&t!("\n  {}  different result for {} of {} inputs\n", "\n  {}  inny wynik dla {} z {} danych\n", d.name, d.count, d.of));
        o.push_str(&t!(
            "      changed code: {}{}\n", "      zmieniony kod: {}{}\n",
            why.iter().take(3).map(at).collect::<Vec<_>>().join(", "),
            more
        ));
        for l in d.lines.iter().chain([&d.call]) {
            o.push_str(&format!("      {}\n", cut(l, LINE)));
        }
        o.push_str(&t!("        was: {}\n        now: {}\n", "        było: {}\n        jest: {}\n", d.was, d.is));
    }
    let list = |ds: &[&Diff]| names(&ds.iter().map(|d| d.name.as_str()).collect::<Vec<_>>());
    if !own.is_empty() {
        o.push('\n');
    }
    if own.len() > SHOWN {
        o.push_str(&t!("      also give a different result: {}\n", "      inny wynik mają też: {}\n", list(&own[SHOWN..])));
    }
    if !rest.is_empty() {
        o.push_str(&t!("      also change because of this: {}\n", "      zmienia się przez to także: {}\n", list(&rest)));
    }
    if let (Some(a), Some(b)) = (counts.iter().min(), counts.iter().max()) {
        let n = if a == b { b.to_string() } else { format!("{}–{}", a, b) };
        o.push_str(&t!(
            "      compared: {}, each on {} random inputs\n", "      porównane: {}, na każdą {} losowych danych\n",
            plural(counts.len(), ["function", "functions"], ["funkcja", "funkcje", "funkcji"]),
            n
        ));
    }
    for (why, ns) in unknown.iter().filter(|(_, ns)| !ns.is_empty()) {
        o.push_str(&t!("      not compared, {}: {}\n", "      nieporównane, {}: {}\n", why, names(ns)));
    }
    o
}
