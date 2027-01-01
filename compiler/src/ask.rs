// sowa ask: pytania o to, czego specyfikacja nie rozstrzyga.
//
// Mutant, który przeżył (mutate.rs), to inne działanie programu, na które zgadzają się wszystkie testy.
// Dla każdego takiego mutanta szukamy funkcji ze specyfikacji i prostych danych, dla których wynik jest
// inny niż bez mutacji. Z tego powstaje pytanie do człowieka: przy takich danych kod daje X, czy tak ma być?
// Odpowiedź to nowy `example`, a pytanie znika, bo mutant jest już wykryty. Osobna reguła pyta o kwoty
// z ułamkiem grosza, bo tej luki mutacje nie pokazują.
//
// Funkcję wywołuje proces potomny (`probe`): raz bez mutacji i raz na każdego mutanta, zawsze z tymi samymi
// danymi. Każdy proponowany przykład jest przed pokazaniem sprawdzony przez zwykłe sowa test (`attach`):
// przechodzi z obecnym kodem i nie przechodzi z mutantem. Polecenie niczego nie zapisuje w projekcie.

use crate::runtime::{pl, tr};
use crate::ast::*;
use crate::codegen_rs::Mutant;
use crate::env::{Env, is_cap};
use crate::guard;
use crate::mutate::{self, mutants_at_once, parallel};
use crate::names;
use crate::plural;
use crate::project::{MdFile, Project};
use crate::runtime::{self as rt, Cap, Gens, P, R, Rng, Spec, T, Ty, V};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

// Najwyżej tyle pytań naraz: dłuższej listy nikt nie przeczyta uważnie.
const SHOWN: usize = 5;
// Ile różnych danych dostaje funkcja i jak długo wolno ją wywoływać.
const CASES: u32 = 300;
// Porównanie wersji nie szuka danych do pytania, tylko różnicy, więc danych jest więcej.
const PEER_CASES: u32 = 1000;
const TIME: Duration = Duration::from_millis(1500);
// Dłuższy wynik nie nadaje się do przeczytania w pytaniu.
const SHORT: usize = 60;
const WIDE: usize = 100;
// Przy porównaniu wersji wynik idzie prawie cały, bo różnica może być daleko od początku.
const WHOLE: usize = 4000;
// Po tym czasie kolejne przykłady ze starej wersji biblioteki już nie ruszają, a tyle może działać jeden. Zwykle
// kończy się od razu, więc limit jest z zapasem na zajęty komputer.
const KEPT: Duration = Duration::from_secs(20);
const KEPT_ONE: Duration = Duration::from_secs(5);

const TARGET: &str = "SOWA_ASK";
const TRY: &str = "SOWA_ASK_TRY";
// Katalogi starej i nowej wersji projektu, po jednym w linii: sowa review porównuje ich wyniki (results.rs).
const PEERS: &str = "SOWA_ASK_PEERS";
// Katalogi nowej i starej wersji biblioteki, nazwa funkcji i numer jej przykładu, po jednym w linii (Kept).
const OLD: &str = "SOWA_ASK_OLD";

// Separatory w wyjściu procesu potomnego: pole, część pola, linia przykładu.
const FIELD: char = '\u{1f}';
const PART: char = '\u{1e}';
const LINE: char = '\u{1d}';

// ---------- proces potomny ----------

// Funkcja ze specyfikacji gotowa do wywołania (vm.rs).
pub struct Call {
    pub name: &'static str,
    // Kolejne parametry: nazwa i typ uprawnienia albo None dla zwykłej wartości.
    pub caps: Vec<Option<(String, String)>>,
    pub gens: Gens,
    // Typy, które może zwrócić.
    pub returns: Vec<String>,
    pub go: Box<dyn Fn(Vec<V>) -> R>,
}

// Funkcja, którą ma sprawdzić ten proces.
pub fn target() -> Option<String> {
    std::env::var(TARGET).ok()
}

// Czy ten proces porównuje dwie wersje projektu dla sowa review.
pub fn reviewing() -> bool {
    std::env::var_os(PEERS).is_some()
}

type Key<'a> = Option<(&'a str, &'a str)>;

