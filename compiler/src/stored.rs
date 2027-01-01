// Dane w bazie w sowa review --base REF: kolekcje, w których po zmianie typu zostaną wartości nie do
// odczytania albo takie, z których zapis coś skasuje.
//
// Typ kolekcji wynika z kodu: to T z `db.get<T>` i `db.all<T>`. Raport bierze typy, którymi kolekcję czytała
// wersja bazowa, i sprawdza, czy każdą ich wartość przeczyta nowa wersja. Reguły są te same, co w runtime
// (`read` w runtime.rs): pole spoza typu się pomija, a brakujące wolno mieć tylko liście, NoValue i NoField.
// Samych danych raport nie widzi, więc mówi o typach. Nie wie też o kolekcji, którą wersja bazowa tylko
// zapisywała, bo typu z `save` w kodzie nie widać.

use crate::ast::*;
use crate::env::{BUILTIN_UNIONS, Env};
use crate::graph::{self, Node};
use crate::runtime::{own_name, pl, tr};
use crate::solver::Verdict;
use crate::uses;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashSet};

type Graph = BTreeMap<String, Node>;
// Czy z warunków starego typu wynikają warunki nowego, gdy oba mają ten sam typ bazowy.
pub type Implies<'a> = dyn Fn(&str, &[Expr], &[Expr]) -> Verdict + 'a;

// Jedna kolekcja w raporcie.
pub struct Row {
    pub coll: String,
    pub at: String,
    pub text: String,
    pub note: Option<String>,
    // Stare wartości nie pasują i nic ich nie zamienia.
    pub open: bool,
}

// Miejsce w kodzie, które czyta kolekcję.
struct Site {
    func: String,
    at: String,
    ty: TypeExpr,
}

#[derive(Default)]
struct Coll {
    // Nazwa wpisana w kodzie wprost, a nie wyrażenie.
    literal: bool,
    // Pierwsze użycie: plik i linia.
    at: (String, usize),
    reads: Vec<Site>,
    writers: BTreeSet<String>,
}

impl Coll {
    fn at(&self) -> String {
        format!("{}:{}", self.at.0, self.at.1)
    }
}

// Kolekcje z kodu programu, także z `tx` w transakcji. Kodu z tests/ tu nie ma, bo działa na pustej bazie.
fn colls(env: &Env) -> BTreeMap<String, Coll> {
    let mut out: BTreeMap<String, Coll> = BTreeMap::new();
    for (func, i) in env.fns.iter().filter(|(_, i)| !i.is_test()) {
        let Some((d, f)) = i.imp else { continue };
        let mut body = d.body.clone().unwrap_or_default();
        let dbs = uses::databases(d, &mut body);
        if dbs.is_empty() {
            continue;
        }
        each_expr(&mut body, &mut |e| {
            let ExprKind::Method { obj, name, targs, args } = &e.kind else { return };
            if !matches!(&obj.kind, ExprKind::Ident(n) if dbs.contains(n)) {
                return;
            }
            let named = args.iter().find(|a| a.name.as_deref() == Some("collection"));
            let Some(coll) = named.or_else(|| args.iter().find(|a| a.name.is_none())).filter(|_| name != "transaction") else { return };
            let (key, literal) = match &coll.value.kind {
                ExprKind::Str(s) => (s.clone(), true),
                _ => (coll.value.to_string(), false),
            };
            let here = (f.path.clone(), e.line);
            let at = format!("{}:{}", f.path, e.line);
            let c = out.entry(key).or_insert_with(|| Coll { literal, at: here.clone(), ..Default::default() });
            c.at = here.min(std::mem::take(&mut c.at));
            match (name.as_str(), targs.first()) {
                ("get" | "all", Some(t)) => c.reads.push(Site { func: func.clone(), at, ty: t.clone() }),
                ("save", _) => drop(c.writers.insert(func.clone())),
                _ => {}
            }
        });
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    // Nie pasuje żadna stara wartość.
    All,
    // Może nie pasować część wartości.
    Some,
    // Wartość pasuje, ale bez tego pola.
    Lost,
}

#[derive(Clone)]
struct Gap {
    kind: Kind,
    text: String,
    at: String,
}

fn blocking(gs: &[Gap]) -> bool {
    gs.iter().any(|g| g.kind != Kind::Lost)
}

// Porównanie typu, którym wartość zapisano, z typem, który ją czyta.
struct Cmp<'a> {
    old: &'a Env<'a>,
    new: &'a Env<'a>,
    implies: &'a Implies<'a>,
    // Typy porównywane właśnie teraz: typ może zawierać sam siebie.
    open: RefCell<HashSet<(String, String)>>,
}

