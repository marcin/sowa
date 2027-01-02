// Dowody: przejście przez kod na nieznanych danych zamiast na przykładowych.
//
// prove (sowa review): czy warunek w typie wyniku zachodzi zawsze, więc runtime nigdy go nie odrzuci.
// proof (sowa check): czy twierdzenie `proof` zachodzi dla wszystkich danych z typów parametrów.
//
// Run idzie jedną ścieżką naraz. Liczby są wielomianami nad nieznanymi, a to, co o nich wiadomo, stoi
// w facts: warunki typów, warunki `if` i `match` na wybranej gałęzi, wzory na obcięcie i zaokrąglenie.
// Gdy z faktów nie wynika, w którą stronę pójdzie `if`, branch wybiera jedną i zapisuje wybór w trace,
// a paths powtarza całe przejście dla drugiej. Pytania do solvera też są w trace, więc wspólny
// początek ścieżek kosztuje tylko przejście po kodzie.
//
// W prove to, co runtime i tak sprawdza (typ argumentu, pole rekordu, dzielnik), wolno założyć, bo gdy
// się nie zgadza, program przerywa błędem i nic nie zwraca. W proof każdą taką rzecz trzeba udowodnić.
// Do ciała funkcji z pętlą, uprawnieniem albo rekurencją Run nie wchodzi: jej wynik to nieznana wartość
// z typu wyniku, ta sama dla tych samych argumentów. Warunku tego typu pilnuje runtime.

use crate::runtime::{pl, tr};
use crate::algebra::{F, Poly, Rat, Rel, World};
use crate::ast::{self, *};
use crate::cases::{Case, cases};
use crate::env::is_cap;
use crate::env::{BUILTIN_RECORDS, BUILTIN_TRY, BUILTIN_UNIONS, CAPS, Env, FnInfo, IO_METHODS, builtin_fn, named};
use crate::project::Project;
use crate::runtime::{self as rt, V};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;
use std::mem::replace;
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

// Limity w krokach, a nie w czasie, żeby wynik nie zależał od szybkości komputera.
const WORK: u64 = 1_000_000;
const PATHS: usize = 2048;
const DEPTH: usize = 10;
// Lista stałych do tej długości jest tabelką: z at(lista, i) wiadomo, co stoi na której pozycji.
const TABLE: usize = 40;
fn many() -> &'static str {
    tr("too many cases to check", "za dużo przypadków do sprawdzenia")
}

// None: funkcja nie ma ciała w impl/ albo warunku w typie wyniku.
pub fn prove<'e, 'a>(env: &'e Env<'a>, name: &str) -> Option<bool> {
    let info = env.fns.get(name)?;
    let (d, body, ret) = (info.decl(), info.body()?, info.decl().ret.as_ref()?);
    if ret.alts().iter().all(|t| env.flatten(t).1.is_empty()) {
        return None;
    }
    if crate::rustlib::called(body).is_some() {
        return Some(false);
    }
    let go = |r: &mut Run<'e, 'a>| {
        r.params(d);
        let ret = r.close(ret, &r.vars.clone());
        let alts = r.alts_of(&ret);
        r.stack.push(name.to_string());
        if let Err(Stop::Return(Some(v))) = r.block(body) {
            // Rodzaju wyniku pilnuje sprawdzanie typów, ale warunków w elementach listy już nie.
            let kinds = alts.iter().map(|a| r.kind(&v, &Alt { args: vec![], ..a.clone() })).collect();
            r.assume(F::or(kinds));
            let f = r.fits(&v, &alts);
            if !r.proves(&f) {
                r.fail(String::new());
            }
        }
    };
    // Najpierw sam kod funkcji i typy wyników wołanych funkcji, potem także ich ciała.
    Some([false, true].into_iter().any(|inline| Run::new(env, false, inline).explore(&go).is_ok()))
}

// Linie `proof` z całego projektu, dla których nie ma dowodu, każda z powodem.
pub fn unproved<'a>(p: &'a Project, env: &Env<'a>) -> Vec<(Case<'a>, String)> {
    let why = |c: &Case| match c.stmts {
        [Stmt::Expr { expr, .. }] => proof(env, env.fns[&c.fname].decl(), expr).err(),
        _ => None,
    };
    let claims = cases(env, p).into_iter().filter(|c| c.kind == "proof");
    let mut out: Vec<(Case, String)> = claims.filter_map(|c| why(&c).map(|w| (c, w))).collect();
    out.sort_by(|(a, _), (b, _)| (&a.file, a.line).cmp(&(&b.file, b.line)));
    out
}

// Co `sowa check` mówi o warunkach typów.
#[derive(Default)]
pub struct Misfits {
    // wartość nigdy nie spełnia warunku, więc program w tym miejscu zawsze się przerwie
    pub broken: Vec<Diag>,
    // nie wiadomo, czy spełnia
    pub unsure: Vec<Diag>,
}

// Warunki typów w funkcjach projektu: argumenty wywołań, pola rekordów i wyniki. Run idzie przez kod
// tak jak w prove, czyli zakłada to, czego pilnuje runtime. Warunek jest złamany na pewno dopiero wtedy,
// gdy przeczy mu każda ścieżka, która dochodzi do tego miejsca: pojedyncza może być niemożliwa, tylko
// solver o tym nie wie. Wynik, o którym nic nie wiadomo, pokazuje sowa review.
pub fn misfits(env: &Env) -> Misfits {
    let own = |i: &&FnInfo| !i.is_foreign() && !i.is_test() && i.body().is_some_and(|b| crate::rustlib::called(b).is_none());
    let fns: Vec<(&String, &FnInfo)> = env.fns.iter().filter(|(_, i)| own(i)).collect();
    let takes = Run::new(env, false, false).takes();
    let next = AtomicUsize::new(0);
    let found = Mutex::new(vec![]);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(fns.len());
    std::thread::scope(|s| {
        for _ in 0..threads {
            let work = || {
                while let Some((name, info)) = fns.get(next.fetch_add(1, Relaxed)) {
                    let out = misfits_in(env, &takes, name, info);
                    found.lock().unwrap().push(out);
                }
            };
            std::thread::Builder::new().stack_size(crate::vm::NATIVE).spawn_scoped(s, work).unwrap();
        }
    });
    let mut out = Misfits::default();
    for m in found.into_inner().unwrap() {
        out.broken.extend(m.broken);
        out.unsure.extend(m.unsure);
    }
    for ds in [&mut out.broken, &mut out.unsure] {
        ds.sort_by(|a, b| (&a.file, a.line, &a.msg).cmp(&(&b.file, b.line, &b.msg)));
        ds.dedup_by(|a, b| (&a.file, a.line, &a.msg) == (&b.file, b.line, &b.msg));
    }
    out
}

// Co przyjmuje wartości z warunkiem w typie: funkcje, rekordy i warianty, a dla with nazwy pól, bo o rekordzie
// decyduje tam dopiero wartość. Liczone raz, a nie przy każdym wywołaniu w kodzie.
struct Takes<'e> {
    calls: HashSet<&'e str>,
    fields: HashSet<String>,
}

impl Takes<'_> {
    fn has(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Call { name, .. } => self.calls.contains(&name[..]),
            ExprKind::With { fields, .. } => fields.iter().any(|(f, _)| self.fields.contains(f)),
            _ => false,
        }
    }
}

fn misfits_in<'e, 'a>(env: &'e Env<'a>, takes: &Takes, name: &str, info: &'e FnInfo<'a>) -> Misfits {
    let mut out = Misfits::default();
    let (d, body, file) = (info.decl(), info.body().expect("ciało"), &info.imp.expect("impl").1.path);
    let ret = d.ret.as_ref().filter(|t| Run::new(env, false, false).has_conds(t));
    let mut calls = vec![];
    each_expr(body, &mut |e| calls.extend(takes.has(e).then_some(e)));
    if calls.is_empty() && ret.is_none() {
        return out;
    }
    let go = |r: &mut Run<'e, 'a>| {
        r.params(d);
        let ret = ret.map(|t| (r.close(t, &r.vars.clone()), t)).map(|(c, t)| (r.alts_of(&c), t));
        r.stack.push(name.to_string());
        if let (Err(Stop::Return(Some(v))), Some((alts, t))) = (r.block(body), ret) {
            let f = r.fits(&v, &alts);
            r.site = r.line;
            r.look(&Place { who: name, kind: Kind::Result, name: "", ty: t }, &f);
        }
    };
    let watched = |open: Option<Vec<(usize, String)>>| {
        let inline = open.is_some();
        let mut r = Run::new(env, false, inline);
        r.watch = Some(Watch::new());
        if inline {
            (r.w, r.most) = (World::new(WORK / 20), PATHS / 16);
        }
        r.open_sites = open.unwrap_or_default();
        let all = r.explore(&go).is_ok();
        let settled = r.settled();
        (r.watch.filter(|_| all || settled), settled)
    };
    // Najpierw sam kod funkcji i typy wyników wołanych funkcji. Ich ciała tylko wtedy, gdy to nie starczyło.
    let (Some(mut seen), _) = watched(None) else {
        if !calls.is_empty() {
            out.unsure.push(Diag::new(file, d.line, t!("{}: {}, so only the program checks the conditions in types here", "{}: {}, więc warunków w typach pilnuje tu dopiero program", name, many())));
        }
        return out;
    };
    let open: Vec<_> = seen.iter().filter(|(_, l)| !l.ok && !l.bad).map(|(at, _)| at.clone()).collect();
    if open.iter().any(|(_, at)| !at.is_empty()) && let (Some(more), settled) = watched(Some(open)) {
        for (k, l) in &mut seen {
            // Miejsce, do którego z ciałami funkcji nic już nie dochodzi, jest nieosiągalne.
            let m = more.get(k);
            if let Some(m) = m && !m.ok {
                l.what.clone_from(&m.what);
            }
            // Reszty ścieżek już nie przejrzał, więc wie tylko, co opisać.
            if settled {
                continue;
            }
            (l.ok, l.bad) = (l.ok || m.is_none_or(|m| m.ok), l.bad || m.is_some_and(|m| m.bad));
        }
    }
    for e in calls {
        let args: Vec<(&str, &Expr)> = match &e.kind {
            ExprKind::Call { name, args } => {
                let (ps, mut n) = (env.fns.get(name).map_or(&[][..], |i| &i.decl().params), 0..);
                let at = |a: &'_ Arg| a.name.clone().or_else(|| Some(ps.get(n.next()?)?.name.clone()));
                let names: Vec<Option<String>> = args.iter().map(at).collect();
                for (at, a) in names.into_iter().zip(args) {
                    at.and_then(|at| seen.get(&(site(e), at))).inspect(|l| l.tell(&mut out, file, e.line, &a.value));
                }
                continue;
            }
            ExprKind::With { fields, .. } => fields.iter().map(|(f, v)| (&f[..], v)).collect(),
            _ => continue,
        };
        for (at, v) in args {
            seen.get(&(site(e), at.into())).inspect(|l| l.tell(&mut out, file, e.line, v));
        }
    }
    for ((line, at), l) in &seen {
        if at.is_empty() && l.bad {
            out.broken.push(Diag::new(file, *line, t!("{}, but what it returns here never fits", "{}, a to, co tu zwraca, nigdy nie pasuje", l.what)));
        }
    }
    out
}

enum Kind {
    Param,
    Field,
    // Pole w with. O typie decyduje tam dopiero wartość, więc na każdej ścieżce może być inny.
    Changed,
    Result,
}

// Miejsce, w które wchodzi wartość. Wynik nie ma nazwy.
struct Place<'t> {
    who: &'t str,
    kind: Kind,
    name: &'t str,
    ty: &'t TypeExpr,
}

// Warunek w jednym miejscu kodu: czy zachodzi na każdej ścieżce i czy na każdej jest złamany.
struct Look {
    ok: bool,
    bad: bool,
    what: String,
}

// Klucz to wywołanie (site) i nazwa parametru albo pola, a przy wyniku linia i pusta nazwa.
type Watch = HashMap<(usize, String), Look>;

impl Look {
    fn tell(&self, out: &mut Misfits, file: &str, line: usize, v: &Expr) {
        if self.bad {
            out.broken.push(Diag::new(file, line, t!("{}, but {} never fits", "{}, a {} nigdy nie pasuje", self.what, v)));
        } else if !self.ok {
            out.unsure.push(Diag::new(file, line, t!("{}, and it is not known whether {} fits", "{}, a nie wiadomo, czy {} pasuje", self.what, v)));
        }
    }
}

// Err mówi, czego nie udało się udowodnić.
fn proof(env: &Env, d: &FnDecl, claim: &Expr) -> Result<(), String> {
    let mut run = Run::new(env, true, true);
    let what = t!("cannot prove that this always holds: {}", "nie umiem udowodnić, że zawsze {}", claim);
    // Przy warunkach, które sobie przeczą, dowód ma każde twierdzenie.
    let real = Cell::new(false);
    let out = run.explore(&|r| {
        r.params(d);
        let ok = match r.test(claim) {
            Ok(f) => r.proves(&f),
            Err(stop) => matches!(stop, Stop::Cut),
        };
        if !ok {
            r.fail(what.clone());
        }
        real.set(real.get() || !r.holds(&F::False));
    });
    if out.is_ok() && !real.get() {
        return Err(tr("the proof checks nothing, because no input meets the conditions in the types",
            "proof niczego nie sprawdza, bo żadne dane nie spełniają warunków w typach").into());
    }
    out.map_err(|why| {
        let why = if why == many() { format!("{}; {}", what, many()) } else { why };
        let loose = run.loose.iter().map(|(f, why)| t!("; about the result of {} only its type is known, because the function {}", "; o wyniku {} wiadomo tylko to, co mówi jego typ, bo funkcja {}", f, why));
        why + &loose.collect::<String>() + tr("\n    fix the code, narrow the parameter type or change proof to property", "\n    popraw kod, zawęź typ parametru albo zamień proof na property")
    })
}

#[derive(Clone, Debug)]
enum Val {
    // Int albo Money; money mówi też, jak się dzieli
    Num { p: Poly, money: bool },
    Float(String),
    Bool(F),
    Str(Vec<Part>),
    List(Vec<Val>),
    // rekord albo wariant, którego pola są znane
    Ctor { name: String, fields: Vec<(String, Val)> },
    // lista nieznanej długości, na przykład z map: co wiadomo o dowolnym elemencie; of to jego symbol
    Each { key: String, of: String, items: Rc<Vec<Item>> },
    // wartość, o której wiadomo, jakiego jest typu
    Term { key: String, alts: Rc<Vec<Alt>> },
    Unknown(String),
}

#[derive(Clone, Debug, PartialEq)]
enum Part {
    Lit(String),
    Key(String),
}

type Scope = HashMap<String, Val>;
// Jedna z możliwości dla elementu listy: fakty, przy których zachodzi, i wartość.
type Item = (Vec<F>, Val);

// Jedna alternatywa typu po rozwinięciu nazw: typ bazowy i warunki.
#[derive(Clone, Debug)]
struct Alt {
    head: String,
    args: Vec<TypeExpr>,
    conds: Vec<Expr>,
}

impl Alt {
    fn text(&self) -> String {
        let args: Vec<String> = self.args.iter().map(|a| a.to_string()).collect();
        let conds: Vec<String> = self.conds.iter().map(Alt::cond).collect();
        format!("{}<{}>({})", self.head, args.join(", "), conds.join(" && "))
    }

    fn cond(c: &Expr) -> String {
        canon(c, |_| None)
    }

    // Lista albo słownik, o których wiadomo tylko tyle, że nic do nich nie doszło.
    fn is_empty(&self) -> bool {
        self.args.is_empty() && ["List", "Map"].contains(&&self.head[..])
    }
}

impl Val {
    // Ten sam klucz to ta sama wartość.
    fn key(&self) -> String {
        match self {
            Val::Num { p, money } => format!("{{{}}}{}", p.key(), if *money { "m" } else { "" }),
            Val::Float(k) | Val::Unknown(k) | Val::Term { key: k, .. } | Val::Each { key: k, .. } => k.clone(),
            Val::Bool(F::Opaque(k, true)) => k.clone(),
            Val::Bool(f) => format!("{:?}", f),
            Val::Str(ps) if ps.is_empty() => "\"\"".into(),
            Val::Str(ps) => {
                let ps: Vec<String> = ps.iter().map(|p| if let Part::Lit(s) = p { quote(s) } else { p.key().to_string() }).collect();
                ps.join("+")
            }
            Val::List(xs) => format!("[{}]", keys(xs)),
            Val::Ctor { name, fields } if fields.is_empty() => name.clone(),
            Val::Ctor { name, fields } => {
                let fs: Vec<String> = fields.iter().map(|(f, v)| format!("{}: {}", f, v.key())).collect();
                format!("{}({})", name, fs.join(", "))
            }
        }
    }

    fn text(s: &str) -> Val {
        Val::Str(if s.is_empty() { vec![] } else { vec![Part::Lit(s.into())] })
    }

    fn literal(&self) -> Option<&str> {
        match self {
            Val::Str(ps) => match &ps[..] {
                [] => Some(""),
                [Part::Lit(s)] => Some(s),
                _ => None,
            },
            _ => None,
        }
    }