struct Probe<'a> {
    calls: &'a [Call],
    spec: Vec<(&'static str, Spec)>,
    // Literały z przykładów według miejsca: (rekord albo funkcja, pole albo parametr).
    known: HashMap<(String, String), Vec<V>>,
    strings: Vec<V>,
    // Liczby z kodu i ich sąsiedzi, bo tam zmieniają się wyniki porównań.
    numbers: Vec<V>,
    // Nazwa zegara i jego stały czas.
    clock: Option<(&'static str, V)>,
    // Porównanie wersji: danych nie trzeba umieć zapisać w Sowie, bo nie powstaje z nich przykład.
    peers: bool,
    // Teksty z kodu funkcji w każdej z wersji, a po nauce: wszystkie i te, które są tylko w jednej wersji,
    // bo tam zmienia się wynik. Tak samo liczby.
    words: Vec<BTreeSet<String>>,
    fresh_words: Vec<String>,
    fresh_numbers: Vec<V>,
}

// Przygotowane argumenty jednego wywołania.
#[derive(Default)]
struct Ready {
    args: Vec<V>,
    lines: Vec<String>,
    names: HashSet<String>,
    call: String,
    cost: usize,
}

// Zasób testowy, który niczego nie czyta ani nie zapisuje poza programem i za każdym razem jest taki sam.
fn harmless(s: &Spec) -> bool {
    match s.ty {
        "Db" => s.url.is_none_or(|u| u == "memory"),
        "Clock" => s.now.is_some(),
        "Http" | "Tcp" => s.fake.is_some(),
        "Mailer" => s.server == Some("memory"),
        "Random" => s.seed.is_some(),
        "Files" | "ExecutableFiles" => s.public.is_some() || s.dir == Some("memory"),
        "Terminal" | "Window" | "Speaker" | "Threads" => true,
        _ => false,
    }
}

pub fn probe(p: &Project, calls: &[Call], target: &str, spec: Vec<(&'static str, Spec)>) {
    rt::testing();
    let Some(call) = calls.iter().find(|c| c.name == target) else { return };
    // Obie wersje muszą dostać te same dane, więc każda uczy się z kodu i testów obu.
    let peers: Option<Vec<Project>> = std::env::var(PEERS).ok().map(|t| t.lines().filter_map(|d| crate::project::load(Path::new(d)).ok()).collect());
    if peers.as_ref().is_some_and(|ps| ps.len() != 2) {
        return;
    }
    let mut pr = Probe { calls, spec, known: HashMap::new(), strings: vec![], numbers: vec![], clock: None, peers: peers.is_some(), words: vec![], fresh_words: vec![], fresh_numbers: vec![] };
    // Funkcja dostaje przypadkowe dane, więc nie może dostać prawdziwego pliku, bazy ani serwera.
    pr.spec.retain(|(_, s)| harmless(s));
    pr.clock = pr.spec.iter().find(|(_, s)| s.ty == "Clock").and_then(|(n, s)| match (s.mk)(s) {
        Ok(V::Cap(c)) => match &*c {
            Cap::Clock { now: Some(t), .. } => Some((*n, t.clone())),
            _ => None,
        },
        _ => None,
    });
    match &peers {
        Some(ps) => {
            let ends: Vec<usize> = ps
                .iter()
                .map(|p| {
                    pr.learn(p, target);
                    pr.numbers.len()
                })
                .collect();
            pr.fresh_words = pr.words[0].symmetric_difference(&pr.words[1]).cloned().collect();
            let (a, b) = pr.numbers.split_at(ends[0]);
            let only = |a: &[V], b: &[V]| a.iter().filter(|x| !b.iter().any(|y| rt::eq(x, y))).cloned().collect::<Vec<_>>();
            pr.fresh_numbers = [only(a, b), only(b, a)].concat();
        }
        None => pr.learn(p, target),
    }
    let end = Instant::now() + TIME;
    let mut out = std::io::stdout();
    for i in 0..if pr.peers { PEER_CASES } else { CASES } {
        if Instant::now() > end {
            break;
        }
        let mut g = Rng::new(rt::hash(&format!("{} {}", target, i)));
        let mut res = HashMap::new();
        let Some(ready) = pr.ready(call, &mut g, &mut res, 0) else { continue };
        let mut s = format!("{}{FIELD}{}{FIELD}", i, ready.args.iter().map(rt::show).collect::<Vec<_>>().join(", "));
        s.push_str(&format!("{}{FIELD}{}{FIELD}{}{FIELD}", ready.cost, ready.lines.join(&LINE.to_string()), ready.call));
        match (call.go)(ready.args) {
            Ok(V::Unit) => return,
            Ok(v) => {
                let mut var = snake(tag(&v));
                if var.is_empty() || ready.names.contains(&var) || pr.spec.iter().any(|(n, _)| *n == var) {
                    var = "result".into();
                }
                s.push_str(&format!("{}{FIELD}{}", if call.returns.len() > 1 { "try" } else { "" }, var));
                pr.paths(&v, String::new(), &mut s, 0);
            }
            Err(e) => s.push_str(&format!("!{}", rt::explain(&e).replace('\n', " "))),
        }
        // Od razu, bo mutant może się zapętlić na następnych danych.
        if writeln!(out, "{}", s).and_then(|_| out.flush()).is_err() {
            return;
        }
    }
}

fn tag(v: &V) -> &str {
    match v {
        V::Rec(o) | V::Var(o) => o.n,
        _ => "",
    }
}

// InvoiceForm → invoice_form
fn snake(n: &str) -> String {
    let mut s = String::new();
    for c in rt::own_name(n).chars() {
        if c.is_uppercase() && !s.is_empty() {
            s.push('_');
        }
        s.extend(c.to_lowercase());
    }
    s
}

fn cut(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.into() } else { s.chars().take(n - 1).collect::<String>() + "…" }
}

impl Probe<'_> {
    fn learn(&mut self, p: &Project, target: &str) {
        let mut found: Vec<((String, String), V)> = vec![];
        let mut texts = vec![];
        let fns = || p.files.iter().flat_map(|f| &f.items).filter_map(|it| if let Item::Fn(d) = it { Some(d) } else { None });
        let name = |p: &'_ Param| if is_cap(&p.ty) { String::new() } else { p.name.clone() };
        let params: HashMap<&str, Vec<String>> = fns().map(|d| (d.name.as_str(), d.params.iter().map(name).collect())).collect();
        let mut read = |b: &[Stmt]| {
            each_node(&mut b.to_vec(), &mut |n| {
                let Node::Expr(e) = n else { return };
                if let ExprKind::Str(s) = &e.kind {
                    texts.push(rt::s(s));
                }
                let ExprKind::Call { name, args } = &e.kind else { return };
                for (i, a) in args.iter().enumerate() {
                    let field = a.name.as_deref().or_else(|| params.get(name.as_str())?.get(i).map(String::as_str)).unwrap_or("");
                    let items = if let ExprKind::List(xs) = &a.value.kind { &xs[..] } else { std::slice::from_ref(&a.value) };
                    found.extend(items.iter().filter_map(literal).map(|v| ((name.clone(), field.to_string()), v)));
                }
            })
        };
        fns().flat_map(|d| &d.examples).for_each(|e| read(&e.stmts));
        p.docs.iter().flat_map(|m| &m.stmts).flatten().for_each(|b| read(b));
        case_steps(p).for_each(|b| read(b));
        for (k, v) in found {
            let vs = self.known.entry(k).or_default();
            if !vs.iter().any(|x| rt::eq(x, &v)) {
                vs.push(v);
            }
        }
        self.strings.extend(texts);
        // Kod funkcji i wszystkiego, co ona wywołuje.
        let bodies: HashMap<&str, &Vec<Stmt>> = fns().filter_map(|d| Some((d.name.as_str(), d.body.as_ref()?))).collect();
        let mut names = vec![target.to_string()];
        let mut ints = BTreeSet::new();
        let mut words = BTreeSet::new();
        let mut i = 0;
        while i < names.len() {
            i += 1;
            let Some(b) = bodies.get(names[i - 1].as_str()) else { continue };
            each_node(&mut b.to_vec(), &mut |n| {
                if let Node::Expr(e) = n {
                    match &e.kind {
                        ExprKind::Ident(f) | ExprKind::Call { name: f, .. } if bodies.contains_key(f.as_str()) => {
                            if !names.contains(f) {
                                names.push(f.clone());
                            }
                        }
                        ExprKind::Str(t) if !t.is_empty() => {
                            words.insert(t.clone());
                        }
                        ExprKind::Int(k) => ints.extend([k.saturating_sub(1), *k, k.saturating_add(1)]),
                        ExprKind::Dec(t) => match t.parse::<i64>() {
                            Ok(k) => ints.extend([k.saturating_sub(1), k, k.saturating_add(1)]),
                            Err(_) => self.numbers.push(rt::dec_lit(t)),
                        },
                        _ => {}
                    }
                }
            });
        }
        self.numbers.extend(ints.into_iter().map(V::Int));
        self.words.push(words);
    }

    // Uprawnienie do parametru: zasób testowy o tej samej nazwie albo pierwszy o tym typie.
    fn cap(&self, name: &str, ty: &str, res: &mut HashMap<&'static str, V>) -> Option<(&'static str, V)> {
        let fits = |s: &Spec| s.ty == ty || ty == "DbRead" && s.ty == "Db";
        let (n, s) = self.spec.iter().find(|(n, s)| *n == name && fits(s)).or_else(|| self.spec.iter().find(|(_, s)| fits(s)))?;
        if !res.contains_key(n) {
            res.insert(n, (s.mk)(s).ok()?);
        }
        Some((n, res[n].clone()))
    }

    fn ready(&self, c: &Call, g: &mut Rng, res: &mut HashMap<&'static str, V>, depth: usize) -> Option<Ready> {
        'again: for _ in 0..20 {
            let mut r = Ready::default();
            r.names.extend(self.spec.iter().map(|(n, _)| n.to_string()));
            let mut vals = vec![];
            let mut texts = vec![];
            for cap in &c.caps {
                if let Some((n, ty)) = cap {
                    let (n, v) = self.cap(n, ty, res)?;
                    r.args.push(v);
                    texts.push(n.to_string());
                    continue;
                }
                let (n, ty) = (c.gens)(vals.len(), &vals)?;
                let made = if has_date(&ty, &mut HashSet::new()) { self.build(c, &ty, g, res, depth) } else { None };
                let (v, text) = match made {
                    Some((v, inner)) => {
                        // Zmienne z budowania wartości nie mogą się powtórzyć.
                        if inner.names.iter().any(|x| r.names.contains(x) && !self.spec.iter().any(|(n, _)| n == x)) {
                            continue 'again;
                        }
                        r.names.extend(inner.names);
                        r.lines.extend(inner.lines);
                        r.cost += inner.cost;
                        let name = fresh(n, &mut r.names);
                        r.lines.push(format!("{} = {}", name, inner.call));
                        (v, name)
                    }
                    None => {
                        let Ok(v) = self.value(&ty, g, Some((c.name, n)), 0) else { continue 'again };
                        r.cost += cost(&v);
                        let text = self.arg(&v, n, &mut r)?;
                        (v, text)
                    }
                };
                vals.push(v.clone());
                r.args.push(v);
                texts.push(text);
            }
            // Za długie wywołanie: najdłuższe argumenty dostają własne zmienne.
            while c.name.len() + texts.iter().map(|t| t.chars().count() + 2).sum::<usize>() > WIDE {
                let (i, n) = texts.iter().map(|t| t.chars().count()).enumerate().max_by_key(|(_, n)| *n)?;
                if n < 20 {
                    break;
                }
                let k = c.caps[..i].iter().filter(|x| x.is_none()).count();
                let name = fresh((c.gens)(k, &vals)?.0, &mut r.names);
                r.lines.push(format!("{} = {}", name, std::mem::replace(&mut texts[i], name.clone())));
            }
            r.call = format!("{}({})", c.name, texts.join(", "));
            return Some(r);
        }
        None
    }

    // Wartość z datą w środku, np. fakturę, tworzy inna funkcja ze specyfikacji, tak jak zrobiłby to
    // człowiek w przykładzie: `invoice = try issue_invoice(form, db, clock)`. Jest wtedy też w bazie.
    fn build(&self, user: &Call, ty: &T, g: &mut Rng, res: &mut HashMap<&'static str, V>, depth: usize) -> Option<(V, Ready)> {
        if depth > 1 {
            return None;
        }
        let n = base_name(ty)?;
        let makers: Vec<&Call> = self.calls.iter().filter(|c| c.name != user.name && c.returns.iter().any(|r| r == n)).collect();
        // Najpierw te, które same nie potrzebują takiej wartości.
        for _ in 0..if makers.is_empty() { 0 } else { 12 } {
            let c = *g.pick(&makers);
            let mut own = HashMap::new();
            let Some(mut r) = self.ready(c, g, &mut own, depth + 1) else { continue };
            let Ok(v) = (c.go)(r.args.clone()) else { continue };
            if tag(&v) != n || rt::conform_s(ty, v.clone(), "").is_err() {
                continue;
            }
            if c.returns.len() > 1 {
                r.call = format!("try {}", r.call);
            }
            res.extend(own);
            return Some((v, r));
        }
        None
    }

    // Wartość blisko zmiany: liczba z kodu albo tekst z przykładu, w który wchodzi tekst z kodu.
    // Dopisanie "data" do listy schematów widać dopiero przy `data:…`, a nie przy samym `data`.
    fn near(&self, g: &mut Rng, key: Key) -> Option<V> {
        if !self.fresh_numbers.is_empty() && g.f() < 0.5 {
            return Some(g.pick(&self.fresh_numbers).clone());
        }
        let all: Vec<&String> = self.words.iter().flatten().collect();
        let word = if !self.fresh_words.is_empty() && g.f() < 0.7 {
            g.pick(&self.fresh_words)
        } else if all.is_empty() {
            return None;
        } else {
            *g.pick(&all)
        };
        let own = key.and_then(|(a, b)| self.known.get(&(a.to_string(), b.to_string())));
        let texts = own.filter(|_| g.f() < 0.8).unwrap_or(&self.strings);
        let V::Str(text) = (if texts.is_empty() { rt::s("") } else { g.pick(texts).clone() }) else { return None };
        let cs: Vec<char> = text.chars().collect();
        let at = (g.f() * (cs.len() + 1) as f64) as usize;
        let (mut from, mut to) = (at, at);
        if g.f() < 0.7 {
            // Zamiast całego słowa, a poza słowem zamiast jednego znaku.
            while from > 0 && cs[from - 1].is_alphanumeric() {
                from -= 1;
            }
            while to < cs.len() && cs[to].is_alphanumeric() {
                to += 1;
            }
            to = if from == to { (to + 1).min(cs.len()) } else { to };
        }
        Some(rt::s(&format!("{}{}{}", cs[..from].iter().collect::<String>(), word, cs[to..].iter().collect::<String>())))
    }

    fn value(&self, d: &T, g: &mut Rng, key: Key, depth: usize) -> R {
        if depth > 12 {
            return Err(rt::Ctl::Type(tr("the type is too deep", "za głęboki typ").into()));
        }
        if self.peers
            && g.f() < 0.3
            && let Some(v) = self.near(g, key)
            && let Ok(v) = rt::conform_s(d, v, "")
        {
            return Ok(v);
        }
        if let Some(vs) = key.and_then(|(a, b)| self.known.get(&(a.to_string(), b.to_string())))
            && g.f() < 0.6
            && let Ok(v) = rt::conform_s(d, g.pick(vs).clone(), "")
        {
            return Ok(v);
        }
        match &**d {
            Ty::Refine(b, cond, ..) => {
                for _ in 0..40 {
                    let Ok(x) = self.value(b, g, key, depth).and_then(|x| rt::conform_s(b, x, "")) else { continue };
                    if matches!(cond(x.clone()), Ok(V::Bool(true))) {
                        return Ok(x);
                    }
                }
                rt::gen_val(d, g, depth)
            }
            Ty::Prim(p) => Ok(match p {
                P::Int => {
                    if g.f() < 0.4 && let Some(V::Int(n)) = self.number(g) {
                        return Ok(V::Int(n));
                    }
                    V::Int(*g.pick(&[0, 1, 1, 2, 2, 3, 5, 10, 100, -1]))
                }
                P::Money => {
                    // Różnicę w zaokrągleniu widać tylko przy niektórych kwotach.
                    if self.peers && g.f() < 0.5 {
                        return Ok(rt::dec_lit(&format!("{}.{:02}", (g.f() * 200.0) as u32, (g.f() * 100.0) as u32)));
                    }
                    if g.f() < 0.2 && let Some(n) = self.number(g) {
                        return rt::conform_s(d, n, "");
                    }
                    rt::dec_lit(g.pick(&["0", "1", "10", "10", "50", "100", "100", "200", "10.01", "33.33"]))
                }
                P::Float => V::Float(*g.pick(&[0.0, 1.0, 2.0, 0.5, 10.0, 1.5, -1.0])),
                P::String if g.f() < 0.4 && !self.strings.is_empty() => g.pick(&self.strings).clone(),
                P::String => rt::s(g.pick(&["", "a", "abc", "ala ma kota"])),
                P::Bool => V::Bool(g.f() < 0.5),
                P::Date if self.clock.is_some() => match &self.clock {
                    Some((_, V::DT(y, m, d, ..))) => V::Date(*y, *m, *d),
                    _ => return rt::gen_val(d, g, depth),
                },
                P::DateTime if let Some((_, t)) = &self.clock => t.clone(),
                _ => return rt::gen_val(d, g, depth),
            }),
            Ty::List(e) => {
                let n = if depth > 4 { 0 } else { *g.pick(&[0, 1, 1, 1, 2, 2, 3]) };
                Ok(rt::list((0..n).map(|_| self.value(e, g, key, depth + 1)).collect::<Result<_, _>>()?))
            }
            Ty::Rec(n, fs) => rt::mk(n, self.fields(n, fs, g, depth)?),
            Ty::Var(n) => match rt::vfields(n) {
                Some(fs) => rt::mkv(n, self.fields(n, &fs, g, depth)?),
                None => Ok(rt::vsing(n)),
            },
            Ty::Union(a) => self.value(g.pick(a), g, key, depth + 1),
            Ty::Ref(..) | Ty::Named(..) => self.value(&rt::resolve(d)?, g, key, depth + 1),
            _ => rt::gen_val(d, g, depth),
        }
    }

    fn fields(&self, n: &str, fs: &rt::Fields, g: &mut Rng, depth: usize) -> Result<Vec<(&'static str, V)>, rt::Ctl> {
        fs.iter().map(|(f, t)| Ok((*f, self.value(t, g, Some((n, f)), depth + 1)?))).collect()
    }

    fn number(&self, g: &mut Rng) -> Option<V> {
        (!self.numbers.is_empty()).then(|| g.pick(&self.numbers).clone())
    }

    // Zapis wartości w Sowie. None, gdy takiej wartości nie da się zapisać.
    fn src(&self, v: &V) -> Option<String> {
        let fields = |o: &rt::Obj| -> Option<String> {
            let fs: Option<Vec<String>> = o.f.iter().map(|(k, v)| Some(format!("{}: {}", k, self.src(v)?))).collect();
            Some(format!("{}({})", o.n, fs?.join(", ")))
        };
        Some(match v {
            V::Int(n) => n.to_string(),
            V::Dec(m) => rt::dec_text(*m, 0, None),
            V::Float(x) => {
                let t = rt::float_text(*x);
                if t.contains('.') { t } else { t + ".0" }
            }
            V::Bool(b) => b.to_string(),
            V::Str(s) if s.chars().all(|c| c == '\n' || !c.is_control()) => quote(s),
            V::List(xs) => format!("[{}]", xs.iter().map(|x| self.src(x)).collect::<Option<Vec<_>>>()?.join(", ")),
            V::Rec(o) | V::Var(o) if o.f.is_empty() => o.n.to_string(),
            V::Rec(o) | V::Var(o) => fields(o)?,
            V::DT(..) => self.clock.as_ref().filter(|(_, t)| rt::eq(t, v)).map(|(n, _)| format!("{}.now()", n))?,
            V::Date(y, m, d) => match &self.clock {
                Some((n, V::DT(a, b, c, ..))) if (a, b, c) == (y, m, d) => format!("{}.today()", n),
                _ => return None,
            },
            _ => return None,
        })
    }

    // Argument wywołania. Długi rekord dostaje własną zmienną, a za nim jego długie pola.
    fn arg(&self, v: &V, name: &str, r: &mut Ready) -> Option<String> {
        let whole = match self.src(v) {
            None if self.peers => return Some(cut(&rt::show(v), WIDE)),
            t => t?,
        };
        if whole.chars().count() <= SHORT {
            return Some(whole);
        }
        let text = match v {
            V::List(xs) => {
                let xs: Option<Vec<String>> = xs.iter().map(|x| self.arg(x, &snake(tag(x)), r)).collect();
                let t = format!("[{}]", xs?.join(", "));
                if t.chars().count() <= SHORT {
                    return Some(t);
                }
                t
            }
            V::Rec(o) | V::Var(o) => {
                let fs: Option<Vec<String>> = o.f.iter().map(|(k, v)| Some(format!("{}: {}", k, self.arg(v, k, r)?))).collect();
                format!("{}({})", o.n, fs?.join(", "))
            }
            _ => return Some(whole),
        };
        let name = fresh(if name.is_empty() { "item" } else { name }, &mut r.names);
        r.lines.push(format!("{} = {}", name, text));
        Some(name)
    }

    // Wynik i jego pola: ścieżka, rodzaj, skrót całej wartości, wartość do pokazania i zapis w Sowie.
    fn paths(&self, v: &V, path: String, out: &mut String, depth: usize) {
        let shown = rt::show(v);
        // Z długiego rekordu wystarczy nazwa.
        let brief = if self.peers {
            cut(&shown, WHOLE)
        } else if shown.chars().count() > SHORT && !tag(v).is_empty() {
            format!("{}(…)", tag(v))
        } else {
            cut(&shown, SHORT)
        };
        let src = self.src(v).filter(|t| t.chars().count() <= 2 * WIDE).unwrap_or_default();
        let kind = match v {
            V::Bool(_) => "Bool",
            V::Dec(_) => "Money",
            v => tag(v),
        };
        out.push_str(&format!("{FIELD}{}{PART}{}{PART}{:x}-{}{PART}{}{PART}{}", path, kind, rt::hash(&shown), shown.len(), brief, src));
        if let V::Rec(o) = v
            && depth < 3
        {
            for (k, x) in &o.f {
                self.paths(x, format!("{}.{}", path, k), out, depth + 1);
            }
        }
    }
}

