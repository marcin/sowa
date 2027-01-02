// Rachunki do dowodów (prove.rs) i do porównywania warunków (solver.rs): ułamki, wielomiany, formuły
// i szukanie sprzeczności. Odpowiedź „sprzeczne” jest pewna. Odpowiedź przecząca pada też wtedy, gdy
// zadanie jest za duże albo liczby nie mieszczą się w i128.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};
use std::ops::Range;

// ---------- ułamki ----------

// Licznik i dodatni mianownik, skrócone. Działania zwracają None, gdy wynik nie mieści się w i128.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rat(pub i128, pub i128);

pub fn gcd(a: i128, b: i128) -> i128 {
    let (mut a, mut b) = (a.abs(), b.abs());
    while b != 0 {
        // Dzielenie liczb 64-bitowych jest dużo szybsze, a prawie wszystkie się w nich mieszczą.
        if let (Ok(mut x), Ok(mut y)) = (u64::try_from(a), u64::try_from(b)) {
            while y != 0 {
                (x, y) = (y, x % y);
            }
            return x as i128;
        }
        (a, b) = (b, a % b);
    }
    a
}

pub fn ceil_div(a: i128, b: i128) -> i128 {
    -(-a).div_euclid(b)
}

pub fn floor_div(a: i128, b: i128) -> i128 {
    a.div_euclid(b)
}

impl Rat {
    pub const ZERO: Rat = Rat(0, 1);
    pub const ONE: Rat = Rat(1, 1);

    pub fn int(n: i128) -> Rat {
        Rat(n, 1)
    }
    pub fn new(n: i128, d: i128) -> Option<Rat> {
        if d == 0 || n == i128::MIN || d == i128::MIN {
            return None;
        }
        if d == 1 {
            return Some(Rat(n, 1));
        }
        let g = gcd(n, d);
        Some(Rat(d.signum() * n / g, d.abs() / g))
    }
    // 10^-places
    pub fn unit(places: u32) -> Option<Rat> {
        Some(Rat(1, 10i128.checked_pow(places)?))
    }
    pub fn add(self, o: Rat) -> Option<Rat> {
        Rat::new(self.0.checked_mul(o.1)?.checked_add(o.0.checked_mul(self.1)?)?, self.1.checked_mul(o.1)?)
    }
    pub fn mul(self, o: Rat) -> Option<Rat> {
        // Najpierw skracanie na krzyż, żeby liczby pośrednie były małe.
        let (a, b) = (Rat::new(self.0, o.1)?, Rat::new(o.0, self.1)?);
        Rat::new(a.0.checked_mul(b.0)?, a.1.checked_mul(b.1)?)
    }
    pub fn neg(self) -> Rat {
        Rat(-self.0, self.1)
    }
    pub fn inv(self) -> Option<Rat> {
        Rat::new(self.1, self.0)
    }
    pub fn is_zero(self) -> bool {
        self.0 == 0
    }
    // Kwota zapisana w kodzie. Program bierze z niej 20 miejsc po przecinku, a za dużej nie ma wcale.
    pub fn dec(s: &str) -> Option<Rat> {
        let (i, f) = s.split_once('.').unwrap_or((s, ""));
        let one = 10i128.pow(20);
        let i: i128 = i.parse().ok().filter(|i| *i < i128::MAX / one)?;
        Rat::new(i * one + format!("{:0<20.20}", f).parse::<i128>().ok()?, one)
    }
    // Ile cyfr po przecinku ma zapis dziesiętny. None, gdy się nie kończy, np. 1/3.
    pub fn places(self) -> Option<u32> {
        let (mut d, mut twos, mut fives) = (self.1, 0, 0);
        while d % 2 == 0 {
            (d, twos) = (d / 2, twos + 1);
        }
        while d % 5 == 0 {
            (d, fives) = (d / 5, fives + 1);
        }
        (d == 1).then_some(twos.max(fives))
    }
}

// ---------- wielomiany ----------

pub type Var = u32;
// Iloczyn zmiennych: numery rosnąco, z powtórzeniami. Pusty to jeden.
pub type Mono = Vec<Var>;

// Zmienna o najwyżej tylu miejscach po przecinku to dla solvera liczba całkowita razy potęga 10.
// O zmiennej dokładniejszej solver myśli jak o liczbie rzeczywistej.
const GRID: u32 = 9;

// Suma współczynnik·iloczyn, bez zerowych składników, z iloczynami po kolei. Składniki są zwykle najwyżej
// trzy, więc lista jest tańsza niż BTreeMap.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Poly(Vec<(Mono, Rat)>);

fn times(a: &[Var], b: &[Var]) -> Mono {
    let mut m = [a, b].concat();
    m.sort_unstable();
    m
}

fn divides(a: &[Var], b: &[Var]) -> bool {
    let mut it = b.iter();
    a.iter().all(|x| it.any(|y| x == y))
}