    fn int(&self) -> Option<i128> {
        match self {
            Val::Num { p, .. } => p.as_const().filter(|r| r.1 == 1).map(|r| r.0),
            _ => None,
        }
    }
}

impl Part {
    fn key(&self) -> &str {
        match self {
            Part::Lit(s) | Part::Key(s) => s,
        }
    }
}

// Zapis wyrażenia z kluczami wartości w miejscu zmiennych i liczb. Ten sam zapis to ta sama wartość,
// także gdy raz 2 jest liczbą całkowitą, a raz kwotą.
fn canon(e: &Expr, key: impl Fn(&str) -> Option<String>) -> String {
    let mut e = e.clone();
    // W warunku typu value to co innego niż value na zewnątrz.
    node_expr(&mut e, &mut |n| {
        if let Node::Type(TypeExpr::Name { cond: Some(c), .. }) = n {
            node_expr(c, &mut |n| match n {
                Node::Expr(Expr { kind: ExprKind::Ident(n), .. }) if n == VALUE => n.push('\''),
                _ => {}
            });
        }
    });
    // Nazwy z lambd i bloków w środku. Taka sama mogła zostać po bloku, który już się skończył.
    let inner = bound(&mut e);
    node_expr(&mut e, &mut |n| {
        let Node::Expr(e) = n else { return };
        // Zapis pomija treść bloku, a od niej też zależy wartość.
        let block = |ss: &[Stmt]| Expr { kind: ExprKind::Ident(format!("{:?}", ss)), line: 0 };
        let known = match &mut e.kind {
            ExprKind::Ident(n) if !inner.contains(n) => key(n),
            ExprKind::As { alt: Some(alt), .. } => {
                if let ast::Alt::Block(ss) = &**alt {
                    **alt = ast::Alt::Value(block(ss));
                }
                None
            }
            ExprKind::Lambda { body, .. } => {
                if let LambdaBody::Block(ss) = body {
                    *body = LambdaBody::Expr(Box::new(block(ss)));
                }
                None
            }
            k => number(k).map(|v| v.key()),
        };
        if let Some(k) = known {
            e.kind = ExprKind::Ident(format!("⟨{}⟩", k));
        }
    });
    e.to_string()
}

// Nazwy, które wyrażenie wprowadza samo: parametry lambd i to, co powstaje w blokach.
fn bound(e: &mut Expr) -> HashSet<String> {
    let mut out = HashSet::new();
    node_expr(e, &mut |n| match n {
        Node::Expr(Expr { kind: ExprKind::Lambda { param: n, .. }, .. }) | Node::Pat(Pat::Bind(n) | Pat::Name { bind: Some(n), .. }, _) => {
            out.insert(n.clone());
        }
        _ => {}
    });
    each_block(e, &mut |s| {
        if let Stmt::Set { name, .. } | Stmt::For { var: name, .. } = s {
            out.insert(name.clone());
        }
    });
    out
}

// Int w miejscu, gdzie runtime daje Float.
fn widen(v: Val) -> Val {
    let int = match &v {
        Val::Num { money, .. } => !money,
        Val::Term { alts, .. } => alts.iter().any(|a| a.head == "Int"),
        Val::Unknown(_) => true,
        _ => false,
    };
    match &v {
        _ if !int => v,
        Val::Num { .. } => Val::Float(format!("float({})", v.key())),
        _ => Val::Unknown(format!("float({})", v.key())),
    }
}

fn number(e: &ExprKind) -> Option<Val> {
    match e {
        ExprKind::Int(n) => Some(Val::Num { p: Poly::int(*n as i128), money: false }),
        ExprKind::Dec(s) => Some(Rat::dec(s).map_or_else(|| Val::Unknown(s.clone()), |r| Val::Num { p: Poly::konst(r), money: true })),
        ExprKind::Float(s) => Some(Val::Float(s.clone())),
        _ => None,
    }
}

// Stała Float albo Int. Porównanie dwóch stałych to w programie porównanie tych samych f64, więc jego wynik
// jest pewny. Działań na stałych (`0.1 + 0.2`) tu nie ma.
fn float(v: &Val) -> Option<f64> {
    let k = match v {
        Val::Float(_) | Val::Num { money: false, .. } => v.key(),
        _ => return None,
    };
    // Klucz stałej to `0.5`, `-(0.5)`, `3` albo `float(-3)`, a zmienna `inf` nie może udawać liczby.
    let (minus, k) = k.strip_prefix("-(").and_then(|k| k.strip_suffix(')')).map_or((false, &k[..]), |k| (true, k));
    let k = k.strip_prefix("float(").and_then(|k| k.strip_suffix(')')).unwrap_or(k);
    let n: f64 = k.trim_start_matches('-').starts_with(|c: char| c.is_ascii_digit()).then(|| k.parse().ok())??;
    Some(if minus { -n } else { n })
}

fn keys(vs: &[Val]) -> String {
    vs.iter().map(|v| v.key()).collect::<Vec<_>>().join(", ")
}

// Zgoda i jej brak: p <= 0, p < 0, p == 0. Gdy działanie nie mieści się w i128, zostaje zdanie z samą nazwą.
fn rel(p: Option<Poly>, rel: Rel, key: impl FnOnce() -> String) -> F {
    p.map_or_else(|| F::Opaque(key(), true), |p| F::cmp(p, rel))
}

// Domysł o zmiennej, którą zmienia pętla: liczba albo długość listy lub tekstu nie jest mniejsza niż przed
// pętlą, nie jest większa albo jest nieujemna.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Guess {
    Up,
    Down,
    Natural,
}

impl Guess {
    fn says(self, p: &Poly, from: &Poly) -> F {
        let less = match self {
            Guess::Up => from.sub(p),
            Guess::Down => p.sub(from),
            Guess::Natural => Some(p.clone().neg()),
        };
        less.map_or(F::False, |d| F::cmp(d, Rel::Le))
    }
}

enum Stop {
    Return(Option<Val>),
    // ta ścieżka dalej nie idzie: skończył się obrót pętli albo dowód już się nie udał
    Cut,
}

type Res = Result<Val, Stop>;

#[derive(Clone, Copy)]
enum Step {
    Choice { pick: bool, both: bool },
    Answer(bool),
}

struct Run<'e, 'a> {
    env: &'e Env<'a>,
    strict: bool,
    inline: bool,
    w: World,
    // Każda ścieżka zaczyna od kopii tych czterech, a kopiuje je dopiero zmiana.
    facts: Rc<Vec<F>>,
    // klucze, których fakty już są w facts
    seen: Rc<HashSet<String>>,
    vars: Rc<Scope>,
    // wartości, które stoją w warunkach typów pod swoim kluczem, zobacz close
    names: Rc<Scope>,
    // symbole elementów list, w których lambdach jest teraz Run
    open: Vec<String>,
    // funkcje, w których ciele jest teraz Run, i linia w ostatniej z nich
    stack: Vec<String>,
    line: usize,
    depth: usize,
    fresh: usize,
    // obcięcia i zaokrąglenia: (zaokrąglenie, miejsca, przed, po)
    rounded: Vec<(bool, u32, Poly, Poly)>,
    trace: Vec<Step>,
    at: usize,
    count: usize,
    why: Option<String>,
    loose: BTreeMap<String, &'static str>,
    // zmienne, które w pętli zmieniają rodzaj wartości, więc nic o nich nie wiadomo
    shifty: HashSet<String>,
    again: bool,
    // ile ścieżek wolno sprawdzić
    most: usize,
    // dla misfits: co wyszło w miejscach z warunkiem i w którym z nich jest teraz Run
    watch: Option<Watch>,
    site: usize,
    // dla misfits: domysły o liczbach w pętlach, które się nie potwierdziły, zobacz havoc
    wrong: HashSet<(usize, String, Guess)>,
    retry: bool,
    // typy z deklaracji, zobacz declared
    types: HashMap<usize, Rc<Vec<Alt>>>,
    // dla misfits: miejsca, o których wciąż nic nie wiadomo, zobacz settled
    open_sites: Vec<(usize, String)>,
    // dla misfits: typ, który pusta lista albo pusty słownik dostaje w pętli od pierwszej wartości
    grown: HashMap<(usize, String), Vec<Alt>>,
}

impl<'e, 'a> Run<'e, 'a> {
    fn new(env: &'e Env<'a>, strict: bool, inline: bool) -> Self {
        Run {
            env,
            strict,
            inline,
            w: World::new(WORK),
            facts: Rc::default(),
            seen: Rc::default(),
            vars: Rc::default(),
            names: Rc::default(),
            open: vec![],
            stack: vec![],
            line: 0,
            depth: 0,
            fresh: 0,
            rounded: vec![],
            trace: vec![],
            at: 0,
            count: 0,
            why: None,
            loose: BTreeMap::new(),
            shifty: HashSet::new(),
            again: false,
            most: PATHS,
            watch: None,
            site: 0,
            wrong: HashSet::new(),
            retry: false,
            grown: HashMap::new(),
            types: HashMap::new(),
            open_sites: vec![],
        }
    }

    // ---------- ścieżki ----------

    // Err: pierwszy powód, dla którego dowodu nie ma.
    fn explore(&mut self, go: &dyn Fn(&mut Self)) -> Result<(), String> {
        loop {
            // Poprzednie przejście myliło się co do zmiennych w pętli, więc jego odpowiedzi się nie liczą.
            self.watch = self.watch.take().map(|_| Watch::new());
            self.paths(&mut |r| go(r));
            if let Some(why) = self.why.take() {
                return Err(why);
            }
            if !(replace(&mut self.again, false) | replace(&mut self.retry, false)) {
                return Ok(());
            }
        }
    }

    // Robi to samo każdą możliwą ścieżką, zawsze od tego samego stanu.
    fn paths(&mut self, go: &mut dyn FnMut(&mut Self)) {
        let (trace, at) = (replace(&mut self.trace, vec![]), replace(&mut self.at, 0));
        let (facts, seen, vars, names) = (self.facts.clone(), self.seen.clone(), self.vars.clone(), self.names.clone());
        let rounded = self.rounded.clone();
        let (stack, strict, line, depth) = (self.stack.clone(), self.strict, self.line, self.depth);
        let mut more = true;
        while more {
            self.count += 1;
            go(self);
            if self.count > self.most || self.w.work == 0 {
                self.fail(many().into());
            }
            (self.facts, self.seen, self.vars, self.names) = (facts.clone(), seen.clone(), vars.clone(), names.clone());
            self.rounded.clone_from(&rounded);
            (self.stack, self.strict, self.line, self.depth, self.at) = (stack.clone(), strict, line, depth, 0);
            // Druga strona ostatniego wyboru, w którym jeszcze została.
            let last = self.trace.iter().rposition(|s| matches!(s, Step::Choice { both: true, .. }));
            if let Some(i) = last {
                self.trace.truncate(i);
                self.trace.push(Step::Choice { pick: false, both: false });
            }
            more = last.is_some() && self.why.is_none() && !self.again && !self.settled();
        }
        (self.trace, self.at) = (trace, at);
    }

    // Dalsze ścieżki nic już nie zmienią: w każdym miejscu, o które chodzi, jest już taka, na której nie wiadomo,
    // czy warunek zachodzi.
    fn settled(&self) -> bool {
        let Some(w) = &self.watch else { return false };
        // Miejsce bez nazwy to wynik, a o nim sowa check mówi tylko wtedy, gdy nigdy nie pasuje.
        !self.open_sites.is_empty() && self.open_sites.iter().all(|at| w.get(at).is_some_and(|l| !l.bad && (at.1.is_empty() || !l.ok)))
    }

    fn step(&mut self, ask: impl FnOnce(&mut Self) -> Step) -> Step {
        if self.at == self.trace.len() {
            let s = ask(self);
            self.trace.push(s);
        }
        self.at += 1;
        self.trace[self.at - 1]
    }

    fn holds(&mut self, goal: &F) -> bool {
        self.facts.contains(&F::False) || self.w.proves(&self.facts, goal)
    }

    fn proves(&mut self, goal: &F) -> bool {
        *goal == F::True || matches!(self.step(|r| Step::Answer(r.holds(goal))), Step::Answer(true))
    }

    // Prawda i fałsz warunku to osobne ścieżki, chyba że jedna z nich jest niemożliwa.
    fn branch(&mut self, c: F) -> bool {
        if let F::True | F::False = c {
            return c == F::True;
        }
        let not = c.clone().not();
        let s = self.step(|r| {
            let pick = !r.holds(&not);
            Step::Choice { pick, both: pick && !r.holds(&c) }
        });
        let pick = matches!(s, Step::Choice { pick: true, .. });
        self.assume(if pick { c } else { not });
        pick
    }

    fn assume(&mut self, f: F) {
        match f {
            F::True => {}
            F::And(fs) => fs.into_iter().for_each(|f| self.assume(f)),
            f => Rc::make_mut(&mut self.facts).push(f),
        }
    }

    // To, co w proof trzeba udowodnić, a w prove wolno założyć.
    fn oblige(&mut self, f: F, what: impl FnOnce() -> String) {
        if self.strict && !self.proves(&f) {
            let file = self.stack.last().and_then(|f| self.env.fns[f].imp).map(|(_, f)| &f.path);
            let place = file.map_or(String::new(), |f| format!(" ({}:{})", f, self.line));
            self.fail(t!("cannot prove that {}{}", "nie umiem udowodnić, że {}{}", what(), place));
        }
        self.assume(f);
    }

    // Zapisuje dla misfits, czy zachodzi warunek w miejscu, w którym jest Run. W ciałach wołanych funkcji
    // nie patrzy, bo one mają własne sprawdzenie.
    fn look(&mut self, at: &Place, f: &F) {
        if self.watch.is_none() || self.stack.len() != 1 {
            return;
        }
        if !self.has_conds(at.ty) {
            if matches!(at.kind, Kind::Changed) && *f != F::False {
                self.maybe(at.name);
            }
            return;
        }
        let ok = self.proves(f);
        let bad = *f != F::True && self.proves(&f.clone().not());
        // Zachodzi i nie zachodzi naraz: tej ścieżki nie ma.
        if !(ok && bad) && let Some(w) = &mut self.watch {
            let what = || match at.kind {
                Kind::Param => t!("{} has parameter {}: {}", "{} ma parametr {}: {}", at.who, at.name, at.ty),
                Kind::Field | Kind::Changed => t!("{} has field {}: {}", "{} ma pole {}: {}", at.who, at.name, at.ty),
                Kind::Result => t!("{} has result {}", "{} ma wynik {}", at.who, at.ty),
            };
            let l = w.entry((self.site, at.name.into())).or_insert_with(|| Look { ok: true, bad: true, what: String::new() });
            // To samo pole w with może być w kilku wariantach, a mowa jest o tym, do którego wartość nie pasuje.
            if l.ok && !ok {
                l.what = what();
            }
            (l.ok, l.bad) = (l.ok && ok, l.bad && bad);
        }
    }

    // Na tej ścieżce nic nie mówi, że wartość nie pasuje do pola, więc nie jest to pewne także na innych.
    fn maybe(&mut self, field: &str) {
        if self.stack.len() == 1 && let Some(w) = &mut self.watch {
            w.entry((self.site, field.into())).or_insert(Look { ok: true, bad: true, what: String::new() }).bad = false;
        }
    }

    // Czy jest w typie warunek, którego nie pilnuje zwykłe sprawdzanie typów.
    fn has_conds(&self, t: &TypeExpr) -> bool {
        self.conds_in(t, &mut HashSet::new())
    }