// Nazwa zmiennej, której jeszcze nie ma: line, line2, line3.
fn fresh(name: &str, used: &mut HashSet<String>) -> String {
    let name = (1..).map(|i| if i == 1 { name.to_string() } else { format!("{}{}", name, i) }).find(|n| !used.contains(n)).unwrap();
    used.insert(name.clone());
    name
}

fn literal(e: &Expr) -> Option<V> {
    Some(match &e.kind {
        ExprKind::Int(n) => V::Int(*n),
        ExprKind::Dec(t) => rt::dec_lit(t),
        ExprKind::Str(s) => rt::s(s),
        ExprKind::Neg(x) => match literal(x)? {
            V::Int(n) => V::Int(-n),
            V::Dec(m) => V::Dec(-m),
            _ => return None,
        },
        _ => return None,
    })
}

// Im prostsze dane, tym łatwiej odpowiedzieć na pytanie.
fn cost(v: &V) -> usize {
    match v {
        V::List(xs) => 1 + xs.iter().map(cost).sum::<usize>(),
        V::Rec(o) | V::Var(o) => 1 + o.f.iter().map(|(_, v)| cost(v)).sum::<usize>(),
        // Pusty tekst i ujemna liczba to rzadkie dane, a pytanie ma być o zwykłe.
        V::Str(s) if s.is_empty() => 6,
        V::Int(n) if *n < 0 => 6,
        V::Int(0 | 1) => 1,
        V::Dec(m) if rt::dec_text(*m, 0, None).contains('.') => 6,
        v => 2 + rt::show(v).chars().count() / 3,
    }
}

