// Zamiana programu w Sowie na kod pośredni. Zachowanie jest takie samo jak w vm.rs, a wartości są
// zapisane tak, jak lubi procesor:
// - Int, Float i Bool to liczby w rejestrach,
// - String to 16 bajtów w ramce, a wartość, której typu nie znamy przed uruchomieniem (Dyn), to 32 bajty,
// - lista, Bytes, rekord i wariant to wskaźniki do bloków z licznikiem referencji. Za licznikiem rekordu
//   i wariantu leży numer jego opisu, więc wartość unii (Expr = Num | Add) to też tylko wskaźnik.
//
// Pamięć: każda wartość ma jednego właściciela. Ostatni odczyt zmiennej (moves.rs) zabiera wartość,
// a wcześniejsze tylko ją czytają albo zwiększają licznik. Zmienna, z której zabrano wartość, dostaje
// zera, więc jej zwolnienie nic nie robi. Dzięki temu nie da się zwolnić czegoś dwa razy ani czytać
// zwolnionej pamięci.

use super::data::{Data, Desc};
use super::func::Gen;
use super::ir::*;
use crate::ast::*;
use crate::env::{Env, BUILTIN_UNIONS};
use crate::moves::*;
use crate::runtime::help;
use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

pub const MAX: i64 = 9_007_199_254_740_991;

// Rodzaj wartości znany przed uruchomieniem. Never to element pustej listy.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Kt {
    Never,
    Dyn,
    Int,
    Float,
    Bool,
    Str,
    Bytes,
    Lines,
    List(Rc<Kt>),
    // Rekord albo wariant z polami.
    Rec(&'static str),
    // Wariant bez pól: adres jednego bloku, wspólnego dla całego programu i nigdy niezwalnianego.
    One(&'static str),
    Uni(Uni),
}

// Unia: wskaźnik do bloku jednego z członów. Rekord i wariant są w niej takie same jak poza nią, a inne
// wartości (Int, String, lista) leżą w pudełku: bloku z numerem opisu i jedną wartością.
#[derive(Clone, Copy)]
pub struct Uni(&'static UniArms);
pub struct UniArms {
    id: usize,
    name: Option<String>,
    // Człony nazwanej unii poznajemy później niż ją samą: Json = String | List<Json>.
    arms: OnceCell<Vec<Kt>>,
}
impl Uni {
    fn new(name: Option<String>) -> Uni {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        Uni(Box::leak(Box::new(UniArms { id: NEXT.fetch_add(1, Ordering::Relaxed), name, arms: OnceCell::new() })))
    }
    pub fn arms(&self) -> &'static [Kt] {
        self.0.arms.get().map_or(&[], |v| v)
    }
    pub fn has(&self, t: &Kt) -> bool {
        self.arms().contains(t)
    }
}
impl PartialEq for Uni {
    fn eq(&self, o: &Uni) -> bool {
        self.0.id == o.0.id
    }
}
impl Eq for Uni {}
impl PartialOrd for Uni {
    fn partial_cmp(&self, o: &Uni) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Uni {
    fn cmp(&self, o: &Uni) -> std::cmp::Ordering {
        self.0.id.cmp(&o.0.id)
    }
}
impl std::hash::Hash for Uni {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.0.id.hash(h)
    }
}
impl std::fmt::Debug for Uni {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match &self.0.name {
            Some(n) => write!(f, "{n}"),
            None => write!(f, "{:?}", self.arms()),
        }
    }
}