impl Poly {
    pub fn konst(r: Rat) -> Poly {
        Poly(if r.is_zero() { vec![] } else { vec![(vec![], r)] })
    }
    pub fn int(n: i128) -> Poly {
        Poly::konst(Rat::int(n))
    }
    pub fn var(v: Var) -> Poly {
        Poly(vec![(vec![v], Rat::ONE)])
    }
    fn find(&self, m: &[Var]) -> Result<usize, usize> {
        self.0.binary_search_by(|t| t.0[..].cmp(m))
    }
    fn get(&self, m: &[Var]) -> Option<Rat> {
        self.find(m).ok().map(|i| self.0[i].1)
    }
    // Składnik o tym współczynniku zamiast tego, który stał przy tym iloczynie.
    fn set(&mut self, m: Mono, r: Rat) {
        match self.find(&m) {
            Ok(i) => self.0[i].1 = r,
            Err(i) => self.0.insert(i, (m, r)),
        }
    }
    fn monos(&self) -> impl Iterator<Item = &Mono> {
        self.0.iter().map(|t| &t.0)
    }
    fn put(&mut self, m: &[Var], r: Rat) -> Option<()> {
        match self.find(m) {
            Ok(i) => {
                let sum = self.0[i].1.add(r)?;
                if sum.is_zero() {
                    self.0.remove(i);
                } else {
                    self.0[i].1 = sum;
                }
            }
            Err(i) if !r.is_zero() => self.0.insert(i, (m.to_vec(), r)),
            Err(_) => {}
        }
        Some(())
    }
    pub fn add(&self, o: &Poly) -> Option<Poly> {
        let mut out = self.clone();
        for (m, r) in &o.0 {
            out.put(m, *r)?;
        }
        Some(out)
    }
    pub fn sub(&self, o: &Poly) -> Option<Poly> {
        self.add(&o.neg())
    }
    pub fn mul(&self, o: &Poly) -> Option<Poly> {
        let mut out = Poly::default();
        for (m, r) in &self.0 {
            for (n, s) in &o.0 {
                out.put(&times(m, n), r.mul(*s)?)?;
            }
        }
        Some(out)
    }
    pub fn scale(&self, r: Rat) -> Option<Poly> {
        self.mul(&Poly::konst(r))
    }
    pub fn neg(&self) -> Poly {
        Poly(self.0.iter().map(|(m, r)| (m.clone(), r.neg())).collect())
    }
    pub fn as_const(&self) -> Option<Rat> {
        match self.0.len() {
            0 => Some(Rat::ZERO),
            1 => self.get(&[]),
            _ => None,
        }
    }
    pub fn vars(&self) -> BTreeSet<Var> {
        self.monos().flatten().copied().collect()
    }
    // Wartość po podstawieniu liczb za zmienne.
    pub fn value(&self, at: &dyn Fn(Var) -> Option<Rat>) -> Option<Rat> {
        self.0.iter().try_fold(Rat::ZERO, |sum, (m, r)| sum.add(m.iter().try_fold(*r, |x, v| x.mul(at(*v)?))?))
    }
    // Podstawia q za zmienną v.
    fn replace(&self, v: Var, q: &Poly) -> Option<Poly> {
        if !self.monos().any(|m| m.contains(&v)) {
            return Some(self.clone());
        }
        let mut out = Poly::default();
        for (m, r) in &self.0 {
            let rest: Mono = m.iter().filter(|x| **x != v).copied().collect();
            let mut t = Poly(vec![(rest.clone(), *r)]);
            for _ in rest.len()..m.len() {
                t = t.mul(q)?;
            }
            out = out.add(&t)?;
        }
        Some(out)
    }
    // Jednoznaczny zapis, używany w kluczach.
    pub fn key(&self) -> String {
        if self.0.is_empty() {
            return "0".into();
        }
        let one = |(m, r): &(Mono, Rat)| {
            let c = if r.1 == 1 { r.0.to_string() } else { format!("{}/{}", r.0, r.1) };
            let vs: Vec<String> = m.iter().map(|v| format!("v{}", v)).collect();
            match (vs.is_empty(), *r == Rat::ONE) {
                (true, _) => c,
                (_, true) => vs.join("*"),
                _ => format!("{}*{}", c, vs.join("*")),
            }
        };
        self.0.iter().map(one).collect::<Vec<_>>().join(" + ")
    }
}

// ---------- formuły ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rel {
    Le,
    Lt,
    Eq,
    Ne,
}

#[derive(Debug, Clone, PartialEq)]
pub enum F {
    True,
    False,
    // wielomian rel 0
    Cmp(Poly, Rel),
    // klucz ma tę wartość: wariant albo tekst; false znaczy, że nie ma
    Is(String, String, bool),
    // zdanie, którego treści solver nie zna
    Opaque(String, bool),
    And(Vec<F>),
    Or(Vec<F>),
}

// To, o czym mówi formuła: skrót numeru zmiennej albo klucza. Dwa klucze o tym samym skrócie niczego nie psują:
// pytanie dostanie tylko fakt, którego nie potrzebuje.
type Symbol = u64;
// Skrót jest już wymieszany, więc zbiór nie liczy go drugi raz.
#[derive(Default)]
struct Mixed(u64);
impl Hasher for Mixed {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, _: &[u8]) {
        unreachable!("tylko u64")
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = n;
    }
}
type Symbols = HashSet<Symbol, BuildHasherDefault<Mixed>>;

fn mix(h: u64, word: u64) -> u64 {
    (h.rotate_left(5) ^ word).wrapping_mul(0x517c_c1b7_2722_0a95)
}

fn symbol(key: &str) -> Symbol {
    key.as_bytes().chunks(8).fold(key.len() as u64, |h, c| {
        let mut word = [0; 8];
        word[..c.len()].copy_from_slice(c);
        mix(h, u64::from_le_bytes(word))
    })
}

impl F {
    pub fn cmp(p: Poly, rel: Rel) -> F {
        match p.as_const() {
            Some(c) => F::from(match rel {
                Rel::Le => c.0 <= 0,
                Rel::Lt => c.0 < 0,
                Rel::Eq => c.0 == 0,
                Rel::Ne => c.0 != 0,
            }),
            None => F::Cmp(p, rel),
        }
    }
    pub fn and(fs: Vec<F>) -> F {
        let mut out: Vec<F> = vec![];
        for f in fs {
            match f {
                F::True => {}
                F::False => return F::False,
                F::And(v) => out.extend(v),
                f => out.push(f),
            }
        }
        match out.len() {
            0 => F::True,
            1 => out.remove(0),
            _ => F::And(out),
        }
    }
    pub fn or(fs: Vec<F>) -> F {
        F::and(fs.into_iter().map(F::not).collect()).not()
    }
    pub fn not(self) -> F {
        match self {
            F::True => F::False,
            F::False => F::True,
            F::Cmp(p, Rel::Le) => F::Cmp(p.neg(), Rel::Lt),
            F::Cmp(p, Rel::Lt) => F::Cmp(p.neg(), Rel::Le),
            F::Cmp(p, Rel::Eq) => F::Cmp(p, Rel::Ne),
            F::Cmp(p, Rel::Ne) => F::Cmp(p, Rel::Eq),
            F::Is(k, v, pos) => F::Is(k, v, !pos),
            F::Opaque(k, pos) => F::Opaque(k, !pos),
            F::And(v) => F::Or(v.into_iter().map(F::not).collect()),
            F::Or(v) => F::And(v.into_iter().map(F::not).collect()),
        }
    }
    // Zmienne i klucze, o których mówi formuła.
    fn symbols(&self, out: &mut impl Extend<Symbol>) {
        match self {
            F::True | F::False => {}
            F::Cmp(p, _) => out.extend(p.monos().flatten().map(|v| mix(0, *v as u64 + 1))),
            F::Is(k, ..) | F::Opaque(k, _) => out.extend([symbol(k)]),
            F::And(v) | F::Or(v) => v.iter().for_each(|f| f.symbols(out)),
        }
    }
}