fn base_name(t: &T) -> Option<&'static str> {
    let mut t = t.clone();
    loop {
        t = match &*t {
            Ty::Refine(b, ..) => b.clone(),
            Ty::Ref(..) | Ty::Named(..) => rt::resolve(&t).ok()?,
            Ty::Rec(n, _) => return Some(n),
            _ => return None,
        }
    }
}

fn has_date(t: &T, seen: &mut HashSet<&'static str>) -> bool {
    match &**t {
        Ty::Prim(p) => matches!(p, P::Date | P::DateTime),
        Ty::List(e) | Ty::Refine(e, ..) => has_date(e, seen),
        Ty::Union(a) => a.iter().any(|t| has_date(t, seen)),
        Ty::Rec(n, fs) => seen.insert(n) && fs.iter().any(|(_, t)| has_date(t, seen)),
        Ty::Var(n) => seen.insert(n) && rt::vfields(n).is_some_and(|fs: rt::Rc<_>| fs.iter().any(|(_, t)| has_date(t, seen))),
        Ty::Ref(..) | Ty::Named(..) => rt::resolve(t).is_ok_and(|t| has_date(&t, seen)),
        _ => false,
    }
}

// Dopisuje przykład z SOWA_ASK_TRY do specyfikacji w pamięci. Plik to katalog projektu, nazwa funkcji
// i kod, bo biblioteka może mieć funkcję o tej samej nazwie.
pub fn attach(root: &Path, files: &mut [SourceFile], tests: &mut Vec<SourceFile>) -> Option<Diag> {
    if let Some(ex) = Kept::get().filter(|k| same_dir(root, &k.new)) {
        // Ten sam przykład może być już w tests/, a dwa takie same to błąd.
        tests.clear();
        return ex.put(files);
    }
    let file = std::env::var(TRY).ok()?;
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    let mut parts = text.splitn(3, '\n');
    if parts.next() != Some(&root.display().to_string()) {
        return None;
    }
    let (name, code) = (parts.next()?, parts.next()?);
    for (path, d) in spec_fns(files, name) {
        match crate::parser::parse_block_src(code, &path, d.line) {
            Ok(stmts) => d.examples.push(Example { line: d.line, stmts, multiline: true, nlines: 1 }),
            Err(e) => return Some(e),
        }
    }
    None
}