    // Typ może zawierać sam siebie (Tree = Int | List<Tree>), więc do każdej nazwy zagląda raz.
    fn conds_in<'t>(&'t self, t: &'t TypeExpr, seen: &mut HashSet<&'t str>) -> bool {
        t.alts().into_iter().any(|a| {
            let TypeExpr::Name { name, args, cond, .. } = a else { return false };
            cond.is_some() || !BUILTIN_UNIONS.iter().any(|(u, _)| u == name) && match self.env.types.get(name) {
                Some((TypeDecl { body: TypeBody::Rhs(ts), .. }, _)) => seen.insert(name) && ts.iter().any(|t| self.conds_in(t, seen)),
                _ => args.iter().any(|t| self.conds_in(t, seen)),
            }
        })
    }

    fn takes(&self) -> Takes<'e> {
        let env = self.env;
        let conds = |name: &str| -> Vec<String> {
            self.fields(name).unwrap_or_default().into_iter().filter(|(_, t)| self.has_conds(t)).map(|(f, _)| f).collect()
        };
        let mut calls: HashSet<&str> = BUILTIN_RECORDS.iter().map(|(r, _)| *r).collect();
        calls.extend(env.types.keys().chain(env.variants.keys()).map(|n| &n[..]));
        calls.retain(|n| !conds(n).is_empty());
        // Funkcja ma pierwszeństwo przed rekordem o tej samej nazwie, tak jak w eval.
        for (name, i) in &env.fns {
            if i.decl().params.iter().any(|p| self.has_conds(&p.ty)) { calls.insert(name) } else { calls.remove(&name[..]) };
        }
        Takes { calls, fields: env.types.keys().chain(env.variants.keys()).flat_map(|n| conds(n)).collect() }
    }

    fn fail(&mut self, what: String) {
        self.why.get_or_insert(if self.w.work == 0 { many().into() } else { what });
    }

    // Liczy coś, co dzieje się tylko wtedy, gdy c. Fakty, które przy tym dojdą, zostają pod tym warunkiem.
    fn under<T>(&mut self, c: &F, go: impl FnOnce(&mut Self) -> T) -> T {
        if *c == F::True {
            return go(self);
        }
        let (n, seen, names) = (self.facts.len(), self.seen.clone(), self.names.clone());
        self.assume(c.clone());
        let m = self.facts.len();
        let out = go(self);
        let facts = Rc::make_mut(&mut self.facts);
        let new = facts.split_off(m);
        facts.truncate(n);
        (self.seen, self.names) = (seen, names);
        for f in new {
            self.assume(F::or(vec![c.clone().not(), f]));
        }
        out
    }

    fn fresh(&mut self) -> String {
        self.fresh += 1;
        format!("#{}", self.fresh)
    }

    // ---------- typy ----------

    // Typ, w którego warunkach zamiast zmiennych stoją klucze ich wartości, więc wszędzie znaczy to samo.
    fn close(&mut self, t: &TypeExpr, vars: &Scope) -> TypeExpr {
        let mut t = t.clone();
        node_ty(&mut t, &mut |n| {
            let Node::Type(TypeExpr::Name { cond: Some(c), .. }) = n else { return };
            let mut own = bound(c);
            own.insert(VALUE.into());
            node_expr(c, &mut |n| {
                let Node::Expr(Expr { kind: ExprKind::Ident(n), .. }) = n else { return };
                if let Some(v) = vars.get(n).filter(|_| !own.contains(n)) {
                    *n = format!("⟨{}⟩", v.key());
                    if !self.names.contains_key(n) {
                        Rc::make_mut(&mut self.names).insert(n.clone(), v.clone());
                    }
                }
            });
        });
        t
    }

    // close i alts_of dla typu z deklaracji. Bez warunków nie zależy od zmiennych, więc wystarczy policzyć go raz.
    fn declared(&mut self, t: &'e TypeExpr, vars: &Scope) -> Rc<Vec<Alt>> {
        if let Some(alts) = self.types.get(&site(t)) {
            return alts.clone();
        }
        let mut free = true;
        let closed = self.close(t, vars);
        node_ty(&mut closed.clone(), &mut |n| free &= !matches!(n, Node::Type(TypeExpr::Name { cond: Some(_), .. })));
        let alts = Rc::new(self.alts_of(&closed));
        if free {
            self.types.insert(site(t), alts.clone());
        }
        alts
    }

    fn alts_of(&self, t: &TypeExpr) -> Vec<Alt> {
        let mut out = vec![];
        self.alts_into(t, &[], 0, &mut out);
        out
    }

    fn alts_into(&self, t: &TypeExpr, outer: &[Expr], depth: usize, out: &mut Vec<Alt>) {
        for a in t.alts() {
            let TypeExpr::Name { name, args, cond, .. } = a else { continue };
            let mut conds: Vec<_> = cond.as_deref().cloned().into_iter().collect();
            conds.extend(outer.iter().cloned());
            if let Some((_, vs)) = BUILTIN_UNIONS.iter().find(|(u, _)| u == name) {
                out.extend(vs.iter().map(|v| Alt { head: v.to_string(), args: vec![], conds: conds.clone() }));
                continue;
            }
            match self.env.types.get(name) {
                Some((TypeDecl { body: TypeBody::Rhs(ts), .. }, _)) if depth < 20 => {
                    for t in ts {
                        self.alts_into(t, &conds, depth + 1, out);
                    }
                }
                _ => out.push(Alt { head: name.clone(), args: args.clone(), conds }),
            }
        }
    }

    fn named(&self, n: &str) -> Vec<Alt> {
        // "List<String>" z tabel w env.rs
        let t = match n.strip_suffix('>').and_then(|n| n.split_once('<')) {
            Some((head, arg)) => generic(head, vec![named(arg)]),
            None => named(n),
        };
        self.alts_of(&t)
    }

    // Czy każda wartość typu a pasuje do b bez zamiany i bez sprawdzania. open to pary, które właśnie porównuje:
    // typ może zawierać sam siebie, a para spotkana drugi raz nie wnosi nic nowego.
    fn within(&self, a: &TypeExpr, b: &TypeExpr, open: &mut Vec<(String, String)>) -> bool {
        let pair = (a.to_string(), b.to_string());
        if pair.0 == pair.1 || open.contains(&pair) {
            return true;
        }
        open.push(pair);
        let (a, b) = (self.alts_of(a), self.alts_of(b));
        let has = |x: &Alt, c: &Expr| x.conds.iter().any(|d| Alt::cond(d) == Alt::cond(c));
        let ok = a.iter().all(|x| b.iter().any(|y| x.head == y.head && self.args_within(x, y, open) && y.conds.iter().all(|c| has(x, c))));
        open.pop();
        ok
    }

    fn args_within(&self, x: &Alt, y: &Alt, open: &mut Vec<(String, String)>) -> bool {
        x.args.is_empty() || y.args.is_empty() || x.args.len() == y.args.len() && x.args.iter().zip(&y.args).all(|(x, y)| self.within(x, y, open))
    }

    fn same_args(&self, x: &Alt, y: &Alt) -> bool {
        self.args_within(x, y, &mut vec![])
    }

    // ---------- wartości ----------

    fn params(&mut self, d: &'e FnDecl) {
        let mut scope = Scope::new();
        for p in &d.params {
            let alts = self.declared(&p.ty, &scope);
            let v = self.make(&p.name, alts);
            scope.insert(p.name.clone(), v);
        }
        self.vars = Rc::new(scope);
    }

    // Nieznana wartość typu. To, co mówi o niej typ, staje się faktem.
    fn make(&mut self, key: &str, alts: impl Into<Rc<Vec<Alt>>>) -> Val {
        let alts = alts.into();
        let new = Rc::make_mut(&mut self.seen).insert(format!("{} {}", key, alts.iter().map(|a| a.text()).collect::<String>()));
        if let [a] = &alts[..] {
            let v = self.plain(key, a);
            if new && !a.conds.is_empty() {
                let strict = replace(&mut self.strict, false);
                let f = self.conds(&v, a);
                self.strict = strict;
                self.assume(f);
            }
            return v;
        }
        if new {
            let heads: BTreeSet<&String> = alts.iter().map(|a| &a.head).collect();
            self.assume(F::or(heads.into_iter().map(|h| F::Is(key.into(), h.clone(), true)).collect()));
        }
        Val::Term { key: key.into(), alts }
    }

    fn plain(&mut self, key: &str, a: &Alt) -> Val {
        match &a.head[..] {
            "Int" => self.number(key, 0, false),
            "Money" => self.number(key, grid(a).unwrap_or(20), true),
            "Float" => Val::Float(key.into()),
            "Bool" => Val::Bool(F::Opaque(key.into(), true)),
            "String" => Val::Str(vec![Part::Key(key.into())]),
            h if self.is_plain(h) => Val::Ctor { name: h.into(), fields: vec![] },
            _ => Val::Term { key: key.into(), alts: Rc::new(vec![a.clone()]) },
        }
    }

    // Wariant bez pól ma jedną wartość.
    fn is_plain(&self, v: &str) -> bool {
        self.env.variants.get(v).is_some_and(|i| i.fields.is_none()) || BUILTIN_UNIONS.iter().any(|(_, vs)| vs.contains(&v))
    }

    // Liczba miejsc jest częścią nazwy: ta sama wartość raz znana jako Int, a raz jako Money to dwie zmienne.
    fn number(&mut self, key: &str, places: u32, money: bool) -> Val {
        Val::Num { p: self.var(key, places), money }
    }

    fn var(&mut self, key: &str, places: u32) -> Poly {
        Poly::var(self.w.var(&format!("{}:{}", key, places), places))
    }

    fn conds(&mut self, v: &Val, a: &Alt) -> F {
        // Wywołania w samym warunku to nie kod funkcji.
        let (watch, site) = (self.watch.take(), self.site);
        let mut out = F::True;
        for c in &a.conds {
            let vars = replace(&mut self.vars, Rc::new([(VALUE.into(), v.clone())].into()));
            // Następny warunek liczy się tylko wtedy, gdy poprzednie zachodzą.
            let f = self.under(&out, |r| r.test(c)).unwrap_or_else(|_| F::Opaque(format!("{} dla {}", Alt::cond(c), v.key()), true));
            self.vars = vars;
            out = F::and(vec![out, f]);
        }
        (self.watch, self.site) = (watch, site);
        out
    }

    // Czy wartość jest typu bazowego alternatywy.
    fn kind(&mut self, v: &Val, a: &Alt) -> F {
        let h = &a.head[..];
        match v {
            Val::Num { money, .. } => (h == "Money" || !money && (h == "Int" || h == "Float")).into(),
            Val::Float(_) => (h == "Float").into(),
            Val::Bool(_) => (h == "Bool").into(),
            Val::Str(_) => (h == "String").into(),
            Val::Ctor { name, .. } => (h == name).into(),
            Val::List(_) | Val::Each { .. } if h != "List" => F::False,
            Val::List(xs) => match a.args.first() {
                Some(t) => {
                    let alts = self.alts_of(t);
                    F::and(xs.iter().map(|x| self.fits(x, &alts)).collect())
                }
                None => F::True,
            },
            Val::Each { key, .. } => {
                let Some(t) = a.args.first() else { return F::True };
                let alts = self.alts_of(t);
                if self.all(v, &|r, x| r.fits(x, &alts)) { F::True } else { F::Opaque(format!("{} is {}", key, a.text()), true) }
            }
            Val::Term { key, alts } => {
                // Int pasuje też tam, gdzie ma być Money albo Float.
                let int = |b: &Alt| b.head == "Int" && ["Money", "Float"].contains(&h);
                let mine: Vec<&Alt> = alts.iter().filter(|b| b.head == h || int(b)).collect();
                if !mine.iter().all(|b| int(b) || self.same_args(b, a)) {
                    // Lista, której elementy mają inne warunki (Int(value >= 0 && value < n) zamiast Int(value >= 0)),
                    // pasuje, gdy pasuje do nich każdy jej element.
                    if let ([_], [_], "List", Some(t)) = (&mine[..], &alts[..], h, a.args.first()) {
                        let each = self.alts_of(t);
                        if self.all(v, &|r, x| r.fits(x, &each)) {
                            return F::True;
                        }
                    }
                    return F::Opaque(format!("{} is {}", key, a.text()), true);
                }
                if mine.len() == alts.len() {
                    return F::True;
                }
                let heads: BTreeSet<&String> = mine.iter().map(|b| &b.head).collect();
                F::or(heads.into_iter().map(|h| F::Is(key.clone(), h.clone(), true)).collect())
            }
            Val::Unknown(k) => F::Opaque(format!("{} is {}", k, a.text()), true),
        }
    }

    // Zdanie: wartość pasuje do którejś z alternatyw razem z jej warunkami.
    fn fits(&mut self, v: &Val, alts: &[Alt]) -> F {
        let mut out = vec![];
        for a in alts {
            let k = self.kind(v, a);
            if k == F::False {
                continue;
            }
            let c = if a.conds.is_empty() {
                F::True
            } else {
                let bare = Alt { conds: vec![], ..a.clone() };
                self.under(&k, |r| {
                    let v = r.convert(v.clone(), &[bare]);
                    r.conds(&v, a)
                })
            };
            out.push(F::and(vec![k, c]));
        }
        F::or(out)
    }

    // Wartość, o której już wiadomo, że pasuje do alts, po zamianie, jaką robi runtime.
    fn convert(&mut self, v: Val, alts: &[Alt]) -> Val {
        match v {
            Val::Num { ref p, money } => {
                let heads: BTreeSet<&str> = alts.iter().map(|a| &a.head[..]).filter(|h| *h == "Money" || !money && (*h == "Int" || *h == "Float")).collect();
                let mut heads = heads.into_iter();
                match (heads.next(), heads.next()) {
                    (Some("Money"), None) => {
                        let p = p.clone();
                        // Kwota w pełnych groszach dostaje własną zmienną, żeby round zostawiał ją bez zmian.
                        let n = if let [a] = alts { grid(a) } else { None };
                        let Some(n) = n.filter(|n| self.w.places(&p).is_none_or(|k| k > *n)) else { return Val::Num { p, money: true } };
                        let q = self.var(&v.key(), n);
                        let same = rel(p.sub(&q), Rel::Eq, || format!("{} na siatce", v.key()));
                        self.assume(same);
                        Val::Num { p: q, money: true }
                    }
                    (Some("Float"), None) => Val::Float(format!("float({})", v.key())),
                    (Some("Int"), None) => v,
                    // Int przy `Int | Money`: o tym, która alternatywa wygra, decydują warunki.
                    _ => self.make(&format!("{} as {}", v.key(), text(alts)), alts.to_vec()),
                }
            }
            Val::Term { key, alts: mine } => {
                let mut keep: Vec<Alt> = vec![];
                for a in mine.iter() {
                    for b in alts.iter().filter(|b| b.head == a.head) {
                        let mut a = a.clone();
                        if a.args.is_empty() {
                            a.args = b.args.clone();
                        }
                        let new: Vec<_> = b.conds.iter().filter(|c| !a.conds.iter().any(|d| Alt::cond(c) == Alt::cond(d))).cloned().collect();
                        a.conds.extend(new);
                        keep.push(a);
                    }
                }
                let int = mine.iter().any(|a| a.head == "Int") && alts.iter().any(|b| b.head == "Money" || b.head == "Float");
                if int || keep.is_empty() || keep.iter().any(|a| !alts.iter().any(|b| b.head == a.head && self.same_args(a, b))) {
                    return self.renamed(&key, alts);
                }
                self.make(&key, keep)
            }
            Val::Unknown(k) => self.make(&k, alts.to_vec()),
            Val::Each { key, .. } => self.renamed(&key, alts),
            Val::List(xs) => {
                let mut lists = alts.iter().filter(|a| a.head == "List");
                match (lists.next().and_then(|a| a.args.first()), lists.next()) {
                    (_, Some(_)) => Val::Unknown(format!("{} as {}", Val::List(xs).key(), text(alts))),
                    (Some(t), _) => {
                        let alts = self.alts_of(t);
                        Val::List(xs.into_iter().map(|x| self.convert(x, &alts)).collect())
                    }
                    _ => Val::List(xs),
                }
            }
            v => v,
        }
    }

    // Ta sama wartość pod innym typem: elementy mogły się zmienić z Int na Float, ale jest ich tyle samo.
    fn renamed(&mut self, key: &str, alts: &[Alt]) -> Val {
        let new = self.make(&format!("{} as {}", key, text(alts)), alts.to_vec());
        if alts.iter().all(|a| a.head == "List") {
            self.sized(&new, Rel::Eq, &Val::Unknown(key.into()));
        }
        new
    }

    // len(a) = len(b) albo len(a) <= len(b).
    fn sized(&mut self, a: &Val, r: Rel, b: &Val) {
        let f = rel(self.len(a).sub(&self.len(b)), r, || format!("len({}) {:?} len({})", a.key(), r, b.key()));
        self.assume(f);
    }

    // Wartość wchodzi w miejsce o znanym typie: argument, pole, wynik.
    fn conform(&mut self, v: Val, alts: &[Alt], at: Option<Place>, what: impl FnOnce() -> String) -> Val {
        let f = self.fits(&v, alts);
        if let Some(at) = at {
            self.look(&at, &f);
        }
        self.oblige(f, what);
        self.convert(v, alts)
    }

    // Wartość unii, o której z faktów wiadomo, którą jest alternatywą.
    fn settle(&mut self, v: Val) -> Val {
        let Val::Term { key, alts } = &v else { return v };
        if alts.len() < 2 {
            return v;
        }
        let is = |a: &Alt, yes: bool| self.facts.contains(&F::Is(key.clone(), a.head.clone(), yes));
        let keep: Vec<Alt> = match alts.iter().find(|a| is(a, true)) {
            Some(a) => alts.iter().filter(|b| a.head == b.head).cloned().collect(),
            None => alts.iter().filter(|a| !is(a, false)).cloned().collect(),
        };
        if keep.len() == 1 { self.make(&key.clone(), keep) } else { v }
    }

    // Rodzaj wartości bez warunków. None, gdy nic o nim nie wiadomo.
    fn sort(&self, v: &Val) -> Option<Vec<Alt>> {
        let one = |h: &str| Some(vec![Alt { head: h.into(), args: vec![], conds: vec![] }]);
        match v {
            Val::Num { money, .. } => one(if *money { "Money" } else { "Int" }),
            Val::Float(_) => one("Float"),
            Val::Bool(_) => one("Bool"),
            Val::Str(_) => one("String"),
            Val::Ctor { name, .. } => one(name),
            Val::Term { alts, .. } if alts.iter().any(|a| a.head == "Map" && a.args.is_empty()) => None,
            Val::Term { alts, .. } => Some(alts.iter().map(|a| Alt { conds: vec![], ..a.clone() }).collect()),
            Val::List(_) | Val::Each { .. } | Val::Unknown(_) => None,
        }
    }

    // Typy, jakie może mieć wartość. None: nie wiadomo.
    fn heads(&self, v: &Val) -> Heads {
        match v {
            Val::List(_) | Val::Each { .. } => Some(["List".into()].into()),
            Val::Term { alts, .. } => Some(alts.iter().map(|a| a.head.clone()).collect()),
            v => Some(self.sort(v)?.into_iter().map(|a| a.head).collect()),
        }
    }

    // Typ wartości bez jej warunków. None: nie wiadomo.
    fn type_of(&self, v: &Val) -> Option<TypeExpr> {
        match v {
            Val::List(_) | Val::Each { .. } => Some(generic("List", vec![union(self.inside(v)?)?])),
            v => union(self.sort(v)?),
        }
    }

    // Rodzaje elementów listy. Samo pytanie o nie nie zakłada, że lista ma jakiś element.
    fn inside(&self, list: &Val) -> Option<Vec<Alt>> {
        match list {
            Val::Term { alts, .. } if alts.len() == 1 && alts[0].head == "List" => alts[0].args.first().map(|t| self.alts_of(t)),
            Val::List(xs) => xs.iter().map(|x| self.sort(x)).collect::<Option<Vec<_>>>().map(|v| v.concat()),
            Val::Each { items, .. } => items.iter().map(|(_, x)| self.sort(x)).collect::<Option<Vec<_>>>().map(|v| v.concat()),
            _ => None,
        }
    }

    // Zły typ przerywa program, a sowa check nie wszystko wyłapuje, więc pilnuje tego też dowód.
    fn wants(&mut self, v: &Val, types: &str, who: &dyn fmt::Display) {
        let ok = self.heads(v).is_some_and(|h| h.iter().all(|h| types.split('|').any(|t| t == h)));
        if !ok {
            self.oblige(F::Opaque(format!("{}: {}", types, v.key()), true), || t!("{} is {}", "{} to {}", who, types.replace('|', tr(" or ", " albo "))));
        }
    }

    fn fields(&self, name: &str) -> Option<Vec<(String, TypeExpr)>> {
        if let Some((_, fs)) = BUILTIN_RECORDS.iter().find(|(r, _)| *r == name) {
            return Some(fs.iter().map(|(f, t)| (f.to_string(), named(t))).collect());
        }
        let fs = match self.env.types.get(name) {
            Some((TypeDecl { body: TypeBody::Record(fs), .. }, _)) => fs,
            _ => self.env.variants.get(name)?.fields?,
        };
        Some(fs.iter().map(|f| (f.name.clone(), f.ty.clone())).collect())
    }

    fn field(&mut self, v: &Val, name: &str) -> Val {
        let key = format!("{}.{}", v.key(), name);
        let head = match v {
            Val::Ctor { fields, .. } => return fields.iter().find(|(f, _)| f == name).map_or(Val::Unknown(key), |(_, v)| v.clone()),
            Val::Term { alts, .. } if alts.len() == 1 => alts[0].head.clone(),
            _ => return Val::Unknown(key),
        };
        match self.fields(&head).and_then(|fs| fs.into_iter().find(|(f, _)| f == name)) {
            Some((_, t)) => {
                let alts = self.alts_of(&t);
                self.make(&key, alts)
            }
            None => Val::Unknown(key),
        }
    }

    // Nowy rekord albo wariant. Pola, których nie podano, zostają takie jak w old (with).
    fn arity(&mut self, name: &str, takes: usize, given: usize) {
        self.oblige((takes == given).into(), || t!("{} gets as many arguments as it takes", "{} dostaje tyle argumentów, ile bierze", name));
    }

    fn build(&mut self, name: &str, mut given: Scope, old: Option<&Val>) -> Val {
        let mut fields = vec![];
        for (f, t) in self.fields(name).unwrap_or_default() {
            let v = match (given.remove(&f), old) {
                (None, Some(old)) => self.field(old, &f),
                (v, _) => {
                    let v = v.unwrap_or_else(|| Val::Unknown(self.fresh()));
                    let alts = self.alts_of(&t);
                    let kind = if old.is_some() { Kind::Changed } else { Kind::Field };
                    let at = Place { who: name, kind, name: &f, ty: &t };
                    self.conform(v, &alts, Some(at), || t!("field {} in {} fits {}", "pole {} w {} pasuje do {}", f, name, t))
                }
            };
            fields.push((f, v));
        }
        Val::Ctor { name: name.into(), fields }
    }

    // ---------- listy ----------

    // Symbol dowolnego elementu i to, czym ten element może być. Gdy symbol jest już w użyciu
    // (lista w lambdzie tej samej listy), chodzi o inny element, więc dostaje nowy.
    fn items(&mut self, list: &Val) -> Option<(String, Vec<Item>)> {
        match list {
            Val::List(xs) => return Some((String::new(), xs.iter().map(|x| (vec![], x.clone())).collect())),
            Val::Each { of, items, .. } if !self.open.contains(of) => return Some((of.clone(), items.to_vec())),
            Val::Each { .. } => {}
            Val::Term { alts, .. } if alts.len() == 1 && alts[0].head == "List" => {}
            _ => return None,
        }
        let k = self.fresh();
        let items = self.each("", &[(vec![], Val::Unknown(k.clone()))], &|r, _| Ok(r.element(list, k.clone())));
        Some((k, items))
    }

    // go dla dowolnego elementu. Każdy element może pójść inną ścieżką, więc wynik ma je wszystkie.
    fn each(&mut self, of: &str, items: &[Item], go: &dyn Fn(&mut Self, Val) -> Res) -> Vec<Item> {
        let mut out = vec![];
        let open = self.open.len();
        if !of.is_empty() {
            self.open.push(of.into());
        }
        for (facts, v) in items {
            self.paths(&mut |r| {
                let n = r.facts.len();
                facts.iter().for_each(|f| r.assume(f.clone()));
                if let Ok(v) = go(r, v.clone()) {
                    out.push((r.facts[n..].to_vec(), v));
                }
            });
        }
        self.open.truncate(open);
        out
    }

    // Czy zdanie zachodzi dla każdego elementu.
    fn all(&mut self, list: &Val, f: &dyn Fn(&mut Self, &Val) -> F) -> bool {
        let Some((of, items)) = self.items(list) else { return false };
        let ok = Cell::new(true);
        self.each(&of, &items, &|r, v| {
            let f = f(r, &v);
            ok.set(ok.get() && r.proves(&f));
            Ok(v)
        });
        ok.get()
    }

    // Czy sum doda te elementy: same Int i Money albo same Int i Float.
    fn summable(&mut self, list: &Val) -> bool {
        let Some((_, items)) = self.items(list) else { return false };
        let heads: Vec<Heads> = items.iter().map(|(_, x)| self.heads(x)).collect();
        works("-", &heads)
    }

    // Jakiś element listy.
    fn element(&mut self, list: &Val, key: String) -> Val {
        match self.inside(list) {
            Some(mut alts) if !alts.is_empty() => {
                let mut seen = HashSet::new();
                alts.retain(|a| seen.insert(a.text()));
                self.make(&key, alts)
            }
            _ => Val::Unknown(key),
        }
    }

    // map zmienia elementy, reszta (filter, sort_by, distinct, reverse) tylko je wybiera albo przestawia.
    fn list(&mut self, op: &str, key: String, xs: Val, f: Option<&Expr>) -> Res {
        let f = match f {
            Some(Expr { kind: ExprKind::Lambda { param, body }, .. }) => Some((param, body)),
            // Lambda ze zmiennej: jej ciała tu nie widać.
            Some(f) => {
                self.oblige_run(f);
                return Ok(Val::Unknown(key));
            }
            None => None,
        };
        if let (Val::List(xs), "map", Some((param, body))) = (&xs, op, f) {
            return Ok(Val::List(xs.iter().map(|x| self.body(param, body, x.clone())).collect::<Result<_, _>>()?));
        }
        let known = self.items(&xs);
        let list = known.is_some();
        if !list {
            self.oblige(F::Opaque(format!("List: {}", xs.key()), true), || t!("{} works on a list", "{} działa na liście", op));
        }
        let (of, mut items) = known.unwrap_or_else(|| (String::new(), vec![(vec![], Val::Unknown(self.fresh()))]));
        let keys = RefCell::new(vec![]);
        if let Some((param, body)) = f {
            items = self.each(&of, &items, &|r, v| {
                Ok(match (r.body(param, body, v.clone())?, op) {
                    (out, "map") => out,
                    (Val::Bool(f), "filter") => {
                        r.assume(f);
                        v
                    }
                    (out, "filter") => {
                        r.wants(&out, "Bool", &tr("the filter condition", "warunek filter"));
                        v
                    }
                    (out, _) => {
                        keys.borrow_mut().push(r.heads(&out));
                        v
                    }
                })
            });
        }
        if op == "sort_by" && !works("<", &keys.into_inner()) {
            self.oblige(F::Opaque(format!("{} działa", key), true), || tr("sort_by can compare these keys", "sort_by porówna te klucze").into());
        }
        let out = match &xs {
            _ if !list => return Ok(Val::Unknown(key)),
            Val::Term { alts, .. } if op != "map" && op != "filter" => Val::Term { key, alts: Rc::new(vec![Alt { conds: vec![], ..alts[0].clone() }]) },
            _ => Val::Each { key, of, items: Rc::new(items) },
        };
        match op {
            "map" | "reverse" | "sort_by" => self.sized(&out, Rel::Eq, &xs),
            "filter" | "distinct" => self.sized(&out, Rel::Le, &xs),
            _ => {}
        }
        Ok(out)
    }

    // Dla misfits: ciało lambdy, której wywołań tu nie widać, bo stoi w zmiennej albo woła ją metoda
    // uprawnienia, na przykład transaction. Tak jak obrót pętli to osobna ścieżka. Wartości z otoczenia
    // lambda pamięta z chwili, w której powstała.
    fn callback(&mut self, f: &Expr, v: Option<&Val>) -> Result<(), Stop> {
        let ExprKind::Lambda { param, body } = &f.kind else { return Ok(()) };
        let runs = F::Opaque(self.fresh(), true);
        if self.watch.is_some() && self.branch(runs) {
            let k = self.fresh();
            self.body(param, body, v.cloned().unwrap_or(Val::Unknown(k)))?;
            return Err(Stop::Cut);
        }
        Ok(())
    }

    // Wyjście z lambdy (return, `or return`) daje jej wynik, a nie wynik funkcji.
    fn body(&mut self, param: &str, body: &LambdaBody, v: Val) -> Res {
        Rc::make_mut(&mut self.vars).insert(param.into(), v);
        let out = match body {
            LambdaBody::Expr(e) => self.eval(e),
            LambdaBody::Block(ss) => self.block(ss).map(|_| Val::Unknown("()".into())),
        };
        Rc::make_mut(&mut self.vars).remove(param);
        match out {
            Err(Stop::Return(v)) => Ok(v.unwrap_or(Val::Unknown("()".into()))),
            out => out,
        }
    }

    // ---------- instrukcje ----------

    fn block(&mut self, ss: &[Stmt]) -> Result<(), Stop> {
        ss.iter().try_for_each(|s| self.stmt(s))
    }

    fn stmt(&mut self, s: &Stmt) -> Result<(), Stop> {
        match s {
            Stmt::Set { name, expr, line, .. } => {
                self.line = *line;
                let v = self.eval(expr)?;
                self.callback(expr, None)?;
                Rc::make_mut(&mut self.vars).insert(name.clone(), v);
            }
            Stmt::Return { expr, line } => {
                self.line = *line;
                let v = expr.as_ref().map(|e| self.eval(e)).transpose()?;
                return Err(Stop::Return(v));
            }
            Stmt::Expr { expr, line } => {
                self.line = *line;
                self.eval(expr)?;
            }
            Stmt::If { cond, then, els, line } => {
                self.line = *line;
                let c = self.test(cond)?;
                if self.branch(c) {
                    return self.block(then);
                }
                return self.block(els.as_deref().unwrap_or(&[]));
            }
            // Dowolny obrót pętli to jedna ścieżka, a kod po pętli druga.
            Stmt::For { var, iter, body, line } => {
                self.line = *line;
                let xs = self.eval(iter)?;
                let kept = self.havoc(body);
                let turn = F::Opaque(self.fresh(), true);
                if self.branch(turn) {
                    let k = self.fresh();
                    let x = self.element(&xs, k);
                    Rc::make_mut(&mut self.vars).insert(var.clone(), x);
                    return self.turn(body, kept);
                }
            }
            Stmt::While { cond, body, line } => {
                self.line = *line;
                let kept = self.havoc(body);
                let c = self.test(cond)?;
                if self.branch(c) {
                    return self.turn(body, kept);
                }
            }
            Stmt::Match { subjects, arms, line } => {
                self.line = *line;
                let vs = subjects.iter().map(|e| self.eval(e)).collect::<Result<Vec<_>, _>>()?;
                for arm in arms {
                    let mut c = F::True;
                    if arm.pats.len() == vs.len() {
                        for (p, v) in arm.pats.iter().zip(&vs) {
                            let f = self.under(&c, |r| r.pattern(p, v));
                            c = F::and(vec![c, f]);
                        }
                    }
                    if self.branch(c) {
                        if arm.pats.len() == vs.len() {
                            arm.pats.iter().zip(&vs).for_each(|(p, v)| self.bind(p, v));
                        }
                        return self.block(&arm.body);
                    }
                }
                self.oblige(F::False, || tr("match covers all cases", "match obejmuje wszystkie przypadki").into());
                return Err(Stop::Cut);
            }
        }
        Ok(())
    }

    fn turn(&mut self, body: &[Stmt], kept: Vec<(String, Guess, Poly)>) -> Result<(), Stop> {
        let before = self.vars.clone();
        self.block(body)?;
        for n in assigned(body) {
            let (Some(old), Some(new)) = (before.get(&n), self.vars.get(&n)) else { continue };
            if let (true, Val::Term { alts, .. }) = (self.watch.is_some(), old) && alts.iter().all(Alt::is_empty) {
                // Domysł był taki, że lista albo słownik zostaje puste.
                let (new, at) = (self.kind_of(new), (site(body), n.clone()));
                if new.as_ref().is_some_and(|new| new.iter().all(Alt::is_empty)) {
                    continue;
                }
                match new {
                    Some(new) => _ = self.grown.entry(at).or_insert(new),
                    None => _ = self.shifty.insert(n),
                }
                self.again = true;
                continue;
            }
            let same = match (self.sort(old), self.sort(new)) {
                (Some(old), Some(new)) => new.iter().all(|a| old.iter().any(|b| a.head == b.head && self.same_args(a, b))),
                (old, _) => old.is_none(),
            };
            if !same {
                self.shifty.insert(n);
                self.again = true;
            }
        }
        for (n, g, from) in kept {
            let size = self.vars.get(&n).cloned().and_then(|v| self.size(&v));
            let f = size.map_or(F::False, |p| g.says(&p, &from));
            if !self.proves(&f) {
                self.wrong.insert((site(body), n, g));
                self.retry = true;
            }
        }
        Err(Stop::Cut)
    }

    // Po dowolnej liczbie obrotów pętli zmienna ma jakąś wartość tego samego rodzaju co przedtem.
    // W misfits Run dodatkowo zgaduje, że liczba albo długość listy tylko rośnie, tylko maleje albo nie
    // jest ujemna, a pusta lista zostaje pusta. turn sprawdza to po obrocie, a gdy domysł się nie
    // potwierdzi, całe przejście powtarza się bez niego. Inaczej każdy licznik `i = i + 1` byłby po pętli
    // dowolną liczbą, a lista, na której pętla zmienia jeden element, listą dowolnej długości.
    fn havoc(&mut self, body: &[Stmt]) -> Vec<(String, Guess, Poly)> {
        let mut kept = vec![];
        for n in assigned(body) {
            let Some(old) = self.vars.get(&n).cloned() else { continue };
            let sort = match &self.watch {
                _ if self.shifty.contains(&n) => None,
                Some(_) => self.grown.get(&(site(body), n.clone())).cloned().or_else(|| self.kind_of(&old)),
                None => self.sort(&old),
            };
            let k = self.fresh();
            let v = match sort {
                Some(alts) => self.make(&k, alts),
                None => Val::Unknown(k),
            };
            let sizes = if self.watch.is_some() { self.size(&old).zip(self.size(&v)) } else { None };
            if let Some((from, p)) = sizes {
                for g in [Guess::Up, Guess::Down, Guess::Natural] {
                    let start = g.says(&from, &from);
                    if !self.wrong.contains(&(site(body), n.clone(), g)) && self.proves(&start) {
                        self.assume(g.says(&p, &from));
                        kept.push((n.clone(), g, from.clone()));
                    }
                }
            }
            Rc::make_mut(&mut self.vars).insert(n, v);
        }
        kept
    }

    // Rodzaj wartości razem z listami. Pusta lista i pusty słownik mają typ bez parametrów.
    fn kind_of(&self, v: &Val) -> Option<Vec<Alt>> {
        match v {
            Val::List(xs) if xs.is_empty() => Some(vec![Alt { head: "List".into(), args: vec![], conds: vec![] }]),
            Val::Term { alts, .. } if alts.iter().all(Alt::is_empty) => Some(alts.to_vec()),
            v => self.type_of(v).map(|t| self.alts_of(&t)),
        }
    }

    // To, o czym są domysły w pętli: liczba albo długość.
    fn size(&mut self, v: &Val) -> Option<Poly> {
        match v {
            Val::Num { p, .. } => Some(p.clone()),
            Val::Term { alts, .. } if alts.len() != 1 || !["List", "Bytes"].contains(&&alts[0].head[..]) => None,
            Val::Str(_) | Val::List(_) | Val::Each { .. } | Val::Term { .. } => Some(self.len(v)),
            _ => None,
        }
    }

    fn pattern(&mut self, p: &Pat, v: &Val) -> F {
        match p {
            Pat::Wild | Pat::Bind(_) => F::True,
            Pat::Str(s) => self.same(v, &Val::text(s), 0),
            Pat::Name { name, .. } => {
                let alts = self.named(name);
                self.fits(v, &alts)
            }
            Pat::List(ps) => match v {
                Val::List(xs) if xs.len() != ps.len() => F::False,
                Val::List(xs) => F::and(ps.iter().zip(xs).map(|(p, x)| self.pattern(p, x)).collect()),
                _ => {
                    let n = self.len(v);
                    let size = rel(n.sub(&Poly::int(ps.len() as i128)), Rel::Eq, || t!("the length of {} is {}", "długość {} to {}", v.key(), ps.len()));
                    // Element, o którym mówi typ, jest tylko w liście tej długości.
                    let rest = self.under(&size, |r| {
                        let fs = ps.iter().enumerate().map(|(i, p)| {
                            let x = r.nth(v, i);
                            r.pattern(p, &x)
                        });
                        F::and(fs.collect())
                    });
                    F::and(vec![size, rest])
                }
            },
        }
    }

    fn bind(&mut self, p: &Pat, v: &Val) {
        match p {
            Pat::Bind(n) | Pat::Name { bind: Some(n), .. } => {
                let v = match p {
                    Pat::Name { name, .. } => self.narrow(v, name),
                    _ => v.clone(),
                };
                let v = self.settle(v);
                Rc::make_mut(&mut self.vars).insert(n.clone(), v);
            }
            Pat::List(ps) => {
                for (i, p) in ps.iter().enumerate() {
                    let x = self.nth(v, i);
                    self.bind(p, &x);
                }
            }
            _ => {}
        }
    }

    // Wartość złapana przez wzorzec. `match` zamienia Int tylko na Float: Int przy `Money m` to dalej Int.
    fn narrow(&mut self, v: &Val, name: &str) -> Val {
        let alts = self.named(name);
        let float = self.env.flatten(&named(name)).0 == "Float";
        let new = self.convert(v.clone(), &alts);
        match (v, &new) {
            _ if float => new,
            (Val::Num { money: true, .. }, _) => new,
            (Val::Term { key, .. }, Val::Term { key: k, .. }) if key == k => new,
            (Val::Term { key, alts: mine }, _) => {
                let has = |h: &str| alts.iter().any(|b| b.head == h);
                let keep = mine.iter().filter(|a| has(&a.head) || a.head == "Int" && (has("Money") || has("Float")));
                let keep: Vec<Alt> = keep.cloned().collect();
                self.make(key, keep)
            }
            _ => v.clone(),
        }
    }

    fn nth(&mut self, list: &Val, i: usize) -> Val {
        match list {
            Val::List(xs) if i < xs.len() => xs[i].clone(),
            _ => self.element(list, format!("at({}, {{{}}})", list.key(), i)),
        }
    }

    // ---------- wyrażenia ----------

    fn test(&mut self, e: &Expr) -> Result<F, Stop> {
        Ok(match self.eval(e)? {
            Val::Bool(f) => f,
            v => {
                self.wants(&v, "Bool", e);
                F::Opaque(v.key(), true)
            }
        })
    }

    fn eval(&mut self, e: &Expr) -> Res {
        if self.why.is_some() || self.w.work == 0 {
            return Err(Stop::Cut);
        }
        self.w.work -= 1;
        let v = self.value(e)?;
        Ok(self.settle(v))
    }

    fn value(&mut self, e: &Expr) -> Res {
        Ok(match &e.kind {
            ExprKind::Int(_) | ExprKind::Dec(_) | ExprKind::Float(_) => number(&e.kind).expect("liczba"),
            ExprKind::Str(s) => Val::text(s),
            ExprKind::Bool(b) => Val::Bool((*b).into()),
            ExprKind::Html(segs) => {
                let mut key = vec![];
                for s in segs {
                    key.push(match s {
                        HtmlSeg::Expr(e) => self.eval(e)?.key(),
                        s => format!("{:?}", s),
                    });
                }
                let alts = self.named("Html");
                self.make(&format!("html({})", key.join(", ")), alts)
            }
            ExprKind::Ident(n) => match self.vars.get(n).or_else(|| self.names.get(n)) {
                Some(v) => v.clone(),
                None if self.is_plain(n) => Val::Ctor { name: n.clone(), fields: vec![] },
                None => Val::Unknown(self.fresh()),
            },
            ExprKind::List(xs) => Val::List(xs.iter().map(|x| self.eval(x)).collect::<Result<_, _>>()?),
            ExprKind::Call { name, args } => {
                let vs = args.iter().map(|a| self.eval(&a.value)).collect::<Result<Vec<_>, _>>()?;
                if let Some(info) = self.env.fns.get(name) {
                    // Argument z nazwą idzie do swojego parametru, a k-ty bez nazwy do k-tego.
                    let ps = &info.decl().params;
                    let (mut to, mut n) = (BTreeMap::new(), 0..);
                    for (a, v) in args.iter().zip(vs) {
                        let i = a.name.as_ref().map_or_else(|| n.next(), |x| ps.iter().position(|p| p.name == *x));
                        to.insert(i.unwrap_or(ps.len()), v);
                    }
                    self.oblige(to.keys().copied().eq(0..ps.len()).into(), || t!("{} gets all arguments", "{} dostaje wszystkie argumenty", name));
                    self.site = site(e);
                    return self.call(name, to.into_values().collect());
                }
                match self.fields(name) {
                    Some(fs) => {
                        let given: Vec<String> = args.iter().map(|a| a.name.clone().unwrap_or_default()).collect();
                        let each = fs.iter().all(|(f, _)| given.contains(f));
                        self.oblige((each && given.len() == fs.len()).into(), || t!("{} gets every field once", "{} dostaje każde pole raz", name));
                        self.site = site(e);
                        self.build(name, given.into_iter().zip(vs).collect(), None)
                    }
                    None => {
                        self.arity(name, builtin_fn(name).map_or(vs.len(), |f| f.0), vs.len());
                        return self.builtin(name, args, vs);
                    }
                }
            }
            ExprKind::Method { obj, name, targs, args } => {
                let v = self.eval(obj)?;
                let vs = args.iter().map(|a| self.eval(&a.value)).collect::<Result<Vec<_>, _>>()?;
                if let "map" | "filter" | "reverse" = &name[..] {
                    // threads.map(lista, lambda) daje to samo co lista.map(lambda).
                    if let ("map", [l, f]) = (&name[..], &vs[..]) {
                        let key = format!("map({})", keys(&[l.clone(), f.clone()]));
                        return self.list(name, key, l.clone(), args.last().map(|a| &a.value));
                    }
                    self.arity(name, (name != "reverse") as usize, vs.len());
                    let key = format!("{}({})", name, keys(&[&[v.clone()], &vs[..]].concat()));
                    return self.list(name, key, v, args.first().map(|a| &a.value));
                }
                self.oblige_run(e);
                for a in args {
                    self.callback(&a.value, (name == "transaction").then_some(&v))?;
                }
                let key = self.fresh();
                let cap = if let Val::Term { alts, .. } = &v { &alts[0].head[..] } else { "" };
                let row = targs.first().map(|t| self.close(t, &self.vars.clone()));
                let alts = match (cap, &name[..], row) {
                    ("Db" | "DbRead", "get", Some(t)) => [self.alts_of(&t), self.named("NoRow")].concat(),
                    ("Db" | "DbRead", "all", Some(t)) => self.alts_of(&generic("List", vec![t])),
                    ("Clock", "now", _) => self.named("DateTime"),
                    ("Clock", "today", _) => self.named("Date"),
                    ("Random", "int", _) => {
                        let v = self.number(&key, 0, false);
                        for (k, name) in ["min", "max"].into_iter().enumerate() {
                            let at = args.iter().position(|a| a.name.as_deref() == Some(name));
                            let Some(end) = at.or_else(|| args.get(k)?.name.is_none().then_some(k)).map(|i| &vs[i]) else { continue };
                            let f = if k == 0 { self.less(end, &v, false) } else { self.less(&v, end, false) };
                            self.assume(f);
                        }
                        return Ok(v);
                    }
                    ("Random", "choice", _) if vs.len() == 1 => return Ok(self.element(&vs[0], key)),
                    _ => IO_METHODS.iter().filter(|m| m.0 == cap && m.1 == name).flat_map(|m| m.3).flat_map(|t| self.named(t)).collect(),
                };
                if alts.is_empty() { Val::Unknown(key) } else { self.make(&key, alts) }
            }
            ExprKind::Field { obj, name } => {
                let v = self.eval(obj)?;
                let has = match &v {
                    Val::Ctor { fields, .. } => fields.iter().any(|(f, _)| f == name),
                    Val::Term { alts, .. } => alts.iter().all(|a| self.fields(&a.head).is_some_and(|fs| fs.iter().any(|(f, _)| f == name))),
                    _ => false,
                };
                if !has {
                    self.oblige(F::Opaque(format!("{}.{} jest", v.key(), name), true), || t!("{} has the field {}", "{} ma pole {}", obj, name));
                }
                self.field(&v, name)
            }
            ExprKind::Bin { op, l, r } if *op == "&&" || *op == "||" => {
                let a = self.test(l)?;
                let go = if *op == "&&" { a.clone() } else { a.clone().not() };
                // Z prawej strony można wyjść z funkcji, więc to osobne ścieżki.
                if exits(r) {
                    return if self.branch(go) { Ok(Val::Bool(self.test(r)?)) } else { Ok(Val::Bool((*op == "||").into())) };
                }
                let b = match self.under(&go, |me| me.test(r)) {
                    // Prawa strona liczy się tylko wtedy, gdy go, więc niemożliwe jest go, a nie cała ścieżka.
                    Err(Stop::Cut) if go != F::True && self.why.is_none() && self.w.work > 0 && !self.again => {
                        self.assume(go.not());
                        return Ok(Val::Bool((*op == "||").into()));
                    }
                    b => b?,
                };
                Val::Bool(if *op == "&&" { F::and(vec![a, b]) } else { F::or(vec![a, b]) })
            }
            ExprKind::Bin { op, l, r } => {
                let (a, b) = (self.eval(l)?, self.eval(r)?);
                if *op != "==" && *op != "!=" && !works(op, &[self.heads(&a), self.heads(&b)]) {
                    self.oblige(F::Opaque(format!("{} {} {} działa", a.key(), op, b.key()), true), || t!("{} works on these types", "{} działa na tych typach", e));
                }
                match *op {
                    "==" => Val::Bool(self.same(&a, &b, 0)),
                    "!=" => Val::Bool(self.same(&a, &b, 0).not()),
                    "<" => Val::Bool(self.less(&a, &b, true)),
                    "<=" => Val::Bool(self.less(&a, &b, false)),
                    ">" => Val::Bool(self.less(&b, &a, true)),
                    ">=" => Val::Bool(self.less(&b, &a, false)),
                    _ => {
                        if matches!(*op, "/" | "%") {
                            let zero = match &b {
                                Val::Float(s) if s.starts_with(|c: char| c.is_ascii_digit()) => (s.parse() == Ok(0.0)).into(),
                                b => self.same(b, &Val::Num { p: Poly::int(0), money: false }, 0),
                            };
                            self.oblige(zero.not(), || t!("the divisor {} is not zero", "dzielnik {} jest różny od zera", r));
                        }
                        self.arith(op, a, b)
                    }
                }
            }
            ExprKind::Not(x) => Val::Bool(self.test(x)?.not()),
            ExprKind::Neg(x) => match self.eval(x)? {
                Val::Num { p, money } => Val::Num { p: p.neg(), money },
                Val::Float(k) => Val::Float(format!("-({})", k)),
                v => {
                    self.wants(&v, "Int|Money|Float", x);
                    Val::Unknown(format!("-({})", v.key()))
                }
            },
            ExprKind::Is { e, ty, neg } => {
                let v = self.eval(e)?;
                let ty = self.close(ty, &self.vars.clone());
                let alts = self.alts_of(&ty);
                let f = self.fits(&v, &alts);
                Val::Bool(if *neg { f.not() } else { f })
            }
            ExprKind::As { e, ty, alt } => {
                let v = self.eval(e)?;
                let closed = self.close(ty, &self.vars.clone());
                let alts = self.alts_of(&closed);
                let key = format!("({} as {})", v.key(), closed);
                // Rekord, listę i słownik `as` czyta też z tekstu z JSON-em.
                let text = match &v {
                    Val::Str(_) | Val::Unknown(_) => true,
                    Val::Term { alts, .. } => alts.iter().any(|a| a.head == "String"),
                    _ => false,
                };
                let json = |a: &Alt| a.head == "List" || a.head == "Map" || self.env.record_fields(&a.head).is_some();
                let read = text && alts.iter().any(json);
                let f = if read { F::Opaque(key.clone(), true) } else { self.fits(&v, &alts) };
                let ok = match alt {
                    Some(_) => self.branch(f),
                    None => {
                        self.oblige(f, || t!("{} fits {}", "{} pasuje do {}", e, ty));
                        true
                    }
                };
                match alt.as_deref() {
                    _ if ok && read => self.make(&key, alts),
                    _ if ok => self.convert(v, &alts),
                    Some(ast::Alt::Value(e)) => {
                        let v = self.eval(e)?;
                        // `as Float or 1` daje Float także z `or`.
                        if self.env.flatten(ty).0 == "Float" { widen(v) } else { v }
                    }
                    Some(ast::Alt::Return(e)) => {
                        let v = e.as_ref().map(|e| self.eval(e)).transpose()?;
                        return Err(Stop::Return(v));
                    }
                    Some(ast::Alt::Block(ss)) => {
                        self.block(ss)?;
                        self.oblige(F::False, || t!("the block after `{} as {} or` ends with return", "blok po `{} as {} or` kończy się return", e, ty));
                        return Err(Stop::Cut);
                    }
                    None => unreachable!(),
                }
            }
            ExprKind::With { e: old, fields } => {
                let v = self.eval(old)?;
                let mut new = Scope::new();
                for (f, e) in fields {
                    new.insert(f.clone(), self.eval(e)?);
                }
                let name = match &v {
                    Val::Ctor { name, .. } => name.clone(),
                    Val::Term { alts, .. } if alts.len() == 1 && self.fields(&alts[0].head).is_some() => alts[0].head.clone(),
                    _ => {
                        self.oblige_run(e);
                        self.site = site(e);
                        // Przy kilku wariantach liczy się każdy, który ma te pola. Na innym with przerywa program.
                        if let Val::Term { alts, .. } = &v {
                            for a in alts.iter() {
                                let known = self.fields(&a.head).unwrap_or_default();
                                if new.keys().all(|f| known.iter().any(|(k, _)| k == f)) {
                                    let is = self.kind(&v, a);
                                    // Wariant, który wykluczyło już `is`.
                                    if self.proves(&is.clone().not()) {
                                        continue;
                                    }
                                    self.under(&is, |r| r.build(&a.head, new.clone(), Some(&v)));
                                }
                            }
                        } else {
                            new.keys().for_each(|f| self.maybe(f));
                        }
                        return Ok(Val::Unknown(format!("({} with {:?})", v.key(), new.iter().map(|(f, v)| format!("{}: {}", f, v.key())).collect::<BTreeSet<_>>())));
                    }
                };
                let known = self.fields(&name).unwrap_or_default();
                let once = new.len() == fields.len() && new.keys().all(|f| known.iter().any(|(k, _)| k == f));
                self.oblige(once.into(), || t!("with changes fields that {} has, each once", "with zmienia pola, które {} ma, każde raz", name));
                self.site = site(e);
                self.build(&name, new, Some(&v))
            }
            // Blok lambdy może zmienić zmienne z zewnątrz, i to nie wiadomo ile razy.
            ExprKind::Lambda { body: LambdaBody::Block(ss), .. } => {
                for n in assigned(ss) {
                    if self.vars.contains_key(&n) {
                        let k = self.fresh();
                        Rc::make_mut(&mut self.vars).insert(n, Val::Unknown(k));
                    }
                }
                Val::Unknown(self.fresh())
            }
            ExprKind::Lambda { param, body: LambdaBody::Expr(body) } => {
                // Uprawnienie za każdym razem może dać co innego.
                let cap = |v: &Val| matches!(v, Val::Term { alts, .. } if CAPS.contains(&&alts[0].head[..]));
                if free(e).iter().any(|n| self.vars.get(n).is_some_and(cap)) {
                    Val::Unknown(self.fresh())
                } else {
                    Val::Unknown(format!("(· => {})", canon(body, |n| if n == param { Some("·".into()) } else { self.vars.get(n).map(Val::key) })))
                }
            }
            ExprKind::Try(x) => {
                let v = self.eval(x)?;
                let errors: Vec<Alt> = self.env.try_rest(x).iter().flat_map(|t| self.alts_of(t)).collect();
                let f = self.fits(&v, &errors);
                if self.branch(f) {
                    let v = self.convert(v, &errors);
                    return Err(Stop::Return(Some(v)));
                }
                v
            }
        })
    }

    // Uprawnienia i funkcje, które mogą przerwać program, a warunku na to nie znamy.
    fn oblige_run(&mut self, e: &Expr) {
        let key = canon(e, |n| self.vars.get(n).map(Val::key));
        self.oblige(F::Opaque(format!("{} działa", key), true), || t!("{} does not stop the program", "{} nie przerwie programu", e));
    }

    fn call(&mut self, name: &str, args: Vec<Val>) -> Res {
        // Warunek typu parametru może wołać tę samą funkcję.
        if self.depth >= DEPTH {
            self.oblige(F::Opaque(format!("głębokość {}", name), true), || t!("the call of {} ends", "wywołanie {} się kończy", name));
            return Ok(Val::Unknown(self.fresh()));
        }
        self.depth += 1;
        let out = self.enter(name, args);
        self.depth -= 1;
        out
    }

    fn enter(&mut self, name: &str, args: Vec<Val>) -> Res {
        let info = &self.env.fns[name];
        let d = info.decl();
        let mut scope = Scope::new();
        let mut key = vec![];
        for (p, v) in d.params.iter().zip(args) {
            let alts = self.declared(&p.ty, &scope);
            let at = Place { who: name, kind: Kind::Param, name: &p.name, ty: &p.ty };
            let v = self.conform(v, &alts, Some(at), || t!("{} fits {}: {}", "{} pasuje do {}: {}", name, p.name, p.ty));
            key.push(v.key());
            scope.insert(p.name.clone(), v);
        }
        let caps = d.params.iter().any(|p| is_cap(&p.ty));
        // Własna funkcja może się nazywać jak wbudowana, na przykład len.
        let key = if caps { self.fresh() } else { format!("fn {}({})", name, key.join(", ")) };
        let closed = match info.body() {
            _ if caps => Some(tr("uses permissions", "używa uprawnień")),
            None => Some(tr("has no body in impl/", "nie ma ciała w impl/")),
            Some(b) if crate::rustlib::called(b).is_some() => Some(tr("is in Rust", "jest w Ruście")),
            _ if self.stack.iter().any(|n| n == name) => Some(tr("calls itself", "woła samą siebie")),
            Some(b) if loops(b) => Some(tr("has a loop", "ma pętlę")),
            _ => None,
        };
        let alts = d.ret.as_ref().map(|t| self.declared(t, &scope));
        if let Some(why) = closed {
            self.loose.insert(name.into(), why);
        }
        let Some(body) = info.body().filter(|_| closed.is_none() && self.inline) else {
            return Ok(alts.map_or(Val::Unknown("()".into()), |alts| self.make(&key, alts)));
        };
        let (line, vars) = (self.line, replace(&mut self.vars, Rc::new(scope)));
        self.stack.push(name.into());
        let out = match (self.block(body), alts) {
            (Err(Stop::Cut), _) => Err(Stop::Cut),
            (_, None) => Ok(Val::Unknown("()".into())),
            (Err(Stop::Return(Some(v))), Some(alts)) => Ok(self.conform(v, &alts, None, || t!("the result of {} fits {}", "wynik {} pasuje do {}", name, d.ret.as_ref().unwrap()))),
            _ => {
                self.oblige(F::False, || t!("{} always returns something", "{} zawsze coś zwraca", name));
                Err(Stop::Cut)
            }
        };
        self.stack.pop();
        (self.line, self.vars) = (line, vars);
        out
    }

    // ---------- porównania ----------

    fn same(&mut self, a: &Val, b: &Val, depth: usize) -> F {
        let (x, y) = (a.key(), b.key());
        if x == y {
            return F::True;
        }
        let key = if x < y { format!("{} == {}", x, y) } else { format!("{} == {}", y, x) };
        let known = F::Opaque(key.clone(), true);
        if depth > 3 {
            return known;
        }
        match (a, b) {
            (Val::Float(_), _) | (_, Val::Float(_)) => float(a).zip(float(b)).map_or(known, |(p, q)| (p == q).into()),
            (Val::Unknown(_), _) | (_, Val::Unknown(_)) => known,
            (Val::Num { p, .. }, Val::Num { p: q, .. }) => rel(p.sub(q), Rel::Eq, || key),
            (Val::Bool(p), Val::Bool(q)) => {
                let (p, q) = (p.clone(), q.clone());
                F::or(vec![F::and(vec![p.clone(), q.clone()]), F::and(vec![p.not(), q.not()])])
            }
            (Val::Str(p), Val::Str(q)) => texts(p, q).unwrap_or(known),
            (Val::List(p), Val::List(q)) if p.len() != q.len() => F::False,
            (Val::List(e), xs) | (xs, Val::List(e)) if e.is_empty() && self.heads(xs).is_some_and(|h| h.iter().eq(["List"])) => F::cmp(self.len(xs), Rel::Eq),
            (Val::List(p), Val::List(q)) => F::and(p.iter().zip(q).map(|(x, y)| self.same(x, y, depth + 1)).collect()),
            (Val::Ctor { name: n, .. }, Val::Ctor { name: m, .. }) if n != m => F::False,
            (Val::Ctor { fields: p, .. }, Val::Ctor { fields: q, .. }) => F::and(p.iter().zip(q).map(|(x, y)| self.same(&x.1, &y.1, depth + 1)).collect()),
            (Val::Term { key, alts }, other) | (other, Val::Term { key, alts }) => {
                if alts.len() > 1 {
                    // Unia: każda alternatywa osobno.
                    let heads: BTreeSet<&String> = alts.iter().map(|a| &a.head).collect();
                    if heads.len() > 12 {
                        return known;
                    }
                    let mut out = vec![];
                    for h in heads {
                        let is = F::Is(key.clone(), h.clone(), true);
                        let f = self.under(&is, |r| {
                            let v = r.make(key, alts.iter().filter(|a| a.head == *h).cloned().collect::<Vec<_>>());
                            r.same(&v, other, depth + 1)
                        });
                        out.push(F::and(vec![is, f]));
                    }
                    return F::or(out);
                }
                if let (Some(p), Some(q)) = (self.date(a), self.date(b)) {
                    return rel(p.sub(&q), Rel::Eq, || key.clone());
                }
                let head = &alts[0].head;
                match other {
                    Val::Term { alts: more, .. } if more.len() > 1 => self.same(other, if std::ptr::eq(other, a) { b } else { a }, depth),
                    Val::Term { alts: more, .. } if more[0].head != *head => F::False,
                    Val::Ctor { name, .. } if name != head => F::False,
                    Val::Term { .. } | Val::Ctor { .. } => match self.fields(head) {
                        Some(fs) => {
                            let mut out = vec![];
                            for (f, _) in fs {
                                let (x, y) = (self.field(a, &f), self.field(b, &f));
                                out.push(self.same(&x, &y, depth + 1));
                            }
                            F::and(out)
                        }
                        None => known,
                    },
                    Val::List(_) | Val::Each { .. } if head == "List" => known,
                    _ => F::False,
                }
            }
            (Val::List(_) | Val::Each { .. }, Val::List(_) | Val::Each { .. }) => known,
            _ => F::False,
        }
    }

    // Data jako liczba dni albo chwil, tak jak porównuje ją runtime.
    fn date(&mut self, v: &Val) -> Option<Poly> {
        match v {
            Val::Term { key, alts } if alts.len() == 1 && ["Date", "DateTime"].contains(&&alts[0].head[..]) => Some(self.var(&format!("date({})", key), 0)),
            _ => None,
        }
    }

    // a < b albo a <= b
    fn less(&mut self, a: &Val, b: &Val, strict: bool) -> F {
        let (x, y) = (a.key(), b.key());
        let known = || if strict { F::Opaque(format!("{} < {}", x, y), true) } else { F::Opaque(format!("{} < {}", y, x), false) };
        let r = if strict { Rel::Lt } else { Rel::Le };
        match (a, b) {
            _ if x == y => (!strict).into(),
            (Val::Num { p, .. }, Val::Num { p: q, .. }) => p.sub(q).map_or_else(known, |p| F::cmp(p, r)),
            (Val::Float(_), _) | (_, Val::Float(_)) => float(a).zip(float(b)).map_or_else(known, |(p, q)| (p < q || !strict && p == q).into()),
            _ => match (self.date(a), self.date(b), a.literal(), b.literal()) {
                (Some(p), Some(q), ..) => p.sub(&q).map_or_else(known, |p| F::cmp(p, r)),
                (_, _, Some(s), Some(t)) => (s < t || !strict && s == t).into(),
                _ => known(),
            },
        }
    }

    // ---------- działania ----------

    fn arith(&mut self, op: &str, a: Val, b: Val) -> Val {
        let out = self.calc(op, &a, &b);
        // Lista z dwóch list ma tyle elementów co one razem.
        if let Val::Term { alts, .. } = &out && ["List", "Bytes"].contains(&&alts[0].head[..]) {
            let n = self.len(&a).add(&self.len(&b)).and_then(|n| self.len(&out).sub(&n));
            n.into_iter().for_each(|d| self.assume(F::cmp(d, Rel::Eq)));
        }
        out
    }

    fn calc(&mut self, op: &str, a: &Val, b: &Val) -> Val {
        let key = format!("({} {} {})", a.key(), op, b.key());
        match (op, a, b) {
            (_, Val::Num { p, money: m }, Val::Num { p: q, money: n }) => {
                let money = *m || *n;
                let out = match op {
                    "+" => p.add(q),
                    "-" => p.sub(q),
                    "*" => self.product(p, q),
                    "/" => self.cut(p, q, if money { 20 } else { 0 }, false),
                    "%" if !money => self.cut(p, q, 0, false).and_then(|t| p.sub(&q.mul(&t)?)),
                    _ => return Val::Unknown(key),
                };
                match out {
                    Some(p) => Val::Num { p, money },
                    None => self.number(&key, if money { 20 } else { 0 }, money),
                }
            }
            ("+", Val::Str(p), Val::Str(q)) => {
                let mut out = p.clone();
                for part in q {
                    match (out.last_mut(), part) {
                        (Some(Part::Lit(s)), Part::Lit(t)) => s.push_str(t),
                        _ => out.push(part.clone()),
                    }
                }
                Val::Str(out)
            }
            ("+", Val::List(p), Val::List(q)) => Val::List([&p[..], &q[..]].concat()),
            ("+", Val::Term { alts: x, .. }, Val::Term { alts: y, .. }) if x.len() == 1 && y.len() == 1 && x[0].head == y[0].head && self.same_args(&y[0], &x[0]) => {
                Val::Term { key, alts: Rc::new(vec![Alt { conds: vec![], ..x[0].clone() }]) }
            }
            (_, Val::Float(_), Val::Float(_) | Val::Num { money: false, .. }) | (_, Val::Num { money: false, .. }, Val::Float(_)) => Val::Float(key),
            ("+", _, _) => {
                let (Some(x), Some(y)) = (self.inside(a), self.inside(b)) else { return Val::Unknown(key) };
                // Gdy elementy jednej listy pasują do typu drugiej, wynik ma ten typ razem z warunkami.
                for (list, t, other) in [(a, &x, b), (b, &y, a)] {
                    if let Val::Term { alts, .. } = list && self.all(other, &|r, v| r.fits(v, t)) {
                        return Val::Term { key, alts: Rc::new(vec![Alt { conds: vec![], ..alts[0].clone() }]) };
                    }
                }
                match union([x, y].concat()) {
                    Some(t) => Val::Term { key, alts: Rc::new(vec![Alt { head: "List".into(), args: vec![t], conds: vec![] }]) },
                    None => Val::Unknown(key),
                }
            }
            _ => Val::Unknown(key),
        }
    }

    // Iloczyn kwot ma najwyżej 20 miejsc po przecinku; reszta jest obcięta.
    fn product(&mut self, p: &Poly, q: &Poly) -> Option<Poly> {
        let x = p.mul(q)?;
        match (self.w.places(p), self.w.places(q)) {
            (Some(0), _) | (_, Some(0)) => Some(x),
            (Some(n), Some(m)) if n + m <= 20 => Some(x),
            _ => self.cut(&x, &Poly::int(1), 20, false),
        }
    }

    // a / b obcięte do tylu miejsc po przecinku albo (near) zaokrąglone, połówki od zera.
    // None: współczynniki nie mieszczą się w i128.
    fn cut(&mut self, a: &Poly, b: &Poly, places: u32, near: bool) -> Option<Poly> {
        let one = Poly::int(1);
        let (x, y) = match b.as_const() {
            Some(c) => (a.scale(c.inv()?)?, &one),
            None => (a.clone(), b),
        };
        let whole = y.as_const().is_some();
        if whole && self.w.places(&x).is_some_and(|n| n <= places) {
            return Some(x);
        }
        let name = format!("{}({} / {})", if near { "round" } else { "trunc" }, x.key(), y.key());
        let q = self.var(&name, places);
        if !Rc::make_mut(&mut self.seen).insert(format!("{}:{}", name, places)) {
            return Some(q);
        }
        // Dokładność 10^-20 nie zmieściłaby się w rachunkach, a do dowodów wystarcza 10^-6.
        let unit = Rat::unit(if places > 9 { 6 } else { places })?;
        let (below, above) = if near { (Rat::new(1, 2)?, Rat::new(1, 2)?) } else { (Rat::ZERO, Rat::ONE) };
        let u = q.mul(y)?;
        let zero = Poly::int(0);
        let mut cases = vec![];
        for sx in self.signs(&x) {
            for sy in if whole { vec![Rat::ONE] } else { self.signs(y) } {
                // Po zmianie znaków x >= 0 i y > 0, więc q >= 0 i u <= x < u + unit * y (przy near o pół w obie strony).
                let (x, u, w) = (x.scale(sx)?, u.scale(sx)?, y.scale(sy)?.scale(unit)?);
                cases.push(F::and(vec![
                    F::cmp(x.neg(), Rel::Le),
                    F::cmp(w.neg(), Rel::Lt),
                    F::cmp(zero.sub(&q.scale(sx.mul(sy)?)?)?, Rel::Le),
                    F::cmp(u.sub(&x)?.sub(&w.scale(below)?)?, Rel::Le),
                    F::cmp(x.sub(&u)?.sub(&w.scale(above)?)?, Rel::Lt),
                ]));
            }
        }
        self.assume(F::or(cases));
        // Obcięcie i zaokrąglenie nie zmieniają kolejności liczb.
        if self.strict && whole {
            for (n, p, x0, q0) in self.rounded.clone().into_iter().rev().take(6) {
                if (n, p) != (near, places) {
                    continue;
                }
                let (Some(dx), Some(dq)) = (x0.sub(&x), q0.sub(&q)) else { continue };
                if self.proves(&F::cmp(dx.clone(), Rel::Le)) {
                    self.assume(F::cmp(dq, Rel::Le));
                } else if self.proves(&F::cmp(dx.neg(), Rel::Le)) {
                    self.assume(F::cmp(dq.neg(), Rel::Le));
                }
            }
            self.rounded.push((near, places, x, q.clone()));
        }
        Some(q)
    }

    // Jakiego znaku może być liczba: 1 to >= 0, a -1 to <= 0.
    fn signs(&mut self, p: &Poly) -> Vec<Rat> {
        let minus = Rat::ONE.neg();
        if self.proves(&F::cmp(p.neg(), Rel::Le)) {
            vec![Rat::ONE]
        } else if self.proves(&F::cmp(p.clone(), Rel::Le)) {
            vec![minus]
        } else {
            vec![Rat::ONE, minus]
        }
    }

    fn len(&mut self, v: &Val) -> Poly {
        let keys = match v {
            Val::List(xs) => return Poly::int(xs.len() as i128),
            Val::Str(ps) => ps.clone(),
            v => vec![Part::Key(v.key())],
        };
        let mut sum = Poly::int(0);
        for k in keys {
            let n = match k {
                Part::Lit(s) => Poly::int(s.chars().count() as i128),
                Part::Key(k) => self.positive(&format!("len({})", k), 0),
            };
            sum = sum.add(&n).unwrap_or(sum);
        }
        sum
    }

    // Nieznana liczba >= 0.
    fn positive(&mut self, key: &str, places: u32) -> Poly {
        let p = self.var(key, places);
        if Rc::make_mut(&mut self.seen).insert(format!("{} >= 0", key)) {
            self.assume(F::cmp(p.neg(), Rel::Le));
        }
        p
    }

    // at i replace_at przerywają program, gdy na pozycji i nic nie ma.
    fn position(&mut self, args: &[Arg], xs: &Val, i: &Val) {
        let int = |p: Poly| Val::Num { p, money: false };
        let n = int(self.len(xs));
        let f = F::and(vec![self.less(&int(Poly::int(0)), i, false), self.less(i, &n, true)]);
        self.oblige(f, || t!("{} is a position in {}", "{} to pozycja w {}", args[1].value, args[0].value));
    }

    fn builtin(&mut self, name: &str, args: &[Arg], vs: Vec<Val>) -> Res {
        let key = format!("{}({})", name, keys(&vs));
        let shown = || format!("{}({})", name, args.iter().map(|a| a.value.to_string()).collect::<Vec<_>>().join(", "));
        let int = |p: Poly| Val::Num { p, money: false };
        for (k, (v, t)) in vs.iter().zip(wanted(name)).enumerate() {
            self.wants(v, t, &args[k].value);
        }
        Ok(match (name, &vs[..]) {
            ("len", [x]) => int(self.len(x)),
            ("round", [Val::Num { p, money: true }, n]) => match n.int() {
                Some(n) => match self.cut(p, &Poly::int(1), n.clamp(0, 20) as u32, true) {
                    Some(p) => Val::Num { p, money: true },
                    None => self.number(&key, 20, true),
                },
                None => self.number(&key, 20, true),
            },
            ("round" | "floor", [x @ Val::Num { money: false, .. }, ..]) => x.clone(),
            ("round" | "abs", [Val::Float(_), ..]) => Val::Float(key),
            ("floor", [Val::Num { p, .. }]) => {
                if self.w.places(p) == Some(0) {
                    return Ok(int(p.clone()));
                }
                let n = self.var(&key, 0);
                if let (Some(d), true) = (n.sub(p), Rc::make_mut(&mut self.seen).insert(key)) {
                    let above = d.neg().sub(&Poly::int(1));
                    self.assume(F::cmp(d, Rel::Le));
                    above.into_iter().for_each(|d| self.assume(F::cmp(d, Rel::Lt)));
                }
                int(n)
            }
            ("abs", [Val::Num { p, money }]) => {
                let positive = self.branch(F::cmp(p.neg(), Rel::Le));
                Val::Num { p: if positive { p.clone() } else { p.neg() }, money: *money }
            }
            ("min" | "max", [a, b]) => {
                if !works("-", &[self.heads(a), self.heads(b)]) {
                    self.oblige(F::Opaque(format!("{} działa", key), true), || t!("{} works on these types", "{} działa na tych typach", shown()));
                    return Ok(Val::Unknown(key));
                }
                // Z równych liczb zostaje pierwsza.
                let second = if name == "max" { self.less(a, b, true) } else { self.less(b, a, true) };
                match (a, b) {
                    (Val::Num { p, money: m }, Val::Num { p: q, money: n }) => {
                        let p = if self.branch(second) { q } else { p };
                        Val::Num { p: p.clone(), money: *m || *n }
                    }
                    (Val::Float(_), Val::Float(_)) => if self.branch(second) { b.clone() } else { a.clone() },
                    (Val::Float(_), Val::Num { .. }) | (Val::Num { .. }, Val::Float(_)) => Val::Float(key),
                    _ => Val::Unknown(key),
                }
            }
            ("to_money", [Val::Num { p, .. }, _]) => Val::Num { p: p.clone(), money: true },
            ("to_money", [_, n]) => self.number(&key, n.int().map_or(20, |n| n.clamp(0, 20) as u32), true),
            ("sqrt", [x]) => {
                let f = self.less(&int(Poly::int(0)), x, false);
                self.oblige(f, || t!("{} is not negative", "{} nie jest ujemne", args[0].value));
                Val::Float(key)
            }
            ("sum", [xs]) if !self.summable(xs) => {
                self.oblige(F::Opaque(format!("{} działa", key), true), || t!("{} is a list of numbers of one kind", "{} to lista liczb jednego rodzaju", args[0].value));
                Val::Unknown(key)
            }
            ("sum", [Val::List(xs)]) => xs.iter().fold(int(Poly::int(0)), |sum, x| self.arith("+", sum, x.clone())),
            ("sum", [xs]) => {
                let Some((_, items)) = self.items(xs) else { return Ok(Val::Unknown(key)) };
                let mut money = None;
                let mut places = 0;
                for (_, x) in &items {
                    let Val::Num { p, money: m } = x else { return Ok(Val::Unknown(key)) };
                    if *money.get_or_insert(*m) != *m {
                        return Ok(Val::Unknown(key));
                    }
                    places = places.max(self.w.places(p).unwrap_or(20).min(20));
                }
                // Suma pustej listy to 0 typu Int, także dla List<Money>.
                let n = self.len(xs);
                if !self.branch(F::cmp(n.neg(), Rel::Lt)) {
                    return Ok(int(Poly::int(0)));
                }
                let p = if self.all(xs, &|r, x| r.less(&int(Poly::int(0)), x, false)) {
                    self.positive(&key, places)
                } else {
                    self.var(&key, places)
                };
                Val::Num { p, money: money.unwrap_or(false) }
            }
            ("replace_at", [xs, i, x]) => {
                self.position(args, xs, i);
                let known = match xs {
                    Val::Term { alts, .. } if alts.len() == 1 => Some(alts[0].clone()),
                    _ => None,
                };
                let alt = match (xs, i.int(), known) {
                    (Val::List(xs), Some(i), _) if (0..xs.len() as i128).contains(&i) => {
                        let mut xs = xs.clone();
                        xs[i as usize] = x.clone();
                        return Ok(Val::List(xs));
                    }
                    (_, _, Some(a)) if a.head == "Bytes" => {
                        self.wants(x, "Int", &args[2].value);
                        let f = F::and(vec![self.less(&int(Poly::int(0)), x, false), self.less(x, &int(Poly::int(255)), false)]);
                        self.oblige(f, || t!("{} is a number from 0 to 255", "{} to liczba od 0 do 255", args[2].value));
                        a
                    }
                    (_, _, a) => {
                        // Typ elementów zostaje, gdy nowa wartość do niego pasuje, a inaczej się rozszerza.
                        let old = match a {
                            Some(a) if a.head == "List" => a.args.first().cloned(),
                            Some(_) => None,
                            None => self.inside(xs).and_then(union),
                        };
                        let Some(old) = old else { return Ok(Val::Unknown(key)) };
                        let f = self.fits(x, &self.alts_of(&old));
                        let t = match self.type_of(x) {
                            _ if self.proves(&f) => old,
                            None => return Ok(Val::Unknown(key)),
                            Some(t) => TypeExpr::Union(old.alts().into_iter().chain(t.alts()).cloned().collect()),
                        };
                        Alt { head: "List".into(), args: vec![t], conds: vec![] }
                    }
                };
                let out = Val::Term { key, alts: Rc::new(vec![Alt { conds: vec![], ..alt }]) };
                self.sized(&out, Rel::Eq, xs);
                out
            }
            ("at", [xs, i]) => {
                self.position(args, xs, i);
                match (xs, i.int()) {
                    (Val::List(xs), Some(i)) if (0..xs.len() as i128).contains(&i) => xs[i as usize].clone(),
                    (Val::Term { alts, .. }, _) if alts[0].head == "Bytes" => {
                        let p = self.positive(&key, 0);
                        let top = p.sub(&Poly::int(255)).map(|p| F::cmp(p, Rel::Le));
                        top.into_iter().for_each(|f| self.assume(f));
                        int(p)
                    }
                    (Val::List(all), _) if all.len() <= TABLE => {
                        let v = self.element(xs, key);
                        let mut rows = vec![];
                        for (k, x) in all.iter().enumerate() {
                            rows.push(F::and(vec![self.same(i, &int(Poly::int(k as i128)), 0), self.same(&v, x, 0)]));
                        }
                        self.assume(F::or(rows));
                        v
                    }
                    _ => self.element(xs, key),
                }
            }
            ("get", [Val::Term { alts, .. }, _]) if alts.len() == 1 && alts[0].args.len() == 2 => {
                let alts = [self.alts_of(&alts[0].args[1]), self.named("NoKey")].concat();
                self.make(&key, alts)
            }
            ("contains", [x, y]) => {
                if self.heads(x) != Some(["List".into()].into()) {
                    self.wants(x, "String", &args[0].value);
                    self.wants(y, "String", &args[1].value);
                }
                Val::Bool(F::Opaque(key, true))
            }
            ("join", [xs, _]) => {
                if !self.all(xs, &|r, x| (r.heads(x) == Some(["String".into()].into())).into()) {
                    self.oblige(F::Opaque(format!("{} działa", key), true), || t!("{} is a list of texts", "{} to lista tekstów", args[0].value));
                }
                let alts = self.named("String");
                self.make(&key, alts)
            }
            ("empty_map", []) => Val::Term { key, alts: Rc::new(self.named("Map")) },
            ("put", [Val::Term { alts, .. }, k, v]) if alts.len() == 1 && alts[0].head == "Map" => {
                let mut args = alts[0].args.clone();
                for (i, x) in [k, v].into_iter().enumerate() {
                    let fits = args.get(i).is_some_and(|t| {
                        let f = self.fits(x, &self.alts_of(t));
                        self.proves(&f)
                    });
                    // Pusty słownik dostaje typ od pierwszego wpisu, a wpis innego typu go rozszerza.
                    match self.type_of(x) {
                        _ if fits => {}
                        None => return Ok(Val::Unknown(key)),
                        Some(t) if i < args.len() => args[i] = TypeExpr::Union(args[i].alts().into_iter().chain(t.alts()).cloned().collect()),
                        Some(t) => args.push(t),
                    }
                }
                Val::Term { key, alts: Rc::new(vec![Alt { head: "Map".into(), args, conds: vec![] }]) }
            }
            ("drop_key", [Val::Term { alts, .. }, _]) if alts.len() == 1 => Val::Term { key, alts: Rc::new(vec![Alt { conds: vec![], ..alts[0].clone() }]) },
            ("keys" | "values", [Val::Term { alts, .. }]) if alts.len() == 1 && alts[0].args.len() == 2 => {
                let t = alts[0].args[(name == "values") as usize].clone();
                Val::Term { key, alts: Rc::new(self.alts_of(&generic("List", vec![t]))) }
            }
            ("sort_by" | "distinct", [xs, ..]) => return self.list(name, key, xs.clone(), args.get(1).map(|a| &a.value)),
            ("group_by", [xs, _]) => {
                // Kluczy jest tyle co elementów, a grup może być mniej.
                let keys = self.list("map", format!("klucze {}", key), xs.clone(), args.get(1).map(|a| &a.value))?;
                match (self.type_of(&keys), self.type_of(xs)) {
                    (Some(TypeExpr::Name { args: mut k, .. }), Some(xs)) if k.len() == 1 => {
                        k.push(xs);
                        Val::Term { key, alts: Rc::new(vec![Alt { head: "Map".into(), args: k, conds: vec![] }]) }
                    }
                    _ => Val::Unknown(key),
                }
            }
            ("starts_with", [Val::Str(ps), p]) if p.literal().is_some() => {
                let p = p.literal().unwrap();
                let first = if let Some(Part::Lit(s)) = ps.first() { s } else { "" };
                match () {
                    _ if first.starts_with(p) => Val::Bool(F::True),
                    _ if ps.len() < 2 && (ps.is_empty() || !first.is_empty()) || !p.starts_with(first) => Val::Bool(F::False),
                    _ => Val::Bool(F::Opaque(key, true)),
                }
            }
            ("matches", [x, re]) => {
                let text = |v: &Val| v.literal().map(rt::s);
                let ok = text(re).is_some_and(|re| rt::b_matches(rt::s(""), re).is_ok());
                self.oblige(ok.into(), || t!("{} does not stop the program", "{} nie przerwie programu", shown()));
                match (text(x), text(re)) {
                    (Some(x), Some(re)) => constant(rt::b_matches(x, re), key),
                    _ => Val::Bool(F::Opaque(key, true)),
                }
            }
            ("only_digits", [x]) if x.literal().is_some() => constant(rt::b_only_digits(rt::s(x.literal().unwrap())), key),
            ("valid_email", [x]) if x.literal().is_some() => constant(rt::b_valid_email(rt::s(x.literal().unwrap())), key),
            ("nip_checksum_ok", [x]) if x.literal().is_some() => constant(rt::b_nip_checksum_ok(rt::s(x.literal().unwrap())), key),
            _ => {
                if ["bytes", "slice", "char", "password_hash", "to_json", "bit_and", "bit_or", "bit_xor", "shift_left", "shift_right"].contains(&name) {
                    self.oblige(F::Opaque(format!("{} działa", key), true), || t!("{} does not stop the program", "{} nie przerwie programu", shown()));
                }
                // Skrót ma zawsze 32 bajty, więc pasuje np. do Bytes(len(value) == 32).
                if name == "sha256" {
                    let size = crate::parser::parse_expr_src("len(value) == 32", "", 0).ok();
                    return Ok(self.make(&key, vec![Alt { head: "Bytes".into(), args: vec![], conds: size.into_iter().collect() }]));
                }
                let t = match name {
                    "segments" | "split" | "chars" => "List<String>",
                    "starts_with" | "contains" | "only_digits" | "nip_checksum_ok" | "valid_email" | "password_matches" | "has_key" => "Bool",
                    "bytes" | "to_bytes" | "slice" => "Bytes",
                    "bit_and" | "bit_or" | "bit_xor" | "shift_left" | "shift_right" | "floor" => "Int",
                    "to_float" => "Float",
                    "to_string" | "to_json" | "trim" | "remove" | "drop_prefix" | "pad_left" | "lower" | "upper" | "join" | "char" | "to_hex" | "password_hash" => "String",
                    _ => match BUILTIN_TRY.iter().find(|t| t.0 == name && !t.1.is_empty()) {
                        Some((_, ok, error)) => {
                            let alts = [self.named(ok), self.named(error)].concat();
                            return Ok(self.make(&key, alts));
                        }
                        None => return Ok(Val::Unknown(key)),
                    },
                };
                let alts = self.named(t);
                self.make(&key, alts)
            }
        })
    }
}