impl From<bool> for F {
    fn from(b: bool) -> F {
        if b {
            F::True
        } else {
            F::False
        }
    }
}

// ---------- układy nierówności ----------

// Σ a·x + c <= 0, a gdy strict, to < 0. Numery zmiennych rosną.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub a: Vec<(u32, i128)>,
    pub c: i128,
    pub strict: bool,
}

impl Row {
    fn coef(&self, v: u32) -> i128 {
        self.a.binary_search_by_key(&v, |x| x.0).map_or(0, |i| self.a[i].1)
    }
    // Dzieli przez NWD współczynników. Na samych liczbach całkowitych Σ < 0 to Σ + 1 <= 0,
    // a stałą można po dzieleniu zaokrąglić w górę: zbiór rozwiązań się nie zmienia.
    pub fn tighten(mut self, real: &[bool]) -> Option<Row> {
        let g = self.a.iter().fold(0, |g, x| gcd(g, x.1));
        if g == 0 {
            return Some(self);
        }
        if self.a.iter().any(|x| real[x.0 as usize]) {
            let g = gcd(g, self.c);
            self.a.iter_mut().for_each(|x| x.1 /= g);
            self.c /= g;
            return Some(self);
        }
        if self.strict {
            self = Row { c: self.c.checked_add(1)?, strict: false, ..self };
        }
        self.a.iter_mut().for_each(|x| x.1 /= g);
        self.c = ceil_div(self.c, g);
        Some(self)
    }
    // Suma obu wierszy z dodatnimi mnożnikami, w której v się skraca. W self stoi przy nim liczba dodatnia.
    fn combine(&self, o: &Row, v: u32, real: &[bool]) -> Option<Row> {
        let (x, y) = (self.coef(v), -o.coef(v));
        let g = gcd(x, y);
        let (x, y) = (x / g, y / g);
        let mut a = Vec::with_capacity(self.a.len() + o.a.len());
        let (mut i, mut j) = (0, 0);
        while i < self.a.len() || j < o.a.len() {
            let p = self.a.get(i).map_or(u32::MAX, |t| t.0);
            let q = o.a.get(j).map_or(u32::MAX, |t| t.0);
            let k = p.min(q);
            let mut s = 0i128;
            if p == k {
                s = self.a[i].1.checked_mul(y)?;
                i += 1;
            }
            if q == k {
                s = s.checked_add(o.a[j].1.checked_mul(x)?)?;
                j += 1;
            }
            if s != 0 {
                a.push((k, s));
            }
        }
        let c = self.c.checked_mul(y)?.checked_add(o.c.checked_mul(x)?)?;
        Row { a, c, strict: self.strict || o.strict }.tighten(real)
    }
}

pub enum Fm {
    Unsat,
    // Wartości zmiennych; pusty, gdy są wśród nich rzeczywiste.
    Sat(Vec<i128>),
    GiveUp,
}

// Zbiór wierszy: z wierszy o tych samych współczynnikach zostaje najostrzejszy.
struct Rows(BTreeMap<Vec<(u32, i128)>, (i128, bool)>);

impl Rows {
    // false: wiersz jest sprzeczny sam albo z wierszem przeciwnym.
    fn push(&mut self, r: Row) -> bool {
        if r.a.is_empty() {
            return r.c < 0 || r.c == 0 && !r.strict;
        }
        let opp: Vec<(u32, i128)> = r.a.iter().map(|x| (x.0, -x.1)).collect();
        if let Some((c, s)) = self.0.get(&opp) {
            match c.checked_add(r.c) {
                Some(sum) if sum > 0 || sum == 0 && (*s || r.strict) => return false,
                _ => {}
            }
        }
        let e = self.0.entry(r.a).or_insert((r.c, r.strict));
        *e = (*e).max((r.c, r.strict));
        true
    }
    fn list(&self) -> Vec<Row> {
        self.0.iter().map(|(a, (c, strict))| Row { a: a.clone(), c: *c, strict: *strict }).collect()
    }
}

const MAX_ROWS: usize = 4000;

// Eliminacja Fouriera-Motzkina. Zmienne znikają w kolejności `order`, a bez niej najpierw rzeczywiste,
// a potem zawsze ta, po której zostaje najmniej wierszy. Każda kombinacja dwóch wierszy zużywa `work`.
// Wiersz, który nie mieści się w i128, przepada: przez to może nie być odpowiedzi Unsat, ale nie pojawi się fałszywa.
pub fn fm(rows: Vec<Row>, real: &[bool], order: Option<&[u32]>, work: &mut u64) -> Fm {
    let mut cur = Rows(BTreeMap::new());
    for r in rows {
        if !r.tighten(real).is_none_or(|r| cur.push(r)) {
            return Fm::Unsat;
        }
    }
    let mut stages: Vec<(u32, Vec<Row>)> = vec![];
    let mut left: Vec<u32> = order.map_or_else(|| (0..real.len() as u32).collect(), |o| o.to_vec());
    while !left.is_empty() {
        let all = cur.list();
        let mut i = 0;
        if order.is_none() {
            let cost = |v: u32| {
                let n = |pos: bool| all.iter().filter(|r| r.coef(v) != 0 && (r.coef(v) > 0) == pos).count() as i64;
                let (p, q) = (n(true), n(false));
                (!real[v as usize], p * q - p - q)
            };
            i = (0..left.len()).min_by_key(|i| cost(left[*i])).unwrap();
        }
        let v = left.remove(i);
        let (mut pos, mut neg) = (vec![], vec![]);
        let mut next = Rows(BTreeMap::new());
        for r in &all {
            match r.coef(v) {
                0 => {
                    next.0.insert(r.a.clone(), (r.c, r.strict));
                }
                a if a > 0 => pos.push(r),
                _ => neg.push(r),
            }
        }
        for p in &pos {
            for n in &neg {
                if *work == 0 || next.0.len() > MAX_ROWS {
                    return Fm::GiveUp;
                }
                *work -= 1;
                if !p.combine(n, v, real).is_none_or(|r| next.push(r)) {
                    return Fm::Unsat;
                }
            }
        }
        cur = next;
        stages.push((v, all));
    }
    if real.iter().any(|r| *r) {
        return Fm::Sat(vec![]);
    }
    model(&stages, real.len()).map_or(Fm::GiveUp, Fm::Sat)
}