// Funkcja ze specyfikacji i jej plik.
fn spec_fns<'a>(files: &'a mut [SourceFile], name: &'a str) -> impl Iterator<Item = (String, &'a mut FnDecl)> {
    files.iter_mut().filter(|f| !f.is_impl).flat_map(move |f| {
        let dir = crate::dirs::of(f).map(|d| format!("{}.", d)).unwrap_or_default();
        let path = f.path.clone();
        f.items.iter_mut().filter_map(move |it| match it {
            Item::Fn(d) if format!("{}{}", dir, d.name) == name => Some((path.clone(), d)),
            _ => None,
        })
    })
}

// ---------- przykłady ze starej wersji biblioteki ----------

// Przykład ze starej wersji, który ten proces uruchamia z nowym kodem.
pub struct Kept {
    new: PathBuf,
    old: PathBuf,
    name: String,
    n: usize,
}

// Kod wyjścia, gdy przykład nie przechodzi, i gdy nie da się go uruchomić.
const FAILS: u8 = 1;
pub const UNKNOWN: u8 = 2;

fn same_dir(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

impl Kept {
    pub fn get() -> Option<Kept> {
        let text = std::env::var(OLD).ok()?;
        let [new, old, name, n] = text.lines().collect::<Vec<_>>()[..] else { return None };
        Some(Kept { new: new.into(), old: old.into(), name: name.into(), n: n.parse().ok()? })
    }

    // Stary przykład zastępuje w pamięci przykłady nowej wersji.
    fn put(&self, files: &mut [SourceFile]) -> Option<Diag> {
        let missing = || Some(Diag::new(&self.name, 0, String::new()));
        let Ok((mut old, _)) = crate::project::parse(&self.old) else { return missing() };
        let ex = spec_fns(&mut old.files, &self.name).next().and_then(|(_, d)| d.examples.get(self.n).cloned());
        let (Some(ex), Some((_, d))) = (ex, spec_fns(files, &self.name).next()) else { return missing() };
        d.examples = vec![ex];
        None
    }

    // Kod wyjścia procesu. Powód, dla którego przykład nie przechodzi, idzie na stdout.
    pub fn run(&self, p: &Project, env: &Env) -> u8 {
        // Stary przykład może nie pasować do nowych typów: to pokazują już inne zmiany w raporcie.
        let given = crate::check::resource_names(p, "resources.test");
        let bad = [names::uses(env), names::test_uses(p, env, &given), crate::check::check(p, env).0];
        if !env.diags.is_empty() || bad.iter().any(|d| !d.is_empty()) {
            return UNKNOWN;
        }
        match crate::vm::example(p, env, &self.name) {
            None => UNKNOWN,
            Some(Ok(())) => 0,
            Some(Err(why)) => {
                println!("{}", why);
                FAILS
            }
        }
    }
}

// Dlaczego przykłady ze starej wersji (nazwa funkcji i numer przykładu) nie przechodzą z nowym kodem. None, gdy
// przykład przechodzi albo nie da się go uruchomić. Każdy ma osobny proces: nowy kod może się nie skończyć.
pub fn kept(old: &Project, new: &Project, examples: &[(&str, usize)]) -> Vec<Option<String>> {
    let Ok(exe) = std::env::current_exe() else { return vec![None; examples.len()] };
    let end = Instant::now() + KEPT;
    parallel(examples.len(), |i| {
        if Instant::now() > end {
            return None;
        }
        let (name, n) = examples[i];
        let what = format!("{}\n{}\n{}\n{}", new.root.display(), old.root.display(), name, n);
        match output(Child { exe: exe.clone(), p: new, memory: guard::memory() }.cmd(None).env(OLD, what), KEPT_ONE)? {
            (None, _) => Some(t!("does not finish in {} s", "nie kończy się w {} s", KEPT_ONE.as_secs())),
            (Some(st), _) if st.code() == Some(guard::FULL) => {
                Some(t!("takes more than {} MB of memory", "zajmuje więcej niż {} MB pamięci", guard::memory()))
            }
            (Some(st), out) => (st.code() == Some(FAILS.into())).then(|| out.trim_end().to_string()),
        }
    })
}

// Co uruchamia stary przykład: bierze tylko zasoby, które niczego nie zapisują poza programem.
pub fn all_harmless(spec: &[(&'static str, Spec)], used: &HashSet<String>) -> bool {
    spec.iter().all(|(n, s)| !used.contains(*n) || harmless(s))
}

// ---------- pytania ----------

pub struct Part {
    kind: String,
    pub id: String,
    pub shown: String,
    src: String,
}

pub struct Case {
    pub args: String,
    pub cost: usize,
    pub lines: Vec<String>,
    pub call: String,
    tried: bool,
    var: String,
    // Ścieżki w wyniku ("" to cały wynik) albo komunikat błędu programu.
    pub out: Result<BTreeMap<String, Part>, String>,
}

pub type Cases = BTreeMap<u32, Case>;

fn read_cases(text: &str) -> Cases {
    let mut all = Cases::new();
    // Ostatnia linia bez końca jest ucięta: proces przerwał limit czasu.
    for l in text.split_inclusive('\n').filter_map(|l| l.strip_suffix('\n')) {
        let mut fs = l.split(FIELD);
        let mut next = || fs.next().unwrap_or("").to_string();
        let (i, args, cost, lines, call, tried) = (next(), next(), next(), next(), next(), next());
        let Ok(i) = i.parse() else { continue };
        let (var, out) = match tried.strip_prefix('!') {
            Some(m) => (String::new(), Err(m.to_string())),
            None => {
                let var = next();
                let nodes = fs.map(|f| {
                    let mut ps = f.split(PART).map(String::from);
                    let mut next = || ps.next().unwrap_or_default();
                    (next(), Part { kind: next(), id: next(), shown: next(), src: next() })
                });
                (var, Ok(nodes.collect()))
            }
        };
        let lines = lines.split(LINE).filter(|l| !l.is_empty()).map(String::from).collect();
        all.insert(i, Case { args, cost: cost.parse().unwrap_or(0), lines, call, tried: tried == "try", var, out });
    }
    all
}

// Co sprawdza proponowany przykład: rodzaj wyniku albo wartość pod ścieżką.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Check {
    Is,
    Eq(String),
}

impl Check {
    // Czy przykład nie przechodzi, gdy funkcja daje wynik `m` zamiast `b`.
    fn fails(&self, b: &BTreeMap<String, Part>, m: &Case) -> bool {
        let Ok(m) = &m.out else { return true };
        match self {
            Check::Is => m[""].kind != b[""].kind,
            Check::Eq(p) => m.get(p).is_none_or(|x| x.id != b[p].id),
        }
    }
    // Linie przed sprawdzeniem, sprawdzane wyrażenie i jego oczekiwany wynik.
    fn example(&self, c: &Case, b: &BTreeMap<String, Part>) -> (Vec<String>, String, String) {
        let mut out = c.lines.clone();
        match self {
            Check::Is => (out, c.call.clone(), format!(" is {}", b[""].kind)),
            Check::Eq(p) => {
                let mut of = c.call.clone();
                if !p.is_empty() && c.tried {
                    out.push(format!("{} = try {}", c.var, of));
                    of = c.var.clone();
                }
                (out, of + p, format!(" == {}", b[p].src))
            }
        }
    }
}

// Sprawdzenie, które odróżnia wynik od wyniku mutanta i da się zapisać w przykładzie.
fn check(b: &BTreeMap<String, Part>, m: &Case) -> Option<Check> {
    let short = |p: &str| !b[p].src.is_empty() && b[p].src.chars().count() <= SHORT;
    let whole = Check::Eq(String::new());
    if let Ok(out) = &m.out
        && out[""].id == b[""].id
    {
        return None;
    }
    if short("") {
        return Some(whole);
    }
    if !b[""].kind.is_empty() && Check::Is.fails(b, m) {
        return Some(Check::Is);
    }
    let field = b.keys().filter(|p| !p.is_empty() && short(p)).map(|p| Check::Eq(p.clone())).find(|c| c.fails(b, m));
    field.or_else(|| (!b[""].src.is_empty()).then_some(whole))
}

pub struct Question {
    fname: String,
    // Linie przykładu przed sprawdzeniem, sprawdzane wyrażenie i dopisany do niego oczekiwany wynik.
    lines: Vec<String>,
    of: String,
    expect: String,
    // Mutanty (numery na liście tych, które przeżyły), które przykład wykrywa.
    kills: Vec<usize>,
    result: String,
    // Wynik po zmianie; None dla pytania o ułamek grosza.
    other: Option<String>,
    rank: usize,
    cost: usize,
}

impl Question {
    fn example(&self) -> Vec<String> {
        self.lines.iter().cloned().chain([format!("{}{}", self.of, self.expect)]).collect()
    }
}

pub struct Asked {
    pub questions: Vec<Question>,
    pub survived: Vec<Mutant>,
    pub total: usize,
}

struct Child<'a> {
    exe: PathBuf,
    p: &'a Project,
    // Limit pamięci w MB.
    memory: u64,
}

impl Child<'_> {
    fn cmd(&self, mutant: Option<usize>) -> Command {
        let mut c = Command::new(&self.exe);
        c.arg("test").arg(&self.p.root).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        for k in [mutate::MUTANT, mutate::ONLY, TARGET, TRY, PEERS, OLD] {
            c.env_remove(k);
        }
        if let Some(k) = mutant {
            c.env(mutate::MUTANT, k.to_string());
        }
        guard::limit(&mut c, self.memory);
        c
    }

    fn cases(&self, target: &str, mutant: Option<usize>) -> Cases {
        run_child(self.cmd(mutant).env(TARGET, target))
    }

    // Czy przykład przechodzi z obecnym kodem i nie przechodzi z mutantem.
    fn holds(&self, q: &Question, n: usize, survived: &[Mutant], limit: Duration) -> bool {
        let file = self.p.root.join(".sowa").join(format!("ask-{}-{}", std::process::id(), n));
        let text = format!("{}\n{}\n{}\n", self.p.root.display(), q.fname, q.example().join("\n"));
        if std::fs::write(&file, text).is_err() {
            return false;
        }
        let ok = |mutant| {
            let Ok(mut ch) = self.cmd(mutant).env(TRY, &file).spawn() else { return false };
            mutate::wait(&mut ch, limit).is_some_and(|s| s.success())
        };
        let r = ok(None) && q.kills.iter().all(|m| !ok(Some(survived[*m].k)));
        let _ = std::fs::remove_file(&file);
        r
    }
}