fn constant(v: rt::R, key: String) -> Val {
    match v {
        Ok(V::Bool(b)) => Val::Bool(b.into()),
        _ => Val::Unknown(key),
    }
}

fn text(alts: &[Alt]) -> String {
    alts.iter().map(|a| a.text()).collect::<Vec<_>>().join(" | ")
}

type Heads = Option<BTreeSet<String>>;

// Czy działanie na wartościach takich typów nie przerwie programu.
fn works(op: &str, heads: &[Heads]) -> bool {
    let all = |t: &[&str]| heads.iter().all(|h| h.as_ref().is_some_and(|h| h.iter().all(|h| t.contains(&&h[..]))));
    let num = all(&["Int", "Money"]) || all(&["Int", "Float"]);
    match op {
        "%" => all(&["Int"]),
        "-" | "*" | "/" => num,
        "+" => num || all(&["String"]) || all(&["List"]) || all(&["Bytes"]),
        _ => num || all(&["String"]) || all(&["Date"]) || all(&["DateTime"]),
    }
}

// Typy argumentów funkcji wbudowanej; pusty to dowolny typ.
fn wanted(name: &str) -> &'static [&'static str] {
    match name {
        "len" => &["String|List|Map|Bytes"],
        "at" | "replace_at" => &["List|Bytes", "Int"],
        "sum" | "distinct" | "sort_by" | "group_by" => &["List"],
        "join" => &["List", "String"],
        "get" | "has_key" | "put" | "drop_key" | "keys" | "values" => &["Map"],
        "to_money" => &["Int|Float", "Int"],
        "to_float" | "floor" | "abs" => &["Int|Money|Float"],
        "min" | "max" => &["Int|Money|Float", "Int|Money|Float"],
        "sqrt" => &["Int|Float"],
        "pad_left" => &["String", "Int", "String"],
        "to_text" | "to_hex" | "sha256" => &["Bytes"],
        // Te przyjmują wszystko albo i tak muszą się udowodnić w całości (oblige w builtin).
        "to_string" | "round" | "empty_map" | "contains" => &[],
        "bytes" | "slice" | "char" | "to_json" | "bit_and" | "bit_or" | "bit_xor" | "shift_left" | "shift_right" => &[],
        _ => &["String", "String"],
    }
}