// Typy, które mogą stać w tym miejscu, po rozwinięciu unii nazwanych. Wariant zostaje wariantem.
fn terms(env: &Env, t: &TypeExpr) -> Vec<TypeExpr> {
    let whole = base(env, t);
    let t = if whole.1.is_empty() || !matches!(&whole.0, TypeExpr::Name { name, .. } if env.leaves(&crate::env::named(name)).len() > 1) { t } else { &whole.0 };
    fn go(env: &Env, t: &TypeExpr, depth: usize, out: &mut Vec<TypeExpr>) {
        for a in t.alts() {
            let TypeExpr::Name { name, fields, .. } = a else { continue };
            if let Some((_, vs)) = BUILTIN_UNIONS.iter().find(|(u, _)| u == name) {
                out.extend(vs.iter().map(|v| crate::env::named(v)));
                continue;
            }
            match env.types.get(name).map(|(t, _)| &t.body) {
                Some(TypeBody::Rhs(ts)) if fields.is_none() && depth < 20 && !env.is_refine(a) => {
                    for t in ts {
                        // `type NoTask = NoTask`: w definicji to nazwa wariantu, a nie typu.
                        if matches!(t, TypeExpr::Name { name: n, .. } if n == name) { out.push(t.clone()) } else { go(env, t, depth + 1, out) }
                    }
                }
                _ => out.push(a.clone()),
            }
        }
    }
    let mut out = vec![];
    go(env, t, 0, &mut out);
    out
}

// Typ bazowy z parametrami, np. List<Line>, warunki ze wszystkich poziomów i miejsce ostatniej definicji.
fn base(env: &Env, t: &TypeExpr) -> (TypeExpr, Vec<Expr>, Option<String>) {
    let (mut t, mut conds, mut at) = (t.clone(), vec![], None);
    for _ in 0..20 {
        let TypeExpr::Name { name, cond, .. } = &mut t else { break };
        conds.extend(cond.take().map(|c| *c));
        let Some((TypeDecl { body: TypeBody::Rhs(ts), line, .. }, f)) = env.types.get(name) else { break };
        if ts.len() != 1 || !env.is_refine(&ts[0]) {
            break;
        }
        at.get_or_insert(format!("{}:{}", f.path, line));
        t = ts[0].clone();
    }
    (t, conds, at)
}

fn show(t: &TypeExpr, conds: &[Expr]) -> String {
    if conds.is_empty() { t.to_string() } else { format!("{}({})", t, all(conds)) }
}

fn all(conds: &[Expr]) -> String {
    conds.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(" && ")
}

// Pola rekordu albo wariantu i plik, w którym stoją.
fn fields<'a>(env: &'a Env, t: &TypeExpr) -> Option<(&'a [Field], &'a str)> {
    let TypeExpr::Name { name, .. } = t else { return None };
    if let Some((TypeDecl { body: TypeBody::Record(fs), .. }, f)) = env.types.get(name) {
        return Some((fs, &f.path));
    }
    let v = env.variants.get(name)?;
    Some((v.fields?, &v.file))
}

fn variant(env: &Env, t: &TypeExpr) -> bool {
    matches!(t, TypeExpr::Name { name, .. } if !matches!(env.types.get(name), Some((TypeDecl { body: TypeBody::Record(_), .. }, _))) && (env.variants.contains_key(name) || crate::env::BUILTIN_VARIANTS.contains(&name.as_str()) || BUILTIN_UNIONS.iter().any(|(_, vs)| vs.contains(&name.as_str()))))
}