fn run_child(c: &mut Command) -> Cases {
    output(c, TIME * 2).map_or_else(Cases::new, |(_, out)| read_cases(&out))
}

// Jak skończył się proces i co wypisał; None w środku, gdy minął czas.
fn output(c: &mut Command, limit: Duration) -> Option<(Option<ExitStatus>, String)> {
    let mut ch = c.stdout(Stdio::piped()).spawn().ok()?;
    let mut pipe = ch.stdout.take().unwrap();
    let read = std::thread::spawn(move || {
        let mut b = vec![];
        let _ = pipe.read_to_end(&mut b);
        b
    });
    let end = mutate::wait(&mut ch, limit);
    Some((end, String::from_utf8_lossy(&read.join().unwrap_or_default()).into_owned()))
}

// Wyniki funkcji w dwóch wersjach projektu, dla tych samych danych.
pub fn both(exe: &Path, old: &Project, new: &Project, target: &str) -> (Cases, Cases) {
    let peers = format!("{}\n{}", old.root.display(), new.root.display());
    let of = |p| run_child(Child { exe: exe.to_path_buf(), p, memory: guard::memory() }.cmd(None).env(PEERS, &peers).env(TARGET, target));
    (of(old), of(new))
}

// Funkcje ze specyfikacji, przez które widać zmianę w funkcji `name`: ona sama i jej najbliżsi wywołujący.
fn seen_from(env: &Env, callers: &HashMap<String, BTreeSet<String>>, name: &str) -> Vec<String> {
    let mut out = vec![];
    let mut seen = HashSet::from([name.to_string()]);
    let mut now = vec![name.to_string()];
    while !now.is_empty() && out.len() < 3 {
        out.extend(now.iter().filter(|n| *n != "main" && env.fns.get(*n).is_some_and(|f| f.spec.is_some())).cloned());
        let next: Vec<String> = now.iter().filter_map(|n| callers.get(n)).flatten().cloned().collect();
        now = next.into_iter().filter(|n| seen.insert(n.clone())).collect();
    }
    out.truncate(3);
    out
}

fn callers(env: &Env) -> HashMap<String, BTreeSet<String>> {
    let mut out: HashMap<String, BTreeSet<String>> = HashMap::new();
    for (name, info) in &env.fns {
        let Some(b) = info.body() else { continue };
        each_node(&mut b.clone(), &mut |n| {
            if let Node::Expr(Expr { kind: ExprKind::Call { name: f, .. } | ExprKind::Ident(f), .. }) = n
                && env.fns.contains_key(f)
            {
                out.entry(f.clone()).or_default().insert(name.clone());
            }
        });
    }
    out
}