// Od ostatniej zmiennej: przedział z wierszy etapu, na którym ją eliminowano, i wartość najbliższa zera,
// czyli zwykle granica, którą nowy warunek przesunął.
fn model(stages: &[(u32, Vec<Row>)], n: usize) -> Option<Vec<i128>> {
    let mut out = vec![0i128; n];
    for (v, rows) in stages.iter().rev() {
        let (mut lo, mut hi): (Option<i128>, Option<i128>) = (None, None);
        for r in rows {
            let a = r.coef(*v);
            if a == 0 {
                continue;
            }
            let mut rest = r.c;
            for (k, b) in &r.a {
                if k != v {
                    rest = rest.checked_add(b.checked_mul(out[*k as usize])?)?;
                }
            }
            // a·v + rest <= 0
            if a > 0 {
                let h = floor_div(-rest, a);
                hi = Some(hi.map_or(h, |x| x.min(h)));
            } else {
                let l = ceil_div(rest, -a);
                lo = Some(lo.map_or(l, |x| x.max(l)));
            }
        }
        if matches!((lo, hi), (Some(l), Some(h)) if l > h) {
            return None;
        }
        out[*v as usize] = match (lo, hi) {
            (Some(l), _) if l > 0 => l,
            (_, Some(h)) if h < 0 => h,
            _ => 0,
        };
    }
    Some(out)
}

// ---------- szukanie sprzeczności ----------

// Zmienne jednego dowodu i wspólny zapas pracy.
pub struct World {
    // Ile miejsc po przecinku może mieć zmienna.
    places: Vec<u32>,
    names: Vec<String>,
    ids: HashMap<String, Var>,
    // Wszystkie wartości klucza z F::Is, gdy jest ich skończenie wiele.
    domains: HashMap<String, Vec<String>>,
    // Zapas liczony w krokach, a nie w czasie: wynik nie może zależeć od szybkości komputera.
    pub work: u64,
}

// Nierówność p <= 0, a gdy strict, to p < 0.
pub type Le = (Poly, bool);
// Najwięcej iloczynów nierówności w jednym zadaniu.
const MAX_PRODUCTS: usize = 400;

impl World {
    pub fn new(work: u64) -> World {
        World {
            places: vec![],
            names: vec![],
            ids: HashMap::new(),
            domains: HashMap::new(),
            work,
        }
    }

    // Zmienna o tym kluczu. Liczba miejsc liczy się tylko przy pierwszym użyciu klucza.
    pub fn var(&mut self, key: &str, places: u32) -> Var {
        if let Some(v) = self.ids.get(key) {
            return *v;
        }
        let v = self.places.len() as Var;
        self.places.push(places);
        self.names.push(key.to_string());
        self.ids.insert(key.to_string(), v);
        v
    }

    pub fn name(&self, v: Var) -> &str {
        &self.names[v as usize]
    }

    pub fn places_of(&self, v: Var) -> u32 {
        self.places[v as usize]
    }

    pub fn domain(&mut self, key: &str, values: impl FnOnce() -> Vec<String>) {
        if !self.domains.contains_key(key) {
            self.domains.insert(key.to_string(), values());
        }
    }

    pub fn domain_of(&self, key: &str) -> Option<&Vec<String>> {
        self.domains.get(key)
    }

    // Ile cyfr po przecinku może mieć wartość wielomianu; None, gdy nieskończenie wiele.
    pub fn places(&self, p: &Poly) -> Option<u32> {
        let one = |(m, r): &(Mono, Rat)| Some(r.places()? + m.iter().map(|v| self.places[*v as usize]).sum::<u32>());
        p.0.iter().map(one).try_fold(0, |a, x| Some(a.max(x?)))
    }

    pub fn is_real(&self, m: &Mono) -> bool {
        m.iter().any(|v| self.places[*v as usize] > GRID)
    }

    // Czy z faktów wynika cel. Fakty, które nie mają z nim nic wspólnego, są pomijane.
    pub fn proves(&mut self, facts: &[F], goal: &F) -> bool {
        match goal {
            F::True => true,
            F::False => self.unsat(facts),
            F::And(v) => v.iter().all(|g| self.proves(facts, g)),
            _ => {
                let not = goal.clone().not();
                let mut known = Symbols::default();
                not.symbols(&mut known);
                // Symbole wszystkich faktów po kolei, a przy fakcie miejsce, w którym stoją jego własne.
                let mut all = vec![];
                let mut rest: Vec<(&F, Range<usize>)> = facts
                    .iter()
                    .map(|f| {
                        let n = all.len();
                        f.symbols(&mut all);
                        (f, n..all.len())
                    })
                    .collect();
                let mut used = vec![&not];
                loop {
                    let n = rest.len();
                    rest.retain(|(f, s)| {
                        let own = &all[s.clone()];
                        let near = own.is_empty() || own.iter().any(|x| known.contains(x));
                        if near {
                            known.extend(own);
                            used.push(f);
                        }
                        !near
                    });
                    if rest.len() == n {
                        break;
                    }
                }
                self.unsat(used)
            }
        }
    }