fn union(alts: Vec<Alt>) -> Option<TypeExpr> {
    let mut ts: Vec<TypeExpr> = alts.into_iter().map(|a| generic(&a.head, a.args)).collect();
    if ts.len() < 2 { ts.pop() } else { Some(TypeExpr::Union(ts)) }
}

fn generic(head: &str, args: Vec<TypeExpr>) -> TypeExpr {
    TypeExpr::Name { name: head.into(), args, cond: None, fields: None, line: 0 }
}

// Równość tekstów sklejonych z kawałków. None: nie wiadomo.
fn texts(a: &[Part], b: &[Part]) -> Option<F> {
    let (mut a, mut b) = (a.to_vec(), b.to_vec());
    for back in [false, true] {
        loop {
            let i = |v: &Vec<Part>| if back { v.len().wrapping_sub(1) } else { 0 };
            let (Some(x), Some(y)) = (a.get(i(&a)).cloned(), b.get(i(&b)).cloned()) else { break };
            let (x, y) = match (x, y) {
                (Part::Lit(x), Part::Lit(y)) => {
                    let n = if back {
                        x.chars().rev().zip(y.chars().rev()).take_while(|(p, q)| p == q).map(|(p, _)| p.len_utf8()).sum::<usize>()
                    } else {
                        x.chars().zip(y.chars()).take_while(|(p, q)| p == q).map(|(p, _)| p.len_utf8()).sum::<usize>()
                    };
                    let rest = |s: &str| if back { s[..s.len() - n].to_string() } else { s[n..].to_string() };
                    (rest(&x), rest(&y))
                }
                (x, y) if x == y => (String::new(), String::new()),
                _ => break,
            };
            for (v, s) in [(&mut a, &x), (&mut b, &y)] {
                let i = if back { v.len() - 1 } else { 0 };
                if s.is_empty() {
                    v.remove(i);
                } else {
                    v[i] = Part::Lit(s.clone());
                }
            }
            if !x.is_empty() && !y.is_empty() {
                return Some(F::False);
            }
        }
    }
    let lit = |v: &[Part]| v.iter().any(|p| matches!(p, Part::Lit(_)));
    match (&a[..], &b[..]) {
        ([], []) => Some(F::True),
        ([], v) | (v, []) if lit(v) => Some(F::False),
        ([], [Part::Key(k)]) | ([Part::Key(k)], []) => Some(F::Is(format!("tekst {}", k), String::new(), true)),
        ([Part::Lit(s)], [Part::Key(k)]) | ([Part::Key(k)], [Part::Lit(s)]) => Some(F::Is(format!("tekst {}", k), s.clone(), true)),
        _ => None,
    }
}