pub fn run(p: &Project, env: &Env) -> Result<Asked, String> {
    let t0 = Instant::now();
    let o = mutate::run(p, env, Default::default())?;
    let limit = t0.elapsed().max(Duration::from_secs(2)) * 2;
    std::fs::create_dir_all(p.root.join(".sowa")).map_err(|e| format!("{}: {}", p.root.display(), e))?;
    let ch = Child { exe: std::env::current_exe().map_err(|e| format!("sowa: {}", e))?, p, memory: o.memory };
    let threads = guard::at_once(o.memory);
    let callers = callers(env);
    let from: Vec<Vec<String>> = o.survived.iter().map(|m| seen_from(env, &callers, &m.fname)).collect();
    // Wszystkie funkcje ze specyfikacji, bo reguła o ułamkach grosza nie zależy od mutantów.
    let spec: Vec<String> = env
        .fns
        .iter()
        .filter(|(n, f)| f.spec.is_some() && *n != "main" && !f.is_foreign())
        .map(|(n, _)| n.clone())
        .collect();
    let base: HashMap<String, Cases> = spec.iter().cloned().zip(parallel(spec.len(), |i| ch.cases(&spec[i], None))).collect();
    // Dla każdego mutanta najbliższa funkcja, w której widać różnicę.
    let mut seen: Vec<Option<(String, Cases)>> = o.survived.iter().map(|_| None).collect();
    for step in 0..3 {
        let left: Vec<(usize, &String)> = (0..seen.len()).filter(|i| seen[*i].is_none()).filter_map(|i| Some((i, from[i].get(step)?))).collect();
        let got = mutants_at_once(threads, left.len(), |j| ch.cases(left[j].1, Some(o.survived[left[j].0].k)));
        for ((i, f), m) in left.iter().zip(got) {
            let b = &base[*f];
            if m.iter().any(|(k, m)| compare(b, *k, m).is_some()) {
                seen[*i] = Some((f.to_string(), m));
            }
        }
    }
    let mut qs = vec![];
    for (f, b) in &base {
        let muts: Vec<(usize, &Cases)> = seen.iter().enumerate().filter_map(|(i, s)| s.as_ref().filter(|s| s.0 == *f).map(|s| (i, &s.1))).collect();
        qs.extend(questions(f, b, muts));
        qs.extend(fraction(p, f, b));
    }
    // Kolejne pytanie o tę samą funkcję czeka, aż padnie pierwsze o każdą inną.
    qs.sort_by(|a, b| (a.rank, usize::MAX - a.kills.len(), a.cost, &a.fname).cmp(&(b.rank, usize::MAX - b.kills.len(), b.cost, &b.fname)));
    let mut nth: HashMap<String, usize> = HashMap::new();
    let mut order: Vec<(usize, Question)> = qs
        .into_iter()
        .map(|q| {
            let n = nth.entry(q.fname.clone()).or_default();
            *n += 1;
            (q.rank + *n - 1, q)
        })
        .collect();
    order.sort_by_key(|(k, _)| *k);
    let ok = mutants_at_once(threads, order.len(), |i| ch.holds(&order[i].1, i, &o.survived, limit));
    let questions = order.into_iter().zip(ok).filter(|(_, ok)| *ok).map(|((_, q), _)| q).collect();
    Ok(Asked { questions, survived: o.survived, total: o.total })
}

// Sprawdzenie, które dla przypadku k odróżnia mutanta. Dane mogą być inne, gdy mutacja zmieniła funkcję,
// która tworzy argument albo stoi w warunku typu.
fn compare(b: &Cases, k: u32, m: &Case) -> Option<Check> {
    let c = b.get(&k).filter(|c| c.args == m.args)?;
    check(c.out.as_ref().ok()?, m)
}

// Najmniej pytań, które wykrywają wszystkie te mutanty: za każdym razem przykład, który wykrywa ich najwięcej.
fn questions(f: &str, b: &Cases, mut muts: Vec<(usize, &Cases)>) -> Vec<Question> {
    let mut out = vec![];
    while !muts.is_empty() {
        let mut all: BTreeSet<(u32, Check)> = BTreeSet::new();
        for (_, cases) in &muts {
            all.extend(cases.iter().filter_map(|(k, m)| Some((*k, compare(b, *k, m)?))));
        }
        let best = all
            .into_iter()
            .filter_map(|(k, ck)| {
                let r = b[&k].out.as_ref().ok()?;
                let hit: Vec<usize> = (0..muts.len()).filter(|i| muts[*i].1.get(&k).is_some_and(|m| m.args == b[&k].args && ck.fails(r, m))).collect();
                let (lines, of, _) = ck.example(&b[&k], r);
                let long = lines.iter().map(|l| 10 + l.chars().count()).sum::<usize>() + of.chars().count();
                Some((hit, k, ck, b[&k].cost + long / 5))
            })
            .max_by_key(|(hit, k, _, cost)| (hit.len(), usize::MAX - cost, u32::MAX - k));
        let Some((hit, k, ck, cost)) = best else { break };
        let c = &b[&k];
        let r = c.out.as_ref().ok().unwrap();
        let path = if let Check::Eq(p) = &ck { p.clone() } else { String::new() };
        // Wynik innego mutanta niż ten, który kończy się błędem programu, mówi człowiekowi więcej.
        let first = hit.iter().map(|i| &muts[*i].1[&k]).min_by_key(|m| m.out.is_err()).unwrap();
        let (other, rank) = match &first.out {
            Err(m) => (t!("program error: {}", "błąd programu: {}", cut(m, SHORT)), 2),
            Ok(o) => {
                let x = o.get(&path).unwrap_or(&o[""]);
                (x.shown.clone(), if o[""].kind != r[""].kind || r[&path].kind == "Bool" || x.kind != r[&path].kind { 0 } else { 1 })
            }
        };
        let (lines, of, expect) = ck.example(c, r);
        out.push(Question {
            fname: f.into(),
            lines,
            of,
            expect,
            kills: hit.iter().map(|i| muts[*i].0).collect(),
            result: r[&path].shown.clone(),
            other: Some(other),
            rank,
            cost,
        });
        let mut i = 0;
        muts.retain(|_| {
            i += 1;
            !hit.contains(&(i - 1))
        });
    }
    out
}

// Kroki testów z tests/.
fn case_steps(p: &Project) -> impl Iterator<Item = &Vec<Stmt>> {
    let fns = p.tests.iter().flat_map(|f| &f.items).filter_map(|it| if let Item::Fn(d) = it { Some(d) } else { None });
    fns.flat_map(|d| &d.examples).map(|e| &e.stmts).chain(p.tests.iter().flat_map(|f| &f.tests).map(|t| &t.stmts))
}

// Ułamek grosza po kropce, np. 5.005.
fn below_cent(t: &str) -> bool {
    t.split(|c: char| !c.is_ascii_digit() && c != '.').any(|n| n.split_once('.').is_some_and(|(a, b)| !a.is_empty() && b.len() > 2))
}

// Kwota z ułamkiem grosza z kwot co do grosza. Mutacje tego nie pokażą, bo w kodzie nie ma zaokrąglenia,
// które dałoby się zmienić. Pytanie znika, gdy któryś przykład tej funkcji ma już taki wynik.
fn fraction(p: &Project, f: &str, b: &Cases) -> Option<Question> {
    let settled = |s: &[Stmt]| {
        let mut calls = false;
        let mut cents = false;
        each_node(&mut s.to_vec(), &mut |n| {
            if let Node::Expr(e) = n {
                match &e.kind {
                    ExprKind::Call { name, .. } => calls |= name == f,
                    ExprKind::Dec(t) => cents |= below_cent(t),
                    _ => {}
                }
            }
        });
        calls && cents
    };
    let examples = p.files.iter().flat_map(|f| &f.items).filter_map(|it| if let Item::Fn(d) = it { Some(&d.examples) } else { None });
    if examples.flatten().any(|e| settled(&e.stmts)) || p.docs.iter().flat_map(|m| &m.stmts).flatten().any(|s| settled(s)) || case_steps(p).any(|s| settled(s)) {
        return None;
    }
    let (c, path, cost) = b
        .values()
        .filter(|c| !below_cent(&c.args))
        .filter_map(|c| {
            let r = c.out.as_ref().ok()?;
            let (path, _) = r.iter().find(|(_, x)| x.kind == "Money" && below_cent(&x.src))?;
            Some((c, path.clone(), c.cost))
        })
        .min_by_key(|(_, _, cost)| *cost)?;
    let r = c.out.as_ref().ok()?;
    let (lines, of, expect) = Check::Eq(path.clone()).example(c, r);
    Some(Question { fname: f.into(), lines, of, expect, kills: vec![], result: r[&path].shown.clone(), other: None, rank: 1, cost })
}