fn is(t: &TypeExpr, n: &str) -> bool {
    matches!(t, TypeExpr::Name { name, .. } if name == n)
}

fn own(t: &TypeExpr) -> &str {
    if let TypeExpr::Name { name, .. } = t { own_name(name) } else { "" }
}

impl<'a> Cmp<'a> {
    fn new(old: &'a Env<'a>, new: &'a Env<'a>, implies: &'a Implies<'a>) -> Cmp<'a> {
        Cmp { old, new, implies, open: RefCell::default() }
    }

    // Czego brakuje wartościom typu `o`, żeby przeczytał je typ `n`. `path` to droga do pola, np. `buyer.phone`.
    fn gaps(&self, o: &TypeExpr, n: &TypeExpr, path: &str, at: &str) -> Vec<Gap> {
        let key = (o.to_string(), n.to_string());
        if !self.open.borrow_mut().insert(key.clone()) {
            return vec![];
        }
        let (ot, nt) = (terms(self.old, o), terms(self.new, n));
        let mut out = vec![];
        // Warunek na całej unii, np. `InvoiceStatus(value != Draft)`.
        let (ob, nb) = (base(self.old, o), base(self.new, n));
        if nt.len() > 1 && !nb.1.is_empty() {
            out.extend(self.conds((&ob.0, &ob.1), (&nb.0, &nb.1), path, nb.2.as_deref().unwrap_or(at)));
        }
        for a in &ot {
            if is(a, "NoField") {
                if !self.may_miss(&nt) {
                    out.push(Gap { kind: Kind::Some, text: t!("field {} can no longer be missing", "pola {} nie może już brakować", path), at: at.into() });
                }
                continue;
            }
            let (_, gs) = self.read(a, &nt, path, at);
            let one = ot.len() == 1;
            match gs {
                Some(gs) => out.extend(gs.into_iter().map(|g| Gap { kind: if one { g.kind } else { g.kind.max(Kind::Some) }, ..g })),
                None => {
                    let text = match (path, one && nt.len() == 1) {
                        ("", true) => format!("{} → {}", o, n),
                        (_, true) => t!("field {}: {} → {}", "pole {}: {} → {}", path, o, n),
                        ("", false) => t!("{} is no longer allowed", "{} nie jest już dozwolone", own(a)),
                        _ => t!("field {} no longer allows {}", "pole {} nie dopuszcza już {}", path, own(a)),
                    };
                    out.push(Gap { kind: if one { Kind::All } else { Kind::Some }, text, at: at.into() });
                }
            }
        }
        self.open.borrow_mut().remove(&key);
        out
    }

    // Którym typem z `nt` przeczyta się wartość typu `a` i czego jej brakuje. Jak w runtime wygrywa pierwszy,
    // który pasuje. Gdy nie pasuje żaden, to ten o tej samej nazwie, bo o nim człowiek myśli.
    fn read(&self, a: &TypeExpr, nt: &[TypeExpr], path: &str, at: &str) -> (Option<usize>, Option<Vec<Gap>>) {
        let tried: Vec<(usize, Vec<Gap>)> = nt.iter().enumerate().filter_map(|(i, b)| Some((i, self.term(a, b, path, at)?))).collect();
        let fits = tried.iter().find(|(_, g)| !blocking(g));
        let same = || tried.iter().find(|(i, _)| own(&nt[*i]) == own(a));
        match fits.or_else(same).or(tried.first()) {
            Some((i, g)) => (Some(*i), Some(g.clone())),
            None => (None, None),
        }
    }

    // None: to zupełnie inny rodzaj danych, np. tekst zamiast rekordu.
    fn term(&self, a: &TypeExpr, b: &TypeExpr, path: &str, at: &str) -> Option<Vec<Gap>> {
        let (ab, ac, _) = base(self.old, a);
        let (bb, bc, def) = base(self.new, b);
        let (af, bf) = (fields(self.old, &ab), fields(self.new, &bb));
        let (av, bv) = (variant(self.old, &ab), variant(self.new, &bb));
        let at = def.as_deref().unwrap_or(at);
        let mut out = vec![];
        if av || bv {
            // Wariant bez pól to w bazie tekst, a z polami obiekt z nazwą. Rekord nazwy nie sprawdza.
            if bv && (!av || own(&ab) != own(&bb)) {
                return None;
            }
            if af.is_some() != bf.is_some() {
                let text = |now| if now { t!("{} now has fields", "{} ma teraz pola", own(&bb)) } else { t!("{} has no fields now", "{} nie ma już pól", own(&bb)) };
                return bv.then(|| vec![Gap { kind: Kind::All, text: text(bf.is_some()), at: at.into() }]);
            }
            if !bv && af.is_none() {
                return None;
            }
        }
        let (TypeExpr::Name { name: an, args: aa, .. }, TypeExpr::Name { name: bn, args: ba, .. }) = (&ab, &bb) else { return None };
        match (af, bf) {
            (Some((af, _)), Some((bf, file))) => {
                let line = self.new.types.get(bn).map_or(0, |(t, _)| t.line);
                self.fields(af, bf, file, line, path, &mut out);
            }
            (None, None) if an == bn && aa.len() == ba.len() => {
                // Lista i słownik mogą być puste, więc niepasujący element nie przekreśla wszystkich wartości.
                for (x, y) in aa.iter().zip(ba) {
                    let gs = self.gaps(x, y, path, at);
                    out.extend(gs.into_iter().map(|g| Gap { kind: g.kind.max(Kind::Some), ..g }));
                }
            }
            (None, None) => match (an.as_str(), bn.as_str()) {
                // Te wartości mają w JSON-ie tę samą postać.
                ("Int", "Float" | "Money") | ("Money", "Float") | ("Date" | "DateTime", "String") => {}
                // A te tylko czasem: tekst bywa datą, a liczba z kropką nie jest Int.
                ("String", "Date" | "DateTime" | "Money") | ("Money" | "Float", "Int") | ("Float", "Money") => {
                    return Some(vec![cond(path, at, &show(&ab, &ac), &show(&bb, &bc), None)]);
                }
                _ => return None,
            },
            _ => return None,
        }
        out.extend(self.conds((&ab, &ac), (&bb, &bc), path, at));
        Some(out)
    }

    // Czy stare wartości spełniają nowe warunki.
    fn conds(&self, (ab, ac): (&TypeExpr, &[Expr]), (bb, bc): (&TypeExpr, &[Expr]), path: &str, at: &str) -> Option<Gap> {
        let TypeExpr::Name { name, .. } = ab else { return None };
        if bc.iter().all(|c| ac.iter().any(|x| x.to_string() == c.to_string())) {
            return None;
        }
        let why = match (self.implies)(name, ac, bc) {
            Verdict::Implied => return None,
            Verdict::Counter(s) => Some(s),
            Verdict::Unknown => None,
        };
        let same = ab.to_string() == bb.to_string() && !ac.is_empty();
        let (was, now) = if same { (all(ac), all(bc)) } else { (show(ab, ac), show(bb, bc)) };
        Some(cond(path, at, &was, &now, why))
    }

    fn fields(&self, af: &[Field], bf: &[Field], file: &str, line: usize, path: &str, out: &mut Vec<Gap>) {
        let full = |f: &Field| if path.is_empty() { f.name.clone() } else { format!("{}.{}", path, f.name) };
        for f in bf {
            let at = format!("{}:{}", file, f.line);
            match af.iter().find(|x| x.name == f.name) {
                Some(x) => out.extend(self.gaps(&x.ty, &f.ty, &full(f), &at)),
                None if self.may_miss(&terms(self.new, &f.ty)) => {}
                None => out.push(Gap { kind: Kind::All, text: t!("new field {}", "nowe pole {}", full(f)), at }),
            }
        }
        for f in af.iter().filter(|x| !bf.iter().any(|f| f.name == x.name)) {
            let at = format!("{}:{}", file, line.max(1));
            out.push(Gap { kind: Kind::Lost, text: full(f), at });
        }
    }

    // Czy pola tego typu może w bazie brakować: jak no_field w runtime.rs.
    fn may_miss(&self, nt: &[TypeExpr]) -> bool {
        if nt.iter().any(|t| is(t, "NoField") || is(t, "NoValue")) {
            return true;
        }
        let [t] = nt else { return false };
        let (b, conds, _) = base(self.new, t);
        let empty = || crate::parser::parse_expr_src(&format!("len({}) == 0", VALUE), "", 0).ok();
        is(&b, "List") && (conds.is_empty() || empty().is_some_and(|e| (self.implies)("List", &[e], &conds) == Verdict::Implied))
    }
}