// Money(round(value, 2) == value): kwota z tyloma miejscami po przecinku.
fn grid(a: &Alt) -> Option<u32> {
    fn round(l: &Expr, r: &Expr) -> Option<u32> {
        match (&l.kind, &r.kind) {
            (ExprKind::Call { name, args }, ExprKind::Ident(x)) if name == "round" && x == VALUE => match &args[..] {
                [Arg { value: Expr { kind: ExprKind::Ident(y), .. }, .. }, Arg { value: Expr { kind: ExprKind::Int(n @ 0..=9), .. }, .. }] if y == VALUE => Some(*n as u32),
                _ => None,
            },
            _ => None,
        }
    }
    fn find(e: &Expr) -> Option<u32> {
        match &e.kind {
            ExprKind::Bin { op, l, r } if *op == "&&" => find(l).or_else(|| find(r)),
            ExprKind::Bin { op, l, r } if *op == "==" => round(l, r).or_else(|| round(r, l)),
            _ => None,
        }
    }
    a.conds.iter().find_map(find)
}

// Czy z wyrażenia można wyjść z funkcji: przez try albo `or return`.
fn exits(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Try(_) => true,
        ExprKind::As { alt: Some(a), .. } if !matches!(**a, ast::Alt::Value(_)) => true,
        _ => children(e).into_iter().any(exits),
    }
}