    pub fn unsat<'f>(&mut self, fs: impl IntoIterator<Item = &'f F>) -> bool {
        let (mut lits, mut ors) = (vec![], vec![]);
        for f in fs {
            if !split(f.clone(), &mut lits, &mut ors) {
                return true;
            }
        }
        self.search(lits, ors)
    }

    // Zdania proste i alternatywy: jeśli same zdania nie są sprzeczne, rozpatruje człony najkrótszej alternatywy.
    fn search(&mut self, mut lits: Vec<F>, mut ors: Vec<Vec<F>>) -> bool {
        loop {
            let Some(known) = Known::of(&lits, self) else { return true };
            let (mut rest, mut unit) = (vec![], vec![]);
            for mut o in std::mem::take(&mut ors) {
                if o.iter().any(|f| known.truth(f) == Some(true)) {
                    continue;
                }
                o.retain(|f| known.truth(f) != Some(false));
                match o.len() {
                    0 => return true,
                    1 => unit.push(o.remove(0)),
                    _ => rest.push(o),
                }
            }
            ors = rest;
            if unit.is_empty() {
                break;
            }
            for f in unit {
                if !split(f, &mut lits, &mut ors) {
                    return true;
                }
            }
        }
        self.work = self.work.saturating_sub(20);
        if self.arith(&lits) {
            return true;
        }
        let Some(i) = (0..ors.len()).min_by_key(|i| ors[*i].len()) else { return false };
        let o = ors.remove(i);
        o.into_iter().all(|f| {
            let (mut l, mut os) = (lits.clone(), ors.clone());
            self.work > 0 && (!split(f, &mut l, &mut os) || self.search(l, os))
        })
    }

    fn arith(&mut self, lits: &[F]) -> bool {
        let (mut eqs, mut les, mut nes): (Vec<Poly>, Vec<Le>, Vec<Poly>) = (vec![], vec![], vec![]);
        for f in lits {
            match f {
                F::Cmp(p, Rel::Eq) => eqs.push(p.clone()),
                F::Cmp(p, Rel::Ne) => nes.push(p.clone()),
                F::Cmp(p, r) => les.push((p.clone(), *r == Rel::Lt)),
                _ => {}
            }
        }
        // Równość podstawia się za jedną ze zmiennych. Gdy żadna się nie nadaje, zostają dwie nierówności.
        while let Some(e) = eqs.pop() {
            if let Some(c) = e.as_const() {
                if c.is_zero() {
                    continue;
                }
                return true;
            }
            if self.rootless(&e) {
                return true;
            }
            let put = |(v, q): (Var, Poly)| {
                let all = |ps: &[Poly]| ps.iter().map(|p| p.replace(v, &q)).collect::<Option<Vec<_>>>();
                let les = les.iter().map(|(p, s)| Some((p.replace(v, &q)?, *s))).collect::<Option<Vec<_>>>();
                Some((all(&eqs)?, les?, all(&nes)?))
            };
            match self.solve(&e).and_then(put) {
                Some(next) => (eqs, les, nes) = next,
                None => les.extend([(e.neg(), false), (e, false)]),
            }
        }
        if nes.contains(&Poly::default()) {
            return true;
        }
        nes.retain(|p| p.as_const().is_none());
        if nes.is_empty() {
            return self.linear(&les);
        }
        nes.into_iter().any(|p| {
            [p.neg(), p].into_iter().all(|side| {
                les.push((side, true));
                let bad = self.linear(&les);
                les.pop();
                bad
            })
        })
    }

    // Równość bez rozwiązań w liczbach całkowitych, np. 2i = 2j + 1.
    fn rootless(&self, e: &Poly) -> bool {
        let mut monos = vec![];
        let Some(row) = self.row(&(e.clone(), false), &mut monos) else { return false };
        let g = row.a.iter().fold(0, |g, x| gcd(g, x.1));
        g != 0 && row.c % g != 0 && !monos.iter().any(|m| self.is_real(m))
    }

    // Zmienna, za którą można podstawić resztę równości `e = 0` bez utraty wiedzy, że jest na swojej siatce.
    fn solve(&self, e: &Poly) -> Option<(Var, Poly)> {
        let lone = |v: Var| e.find(&[v]).is_ok() && e.monos().filter(|m| m.contains(&v)).count() == 1;
        let vars: Vec<Var> = e.vars().into_iter().filter(|v| lone(*v)).collect();
        let real = |v: &&Var| self.places[**v as usize] > GRID;
        let v = match vars.iter().find(real) {
            Some(v) => *v,
            None => {
                if e.monos().any(|m| self.is_real(m)) {
                    return None;
                }
                let mut monos = vec![];
                let row = self.row(&(e.clone(), false), &mut monos)?;
                let g = row.a.iter().fold(0, |g, x| gcd(g, x.1));
                let one = |v: &&Var| {
                    let i = monos.iter().position(|m| *m == [**v]).unwrap();
                    row.coef(i as u32).abs() == g
                };
                *vars.iter().filter(one).max_by_key(|v| self.places[**v as usize])?
            }
        };
        let mut rest = e.clone();
        let (_, c) = rest.0.remove(e.find(&[v]).ok()?);
        Some((v, rest.scale(c.inv()?.neg())?))
    }

    // Wiersz o całkowitych współczynnikach, po pomnożeniu przez wspólny mianownik. Iloczyn samych zmiennych
    // z siatki liczy się w jej jednostkach, więc jest liczbą całkowitą. Nowe iloczyny dopisuje do monos.
    fn row(&self, le: &Le, monos: &mut Vec<Mono>) -> Option<Row> {
        let mut coefs = vec![];
        let mut l = 1i128;
        for (m, r) in &le.0 .0 {
            let n = self.scale(m);
            let r = if n == 0 { *r } else { r.mul(Rat::unit(n)?)? };
            l = (l / gcd(l, r.1)).checked_mul(r.1)?;
            coefs.push((m, r));
        }
        let mut row = Row { a: vec![], c: 0, strict: le.1 };
        for (m, r) in coefs {
            let n = r.0.checked_mul(l / r.1)?;
            if m.is_empty() {
                row.c = n;
                continue;
            }
            let i = monos.iter().position(|x| x == m).unwrap_or_else(|| {
                monos.push(m.clone());
                monos.len() - 1
            });
            row.a.push((i as u32, n));
        }
        row.a.sort_unstable();
        Some(row)
    }

    // Potęga 10, przez którą mnoży się iloczyn, żeby był liczbą całkowitą.
    fn scale(&self, m: &Mono) -> u32 {
        if self.is_real(m) { 0 } else { m.iter().map(|v| self.places[*v as usize]).sum() }
    }

    // Ta sama nierówność po zaokrągleniu na siatce, np. `x > 0` dla Int to `x >= 1`. Dzięki temu iloczyny
    // nierówności mówią więcej.
    fn grid(&self, le: &Le) -> Option<Le> {
        let mut monos = vec![];
        let row = self.row(le, &mut monos)?;
        let real: Vec<bool> = monos.iter().map(|m| self.is_real(m)).collect();
        let row = row.tighten(&real)?;
        let mut p = Poly::konst(Rat::int(row.c));
        for (i, a) in &row.a {
            let m = &monos[*i as usize];
            p.set(m.clone(), Rat::int(a.checked_mul(10i128.checked_pow(self.scale(m))?)?));
        }
        Some((p, row.strict))
    }

    fn linear(&mut self, les: &[Le]) -> bool {
        let mut base: Vec<Le> = vec![];
        for le in les {
            let Some((p, strict)) = self.grid(le) else { continue };
            match p.as_const() {
                Some(c) if c.0 > 0 || c.0 == 0 && strict => return true,
                Some(_) => {}
                None if base.contains(&(p.clone(), strict)) => {}
                None => base.push((p, strict)),
            }
        }
        if self.contradict(&base) {
            return true;
        }
        let more = self.products(&base);
        if more.is_empty() {
            return false;
        }
        base.extend(more);
        self.contradict(&base)
    }

    fn contradict(&mut self, les: &[Le]) -> bool {
        let (rows, monos) = self.rows(les);
        let real: Vec<bool> = monos.iter().map(|m| self.is_real(m)).collect();
        matches!(fm(rows, &real, None, &mut self.work), Fm::Unsat)
    }

    // Wiersze i iloczyny, których numery w nich stoją. Nierówność, która nie mieści się w i128, przepada.
    pub fn rows(&self, les: &[Le]) -> (Vec<Row>, Vec<Mono>) {
        let mut monos: Vec<Mono> = vec![];
        let rows = les.iter().filter_map(|le| self.row(le, &mut monos)).collect();
        (rows, monos)
    }

    // Iloczyny nierówności: z `a <= 0` i `b <= 0` wynika `a·b >= 0`. Zostają tylko te, które mówią o iloczynach
    // występujących w zadaniu, bo inne w niczym nie pomogą.
    fn products(&mut self, base: &[Le]) -> Vec<Le> {
        let big: BTreeSet<Mono> = base.iter().flat_map(|(p, _)| p.monos()).filter(|m| m.len() > 1).cloned().collect();
        let Some(degree) = big.iter().map(|m| m.len()).max() else { return vec![] };
        let mut out: Vec<Le> = vec![];
        for v in big.iter().flatten().copied().collect::<BTreeSet<_>>() {
            if !big.iter().any(|b| divides(&[v, v], b)) {
                continue;
            }
            // Kwadrat liczby całkowitej jest nie mniejszy od niej samej, z dowolnym znakiem.
            let square = Poly(vec![(vec![v, v], Rat::int(-1))]);
            let g = self.places[v as usize];
            if g > GRID {
                out.push((square, false));
                continue;
            }
            for s in Rat::unit(g).into_iter().flat_map(|u| [u, u.neg()]) {
                let mut p = square.clone();
                p.set(vec![v], s);
                out.push((p, false));
            }
        }
        let mut last: Vec<Le> = base.iter().chain(&out).cloned().collect();
        for _ in 1..degree {
            let mut next: Vec<Le> = vec![];
            for (p, s) in &last {
                for (q, z) in base {
                    if self.work == 0 || out.len() + next.len() > MAX_PRODUCTS {
                        return out;
                    }
                    self.work -= 1;
                    let Some(r) = p.mul(q) else { continue };
                    let useful = |m: &Mono| m.len() < 2 || big.iter().any(|b| divides(m, b));
                    if !r.monos().any(|m| m.len() > 1) || !r.monos().all(useful) {
                        continue;
                    }
                    let Some(le) = self.grid(&(r.neg(), *s && *z)) else { continue };
                    if !next.contains(&le) && !out.contains(&le) {
                        next.push(le);
                    }
                }
            }
            out.extend(next.iter().cloned());
            last = next;
        }
        out
    }
}