fn cond(path: &str, at: &str, was: &str, now: &str, why: Option<String>) -> Gap {
    let field = if path.is_empty() { String::new() } else { t!("field {}: ", "pole {}: ", path) };
    let why = why.map_or(String::new(), |w| t!(", e.g. {} does not fit", ", nie pasuje np. {}", w));
    Gap { kind: Kind::Some, text: format!("{}{} → {}{}", field, was, now, why), at: at.into() }
}

// Funkcje, do których sięga `from`, razem z nią.
fn closure<'a>(from: &'a str, g: &'a Graph) -> HashSet<&'a str> {
    let (mut seen, mut next) = (HashSet::from([from]), vec![from]);
    while let Some(n) = next.pop() {
        for u in g.get(n).iter().flat_map(|n| &n.uses) {
            if seen.insert(u) {
                next.push(u);
            }
        }
    }
    seen
}

fn once(xs: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen = HashSet::new();
    xs.into_iter().filter(|x| seen.insert(x.clone())).collect()
}

// Kolekcje, na które człowiek musi spojrzeć.
pub fn rows(oenv: &Env, nenv: &Env, implies: &Implies) -> Vec<Row> {
    let old = colls(oenv);
    if old.is_empty() {
        return vec![];
    }
    let (new, ng) = (colls(nenv), &graph::nodes(nenv));
    let (before, across, after) = (Cmp::new(oenv, oenv, implies), Cmp::new(oenv, nenv, implies), Cmp::new(nenv, nenv, implies));
    let live = nenv.fns.contains_key("main").then(|| closure("main", ng));
    // Funkcja z bazą, która nie ma jeszcze kodu, może używać każdej kolekcji.
    let ready = nenv.fns.values().all(|i| i.is_test() || i.imp.is_some() || uses::databases(i.decl(), &mut []).is_empty());
    let mut out = vec![];
    for (coll, o) in &old {
        let Some(n) = new.get(coll) else {
            // Nazwy liczonej w kodzie raport nie zna, więc kolekcja mogła tylko zmienić zapis.
            if ready && o.literal && new.values().all(|c| c.literal) {
                let fits = |c: &Coll| o.reads.iter().any(|a| c.reads.iter().any(|b| !blocking(&across.gaps(&a.ty, &b.ty, "", ""))));
                let moved: Vec<&str> = new.iter().filter(|(k, c)| !old.contains_key(*k) && fits(c)).map(|(k, _)| k.as_str()).collect();
                let note = (!moved.is_empty()).then(|| t!("new collection with such values: {}", "nowa kolekcja z takimi wartościami: {}", moved.join(", ")));
                let text = tr("the program no longer uses this collection, its data stays in the database", "program nie używa już tej kolekcji, jej dane zostają w bazie");
                out.push(Row { coll: coll.clone(), at: o.at(), text: text.into(), note, open: false });
            }
            continue;
        };
        if let Some(r) = changed(coll, o, n, [&before, &across, &after], live.as_ref(), ng) {
            out.push(r);
        }
    }
    out
}