// Wszystkie instrukcje, także w blokach lambd i po `or`.
fn each_stmt<'s>(ss: &'s [Stmt], f: &mut dyn FnMut(&'s Stmt)) {
    for s in ss {
        f(s);
        let (es, bs): (Vec<&Expr>, Vec<&Vec<Stmt>>) = match s {
            Stmt::Set { expr, .. } | Stmt::Expr { expr, .. } => (vec![expr], vec![]),
            Stmt::Return { expr, .. } => (expr.iter().collect(), vec![]),
            Stmt::If { cond, then, els, .. } => (vec![cond], std::iter::once(then).chain(els).collect()),
            Stmt::For { iter, body, .. } => (vec![iter], vec![body]),
            Stmt::While { cond, body, .. } => (vec![cond], vec![body]),
            Stmt::Match { subjects, arms, .. } => (subjects.iter().collect(), arms.iter().map(|a| &a.body).collect()),
        };
        es.into_iter().for_each(|e| each_block(e, f));
        bs.into_iter().for_each(|b| each_stmt(b, f));
    }
}

fn each_block<'s>(e: &'s Expr, f: &mut dyn FnMut(&'s Stmt)) {
    match &e.kind {
        ExprKind::Lambda { body: LambdaBody::Block(b), .. } => each_stmt(b, f),
        ExprKind::Lambda { body: LambdaBody::Expr(e), .. } => each_block(e, f),
        ExprKind::As { alt: Some(a), .. } => {
            if let ast::Alt::Block(b) = &**a {
                each_stmt(b, f);
            }
        }
        _ => {}
    }
    children(e).into_iter().for_each(|c| each_block(c, f));
}