// ---------- raport ----------

// Opis funkcji: jej desc i akapit z docs/, który ją wymienia albo stoi pierwszy w sekcji.
fn described(p: &Project, d: &FnDecl) -> Vec<(String, String)> {
    let mut out = vec![];
    for x in &d.directives {
        let t = x.text.trim();
        if x.kind == "desc" {
            out.push(("desc".into(), t.split_whitespace().collect::<Vec<_>>().join(" ")));
        } else if x.kind == "doc" {
            let (rel, anchor) = t.split_once('#').unwrap_or((t, ""));
            if let Some(par) = p.docs.iter().find(|m| m.rel == rel).and_then(|m| paragraph(p, m, anchor, &d.name)) {
                out.push((t.to_string(), par));
            }
        }
    }
    out
}

fn paragraph(p: &Project, md: &MdFile, anchor: &str, fname: &str) -> Option<String> {
    let text = std::fs::read_to_string(p.root.join(&p.docs_dir).join(&md.rel)).ok()?;
    let from = md.headings.iter().find(|(a, _)| a == anchor).map_or(0, |(_, l)| *l);
    let to = md.headings.iter().map(|(_, l)| *l).find(|l| *l > from).map_or(usize::MAX, |l| l - 1);
    let link = format!("{{{}}}", fname);
    let mut pars = vec![String::new()];
    let mut code = false;
    for (i, l) in text.lines().enumerate().map(|(i, l)| (i + 1, l.trim())) {
        if i <= from || i > to {
            continue;
        }
        code ^= l.starts_with("```");
        if l.is_empty() || code || l.starts_with("```") || l.starts_with('#') {
            pars.push(String::new());
        } else {
            // Punkt listy to osobny akapit, a bez wzmianki o funkcji niczego o niej nie mówi.
            if l.starts_with("- ") {
                pars.push(String::new());
            }
            let par = pars.last_mut().unwrap();
            if !par.is_empty() {
                par.push(' ');
            }
            par.push_str(l);
        }
    }
    pars.retain(|x| !x.is_empty());
    let par = pars.iter().find(|x| x.contains(&link)).or_else(|| pars.iter().find(|x| !x.ends_with(':') && !x.starts_with("- ")))?;
    Some(cut(&par.trim_start_matches("- ").replace(['{', '}'], ""), 400))
}

pub fn text(p: &Project, env: &Env, a: &Asked) -> String {
    let mut s = String::new();
    let shown = a.questions.len().min(SHOWN);
    let covered: usize = a.questions.iter().map(|q| q.kills.len()).sum();
    if shown == 0 {
        s.push_str(&t!("{}: no questions about the spec\n", "{}: nie mam pytań do specyfikacji\n", p.name));
    }
    for (i, q) in a.questions.iter().take(SHOWN).enumerate() {
        let (d, f) = env.fns[&q.fname].spec.unwrap();
        s.push_str(&format!("{}. {}  {}:{}\n", i + 1, q.fname, f.path, d.line));
        for (from, t) in described(p, d) {
            s.push_str(&format!("   {}: „{}”\n", from, t));
        }
        s.push_str(tr("\n   For this input:\n", "\n   Przy takich danych:\n"));
        for l in q.lines.iter().chain([&q.of]) {
            s.push_str(&format!("     {}\n", l));
        }
        s.push_str(&t!("   the result is {}. ", "   wynik to {}. ", q.result));
        match &q.other {
            Some(o) => {
                let m = &a.survived[q.kills[0]];
                s.push_str(&t!("No test checks this: after changing {} in {}:{}\n   the result is {}, and the tests still pass.\n",
                    "Żaden test tego nie sprawdza: po zmianie {} w {}:{}\n   wynik to {}, a testy dalej przechodzą.\n", m.desc, m.file, m.line, o));
                s.push_str(tr("   Is the current result right?\n", "   Czy obecny wynik jest dobry?\n"));
            }
            None => s.push_str(tr("This amount has a fraction of a grosz.\n   Should it stay, or should it be rounded?\n",
                "To kwota z ułamkiem grosza.\n   Czy tak ma zostać, czy trzeba ją zaokrąglić?\n")),
        }
        let ex = q.example();
        // Czwarty przykład i długi scenariusz należą do docs/ albo do tests/ (te same granice co w sowa check).
        let more = d.examples.len() + d.properties.len() >= 3 || ex.len() > 5;
        let doc = d.directives.iter().find(|x| x.kind == "doc").filter(|_| more);
        let to = match doc {
            Some(x) => t!("to {}/{}", "w {}/{}", p.docs_dir, x.text.trim()),
            None if more => t!("to {}/{}.sowa under {}", "w {}/{}.sowa pod {}", p.tests_dir, f.module, d.signature()),
            None => t!("under fn {} in {}", "pod fn {} w {}", d.name, f.path),
        };
        s.push_str(&t!("\n   If the result is right, add this {}:\n", "\n   Jeśli wynik jest dobry, dopisz {}:\n", to));
        let (head, pad, tail) = match (doc, &ex[..]) {
            (Some(_), _) => ("```sowa\n", "     ", "     ```\n"),
            (_, [one]) if one.chars().count() <= WIDE => ("example ", "", ""),
            _ => ("example\n", "       ", ""),
        };
        s.push_str(&format!("     {}", head));
        ex.iter().for_each(|l| s.push_str(&format!("{}{}\n", pad, l)));
        s.push_str(tail);
        s.push_str(tr("   If not, add this example with the right result and fix the code in impl/.\n\n",
            "   Jeśli nie, dopisz ten przykład z dobrym wynikiem i popraw kod w impl/.\n\n"));
    }
    let left = a.questions.len() - shown;
    if left > 0 {
        s.push_str(&t!("{} more. You will see them after you answer the ones above.\n", "Jeszcze {}. Zobaczysz je po odpowiedzi na te powyżej.\n", plural(left, ["question", "questions"], ["pytanie", "pytania", "pytań"])));
    }
    let blind = a.survived.len() - covered;
    s.push_str(&t!("mutations caught by tests: {} of {}", "mutacje wykryte przez testy: {} z {}", a.total - a.survived.len(), a.total));
    if !a.survived.is_empty() {
        s.push_str(&t!("; the questions cover {} of the remaining {}", "; pytania obejmują {} z {} pozostałych", covered, a.survived.len()));
    }
    s.push('\n');
    if blind > 0 {
        s.push_str(tr("For the rest there is no simple example that shows the difference. sowa test --mutate lists them.\n",
            "Dla reszty nie mam prostego przykładu, który pokazuje różnicę. Listę daje sowa test --mutate.\n"));
    }
    s
}