impl Kt {
    // Wartość bez licznika referencji: można ją przepisać bez pytania o właściciela.
    pub fn scalar(&self) -> bool {
        matches!(self, Kt::Int | Kt::Float | Kt::Bool | Kt::Never | Kt::One(_))
    }
    pub fn wide(&self) -> bool {
        matches!(self, Kt::Dyn | Kt::Str)
    }
    pub fn size(&self) -> u32 {
        match self {
            Kt::Dyn => 32,
            Kt::Str => 16,
            _ => 8,
        }
    }
    // Rozmiar elementu listy.
    pub fn step(&self) -> u32 {
        if *self == Kt::Bool { 1 } else { self.size() }
    }
    pub fn cell(&self) -> Size {
        match self {
            Kt::Bool => Size::B,
            Kt::Float => Size::D,
            _ => Size::X,
        }
    }
    fn depth(&self) -> usize {
        match self {
            Kt::List(e) => 1 + e.depth(),
            Kt::Uni(u) if u.0.name.is_none() => u.arms().iter().map(Kt::depth).max().unwrap_or(0),
            _ => 0,
        }
    }
    pub fn list(e: Kt) -> Kt {
        // Granica, żeby `x = [x]` w pętli nie budowało coraz głębszego typu.
        if e.depth() >= 4 { Kt::Dyn } else { Kt::List(Rc::new(e)) }
    }
    // Czy to rodzaj `t` albo ma go w środku.
    pub fn any(&self, t: &Kt) -> bool {
        self == t || match self {
            Kt::List(e) => e.any(t),
            // Unia może mieć w środku samą siebie, więc bez wchodzenia głębiej.
            Kt::Uni(u) => u.arms().contains(t),
            _ => false,
        }
    }
    pub fn elem(&self) -> Kt {
        match self {
            Kt::List(e) => (**e).clone(),
            _ => Kt::Dyn,
        }
    }
    // Unia tych członów albo prostszy rodzaj, gdy unia nic nie daje. Int | NotANumber zostaje Dyn, bo
    // zamiana na Dyn nic nie kosztuje. Rekord i lista zmieniałyby się przy niej w całości, pole po polu.
    pub fn union(arms: impl IntoIterator<Item = Kt>) -> Kt {
        thread_local! {
            static KNOWN: RefCell<HashMap<Vec<Kt>, Uni>> = RefCell::default();
        }
        let v = Kt::flat(arms);
        if v.len() == 1 {
            return v[0].clone();
        }
        if !Kt::boxed(&v) || v.iter().any(|t| t.depth() > 4) {
            return Kt::Dyn;
        }
        Kt::Uni(KNOWN.with_borrow_mut(|k| {
            *k.entry(v).or_insert_with_key(|v| {
                let u = Uni::new(None);
                _ = u.0.arms.set(v.clone());
                u
            })
        }))
    }
    // Czy unia tych członów ma być wskaźnikiem.
    fn boxed(v: &[Kt]) -> bool {
        v.iter().any(|t| matches!(t, Kt::Rec(_)) || matches!(t, Kt::List(e) if !matches!(**e, Kt::Dyn | Kt::Never)))
            || v.len() > 1 && v.iter().all(|t| matches!(t, Kt::One(_)))
    }
    // Człony bez powtórzeń i bez unii w środku. Lista jest najwyżej jedna.
    fn flat(arms: impl IntoIterator<Item = Kt>) -> Vec<Kt> {
        let mut out: Vec<Kt> = vec![];
        let mut list: Option<Kt> = None;
        for t in arms {
            let parts = match t {
                Kt::Never => continue,
                Kt::Uni(u) if u.arms().is_empty() => vec![Kt::Dyn],
                Kt::Uni(u) => u.arms().to_vec(),
                t => vec![t],
            };
            for t in parts {
                match &t {
                    Kt::List(_) => {
                        let l = list.take().map_or(t.clone(), |l| join(&l, &t));
                        if l == Kt::Dyn { out.push(l) } else { list = Some(l) }
                    }
                    _ => out.push(t),
                }
            }
        }
        out.extend(list);
        out.sort();
        out.dedup();
        out
    }
    // Ta sama zawartość pamięci: pusta lista pasuje do każdej, a rekord do unii, która go obejmuje.
    pub fn fits(&self, to: &Kt) -> bool {
        match (self, to) {
            (Kt::List(a), Kt::List(b)) => **a == Kt::Never || a.fits(b),
            (Kt::Rec(_) | Kt::One(_), Kt::Uni(u)) => u.has(self),
            (Kt::Uni(a), Kt::Uni(b)) => a == b || !a.arms().is_empty() && a.arms().iter().all(|t| b.has(t)),
            (a, b) => a == b,
        }
    }
}
// Wspólny rodzaj dwóch wartości. Gdy jeden już obejmuje drugi, zostaje: kolejne złączenia w `note` nie mogą
// krążyć między równoważnymi uniami.
pub fn join(a: &Kt, b: &Kt) -> Kt {
    match (a, b) {
        (Kt::Never, x) | (x, Kt::Never) => x.clone(),
        (Kt::Dyn, _) | (_, Kt::Dyn) => Kt::Dyn,
        (a, b) if b.fits(a) => a.clone(),
        (a, b) if a.fits(b) => b.clone(),
        (Kt::List(x), Kt::List(y)) => Kt::list(join(x, y)),
        (a, b) => Kt::union([a.clone(), b.clone()]),
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum At {
    // Brak wartości (Unit).
    U,
    I(Opnd),
    F(Reg),
    M(Mem),
}
#[derive(Clone, Debug)]
pub struct Val {
    pub t: Kt,
    pub at: At,
    // Wartość tymczasowa, którą trzeba zwolnić albo oddać. None: ktoś inny jest właścicielem.
    pub tok: Option<u32>,
    // Tekst w danych programu: kopia nie zmienia licznika.
    pub konst: bool,
    // Zakres liczby: pozwala pominąć sprawdzanie wyniku.
    pub lo: i64,
    pub hi: i64,
    // Float, którego jeszcze nie sprawdzono (nieskończoność), i taki, który może być −0.
    pub raw: bool,
    pub neg0: bool,
}
impl Val {
    pub fn new(t: Kt, at: At) -> Val {
        Val { t, at, tok: None, konst: false, lo: -MAX, hi: MAX, raw: false, neg0: false }
    }
    pub fn unit() -> Val {
        Val::new(Kt::Dyn, At::U)
    }
    pub fn int(r: Reg) -> Val {
        Val::new(Kt::Int, At::I(Opnd::R(r)))
    }
    pub fn num(n: i64) -> Val {
        Val::new(Kt::Int, At::I(Opnd::I(n))).within(n, n)
    }
    pub fn within(self, lo: i64, hi: i64) -> Val {
        Val { lo, hi, ..self }
    }
    pub fn bool(r: Reg) -> Val {
        Val::new(Kt::Bool, At::I(Opnd::R(r)))
    }
}

#[derive(Clone, Debug)]
pub struct Var {
    pub name: String,
    pub key: usize,
    pub t: Kt,
    pub at: At,
    // None: zmienna tylko czyta wartość, którą trzyma ktoś inny.
    pub tok: Option<u32>,
    pub empty: bool,
    // Liczba, która się nie zmienia, i jej zakres.
    pub range: Option<(i64, i64)>,
}

// Dokąd wraca `return`: z funkcji albo z lambdy wklejonej w kod.
pub struct RetTo<'a> {
    pub t: Kt,
    pub at: At,
    pub exit: Label,
    // Wartości, które żyją dalej po wyjściu.
    pub keep: usize,
    // Typ do sprawdzenia, gdy rodzaj wyniku się nie zgadza.
    pub ty: Option<(&'a TypeExpr, u32)>,
    pub seen: Vec<Var>,
    // Rodzaj wyniku, jaki się okazał (dla lambd).
    pub got: Kt,
    // Poziom zmiennych widocznych wewnątrz.
    pub key: usize,
    // Lambda jako wartość: `try` oddaje z niej błąd osobno (`leave`).
    pub lam: bool,
}

pub struct Sig<'a> {
    pub id: u32,
    pub name: &'a str,
    pub decl: &'a FnDecl,
    pub body: &'a [Stmt],
    pub file: &'a str,
    pub params: Vec<Kt>,
    pub lent: Vec<bool>,
    pub ret: Kt,
}

pub enum Job<'a> {
    Fun(&'a str),
    // Wersja o tym numerze, która wskazane argumenty dostaje jako Dyn i sama sprawdza ich typy.
    Any(&'a str, Vec<bool>, u32),
}

pub struct Low<'a> {
    pub env: &'a Env<'a>,
    pub moves: Moves,
    pub names: HashMap<String, &'static str>,
    pub tys: HashMap<usize, Kt>,
    pub again: bool,
    // Czy jakaś zmienna miała już rodzaj, zanim był znany rodzaj elementów jej listy.
    guessed: bool,
    pub fns: HashMap<&'a str, Sig<'a>>,
    pub funcs: Vec<Option<Func>>,
    pub jobs: Vec<Job<'a>>,
    pub data: Data,
    // Opisy typów, ich numery według miejsca w kodzie.
    pub types: Vec<Desc>,
    pub ty_ids: HashMap<usize, u32>,
    pub reps: HashMap<Kt, u32>,
    // Pudełka na wartości w uniach.
    pub boxes: HashMap<Kt, u32>,
    // Numery wspólnych bloków wariantów bez pól.
    pub ones: HashMap<&'static str, u32>,
    // Nazwane unie.
    pub unis: HashMap<&'static str, Kt>,
    trusting: Vec<(usize, Uni)>,
    pub rep_descs: Vec<Desc>,
    pub recs: HashMap<u32, Layout>,
    pub helps: HashMap<&'static str, u32>,
    pub b: Gen,
    pub scopes: Vec<Vec<Var>>,
    pub rets: Vec<RetTo<'a>>,
    pub file: &'a str,
    // Zestawy zmiennych złapanych przez funkcje i ich układ.
    pub envs: HashMap<Vec<(String, Kt)>, u32>,
    // Przypisania, które mogą tylko pokazywać na element listy.
    pub views: HashSet<usize>,
    // `x = x + …`: odczyt x, który zostawia tekst w zmiennej, żeby dopisać do niego na miejscu.
    pub stay: Option<(usize, (usize, usize))>,
    // Czego ten kompilator jeszcze nie umie.
    pub odd: Option<String>,
    pub flat: HashMap<usize, Rc<(String, Vec<Expr>)>>,
    // Funkcje, które już są na liście do skompilowania.
    pub asked: HashSet<u32>,
    // Numery wersji z Job::Any według numeru funkcji i argumentów Dyn.
    pub anys: HashMap<(u32, Vec<bool>), u32>,
    pub named: HashMap<String, &'static TypeExpr>,
    pub unions: HashMap<usize, &'static TypeExpr>,
}
#[derive(Clone)]
pub struct Layout {
    // Pole, jego rodzaj i położenie.
    pub fields: Rc<Vec<(&'static str, Kt, u32)>>,
    pub size: u32,
}

pub fn always_returns(ss: &[Stmt]) -> bool {
    crate::vm::always_returns(ss)
}

impl<'a> Low<'a> {
    pub fn new(env: &'a Env<'a>) -> Low<'a> {
        let mut l = Low {
            env,
            moves: Moves::new(),
            names: HashMap::new(),
            tys: HashMap::new(),
            again: false,
            guessed: false,
            fns: HashMap::new(),
            funcs: vec![],
            jobs: vec![],
            data: Data::default(),
            types: vec![],
            ty_ids: HashMap::new(),
            reps: HashMap::new(),
            boxes: HashMap::new(),
            ones: HashMap::new(),
            unis: HashMap::new(),
            trusting: vec![],
            rep_descs: vec![],
            recs: HashMap::new(),
            helps: help::TABLE.iter().enumerate().map(|(i, (n, _))| (*n, i as u32)).collect(),
            b: Gen::new(""),
            scopes: vec![],
            rets: vec![],
            file: "",
            envs: HashMap::new(),
            views: HashSet::new(),
            stay: None,
            odd: None,
            flat: HashMap::new(),
            asked: HashSet::new(),
            anys: HashMap::new(),
            named: HashMap::new(),
            unions: HashMap::new(),
        };
        // Numery stałe w help.rs i arm.rs.
        for (i, t) in [Kt::Dyn, Kt::Str, Kt::Bytes, Kt::Lines].into_iter().enumerate() {
            let mut d = Desc::default();
            d.n(i as u32);
            l.rep_descs.push(d);
            l.reps.insert(t, i as u32);
        }
        l
    }

    pub fn intern(&mut self, s: &str) -> &'static str {
        if let Some(x) = self.names.get(s) {
            return x;
        }
        let x: &'static str = Box::leak(s.to_string().into_boxed_str());
        self.names.insert(s.to_string(), x);
        x
    }
    pub fn txt(&mut self, t: &str) -> u32 {
        let mut d = Desc::default();
        d.s(&mut self.data, t);
        self.data.put(&d)
    }

    // ---------- rodzaje wartości ----------

    pub fn rep(&mut self, t: &Kt) -> u32 {
        if let Some(r) = self.reps.get(t) {
            return *r;
        }
        let id = self.rep_descs.len() as u32;
        self.reps.insert(t.clone(), id);
        self.rep_descs.push(Desc::default());
        let mut d = Desc::default();
        match t {
            Kt::List(e) => {
                let e = self.el(e);
                d.n(4).n(e);
            }
            Kt::Rec(n) => {
                let fs = self.fields(n).unwrap();
                let fs: Vec<(&'static str, Kt)> = fs.iter().map(|f| (self.intern(&f.name), self.kt_of(&f.ty))).collect();
                let kind = if self.env.types.contains_key(*n) { 5 } else { 6 };
                d = self.layout(id, kind, n, fs);
            }
            Kt::One(n) => {
                let i = self.one(n);
                d.n(7).s(&mut self.data, n).n(i);
            }
            Kt::Uni(u) => {
                d.n(9).n(u.arms().len() as u32);
                for t in u.arms() {
                    let r = self.arm_rep(t);
                    d.n(r);
                }
            }
            _ => unreachable!("rodzaj bez opisu: {:?}", t),
        }
        self.rep_descs[id as usize] = d;
        id
    }
    // Pola rekordu albo wariantu, który je ma.
    pub fn fields(&self, n: &str) -> Option<&'a Vec<Field>> {
        match self.env.types.get(n) {
            Some((TypeDecl { body: TypeBody::Record(fs), .. }, _)) => Some(fs),
            Some(_) => None,
            None => self.env.variants.get(n).and_then(|v| v.fields),
        }
    }
    // Numer wspólnego bloku wariantu bez pól.
    pub fn one(&mut self, n: &'static str) -> u32 {
        let next = self.ones.len() as u32;
        *self.ones.entry(n).or_insert(next)
    }
    // Numer opisu, który leży w bloku tego członu unii.
    pub fn arm_rep(&mut self, t: &Kt) -> u32 {
        if matches!(t, Kt::Rec(_) | Kt::One(_)) {
            return self.rep(t);
        }
        if let Some(r) = self.boxes.get(t) {
            return *r;
        }
        let id = self.rep_descs.len() as u32;
        self.boxes.insert(t.clone(), id);
        self.rep_descs.push(Desc::default());
        let mut d = Desc::default();
        let e = self.el(t);
        d.n(8).n(e);
        self.rep_descs[id as usize] = d;
        id
    }
    // Układ bloku: licznik, numer opisu, od 16 szerokie wartości, a za nimi liczby i wskaźniki po 8 bajtów.
    fn layout(&mut self, id: u32, kind: u32, name: &str, fs: Vec<(&'static str, Kt)>) -> Desc {
        let mut at = vec![0; fs.len()];
        let mut next = 16;
        for wide in [true, false] {
            for (i, f) in fs.iter().enumerate().filter(|(_, f)| f.1.wide() == wide) {
                at[i] = next;
                next += f.1.size();
            }
        }
        let size = next.next_multiple_of(16);
        let fields: Vec<_> = fs.into_iter().zip(at).map(|((n, t), a)| (n, t, a)).collect();
        self.recs.insert(id, Layout { fields: Rc::new(fields.clone()), size });
        let mut d = Desc::default();
        d.n(kind).s(&mut self.data, name).n(size).n(fields.len() as u32);
        for (n, t, a) in fields {
            let e = self.el(&t);
            d.s(&mut self.data, n).n(e).n(a);
        }
        d
    }
    pub fn rec_layout(&mut self, t: &Kt) -> Layout {
        let r = self.rep(t);
        self.recs[&r].clone()
    }
    // Rodzaj elementu tak, jak czyta go help::El.
    pub fn el(&mut self, t: &Kt) -> u32 {
        match t {
            Kt::Int | Kt::Never => 0,
            Kt::Float => 1,
            Kt::Bool => 2,
            t => 16 + self.rep(t),
        }
    }

    pub fn kt_of(&mut self, t: &TypeExpr) -> Kt {
        self.kt_d(t, 0)
    }
    fn kt_d(&mut self, t: &TypeExpr, depth: usize) -> Kt {
        if depth > 20 {
            return Kt::Dyn;
        }
        let alts = t.alts();
        if alts.len() != 1 {
            let arms: Vec<Kt> = alts.into_iter().map(|t| self.kt_d(t, depth + 1)).collect();
            return Kt::union(arms);
        }
        let TypeExpr::Name { name, args, .. } = alts[0] else { return Kt::Dyn };
        match name.as_str() {
            "Int" => Kt::Int,
            "Float" => Kt::Float,
            "Bool" => Kt::Bool,
            "String" => Kt::Str,
            "Bytes" => Kt::Bytes,
            "List" => Kt::list(args.first().map_or(Kt::Dyn, |a| self.kt_d(a, depth + 1))),
            n => match self.env.types.get(n) {
                Some((d, _)) => match &d.body {
                    TypeBody::Record(_) => Kt::Rec(self.intern(n)),
                    TypeBody::Rhs(ts) if ts.len() == 1 && self.env.is_refine(&ts[0]) => self.kt_d(&ts[0], depth + 1),
                    TypeBody::Rhs(ts) => self.kt_named(n, ts, depth),
                },
                None => match self.env.variants.get(n) {
                    Some(v) if v.fields.is_some() => Kt::Rec(self.intern(n)),
                    Some(_) => Kt::One(self.intern(n)),
                    None => match BUILTIN_UNIONS.iter().find(|(u, _)| *u == n) {
                        Some((_, vs)) => Kt::union(vs.iter().map(|v| Kt::One(v))),
                        None => Kt::Dyn,
                    },
                },
            },
        }
    }
    fn kt_named(&mut self, n: &str, ts: &[TypeExpr], depth: usize) -> Kt {
        if let Some(t) = self.unis.get(n) {
            return t.clone();
        }
        let n = self.intern(n);
        let u = Uni::new(Some(n.to_string()));
        self.unis.insert(n, Kt::Uni(u));
        let arms: Vec<Kt> = ts.iter().map(|t| self.kt_d(t, depth + 1)).collect();
        let arms = Kt::flat(arms);
        let t = match &arms[..] {
            [t] => t.clone(),
            v if Kt::boxed(v) => Kt::Uni(u),
            _ => Kt::Dyn,
        };
        _ = u.0.arms.set(arms);
        self.unis.insert(n, t.clone());
        t
    }
    // Sprawdzenie wartości rodzaju kt nic by nie zmieniło.
    pub fn trusted(&mut self, t: &TypeExpr, kt: &Kt) -> bool {
        self.trusted_d(t, kt, 0)
    }
    fn trusted_d(&mut self, t: &TypeExpr, kt: &Kt, depth: usize) -> bool {
        if *kt == Kt::Never {
            return true;
        }
        if depth > 20 {
            return false;
        }
        if let Kt::Uni(u) = kt {
            // Typ rekurencyjny: to samo pytanie w środku nie wnosi nic nowego.
            let k = (t as *const TypeExpr as usize, *u);
            if self.trusting.contains(&k) {
                return true;
            }
            self.trusting.push(k);
            let ok = u.arms().iter().all(|a| *a != Kt::Dyn && self.trusted_d(t, a, depth + 1));
            self.trusting.pop();
            return ok && !u.arms().is_empty();
        }
        let alts = t.alts();
        if alts.len() != 1 {
            return self.trusted_any(&alts, kt, depth);
        }
        let TypeExpr::Name { name, args, cond: None, .. } = alts[0] else { return false };
        match (name.as_str(), kt) {
            ("Int", Kt::Int) | ("Float", Kt::Float) | ("Bool", Kt::Bool) | ("String", Kt::Str) | ("Bytes", Kt::Bytes) => true,
            ("List", Kt::List(e)) => args.first().is_none_or(|a| self.trusted_d(a, e, depth + 1)),
            (n, kt) => match self.env.types.get(n) {
                Some((d, _)) => match &d.body {
                    TypeBody::Record(_) => *kt == self.kt_of(t),
                    TypeBody::Rhs(ts) if ts.len() == 1 && self.env.is_refine(&ts[0]) => self.trusted_d(&ts[0], kt, depth + 1),
                    TypeBody::Rhs(ts) => self.trusted_any(&ts.iter().collect::<Vec<_>>(), kt, depth),
                },
                None => match kt {
                    Kt::Rec(m) | Kt::One(m) => *m == n || matches!(self.kt_of(t), Kt::Uni(u) if u.has(kt)),
                    _ => false,
                },
            },
        }
    }
    // Unia: jeden z członów przyjmuje wartość bez zmian, a żaden inny nie mógłby jej przejąć (Money bierze Int).
    fn trusted_any(&mut self, alts: &[&TypeExpr], kt: &Kt, depth: usize) -> bool {
        if matches!(kt, Kt::Rec(_) | Kt::One(_)) {
            return alts.iter().any(|a| self.trusted_d(a, kt, depth + 1));
        }
        fn takes(a: &Kt, kt: &Kt) -> bool {
            match a {
                Kt::Dyn => true,
                Kt::Float => matches!(kt, Kt::Int | Kt::Float),
                Kt::Uni(u) => u.arms().iter().any(|a| takes(a, kt)),
                a => std::mem::discriminant(a) == std::mem::discriminant(kt),
            }
        }
        let mut takers = vec![];
        for a in alts {
            let t = self.kt_of(a);
            if takes(&t, kt) {
                takers.push(*a);
            }
        }
        takers.len() == 1 && self.trusted_d(takers[0], kt, depth + 1)
    }

    // ---------- pomocnicy ----------

    pub fn h(&self, n: &str) -> Target {
        match self.helps.get(n) {
            Some(i) => Target::Help(*i),
            None => panic!("brak pomocnika {n}"),
        }
    }
    // Wywołanie, które nie może się nie udać.
    pub fn call(&mut self, n: &str, args: Vec<Opnd>) {
        let f = self.h(n);
        self.b.ins(Ins::Call { f, args, ret: None, err: None });
    }
    pub fn call_r(&mut self, n: &str, args: Vec<Opnd>) -> Reg {
        let f = self.h(n);
        let r = self.b.int();
        self.b.ins(Ins::Call { f, args, ret: Some(r), err: None });
        r
    }
    // Wywołanie z możliwym błędem.
    pub fn try_(&mut self, n: &str, args: Vec<Opnd>) -> Reg {
        let f = self.h(n);
        let r = self.b.int();
        let c = self.b.clean();
        self.b.ins(Ins::Call { f, args, ret: Some(r), err: Some(c) });
        r
    }
    // Ile bajtów ma wynik Bool z funkcji w Ruście: tylko najniższy.
    pub fn call_b(&mut self, n: &str, args: Vec<Opnd>) -> Reg {
        let r = self.call_r(n, args);
        let d = self.b.int();
        self.b.ins(Ins::Bin(Alu::And, d, r, Opnd::I(1)));
        d
    }
    pub fn addr(&mut self, m: Mem) -> Opnd {
        if let Mem { base: Base::Reg(r), off: 0 } = m {
            return Opnd::R(r);
        }
        let r = self.b.int();
        self.b.ins(Ins::Addr(r, m));
        Opnd::R(r)
    }
    pub fn reg(&mut self, o: Opnd) -> Reg {
        match o {
            Opnd::R(r) => r,
            Opnd::I(n) => {
                let r = self.b.int();
                self.b.ins(Ins::Int(r, n));
                r
            }
        }
    }
    pub fn copy(&mut self, to: Mem, from: Mem, n: u32) {
        if to == from {
            return;
        }
        if (to.off | from.off) % 16 == 0 {
            return self.b.ins(Ins::Copy(to, from, n));
        }
        for i in (0..n as i32).step_by(8) {
            let r = self.b.int();
            self.b.ins(Ins::Load(Size::X, r, from.at(i)));
            self.b.ins(Ins::Store(Size::X, Opnd::R(r), to.at(i)));
        }
    }
    // Pusta wartość: jej zwolnienie nic nie robi.
    pub fn zero(&mut self, at: At, t: &Kt) {
        match at {
            At::M(m) => self.b.ins(Ins::Store(Size::X, Opnd::I(0), if *t == Kt::Str { m.at(8) } else { m })),
            At::I(Opnd::R(r)) => self.b.ins(Ins::Int(r, 0)),
            _ => {}
        }
    }

    // ---------- wartości ----------

    pub fn held(at: At) -> Held {
        match at {
            At::M(m) => Held::M(m),
            At::I(Opnd::R(r)) => Held::R(r),
            _ => unreachable!("wartość bez miejsca"),
        }
    }
    // Wartość, której właścicielem jest teraz to wyrażenie.
    pub fn owned(&mut self, t: Kt, at: At) -> Val {
        let mut v = Val::new(t, at);
        if !v.t.scalar() && at != At::U {
            if let At::I(o @ Opnd::I(_)) = at {
                v.at = At::I(Opnd::R(self.reg(o)));
            }
            let rep = self.rep(&v.t.clone());
            v.tok = Some(self.b.hold(Low::held(v.at), rep));
        }
        v
    }
    pub fn temp(&mut self, t: &Kt) -> Mem {
        self.b.temp(t.size())
    }
    pub fn load(&mut self, m: Mem, t: &Kt) -> Val {
        if t.wide() {
            return Val::new(t.clone(), At::M(m));
        }
        if *t == Kt::Float {
            let r = self.b.float();
            self.b.ins(Ins::Load(Size::D, r, m));
            return Val::new(Kt::Float, At::F(r));
        }
        let r = self.b.int();
        self.b.ins(Ins::Load(t.cell(), r, m));
        Val::new(t.clone(), At::I(Opnd::R(r)))
    }
    // Zapis do pamięci bez zmiany licznika.
    pub fn store(&mut self, at: At, t: &Kt, m: Mem) {
        match at {
            At::U => self.b.ins(Ins::Store(Size::X, Opnd::I(0), m)),
            At::I(o) => self.b.ins(Ins::Store(t.cell(), o, m)),
            At::F(r) => self.b.ins(Ins::Store(Size::D, Opnd::R(r), m)),
            At::M(f) => self.copy(m, f, t.size()),
        }
    }
    // Licznik referencji wartości, której bity zostały już skopiowane.
    pub fn inc(&mut self, at: At, t: &Kt) {
        let (tag, min, name) = match (t, at) {
            (Kt::Str, At::M(m)) => (m.at(15), 16, "str_inc"),
            (Kt::Dyn, At::M(m)) => (m, 7, "dyn_inc"),
            (_, At::I(Opnd::R(r))) => return self.b.ins(Ins::Inc(r)),
            _ => return,
        };
        let At::M(m) = at else { return };
        let r = self.b.int();
        self.b.ins(Ins::Load(Size::B, r, tag));
        let (yes, no) = (self.b.label(), self.b.label());
        self.b.br(if min == 16 { Cc::Eq } else { Cc::Hs }, r, Opnd::I(min), yes, no);
        self.b.start(yes);
        let a = self.addr(m);
        self.call(name, vec![a]);
        self.b.jmp(no);
        self.b.start(no);
    }
    // Oddaje wartość na własność: nikt inny jej już nie zwolni.
    pub fn own(&mut self, v: Val) -> At {
        let v = self.sure(v);
        if let Some(t) = v.tok {
            self.b.let_go(t);
            return v.at;
        }
        match v.at {
            At::U | At::F(_) | At::I(Opnd::I(_)) => v.at,
            At::I(Opnd::R(r)) => {
                if v.t.scalar() {
                    return v.at;
                }
                let d = self.b.int();
                self.b.ins(Ins::Mov(d, r));
                if !v.konst {
                    self.b.ins(Ins::Inc(d));
                }
                At::I(Opnd::R(d))
            }
            At::M(m) => {
                let to = self.temp(&v.t);
                self.copy(to, m, v.t.size());
                if !v.konst {
                    self.inc(At::M(to), &v.t);
                }
                At::M(to)
            }
        }
    }
    pub fn own_val(&mut self, v: Val) -> Val {
        if v.tok.is_some() || v.t.scalar() {
            return v;
        }
        let t = v.t.clone();
        let at = self.own(v);
        self.owned(t, at)
    }
    // Wartość ma przetrwać zmianę zmiennej, z której pochodzi.
    pub fn pin(&mut self, v: Val) -> Val {
        if v.tok.is_some() || v.konst {
            return v;
        }
        match v.at {
            At::I(Opnd::R(r)) if v.t.scalar() => {
                let d = self.b.int();
                self.b.ins(Ins::Mov(d, r));
                Val { at: At::I(Opnd::R(d)), ..v }
            }
            At::F(r) => {
                let d = self.b.float();
                self.b.ins(Ins::Mov(d, r));
                Val { at: At::F(d), ..v }
            }
            _ => self.own_val(v),
        }
    }
    // Koniec użycia wartości, którą tylko czytano.
    pub fn done(&mut self, v: Val) {
        if let Some(t) = v.tok {
            self.b.drop_tok(t);
        }
    }
    // Miejsce w pamięci z wartością szeroką.
    pub fn mem(&mut self, v: &Val) -> Mem {
        match v.at {
            At::M(m) => m,
            at => {
                let m = self.temp(&v.t);
                self.store(at, &v.t, m);
                m
            }
        }
    }
    pub fn mem_at(&mut self, at: At, t: &Kt) -> Mem {
        match at {
            At::M(m) => m,
            at => {
                let m = self.temp(t);
                self.store(at, t, m);
                m
            }
        }
    }
    // Float gotowy do zapisania: skończony i bez −0.
    pub fn sure(&mut self, v: Val) -> Val {
        let At::F(r) = v.at else { return v };
        if v.raw {
            let c = self.b.clean();
            self.b.ins(Ins::FChk(r, c));
        }
        if !v.neg0 {
            return Val { raw: false, ..v };
        }
        let (z, d) = (self.b.float(), self.b.float());
        self.b.ins(Ins::Flt(z, 0.0));
        self.b.ins(Ins::FBin(Fop::Add, d, r, z));
        Val { at: At::F(d), raw: false, neg0: false, ..v }
    }
    pub fn opnd(&mut self, v: &Val) -> Opnd {
        match v.at {
            At::I(o) => o,
            At::U => Opnd::I(0),
            _ => unreachable!("liczba w pamięci: {:?}", v),
        }
    }
    pub fn int_reg(&mut self, v: &Val) -> Reg {
        let o = self.opnd(v);
        self.reg(o)
    }

    // Wartość jako Dyn. Zostaje własnością tego, kto ją miał.
    pub fn to_dyn(&mut self, v: Val) -> Val {
        let v = self.sure(v);
        let tag = |g: &mut Self, n: i64, v: &Val| {
            let m = g.temp(&Kt::Dyn);
            g.b.ins(Ins::Store(Size::X, Opnd::I(n), m));
            match v.at {
                At::I(o) => g.b.ins(Ins::Store(Size::X, o, m.at(8))),
                At::F(r) => g.b.ins(Ins::Store(Size::D, Opnd::R(r), m.at(8))),
                At::M(f) => g.copy(m.at(8), f, 16),
                At::U => {}
            }
            m
        };
        let m = match &v.t {
            Kt::Dyn => return v,
            Kt::Never => return Val::unit(),
            Kt::Int => return Val::new(Kt::Dyn, At::M(tag(self, 1, &v))),
            Kt::Float => return Val::new(Kt::Dyn, At::M(tag(self, 3, &v))),
            Kt::Bool => {
                let m = self.temp(&Kt::Dyn);
                self.b.ins(Ins::Store(Size::X, Opnd::I(4), m));
                let o = self.opnd(&v);
                self.b.ins(Ins::Store(Size::B, o, m.at(1)));
                return Val::new(Kt::Dyn, At::M(m));
            }
            Kt::Str => tag(self, 7, &v),
            Kt::Bytes => tag(self, 11, &v),
            Kt::List(e) if matches!(**e, Kt::Dyn | Kt::Never) => tag(self, 9, &v),
            t => {
                let el = self.el(&t.clone());
                let t = v.t.clone();
                let at = self.own(v);
                let from = self.mem_at(at, &t);
                let m = self.temp(&Kt::Dyn);
                let (o, f) = (self.addr(m), self.addr(from));
                self.call("tv_", vec![o, f, Opnd::I(el as i64)]);
                return self.owned(Kt::Dyn, At::M(m));
            }
        };
        let konst = v.konst;
        match v.tok {
            Some(t) => {
                self.b.let_go(t);
                self.owned(Kt::Dyn, At::M(m))
            }
            None => Val { konst, ..Val::new(Kt::Dyn, At::M(m)) },
        }
    }
    // Dyn jako wartość znanego rodzaju. Typ był już sprawdzony, więc błąd to tylko błąd kompilatora
    // albo wartość, której sprawdzenie nie objęło.
    fn from_dyn(&mut self, v: Val, t: &Kt) -> Val {
        if v.at == At::U && *t == Kt::Never {
            return Val::new(Kt::Never, At::I(Opnd::I(0)));
        }
        let m = self.mem(&v);
        let v = Val { at: At::M(m), ..v };
        // Liczby i teksty: wystarczy numer wariantu.
        let tag = match t {
            Kt::Int => 1,
            Kt::Float => 3,
            Kt::Bool => 4,
            Kt::Str => 7,
            Kt::Bytes => 11,
            Kt::List(e) if **e == Kt::Dyn => 9,
            _ => 0,
        };
        let el = self.el(t);
        if tag == 0 {
            let at = self.own(v);
            let from = self.mem_at(at, &Kt::Dyn);
            let to = self.temp(t);
            let (o, f) = (self.addr(to), self.addr(from));
            self.try_("fv_", vec![o, f, Opnd::I(el as i64)]);
            let x = self.load(to, t);
            return self.owned(t.clone(), x.at);
        }
        // Wartości z pamięcią zostają u właściciela: bity są te same.
        let r = self.b.int();
        self.b.ins(Ins::Load(Size::B, r, m));
        let (good, bad) = (self.b.label(), self.b.label());
        let to = if t.wide() { Some(m.at(8)) } else { None };
        let d = if *t == Kt::Float { self.b.float() } else { self.b.int() };
        let end = self.b.label();
        self.b.br(Cc::Eq, r, Opnd::I(tag), good, bad);
        self.b.start(bad);
        let own = self.temp(&Kt::Dyn);
        self.copy(own, m, 32);
        self.inc(At::M(own), &Kt::Dyn);
        let w = self.b.temp(16);
        let (o, f) = (self.addr(w), self.addr(own));
        self.try_("fv_", vec![o, f, Opnd::I(el as i64)]);
        // Udać się może tylko Int na miejscu Float.
        if !t.wide() {
            self.b.ins(Ins::Load(t.cell(), d, w));
        }
        self.b.jmp(end);
        self.b.start(good);
        if to.is_none() {
            self.b.ins(Ins::Load(t.cell(), d, if *t == Kt::Bool { m.at(1) } else { m.at(8) }));
        }
        self.b.jmp(end);
        self.b.start(end);
        let at = match to {
            Some(m) => At::M(m),
            None if *t == Kt::Float => At::F(d),
            None => At::I(Opnd::R(d)),
        };
        match v.tok {
            Some(k) if !t.scalar() => {
                self.b.let_go(k);
                self.owned(t.clone(), at)
            }
            Some(k) => {
                self.b.drop_tok(k);
                Val::new(t.clone(), at)
            }
            None => Val { konst: v.konst, ..Val::new(t.clone(), at) },
        }
    }
    // Zmiana rodzaju bez sprawdzania typu.
    pub fn coerce(&mut self, v: Val, to: &Kt) -> Val {
        if v.t == *to {
            return v;
        }
        if v.t == Kt::Never {
            // Wartość, której nie ma: kod, który jej używa, nigdy się nie wykona.
            return match to {
                Kt::Dyn => Val::unit(),
                Kt::Float => {
                    let r = self.b.float();
                    self.b.ins(Ins::Flt(r, 0.0));
                    Val::new(Kt::Float, At::F(r))
                }
                Kt::Str => {
                    let m = self.temp(to);
                    self.copy_zero(m);
                    Val { konst: true, ..Val::new(Kt::Str, At::M(m)) }
                }
                t => Val::new(t.clone(), At::I(Opnd::I(0))),
            };
        }
        if v.t.fits(to) {
            let v = Val { t: to.clone(), ..v };
            return match v.tok {
                Some(k) => {
                    self.b.let_go(k);
                    self.owned(v.t, v.at)
                }
                None => v,
            };
        }
        match (&v.t, to) {
            (f, Kt::Uni(u)) if !matches!(f, Kt::Uni(_)) => {
                if let Some(arm) = Low::arm_for(f, *u) {
                    return self.boxed(v, &arm, to);
                }
            }
            // Na Dyn zamienia `to_dyn`: w unii z członem Dyn może leżeć też rekord.
            (Kt::Uni(u), t) if *t != Kt::Dyn && u.has(t) => return self.unboxed(v, &t.clone()),
            _ => {}
        }
        match (&v.t, to) {
            (_, Kt::Dyn) => self.to_dyn(v),
            (Kt::Dyn, t) => self.from_dyn(v, &t.clone()),
            (Kt::Int, Kt::Float) => {
                let r = self.int_reg(&v);
                let d = self.b.float();
                self.b.ins(Ins::ToFloat(d, r));
                Val::new(Kt::Float, At::F(d))
            }
            (f, t) => {
                let (f, t) = (f.clone(), t.clone());
                let (a, b) = (self.el(&f), self.el(&t));
                let at = self.own(v);
                let m = self.mem_at(at, &f);
                let to = self.temp(&t);
                let (x, y) = (self.addr(to), self.addr(m));
                self.try_("conv", vec![x, Opnd::I(b as i64), y, Opnd::I(a as i64)]);
                let x = self.load(to, &t);
                self.owned(t, x.at)
            }
        }
    }
    // Człon unii, w którym zmieści się wartość spoza rekordów i wariantów.
    fn arm_for(f: &Kt, u: Uni) -> Option<Kt> {
        if u.has(f) && *f != Kt::Dyn {
            return Some(f.clone());
        }
        let list = u.arms().iter().find(|a| matches!(a, Kt::List(_)));
        match f {
            Kt::Dyn => None,
            Kt::List(_) if list.is_some() => list.cloned(),
            Kt::Int if u.has(&Kt::Float) && !u.has(&Kt::Dyn) => Some(Kt::Float),
            _ => u.has(&Kt::Dyn).then_some(Kt::Dyn),
        }
    }
    // Wartość w pudełku, jako unia.
    fn boxed(&mut self, v: Val, arm: &Kt, to: &Kt) -> Val {
        let v = self.coerce(v, arm);
        let at = self.own(v);
        let r = self.arm_rep(arm);
        let p = self.call_r("alloc", vec![Opnd::I(16 + arm.size().next_multiple_of(16) as i64)]);
        let m = Mem { base: Base::Reg(p), off: 0 };
        self.b.ins(Ins::Store(Size::X, Opnd::I(r as i64), m.at(8)));
        self.store(at, arm, m.at(16));
        self.owned(to.clone(), At::I(Opnd::R(p)))
    }
    // Numer opisu bloku, na który wskazuje unia.
    pub fn arm_of(&mut self, p: Reg) -> Reg {
        let r = self.b.int();
        self.b.ins(Ins::Load(Size::X, r, Mem { base: Base::Reg(p), off: 8 }));
        r
    }
    // Unia jako jeden z jej członów. Typ był już sprawdzony, więc inny człon to błąd kompilatora albo Int
    // na miejscu Float.
    fn unboxed(&mut self, v: Val, t: &Kt) -> Val {
        let f = v.t.clone();
        let p = self.int_reg(&v);
        let rep = self.arm_rep(t);
        let r = self.arm_of(p);
        let (good, bad, end) = (self.b.label(), self.b.label(), self.b.label());
        self.b.br(Cc::Eq, r, Opnd::I(rep as i64), good, bad);
        let d = if *t == Kt::Float { self.b.float() } else { self.b.int() };
        self.b.start(bad);
        self.b.ins(Ins::Inc(p));
        let from = self.temp(&f);
        self.store(At::I(Opnd::R(p)), &f, from);
        let w = self.b.temp(32);
        let (x, y) = (self.addr(w), self.addr(from));
        let (a, b) = (self.el(t), self.el(&f));
        self.try_("conv", vec![x, Opnd::I(a as i64), y, Opnd::I(b as i64)]);
        if t.scalar() {
            self.b.ins(Ins::Load(t.cell(), d, w));
        }
        self.b.jmp(end);
        self.b.start(good);
        let m = Mem { base: Base::Reg(p), off: 16 };
        if t.scalar() && !matches!(t, Kt::One(_)) {
            self.b.ins(Ins::Load(t.cell(), d, m));
        }
        self.b.jmp(end);
        self.b.start(end);
        if matches!(t, Kt::Rec(_) | Kt::One(_)) {
            let x = Val { t: t.clone(), ..v };
            return match x.tok {
                Some(k) => {
                    self.b.let_go(k);
                    self.owned(x.t, x.at)
                }
                None => x,
            };
        }
        if t.scalar() {
            self.done(v);
            return Val::new(t.clone(), if *t == Kt::Float { At::F(d) } else { At::I(Opnd::R(d)) });
        }
        let x = self.load(m, t);
        if v.tok.is_none() {
            return x;
        }
        let x = self.own_val(x);
        self.done(v);
        x
    }
    // Adres wspólnego bloku wariantu bez pól.
    pub fn one_val(&mut self, n: &'static str) -> Val {
        let i = self.one(n);
        self.rep(&Kt::One(n));
        let r = self.b.int();
        self.b.ins(Ins::One(r, i));
        Val { konst: true, ..Val::new(Kt::One(n), At::I(Opnd::R(r))) }
    }
    pub fn copy_zero(&mut self, m: Mem) {
        self.b.ins(Ins::Store(Size::X, Opnd::I(0), m));
        self.b.ins(Ins::Store(Size::X, Opnd::I(0), m.at(8)));
    }
    pub fn boolean(&mut self, v: Val) -> Opnd {
        match v.t {
            Kt::Bool | Kt::Never => self.opnd(&v),
            _ => {
                let v = self.to_dyn(v);
                let at = self.own(v);
                let m = self.mem_at(at, &Kt::Dyn);
                let a = self.addr(m);
                Opnd::R(self.try_("v_bool", vec![a]))
            }
        }
    }

    // Wartości obok siebie w pamięci, jako tablica V. Zabiera wartości.
    pub fn array(&mut self, vs: Vec<Val>) -> Opnd {
        let vs: Vec<Val> = vs.into_iter().map(|v| self.to_dyn(v)).collect();
        let m = self.b.temp(32 * vs.len().max(1) as u32);
        for (i, v) in vs.into_iter().enumerate() {
            let at = self.own(v);
            self.store(at, &Kt::Dyn, m.at(32 * i as i32));
        }
        self.addr(m)
    }

    // ---------- zmienne ----------

    pub fn note(&mut self, key: usize, t: &Kt) -> Kt {
        match self.tys.get(&key) {
            None => {
                self.tys.insert(key, t.clone());
                t.clone()
            }
            Some(old) => {
                let j = join(old, t);
                if j != *old {
                    self.guessed |= old.any(&Kt::Never);
                    self.tys.insert(key, j.clone());
                    self.again = true;
                }
                j
            }
        }
    }
    pub fn find(&self, n: &str) -> Option<(usize, usize)> {
        for (i, s) in self.scopes.iter().enumerate().rev() {
            if let Some(j) = s.iter().rposition(|v| v.name == n) {
                return Some((i, j));
            }
        }
        None
    }
    // Nowa zmienna z wartością `v`.
    pub fn declare(&mut self, name: &str, key: usize, v: Val) {
        let t = self.note(key, &v.t);
        let range = if v.t == Kt::Int && t == Kt::Int { Some((v.lo, v.hi)) } else { None };
        let v = self.coerce(v, &t);
        let at = self.own(v);
        let to = self.fresh(&t);
        self.put(at, &t, to);
        self.add_var(name, key, t, to, range);
    }
    pub fn fresh(&mut self, t: &Kt) -> At {
        match t {
            Kt::Float => At::F(self.b.float()),
            t if t.wide() => At::M(self.b.place(t.size())),
            _ => At::I(Opnd::R(self.b.int())),
        }
    }
    pub fn add_var(&mut self, name: &str, key: usize, t: Kt, at: At, range: Option<(i64, i64)>) {
        let tok = if t.scalar() {
            None
        } else {
            let r = self.rep(&t);
            Some(self.b.hold(Low::held(at), r))
        };
        self.scopes.last_mut().unwrap().push(Var { name: name.into(), key, t, at, tok, empty: false, range });
    }
    pub fn put(&mut self, from: At, t: &Kt, to: At) {
        match (to, from) {
            (At::M(m), f) => self.store(f, t, m),
            (At::I(Opnd::R(d)), At::I(Opnd::R(r))) => self.b.ins(Ins::Mov(d, r)),
            (At::I(Opnd::R(d)), At::I(Opnd::I(n))) => self.b.ins(Ins::Int(d, n)),
            (At::F(d), At::F(r)) => self.b.ins(Ins::Mov(d, r)),
            (At::I(Opnd::R(d)), At::U) => self.b.ins(Ins::Int(d, 0)),
            (to, from) => unreachable!("zapis {:?} do {:?}", from, to),
        }
    }
    pub fn assign(&mut self, (i, j): (usize, usize), v: Val) {
        let var = self.scopes[i][j].clone();
        let t = self.note(var.key, &v.t);
        if t != var.t {
            // Typ zmiennej się zmienił: ta wersja kodu i tak zostanie wyrzucona.
            self.done(v);
            return;
        }
        let v = self.coerce(v, &t);
        let at = self.own(v);
        if let Some(_) = var.tok {
            if !var.empty {
                let r = self.rep(&t);
                self.b.drop_what(Low::held(var.at), r);
            }
        }
        self.put(at, &t, var.at);
        let v = &mut self.scopes[i][j];
        v.empty = false;
        v.range = None;
    }
    pub fn read_var(&self, (i, j): (usize, usize)) -> Val {
        let v = &self.scopes[i][j];
        let mut r = Val::new(v.t.clone(), v.at);
        if let Some((lo, hi)) = v.range {
            (r.lo, r.hi) = (lo, hi);
        }
        r
    }
    // Zabiera wartość ze zmiennej, a w niej zostawia zera.
    pub fn take_var(&mut self, (i, j): (usize, usize)) -> Val {
        let v = self.scopes[i][j].clone();
        if v.tok.is_none() {
            return self.read_var((i, j));
        }
        let at = match v.at {
            At::M(m) => {
                let to = self.temp(&v.t);
                self.copy(to, m, v.t.size());
                At::M(to)
            }
            At::I(Opnd::R(r)) => {
                let d = self.b.int();
                self.b.ins(Ins::Mov(d, r));
                At::I(Opnd::R(d))
            }
            at => at,
        };
        self.zero(v.at, &v.t);
        self.scopes[i][j].empty = true;
        self.owned(v.t, at)
    }

    pub fn open_scope(&mut self) {
        self.scopes.push(vec![]);
    }
    pub fn close_scope(&mut self) {
        for v in self.scopes.pop().unwrap().into_iter().rev() {
            if let Some(t) = v.tok {
                if v.empty { self.b.let_go(t); } else { self.b.drop_tok(t) }
            }
            if let At::M(m) = v.at {
                self.b.give(m);
            }
        }
    }
    pub fn empties(&self) -> Vec<Vec<bool>> {
        self.scopes.iter().map(|s| s.iter().map(|v| v.empty).collect()).collect()
    }
    pub fn set_empties(&mut self, e: &[Vec<bool>]) {
        for (s, e) in self.scopes.iter_mut().zip(e) {
            for (v, e) in s.iter_mut().zip(e) {
                v.empty = *e;
            }
        }
    }
    // Kilka dróg do jednego miejsca. Zmienna jest tam pusta, gdy opróżniła ją każda droga.
    pub fn ways(&mut self, n: usize, end: Label, mut go: impl FnMut(&mut Self, usize)) {
        let (from, held) = (self.empties(), self.b.held());
        let mut all: Option<Vec<Vec<bool>>> = None;
        for i in 0..n {
            self.set_empties(&from);
            go(self, i);
            assert_eq!(self.b.held(), held, "droga zostawia inne wartości");
            if self.b.open {
                let e = self.empties();
                all = Some(match all {
                    None => e,
                    Some(a) => a.into_iter().zip(e).map(|(a, e)| a.into_iter().zip(e).map(|(a, e)| a && e).collect()).collect(),
                });
            }
            self.b.jmp(end);
        }
        self.set_empties(&all.unwrap_or(from));
    }
    // Droga, która kończy się wyjściem z funkcji albo błędem: reszta kodu jej nie widzi.
    pub fn aside(&mut self, go: impl FnOnce(&mut Self)) {
        let (from, kept) = (self.empties(), self.b.save());
        go(self);
        debug_assert!(!self.b.open);
        self.b.restore(kept);
        self.set_empties(&from);
    }
    // Zmienne przypisywane w pętli mogą mieć wartość na początku następnego obrotu.
    pub fn before_loop(&mut self, body: &[Stmt]) {
        let mut set = HashSet::new();
        assigned(body, &mut set);
        for v in self.scopes.iter_mut().flatten() {
            if set.contains(&v.name) {
                v.empty = false;
                v.range = None;
            }
        }
    }

    // ---------- typy dla runtime ----------

    // Opis typu i zmienne, od których zależy.
    pub fn ty_desc(&mut self, t: &TypeExpr, caps: &[(String, Kt, usize)], d: &mut Desc) {
        match t {
            TypeExpr::Union(xs) => {
                d.n(7).n(xs.len() as u32);
                for x in xs {
                    self.ty_desc(x, caps, d);
                }
            }
            TypeExpr::Name { name, args, cond, .. } => {
                let mut b = Desc::default();
                if let Some(p) = crate::vm::prim(name) {
                    b.n(0).n(p as u32);
                } else if name == "List" {
                    b.n(2);
                    match args.first() {
                        Some(a) => self.ty_desc(a, caps, &mut b),
                        None => _ = b.n(1),
                    }
                } else if name == "Map" {
                    b.n(3);
                    for i in 0..2 {
                        match args.get(i) {
                            Some(a) => self.ty_desc(a, caps, &mut b),
                            None => _ = b.n(1),
                        }
                    }
                } else if crate::env::CAPS.contains(&name.as_str()) {
                    b.n(4).s(&mut self.data, name);
                } else if self.env.is_type(name) {
                    b.n(5).s(&mut self.data, name);
                } else if self.env.variants.contains_key(name) {
                    b.n(6).s(&mut self.data, name);
                } else {
                    b.n(1);
                }
                let Some(c) = cond else {
                    d.add(&b);
                    return;
                };
                let f = self.closure_fn(&c.param, key(&c.expr) ^ 1, caps, &mut |g| {
                    let v = g.ex(&c.expr);
                    g.return_(v);
                });
                d.n(8).add(&b).f(f).s(&mut self.data, &t.to_string());
                self.hints(&crate::codegen_rs::hints(c), d);
            }
        }
    }
    fn hints(&mut self, h: &crate::runtime::Hints, d: &mut Desc) {
        let bit = |b: bool, n: u32| if b { n } else { 0 };
        d.n(bit(h.min.is_some(), 1)
            | bit(h.max.is_some(), 2)
            | bit(h.len.is_some(), 4)
            | bit(h.minlen.is_some(), 8)
            | bit(h.maxlen.is_some(), 16)
            | bit(h.re.is_some(), 32)
            | bit(h.prefix.is_some(), 64)
            | bit(h.min_ex, 128)
            | bit(h.max_ex, 256)
            | bit(h.digits, 512)
            | bit(h.email, 1024));
        for x in [h.min, h.max].into_iter().flatten() {
            d.long(x.to_bits());
        }
        for x in [h.len, h.minlen, h.maxlen].into_iter().flatten() {
            d.long(x as u64);
        }
        for x in [h.re, h.prefix].into_iter().flatten() {
            d.s(&mut self.data, x);
        }
    }
    // Zmienne z otoczenia, które czyta kod w innej funkcji.
    fn captured(&mut self, names: HashSet<String>) -> Vec<(String, Kt, usize)> {
        let mut v: Vec<_> = names.into_iter().filter_map(|n| self.find(&n).map(|(i, j)| (n, self.scopes[i][j].t.clone(), self.scopes[i][j].key))).collect();
        v.sort_by(|a, b| a.0.cmp(&b.0));
        v
    }
    // Typ jako argument dla pomocnika: numer albo typ zbudowany w miejscu, który zwalnia pomocnik.
    pub fn ty(&mut self, t: &TypeExpr) -> Opnd {
        let caps = self.captured(type_names(t));
        let k = t as *const TypeExpr as usize;
        if caps.is_empty() {
            if let Some(i) = self.ty_ids.get(&k) {
                return Opnd::I(*i as i64);
            }
        }
        let mut d = Desc::default();
        self.ty_desc(t, &caps, &mut d);
        let i = self.types.len();
        self.types.push(d);
        if caps.is_empty() {
            self.ty_ids.insert(k, i as u32);
            return Opnd::I(i as i64);
        }
        let (env, rep) = self.make_env(&caps);
        let r = self.call_r("ty_new", vec![Opnd::I(i as i64), Opnd::R(env), Opnd::I(rep as i64)]);
        Opnd::R(r)
    }
    fn env_rep(&mut self, caps: &[(String, Kt, usize)]) -> u32 {
        let k: Vec<(String, Kt)> = caps.iter().map(|(n, t, _)| (n.clone(), t.clone())).collect();
        if let Some(r) = self.envs.get(&k) {
            return *r;
        }
        let id = self.rep_descs.len() as u32;
        self.envs.insert(k, id);
        self.rep_descs.push(Desc::default());
        let fs = caps.iter().map(|(n, t, _)| (self.intern(n), t.clone())).collect();
        let d = self.layout(id, 5, "λ", fs);
        self.rep_descs[id as usize] = d;
        id
    }
    // Rekord z kopiami zmiennych.
    fn make_env(&mut self, caps: &[(String, Kt, usize)]) -> (Reg, u32) {
        let rep = self.env_rep(caps);
        let l = self.recs[&rep].clone();
        let r = self.call_r("alloc", vec![Opnd::I(l.size as i64)]);
        let m = Mem { base: Base::Reg(r), off: 0 };
        for ((n, t, _), (_, _, off)) in caps.iter().zip(l.fields.iter()) {
            let at = self.find(n).unwrap();
            let v = self.read_var(at);
            let at = self.own(v);
            self.store(at, t, m.at(*off as i32));
        }
        (r, rep)
    }
    // Domknięcie jako wartość.
    pub fn closure(&mut self, param: &str, pkey: usize, names: HashSet<String>, body: &mut dyn FnMut(&mut Self)) -> Val {
        let caps = self.captured(names);
        let f = self.closure_fn(param, pkey, &caps, body);
        let (env, rep) = if caps.is_empty() { (self.reg(Opnd::I(0)), 0) } else { self.make_env(&caps) };
        let c = self.b.int();
        self.b.ins(Ins::Code(c, f));
        let m = self.temp(&Kt::Dyn);
        let o = self.addr(m);
        self.call("v_fn", vec![o, Opnd::R(c), Opnd::R(env), Opnd::I(rep as i64)]);
        self.owned(Kt::Dyn, At::M(m))
    }
    // Funkcja (zmienne, *argument, *wynik) → błąd: tak woła ją runtime.
    fn closure_fn(&mut self, param: &str, pkey: usize, caps: &[(String, Kt, usize)], body: &mut dyn FnMut(&mut Self)) -> u32 {
        let id = self.funcs.len() as u32;
        self.funcs.push(None);
        let layout = if caps.is_empty() { None } else { let r = self.env_rep(caps); Some(self.recs[&r].clone()) };
        let old = std::mem::replace(&mut self.b, Gen::new("λ"));
        let scopes = std::mem::replace(&mut self.scopes, vec![vec![]]);
        let rets = std::mem::take(&mut self.rets);
        let (env, arg, out) = (self.b.int(), self.b.int(), self.b.int());
        self.b.f.params = vec![env, arg, out];
        let exit = self.b.label();
        let mem = |r| At::M(Mem { base: Base::Reg(r), off: 0 });
        self.rets.push(RetTo { t: Kt::Dyn, at: mem(out), exit, keep: 0, ty: None, seen: vec![], got: Kt::Never, key: 0, lam: true });
        let base = Mem { base: Base::Reg(env), off: 0 };
        for (i, (n, t, k)) in caps.iter().enumerate() {
            let off = layout.as_ref().unwrap().fields[i].2;
            let v = self.load(base.at(off as i32), t);
            self.scopes[0].push(Var { name: n.clone(), key: *k, t: t.clone(), at: v.at, tok: None, empty: false, range: None });
        }
        self.note(pkey, &Kt::Dyn);
        self.add_var(param, pkey, Kt::Dyn, mem(arg), None);
        self.open_scope();
        body(self);
        self.fall_off();
        self.close_scope();
        self.b.start(exit);
        self.b.ret(None);
        self.rets = rets;
        self.scopes = scopes;
        let g = std::mem::replace(&mut self.b, old);
        self.funcs[id as usize] = Some(g.f);
        id
    }
    // Koniec ciała bez return: wynikiem jest Unit.
    pub fn fall_off(&mut self) {
        if self.b.open {
            let ty = self.rets.last_mut().unwrap().ty.take();
            self.return_(Val::unit());
            self.rets.last_mut().unwrap().ty = ty;
        }
    }

    // Wyjście przez `try` z błędem. Z lambdy wychodzi on osobno, żeby transakcja mogła cofnąć zmiany.
    pub fn leave(&mut self, v: Val) {
        if !self.rets.last().unwrap().lam {
            return self.return_(v);
        }
        let v = self.to_dyn(v);
        let m = self.mem(&v);
        let o = self.addr(m);
        let e = self.call_r("v_tried", vec![o]);
        self.b.fail(e);
    }
    // return: wartość na miejsce wyniku, zwolnienie zmiennych i skok na koniec.
    pub fn return_(&mut self, v: Val) {
        let n = self.rets.len() - 1;
        let r = &mut self.rets[n];
        r.got = join(&r.got, &v.t);
        let (t, at, exit, keep, ty, key) = (r.t.clone(), r.at, r.exit, r.keep, r.ty, r.key);
        if key != 0 {
            let got = self.rets[n].got.clone();
            let t2 = self.note(key, &got);
            if t2 != t {
                self.done(v);
                self.b.jmp(exit);
                return;
            }
        }
        let v = match ty {
            Some((ty, wh)) if t != Kt::Dyn && v.t != Kt::Never && !v.t.fits(&t) && (&v.t, &t) != (&Kt::Int, &Kt::Float) => {
                // Inny rodzaj niż w typie wyniku: pełne sprawdzenie w runtime.
                let seen = self.rets[n].seen.clone();
                let scopes = std::mem::replace(&mut self.scopes, vec![seen]);
                let v = self.conform(v, ty, wh, &t);
                self.scopes = scopes;
                v
            }
            _ => self.coerce(v, &t),
        };
        let own = self.own(v);
        self.put(own, &t, at);
        let empty: Vec<u32> = self.scopes.iter().flatten().filter(|v| v.empty).filter_map(|v| v.tok).collect();
        self.b.drop_down_to(keep, &|t| empty.contains(&t));
        self.b.jmp(exit);
    }
    // Pełne sprawdzenie typu w runtime. Zabiera wartość i oddaje sprawdzoną, rodzaju `to`.
    pub fn conform(&mut self, v: Val, ty: &TypeExpr, wh: u32, to: &Kt) -> Val {
        let v = self.to_dyn(v);
        let t = self.ty(ty);
        let at = self.own(v);
        let from = self.mem_at(at, &Kt::Dyn);
        let o = self.temp(&Kt::Dyn);
        let (a, b) = (self.addr(o), self.addr(from));
        self.try_("conform_", vec![a, t, b, Opnd::I(wh as i64)]);
        let v = self.owned(Kt::Dyn, At::M(o));
        self.coerce(v, to)
    }
    pub fn wh(&mut self, s: &str) -> u32 {
        let mut d = Desc::default();
        d.n(0).s(&mut self.data, s);
        self.data.put(&d)
    }
    pub fn wh_field(&mut self, rec: &str, f: &str) -> u32 {
        let mut d = Desc::default();
        d.n(1).s(&mut self.data, rec).s(&mut self.data, f);
        self.data.put(&d)
    }

    pub fn flatten(&mut self, t: &TypeExpr) -> Rc<(String, Vec<Expr>)> {
        let k = t as *const TypeExpr as usize;
        if let Some(x) = self.flat.get(&k) {
            return x.clone();
        }
        let x = Rc::new(self.env.flatten(t));
        self.flat.insert(k, x.clone());
        x
    }
    // Sprawdza wartość na miejscu `at` rodzaju `t` (właścicielem jest to miejsce) i skacze do `ok`, gdy
    // na pewno pasuje do typu. Dalej idzie droga, na której sprawdza runtime.
    pub fn quick(&mut self, ty: &TypeExpr, t: &Kt, at: At, ok: Label) {
        let alts = ty.alts();
        let mut cs = Rc::new((String::new(), vec![]));
        let list = if let Kt::List(e) = t { self.list_of(ty).map(|a| (a, (**e).clone())) } else { None };
        if alts.len() == 1 {
            cs = self.flatten(alts[0]);
            let (base, conds) = &*cs;
            let plain = crate::vm::prim(base).is_some() || matches!(self.env.types.get(base), Some((TypeDecl { body: TypeBody::Record(_), .. }, _)));
            if !plain && list.is_none() && !conds.is_empty() {
                return;
            }
        }
        let no = self.b.label();
        let v = Val::new(t.clone(), at);
        // Warunek czyta wartość jak zmienną o nazwie, której nie da się napisać w Sowie.
        let mark = self.b.mark();
        let base = if alts.len() == 1 && !cs.1.is_empty() { Some(cs.0.clone()) } else { None };
        match &base {
            _ if list.is_some() => {
                if let Some((Some(a), e)) = &list {
                    self.quick_items(a, e, &v, no);
                }
            }
            Some(b) => {
                let te = crate::vm::named(b);
                self.is_strict(te, &v, no);
            }
            None => self.is_strict(ty, &v, no),
        }
        if self.b.open && !cs.1.is_empty() {
            let kt = match base.as_deref().and_then(crate::vm::prim) {
                Some(crate::runtime::P::Int) => Kt::Int,
                Some(crate::runtime::P::Float) => Kt::Float,
                Some(crate::runtime::P::Bool) => Kt::Bool,
                Some(crate::runtime::P::String) => Kt::Str,
                Some(crate::runtime::P::Bytes) => Kt::Bytes,
                _ => t.clone(),
            };
            let x = if kt == *t {
                v
            } else if let Kt::Uni(_) = t {
                let p = self.int_reg(&v);
                self.inside(p, &kt)
            } else {
                self.unwrapped(at, &kt)
            };
            self.scopes.push(vec![Var { name: VALUE.into(), key: 0, t: kt, at: x.at, tok: None, empty: false, range: None }]);
            let soft = self.b.soft.replace((no, self.b.held()));
            for c in &cs.1 {
                let next = self.b.label();
                self.cond(c, next, no);
                self.b.start(next);
            }
            self.b.soft = soft;
            self.scopes.pop();
        }
        if self.b.risky(&mark) {
            // Warunek, który sam może zgłosić błąd: niech policzy go runtime.
            self.b.undo(mark);
            return;
        }
        self.b.jmp(ok);
        self.b.start(no);
    }
    // Lista, także pod własną nazwą albo z warunkiem: typ elementu, o ile go podano.
    fn list_of<'t>(&self, ty: &'t TypeExpr) -> Option<Option<&'t TypeExpr>>
    where
        'a: 't,
    {
        let [TypeExpr::Name { name, args, .. }] = ty.alts()[..] else { return None };
        if name == "List" {
            return Some(args.first());
        }
        match &self.env.types.get(name.as_str())?.0.body {
            TypeBody::Rhs(ts) if ts.len() == 1 && self.env.is_refine(&ts[0]) => self.list_of(&ts[0]),
            _ => None,
        }
    }
    // Skacze do `no`, gdy któryś element listy na pewno nie pasuje albo trzeba o niego zapytać runtime.
    fn quick_items(&mut self, ty: &TypeExpr, t: &Kt, l: &Val, no: Label) {
        if self.trusted(ty, t) {
            return;
        }
        self.each(l, &mut |g, m, _| {
            let next = g.b.label();
            let x = g.load(m, t);
            g.quick(ty, t, x.at, next);
            if g.b.open {
                g.b.jmp(no);
            }
            g.b.start(next);
        });
    }
    // Wartość z Dyn, którego wariant już sprawdzono.
    pub fn unwrapped(&mut self, at: At, t: &Kt) -> Val {
        let At::M(m) = at else { unreachable!() };
        self.load(if *t == Kt::Bool { m.at(1) } else { m.at(8) }, t)
    }

    // ---------- funkcje ----------

    // Które parametry funkcja tylko pożycza: nie przypisuje ich, a ich ostatni odczyt nie potrzebuje własnej
    // wartości. Podanie dalej jej nie potrzebuje, gdy tamta funkcja też pożycza, więc zaczynamy od wszystkich
    // parametrów i odejmujemy te, które się nie zgadzają.
    fn lend(&mut self) {
        let mut asks = vec![];
        for s in self.fns.values() {
            let mut set = HashSet::new();
            assigned(s.body, &mut set);
            for (i, p) in s.decl.params.iter().enumerate() {
                let to = if set.contains(&p.name) || split_kept(s.body, &p.name, &self.moves) { None } else { lent_to(s.body, &p.name, &self.moves) };
                let to = to.and_then(|xs| {
                    let one = |(f, args, k): (&str, &[Arg], usize)| {
                        let f = self.fns.get(f)?;
                        let k = match &args[k].name {
                            Some(n) => f.decl.params.iter().position(|p| &p.name == n)?,
                            None => args[..k].iter().filter(|a| a.name.is_none()).count(),
                        };
                        (f.params.get(k)? == &s.params[i]).then_some((f.name, k))
                    };
                    xs.into_iter().map(one).collect::<Option<Vec<_>>>()
                });
                asks.push((s.name, i, to));
            }
        }
        for s in self.fns.values_mut() {
            s.lent = vec![true; s.params.len()];
        }
        loop {
            let n = asks.len();
            let mut left = vec![];
            for (f, i, to) in asks {
                if to.as_ref().is_some_and(|to| to.iter().all(|(g, k)| self.fns[g].lent[*k])) {
                    left.push((f, i, to));
                } else {
                    self.fns.get_mut(f).unwrap().lent[i] = false;
                }
            }
            asks = left;
            if asks.len() == n {
                break;
            }
        }
        for (f, i, _) in asks {
            let s = &self.fns[f];
            keep_one(s.body, &s.decl.params[i].name, &mut self.moves);
        }
    }
    pub fn program(&mut self) {
        let env = self.env;
        for (n, f) in &env.fns {
            let Some(body) = f.body() else { continue };
            Live { outer: &HashSet::new(), moves: &mut self.moves, look: true }.body(body);
            let d = f.decl();
            let id = self.funcs.len() as u32;
            self.funcs.push(None);
            let params = d.params.iter().map(|p| self.kt_of(&p.ty)).collect();
            let ret = match &d.ret {
                Some(r) if always_returns(body) => self.kt_of(r),
                _ => Kt::Dyn,
            };
            let file = f.imp.or(f.spec).unwrap().1.path.as_str();
            self.fns.insert(n, Sig { id, name: n, decl: d, body, file, params, lent: vec![], ret });
        }
        self.lend();
    }
    // Kompiluje, aż typy zmiennych przestaną się zmieniać. Wycofuje to, co powstało przy próbach.
    pub fn fix(&mut self, go: &mut dyn FnMut(&mut Self)) {
        self.tys.clear();
        self.guessed = false;
        let mut dyns = usize::MAX;
        loop {
            self.again = false;
            let (funcs, types) = (self.funcs.len(), self.types.len());
            go(self);
            if !self.again {
                // Dyn mógł się wziąć z próby, która nie znała jeszcze rodzaju elementów listy, a potem już zostaje.
                // Dlatego takie zmienne ustala się od nowa, dopóki ubywa Dyn.
                let n = self.tys.values().filter(|t| t.any(&Kt::Dyn)).count();
                if !self.guessed || n == 0 || n >= dyns {
                    return;
                }
                dyns = n;
                self.tys.retain(|_, t| !t.any(&Kt::Dyn));
            }
            // Numery zostają zajęte: pod częścią z nich powstaną wersje z `anys`.
            self.funcs[funcs..].fill_with(|| None);
            self.types.truncate(types);
            self.ty_ids.retain(|_, i| (*i as usize) < types);
        }
    }
    // Miejsca argumentów: numer rejestru albo położenie w dodatkowym bloku.
    pub fn abi(ret: &Kt, params: &[Kt]) -> (Vec<Option<u32>>, u32) {
        let ints = ret.wide() as usize + params.iter().filter(|t| **t != Kt::Float).count();
        let floats = params.iter().filter(|t| **t == Kt::Float).count();
        let more = ints > 8 || floats > 8;
        let (mut i, mut f, mut off) = (ret.wide() as usize, 0, 0);
        let cap = if more { 7 } else { 8 };
        let v = params
            .iter()
            .map(|t| {
                let (n, max) = if *t == Kt::Float { (&mut f, 8) } else { (&mut i, cap) };
                if *n < max {
                    *n += 1;
                    return None;
                }
                off += 8;
                Some(off - 8)
            })
            .collect();
        (v, off)
    }
    // Rejestry parametrów na wejściu do funkcji.
    fn enter(&mut self, ret: &Kt, params: &[Kt]) -> (At, Vec<At>) {
        let (at, more) = Low::abi(ret, params);
        let out = if ret.wide() {
            let r = self.b.int();
            self.b.f.params.push(r);
            At::M(Mem { base: Base::Reg(r), off: 0 })
        } else {
            self.fresh(ret)
        };
        let mut regs = vec![];
        for (t, a) in params.iter().zip(&at) {
            let r = if *t == Kt::Float { self.b.float() } else { self.b.int() };
            if a.is_none() {
                self.b.f.params.push(r);
            }
            regs.push(r);
        }
        if more > 0 {
            let p = self.b.int();
            self.b.f.params.push(p);
            for ((t, a), r) in params.iter().zip(&at).zip(&regs) {
                if let Some(off) = a {
                    let size = if *t == Kt::Float { Size::D } else { Size::X };
                    self.b.ins(Ins::Load(size, *r, Mem { base: Base::Reg(p), off: *off as i32 }));
                }
            }
        }
        let ats = params.iter().zip(regs).map(|(t, r)| match t {
            Kt::Float => At::F(r),
            t if t.wide() => At::M(Mem { base: Base::Reg(r), off: 0 }),
            _ => At::I(Opnd::R(r)),
        });
        (out, ats.collect())
    }
    pub fn job(&mut self, j: &Job<'a>) {
        let n = match j { Job::Fun(n) | Job::Any(n, ..) => *n };
        self.file = self.fns[n].file;
        self.fix(&mut |g| {
            g.b = Gen::new(n);
            g.scopes = vec![vec![]];
            g.rets = vec![];
            match j {
                Job::Fun(_) => g.function(n),
                Job::Any(_, dyns, _) => g.function_any(n, dyns),
            }
        });
        let id = match j { Job::Fun(_) => self.fns[n].id, Job::Any(.., id) => *id };
        let g = std::mem::replace(&mut self.b, Gen::new(""));
        self.funcs[id as usize] = Some(g.f);
    }
    // Funkcja z częścią argumentów Dyn: sprawdza ich typy i woła właściwą.
    fn function_any(&mut self, name: &'a str, dyns: &[bool]) {
        let s = &self.fns[name];
        let (d, ret, params, lent, id) = (s.decl, s.ret.clone(), s.params.clone(), s.lent.clone(), s.id);
        let given = Low::loose(&params, dyns);
        let (out, ats) = self.enter(&ret, &given);
        for ((p, at), t) in d.params.iter().zip(&ats).zip(given) {
            self.add_var(&p.name, p as *const Param as usize, t, *at, None);
        }
        let all = self.scopes.pop().unwrap();
        self.scopes.push(vec![]);
        let mut vs = vec![];
        for (i, p) in d.params.iter().enumerate() {
            let wh = self.wh(&format!("{}: parameter {}", name, p.name));
            self.scopes[0].push(all[i].clone());
            let v = self.take_var((0, i));
            let earlier = self.scopes[0].pop().unwrap();
            let v = if dyns[i] { self.conform(v, &p.ty, wh, &params[i]) } else { v };
            // Następne typy czytają już sprawdzoną wartość.
            let t = v.t.clone();
            self.scopes[0].push(Var { t, at: v.at, tok: None, empty: false, ..earlier });
            vs.push(v);
        }
        self.want(name);
        let r = self.call_sig(id, &ret, &params, &lent, vs);
        let at = self.own(r);
        self.put(at, &ret, out);
        self.b.forget_to(0);
        let r = match out { At::F(r) | At::I(Opnd::R(r)) => Some(r), _ => None };
        self.b.ret(r);
    }
    // Rodzaje parametrów, z których wskazane są Dyn.
    pub fn loose(params: &[Kt], dyns: &[bool]) -> Vec<Kt> {
        params.iter().zip(dyns).map(|(t, d)| if *d { Kt::Dyn } else { t.clone() }).collect()
    }
    // Wywołanie funkcji programu z argumentami właściwych rodzajów.
    pub fn call_sig(&mut self, id: u32, ret: &Kt, params: &[Kt], lent: &[bool], vs: Vec<Val>) -> Val {
        let (at, more) = Low::abi(ret, params);
        let mut args = vec![];
        let out = if ret.wide() {
            let m = self.temp(ret);
            let a = self.addr(m);
            args.push(a);
            Some(m)
        } else {
            None
        };
        // Najpierw przygotowanie, na końcu przekazanie własności: błąd w środku zwolni wszystko.
        let mut later = vec![];
        let mut ready = vec![];
        for ((v, t), lent) in vs.into_iter().zip(params).zip(lent) {
            let v = self.coerce(v, t);
            let v = self.sure(v);
            ready.push((if *lent || t.scalar() { v } else { self.own_val(v) }, t, *lent));
        }
        let extra = if more > 0 { Some(self.b.temp(more)) } else { None };
        for ((v, t, lent), a) in ready.into_iter().zip(at) {
            let o = match v.at {
                At::F(r) => Opnd::R(r),
                _ if t.wide() => {
                    let m = self.mem(&v);
                    self.addr(m)
                }
                At::I(o) => o,
                _ => Opnd::I(0),
            };
            if lent {
                later.push(v);
            } else if let Some(k) = v.tok {
                self.b.let_go(k);
            }
            match a {
                None => args.push(o),
                Some(off) => {
                    let size = if *t == Kt::Float { Size::D } else { Size::X };
                    self.b.ins(Ins::Store(size, o, extra.unwrap().at(off as i32)));
                }
            }
        }
        if let Some(m) = extra {
            let a = self.addr(m);
            args.push(a);
        }
        let r = match ret {
            Kt::Float => Some(self.b.float()),
            t if t.wide() => None,
            _ => Some(self.b.int()),
        };
        let c = self.b.clean();
        self.b.ins(Ins::Call { f: Target::Fn(id), args, ret: r, err: Some(c) });
        let at = match (out, r) {
            (Some(m), _) => At::M(m),
            (_, Some(r)) if *ret == Kt::Float => At::F(r),
            (_, r) => At::I(Opnd::R(r.unwrap())),
        };
        let v = self.owned(ret.clone(), at);
        for l in later.into_iter().rev() {
            self.done(l);
        }
        v
    }

    fn function(&mut self, name: &'a str) {
        let s = &self.fns[name];
        let (d, ret, params, lent, body) = (s.decl, s.ret.clone(), s.params.clone(), s.lent.clone(), s.body);
        let (out, ats) = self.enter(&ret, &params);
        for ((p, at), (t, lent)) in d.params.iter().zip(&ats).zip(params.iter().zip(&lent)) {
            let k = p as *const Param as usize;
            self.note(k, t);
            if *lent {
                self.scopes[0].push(Var { name: p.name.clone(), key: k, t: t.clone(), at: *at, tok: None, empty: false, range: None });
            } else {
                self.add_var(&p.name, k, t.clone(), *at, None);
            }
        }
        // Wartości, które żyją do końca funkcji, także przy sprawdzaniu wyniku.
        let mut low = vec![];
        // Typ parametru widzi tylko wcześniejsze parametry.
        for (i, p) in d.params.iter().enumerate() {
            if self.trusted(&p.ty, &params[i]) {
                continue;
            }
            let wh = self.wh(&format!("{}: parameter {}", name, p.name));
            let later = self.scopes[0].split_off(i);
            let var = later[0].clone();
            low.extend(self.check_var(&p.ty, &var, wh));
            self.scopes[0].extend(later);
        }
        // Warunek wyniku czyta parametry z wejścia. Kopia jest potrzebna, gdy ciało je zmienia.
        let mut seen = vec![];
        if let Some(r) = &d.ret {
            let used = type_names(r);
            for (i, p) in d.params.iter().enumerate().filter(|(_, p)| used.contains(&p.name)) {
                let v = self.scopes[0][i].clone();
                if lent[i] {
                    seen.push(v);
                    continue;
                }
                let x = self.read_var((0, i));
                let at = self.own(x);
                let to = self.fresh(&v.t);
                self.put(at, &v.t, to);
                self.add_var(&p.name, v.key, v.t.clone(), to, None);
                seen.push(self.scopes[0].pop().unwrap());
            }
        }
        let exit = self.b.label();
        let wh = match &d.ret {
            Some(r) => Some((r, self.wh(&format!("{}: result", name)))),
            None => None,
        };
        low.extend(seen.iter().filter_map(|v| v.tok));
        for t in &low {
            self.b.to_bottom(*t);
        }
        self.rets.push(RetTo { t: ret.clone(), at: out, exit, keep: low.len(), ty: wh, seen: seen.clone(), got: Kt::Never, key: 0, lam: false });
        self.views.extend(ref_lets(body, &self.moves));
        let end = self.b.label();
        self.open_scope();
        self.stmts(body);
        if self.b.open {
            // Unit bez sprawdzania typu.
            self.rets[0].ty = None;
            self.rets[0].exit = end;
            self.return_(Val::unit());
        }
        self.close_scope();
        let ps = std::mem::take(&mut self.scopes);
        for v in ps[0].iter().rev() {
            if let Some(t) = v.tok {
                self.b.let_go(t);
            }
        }
        self.b.start(exit);
        if let Some(r) = &d.ret {
            if self.b.open && !self.trusted(r, &ret) {
                self.scopes = vec![seen.clone()];
                self.check_at(r, &ret, out, wh.unwrap().1);
            }
        }
        self.b.jmp(end);
        self.b.start(end);
        self.scopes = vec![];
        self.b.drop_down_to(0, &|_| false);
        let r = match out { At::F(r) | At::I(Opnd::R(r)) => Some(r), _ => None };
        self.b.ret(r);
        self.b.forget_to(0);
    }
    // Sprawdza wartość, która leży w `at` i do nikogo innego nie należy.
    pub fn check_at(&mut self, ty: &TypeExpr, t: &Kt, at: At, wh: u32) {
        let ok = self.b.label();
        self.quick(ty, t, at, ok);
        if self.b.open {
            let v = self.owned(t.clone(), at);
            let v = self.conform(v, ty, wh, t);
            let own = self.own(v);
            self.put(own, t, at);
            self.b.jmp(ok);
        }
        self.b.start(ok);
    }
    // Sprawdza parametr. Sprawdzenie może zamienić Int na Money albo Float.
    fn check_var(&mut self, ty: &TypeExpr, var: &Var, wh: u32) -> Option<u32> {
        let t = var.t.clone();
        // Pożyczony parametr: nowa wartość potrzebuje własnego miejsca.
        let mine = if var.tok.is_none() && !t.scalar() {
            let at = self.fresh(&t);
            self.zero(at, &t);
            let r = self.rep(&t);
            Some((at, self.b.hold(Low::held(at), r)))
        } else {
            None
        };
        let ok = self.b.label();
        self.quick(ty, &t, var.at, ok);
        if self.b.open {
            let v = Val::new(t.clone(), var.at);
            let v = self.conform(v, ty, wh, &t);
            let own = self.own(v);
            match (mine, var.at) {
                (Some((m, _)), At::M(Mem { base: Base::Reg(p), .. })) => {
                    self.put(own, &t, m);
                    let At::M(m) = m else { unreachable!() };
                    self.b.ins(Ins::Addr(p, m));
                }
                (Some((m, _)), at) => {
                    self.put(own, &t, m);
                    self.put(m, &t, at);
                }
                (None, at) => {
                    if var.tok.is_some() {
                        let r = self.rep(&t);
                        self.b.drop_what(Low::held(at), r);
                    }
                    self.put(own, &t, at);
                }
            }
            self.b.jmp(ok);
        }
        self.b.start(ok);
        mine.map(|m| m.1)
    }
}