// Miejsce w kodzie jako klucz: dwa takie same wywołania w jednej linii to dwa miejsca.
fn site<T: ?Sized>(e: &T) -> usize {
    std::ptr::from_ref(e).addr()
}

// Wszystkie wyrażenia w kodzie po kolei, także w lambdach.
fn each_expr<'s>(ss: &'s [Stmt], f: &mut dyn FnMut(&'s Expr)) {
    fn deep<'s>(e: &'s Expr, f: &mut dyn FnMut(&'s Expr)) {
        children(e).into_iter().for_each(|c| deep(c, f));
        if let ExprKind::Lambda { body: LambdaBody::Expr(b), .. } = &e.kind {
            deep(b, f);
        }
        f(e);
    }
    each_stmt(ss, &mut |s| match s {
        Stmt::Set { expr, .. } | Stmt::Expr { expr, .. } | Stmt::Return { expr: Some(expr), .. } => deep(expr, f),
        Stmt::If { cond, .. } | Stmt::While { cond, .. } => deep(cond, f),
        Stmt::For { iter, .. } => deep(iter, f),
        Stmt::Match { subjects, .. } => subjects.iter().for_each(|e| deep(e, f)),
        Stmt::Return { expr: None, .. } => {}
    });
}

fn assigned(ss: &[Stmt]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    each_stmt(ss, &mut |s| {
        if let Stmt::Set { name, .. } = s {
            out.insert(name.clone());
        }
    });
    out
}

fn loops(ss: &[Stmt]) -> bool {
    let mut out = false;
    each_stmt(ss, &mut |s| out |= matches!(s, Stmt::For { .. } | Stmt::While { .. }));
    out
}

fn free(e: &Expr) -> HashSet<String> {
    let mut out = HashSet::new();
    free_into(e, &mut out);
    out
}
fn free_into(e: &Expr, out: &mut HashSet<String>) {
    match &e.kind {
        ExprKind::Ident(n) => {
            out.insert(n.clone());
        }
        ExprKind::Lambda { param, body } => {
            let mut inner = HashSet::new();
            match body {
                LambdaBody::Expr(b) => free_into(b, &mut inner),
                // Blok lambdy: ostrożnie wszystkie nazwy z otoczenia są w użyciu.
                LambdaBody::Block(_) => {
                    inner.insert("\u{0}blok".into());
                }
            }
            inner.remove(param);
            out.extend(inner);
        }
        _ => {
            for c in children(e) {
                free_into(c, out);
            }
        }
    }
}
// Warunki zapisane w typie.
fn conds(t: &TypeExpr) -> Vec<&Expr> {
    match t {
        TypeExpr::Union(ts) => ts.iter().flat_map(conds).collect(),
        TypeExpr::Name { args, cond, .. } => args.iter().flat_map(conds).chain(cond.as_deref()).collect(),
    }
}
fn children(e: &Expr) -> Vec<&Expr> {
    match &e.kind {
        ExprKind::Field { obj, .. } | ExprKind::Not(obj) | ExprKind::Neg(obj) | ExprKind::Try(obj) => vec![obj],
        ExprKind::Is { e, ty, .. } => std::iter::once(&**e).chain(conds(ty)).collect(),
        ExprKind::As { e, ty, alt } => {
            let mut v: Vec<&Expr> = std::iter::once(&**e).chain(conds(ty)).collect();
            if let Some(ast::Alt::Value(x) | ast::Alt::Return(Some(x))) = alt.as_deref() {
                v.push(x);
            }
            v
        }
        ExprKind::With { e, fields } => std::iter::once(&**e).chain(fields.iter().map(|(_, v)| v)).collect(),
        ExprKind::Bin { l, r, .. } => vec![l, r],
        ExprKind::List(xs) => xs.iter().collect(),
        ExprKind::Call { args, .. } => args.iter().map(|a| &a.value).collect(),
        ExprKind::Method { obj, args, .. } => std::iter::once(&**obj).chain(args.iter().map(|a| &a.value)).collect(),
        ExprKind::Html(segs) => segs
            .iter()
            .filter_map(|s| match s {
                HtmlSeg::Expr(x) => Some(x),
                HtmlSeg::Lit(_) => None,
            })
            .collect(),
        _ => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(src: &str, name: &str) -> Option<bool> {
        let f = crate::parser::parse_file(src, "impl/t.impl.sowa", "t", true).unwrap_or_else(|d| panic!("{}", d));
        let files = vec![f];
        let env = Env::build(&files);
        prove(&env, name)
    }

    #[test]
    fn literals_and_match() {
        let src = "type Rate = A | B\nfn pct(r: Rate) -> Int(value >= 0 && value <= 23)\n  match r\n    A => return 23\n    B => return 0\n";
        assert_eq!(run(src, "pct"), Some(true));
        let src = "type Rate = A | B\nfn pct(r: Rate) -> Int(value >= 0 && value <= 23)\n  match r\n    A => return 24\n    B => return 0\n";
        assert_eq!(run(src, "pct"), Some(false));
    }

    #[test]
    fn params_and_if() {
        let src = "fn f(x: Int(value > 0)) -> Int(value > 1)\n  return x + 1\n";
        assert_eq!(run(src, "f"), Some(true));
        let src = "fn f(x: Int) -> Int(value >= 0)\n  if x < 0\n    return 0 - x\n  return x\n";
        assert_eq!(run(src, "f"), Some(true));
        let src = "fn f(x: Int) -> Int(value >= 0)\n  return x\n";
        assert_eq!(run(src, "f"), Some(false));
        assert_eq!(run("fn f(x: Int) -> Int\n  return x\n", "f"), None);
    }

    #[test]
    fn records_and_calls() {
        let src = "type T
  a: Money
  b: Money
  c: Money

fn t(x: Money, y: Money) -> T(value.c == value.a + value.b)
  var a = x
  a = a + 1
  return T(a: a, b: y, c: a + y)
fn u(x: Money) -> T(value.c == value.a + value.b)
  t0 = t(x, x)
  return T(a: t0.a, b: t0.b, c: t0.c)
fn w(x: Money) -> T(value.c == value.a + value.b)
  return t(x, 1)
";
        assert_eq!(run(src, "t"), Some(true));
        assert_eq!(run(src, "u"), Some(true));
        assert_eq!(run(src, "w"), Some(true));
    }

    // Przypadki, w których łatwo o fałszywy dowód.
    #[test]
    fn no_false_proofs() {
        let src = "type T
  a: Int
  b: Int
  c: Int

fn f() -> T(value.c == value.a + value.b)
  var k = 0
  y = k
  k = 5
  return T(a: y, b: 0, c: k)
fn g(x: Money(value > 0)) -> Money(value >= 0.01)
  return x
fn h(x: Int(value > 0)) -> Int(value >= 1)
  return x
fn i(x: Int) -> Int(value > 0)
  y = x as Int(value > 5) or 0
  return y
fn j(x: Int) -> Int(value >= 0)
  y = x as Int(value > 5) or 0
  return y
";
        assert_eq!(run(src, "f"), Some(false));
        assert_eq!(run(src, "g"), Some(false));
        assert_eq!(run(src, "h"), Some(true));
        assert_eq!(run(src, "i"), Some(false));
        assert_eq!(run(src, "j"), Some(true));
    }

    // Solver liczy dokładnie, a f64 zaokrągla: `x + 1 > x` nie zachodzi dla 1e16, `0.1 + 0.2` to nie
    // `0.3`, `x / 2` może dać 0, a `0.3` i `0.29999999999999999` to ta sama liczba.
    #[test]
    fn no_proofs_for_float() {
        let src = "type P
  a: Float
  b: Float
type Half = Float(value > 0)
type Deep = Tip(x: Float) | End

fn grows(x: Float) -> Float(value > x)
  return x + 1
fn half(x: Half) -> Half
  return x / 2.0
fn product(x: Half, y: Half) -> Half
  return x * y
fn constant() -> Float(value == 0.3)
  return 0.1 + 0.2
fn branch() -> Int(value >= 0)
  x = 0.1 + 0.2
  if x == 0.3
    return 1
  return 0 - 1
fn mixed(n: Int) -> Int(value >= 0)
  x = n + 0.5
  if x > n
    return 1
  return 0 - 1
fn negated(n: Int) -> Int(value >= 0)
  if 0.1 * 3.0 != 0.3
    return 0 - 1
  return 1
fn fields(p: P) -> Int(value >= 0)
  if p.a + p.b - p.b == p.a
    return 1
  return 0 - 1
fn variant(d: Deep) -> Int(value >= 0)
  match d
    Tip t =>
      if t.x + 1 > t.x
        return 1
      return 0 - 1
    End => return 1
fn converted(n: Int) -> Int(value >= 0)
  x = to_float(n)
  if x / 3 * 3 == x
    return 1
  return 0 - 1
fn root(n: Int(value >= 0)) -> Int(value >= 0)
  r = sqrt(n)
  if r * r == n
    return 1
  return 0 - 1
fn total(xs: List<Float>) -> Int(value >= 0)
  s = sum(xs)
  if s + 1 > s
    return 1
  return 0 - 1
fn read(t: String) -> Int(value >= 0)
  x = parse_float(t) as Float or 0
  if x + 1 > x
    return 1
  return 0 - 1
fn loops(n: Int) -> Int(value >= 0)
  var x = 0.0
  var i = 0
  while i < n
    x = x + 0.1
    i = i + 1
  if x + 1 > x
    return 1
  return 0 - 1
fn called(n: Int) -> Int(value >= 0)
  if grows(n) > n
    return 1
  return 0 - 1
fn difference(x: Float) -> Int(value >= 0)
  if x + 1 - x == 1
    return 1
  return 0 - 1
fn step(x: Half) -> Float(value >= 1)
  return x
fn close(x: Float(value >= 0.3)) -> Float(value > 0.29999999999999999)
  return x
fn between(x: Float) -> Int(value >= 0)
  if x > 0 && x < 1
    return 0 - 1
  return 1
fn lambda(xs: List<Int>) -> Int(value >= 0)
  if xs == [] || at(xs.map(x => x + 0.5), 0) != at(xs.map(x => x + 0.25), 0)
    return 1
  return 0 - 1
";
        let mut f = crate::parser::parse_file(src, "impl/t.impl.sowa", "t", true).unwrap_or_else(|d| panic!("{}", d));
        crate::ast::each_expr_file(&mut f, &mut |e| {
            if let ExprKind::Dec(s) = &mut e.kind {
                e.kind = ExprKind::Float(std::mem::take(s));
            }
        });
        let names: Vec<String> = src.lines().filter_map(|l| l.strip_prefix("fn ")).map(|l| l[..l.find('(').unwrap()].to_string()).collect();
        let files = vec![f];
        let env = Env::build(&files);
        assert_eq!(names.len(), 20);
        for n in names {
            assert_eq!(prove(&env, &n), Some(false), "{}", n);
        }
    }

    #[test]
    fn variants_and_as() {
        let src = "type S = Draft | Done
type Doc
  s: S

type E = Nope
fn mk(d: Doc) -> Doc(value.s == Done) | E
  if d.s == Done
    return d
  return Nope
fn mk2(d: Doc) -> Doc(value.s == Done) | E
  x = d as Doc(value.s == Done) or return Nope
  return x
fn mk3(d: Doc) -> Doc(value.s == Done) | E
  return d
fn mk4(d: Doc) -> Doc(value.s == Done) | E
  return d with s: Done
fn mk5(d: Doc) -> Doc(value.s == Done) | E
  return d with s: Draft
fn path(n: String) -> String(starts_with(value, \"/a/\"))
  return \"/a/\" + n
";
        assert_eq!(run(src, "mk"), Some(true));
        assert_eq!(run(src, "mk2"), Some(true));
        assert_eq!(run(src, "mk3"), Some(false));
        assert_eq!(run(src, "mk4"), Some(true));
        assert_eq!(run(src, "mk5"), Some(false));
        assert_eq!(run(src, "path"), Some(true));
    }

    // `n = try parse_int(t)` daje tyle samo co `n = parse_int(t) as Int or return NotANumber`.
    #[test]
    fn try_before_builtin() {
        let src = "fn checked(t: String) -> Int(value >= 0) | NotANumber
  n = try parse_int(t)
  if n < 0
    return 0
  return n
fn unused(m: Map<String, Int>) -> Int(value >= 0) | NoKey
  n = try get(m, \"a\")
  return 0
fn unchecked(t: String) -> Int(value >= 0) | NotANumber
  n = try parse_int(t)
  return n
fn direct(t: String) -> Int(value >= 0) | NotANumber
  return try parse_int(t)
fn from_map(m: Map<String, Int>) -> Int(value >= 0) | NoKey
  return try get(m, \"a\")
fn float(t: String) -> Int(value >= 0) | NotANumber
  x = try parse_float(t)
  if x + 1 > x
    return 1
  return 0 - 1
";
        for (name, proved) in [
            ("checked", true),
            ("unused", true),
            ("unchecked", false),
            ("direct", false),
            ("from_map", false),
            ("float", false),
        ] {
            assert_eq!(run(src, name), Some(proved), "{}", name);
        }
    }
}