fn changed(coll: &str, o: &Coll, n: &Coll, [before, across, after]: [&Cmp; 3], live: Option<&HashSet<&str>>, ng: &Graph) -> Option<Row> {
    if n.reads.is_empty() {
        return None;
    }
    // Typy, które mogły leżeć w kolekcji. `mixed`: typ stoi w unii, np. Invoice | InvoiceBefore.
    let mut kinds: Vec<(TypeExpr, bool)> = vec![];
    for s in &o.reads {
        let ts = terms(before.old, &s.ty);
        let mixed = ts.len() > 1;
        for t in ts {
            match kinds.iter_mut().find(|(k, _)| k.to_string() == t.to_string()) {
                Some(k) => k.1 |= mixed,
                None => kinds.push((t, mixed)),
            }
        }
    }
    let reads = |cmp: &Cmp, t: &TypeExpr, s: &Site| cmp.gaps(t, &s.ty, "", &s.at);
    // Pełne wartości czyta każde miejsce. Inny typ to skrót do części pól albo stara postać, którą wersja bazowa
    // sama zamieniała.
    let clean = |t: &TypeExpr| o.reads.iter().all(|s| !blocking(&reads(before, t, s)));
    let any_clean = kinds.iter().any(|(t, _)| clean(t));
    // Skrót przeczyta prawie wszystko, więc nie świadczy o tym, że program zna jeszcze starą postać.
    let short = |s: &Site| kinds.iter().any(|(t, mixed)| !mixed && t.to_string() == s.ty.to_string() && !clean(t));
    let (mut gaps, mut bad, mut left) = (vec![], vec![], vec![]);
    let mut lost: Vec<Gap> = vec![];
    let mut full = 0;
    for (t, mixed) in &kinds {
        let per: Vec<Vec<Gap>> = n.reads.iter().map(|s| reads(across, t, s)).collect();
        let unread = per.iter().all(|g| blocking(g));
        if any_clean && !clean(t) {
            if *mixed && per.iter().zip(&n.reads).all(|(g, s)| blocking(g) || short(s)) {
                left.push(own(t).to_string());
            }
            continue;
        }
        full += 1;
        let wrong = per.iter().filter(|g| blocking(g)).min_by_key(|g| g.len());
        if let Some(g) = wrong.filter(|_| any_clean || unread) {
            gaps.extend(g.iter().cloned());
            bad.push(t);
        } else {
            // Pole ginie, gdy nie zna go żaden typ, którym nowa wersja czyta kolekcję. Razem z `buyer` ginie `buyer.phone`.
            let covers = |x: &Gap, g: &Gap| x.kind == Kind::Lost && g.text.strip_prefix(&x.text).is_some_and(|r| r.is_empty() || r.starts_with('.'));
            let gone = |g: &&Gap| g.kind == Kind::Lost && per.iter().all(|p| p.iter().any(|x| covers(x, g)));
            lost.extend(per.iter().flatten().filter(gone).cloned());
        }
    }
    if !left.is_empty() && bad.is_empty() {
        let text = t!("nothing reads old values of type {} any more", "starych wartości typu {} nic już nie czyta", left.join(", "));
        return Some(Row { coll: coll.into(), at: n.at(), text, note: None, open: true });
    }
    if bad.is_empty() {
        let g = lost.first()?.at.clone();
        if n.writers.is_empty() {
            return None;
        }
        let names = once(lost.into_iter().map(|g| g.text)).join(", ");
        return Some(Row {
            coll: coll.into(),
            at: g,
            text: t!("saving an old value deletes its field {}", "zapis starej wartości skasuje jej pole {}", names),
            note: None,
            open: false,
        });
    }

    let every = bad.len() == full && gaps.iter().any(|g| g.kind == Kind::All);
    let at = gaps.iter().find(|g| g.kind != Kind::Lost).map_or_else(|| n.at(), |g| g.at.clone());
    gaps.sort_by_key(|g| g.kind == Kind::Lost);
    let list = once(gaps.iter().map(|g| if g.kind == Kind::Lost { t!("deleted field {}", "usunięte pole {}", g.text) } else { g.text.clone() }));
    let more = if list.len() > 3 { t!(" and {} more", " i {} innych", list.len() - 3) } else { String::new() };
    let list = format!("{}{}", list.iter().take(3).cloned().collect::<Vec<_>>().join("; "), more);
    let text = if every { t!("old values do not fit: {}", "stare wartości nie pasują: {}", list) } else { t!("some old values may not fit: {}", "część starych wartości może nie pasować: {}", list) };

    // Funkcja, która zamienia stare wartości: czyta je razem z nowymi albo typem, którego wcześniej nie było,
    // i sama albo przez inną funkcję zapisuje do tej samej kolekcji.
    let known = |s: &Site| terms(after.old, &s.ty).len() == 1 && o.reads.iter().any(|x| x.ty.to_string() == s.ty.to_string());
    let reading: Vec<&Site> = n.reads.iter().filter(|s| !known(s) && bad.iter().all(|t| !blocking(&reads(across, t, s)))).collect();
    let (convert, only): (Vec<&Site>, Vec<&Site>) = reading.into_iter().partition(|s| closure(&s.func, ng).iter().any(|f| n.writers.contains(*f)));
    let names = |ss: &[&Site]| once(ss.iter().map(|s| s.func.clone())).join(", ");
    let used = |s: &&&Site| live.is_none_or(|l| l.contains(s.func.as_str()));
    let run: Vec<&Site> = convert.iter().filter(used).copied().collect();
    let note = if let Some(s) = run.first() {
        let mut note = t!("converted by {}", "zamienia je {}", names(&run));
        let dropped: Vec<&str> = gaps.iter().filter(|g| g.kind == Kind::Lost).map(|g| g.text.as_str()).collect();
        if let Some((ty, fields)) = bad.iter().find_map(|t| read_as(t, s, across, &dropped)) {
            note.push_str(&t!("\nbut it reads them as {}, without field {}", "\nale czyta je jako {}, bez pola {}", ty, fields));
        }
        // Typy, którymi kolekcję czyta reszta programu.
        let fresh = n.reads.iter().filter(|x| x.ty.to_string() != s.ty.to_string()).flat_map(|x| terms(after.old, &x.ty));
        if let Some((ty, fields)) = fresh.into_iter().find_map(|t| read_as(&t, s, after, &[])) {
            note.push_str(&t!("\nbut it also reads new values as {}, without field {}", "\nale nowe wartości też czyta jako {}, bez pola {}", ty, fields));
        }
        note
    } else if !convert.is_empty() {
        t!("{} converts them, but the program never calls it", "zamienia je {}, ale program nigdzie tego nie wywołuje", names(&convert))
    } else if !only.is_empty() {
        t!("nothing converts them, only {} can read them", "nic ich nie zamienia, a czyta je tylko {}", names(&only))
    } else {
        tr("nothing converts them", "nic ich nie zamienia").into()
    };
    Some(Row { coll: coll.into(), at, text, note: Some(note), open: run.is_empty() })
}

// Typ, którym to miejsce przeczyta wartość typu `t`, i pola, które jej przez to odbierze. Przy `Stary | Nowy` dzieje
// się tak z każdą nową wartością, bo wygrywa pierwszy typ, który pasuje, a pole spoza typu się pomija.
fn read_as(t: &TypeExpr, s: &Site, cmp: &Cmp, dropped: &[&str]) -> Option<(String, String)> {
    let ts = terms(cmp.new, &s.ty);
    let (Some(i), Some(gs)) = cmp.read(t, &ts, "", "") else { return None };
    let lost = once(gs.iter().filter(|g| g.kind == Kind::Lost && !dropped.contains(&g.text.as_str())).map(|g| g.text.clone()));
    (!blocking(&gs) && !lost.is_empty()).then(|| (own(&ts[i]).to_string(), lost.join(", ")))
}