// Rozkłada formułę na zdania proste i alternatywy. false: formuła jest fałszywa.
fn split(f: F, lits: &mut Vec<F>, ors: &mut Vec<Vec<F>>) -> bool {
    match f {
        F::True => true,
        F::False => false,
        F::And(v) => v.into_iter().all(|f| split(f, lits, ors)),
        F::Or(v) => {
            ors.push(v);
            true
        }
        f => {
            if !lits.contains(&f) {
                lits.push(f);
            }
            true
        }
    }
}

// Co wiadomo o kluczach z prostych zdań.
pub struct Known<'a> {
    // wartość, jeśli znana, i wartości wykluczone
    pub is: BTreeMap<&'a str, (Option<&'a str>, Vec<&'a str>)>,
    opaque: HashMap<&'a str, bool>,
    lits: &'a [F],
}

impl<'a> Known<'a> {
    // None: zdania są sprzeczne.
    pub fn of(lits: &'a [F], w: &'a World) -> Option<Known<'a>> {
        let mut k = Known {
            is: BTreeMap::new(),
            opaque: HashMap::new(),
            lits,
        };
        for f in lits {
            match f {
                F::False => return None,
                F::Is(t, v, true) => {
                    let e = k.is.entry(t).or_default();
                    if e.0.is_some_and(|w| w != v) {
                        return None;
                    }
                    e.0 = Some(v);
                }
                F::Is(t, v, false) => k.is.entry(t).or_default().1.push(v),
                F::Opaque(t, pos) if *k.opaque.entry(t).or_insert(*pos) != *pos => return None,
                _ => {}
            }
        }
        for (t, (val, not)) in k.is.iter_mut() {
            if let Some(d) = w.domains.get(*t) {
                let left: Vec<&String> = d.iter().filter(|v| !not.contains(&v.as_str())).collect();
                match (&val, left.as_slice()) {
                    (_, []) => return None,
                    (Some(v), _) if !left.iter().any(|x| x == v) => return None,
                    (None, [one]) => *val = Some(one),
                    _ => {}
                }
            }
            if val.is_some_and(|v| not.contains(&v)) {
                return None;
            }
        }
        Some(k)
    }

    fn truth(&self, f: &F) -> Option<bool> {
        match f {
            F::True => Some(true),
            F::False => Some(false),
            F::Is(t, v, pos) => {
                let (val, not) = self.is.get(t.as_str())?;
                match val {
                    Some(w) => Some((w == v) == *pos),
                    None => not.contains(&v.as_str()).then_some(!pos),
                }
            }
            F::Opaque(t, pos) => self.opaque.get(t.as_str()).map(|p| p == pos),
            F::Cmp(..) => {
                if self.lits.contains(f) {
                    Some(true)
                } else {
                    self.lits.contains(&f.clone().not()).then_some(false)
                }
            }
            F::And(v) => {
                let all: Vec<Option<bool>> = v.iter().map(|f| self.truth(f)).collect();
                if all.contains(&Some(false)) {
                    Some(false)
                } else {
                    all.iter().all(|t| *t == Some(true)).then_some(true)
                }
            }
            F::Or(v) => {
                let all: Vec<Option<bool>> = v.iter().map(|f| self.truth(f)).collect();
                if all.contains(&Some(true)) {
                    Some(true)
                } else {
                    all.iter().all(|t| *t == Some(false)).then_some(false)
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: u64 = 200_000;

    fn p(w: &mut World, s: &str) -> Poly {
        // Zapis do testów: składniki po spacji, np. "3*x*y -2*x 5". Litery i, j, n: Int; g, h: grosze; reszta: dowolna kwota.
        let mut out = Poly::default();
        for t in s.split_whitespace() {
            let (sign, t) = t.strip_prefix('-').map_or((1, t), |t| (-1, t));
            let mut one = Poly::int(sign);
            for f in t.split('*') {
                let q = match Rat::dec(f) {
                    Some(r) => Poly::konst(r),
                    None => Poly::var(w.var(f, if "ijn".contains(f) { 0 } else if "gh".contains(f) { 2 } else { 20 })),
                };
                one = one.mul(&q).unwrap();
            }
            out = out.add(&one).unwrap();
        }
        out
    }

    // "x -1 >= 0", kilka zdań po przecinku.
    fn fs(w: &mut World, s: &str) -> Vec<F> {
        let one = |t: &str| {
            let (l, op) = t.trim().strip_suffix(" 0").unwrap().rsplit_once(' ').unwrap();
            let q = p(w, l);
            match op {
                "<=" => F::cmp(q, Rel::Le),
                "<" => F::cmp(q, Rel::Lt),
                ">=" => F::cmp(q.neg(), Rel::Le),
                ">" => F::cmp(q.neg(), Rel::Lt),
                "==" => F::cmp(q, Rel::Eq),
                _ => F::cmp(q, Rel::Ne),
            }
        };
        s.split(',').map(one).collect()
    }

    fn proves(facts: &str, goal: &str) -> bool {
        let mut w = World::new(WORK);
        let facts = if facts.is_empty() { vec![] } else { fs(&mut w, facts) };
        let goal = F::and(fs(&mut w, goal));
        w.proves(&facts, &goal)
    }

    #[test]
    fn linear() {
        assert!(proves("x -1 >= 0, y -2 >= 0", "x y -3 >= 0"));
        assert!(!proves("x -1 >= 0, y -2 >= 0", "x y -3 > 0"));
        assert!(proves("i > 0", "i -1 >= 0"));
        assert!(!proves("x > 0", "x -1 >= 0"));
        assert!(proves("g > 0", "g -0.01 >= 0"));
        assert!(!proves("g > 0", "g -0.02 >= 0"));
        // 2i = 2j + 1 nie ma rozwiązania w liczbach całkowitych, a w kwotach ma.
        assert!(proves("2*i -2*j -1 == 0", "1 == 0"));
        assert!(!proves("2*x -2*y -1 == 0", "1 == 0"));
        assert!(proves("x -1 != 0, x -1 >= 0", "x -1 > 0"));
        assert!(proves("x -y == 0, y -z == 0", "x -z == 0"));
        assert!(!proves("x -y == 0", "x -z == 0"));
    }

    #[test]
    fn products() {
        // Rabat: 0 <= t <= x·i/100, więc 0 <= x - t <= x.
        let sale = "x >= 0, i >= 0, i -100 <= 0, t >= 0, t -0.01*x*i <= 0";
        assert!(proves(sale, "x -t >= 0"));
        assert!(proves(sale, "x -t -x <= 0"));
        assert!(!proves("x >= 0, i >= 0, i -101 <= 0, t >= 0, t -0.01*x*i <= 0", "x -t >= 0"));
        assert!(!proves("i >= 0, i -100 <= 0, t >= 0, t -0.01*x*i <= 0", "x -t >= 0"));
        // Cena razy ilość razy (100 - rabat).
        assert!(proves("x >= 0, n > 0, i >= 0, i -100 <= 0", "100*x*n -1*x*n*i >= 0"));
        assert!(proves("x >= 0, n > 0", "x*n -1*x >= 0"));
        assert!(!proves("x >= 0, n >= 0", "x*n -1*x >= 0"));
        // Kwadraty.
        assert!(proves("", "x*x >= 0"));
        assert!(proves("", "i*i -1*i >= 0"));
        assert!(!proves("", "x*x -1*x >= 0"));
        assert!(proves("x -3 >= 0, y -x == 0", "x*y -9 >= 0"));
    }

    #[test]
    fn cases() {
        let mut w = World::new(WORK);
        let is = |v: &str| F::Is("s".into(), v.into(), true);
        w.domain("s", || vec!["A".into(), "B".into(), "C".into()]);
        let all = F::or(vec![is("A"), is("B"), is("C")]);
        assert!(w.proves(&[], &all));
        assert!(!w.proves(&[], &F::or(vec![is("A"), is("B")])));
        assert!(w.proves(&[is("C").not()], &F::or(vec![is("A"), is("B")])));
        // Fakt pod warunkiem działa dopiero, gdy warunek zachodzi.
        let pos = fs(&mut w, "x > 0").remove(0);
        let when = F::or(vec![is("A").not(), pos.clone()]);
        assert!(!w.proves(&[when.clone()], &pos));
        assert!(w.proves(&[when, is("B").not(), is("C").not()], &pos));
        let o = |b| F::Opaque("ok(x)".into(), b);
        assert!(w.proves(&[F::or(vec![o(false), pos.clone()]), o(true)], &pos));
    }

    #[test]
    fn overflow_proves_nothing() {
        let big = "1000000000000000000*1000000000000000000";
        assert!(!proves(&format!("{}*x -1 >= 0, {}*y -1 >= 0", big, big), "x*y -1 >= 0"));
        let mut w = World::new(WORK);
        let x = p(&mut w, &format!("{}*x", big));
        assert!(x.mul(&x).is_none());
        assert_eq!(Rat::dec("0.5").unwrap().places(), Some(1));
        assert_eq!(Rat::dec("12.034"), Rat::new(12034, 1000));
        assert_eq!(Rat::dec("7"), Some(Rat::int(7)));
        assert_eq!(Rat::dec("0.000000000000000000019"), Rat::unit(20));
        assert_eq!(Rat::dec("9999999999999999999.5"), None);
        assert_eq!(Rat::new(1, 3).unwrap().places(), None);
        assert_eq!(Rat::new(1, 8).unwrap().places(), Some(3));
    }

    fn holds(f: &F, at: &dyn Fn(Var) -> Option<Rat>) -> bool {
        match f {
            F::Cmp(p, r) => F::cmp(Poly::konst(p.value(at).unwrap()), *r) == F::True,
            F::And(v) => v.iter().all(|f| holds(f, at)),
            F::Or(v) => v.iter().any(|f| holds(f, at)),
            f => *f == F::True,
        }
    }

    // Zdania prawdziwe dla wybranych liczb (Int, grosze i dowolna kwota) nie mogą być sprzeczne.
    #[test]
    fn true_facts_are_never_contradictory() {
        let mut seed = 777u64;
        let mut rnd = |n: i128| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as i128 % n
        };
        for _ in 0..4000 {
            let mut w = World::new(WORK);
            let vs = [w.var("i", 0), w.var("g", 2), w.var("x", 20), w.var("y", 20)];
            let dens = [1, 100, 1000, 7];
            let vals: Vec<Rat> = dens.iter().map(|d| Rat::new(rnd(9 * d) - 4 * d, *d).unwrap()).collect();
            let at = |v: Var| Some(vals[v as usize]);
            let mut facts = vec![];
            for _ in 0..3 + rnd(5) {
                let mut q = Poly::konst(Rat::new(rnd(9) - 4, [1, 2, 100][rnd(3) as usize]).unwrap());
                for _ in 0..1 + rnd(3) {
                    let mut t = Poly::konst(Rat::new(rnd(7) - 3, [1, 1, 100][rnd(3) as usize]).unwrap());
                    for _ in 0..1 + rnd(3) {
                        t = t.mul(&Poly::var(vs[rnd(4) as usize])).unwrap();
                    }
                    q = q.add(&t).unwrap();
                }
                // Co drugi raz zdanie na granicy: wielomian minus jego wartość.
                if rnd(2) == 0 {
                    q = q.add(&Poly::konst(q.value(&at).unwrap().neg())).unwrap();
                }
                let f = F::cmp(q, [Rel::Le, Rel::Lt, Rel::Eq, Rel::Ne][rnd(4) as usize]);
                facts.push(if holds(&f, &at) { f } else { f.not() });
            }
            assert!(!w.unsat(&facts), "fałszywa sprzeczność dla {:?}: {:?}", vals, facts);
        }
    }

    // Losowe układy na małych liczbach całkowitych: gdy jakieś liczby spełniają wszystkie zdania,
    // solver nie może uznać ich za sprzeczne. Większość sprzecznych układów ma znaleźć.
    #[test]
    fn random_systems_have_no_false_contradictions() {
        let mut seed = 12345u64;
        let mut rnd = |n: i128| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as i128 % n
        };
        let mut all = [[0; 2]; 2];
        for k in 0..2000 {
            let degree = 1 + k as i128 % 2;
            let mut w = World::new(WORK);
            let vs = [w.var("i", 0), w.var("j", 0), w.var("n", 0)];
            let mut facts: Vec<F> = vec![];
            for v in vs {
                facts.push(F::cmp(Poly::var(v).add(&Poly::int(-3)).unwrap(), Rel::Le));
                facts.push(F::cmp(Poly::var(v).neg().add(&Poly::int(-3)).unwrap(), Rel::Le));
            }
            let mut atom = || {
                let mut q = Poly::int(rnd(9) - 4);
                for _ in 0..1 + rnd(3) {
                    let mut t = Poly::int(rnd(7) - 3);
                    for _ in 0..1 + rnd(degree) {
                        t = t.mul(&Poly::var(vs[rnd(3) as usize])).unwrap();
                    }
                    q = q.add(&t).unwrap();
                }
                F::cmp(q, [Rel::Le, Rel::Lt, Rel::Eq, Rel::Ne][rnd(4) as usize])
            };
            for _ in 0..3 {
                let f = atom();
                facts.push(f);
            }
            facts.push(F::or(vec![atom(), F::and(vec![atom(), atom()])]));
            let some = (0..343).any(|k| {
                let vals = [k % 7 - 3, k / 7 % 7 - 3, k / 49 - 3];
                let at = |v: Var| Some(Rat::int(vals[vs.iter().position(|x| *x == v).unwrap()]));
                facts.iter().all(|f| holds(f, &at))
            });
            let bad = w.unsat(&facts);
            assert!(!(some && bad), "fałszywa sprzeczność: {:?}", facts);
            if !some {
                all[k % 2][bad as usize] += 1;
            }
        }
        let [linear, products] = all;
        assert!(linear[1] > 50 * linear[0] && products[1] > 4 * products[0], "{:?}", all);
    }
}
