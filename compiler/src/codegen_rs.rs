// Generator Rusta dla `sowa build`, `sowa test --release` i `sowa run --release`: testy i program jako kod w Ruście,
// który rustc kompiluje razem z runtime.rs do jednego pliku wykonywalnego.
//
// Nazwy: zmienne v_nazwa, funkcje f_nazwa, rekordy i warianty S_Nazwa, unie U_…, sprawdzenia warunków typu k_N, typy
// i stałe bez zmiennych z otoczenia to funkcje c_N z wartością w thread_local. Błąd idzie przez `?`.
// `or` i `try` są rozwinięte w miejscu: return w bloku `or` wychodzi z najbliższej funkcji albo
// lambdy.
//
// Typy w kompilacji (Rt): Int to i64, Bool to bool, String to Str, List<String> to Strs, inne List<T> to
// Rc<Vec<T>>, rekord i wariant to struct, a unia to enum (codegen_rs/unions.rs). Reszta (Money, daty,
// uprawnienia, unie z nimi) to dynamiczne V z runtime.
// Typ zmiennej to złączenie typów wszystkich przypisanych do niej wartości. Generator liczy go
// punktem stałym: generuje ciało z podpowiedziami z poprzedniego przebiegu, aż przestaną się zmieniać.
// Warunek typu na wartości z typem w kompilacji sprawdza funkcja k_N; wartość, która raz przeszła
// sprawdzenie, nie jest sprawdzana znowu (pola rekordu, elementy listy).

use crate::ast::*;
use crate::html::{known_places, Spot};
use crate::cases::{Case, cases};
use crate::env::*;
use crate::moves::*;
use crate::project::Project;
use crate::runtime::{own_name, Hints, Regex};
use crate::toml;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write;
use std::hash::{Hash, Hasher};

pub mod js;
mod par;
mod runs;
mod steps;
mod unions;
mod views;
use unions::outer_cond;

#[derive(Clone, Copy, PartialEq)]
enum Ret {
    // return w funkcji: sprawdź typ wyniku.
    Conform,
    // return w lambdzie.
    Plain,
    // return w lambdzie z map na element tego samego typu: Some(nowy) albo None, gdy element bez zmian.
    Keep,
    // return w teście kończy test, a `try` i `or return` to niezaliczony test.
    Test,
    // return w bloku `or` w teście.
    TestThrow,
}

// Wygenerowany program: część wspólna i osobny moduł Rusta dla każdej funkcji Sowy. Po zmianie
// jednej funkcji rustc kompiluje tylko jej moduł (rust.rs).
pub struct Program {
    pub root: String,
    // Nazwa funkcji w Ruście (f_nazwa) i kod jej modułu.
    pub units: Vec<(String, String)>,
}

// Typ wartości znany w kompilacji. Never to typ elementu pustej listy.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Rt {
    Never,
    Dyn,
    Int,
    Float,
    Bool,
    Str,
    Bytes,
    List(Box<Rt>),
    // Rekord albo wariant.
    Rec(String),
    Cap(String),
    // Unia: posortowane atomy bez powtórzeń (unions.rs).
    Uni(Vec<Rt>),
}

impl Rt {
    // Wartość jako V.
    fn dynamic(&self) -> bool {
        matches!(self, Rt::Never | Rt::Dyn | Rt::Cap(_))
    }
    // Lista, której typu elementów jeszcze nie widać: `[]`.
    fn unknown(&self) -> bool {
        match self {
            Rt::List(t) => **t == Rt::Never || t.unknown(),
            _ => false,
        }
    }
    // Typ działania na wartości, której typu nie ma. Element listy `[]` nie ma go dopiero w pierwszym
    // przebiegu, więc wynik czeka na następny, zamiast na stałe zostać V.
    fn of_unknown(&self) -> Rt {
        if *self == Rt::Never { Rt::Never } else { Rt::Dyn }
    }
    fn copy(&self) -> bool {
        matches!(self, Rt::Int | Rt::Float | Rt::Bool)
    }
    // Lista napisów to w Ruście osobny typ Strs, a jej elementy są podawane przez wartość.
    fn strs(&self) -> bool {
        matches!(self, Rt::List(t) if **t == Rt::Str)
    }
    fn rs(&self) -> String {
        match self {
            Rt::Never | Rt::Dyn | Rt::Cap(_) => "V".into(),
            Rt::Int => "i64".into(),
            Rt::Float => "f64".into(),
            Rt::Bool => "bool".into(),
            Rt::Bytes => "Rc<Vec<u8>>".into(),
            Rt::Str => "Str".into(),
            Rt::List(t) if **t == Rt::Str => "Strs".into(),
            Rt::List(t) => format!("Rc<Vec<{}>>", t.rs()),
            Rt::Rec(n) => unions::rec(n),
            Rt::Uni(xs) => unions::name(xs),
        }
    }
}

fn join(a: &Rt, b: &Rt) -> Rt {
    match (a, b) {
        (Rt::Never, x) | (x, Rt::Never) => x.clone(),
        (Rt::List(x), Rt::List(y)) => Rt::List(Box::new(join(x, y))),
        _ if a == b => a.clone(),
        _ => unions::merge(a, b).unwrap_or(Rt::Dyn),
    }
}

// Kod jako f64. Int zamienia się dokładnie, bo mieści się w ±2⁵³.
fn flt(code: &str, t: &Rt) -> Option<String> {
    match t {
        Rt::Float => Some(code.to_string()),
        Rt::Int => Some(format!("({} as f64)", code)),
        _ => None,
    }
}

// Wartość typu from pasuje do to bez sprawdzania w runtime.
fn compatible(from: &Rt, to: &Rt) -> bool {
    !from.dynamic() && join(from, to) == *to
}

const EMPTY: &str = "Rc::new(Vec::<V>::new())";

fn coerce(code: String, from: &Rt, to: &Rt) -> String {
    if from == to {
        return code;
    }
    if to.dynamic() {
        return if from.dynamic() { code } else { format!("to_v({})", code) };
    }
    if let Some(c) = unions::coerce_uni(&code, from, to) {
        return c;
    }
    match (from, to) {
        (Rt::List(_), Rt::List(b)) => {
            if code == EMPTY {
                if to.strs() { "Strs::E".into() } else { "Rc::new(Vec::new())".into() }
            } else if from.strs() || to.strs() {
                format!("from_v::<{}>(to_v({}))?", to.rs(), code)
            } else {
                format!("lconv::<_, {}>({})?", b.rs(), code)
            }
        }
        (f, Rt::Bool) if f.dynamic() => format!("bool_({})?", code),
        (_, Rt::Bool) => format!("bool_(to_v({}))?", code),
        (f, t) if f.dynamic() => format!("from_v::<{}>({})?", t.rs(), code),
        (_, t) => format!("from_v::<{}>(to_v({}))?", t.rs(), code),
    }
}

fn bool_code(code: String, rt: &Rt) -> String {
    coerce(code, rt, &Rt::Bool)
}

// Klucz zmiennej, która jest referencją na element listy (Gen::sink).
const REF: usize = usize::MAX;

// `x.clone()` dla prostej ścieżki zamienia na referencję bez klonu.
fn clone_path(code: &str) -> Option<&str> {
    let p = code.strip_suffix(".clone()")?;
    let rest = match p.strip_prefix("(*") {
        Some(r) => r.replacen(')', "", 1),
        None => p.to_string(),
    };
    if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.') {
        Some(p)
    } else {
        None
    }
}
fn by_ref(code: &str) -> String {
    match clone_path(code) {
        Some(p) => format!("&{}", p),
        None => format!("&({})", code),
    }
}
// Argument dla parametru przez referencję: element listy bez klonu. Lista policzona w miejscu, `&(…)`,
// zniknęłaby przed użyciem referencji, więc z niej element się klonuje.
fn ref_arg(code: &str) -> String {
    match code.strip_prefix("at_(").and_then(|c| c.strip_suffix(")?")) {
        Some(inner) if !inner.starts_with("&(") || inner.starts_with("&(*") => format!("at_ref({})?", inner),
        _ => by_ref(code),
    }
}

// Dodawanie, odejmowanie i mnożenie liczby poza zakresem dalej daje liczbę poza zakresem, więc w działaniu
// złożonym z samych takich kroków wystarczy sprawdzić wynik. Lewa strona może czekać tylko wtedy, gdy po
// drodze nie zdarzy się inny błąd. Iloraz też może czekać, ale dzielenie przez zero zgłasza od razu.
fn late_check(a: String, b: String) -> (String, String) {
    let late = |x: &str| {
        let (f, args) = x.strip_suffix(")?")?.split_once('(')?;
        let f = match f {
            "fadd" => "radd",
            "fsub" => "rsub",
            "fmul" => "rmul",
            "fdiv" => return Some(format!("rdiv({})?", args)),
            _ => return None,
        };
        Some(format!("{}({})", f, args))
    };
    let b = late(&b).unwrap_or(b);
    let a = if b.contains('?') { a } else { late(&a).unwrap_or(a) };
    (a, b)
}

// at(xs, a + b): jedno sprawdzenie, bo suma, która jest numerem elementu, mieści się też w Int.
fn at_sum(f: &str, xs: &str, i: &str) -> Option<String> {
    let sum = i.strip_prefix("iadd(")?.strip_suffix(")?")?;
    Some(match two_sums(sum) {
        Some((ab, c)) => format!("{}3({}, {}, || Ok({}))?", f, by_ref(xs), ab, c),
        None => format!("{}({}, {})?", f, by_ref(xs), sum),
    })
}
// `iadd(a, b)?, c` jako `a, b` i c. Blok albo napis w środku mógłby zmylić liczenie nawiasów.
fn two_sums(sum: &str) -> Option<(&str, &str)> {
    let rest = sum.strip_prefix("iadd(").filter(|_| !sum.contains(['{', '"', '\'']))?;
    let mut open = 0;
    let end = rest.find(|c| {
        open += i32::from(c == '(') - i32::from(c == ')');
        open < 0
    })?;
    Some((&rest[..end], rest[end..].strip_prefix(")?, ")?))
}

// Czy e to `x.f + [y]`.
fn is_push(e: &Expr, x: &str, f: &str) -> bool {
    let ExprKind::Bin { op, l, r } = &e.kind else { return false };
    let own = matches!(&l.kind, ExprKind::Field { obj, name } if name == f && matches!(&obj.kind, ExprKind::Ident(n) if n == x));
    *op == "+" && own && matches!(&r.kind, ExprKind::List(xs) if xs.len() == 1)
}

// Czy kod wyrażenia e przenosi zmienną `x` albo jej pole `x.f`, a nie kopiuje.
fn taken(e: &Expr, code: &str) -> bool {
    match &e.kind {
        ExprKind::Ident(n) => code == v(n),
        ExprKind::Field { obj, name } => matches!(&obj.kind, ExprKind::Ident(n) if code == format!("{}.f_{}", v(n), ident(name))),
        _ => false,
    }
}

// Czy ostatni znak zamyka nawias otwarty tuż przed code, czyli całe code to argumenty jednego wywołania.
fn closed(code: &str) -> bool {
    let mut deep = 1;
    code.bytes().enumerate().all(|(i, x)| {
        deep += (x == b'(') as i32 - (x == b')') as i32;
        x != b'"' && (deep > 0 || i + 1 == code.len())
    })
}

// Option<Str> z runtime jako String | NotText.
fn text_or_not(code: String) -> (String, Rt) {
    let none = Rt::Rec("NotText".into());
    let u = Rt::Uni(vec![Rt::Str, none.clone()]);
    let (a, b) = (coerce("x".into(), &Rt::Str, &u), coerce(none.rs(), &none, &u));
    (format!("match {} {{ Some(x) => {}, None => {} }}", code, a, b), u)
}

// Tekst jako &str: literał wprost, reszta przez referencję.
fn str_ref(e: &Expr, code: &str) -> String {
    if let ExprKind::Str(s) = &e.kind {
        return q(s);
    }
    match clone_path(code) {
        Some(p) => format!("&*{}", p),
        None => format!("&*({})", code),
    }
}

// Porównanie dwóch napisów. Krótki literał to stała liczba (key_of, ord_of w runtime.rs), a element listy
// napisów jest z nim porównywany bez tworzenia napisu.
fn empty_list(e: &Expr) -> bool {
    matches!(&e.kind, ExprKind::List(xs) if xs.is_empty())
}
// Czy instrukcje czytają zmienną tylko w `x == ""` i `x != ""`.
fn only_empty(ss: &[Stmt], x: &str) -> bool {
    let is_x = |e: &Expr| matches!(&e.kind, ExprKind::Ident(n) if n == x);
    let empty = |e: &Expr| matches!(&e.kind, ExprKind::Str(s) if s.is_empty());
    let (mut all, mut good) = (0, 0);
    each_expr(&mut ss.to_vec(), &mut |e| {
        all += is_x(e) as usize;
        if let ExprKind::Bin { op: "==" | "!=", l, r } = &e.kind {
            good += (is_x(l) && empty(r) || is_x(r) && empty(l)) as usize;
        }
    });
    all == good
}
// Instrukcja `if`, której tylko pierwsza gałąź czyta zmienną, a poza nią ciało pętli tej zmiennej nie używa.
fn only_branch<'s>(body: &'s [Stmt], x: &str) -> Option<&'s [Stmt]> {
    let uses = |ss: &[Stmt]| {
        let mut n = 0;
        each_expr(&mut ss.to_vec(), &mut |e| n += expr_names(e).contains(x) as usize);
        let mut set = HashSet::new();
        assigned(ss, &mut set);
        n > 0 || set.contains(x) || binders(ss).contains(x)
    };
    let mut with = body.iter().filter(|s| uses(std::slice::from_ref(*s)));
    let (Some(Stmt::If { cond, then, els, .. }), None) = (with.next(), with.next()) else { return None };
    let rest = !expr_names(cond).contains(x) && els.as_ref().is_none_or(|e| !uses(e));
    (rest && !then.is_empty()).then_some(then)
}

fn str_cmp(op: &str, l: &Expr, a: &str, r: &Expr, b: &str) -> String {
    let eq = op == "==" || op == "!=";
    let neg = if op == "!=" { "!" } else { "" };
    let short = |e: &Expr| matches!(&e.kind, ExprKind::Str(s) if s.len() < 16);
    let sat = |c: &str| Some(c.strip_prefix("sat(")?.strip_suffix(")?")?.to_string());
    for (e, x) in [(r, a), (l, b)] {
        if let (true, ExprKind::Str(s), Some(inner)) = (eq, &e.kind, sat(x)) {
            return format!("{}sat_is({}, {})?", neg, inner, q(s));
        }
        if eq && short(e) {
            let ExprKind::Str(s) = &e.kind else { continue };
            return format!("(({}).key() {} const {{ key_of({}) }})", by_ref(x), op, q(s));
        }
    }
    for (e, x) in [(b, a), (a, b)] {
        if let (true, Some(p), Some(inner)) = (eq, clone_path(e), sat(x)) {
            return format!("{}sat_eq({}, &{})?", neg, inner, p);
        }
    }
    for (e, x) in [(b, a), (a, b)] {
        if let (true, Some(p), Some(inner)) = (eq, clone_path(e), x.strip_prefix("trim_(").and_then(|c| c.strip_suffix(')'))) {
            if inner.strip_prefix('&').unwrap_or(inner) == p {
                return format!("({}trimmed(&{}))", neg, p);
            }
        }
    }
    if eq || !(short(l) || short(r)) {
        let side = |e: &Expr, c: &str| if matches!(e.kind, ExprKind::Str(_)) { format!("&{}", c) } else { by_ref(c) };
        return format!("({} {} {})", side(l, a), op, side(r, b));
    }
    let side = |e: &Expr, c: &str| match &e.kind {
        ExprKind::Str(s) if s.len() < 16 => format!("const {{ ord_of({}) }}", q(s)),
        _ => format!("({}).ord()", by_ref(c)),
    };
    format!("({} {} {})", side(l, a), op, side(r, b))
}

struct Cx {
    // Zmienne w zakresach: typ i klucz deklaracji (0 dla typu ustalonego z góry).
    scopes: Vec<HashMap<String, (Rt, usize)>>,
    // Nazwy z otoczenia użyte w lambdzie albo warunku typu: trzeba je sklonować do domknięcia.
    caps: Vec<HashSet<String>>,
    ret: Ret,
    // Typ wyniku funkcji albo lambdy i typ z sygnatury.
    ret_rt: Rt,
    ret_te: Option<TypeExpr>,
    // Sprawdzenie warunku wyniku, który odwołuje się do parametrów: funkcja r_nazwa i jej dalsze argumenty.
    ret_chk: Option<(String, String)>,
    fname: String,
    // Typy wartości w return lambdy.
    rets: Vec<Rt>,
    // Parametr lambdy w trybie Keep, którego nikt nie przypisuje: `return param` to None.
    keep: Option<String>,
    tmp: usize,
    file: String,
    // Typy zmiennych z poprzedniego przebiegu i typy widziane w tym.
    hints: HashMap<usize, Rt>,
    seen: HashMap<usize, Rt>,
    // Zmienna, do której Gen::sink dopisuje w miejscu (klucz wyrażenia).
    grown: Option<usize>,
    // Pętla podzielona między wątki, której ciało właśnie powstaje.
    par: Option<par::ParCx>,
    // Zmienne typu V, o których wiadomo, jaki rekord albo wariant trzymają: `Wariant x => ...` i parametr `x: Wariant`.
    named: HashMap<String, String>,
    // Zmienne, których treści nikt nie potrzebuje (returned_only).
    drop: HashSet<String>,
    // Listy, które w tej pętli są wycinkami (views.rs), i czy pętla je zmienia.
    views: HashMap<String, bool>,
    // Kroki testu: linia, która nie jest przypisaniem, jest sprawdzeniem, także w pętli, w `if` i w lambdzie.
    steps: bool,
}

impl Cx {
    fn new(file: &str, ret: Ret) -> Cx {
        Cx {
            scopes: vec![HashMap::new()],
            caps: vec![],
            ret,
            ret_rt: Rt::Dyn,
            ret_te: None,
            ret_chk: None,
            fname: String::new(),
            rets: vec![],
            keep: None,
            grown: None,
            tmp: 0,
            file: file.to_string(),
            hints: HashMap::new(),
            seen: HashMap::new(),
            par: None,
            named: HashMap::new(),
            drop: HashSet::new(),
            views: HashMap::new(),
            steps: false,
        }
    }
    // return w pętli podzielonej między wątki.
    fn leaves(&mut self) {
        let depth = self.caps.len();
        if let Some(p) = self.par.as_mut().filter(|p| p.depth == depth) {
            p.leaves = true;
        }
    }
    fn has(&self, n: &str) -> bool {
        self.scopes.iter().any(|s| s.contains_key(n))
    }
    // Odczyt zmiennej: domknięcia dookoła muszą ją dostać.
    fn used(&mut self, n: &str) {
        for f in self.caps.iter_mut() {
            f.insert(n.to_string());
        }
    }
    fn get(&self, n: &str) -> Option<(Rt, usize)> {
        self.scopes.iter().rev().find_map(|s| s.get(n).cloned())
    }
    fn declare(&mut self, n: &str, rt: Rt, key: usize) {
        self.scopes.last_mut().unwrap().insert(n.to_string(), (rt, key));
        self.named.remove(n);
    }
    fn observe(&mut self, key: usize, rt: &Rt) {
        if key == 0 || key == REF {
            return;
        }
        let t = match self.seen.get(&key) {
            Some(s) => join(s, rt),
            None => rt.clone(),
        };
        self.seen.insert(key, t);
        // Pierwszy przebieg nie zna jeszcze typu elementów `xs = []`. Bierze go z przypisania, żeby
        // np. wynik późniejszego xs.map(...) nie został V. Kod z tego przebiegu nie jest używany.
        if !self.hints.contains_key(&key) {
            if let Some((t, _)) = self.scopes.iter_mut().flat_map(|s| s.values_mut()).find(|(t, k)| *k == key && t.unknown()) {
                *t = join(t, rt);
            }
        }
    }
    fn tmp(&mut self) -> String {
        self.tmp += 1;
        format!("t{}", self.tmp)
    }
    // Zmienne, które są referencjami.
    fn refs(&self) -> Vec<(String, Rt)> {
        self.scopes
            .iter()
            .flat_map(|s| s.iter())
            .filter(|(n, (_, k))| *k == REF && self.get(n).map(|x| x.1) == Some(REF))
            .map(|(n, (rt, _))| (n.clone(), rt.clone()))
            .collect()
    }
    fn names(&self) -> HashSet<String> {
        self.scopes.iter().flat_map(|s| s.keys().cloned()).collect()
    }
    // Nazwy z ramki, które po zamknięciu zakresów domknięcia nadal są w otoczeniu.
    fn pop_caps(&mut self) -> Vec<String> {
        let f = self.caps.pop().unwrap_or_default();
        let mut out: Vec<String> = f.into_iter().filter(|n| self.has(n)).collect();
        out.sort();
        out
    }
}

type RecFields<'a> = Vec<(String, &'a TypeExpr, Rt)>;

pub struct Gen<'a> {
    env: &'a Env<'a>,
    // Rekordy i warianty za wskaźnikiem: zawierają same siebie.
    boxed: HashSet<String>,
    // Moduł consts: stałe C_N i funkcje k_N według numeru N, i numery według treści.
    consts: BTreeMap<u32, String>,
    const_ids: HashMap<String, u32>,
    // Odczyty zmiennych, które przenoszą wartość zamiast ją klonować (moves.rs).
    moves: Moves,
    // Rekordy jako struct: pola w kolejności z definicji.
    recs: BTreeMap<String, RecFields<'a>>,
    // Rekordy, których listę program czyta z bazy: powstają prosto z JSON-a (runtime::db_all).
    from_db: HashSet<String>,
    // Typy parametrów i wyniku funkcji.
    sigs: HashMap<String, (Vec<Rt>, Rt)>,
    // Parametry przez referencję: ciało ich nie zmienia ani nie przenosi.
    borrowed: HashMap<String, Vec<bool>>,
    // Przypisania `x = at(xs, i)` z referencją do elementu (moves::ref_lets).
    ref_lets: HashSet<usize>,
    // Przypisania `x = y.f` z referencją do pola (moves::field_lets).
    field_lets: HashSet<usize>,
    // W pętli równoległej: przypisania, których wynik wątki liczą wcześniej (par::Memo), i te, które liczą się
    // tylko w ostatnim obrocie.
    memo: HashMap<usize, String>,
    last: HashSet<usize>,
    // Funkcje k_N według typu i te z nich, które nie mogą się nie udać (wynik bool zamiast Result).
    checks: HashMap<String, Option<String>>,
    sure: HashSet<String>,
    // Testy mutacyjne: funkcje, których ciała dostają mutanty (pusty zbiór = wszystkie poza main
    // i atrapami), i mutanty w kolejności numerów (mutate.rs).
    pub mutate: Option<HashSet<String>>,
    pub mutants: Vec<Mutant>,
    mut_on: bool,
    // Czy typy dostają powiązania dla generatora losowych danych (links). Tylko w testach.
    links: bool,
    // Funkcje, które potrzebują wersji KIND.
    kinds: BTreeSet<String>,
    // at(xs, i) w warunku pętli skip_loop (moves::key) i zmienna, w której jest ten element.
    item: Option<(usize, String)>,
    // Czy pisać też pętle podzielone między wątki (par.rs) i instrukcje, które ciało takiej pętli teraz pomija.
    par: bool,
    // Czy threads.map może liczyć na kilku wątkach. W serwerze tak, choć pętli tam nie dzieli.
    maps: bool,
    skip: HashSet<usize>,
    // Linie, które mają stać przed instrukcją: tekst kawałka ze split powstaje dopiero w gałęzi, która go czyta.
    before: HashMap<usize, String>,
}

pub struct Mutant {
    // Numer na liście wszystkich mutantów (SOWA_MUTANT).
    pub k: usize,
    pub file: String,
    pub line: usize,
    pub fname: String,
    pub desc: String,
    // Które wyrażenie zmienia (moves::key) i na co: operator albo nic, gdy zmiana jest tylko jedna.
    pub at: usize,
    pub op: Option<&'static str>,
}

// Operator, na który mutant zamienia op.
fn mutated_op(op: &str) -> Option<&'static str> {
    Some(match op {
        "+" => "-",
        "-" => "+",
        "*" => "/",
        "/" => "*",
        "<" => "<=",
        "<=" => "<",
        ">" => ">=",
        ">=" => ">",
        "==" => "!=",
        "!=" => "==",
        "&&" => "||",
        "||" => "&&",
        _ => return None,
    })
}

fn wrap(pre: String, e: String) -> String {
    if pre.is_empty() { e } else { format!("{{ {}{} }}", pre, e) }
}

fn q(s: &str) -> String {
    format!("{:?}", s)
}

fn ident(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            out.push(c);
        } else {
            let _ = write!(out, "_u{:x}", c as u32);
        }
    }
    out
}

fn v(name: &str) -> String {
    format!("v_{}", ident(name))
}

fn clones(names: &[String]) -> String {
    names.iter().map(|n| format!("let {} = {}.clone(); ", v(n), v(n))).collect()
}

fn stmt_key(s: &Stmt) -> usize {
    s as *const Stmt as usize
}

// Krótka funkcja, np. sprawdzenie znaku wołane w pętli: bez pętli, list i rekordów, najwyżej trzy wywołania.
// Taką rustc wkleja w miejscu wołania także w innych plikach programu.
fn tiny(ss: &[Stmt]) -> bool {
    fn ex(e: &Expr, n: &mut usize) -> bool {
        match &e.kind {
            ExprKind::Int(_) | ExprKind::Str(_) | ExprKind::Bool(_) | ExprKind::Ident(_) => true,
            ExprKind::Field { obj: e, .. } | ExprKind::Not(e) | ExprKind::Neg(e) => ex(e, n),
            ExprKind::Bin { l, r, .. } => ex(l, n) && ex(r, n),
            ExprKind::Call { name, args } => {
                *n += 1;
                !own_name(name).starts_with(char::is_uppercase) && args.iter().all(|a| ex(&a.value, n))
            }
            _ => false,
        }
    }
    fn block(ss: &[Stmt], n: &mut usize) -> bool {
        ss.iter().all(|s| match s {
            Stmt::Set { expr, .. } => ex(expr, n),
            Stmt::Return { expr, .. } => expr.as_ref().is_none_or(|e| ex(e, n)),
            Stmt::If { cond, then, els, .. } => ex(cond, n) && block(then, n) && els.as_ref().is_none_or(|e| block(e, n)),
            Stmt::Match { subjects, arms, .. } => subjects.iter().all(|e| ex(e, n)) && arms.iter().all(|a| block(&a.body, n)),
            _ => false,
        })
    }
    let mut n = 0;
    block(ss, &mut n) && n <= 3
}

// `join(xs.map(..), sep)` albo `+` z nim: tekst warto budować w jednym buforze (Gen::sink).
fn fusable(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Call { name, args } if name == "join" && args.len() == 2 => {
            matches!(&args[0].value.kind, ExprKind::Method { name, .. } if name == "map")
        }
        ExprKind::Bin { op: "+", l, r } => fusable(l) || fusable(r) || conv(l) || conv(r),
        _ => false,
    }
}
// Pierwszy składnik `a + b + c`.
fn leftmost(e: &Expr) -> &Expr {
    match &e.kind {
        ExprKind::Bin { op: "+", l, .. } => leftmost(l),
        _ => e,
    }
}
// `to_string(x)` albo `char(x)`: w buforze bez pośredniego tekstu.
fn conv(e: &Expr) -> bool {
    matches!(&e.kind, ExprKind::Call { name, args } if (name == "to_string" || name == "char") && args.len() == 1)
}

// Gałąź `"a" => ...`: napis i wynik, gdy cała gałąź to `return "b"`.
fn str_arm(arm: &Arm) -> Option<(&String, Option<&String>)> {
    let [Pat::Str(k)] = &arm.pats[..] else { return None };
    match &arm.body[..] {
        [Stmt::Return { expr: Some(Expr { kind: ExprKind::Str(x), .. }), .. }] => Some((k, Some(x))),
        _ => Some((k, None)),
    }
}

// Długi `match` z napisu na napis, np. nazwy znaków z HTML-a, to tablica przeszukiwana binarnie. Z tysięcy
// gałęzi `if` rustc robi jedną ogromną funkcję i kompiluje ją kilka sekund. Tablica obejmuje tylko gałęzie
// przed pierwszą, która nie jest napisem, a napis z dwiema gałęziami zostaje przy `if`, więc kolejność
// gałęzi nadal decyduje o wyniku.
fn str_table(arms: &[Arm]) -> BTreeMap<&String, &String> {
    let mut table = BTreeMap::new();
    let mut seen = HashMap::new();
    for (k, x) in arms.iter().map_while(str_arm) {
        *seen.entry(k).or_insert(0) += 1;
        if let Some(x) = x {
            table.insert(k, x);
        }
    }
    let sep = |s: &String| s.contains(['\0', '\u{1}']);
    table.retain(|k, x| seen[k] == 1 && !sep(k) && !sep(x));
    if table.len() < 16 {
        table.clear();
    }
    table
}

// Zapis tablicy dla find_text w runtime.
fn table_text(table: &BTreeMap<&String, &String>) -> String {
    q(&table.iter().map(|(k, x)| format!("\0{}\u{1}{}", k, x)).collect::<String>())
}

// Ciało kończy się return na każdej ścieżce.
fn always_returns(ss: &[Stmt]) -> bool {
    match ss.last() {
        Some(Stmt::Return { .. }) => true,
        Some(Stmt::If { then, els: Some(e), .. }) => always_returns(then) && always_returns(e),
        Some(Stmt::Match { arms, .. }) => !arms.is_empty() && arms.iter().all(|a| always_returns(&a.body)),
        _ => false,
    }
}

// `while i < end` z ciałem `out = out + at(xs, i)` (albo `+ [at(xs, i)]`: list) i `i = i + 1`.
pub struct CopyLoop<'a> {
    pub out: &'a String,
    pub i: &'a String,
    // Odczyt out w pętli.
    pub old: &'a Expr,
    pub list: bool,
    pub from: &'a Expr,
    pub xs: &'a String,
    pub end: &'a Expr,
}
pub fn copy_loop<'a>(cond: &'a Expr, body: &'a [Stmt], env: &Env) -> Option<CopyLoop<'a>> {
    let is = |e: &Expr, n: &str| matches!(&e.kind, ExprKind::Ident(x) if x == n);
    let ExprKind::Bin { op: "<", l: i, r: end } = &cond.kind else { return None };
    let ExprKind::Ident(i) = &i.kind else { return None };
    let [Stmt::Set { name: out, is_var: false, expr: add, .. }, Stmt::Set { name: next, is_var: false, expr: step, .. }] = body else {
        return None;
    };
    let ExprKind::Bin { op: "+", l, r } = &step.kind else { return None };
    if next != i || out == i || !is(l, i) || !matches!(r.kind, ExprKind::Int(1)) {
        return None;
    }
    let ExprKind::Bin { op: "+", l: old, r } = &add.kind else { return None };
    let (item, list) = match &r.kind {
        ExprKind::List(xs) if xs.len() == 1 => (&xs[0], true),
        _ => (&**r, false),
    };
    let ExprKind::Call { name, args } = &item.kind else { return None };
    if name != "at" || env.fns.contains_key("at") || args.len() != 2 || args.iter().any(|a| a.name.is_some()) {
        return None;
    }
    let from = &args[0].value;
    let ExprKind::Ident(xs) = &from.kind else { return None };
    let fits = is(old, out) && is(&args[1].value, i) && xs != out && xs != i && steady(end, &[out, i], env);
    fits.then_some(CopyLoop { out, i, old, list, from, xs, end })
}

// Liczba, która w pętli się nie zmienia: bez zmiennych z not i bez wywołań innych niż len(zmienna).
fn steady(e: &Expr, not: &[&String], env: &Env) -> bool {
    match &e.kind {
        ExprKind::Int(_) => true,
        ExprKind::Ident(n) => !not.contains(&n),
        ExprKind::Field { obj, .. } => matches!(&obj.kind, ExprKind::Ident(n) if !not.contains(&n)),
        ExprKind::Call { name, args } if name == "len" && !env.fns.contains_key("len") => {
            matches!(&args[..], [a] if a.name.is_none() && matches!(&a.value.kind, ExprKind::Ident(n) if !not.contains(&n)))
        }
        ExprKind::Bin { op: "+" | "-", l, r } => steady(l, not, env) && steady(r, not, env),
        _ => false,
    }
}

// Nazwy czytane w wyrażeniu. false, gdy ma ono w sobie coś poza działaniami, polami i wywołaniami.
fn reads<'a>(e: &'a Expr, out: &mut Vec<&'a str>) -> bool {
    match &e.kind {
        ExprKind::Int(_) | ExprKind::Dec(_) | ExprKind::Float(_) | ExprKind::Str(_) | ExprKind::Bool(_) => true,
        ExprKind::Ident(x) => {
            out.push(x);
            true
        }
        ExprKind::List(xs) => xs.iter().all(|x| reads(x, out)),
        ExprKind::Call { args, .. } => args.iter().all(|a| reads(&a.value, out)),
        ExprKind::Field { obj, .. } => reads(obj, out),
        ExprKind::Bin { l, r, .. } => reads(l, out) && reads(r, out),
        ExprKind::Not(x) | ExprKind::Neg(x) => reads(x, out),
        _ => false,
    }
}

// at(xs, i), które wyrażenie liczy zawsze i przed wszystkim, co może się nie udać.
fn first_at<'a>(e: &'a Expr, xs: &str, i: &str) -> Option<&'a Expr> {
    let easy = |e: &Expr| matches!(e.kind, ExprKind::Ident(_) | ExprKind::Str(_) | ExprKind::Int(_));
    match &e.kind {
        ExprKind::Call { args, .. } if args.iter().any(|a| a.name.is_some()) => None,
        ExprKind::Call { name, args } if name == "at" => match &args[..] {
            [a, b] => match (&a.value.kind, &b.value.kind) {
                (ExprKind::Ident(a), ExprKind::Ident(b)) if a == xs && b == i => Some(e),
                _ => None,
            },
            _ => None,
        },
        ExprKind::Call { name, args } => match &args[..] {
            [a, b] if name == "contains" && easy(&a.value) => first_at(&b.value, xs, i),
            [a, ..] => first_at(&a.value, xs, i),
            _ => None,
        },
        ExprKind::Bin { op, l, r } if easy(l) && !matches!(*op, "&&" | "||") => first_at(r, xs, i),
        ExprKind::Bin { l, .. } => first_at(l, xs, i),
        ExprKind::Not(x) => first_at(x, xs, i),
        _ => None,
    }
}

// Warunek typu, który zależy tylko od sprawdzanej wartości i funkcji wbudowanych.
fn simple(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Int(_) | ExprKind::Dec(_) | ExprKind::Float(_) | ExprKind::Str(_) | ExprKind::Bool(_) => true,
        ExprKind::Ident(n) => n == VALUE,
        ExprKind::List(xs) => xs.iter().all(simple),
        ExprKind::Call { name, args } => builtin_fn(name).is_some() && args.iter().all(|a| simple(&a.value)),
        ExprKind::Field { obj, .. } => simple(obj),
        ExprKind::Bin { l, r, .. } => simple(l) && simple(r),
        ExprKind::Not(x) | ExprKind::Neg(x) => simple(x),
        _ => false,
    }
}

// Końcówka nazwy wersji funkcji, z której wyniku potrzebny jest tylko rodzaj.
const KIND: &str = "__kind";

// Zmienne, które funkcja tylko zwraca, a czyta najwyżej po to, żeby nadać im nową wartość.
fn returned_only(d: &FnDecl, body: &[Stmt]) -> HashSet<String> {
    fn read(ss: &[Stmt], n: &str) -> bool {
        let has = |e: &Expr| expr_names(e).contains(n);
        ss.iter().any(|s| match s {
            Stmt::Set { name, expr, .. } => name != n && has(expr),
            Stmt::Return { expr: Some(Expr { kind: ExprKind::Ident(x), .. }), .. } if x == n => false,
            Stmt::Return { expr, .. } => expr.as_ref().is_some_and(has),
            Stmt::Expr { expr, .. } => has(expr),
            Stmt::If { cond, then, els, .. } => has(cond) || read(then, n) || els.as_ref().is_some_and(|b| read(b, n)),
            Stmt::For { iter: e, body, .. } | Stmt::While { cond: e, body, .. } => has(e) || read(body, n),
            Stmt::Match { subjects, arms, .. } => subjects.iter().any(has) || arms.iter().any(|a| read(&a.body, n)),
        })
    }
    let mut set = HashSet::new();
    assigned(body, &mut set);
    let other = binders(body);
    set.retain(|n| !other.contains(n) && d.params.iter().all(|p| &p.name != n) && !read(body, n));
    set
}

// Czy kod może przerwać działanie błędem.
fn fallible(code: &str) -> bool {
    code.contains('?') || code.contains("return ")
}

impl<'a> Gen<'a> {
    pub fn new(env: &'a Env<'a>) -> Gen<'a> {
        Gen {
            env,
            boxed: HashSet::new(),
            consts: BTreeMap::new(),
            const_ids: HashMap::new(),
            moves: Moves::new(),
            recs: BTreeMap::new(),
            from_db: HashSet::new(),
            sigs: HashMap::new(),
            borrowed: HashMap::new(),
            ref_lets: HashSet::new(),
            field_lets: HashSet::new(),
            memo: HashMap::new(),
            last: HashSet::new(),
            checks: HashMap::new(),
            sure: HashSet::new(),
            mutate: None,
            mutants: vec![],
            mut_on: false,
            links: false,
            item: None,
            par: false,
            maps: false,
            skip: HashSet::new(),
            before: HashMap::new(),
            kinds: BTreeSet::new(),
        }
    }

    // Zapisuje możliwy mutant; wykonuje go vm.rs. To samo wyrażenie bywa generowane dwa razy.
    fn mutant(&mut self, e: &Expr, op: Option<&'static str>, cx: &Cx, desc: String) {
        if self.mut_on && !self.mutants.iter().any(|m| m.at == key(e)) {
            let (file, fname) = (cx.file.clone(), cx.fname.clone());
            self.mutants.push(Mutant { k: self.mutants.len(), file, line: e.line, fname, desc, at: key(e), op });
        }
    }

    // Stała liczona raz (Konst w runtime): wyrażenie typu `&ty`.
    fn konst(&mut self, ty: &str, expr: String) -> String {
        let key = format!("{}|{}", ty, expr);
        let id = match self.const_ids.get(&key) {
            Some(id) => *id,
            None => self.add_const(key, |id| format!("pub static C_{id:08X}: Konst<{ty}> = Konst::new(|| {expr});\n")),
        };
        format!("C_{:08X}.get()", id)
    }

    // Numer w module consts to skrót treści. Dlatego nowa stała nie zmienia nazw pozostałych, a rustc
    // nie kompiluje od nowa funkcji, które ich używają.
    fn add_const(&mut self, key: String, code: impl Fn(u32) -> String) -> u32 {
        let mut h = std::hash::DefaultHasher::new();
        key.hash(&mut h);
        let mut id = h.finish() as u32;
        while self.consts.contains_key(&id) {
            id = id.wrapping_add(1);
        }
        self.consts.insert(id, code(id));
        self.const_ids.insert(key, id);
        id
    }

    fn consts_unit(&mut self) -> (String, String) {
        ("consts".into(), std::mem::take(&mut self.consts).into_values().collect())
    }

    // ---------- typy w kompilacji ----------

    fn rt_of(&self, t: &TypeExpr) -> Rt {
        self.rt_of_d(t, 0)
    }

    fn rt_of_d(&self, t: &TypeExpr, depth: usize) -> Rt {
        if depth > 20 {
            return Rt::Dyn;
        }
        let (name, args, cond) = match t {
            TypeExpr::Name { name, args, cond, .. } => (name, args, cond),
            TypeExpr::Union(terms) => return self.union_rt(terms, depth),
        };
        if let Some(c) = cond {
            if !simple(c) {
                return Rt::Dyn;
            }
        }
        match name.as_str() {
            "Int" => Rt::Int,
            "Float" => Rt::Float,
            "String" => Rt::Str,
            "Bytes" => Rt::Bytes,
            "Bool" => Rt::Bool,
            "List" => match args.first() {
                None => Rt::List(Box::new(Rt::Dyn)),
                Some(a) => {
                    let e = self.rt_of_d(a, depth + 1);
                    if e.dynamic() { Rt::Dyn } else { Rt::List(Box::new(e)) }
                }
            },
            n if CAPS.contains(&n) => {
                if cond.is_some() { Rt::Dyn } else { Rt::Cap(n.to_string()) }
            }
            n if self.recs.contains_key(n) => Rt::Rec(n.to_string()),
            n => match self.env.types.get(n) {
                Some((
                    TypeDecl {
                        body: TypeBody::Rhs(terms), ..
                    },
                    _,
                )) if terms.len() == 1 && matches!(&terms[0], TypeExpr::Name { name, .. } if self.env.is_type(name)) => {
                    self.rt_of_d(&terms[0], depth + 1)
                }
                Some((TypeDecl { body: TypeBody::Rhs(terms), .. }, _)) => self.union_rt(terms, depth),
                _ => Rt::Dyn,
            },
        }
    }

    fn field_rt(&self, rec: &str, f: &str) -> Option<(Rt, &'a TypeExpr)> {
        self.recs.get(rec)?.iter().find(|(n, _, _)| n == f).map(|(_, te, rt)| (rt.clone(), *te))
    }

    // Pole typu Int, Bool albo String w rekordzie albo wariancie o tej nazwie.
    fn plain_field(&self, ty: &str, f: &str) -> Option<Rt> {
        let t = match self.field_rt(ty, f) {
            Some((t, _)) => t,
            None if self.env.is_type(ty) => return None,
            None => self.rt_of(&self.env.variants.get(ty)?.fields?.iter().find(|x| x.name == f)?.ty),
        };
        matches!(t, Rt::Int | Rt::Float | Rt::Bool | Rt::Str).then_some(t)
    }

    // Rekordy, sygnatury funkcji i funkcje używane jako fake (te zostają dynamiczne: fn(V) -> R).
    fn prepare(&mut self, project: &Project) {
        let env = self.env;
        let mut fakes: HashSet<String> = HashSet::new();
        for entries in project.toml.values() {
            for e in entries {
                if let Some(toml::Value::Str(f)) = e.value.get("fake") {
                    fakes.insert(f.clone());
                }
            }
        }
        // Rekordy i warianty; pola wariantu bez danych to pusta lista.
        static NONE: Vec<Field> = Vec::new();
        let mut cand: BTreeMap<String, &'a Vec<Field>> = BTreeMap::new();
        for (name, info) in env.variants.iter().filter(|(n, _)| !env.is_type(n)) {
            cand.insert(name.clone(), info.fields.unwrap_or(&NONE));
        }
        for (name, (t, _)) in &env.types {
            if let TypeBody::Record(fs) = &t.body {
                cand.insert(name.clone(), fs);
            }
        }
        self.recs =
            cand.iter().map(|(n, fs)| (n.clone(), fs.iter().map(|f| (f.name.clone(), &f.ty, Rt::Dyn)).collect())).collect();
        let rts: BTreeMap<String, Vec<Rt>> =
            cand.iter().map(|(n, fs)| (n.clone(), fs.iter().map(|f| self.rt_of(&f.ty)).collect())).collect();
        let direct = |n: &str| -> Vec<String> {
            let names = rts[n].iter().filter_map(Rt::atoms).flatten();
            names.filter_map(|r| if let Rt::Rec(m) = r { Some(m) } else { None }).collect()
        };
        // Wartość, która zawiera wprost (nie przez listę) wartość tego samego typu, stoi za wskaźnikiem.
        for n in cand.keys() {
            let mut stack = direct(n);
            let mut seen = HashSet::new();
            while let Some(m) = stack.pop() {
                if &m == n {
                    self.boxed.insert(n.clone());
                    break;
                }
                if seen.insert(m.clone()) {
                    stack.extend(direct(&m));
                }
            }
        }
        for (n, fs) in self.recs.iter_mut() {
            for (f, r) in fs.iter_mut().zip(&rts[n]) {
                f.2 = r.clone();
            }
        }
        for (name, info) in &env.fns {
            let d = info.decl();
            let sig = if fakes.contains(name) || info.body().is_none() {
                (vec![Rt::Dyn; d.params.len()], Rt::Dyn)
            } else {
                let ps = d.params.iter().map(|p| self.sig_rt(&p.ty)).collect();
                let ret = match (&d.ret, info.body()) {
                    // Warunek wyniku czyta parametry przy return, więc zmienna z ciała nie może ich zasłaniać.
                    (Some(r), Some(b)) if always_returns(b) && outer_cond(r).is_some() && !bound(b).is_disjoint(&type_names(r)) => {
                        self.rt_of(r)
                    }
                    (Some(r), Some(b)) if always_returns(b) => self.sig_rt(r),
                    _ => Rt::Dyn,
                };
                (ps, ret)
            };
            if let Some(body) = info.body() {
                Live { outer: &HashSet::new(), moves: &mut self.moves, look: false }.body(body);
                if let Some(r) = d.ret.as_ref().filter(|r| !sig.1.dynamic() && outer_cond(r).is_some()) {
                    keep_all(body, &type_names(r), &mut self.moves);
                }
                let mut set = HashSet::new();
                assigned(body, &mut set);
                let b = d.params.iter().zip(&sig.0).map(|(p, rt)| !rt.dynamic() && !rt.copy() && !set.contains(&p.name)).collect();
                self.borrowed.insert(name.clone(), b);
            }
            self.sigs.insert(name.clone(), sig);
        }
        self.borrow_params();
    }

    // Parametr przychodzi przez referencję, gdy ciało go nie zmienia, a ostatni odczyt nie potrzebuje własnej
    // wartości. Argument funkcji nie potrzebuje jej wtedy, gdy ta funkcja też go pożycza, więc zaczynamy od
    // wszystkich parametrów i odejmujemy te, które się nie zgadzają.
    fn borrow_params(&mut self) {
        let env = self.env;
        let mut asks = vec![];
        for (name, info) in &env.fns {
            let Some(body) = info.body() else { continue };
            for (i, p) in info.decl().params.iter().enumerate().filter(|(i, _)| self.borrowed[name][*i]) {
                if moved_any(body, &p.name, &self.moves) {
                    let rt = &self.sigs[name].0[i];
                    let to = lent_to(body, &p.name, &self.moves).and_then(|xs| {
                        xs.into_iter().map(|(f, args, k)| {
                            let ps = &env.fns.get(f)?.decl().params;
                            let k = match &args[k].name {
                                Some(n) => ps.iter().position(|p| &p.name == n)?,
                                None => args[..k].iter().filter(|a| a.name.is_none()).count(),
                            };
                            (self.sigs[f].0.get(k)? == rt).then(|| (f.to_string(), k))
                        }).collect::<Option<Vec<_>>>()
                    });
                    asks.push((name, i, to));
                }
            }
        }
        loop {
            let own = |x: &(String, usize)| !self.borrowed.get(&x.0).is_some_and(|b| b[x.1]);
            let no = asks.iter().position(|(_, _, to)| to.as_ref().is_none_or(|to| to.iter().any(own)));
            let Some(k) = no else { break };
            let (name, i, _) = asks.swap_remove(k);
            self.borrowed.get_mut(name).unwrap()[i] = false;
        }
        for (name, i, _) in asks {
            let info = &env.fns[name];
            keep_one(info.body().unwrap(), &info.decl().params[i].name, &mut self.moves);
        }
        for info in env.fns.values() {
            if let Some(body) = info.body() {
                self.ref_lets.extend(ref_lets(body, &self.moves));
                self.field_lets.extend(field_lets(body, &self.moves));
            }
        }
    }

    // Definicje rekordów, wariantów i unii. Na końcu, bo unie i wbudowane warianty wypisuje tylko użyte.
    fn shapes_rs(&mut self, out: &mut String) {
        self.structs_rs(&mut String::new());
        unions::enums_rs(out);
        self.structs_rs(out);
    }

    fn structs_rs(&mut self, out: &mut String) {
        for (n, fs) in self.recs.clone() {
            // Wbudowane warianty (np. NoRow) trafiają do programu tylko wtedy, gdy ich używa.
            if fs.is_empty() && self.env.variants.get(&n).is_some_and(|x| x.line == 0) && !unions::used(&n) {
                continue;
            }
            let (n, reads) = (&n, self.from_db.contains(&n));
            // Pole typu Int, Bool albo String: funkcja sprawdzająca jego warunki.
            let mut oks = vec![];
            for (_, t, rt) in &fs {
                oks.push(match rt {
                    Rt::Int | Rt::Bool | Rt::Str if reads => match self.check_fn(t, rt) {
                        None => Some("|_| true".to_string()),
                        Some(k) if self.sure.contains(&k) => Some(k),
                        Some(_) => None,
                    },
                    _ => None,
                });
            }
            let s = format!("S_{}", ident(n));
            let boxed = self.boxed.contains(n);
            let decl: Vec<String> = fs.iter().map(|(f, _, rt)| format!("f_{}: {}", ident(f), rt.rs())).collect();
            let own = if boxed { ".clone()" } else { "" };
            let fv: Vec<String> = fs.iter().map(|(f, _, _)| format!("f_{}: from_v(fget(&o, {}))?", ident(f), q(f))).collect();
            let read: Vec<String> = fs
                .iter()
                .zip(&oks)
                .enumerate()
                .map(|(i, ((f, _, _), ok))| match ok {
                    Some(ok) => format!("f_{}: r.plain({}, {ok})?", ident(f), q(f)),
                    None => format!("f_{}: r.field({}, &fs[{i}])?", ident(f), q(f)),
                })
                .collect();
            let eqv: Vec<String> = fs.iter().map(|(f, _, _)| format!(" && self.f_{0}.eqv(&o.f_{0})", ident(f))).collect();
            // Pola, w których może być lista (zob. Val::weight).
            let lists: Vec<String> = fs
                .iter()
                .filter(|(_, _, rt)| !matches!(rt, Rt::Never | Rt::Int | Rt::Float | Rt::Bool | Rt::Str | Rt::Cap(_)))
                .map(|(f, _, _)| format!("self.f_{}.weight(deep)", ident(f)))
                .collect();
            let weight = if lists.is_empty() {
                String::new()
            } else if boxed {
                // Rekord za wskaźnikiem może zawierać sam siebie, więc dalej nie idziemy.
                format!("    fn weight(&self, _deep: usize) -> usize {{ size_of::<F_{}>() }}\n", ident(n))
            } else {
                format!("    fn weight(&self, deep: usize) -> usize {{ {} }}\n", lists.join(" + "))
            };
            let kind = if self.env.is_type(n) { "Rec" } else { "Var" };
            let (decl, tv, new) = match (fs.is_empty() && kind == "Var", boxed) {
                (true, _) => (format!("struct {s};"), format!("vsing({})", q(n)), s.clone()),
                (_, false) => (format!("struct {s} {{ {} }}", decl.join(", ")), String::new(), format!("{s} {{ {} }}", fv.join(", "))),
                (_, true) => (
                    format!(
                        "struct {s}(Rc<F_{f}>);\nimpl std::ops::Deref for {s} {{ type Target = F_{f}; fn deref(&self) -> &F_{f} {{ &self.0 }} }}\nimpl std::ops::DerefMut for {s} {{ fn deref_mut(&mut self) -> &mut F_{f} {{ Rc::make_mut(&mut self.0) }} }}\n#[derive(Clone)]\nstruct F_{f} {{ {} }}",
                        decl.join(", "),
                        f = ident(n),
                    ),
                    String::new(),
                    format!("{s}(Rc::new(F_{} {{ {} }}))", ident(n), fv.join(", ")),
                ),
            };
            let tv = if tv.is_empty() {
                let fields: Vec<String> =
                    fs.iter().map(|(f, _, _)| format!("({}, self.f_{}{}.tv())", q(f), ident(f), own)).collect();
                format!("V::{kind}(Rc::new(Obj {{ n: {}, f: vec![{}] }}))", q(n), fields.join(", "))
            } else {
                tv
            };
            let read = if reads && !fs.is_empty() {
                let new = if boxed { format!("{s}(Rc::new(F_{} {{ {} }}))", ident(n), read.join(", ")) } else { format!("{s} {{ {} }}", read.join(", ")) };
                format!("    fn read(p: &mut Pz, d: &Ty, deep: usize) -> Result<Self, No> {{ let (fs, mut r) = row(p, d, deep)?; let x = {new}; r.end()?; Ok(x) }}\n")
            } else {
                String::new()
            };
            writeln!(
                out,
                "#[derive(Clone)]\n{decl}\nimpl Val for {s} {{\n    fn tv(self) -> V {{ {tv} }}\n    fn fv(v: V) -> Result<Self, Ctl> {{ match v {{ V::{kind}(o) if o.n == {} => Ok({new}), v => bad(&v) }} }}\n    fn eqv(&self, o: &Self) -> bool {{ true{} }}\n{weight}{read}}}\n",
                q(n),
                eqv.concat(),
            )
            .unwrap();
        }
    }

    // Funkcja k_N sprawdzająca warunki typu t na wartości typu rt; None, gdy nie ma czego sprawdzać.
    fn check_fn(&mut self, t: &TypeExpr, rt: &Rt) -> Option<String> {
        // Warunki typów to specyfikacja, a nie kod: bez mutantów.
        let on = std::mem::replace(&mut self.mut_on, false);
        let r = self.check_fn_d(t, rt, 0);
        self.mut_on = on;
        r
    }

    fn check_fn_d(&mut self, t: &TypeExpr, rt: &Rt, depth: usize) -> Option<String> {
        if depth > 20 || rt.dynamic() {
            return None;
        }
        let key = format!("{}|{:?}", t, rt);
        if let Some(r) = self.checks.get(&key) {
            return r.clone();
        }
        // Części sprawdzenia połączone `&&`: elementy listy, typ bazowy i własny warunek.
        let mut all: Vec<String> = vec![];
        let (name, args, cond) = match t {
            TypeExpr::Name { name, args, cond, .. } => (name.as_str(), &args[..], cond.as_ref()),
            TypeExpr::Union(terms) => {
                all.extend(self.check_uni(terms, rt, depth));
                ("", &[][..], None)
            }
        };
        if name == "List" {
            if let (Some(a), Rt::List(et)) = (args.first(), rt) {
                if let Some(k) = self.check_fn_d(a, et, depth + 1) {
                    let e = if rt.strs() { "&e" } else { "e" };
                    all.push(if self.sure.contains(&k) {
                        format!("x.iter().all(|e| {}({}))", k, e)
                    } else {
                        format!("{{ for e in x.iter() {{ if !{}({})? {{ return Ok(false); }} }} true }}", k, e)
                    });
                }
            }
        } else if let Some((
            TypeDecl {
                body: TypeBody::Rhs(terms), ..
            },
            _,
        )) = self.env.types.get(name)
        {
            if terms.len() == 1 {
                if let Some(k) = self.check_fn_d(&terms[0], rt, depth + 1) {
                    all.push(format!("{}(x){}", k, if self.sure.contains(&k) { "" } else { "?" }));
                }
            } else {
                all.extend(self.check_uni(terms, rt, depth));
            }
        }
        if let Some(c) = cond {
            let mut cx = Cx::new("", Ret::Plain);
            cx.ret_rt = Rt::Bool;
            all.push(self.cond_code(c, rt, "x", &mut cx));
        }
        let r = if all.is_empty() {
            None
        } else {
            let body = all.join(" && ");
            let sure = !fallible(&body);
            let f = if sure { format!("(x: &{}) -> bool {{ {} }}", rt.rs(), body) } else { format!("(x: &{}) -> Result<bool, Ctl> {{ Ok({}) }}", rt.rs(), body) };
            let id = match self.const_ids.get(&f) {
                Some(id) => *id,
                None => self.add_const(f.clone(), |id| format!("#[inline]\npub fn k_{id:08X}{f}\n")),
            };
            let k = format!("k_{:08X}", id);
            if sure {
                self.sure.insert(k.clone());
            }
            Some(k)
        };
        self.checks.insert(key, r.clone());
        r
    }

    // Warunek typu na wartości typu rt, do której x jest referencją.
    fn cond_code(&mut self, c: &Expr, rt: &Rt, x: &str, cx: &mut Cx) -> String {
        let on = std::mem::replace(&mut self.mut_on, false);
        cx.scopes.push(HashMap::new());
        cx.declare(VALUE, rt.clone(), if rt.copy() { 0 } else { REF });
        let (code, crt) = self.ex(c, cx);
        cx.scopes.pop();
        self.mut_on = on;
        let ok = if crt == Rt::Bool {
            code
        } else {
            format!("matches!({}, V::Bool(true))", coerce(code, &crt, &Rt::Dyn))
        };
        let (amp, star) = if rt.copy() { ("", "*") } else { ("&", "") };
        format!("{{ let {}: {}{} = {}{}; {} }}", v(VALUE), amp, rt.rs(), star, x, ok)
    }

    // Warunek liczony w miejscu jako bool: błąd w nim znaczy to samo, co warunek niespełniony.
    fn cond_ok(&mut self, c: &Expr, rt: &Rt, x: &str, cx: &mut Cx) -> String {
        let code = self.cond_code(c, rt, x, cx);
        if fallible(&code) { format!("matches!((|| -> Result<bool, Ctl> {{ Ok({}) }})(), Ok(true))", code) } else { code }
    }

    // Funkcja r_nazwa sprawdza warunek wyniku, który czyta parametry. Zwraca jej nazwę, dalsze argumenty i kod.
    fn ret_check(&mut self, name: &str, path: &str, d: &FnDecl, prm: &[Rt], brw: &[bool], ret: &Rt) -> Option<((String, String), String)> {
        let r = d.ret.as_ref().filter(|_| !ret.dynamic())?;
        let (_, conds) = outer_cond(r)?;
        let used = type_names(r);
        let mut cx = Cx::new(path, Ret::Plain);
        let (mut decl, mut args) = (String::new(), String::new());
        for ((p, rt), b) in d.params.iter().zip(prm).zip(brw).filter(|((p, _), _)| used.contains(&p.name)) {
            let n = v(&p.name);
            let amp = if rt.copy() { "" } else { "&" };
            cx.declare(&p.name, rt.clone(), if rt.copy() { 0 } else { REF });
            if let (Rt::Dyn, TypeExpr::Name { name: t, cond: None, .. }) = (rt, &p.ty) {
                cx.named.insert(p.name.clone(), t.clone());
            }
            let _ = write!(decl, ", {}: {}{}", n, amp, rt.rs());
            let _ = write!(args, ", {}{}", if *b { "" } else { amp }, n);
        }
        let ok = self.outer_ok(&conds, ret, "&x", &mut cx);
        let t = self.ty(r, &mut cx);
        let f = format!("r_{}", ident(name));
        let wh = q(&format!("{}: result", name));
        let code = format!(
            "\nfn {}(x: {}{}) -> Result<{}, Ctl> {{\n    if {} {{ return Ok(x); }}\n    Err(par::fail(|| fail_conform(to_v(x), &{}, &Wh::S({}))))\n}}\n",
            f,
            ret.rs(),
            decl,
            ret.rs(),
            ok,
            t,
            wh
        );
        Some(((f, args), code))
    }

    // Wywołanie k_N jako warunek; błąd w warunku typu znaczy to samo, co warunek niespełniony, a
    // właściwy komunikat składa fail_conform.
    fn k_ok(&self, k: &str, arg: &str) -> String {
        if self.sure.contains(k) { format!("{}({})", k, arg) } else { format!("matches!({}({}), Ok(true))", k, arg) }
    }

    // Wartość typu from jako wartość typu te (w kompilacji to), z tym samym błędem co conform.
    fn conform_to(&mut self, code: String, from: &Rt, te: &TypeExpr, to: &Rt, wh: &str) -> String {
        if *from == Rt::Int && to.atoms().is_some_and(|a| a.contains(&Rt::Float)) {
            return self.conform_to(format!("({} as f64)", code), &Rt::Float, te, to, wh);
        }
        let t = self.ty_static(te);
        if to.dynamic() {
            return format!("conform(&{}, {}, &{})?", t, coerce(code, from, &Rt::Dyn), wh);
        }
        if compatible(from, to) {
            let c = coerce(code, from, to);
            return match self.check_fn(te, to) {
                None => c,
                Some(k) => {
                    // Opis typu i błąd są w jednej funkcji na typ i miejsce, a tu tylko warunek.
                    let ok = self.k_ok(&k, "&x");
                    let f = format!("(x: {}) -> Ctl {{ par::fail(|| fail_conform(to_v(x), &{}, &{})) }}", to.rs(), t, wh);
                    let id = match self.const_ids.get(&f) {
                        Some(id) => *id,
                        None => self.add_const(f.clone(), |id| format!("#[cold]\n#[inline(never)]\npub fn q_{id:08X}{f}\n")),
                    };
                    format!("{{ let x = {}; if !{} {{ return Err(q_{:08X}(x)); }} x }}", c, ok, id)
                }
            };
        }
        format!("from_v::<{}>(conform(&{}, {}, &{})?)?", to.rs(), t, coerce(code, from, &Rt::Dyn), wh)
    }

    // ---------- typy w runtime ----------

    fn ty_static(&mut self, t: &TypeExpr) -> String {
        let mut cx = Cx::new("", Ret::Plain);
        self.ty(t, &mut cx)
    }

    fn ty(&mut self, t: &TypeExpr, cx: &mut Cx) -> String {
        cx.caps.push(HashSet::new());
        let on = std::mem::replace(&mut self.mut_on, false);
        let raw = self.ty_raw(t, cx);
        self.mut_on = on;
        let caps = cx.pop_caps();
        if caps.is_empty() { self.konst("T", raw) } else { raw }
    }

    fn ty_raw(&mut self, t: &TypeExpr, cx: &mut Cx) -> String {
        match t {
            TypeExpr::Union(xs) => {
                let a: Vec<String> = xs.iter().map(|x| self.ty_raw(x, cx)).collect();
                format!("tunion(vec![{}])", a.join(", "))
            }
            TypeExpr::Name { name, args, cond, .. } => {
                let base = if PRIMS.contains(&name.as_str()) {
                    format!("tp(P::{})", name)
                } else if name == "List" {
                    let e = match args.first() {
                        Some(a) => self.ty_raw(a, cx),
                        None => "tany()".into(),
                    };
                    format!("tlist({})", e)
                } else if name == "Map" {
                    let a: Vec<String> = args.iter().map(|a| self.ty_raw(a, cx)).collect();
                    if a.len() == 2 { format!("tmap({}, {})", a[0], a[1]) } else { "tmap(tany(), tany())".into() }
                } else if CAPS.contains(&name.as_str()) {
                    format!("tcap({})", q(name))
                } else if self.env.is_type(name) {
                    format!("tref({})", q(name))
                } else if self.env.variants.contains_key(name) {
                    format!("tvar({})", q(name))
                } else {
                    "tany()".into()
                };
                match cond {
                    None => base,
                    Some(c) => {
                        let src = format!("{}", t);
                        let mut h = hints_rs(&hints(c));
                        let links = if self.links { links(c) } else { vec![] };
                        if !links.is_empty() {
                            let ls: Vec<String> = links
                                .iter()
                                .map(|l| {
                                    let path: Vec<String> = l.path.iter().map(|f| q(f)).collect();
                                    let to = self.cond_rs(l.to, cx);
                                    format!("Link {{ path: &[{}], len: {}, op: {}, own: {}, to: {} }}", path.join(", "), l.len, q(l.op), l.own, to)
                                })
                                .collect();
                            h = h.replace("..Default", &format!("links: Some(Rc::new(vec![{}])), ..Default", ls.join(", ")));
                        }
                        format!("trefine({}, {}, {}, {})", base, self.cond_rs(c, cx), q(&src), h)
                    }
                }
            }
        }
    }

    // Domknięcie, które liczy `e` dla sprawdzanej wartości.
    fn cond_rs(&mut self, e: &Expr, cx: &mut Cx) -> String {
        cx.caps.push(HashSet::new());
        let refs = cx.refs();
        cx.scopes.push(HashMap::new());
        // Domknięcie warunku ma własne kopie parametrów, także tych przekazanych przez referencję.
        for (n, rt) in refs {
            cx.declare(&n, rt, 0);
        }
        cx.declare(VALUE, Rt::Dyn, 0);
        let body = self.exd(e, cx);
        cx.scopes.pop();
        let caps = cx.pop_caps();
        format!("{{ {}Dc::new(move |{}: V| -> R {{ {}Ok({}) }}) }}", clones(&caps), v(VALUE), clones(&caps), body)
    }

    // ---------- program ----------

    fn types_rs(&mut self, out: &mut String) {
        let env = self.env;
        out.push_str("fn init_types() {\n    init_builtins();\n");
        for (name, (t, f)) in &env.types {
            let mut cx = Cx::new(&f.path, Ret::Plain);
            match &t.body {
                TypeBody::Record(fields) => {
                    let fs: Vec<String> = fields
                        .iter()
                        .map(|fl| format!("({}, {})", q(&fl.name), self.ty_raw(&fl.ty, &mut cx)))
                        .collect();
                    writeln!(out, "    defrec({}, vec![{}]);", q(name), fs.join(", ")).unwrap();
                }
                TypeBody::Rhs(terms) => {
                    let mut alts = vec![];
                    for term in terms {
                        let TypeExpr::Name { name: tn, fields, .. } = term else { continue };
                        if env.is_type(tn) {
                            alts.push(self.ty_raw(term, &mut cx));
                        } else {
                            match fields {
                                Some(fs) => {
                                    let fs: Vec<String> =
                                        fs.iter().map(|fl| format!("({}, {})", q(&fl.name), self.ty_raw(&fl.ty, &mut cx))).collect();
                                    writeln!(out, "    defvar({}, Some(vec![{}]));", q(tn), fs.join(", ")).unwrap();
                                }
                                None => writeln!(out, "    defvar({}, None);", q(tn)).unwrap(),
                            }
                            alts.push(format!("tvar({})", q(tn)));
                        }
                    }
                    let d = if alts.len() == 1 {
                        alts.pop().unwrap()
                    } else {
                        format!("tunion(vec![{}])", alts.join(", "))
                    };
                    writeln!(out, "    defnamed({}, {});", q(name), d).unwrap();
                }
            }
        }
        out.push_str("    init_variants();\n}\n\n");
    }

    // Generuje ciało, aż typy zmiennych przestaną się zmieniać. Zmienna, której typ zmienia się
    // po 8 przebiegach, dostaje V.
    fn infer(&mut self, mk: &dyn Fn() -> Cx, f: &mut dyn FnMut(&mut Self, &mut Cx) -> String) -> String {
        let mut hints: HashMap<usize, Rt> = HashMap::new();
        let mut pass = 0;
        loop {
            let mut cx = mk();
            cx.hints = hints.clone();
            let out = f(self, &mut cx);
            let mut next = hints.clone();
            for (k, t) in &cx.seen {
                let j = match hints.get(k) {
                    Some(h) => join(h, t),
                    None => t.clone(),
                };
                next.insert(*k, j);
            }
            if next == hints {
                return out;
            }
            pass += 1;
            if pass > 8 {
                for (k, t) in next.iter_mut() {
                    if hints.get(k) != Some(t) {
                        *t = Rt::Dyn;
                    }
                }
            }
            hints = next;
        }
    }

    // Każda funkcja ma własne stałe c_N i sprawdzenia k_N, więc nowa stała w jednej funkcji nie zmienia
    // kodu pozostałych.
    fn fns_rs(&mut self) -> Vec<(String, String)> {
        let env = self.env;
        self.kinds.clear();
        let mut units: Vec<_> = env.fns.keys().filter_map(|n| self.fn_rs(n, "", HashSet::new())).collect();
        // Wersje dla `f(x) is Wariant` mogą wołać następne.
        let mut done = HashSet::new();
        while let Some(n) = self.kinds.iter().find(|n| !done.contains(*n)).cloned() {
            let info = &env.fns[&n];
            units.extend(self.fn_rs(&n, KIND, returned_only(info.decl(), info.body().unwrap())));
            done.insert(n);
        }
        units
    }

    // Czy `f(x) is Wariant` może wołać wersję f, która nie buduje zwracanej treści.
    fn has_kind(&mut self, name: &str) -> bool {
        let env = self.env;
        let Some(info) = env.fns.get(name) else { return false };
        let (Some(body), Some(te), Some((_, ret))) = (info.body(), &info.decl().ret, self.sigs.get(name).cloned()) else { return false };
        matches!(ret, Rt::Uni(_))
            && outer_cond(te).is_none()
            && self.check_fn(te, &ret).is_none()
            && !env.fns.contains_key(&format!("{name}{KIND}"))
            && !returned_only(info.decl(), body).is_empty()
    }

    // drop: zmienne, których treści nikt nie potrzebuje.
    fn fn_rs(&mut self, name: &String, tail: &str, drop: HashSet<String>) -> Option<(String, String)> {
        let env = self.env;
        let info = &env.fns[name];
        {
            let body = info.body()?;
            let mut out = String::new();
            let (d, f) = info.imp.unwrap();
            let (prm, ret) = self.sigs[name].clone();
            let brw = self.borrowed[name].clone();
            let params: Vec<String> = d
                .params
                .iter()
                .zip(&prm)
                .zip(&brw)
                .map(|((p, rt), b)| if *b { format!("{}: &{}", v(&p.name), rt.rs()) } else { format!("mut {}: {}", v(&p.name), rt.rs()) })
                .collect();
            writeln!(out, "pub fn f_{}{tail}({}) -> Result<{}, Ctl> {{", ident(name), params.join(", "), ret.rs()).unwrap();
            if self.maps {
                writeln!(out, "{}", par::START).unwrap();
            }
            let path = f.path.clone();
            let mutate = self.mutate.as_ref().is_some_and(|m| m.is_empty() || m.contains(name)) && name != "main" && !info.is_test() && !info.is_foreign();
            let start = self.mutants.len();
            let (chk, chk_code) = self.ret_check(name, &path, d, &prm, &brw, &ret).unzip();
            let mk = || {
                let mut cx = Cx::new(&path, Ret::Conform);
                cx.fname = name.clone();
                cx.drop = drop.clone();
                cx.ret_rt = ret.clone();
                cx.ret_te = if chk.is_some() { d.ret.as_ref().and_then(outer_cond).map(|x| x.0) } else { d.ret.clone() };
                cx.ret_chk = chk.clone();
                cx
            };
            let text = self.infer(&mk, &mut |g, cx| {
                let mut o = String::new();
                for ((p, rt), b) in d.params.iter().zip(&prm).zip(&brw) {
                    cx.declare(&p.name, rt.clone(), if *b { REF } else { 0 });
                    if let (Rt::Dyn, TypeExpr::Name { name: t, cond: None, .. }) = (rt, &p.ty) {
                        cx.named.insert(p.name.clone(), t.clone());
                    }
                    let wh = format!("Wh::S({})", q(&format!("{}: parameter {}", name, p.name)));
                    if rt.dynamic() {
                        let t = g.ty(&p.ty, cx);
                        writeln!(o, "    {} = conform(&{}, {}, &{})?;", v(&p.name), t, v(&p.name), wh).unwrap();
                    } else {
                        let n = v(&p.name);
                        let at = if *b { n.clone() } else { format!("&{}", n) };
                        let outer = outer_cond(&p.ty);
                        let te = outer.as_ref().map_or(&p.ty, |x| &x.0);
                        if let Some(k) = g.check_fn(te, rt) {
                            let t = g.ty_static(te);
                            let ok = g.k_ok(&k, &at);
                            writeln!(o, "    if !{} {{ return Err(par::fail(|| fail_conform(to_v({}.clone()), &{}, &{}))); }}", ok, n, t, wh).unwrap();
                        }
                        if let Some((_, conds)) = &outer {
                            let ok = g.outer_ok(conds, rt, &at, cx);
                            let t = g.ty(&p.ty, cx);
                            writeln!(o, "    if !{} {{ return Err(par::fail(|| fail_conform(to_v({}.clone()), &{}, &{}))); }}", ok, n, t, wh).unwrap();
                        }
                    }
                }
                if ret.dynamic() {
                    let t = match &d.ret {
                        Some(r) => g.ty(r, cx),
                        None => "tany()".into(),
                    };
                    writeln!(o, "    let rt: &T = &{};", t).unwrap();
                    writeln!(o, "    let rtn: &str = {};", q(&format!("{}: result", name))).unwrap();
                }
                // Najpierw wersja z połączonymi pętlami (fuse.rs). Błąd liczy się od nowa, po kolei.
                let fused = format!("{name}{}", crate::fuse::TAIL);
                if let Some(to) = g.borrowed.get(&fused).filter(|_| env.fns.contains_key(&fused) && !ret.dynamic()) {
                    let args: Vec<String> = d.params.iter().zip(&brw).zip(to).map(|((p, mine), its)| match (mine, its) {
                        (true, true) => v(&p.name),
                        (false, true) => format!("&{}", v(&p.name)),
                        _ => format!("{}.clone()", v(&p.name)),
                    }).collect();
                    writeln!(o, "    if let Ok(x) = f_{}({}) {{ return Ok(x); }}", ident(&fused), args.join(", ")).unwrap();
                }
                // Każdy przebieg infer generuje ciało od nowa, więc i mutanty numeruje od nowa.
                g.mutants.truncate(start);
                g.mut_on = mutate;
                g.block(body, cx, &mut o, 1);
                g.mut_on = false;
                if ret.dynamic() {
                    o.push_str("    Ok(V::Unit)\n");
                } else {
                    // Nieosiągalne: ciało zawsze kończy się return.
                    o.push_str("    Err(Ctl::Type(String::new()))\n");
                }
                o
            });
            if tiny(body) && name != "main" {
                out.insert_str(0, "#[inline]\n");
            }
            out.push_str(&text);
            out.push_str("}\n");
            out.push_str(&chk_code.unwrap_or_default());
            Some((format!("f_{}{tail}", ident(name)), out))
        }
    }

    // Cały program testów bez runtime.
    pub fn tests_program(&mut self, project: &Project, test_res: &[String]) -> Program {
        self.prepare(project);
        let mut out = String::new();
        unions::reset();
        self.links = true;
        self.types_rs(&mut out);
        self.links = false;
        if crate::rustlib::used(project) {
            out.push_str(&crate::rustlib::glue(self.env));
        }
        let mut units = self.fns_rs();
        let cases = cases(self.env, project);
        let mut tests: Vec<String> = vec![];
        for (n, c) in cases.iter().enumerate() {
            let mut gens = "None".to_string();
            if c.random() {
                let mut arms = vec![];
                let mut cx = Cx::new(&c.file, Ret::Test);
                // Typ może odwoływać się do wcześniejszych parametrów, czyli do wylosowanych już wartości.
                let mut seen = String::new();
                for (i, p) in c.params.iter().enumerate() {
                    self.links = true;
                    let t = self.ty(&p.ty, &mut cx);
                    self.links = false;
                    arms.push(format!("{} => {{ {}Some(({}, {}.clone())) }}", i, seen, q(&p.name), t));
                    cx.declare(&p.name, Rt::Dyn, 0);
                    let _ = write!(seen, "let {} = p[{}].clone(); ", v(&p.name), i);
                }
                writeln!(out, "fn g_{}(i: usize, p: &[V]) -> Option<(&'static str, T)> {{ match i {{ {} _ => None }} }}", n, arms.concat()).unwrap();
                gens = format!("Some(&g_{})", n);
            }
            let body = match c.kind {
                "result" => self.result_fn(c),
                _ => self.test_fn(&c.file, c.stmts, test_res, &c.params) + "    Ok(V::Unit)\n",
            };
            writeln!(out, "fn t_{}(r: &Res, p: &[V]) -> R {{\n{}}}\n", n, body).unwrap();
            tests.push(format!(
                "Test {{ kind: {}, fname: {}, file: {}, line: {}, src: {}, gens: {}, run: &t_{} }}",
                q(c.kind),
                q(&c.fname),
                q(&c.file),
                c.line,
                q(&c.src),
                gens,
                n
            ));
        }
        let main = if crate::check::runs_main(self.env, &cases) {
            let args: Vec<String> = self.env.fns["main"].decl().params.iter().map(|p| format!("res(r, {})?", q(&p.name))).collect();
            format!("Some(&|r| f_main({}).map(to_v))", args.join(", "))
        } else {
            "None".into()
        };
        writeln!(out, "fn tests() -> Vec<Test> {{\n    vec![\n        {}\n    ]\n}}\n", tests.join(",\n        ")).unwrap();
        out.push_str(&spec_rs(project, self.env, "resources.test", &[]));
        writeln!(
            out,
            "\nfn main() {{\n    on_stack(cfg!(panic = \"abort\"), || {{\n        init_types();\n        run_tests(tests(), spec(), {}, {});\n    }});\n}}",
            main, project.cases
        )
        .unwrap();
        self.shapes_rs(&mut out);
        units.push(self.consts_unit());
        Program { root: out, units }
    }

    // Program dla `sowa build` i `sowa run --release`: main dostaje zasoby z [resources] w kolejności parametrów.
    pub fn main_program(&mut self, project: &Project, fakes: &[String], goal: crate::rust::Goal) -> Program {
        self.prepare(project);
        let mut out = String::new();
        unions::reset();
        self.types_rs(&mut out);
        let names = crate::check::resource_names(project, "resources");
        let spec = spec_rs(project, self.env, "resources", fakes);
        if crate::rustlib::used(project) {
            out.push_str(&crate::rustlib::glue(self.env));
        }
        let server = spec.contains("mk: mk_server") && goal == crate::rust::Goal::Usual;
        self.par = !matches!(crate::rust::kind(&(out.clone() + &spec), goal), "unwind" | "wasm");
        self.maps = self.par || server;
        let mut units = self.fns_rs();
        (self.par, self.maps) = (false, false);
        let args: Vec<String> = names.iter().map(|n| format!("res(r, {})?", q(n))).collect();
        out.push_str(&spec);
        // Bez [program] kod programu jest taki jak bez limitów, a bez `processes`, `log` i `max_body_mb` taki jak bez ustawień serwera.
        let setup = match crate::project::server_setup(&project.toml) {
            [0, 0, 0] => String::new(),
            [n, quiet, body] => format!("    server_setup({}, {}, {});\n", n, quiet == 1, body),
        };
        let limits = match crate::project::program_limits(&project.toml, &mut vec![]) {
            [0, 0, 0] => String::new(),
            [s, m, r] => format!("        program_limits({}, {}, {});\n", s, m, r),
        };
        // Biblioteka nie ma main: strona woła tylko jej funkcje.
        let main = match self.env.fns.contains_key("main") {
            true => format!("f_main({}).map(to_v)", args.join(", ")),
            false => "Ok(V::Unit)".into(),
        };
        writeln!(
            out,
            "\nfn main() {{\n{}    on_stack(cfg!(panic = \"abort\"), || {{\n        init_types();\n{}        run_main(&|r| {}, spec());\n    }});\n}}",
            setup,
            limits,
            main
        )
        .unwrap();
        if goal == crate::rust::Goal::Wasm {
            self.js_rs(project, &mut out);
        }
        self.shapes_rs(&mut out);
        units.push(self.consts_unit());
        par::settle(self.env, &out, &mut units);
        if server && units.iter().any(|(_, c)| c.contains("par::map(")) {
            out.insert_str(0, crate::rust::MAPS);
        }
        Program { root: out, units }
    }

    // Ciało testu: zasoby, parametry property i instrukcje.
    fn test_fn(&mut self, file: &str, stmts: &[Stmt], test_res: &[String], params: &[&Param]) -> String {
        let mk = || Cx::new(file, Ret::Test);
        self.infer(&mk, &mut |g, cx| {
            let mut out = String::new();
            for (i, p) in params.iter().enumerate() {
                cx.declare(&p.name, Rt::Dyn, 0);
                writeln!(out, "    let mut {} = p[{}].clone();", v(&p.name), i).unwrap();
            }
            out.push_str(&g.test_body(stmts, cx, test_res));
            out
        })
    }

    // Warunek wyniku: wywołanie funkcji z wylosowanymi parametrami.
    fn result_fn(&mut self, c: &Case) -> String {
        let ret = self.env.fns[&c.fname].decl().ret.as_ref().unwrap();
        let args = c.params.iter().map(|p| Arg { name: None, value: Expr { kind: ExprKind::Ident(p.name.clone()), line: c.line } }).collect();
        let call = Expr { kind: ExprKind::Call { name: c.fname.clone(), args }, line: c.line };
        let mk = || Cx::new(&c.file, Ret::Test);
        self.infer(&mk, &mut |g, cx| {
            let mut out = String::new();
            for (i, p) in c.params.iter().enumerate() {
                cx.declare(&p.name, Rt::Dyn, 0);
                writeln!(out, "    let mut {} = p[{}].clone();", v(&p.name), i).unwrap();
            }
            let t = g.ty(ret, cx);
            writeln!(out, "    hit(&{}, {})", t, g.exd(&call, cx)).unwrap();
            out
        })
    }

    fn test_body(&mut self, stmts: &[Stmt], cx: &mut Cx, test_res: &[String]) -> String {
        let mut out = String::new();
        let used = block_names(stmts);
        for r in test_res {
            if used.contains(r) && !cx.has(r) {
                cx.declare(r, Rt::Dyn, 0);
                writeln!(out, "    let mut {} = res(r, {})?;", v(r), q(r)).unwrap();
            }
        }
        cx.steps = true;
        for s in stmts {
            self.stmt(s, cx, &mut out, 1);
        }
        out
    }

    fn assertion(&mut self, expr: &Expr, cx: &mut Cx) -> String {
        let src = q(&expr.to_string());
        match &expr.kind {
            ExprKind::Bin { op: "==", l, r } => {
                let a = self.exd(l, cx);
                let b = self.exd(r, cx);
                format!("check_eq({}, {}, {})?;", a, b, src)
            }
            ExprKind::Is { e, ty, neg } => {
                let a = self.exd(e, cx);
                let t = self.ty(ty, cx);
                format!("check_is({}, &{}, {}, {})?;", a, t, neg, src)
            }
            _ => {
                let check = if self.env.no_result(expr) { "check_done" } else { "check" };
                let a = self.exd(expr, cx);
                format!("{}({}, {})?;", check, a, src)
            }
        }
    }

    // ---------- instrukcje ----------

    fn block(&mut self, stmts: &[Stmt], cx: &mut Cx, out: &mut String, ind: usize) {
        cx.scopes.push(HashMap::new());
        for s in stmts {
            self.stmt(s, cx, out, ind);
        }
        cx.scopes.pop();
    }

    // Wyjście z funkcji z wartością: return, `try` i `or return`.
    fn ret_code(&mut self, cx: &mut Cx, code: String, rt: &Rt, err: bool) -> String {
        cx.leaves();
        match cx.ret {
            Ret::Conform if cx.ret_rt.dynamic() => {
                format!("return conform(&rt, {}, &Wh::S(rtn));", coerce(code, rt, &Rt::Dyn))
            }
            Ret::Conform => {
                let wh = format!("Wh::S({})", q(&format!("{}: result", cx.fname)));
                let te = cx.ret_te.clone().unwrap();
                let to = cx.ret_rt.clone();
                let c = self.conform_to(code, rt, &te, &to, &wh);
                match &cx.ret_chk {
                    Some((f, args)) => format!("return {}({}{});", f, c, args),
                    None => format!("return Ok({});", c),
                }
            }
            Ret::Plain => {
                cx.rets.push(rt.clone());
                format!("return Ok({});", coerce(code, rt, &cx.ret_rt))
            }
            Ret::Keep => format!("return Ok(Some({}));", coerce(code, rt, &cx.ret_rt)),
            Ret::Test if !err => format!("return Ok({});", coerce(code, rt, &Rt::Dyn)),
            Ret::Test | Ret::TestThrow => format!("return Err(Ctl::Ret({}));", coerce(code, rt, &Rt::Dyn)),
        }
    }

    // Wyjście przez `try` z błędem. Z lambdy wychodzi on osobno, żeby transakcja mogła cofnąć zmiany.
    fn try_code(&mut self, cx: &mut Cx, code: String, rt: &Rt) -> String {
        if cx.ret != Ret::Plain {
            return self.ret_code(cx, code, rt, true);
        }
        cx.leaves();
        format!("return Err(Ctl::Tried({}));", coerce(code, rt, &Rt::Dyn))
    }

    fn stmt(&mut self, s: &Stmt, cx: &mut Cx, out: &mut String, ind: usize) {
        let pad = "    ".repeat(ind);
        if let Some(line) = self.before.get(&stmt_key(s)) {
            writeln!(out, "{pad}{line}").unwrap();
        }
        if self.skip.contains(&stmt_key(s)) {
            return;
        }
        self.par_before(s, cx, out, &pad);
        self.stmt_code(s, cx, out, ind);
        self.par_after(s, cx, out, &pad);
    }

    fn stmt_code(&mut self, s: &Stmt, cx: &mut Cx, out: &mut String, ind: usize) {
        let pad = "    ".repeat(ind);
        match s {
            Stmt::Set { name, is_var, expr, .. } => {
                if let Some(code) = self.set_view(name, expr, cx) {
                    writeln!(out, "{}{{ {} }}", pad, code).unwrap();
                    return;
                }
                let (e, et) = self.ex(expr, cx);
                match cx.get(name) {
                    Some((vt, key)) if !*is_var => {
                        cx.observe(key, &et);
                        if et == vt && cx.drop.contains(name) && !fallible(&e) {
                            return;
                        }
                        let when = if self.last.contains(&stmt_key(s)) { "if it + 1 == hi { " } else { "" };
                        let end = if when.is_empty() { "" } else { " }" };
                        writeln!(out, "{}{}{} = {};{}", pad, when, v(name), coerce(e, &et, &vt), end).unwrap();
                    }
                    None if self.ref_lets.contains(&stmt_key(s)) && !et.dynamic() && !et.copy() && e.starts_with("at_(") => {
                        writeln!(out, "{}let {}: &{} = {};", pad, v(name), et.rs(), ref_arg(&e)).unwrap();
                        cx.declare(name, et, REF);
                    }
                    None if self.field_lets.contains(&stmt_key(s))
                        && !et.dynamic()
                        && !et.copy()
                        && !self.memo.contains_key(&stmt_key(s))
                        && clone_path(&e).is_some() =>
                    {
                        writeln!(out, "{}let {}: &{} = {};", pad, v(name), et.rs(), by_ref(&e)).unwrap();
                        cx.declare(name, et, REF);
                    }
                    _ => {
                        let key = stmt_key(s);
                        let e = match self.memo.get(&key) {
                            Some(m) if !et.dynamic() => format!("{m}.get(it, || Ok({e}))?"),
                            _ => e,
                        };
                        let dt = cx.hints.get(&key).cloned().unwrap_or_else(|| et.clone());
                        cx.observe(key, &et);
                        writeln!(out, "{}let mut {}: {} = {};", pad, v(name), dt.rs(), coerce(e, &et, &dt)).unwrap();
                        cx.declare(name, dt, key);
                    }
                }
            }
            Stmt::Return { expr, .. } => {
                if let (Ret::Keep, Some(Expr { kind: ExprKind::Ident(n), .. })) = (cx.ret, expr) {
                    if cx.keep.as_ref() == Some(n) && cx.get(n).map(|x| x.0) == Some(cx.ret_rt.clone()) {
                        writeln!(out, "{}{{ std::mem::forget({}); return Ok(None); }}", pad, v(n)).unwrap();
                        return;
                    }
                }
                let (e, et) = match expr {
                    Some(e) => self.ex(e, cx),
                    None => ("V::Unit".into(), Rt::Dyn),
                };
                let r = self.ret_code(cx, e, &et, cx.ret == Ret::TestThrow);
                writeln!(out, "{}{}", pad, r).unwrap();
            }
            Stmt::Expr { expr, .. } if cx.steps => {
                let c = self.assertion(expr, cx);
                writeln!(out, "{}{}", pad, c).unwrap();
            }
            Stmt::Expr { expr, .. } => {
                let (e, _) = self.ex(expr, cx);
                writeln!(out, "{}{};", pad, e).unwrap();
            }
            Stmt::If { cond, then, els, .. } => {
                let (c, ct) = self.ex(cond, cx);
                writeln!(out, "{}if {} {{", pad, bool_code(c, &ct)).unwrap();
                self.block(then, cx, out, ind + 1);
                if let Some(e) = els {
                    writeln!(out, "{}}} else {{", pad).unwrap();
                    self.block(e, cx, out, ind + 1);
                }
                writeln!(out, "{}}}", pad).unwrap();
            }
            Stmt::While { cond, body, .. } => {
                if let Some(code) = self.copy_loop(cond, body, cx).or_else(|| self.skip_loop(cond, body, cx)) {
                    writeln!(out, "{}{}", pad, code).unwrap();
                    return;
                }
                if let Some(code) = self.seek_loop(cond, body, cx) {
                    writeln!(out, "{}{}", pad, code).unwrap();
                }
                if let Some(code) = self.run_loop(cond, body, cx) {
                    writeln!(out, "{}{}", pad, code).unwrap();
                }
                let split = self.par_loop(s, cx, out, ind);
                let (c, ct) = self.ex(cond, cx);
                let c = bool_code(c, &ct);
                let views = if split { vec![] } else { self.views(cond, body, cx) };
                let sets = views.iter().any(|x| x.2);
                if sets {
                    writeln!(out, "{}if {} {{", pad, c).unwrap();
                } else if !views.is_empty() {
                    writeln!(out, "{}{{", pad).unwrap();
                }
                for (n, el, sets) in &views {
                    let x = v(n);
                    if *sets {
                        writeln!(out, "{}let {x}: &mut [{el}] = view_mut(&mut {x});", pad).unwrap();
                    } else {
                        writeln!(out, "{}let {x}: &[{el}] = view(&{x});", pad).unwrap();
                    }
                    cx.views.insert(n.clone(), *sets);
                }
                let turn = match self.maps {
                    true => par::turn(body, self.until(cond, body, cx), cx, self.env),
                    false => par::Turn::none(),
                };
                let (ask, legs) = (&turn.start, |f: fn(&str) -> String| turn.line(f));
                // Gdy pętla zmienia listę, warunek sprawdza się przed nią i na końcu obrotu: liczy się tyle samo
                // razy co w `while`, a zmienne z ciała są już poza zakresem.
                let whole = |body: &str| match sets {
                    true => {
                        let (open, close) = (legs(|_| "loop {".into()), legs(|leg| format!("if !({leg}) {{ break; }} }}")));
                        format!("{pad}loop {{\n{ask}{open}{{\n{body}{pad}}}\n{close}{pad}if !({c}) {{ break; }}\n{pad}}}\n")
                    }
                    false => {
                        let (open, close) = (legs(|leg| format!("while {leg} {{")), legs(|_| "}".into()));
                        format!("{pad}while {c} {{\n{ask}{open}{body}{close}{pad}}}\n")
                    }
                };
                let mut code = String::new();
                self.block(body, cx, &mut code, ind + 1);
                let steps = if split { None } else { self.steps(cond, body, &code, cx) };
                match steps {
                    None => out.push_str(&whole(&code)),
                    Some(s) if s.guard.is_empty() => out.push_str(&whole(&s.body)),
                    Some(_) if views.is_empty() => out.push_str(&whole(&code)),
                    Some(s) => write!(out, "{pad}if {} {{\n{}{pad}}} else {{\n{}{pad}}}\n", s.guard, whole(&s.body), whole(&code)).unwrap(),
                }
                if !views.is_empty() {
                    writeln!(out, "{}}}", pad).unwrap();
                }
                for (n, ..) in &views {
                    cx.views.remove(n);
                }
                if split {
                    par::end(out);
                }
            }
            Stmt::For { var, iter, body, .. } => {
                if let Some((m, tried)) = iter.lines_call() {
                    return self.for_lines(s, var, m, tried, body, cx, out, ind);
                }
                let split = self.par_loop(s, cx, out, ind);
                let (it, irt) = self.ex(iter, cx);
                if let Some(code) = if split { None } else { self.for_views(s, &it, &irt, cx, ind) } {
                    out.push_str(&code);
                    return;
                }
                let t = cx.tmp();
                let et = match &irt {
                    Rt::List(e) => {
                        match it.strip_prefix("chars_(") {
                            // Własna kopia napisu (bez kopiowania znaków), bo pętla może zmieniać zmienną.
                            Some(x) if matches!(&iter.kind, ExprKind::Call { name, .. } if name == "chars") => {
                                writeln!(out, "{}for {} in each_(&Str::clone({}) {{", pad, t, x).unwrap()
                            }
                            // Tak samo kawałki ze split, gdy pętla nie zmienia ani nie przenosi tekstu i separatora.
                            None if it.starts_with("split_(")
                                && matches!(&iter.kind, ExprKind::Call { name, .. } if name == "split")
                                && self.fixed_in(iter, body) =>
                            {
                                if let Some(then) = only_branch(body, var).filter(|_| !only_empty(body, var)) {
                                    self.before.insert(stmt_key(&then[0]), format!("let mut {}: Str = {t}.piece();", v(var)));
                                    writeln!(out, "{pad}match pieces_({} {{ mut {t} => while {t}.step() {{", &it["split_(".len()..]).unwrap();
                                    let key = stmt_key(s);
                                    cx.observe(key, &Rt::Str);
                                    cx.scopes.push(HashMap::new());
                                    cx.declare(var, Rt::Str, key);
                                    self.block(body, cx, out, ind + 1);
                                    cx.scopes.pop();
                                    // Tę samą pętlę generator może pisać jeszcze raz, inaczej.
                                    self.before.remove(&stmt_key(&then[0]));
                                    writeln!(out, "{pad}}}}}").unwrap();
                                    if split {
                                        par::end(out);
                                    }
                                    return;
                                }
                                let f = if only_empty(body, var) { "holes_" } else { "pieces_" };
                                writeln!(out, "{}for {} in {}({} {{", pad, t, f, &it["split_(".len()..]).unwrap()
                            }
                            // Parametr przez referencję nie zmienia się w pętli.
                            _ => {
                                let it = if it.starts_with("(*v_") { by_ref(&it) } else { it };
                                writeln!(out, "{}for {} in ({}).iter() {{", pad, t, it).unwrap()
                            }
                        }
                        (**e).clone()
                    }
                    _ => {
                        writeln!(out, "{}for {} in iter_({})?.iter() {{", pad, t, coerce(it, &irt, &Rt::Dyn)).unwrap();
                        Rt::Dyn
                    }
                };
                self.for_body(s, var, &t, &et, irt.strs(), body, cx, out, ind);
                writeln!(out, "{}}}", pad).unwrap();
                if split {
                    par::end(out);
                }
            }
            Stmt::Match { subjects, arms, line } => {
                let (mut subs, mut codes) = (vec![], vec![]);
                writeln!(out, "{}{{", pad).unwrap();
                let text = matches!(&subjects[..], [_])
                    && arms.iter().all(|a| matches!(&a.pats[..], [Pat::Str(_)] | [Pat::Wild]));
                for sub in subjects {
                    let t = cx.tmp();
                    let (e, et) = self.ex(sub, cx);
                    if text && et == Rt::Str {
                        self.match_str(&e, arms, *line, cx, out, ind + 1);
                        writeln!(out, "{}}}", pad).unwrap();
                        return;
                    }
                    if subjects.len() == 1 && self.match_uni(sub, &e, &et, arms, *line, cx, out, ind + 1) {
                        writeln!(out, "{}}}", pad).unwrap();
                        return;
                    }
                    codes.push((t, e, et));
                }
                if subjects.len() > 1 && self.match_many(subjects, &codes, arms, *line, cx, out, ind + 1) {
                    writeln!(out, "{}}}", pad).unwrap();
                    return;
                }
                for (t, e, et) in codes {
                    writeln!(out, "{}    let {} = {};", pad, t, coerce(e, &et, &Rt::Dyn)).unwrap();
                    subs.push(t);
                }
                let table = str_table(arms);
                if !table.is_empty() {
                    writeln!(out, "{}    static TABLE: &str = {};", pad, table_text(&table)).unwrap();
                    let r = self.ret_code(cx, "Str::lit(x)".into(), &Rt::Str, cx.ret == Ret::TestThrow);
                    writeln!(out, "{}    if let Some(x) = find_str(&{}, TABLE) {{ {} }}", pad, subs[0], r).unwrap();
                    writeln!(out, "{}    if false {{}}", pad).unwrap();
                }
                let mut first = table.is_empty();
                for arm in arms {
                    if matches!(str_arm(arm), Some((k, Some(_))) if table.contains_key(k)) {
                        continue;
                    }
                    let mut conds = vec![];
                    let mut binds = vec![];
                    let all_wild = arm.pats.len() == 1 && matches!(arm.pats[0], Pat::Wild);
                    if !all_wild {
                        for (p, s) in arm.pats.iter().zip(subs.iter()) {
                            self.pat(p, s, cx, &mut conds, &mut binds);
                        }
                    }
                    let c = if conds.is_empty() { "true".to_string() } else { conds.join(" && ") };
                    writeln!(out, "{}    {}if {} {{", pad, if first { "" } else { "else " }, c).unwrap();
                    first = false;
                    cx.scopes.push(HashMap::new());
                    let mut set = HashSet::new();
                    if binds.iter().any(|b| b.2) {
                        assigned(&arm.body, &mut set);
                    }
                    for (n, acc, float) in &binds {
                        if *float && !set.contains(n) {
                            writeln!(out, "{}        let mut {}: f64 = from_v({}.clone())?;", pad, v(n), acc).unwrap();
                            cx.declare(n, Rt::Float, 0);
                            continue;
                        }
                        let val = format!("{}.clone()", acc);
                        let val = if *float { format!("widen({})", val) } else { val };
                        writeln!(out, "{}        let mut {} = {};", pad, v(n), val).unwrap();
                        cx.declare(n, Rt::Dyn, 0);
                    }
                    for p in &arm.pats {
                        if let Pat::Name { name, bind: Some(b) } = p {
                            cx.named.insert(b.clone(), name.clone());
                        }
                    }
                    self.block(&arm.body, cx, out, ind + 2);
                    cx.scopes.pop();
                    writeln!(out, "{}    }}", pad).unwrap();
                }
                let vals: Vec<String> = subs.iter().map(|s| format!("{}.clone()", s)).collect();
                writeln!(
                    out,
                    "{}    else {{ return Err(par::fail(|| nomatch(vec![{}], {}, {}))); }}",
                    pad,
                    vals.join(", "),
                    q(&cx.file),
                    line
                )
                .unwrap();
                writeln!(out, "{}}}", pad).unwrap();
            }
        }
    }

    // `while i < koniec` z ciałem `out = out + at(xs, i)` (albo `+ [at(xs, i)]`) i `i = i + 1`: wycinek
    // listy napisów jednym kopiowaniem. Koniec nie może zależeć od out ani od i.
    fn copy_loop(&mut self, cond: &Expr, body: &[Stmt], cx: &mut Cx) -> Option<String> {
        let CopyLoop { out, i, old, list, from, xs, end } = copy_loop(cond, body, self.env)?;
        if self.mut_on {
            return None;
        }
        let strs = Rt::List(Box::new(Rt::Str));
        let ot = if list { strs.clone() } else { Rt::Str };
        let var = |n: &str, rt: &Rt| cx.get(n).filter(|(t, k)| t == rt && *k != REF).map(|(_, k)| k);
        let (ok, ik) = (var(out, &ot)?, var(i, &Rt::Int)?);
        if !self.moves.contains(&key(old)) || cx.get(xs)?.0 != strs {
            return None;
        }
        let (e, et) = self.ex(end, cx);
        if et != Rt::Int {
            return None;
        }
        let from = by_ref(&self.ex(from, cx).0);
        for n in [out, i] {
            cx.used(n);
        }
        cx.observe(ok, &ot);
        cx.observe(ik, &Rt::Int);
        Some(if list {
            format!("{o} = sapp({o}, srange({}, &mut {}, {})?);", from, v(i), e, o = v(out))
        } else {
            format!("{o} = scut({o}, {}, &mut {}, {})?;", from, v(i), e, o = v(out))
        })
    }

    // `while i < len(xs)` albo `while i >= 0` z ciałem `if at(xs, i) == x`, które kończy się przez return,
    // i krokiem o 1: od razu numer tego elementu, a potem ta sama pętla. Obroty, które omija, nic nie robią.
    fn seek_loop(&mut self, cond: &Expr, body: &[Stmt], cx: &mut Cx) -> Option<String> {
        let [Stmt::If { cond: test, then, els: None, .. }, Stmt::Set { name: next, is_var: false, expr: step, .. }] = body else { return None };
        let ident = |e: &Expr| if let ExprKind::Ident(n) = &e.kind { Some(n.clone()) } else { None };
        let ExprKind::Bin { op: more, l: i, r: end } = &cond.kind else { return None };
        let ExprKind::Bin { op: go, l: from, r: one } = &step.kind else { return None };
        let i = ident(i)?;
        if self.mut_on || cx.par.is_some() || *next != i || ident(from).as_ref() != Some(&i) || !matches!(one.kind, ExprKind::Int(1)) {
            return None;
        }
        let ExprKind::Bin { op: "==", l, r } = &test.kind else { return None };
        let list = |e: &Expr| match &e.kind {
            ExprKind::Call { name, args } if name == "at" => match &args[..] {
                [xs, k] if xs.name.is_none() && k.name.is_none() && ident(&k.value).as_ref() == Some(&i) => ident(&xs.value),
                _ => None,
            },
            _ => None,
        };
        let (xs, x) = match (list(l), list(r)) {
            (Some(xs), None) => (xs, r),
            (None, Some(xs)) => (xs, l),
            _ => return None,
        };
        let back = match (*more, *go, &end.kind) {
            (">=", "-", ExprKind::Int(0)) => true,
            ("<", "+", ExprKind::Call { name, args }) if name == "len" => {
                if !matches!(&args[..], [a] if a.name.is_none() && ident(&a.value).as_ref() == Some(&xs)) {
                    return None;
                }
                false
            }
            _ => return None,
        };
        let own = |n: &String| *n != i && *n != xs && cx.get(n).is_some_and(|x| x.0 == Rt::Str);
        let plain = matches!(&x.kind, ExprKind::Str(_)) || matches!(&x.kind, ExprKind::Ident(n) if own(n));
        if !plain || !matches!(then.last(), Some(Stmt::Return { .. })) || ["len", "at"].iter().any(|f| self.env.fns.contains_key(*f)) {
            return None;
        }
        if cx.get(&xs)?.0 != Rt::List(Box::new(Rt::Str)) || !cx.get(&i).is_some_and(|(t, k)| t == Rt::Int && k != REF) {
            return None;
        }
        let code = |n: &str, cx: &Cx| if cx.get(n).is_some_and(|x| x.1 == REF) { format!("&*{}", v(n)) } else { format!("&{}", v(n)) };
        let x = match &x.kind {
            ExprKind::Str(s) => q(s),
            ExprKind::Ident(n) => code(n, cx),
            _ => return None,
        };
        let xs = code(&xs, cx);
        cx.used(&i);
        Some(format!("{i} = seek({xs}, {i}, {back}, {x});", i = v(&i)))
    }

    // `while i < len(xs) && warunek` z samym `i = i + 1`, gdy warunek czyta i tylko w at(xs, i): pętla po
    // elementach listy napisów.
    fn skip_loop(&mut self, cond: &Expr, body: &[Stmt], cx: &mut Cx) -> Option<String> {
        let ExprKind::Bin { op: "&&", l: more, r: test } = &cond.kind else { return None };
        let ExprKind::Bin { op: "<", l: i, r: end } = &more.kind else { return None };
        let (ExprKind::Ident(i), ExprKind::Call { name: len, args }) = (&i.kind, &end.kind) else { return None };
        let ([Stmt::Set { name: next, is_var: false, expr: step, .. }], [xs]) = (body, &args[..]) else { return None };
        let ExprKind::Bin { op: "+", l, r } = &step.kind else { return None };
        let is_i = |e: &Expr| matches!(&e.kind, ExprKind::Ident(x) if x == i);
        if self.mut_on || next != i || !is_i(l) || !matches!(r.kind, ExprKind::Int(1)) || len != "len" || xs.name.is_some() {
            return None;
        }
        let ExprKind::Ident(list) = &xs.value.kind else { return None };
        if ["len", "at", "contains"].iter().any(|f| self.env.fns.contains_key(*f)) {
            return None;
        }
        if cx.get(list)?.0 == Rt::Bytes {
            return self.skip_run(i, &xs.value, test, cx);
        }
        if cx.get(list)?.0 != Rt::List(Box::new(Rt::Str)) {
            return None;
        }
        let ik = cx.get(i).filter(|(t, k)| *t == Rt::Int && *k != REF)?.1;
        let item = first_at(test, list, i)?;
        let mut names = vec![];
        if !reads(test, &mut names) || names.iter().filter(|n| **n == i).count() != 1 {
            return None;
        }
        let from = by_ref(&self.ex(&xs.value, cx).0);
        let t = cx.tmp();
        self.item = Some((key(item), t.clone()));
        let (c, ct) = self.ex(test, cx);
        self.item = None;
        cx.used(i);
        cx.observe(ik, &Rt::Int);
        let test = format!("|{t}: Str| Ok({})", bool_code(c, &ct));
        // Bez innych zmiennych wynik zależy tylko od znaku, więc dla znaków ASCII można go zapamiętać.
        Some(match &names[..] {
            [_, _] => format!("{{ static ASCII: Table = table(); {i} = skip_ascii({from}, {i}, &ASCII, {test})?; }}", i = v(i)),
            _ => format!("{i} = skip_({from}, {i}, {test})?;", i = v(i)),
        })
    }

    // Czy blok nie zmienia ani nie przenosi żadnej zmiennej z wyrażenia.
    fn fixed_in(&self, e: &Expr, body: &[Stmt]) -> bool {
        let mut set = HashSet::new();
        assigned(body, &mut set);
        expr_names(e).iter().all(|n| !set.contains(n) && !moved_any(body, n, &self.moves))
    }

    // Obrót pętli `for`: t to element, własny albo przez referencję.
    #[allow(clippy::too_many_arguments)]
    fn for_body(&mut self, s: &Stmt, var: &str, t: &str, et: &Rt, own: bool, body: &[Stmt], cx: &mut Cx, out: &mut String, ind: usize) {
        let (pad, key) = ("    ".repeat(ind), stmt_key(s));
        let dt = cx.hints.get(&key).cloned().unwrap_or_else(|| et.clone());
        cx.observe(key, et);
        // Element, którego ciało pętli nie zmienia ani nie przenosi, jest czytany przez referencję.
        let mut set = HashSet::new();
        assigned(body, &mut set);
        let by_ref =
            dt == *et && !own && !et.dynamic() && !et.copy() && !set.contains(var) && !moved_any(body, var, &self.moves);
        if own {
            writeln!(out, "{}    let mut {}: {} = {};", pad, v(var), dt.rs(), coerce(t.to_string(), et, &dt)).unwrap();
        } else if by_ref {
            writeln!(out, "{}    let {}: &{} = {};", pad, v(var), et.rs(), t).unwrap();
        } else {
            writeln!(out, "{}    let mut {}: {} = {};", pad, v(var), dt.rs(), coerce(format!("{}.clone()", t), et, &dt))
                .unwrap();
        }
        cx.scopes.push(HashMap::new());
        cx.declare(var, dt, if by_ref { REF } else { key });
        self.block(body, cx, out, ind + 1);
        cx.scopes.pop();
    }

    // `match` na napisie: krótkie wzorce to pary liczb (key_of w runtime.rs), z których Rust robi skok.
    fn match_str(&mut self, sub: &str, arms: &[Arm], line: usize, cx: &mut Cx, out: &mut String, ind: usize) {
        let pad = "    ".repeat(ind);
        let t = cx.tmp();
        writeln!(out, "{}let {}: &Str = {};", pad, t, ref_arg(sub)).unwrap();
        let table = str_table(arms);
        if !table.is_empty() {
            writeln!(out, "{}static TABLE: &str = {};", pad, table_text(&table)).unwrap();
            let r = self.ret_code(cx, "Str::lit(x)".into(), &Rt::Str, cx.ret == Ret::TestThrow);
            writeln!(out, "{}if let Some(x) = find_text({}, TABLE) {{ {} }}", pad, t, r).unwrap();
        }
        writeln!(out, "{}match {}.key() {{", pad, t).unwrap();
        for arm in arms {
            if matches!(str_arm(arm), Some((k, Some(_))) if table.contains_key(k)) {
                continue;
            }
            let head = match &arm.pats[0] {
                Pat::Str(s) if s.len() < 16 => {
                    let k = crate::runtime::key_of(s);
                    format!("[{:#x}, {:#x}]", k[0], k[1])
                }
                Pat::Str(s) => format!("_ if **{} == *{}", t, q(s)),
                _ => "_".into(),
            };
            writeln!(out, "{}    {} => {{", pad, head).unwrap();
            self.block(&arm.body, cx, out, ind + 2);
            writeln!(out, "{}    }}", pad).unwrap();
        }
        writeln!(out, "{}    _ => return Err(par::fail(|| nomatch(vec![V::Str({}.clone())], {}, {}))),", pad, t, q(&cx.file), line).unwrap();
        writeln!(out, "{}}}", pad).unwrap();
    }

    // `for line in x.lines(...)` i `for chunk in x.chunks(...)`: pamięć nie zależy od długości pliku.
    #[allow(clippy::too_many_arguments)]
    fn for_lines(&mut self, s: &Stmt, var: &str, m: &Expr, tried: bool, body: &[Stmt], cx: &mut Cx, out: &mut String, ind: usize) {
        let ExprKind::Method { obj, name, args, .. } = &m.kind else { unreachable!() };
        let (next, item) = if name == "chunks" { ("chunk", Rt::Bytes) } else { ("next", Rt::Str) };
        let pad = "    ".repeat(ind);
        let items: Vec<&Expr> = std::iter::once(&**obj).chain(args.iter().map(|a| &a.value)).collect();
        let (pre, mut xs) = self.items(&items, args.iter().any(|a| a.name.is_some()), cx);
        let (o, ot) = xs.remove(0);
        let (pos, named) = arg_lists(args, xs);
        let open = wrap(pre, format!("lines_open({}, {}, vec![{}], vec![{}], {})?", coerce(o, &ot, &Rt::Dyn), q(name), pos, named, m.line));
        let (xs, x) = (cx.tmp(), cx.tmp());
        // Blok zamyka plik zaraz po pętli.
        if tried {
            let r = self.try_code(cx, "e".into(), &Rt::Dyn);
            writeln!(out, "{}{{ let mut {} = match {} {{ Ok(l) => l, Err(e) => {{ {} }} }};", pad, xs, open, r).unwrap();
        } else {
            writeln!(out, "{}{{ let mut {} = for_lines({})?;", pad, xs, open).unwrap();
        }
        writeln!(out, "{}while let Some({}) = {}.{}()? {{", pad, x, xs, next).unwrap();
        let key = stmt_key(s);
        let dt = cx.hints.get(&key).cloned().unwrap_or(item.clone());
        cx.observe(key, &item);
        writeln!(out, "{}    let mut {}: {} = {};", pad, v(var), dt.rs(), coerce(x, &item, &dt)).unwrap();
        cx.scopes.push(HashMap::new());
        cx.declare(var, dt, key);
        self.block(body, cx, out, ind + 1);
        cx.scopes.pop();
        writeln!(out, "{}}} }}", pad).unwrap();
    }

    // Powiązanie to nazwa, wyrażenie i czy wzorzec to Float: `Float f` przyjmuje też Int.
    fn pat(&mut self, p: &Pat, acc: &str, cx: &mut Cx, conds: &mut Vec<String>, binds: &mut Vec<(String, String, bool)>) {
        match p {
            Pat::Wild => {}
            Pat::Str(s) => conds.push(format!("is_str(&{}, {})", acc, q(s))),
            Pat::Bind(n) => binds.push((n.clone(), acc.to_string(), false)),
            Pat::List(ps) => {
                conds.push(format!("list_len(&{}) == Some({})", acc, ps.len()));
                for (i, p) in ps.iter().enumerate() {
                    self.pat(p, &format!("idx(&{}, {})", acc, i), cx, conds, binds);
                }
            }
            Pat::Name { name, bind } => {
                if self.env.variants.contains_key(name) && !self.env.is_type(name) {
                    conds.push(format!("isv(&{}, {})", acc, q(name)));
                } else if self.recs.contains_key(name) {
                    conds.push(format!("isrec(&{}, {})", acc, q(name)));
                } else if self.env.is_type(name) {
                    let t = self.ty(
                        &TypeExpr::Name {
                            name: name.clone(),
                            args: vec![],
                            cond: None,
                            fields: None,
                            line: 0,
                        },
                        cx,
                    );
                    conds.push(format!("is(&{}, &{})", t, acc));
                }
                if let Some(b) = bind {
                    let float = self.env.is_type(name) && self.env.flatten(crate::vm::named(name)).0 == "Float";
                    binds.push((b.clone(), acc.to_string(), float));
                }
            }
        }
    }

    // ---------- wyrażenia ----------

    // Wyrażenie jako V.
    fn exd(&mut self, e: &Expr, cx: &mut Cx) -> String {
        let (c, t) = self.ex(e, cx);
        coerce(c, &t, &Rt::Dyn)
    }

    fn ex(&mut self, e: &Expr, cx: &mut Cx) -> (String, Rt) {
        if let Some((_, c)) = self.item.as_ref().filter(|(k, _)| *k == key(e)) {
            return (c.clone(), Rt::Str);
        }
        if fusable(e) {
            let tmp = cx.tmp;
            let b = cx.tmp();
            let first = leftmost(e);
            let own = match &first.kind {
                ExprKind::Ident(n) if self.moves.contains(&key(first)) => {
                    cx.get(n).filter(|(rt, k)| *rt == Rt::Str && *k != REF).map(|_| n)
                }
                _ => None,
            };
            cx.grown = own.map(|_| key(first));
            let s = self.sink(e, &b, cx);
            cx.grown = None;
            match (s, own) {
                (Some(s), Some(n)) => {
                    cx.used(n);
                    return (format!("{{ let mut {b} = {}; {s}{b} }}", v(n)), Rt::Str);
                }
                (Some(s), None) => return (format!("{{ let mut {b} = sbuf(); {s}sdone({b}) }}"), Rt::Str),
                (None, _) => cx.tmp = tmp,
            }
        }
        if let Some(lit) = self.char_lit(e) {
            return self.ex_plain(&lit, cx);
        }
        self.ex_plain(e, cx)
    }

    // Tekst dopisywany do bufora buf zamiast składania pośrednich list i tekstów: `a + b`,
    // `join(xs, sep)` i `join(xs.map(p => tekst), sep)`. None, gdy któraś część nie jest tekstem
    // znanym w kompilacji; wtedy nic nie zostaje w cx poza licznikiem zmiennych tymczasowych.
    fn sink(&mut self, e: &Expr, buf: &str, cx: &mut Cx) -> Option<String> {
        // Zmienna, do której idzie dopisywanie, jest już w buf.
        if cx.grown == Some(key(e)) {
            return Some(String::new());
        }
        let tmp = cx.tmp;
        match &e.kind {
            ExprKind::Str(s) => return Some(format!("{}.add({}); ", buf, q(s))),
            ExprKind::Call { name, args }
                if conv(e) && args[0].name.is_none() && !self.env.fns.contains_key(name.as_str()) =>
            {
                if let (true, ExprKind::Int(n)) = (name == "char", &args[0].value.kind) {
                    if let Some(c) = u32::try_from(*n).ok().and_then(char::from_u32) {
                        return Some(format!("{}.add({}); ", buf, q(&c.to_string())));
                    }
                }
                let (c, t) = self.ex(&args[0].value, cx);
                if t == Rt::Int {
                    let f = if name == "char" { "push_char" } else { "push_int" };
                    let tail = if name == "char" { "?" } else { "" };
                    return Some(format!("{}(&mut {}, {}){}; ", f, buf, c, tail));
                }
                cx.tmp = tmp;
            }
            ExprKind::Bin { op: "+", l, r } => {
                if let Some(a) = self.sink(l, buf, cx) {
                    if let Some(b) = self.sink(r, buf, cx) {
                        return Some(a + &b);
                    }
                }
                cx.tmp = tmp;
            }
            ExprKind::Call { name, args } if name == "join" && args.len() == 2 && args.iter().all(|a| a.name.is_none()) => {
                if let ExprKind::Str(sep) = &args[1].value.kind {
                    let (list, each) = match &args[0].value.kind {
                        ExprKind::Method { obj, name: m, targs, args: margs }
                            if m == "map" && targs.is_empty() && margs.len() == 1 && margs[0].name.is_none() =>
                        {
                            match &margs[0].value.kind {
                                ExprKind::Lambda { param, body: LambdaBody::Expr(body) } => (&**obj, Some((param, &**body))),
                                _ => (&args[0].value, None),
                            }
                        }
                        _ => (&args[0].value, None),
                    };
                    let (o, ot) = self.ex(list, cx);
                    let t = cx.tmp();
                    let inner = match (&ot, each) {
                        (Rt::List(et), Some((param, body))) if !et.dynamic() => {
                            // Element przez referencję.
                            let own = ot.strs();
                            let by_ref = !et.copy() && !own;
                            cx.scopes.push(HashMap::new());
                            cx.declare(param, (**et).clone(), if by_ref { REF } else { 0 });
                            let inner = self.sink(body, buf, cx);
                            cx.scopes.pop();
                            inner.map(|i| {
                                if by_ref {
                                    format!("let {}: &{} = {}; {}", v(param), et.rs(), t, i)
                                } else if own {
                                    format!("let mut {}: {} = {}; {}", v(param), et.rs(), t, i)
                                } else {
                                    format!("let mut {}: {} = {}.clone(); {}", v(param), et.rs(), t, i)
                                }
                            })
                        }
                        (Rt::List(et), None) if **et == Rt::Str => Some(format!("{}.add(&{}); ", buf, t)),
                        _ => None,
                    };
                    if let Some(inner) = inner {
                        let src = by_ref(&o);
                        return Some(if sep.is_empty() {
                            format!("for {} in ({}).iter() {{ {}}} ", t, src, inner)
                        } else {
                            let first = cx.tmp();
                            format!(
                                "{{ let mut {f} = true; for {t} in ({src}).iter() {{ if !{f} {{ {buf}.add({sep}); }} {f} = false; {inner}}} }} ",
                                f = first,
                                sep = q(sep)
                            )
                        });
                    }
                    cx.tmp = tmp;
                }
            }
            _ => {}
        }
        let (c, t) = if fusable(e) { self.ex_plain(e, cx) } else { self.ex(e, cx) };
        if t == Rt::Str {
            Some(format!("{}.add({}); ", buf, str_ref(e, &c)))
        } else {
            cx.tmp = tmp;
            None
        }
    }

    fn ex_plain(&mut self, e: &Expr, cx: &mut Cx) -> (String, Rt) {
        match &e.kind {
            ExprKind::Int(n) => {
                if let Some(m) = n.checked_add(1) {
                    self.mutant(e, None, cx, format!("{} → {}", n, m));
                }
                (format!("{}i64", n), Rt::Int)
            }
            ExprKind::Dec(s) => {
                // Kwota bez kropki to w kodzie zwykła liczba, więc mutuje się tak samo.
                if let Some(m) = s.parse::<i64>().ok().and_then(|n| n.checked_add(1)) {
                    self.mutant(e, None, cx, format!("{} → {}", s, m));
                }
                (format!("{}.clone()", self.konst("V", format!("dec_lit({})", q(s)))), Rt::Dyn)
            }
            ExprKind::Float(s) => match s.parse::<f64>() {
                Ok(x) if x.is_finite() => (format!("{:?}f64", x), Rt::Float),
                _ => (self.konst("V", format!("float_lit({})", q(s))), Rt::Dyn),
            },
            ExprKind::Str(s) => (format!("const {{ Str::lit({}) }}", q(s)), Rt::Str),
            ExprKind::Bool(b) => {
                self.mutant(e, None, cx, format!("{} → {}", b, !b));
                (b.to_string(), Rt::Bool)
            }
            ExprKind::Html(segs) => {
                let h = format!("h{}", cx.tmp());
                let mut out = format!("{{ let mut {} = String::new(); ", h);
                let mut places = known_places(segs).into_iter();
                for seg in segs {
                    match seg {
                        HtmlSeg::Lit(t) => {
                            let _ = write!(out, "{}.push_str({}); ", h, q(t));
                        }
                        HtmlSeg::Expr(x) => {
                            let x = self.exd(x, cx);
                            let put = match places.next() {
                                Some(Spot::Text) => "html_part",
                                Some(Spot::Attr) => "html_attr",
                                Some(Spot::Url) => "html_url",
                                Some(Spot::Tag) | None => "html_tag",
                            };
                            let _ = write!(out, "{}(&mut {}, &{})?; ", put, h, x);
                        }
                    }
                }
                let _ = write!(out, "V::Html(Str::from({})) }}", h);
                (out, Rt::Dyn)
            }
            ExprKind::Ident(n) => match cx.get(n) {
                Some((rt, k)) => {
                    for f in cx.caps.iter_mut() {
                        f.insert(n.clone());
                    }
                    let code = if k == REF {
                        if rt.copy() { format!("(*{})", v(n)) } else { format!("(*{}).clone()", v(n)) }
                    } else if rt.copy() {
                        v(n)
                    } else if self.moves.contains(&key(e)) {
                        if rt.dynamic() { format!("mv(&mut {})", v(n)) } else { v(n) }
                    } else {
                        format!("{}.clone()", v(n))
                    };
                    (code, rt)
                }
                None if self.recs.contains_key(n) && !self.env.is_type(n) => {
                    let rt = Rt::Rec(n.clone());
                    (rt.rs(), rt)
                }
                None if self.env.variants.contains_key(n) => (format!("{}.clone()", self.konst("V", format!("vsing({})", q(n)))), Rt::Dyn),
                None => ("V::Unit".into(), Rt::Dyn),
            },
            ExprKind::List(xs) => {
                if xs.is_empty() {
                    return (EMPTY.into(), Rt::List(Box::new(Rt::Never)));
                }
                self.list_lit(xs, None, cx)
            }
            ExprKind::Call { name, args } => self.call(name, args, e.line, cx),
            ExprKind::Method { obj, name, targs, args } => self.method(obj, name, targs, args, e.line, cx),
            ExprKind::Field { obj, name } => {
                if let ExprKind::Ident(n) = &obj.kind {
                    if let Some((rt, k)) = cx.get(n) {
                        for f in cx.caps.iter_mut() {
                            f.insert(n.clone());
                        }
                        if let Rt::Rec(r) = &rt {
                            if let Some((frt, _)) = self.field_rt(r, name) {
                                let p = format!("{}.f_{}", v(n), ident(name));
                                if k != REF && takes(e, &self.moves) {
                                    match frt {
                                        Rt::Dyn => return (format!("mv(&mut {})", p), frt),
                                        Rt::List(_) => return (format!("std::mem::take(&mut {})", p), frt),
                                        _ => {}
                                    }
                                }
                                // Ostatni odczyt zmiennej wyjmuje pole: lista zostaje z jedną referencją.
                                let take = frt.copy() || (k != REF && self.moves.contains(&key(e)) && !self.boxed.contains(r));
                                return (if take { p } else { format!("{}.clone()", p) }, frt);
                            }
                        }
                        if rt.dynamic() {
                            let c = if k != REF && takes(e, &self.moves) {
                                format!("take_field(&mut {}, {})?", v(n), q(name))
                            } else {
                                format!("field_ref(&{}, {})?", v(n), q(name))
                            };
                            // Typ pola sprawdziło już tworzenie wartości, więc liczniki i teksty z niej nie zostają V.
                            return match cx.named.get(n).and_then(|t| self.plain_field(t, name)) {
                                Some(t) => (format!("from_v::<{}>({})?", t.rs(), c), t),
                                None => (c, rt.of_unknown()),
                            };
                        }
                    }
                }
                let (o, rt) = self.ex(obj, cx);
                if let Rt::Rec(rec) = &rt {
                    if let Some((frt, _)) = self.field_rt(rec, name) {
                        // Pole odczytane z miejsca, bez klonu całego rekordu.
                        let r = ref_arg(&o);
                        let own = if frt.copy() { "" } else { ".clone()" };
                        if let Some(p) = clone_path(&o).or(Some(r.as_str()).filter(|r| r.starts_with("at_ref("))) {
                            return (format!("{}.f_{}{}", p, ident(name), own), frt);
                        }
                        let own = if self.boxed.contains(rec) { own } else { "" };
                        return (format!("({}).f_{}{}", o, ident(name), own), frt);
                    }
                }
                (format!("field({}, {})?", coerce(o, &rt, &Rt::Dyn), q(name)), rt.of_unknown())
            }
            ExprKind::Bin { op, l, r } => self.bin(e, op, l, r, cx),
            ExprKind::Not(x) => {
                let (c, t) = self.ex(x, cx);
                let b = bool_code(c, &t);
                self.mutant(e, None, cx, format!("{} → {}", e, x));
                (format!("(!{})", b), Rt::Bool)
            }
            ExprKind::Neg(x) => {
                let (c, t) = self.ex(x, cx);
                if t == Rt::Int {
                    (format!("(-({}))", c), Rt::Int)
                } else if t == Rt::Float {
                    (format!("(0.0 - {})", c), Rt::Float)
                } else {
                    (format!("neg({})?", coerce(c, &t, &Rt::Dyn)), t.of_unknown())
                }
            }
            ExprKind::Is { e: x, ty, neg } => {
                let (mut a, at) = self.ex(x, cx);
                let neg = if *neg { "!" } else { "" };
                if let ExprKind::Call { name, .. } = &x.kind
                    && self.is_uni(&a, &at, ty).is_some()
                    && self.mutate.is_none()
                    && let Some(args) = a.strip_prefix(&format!("f_{}(", ident(name)))
                    && self.has_kind(name)
                {
                    a = format!("f_{}{KIND}({args}", ident(name));
                    self.kinds.insert(name.clone());
                }
                if let Some(c) = self.is_uni(&a, &at, ty) {
                    return (format!("{}{}", neg, c), Rt::Bool);
                }
                let t = self.ty(ty, cx);
                (format!("{}is(&{}, &{})", neg, t, coerce(a, &at, &Rt::Dyn)), Rt::Bool)
            }
            ExprKind::As { e: x, ty, alt } => {
                let (a, at) = self.ex(x, cx);
                let src = q(&format!("{}", ty));
                let pick = self.as_uni(&at, ty);
                // Typ wyniku: z wartości z typem wprost, a z V po sprawdzeniu w runtime.
                let to = pick.as_ref().map_or_else(|| self.rt_of(ty), |p| p.1.clone());
                let to = if to.dynamic() { Rt::Dyn } else { to };
                let (other, rt) = match alt.as_deref() {
                    None => (None, to.clone()),
                    Some(Alt::Value(x)) => {
                        let (c, t) = self.ex(x, cx);
                        // `as Float or 1` daje Float także z `or`.
                        let (c, t) = match flt(&c, &t) {
                            _ if self.env.flatten(ty).0 != "Float" => (c, t),
                            None if matches!(&t, Rt::Str | Rt::Bool | Rt::Bytes | Rt::Rec(_)) => (c, t),
                            Some(c) => (c, Rt::Float),
                            None => (format!("widen({})", coerce(c, &t, &Rt::Dyn)), Rt::Dyn),
                        };
                        let rt = join(&to, &t);
                        let rt = if rt.dynamic() { Rt::Dyn } else { rt };
                        (Some(coerce(c, &t, &rt)), rt)
                    }
                    Some(Alt::Return(x)) => {
                        let (r, t) = match x {
                            Some(x) => self.ex(x, cx),
                            None => ("V::Unit".into(), Rt::Dyn),
                        };
                        (Some(format!("{{ {} }}", self.ret_code(cx, r, &t, true))), to.clone())
                    }
                    Some(Alt::Block(stmts)) => {
                        let saved = cx.ret;
                        if cx.ret == Ret::Test {
                            cx.ret = Ret::TestThrow;
                        }
                        let mut b = String::new();
                        self.block(stmts, cx, &mut b, 3);
                        cx.ret = saved;
                        (Some(format!("{{\n{}            return Err(orblock_end());\n        }}", b)), to.clone())
                    }
                };
                if let Some(pick) = pick {
                    return (self.as_code(&a, &at, &pick, &rt, other, &src), rt);
                }
                let a = coerce(a, &at, &Rt::Dyn);
                let t = self.ty(ty, cx);
                let code = match other {
                    None => coerce(format!("as_strict(&{}, {}, {})?", t, a, src), &Rt::Dyn, &rt),
                    Some(other) => {
                        let tv = cx.tmp();
                        let ok = coerce(coerce(tv.clone(), &Rt::Dyn, &to), &to, &rt);
                        let rest = format!("match as_(&{}, {})? {{ Some({}) => {}, None => {} }}", t, if rt == to { &tv } else { &a }, tv, ok, other);
                        // Zwykły typ: gdy wartość już go ma, wystarcza jedno porównanie.
                        let v = match ty {
                            TypeExpr::Name { cond: None, name, .. } if rt == to && PRIMS.contains(&name.as_str()) => match &to {
                                Rt::Int => "Int",
                                Rt::Float => "Float",
                                Rt::Bool => "Bool",
                                Rt::Str => "Str",
                                Rt::Bytes => "Bytes",
                                _ => "",
                            },
                            _ => "",
                        };
                        match v {
                            "" if rt == to => format!("{{ let {} = {}; {} }}", tv, a, rest),
                            "" => rest,
                            _ => format!("match {} {{ V::{}({tv}) => {tv}, {tv} => {} }}", a, v, rest),
                        }
                    }
                };
                (code, rt)
            }
            ExprKind::With { e: x, fields } => {
                // Pole z innej zmiennej (`text: frame.text`) czytane dopiero przy przypisaniu: gdy
                // to ta sama wartość, licznik referencji się nie zmienia (set_rc).
                let root = |e: &Expr| -> Option<String> {
                    match &e.kind {
                        ExprKind::Field { obj, .. } => match &obj.kind {
                            ExprKind::Ident(n) => Some(n.clone()),
                            _ => None,
                        },
                        _ => None,
                    }
                };
                let base = match &x.kind {
                    ExprKind::Ident(n) => Some(n.clone()),
                    _ => None,
                };
                let late: Vec<bool> = fields
                    .iter()
                    .enumerate()
                    .map(|(i, (_, val))| match root(val) {
                        Some(n) => {
                            Some(&n) != base.as_ref()
                                && !moved_in(x, &n, &self.moves)
                                && !fields.iter().enumerate().any(|(j, (_, w))| j != i && moved_in(w, &n, &self.moves))
                        }
                        None => false,
                    })
                    .collect();
                let items: Vec<&Expr> = std::iter::once(&**x)
                    .chain(fields.iter().zip(&late).filter(|(_, l)| !**l).map(|((_, val), _)| val))
                    .collect();
                if let Some(code) = base.as_ref().and_then(|n| self.with_taken(x, n, fields, cx)) {
                    return code;
                }
                // Najpierw wszystkie wartości, potem warunki pól po kolei, więc błąd w dalszej wartości jest pierwszy.
                let (pre, xs) = self.items(&items, fields.len() > 1, cx);
                let mut xs = xs.into_iter();
                let (a, at) = xs.next().unwrap();
                let mut vals = vec![];
                for ((_, val), l) in fields.iter().zip(&late) {
                    vals.push(if *l { (self.ex(val, cx), true) } else { (xs.next().unwrap(), false) });
                }
                if let Rt::Rec(r) = &at {
                    let fs: Option<Vec<(Rt, &TypeExpr)>> = fields.iter().map(|(n, _)| self.field_rt(r, n)).collect();
                    if let Some(fs) = fs {
                        let t = cx.tmp();
                        let mut code = format!("{{ {}let mut {} = {}; ", pre, t, a);
                        for (((n, _), ((c, crt), l)), (frt, te)) in fields.iter().zip(vals).zip(fs) {
                            let wh = format!("Wh::Field({}, {})", q(r), q(n));
                            let rc = matches!(crt, Rt::Str | Rt::List(_)) && crt == frt;
                            if l && rc && clone_path(&c).is_some() && self.conform_to("x".into(), &crt, te, &frt, &wh) == "x" {
                                let _ = write!(code, "set_rc(&mut {}.f_{}, {}); ", t, ident(n), by_ref(&c));
                                continue;
                            }
                            let val = self.conform_to(c, &crt, te, &frt, &wh);
                            let _ = write!(code, "{}.f_{} = {}; ", t, ident(n), val);
                        }
                        let _ = write!(code, "{} }}", t);
                        return (code, at);
                    }
                }
                let a = coerce(a, &at, &Rt::Dyn);
                let fs: Vec<String> = fields
                    .iter()
                    .zip(vals)
                    .map(|((n, _), ((c, t), _))| format!("({}, {})", q(n), coerce(c, &t, &Rt::Dyn)))
                    .collect();
                (wrap(pre, format!("with({}, vec![{}])?", a, fs.join(", "))), at.of_unknown())
            }
            ExprKind::Lambda { param, body } => {
                let (pre, clo) = self.lambda(param, body, &Rt::Dyn, Some(&Rt::Dyn), false, cx);
                (format!("{{ {}V::Fn(Dc::new({})) }}", pre, clo), Rt::Dyn)
            }
            ExprKind::Try(x) => {
                let rest = self.env.try_rest(x);
                if rest.is_empty() {
                    return self.ex(x, cx);
                }
                let (c, ct) = self.ex(x, cx);
                if let Some(r) = self.try_uni(&c, &ct, &rest, cx) {
                    return r;
                }
                let t = self.ty(&TypeExpr::Union(rest), cx);
                let c = coerce(c, &ct, &Rt::Dyn);
                let tv = cx.tmp();
                let r = self.try_code(cx, tv.clone(), &Rt::Dyn);
                (format!("{{ let {} = {}; if is(&{}, &{}) {{ {} }} {} }}", tv, c, t, tv, r, tv), Rt::Dyn)
            }
        }
    }

    // Lista z elementami typu want, gdy pasują do niego wszystkie, a bez want ich wspólnego typu.
    fn list_lit(&mut self, xs: &[Expr], want: Option<&Rt>, cx: &mut Cx) -> (String, Rt) {
        let (pre, a) = self.items(&xs.iter().collect::<Vec<_>>(), false, cx);
        let mut t = a.iter().fold(Rt::Never, |acc, (_, t)| join(&acc, t));
        if let Some(w) = want.filter(|w| compatible(&t, w)) {
            t = w.clone();
        }
        let parts: Vec<String> = a.into_iter().map(|(c, rt)| coerce(c, &rt, &t)).collect();
        let new = if t == Rt::Str { "Strs::of" } else { "Rc::new" };
        (wrap(pre, format!("{}(vec![{}])", new, parts.join(", "))), Rt::List(Box::new(t)))
    }

    // Lambda jako domknięcie: (klony z otoczenia, `move |..| ..`). prt to typ parametru; want to
    // wymuszony typ wyniku; by_ref, gdy parametr przychodzi przez referencję (filter); keep dla
    // map: gdy wynik ma typ parametru, lambda zwraca Option (None to element bez zmian, zob. lmap_same).
    // Zwraca też typ wyniku przez cx.rets w ostatnim elemencie.
    fn lambda(
        &mut self,
        param: &str,
        body: &LambdaBody,
        prt: &Rt,
        want: Option<&Rt>,
        by_ref: bool,
        cx: &mut Cx,
    ) -> (String, String) {
        let (pre, clo, _) = self.lambda_t(param, body, prt, want, by_ref, false, cx);
        (pre, clo)
    }

    fn lambda_t(
        &mut self,
        param: &str,
        body: &LambdaBody,
        prt: &Rt,
        want: Option<&Rt>,
        by_ref: bool,
        keep: bool,
        cx: &mut Cx,
    ) -> (String, String, Rt) {
        let mut outer = cx.names();
        outer.remove(param);
        let mut set = HashSet::new();
        let mut live = Live { outer: &outer, moves: &mut self.moves, look: false };
        match body {
            LambdaBody::Expr(x) => live.expr_body(x),
            LambdaBody::Block(stmts) => {
                live.body(stmts);
                assigned(stmts, &mut set);
                self.ref_lets.extend(ref_lets(stmts, &self.moves));
            }
        }
        // Zmienne-referencje trafiają do domknięcia jako kopie.
        let refs = cx.refs();
        cx.caps.push(HashSet::new());
        cx.scopes.push(HashMap::new());
        for (n, rt) in refs {
            cx.declare(&n, rt, 0);
        }
        // Element listy, którego lambda nie zmienia, wystarczy obejrzeć przez referencję.
        let look = by_ref && !prt.dynamic() && !prt.copy() && !set.contains(param);
        cx.declare(param, prt.clone(), if look { REF } else { 0 });
        let saved = (cx.ret, cx.ret_rt.clone(), cx.ret_te.take(), std::mem::take(&mut cx.rets), cx.keep.take());
        cx.ret = Ret::Plain;
        let kept;
        let (b, r) = match body {
            LambdaBody::Expr(x) => {
                let (c, t) = self.ex(x, cx);
                let r = match want {
                    Some(w) => w.clone(),
                    None if t.dynamic() => Rt::Dyn,
                    None => t.clone(),
                };
                kept = keep && r == *prt;
                match &x.kind {
                    ExprKind::Ident(n) if kept && n == param => (format!("{{ std::mem::forget({}); Ok(None) }}", v(param)), r),
                    _ if kept => (format!("Ok(Some({}))", coerce(c, &t, &r)), r),
                    _ => (format!("Ok({})", coerce(c, &t, &r)), r),
                }
            }
            LambdaBody::Block(stmts) => {
                let r = match want {
                    Some(w) => w.clone(),
                    None => {
                        // Pierwszy przebieg tylko zbiera typy wartości w return.
                        cx.ret_rt = Rt::Dyn;
                        cx.rets.clear();
                        let tmp = cx.tmp;
                        self.block(stmts, cx, &mut String::new(), 3);
                        cx.tmp = tmp;
                        let mut r = cx.rets.iter().fold(Rt::Never, |a, t| join(&a, t));
                        if !always_returns(stmts) {
                            r = Rt::Dyn;
                        }
                        if r.dynamic() { Rt::Dyn } else { r }
                    }
                };
                cx.ret_rt = r.clone();
                cx.rets.clear();
                kept = keep && r == *prt;
                if kept {
                    cx.ret = Ret::Keep;
                    cx.keep = if set.contains(param) { None } else { Some(param.to_string()) };
                }
                let mut b = String::from("\n");
                self.block(stmts, cx, &mut b, 3);
                let last = coerce("V::Unit".into(), &Rt::Dyn, &r);
                let last = if kept { format!("Some({})", last) } else { last };
                // Za ostatnim return nic się nie liczy.
                let last = if always_returns(stmts) { "unreachable!()".into() } else { format!("Ok({last})") };
                let _ = write!(b, "            {last}\n        ");
                (b, r)
            }
        };
        (cx.ret, cx.ret_rt, cx.ret_te, cx.rets, cx.keep) = saved;
        cx.scopes.pop();
        // Zmienna tylko przypisana też jest kopią: bez tego domknięcie zabrałoby oryginał.
        if let Some(c) = cx.caps.last_mut() {
            c.extend(set.iter().filter(|n| outer.contains(*n)).cloned());
        }
        let caps = cx.pop_caps();
        // Klon na wejściu, żeby `var` z otoczenia dało się zmienić w lambdzie (jak kopia).
        let inner: String =
            caps.iter().filter(|n| set.contains(*n)).map(|n| format!("let mut {} = {}.clone(); ", v(n), v(n))).collect();
        // Każde domknięcie ma jedno miejsce wywołania, więc wklejenie nic nie kosztuje.
        let res = if kept { format!("Option<{}>", r.rs()) } else { r.rs() };
        let clo = if look {
            format!("#[inline(always)] move |{}: &{}| -> Result<{}, Ctl> {{ {}{} }}", v(param), prt.rs(), res, inner, b)
        } else if by_ref {
            format!(
                "#[inline(always)] move |e_: &{}| -> Result<{}, Ctl> {{ let mut {}: {} = e_.clone(); {}{} }}",
                prt.rs(),
                res,
                v(param),
                prt.rs(),
                inner,
                b
            )
        } else {
            format!("#[inline(always)] move |mut {}: {}| -> Result<{}, Ctl> {{ {}{} }}", v(param), prt.rs(), res, inner, b)
        };
        (clones(&caps), clo, r)
    }

    // `char(10)` to stały napis. W testach mutacyjnych liczba się zmienia, więc tam nie.
    fn char_lit(&self, e: &Expr) -> Option<Expr> {
        let ExprKind::Call { name, args } = &e.kind else { return None };
        if name != "char" || self.mut_on || self.env.fns.contains_key(name.as_str()) || args.len() != 1 || args[0].name.is_some() {
            return None;
        }
        let ExprKind::Int(n) = &args[0].value.kind else { return None };
        let c = u32::try_from(*n).ok().and_then(char::from_u32)?;
        Some(Expr { kind: ExprKind::Str(c.to_string()), line: e.line })
    }

    fn bin(&mut self, e: &Expr, op: &str, l: &Expr, r: &Expr, cx: &mut Cx) -> (String, Rt) {
        if op == "+" && right_first(l, r) {
            let (b, bt) = self.ex(r, cx);
            let (a, at) = self.ex(l, cx);
            let t = cx.tmp();
            // Jedyny element literału idzie potem wprost do listy (lpush w bin_code).
            let one = matches!(&r.kind, ExprKind::List(xs) if xs.len() == 1);
            let (pre, b) = match b.strip_prefix("Rc::new(vec![").and_then(|c| c.strip_suffix("])")).filter(|_| one) {
                Some(x) => (format!("let {} = {}; ", t, x), format!("Rc::new(vec![{}])", t)),
                None => (format!("let {} = {}; ", t, b), t),
            };
            let (code, rt) = Self::bin_code(op, l, r, a, &at, b, &bt);
            return (wrap(pre, code), rt);
        }
        let (lc, rc) = (self.char_lit(l), self.char_lit(r));
        let (l, r) = (lc.as_ref().unwrap_or(l), rc.as_ref().unwrap_or(r));
        let (mut a, at) = self.ex(l, cx);
        // Lewa strona czytana przez referencję, a prawa przenosi tę samą zmienną: najpierw wartość.
        let mut pre = String::new();
        if !matches!(at, Rt::Int | Rt::Bool) && self.taken_later(l, &[r]) {
            let t = cx.tmp();
            let _ = write!(pre, "let {} = {}; ", t, a);
            a = t;
        }
        let (b, bt) = match (&at, &r.kind) {
            (Rt::List(t), ExprKind::List(xs)) if op == "+" && !xs.is_empty() => self.list_lit(xs, Some(t), cx),
            _ => self.ex(r, cx),
        };
        let (code, rt) = Self::bin_code(op, l, r, a.clone(), &at, b.clone(), &bt);
        if let Some(alt) = mutated_op(op).filter(|_| self.mut_on) {
            if Self::bin_code(alt, l, r, a, &at, b, &bt).1 == rt {
                self.mutant(e, Some(alt), cx, format!("{} → {}", op, alt));
            }
        }
        (wrap(pre, code), rt)
    }

    // Kod działania op na policzonych już argumentach a (typu at) i b (typu bt).
    fn bin_code(op: &str, l: &Expr, r: &Expr, a: String, at: &Rt, b: String, bt: &Rt) -> (String, Rt) {
        let (at, bt) = (at.clone(), bt.clone());
        let dyn2 = |a: String, b: String| (coerce(a, &at, &Rt::Dyn), coerce(b, &bt, &Rt::Dyn));
        // Działanie, w którym jedna strona to Float, daje Float albo błąd.
        let fl = |a: String, b: String, fast: &str, slow: &str| match (flt(&a, &at), flt(&b, &bt)) {
            (Some(a), Some(b)) => {
                let (a, b) = if fast == "fdiv" { (a, b) } else { late_check(a, b) };
                (format!("{}({}, {})?", fast, a, b), Rt::Float)
            }
            _ => {
                let (a, b) = dyn2(a, b);
                (format!("from_v::<f64>({}({}, {})?)?", slow, a, b), Rt::Float)
            }
        };
        let (code, rt) = match op {
            "+" => match (&at, &bt) {
                // `tekst + ...`, gdy to ostatni odczyt zmiennej albo pola: dopisanie w jej buforze.
                (Rt::Str, Rt::Str) if taken(l, &a) => {
                    (format!("sone({}, {})", a, by_ref(&b)), Rt::Str)
                }
                (Rt::Str, Rt::Str) if a.starts_with("sone(") => {
                    let (x, y) = a["sone(".len()..a.len() - 1].split_once(", ").unwrap();
                    (format!("sadd({}, &[&**{}, {}])", x, y, str_ref(r, &b)), Rt::Str)
                }
                (Rt::Str, Rt::Str) if a.starts_with("sadd(") && a.ends_with("])") => {
                    (format!("{}, {}])", &a[..a.len() - 2], str_ref(r, &b)), Rt::Str)
                }
                (Rt::Str, Rt::Str) => {
                    let mut parts = vec![];
                    for (x, c) in [(l, &a), (r, &b)] {
                        match c.strip_prefix("scat(&[").and_then(|c| c.strip_suffix("])")) {
                            Some(inner) => parts.push(inner.to_string()),
                            None => parts.push(str_ref(x, c)),
                        }
                    }
                    (format!("scat(&[{}])", parts.join(", ")), Rt::Str)
                }
                (Rt::List(x), Rt::List(y)) if x == y && matches!(r.kind, ExprKind::List(_)) && b.starts_with("Rc::new(vec![") => {
                    // `xs + [a, b]`: elementy wprost do xs, bez listy pośredniej.
                    let items = &b["Rc::new(".len()..b.len() - 1];
                    if matches!(&r.kind, ExprKind::List(xs) if xs.len() == 1) {
                        let item = &items["vec![".len()..items.len() - 1];
                        return (format!("lpush({}, {})", a, item), at.clone());
                    }
                    (format!("lext({}, {})", a, items), at.clone())
                }
                (Rt::List(x), Rt::List(_)) if at == bt && **x == Rt::Str && matches!(r.kind, ExprKind::List(_)) && b.starts_with("Strs::of(") => {
                    let items = &b["Strs::of(".len()..b.len() - 1];
                    if matches!(&r.kind, ExprKind::List(xs) if xs.len() == 1) {
                        return (format!("spush({}, {})", a, &items["vec![".len()..items.len() - 1]), at.clone());
                    }
                    (format!("sext({}, {})", a, items), at.clone())
                }
                (Rt::Dyn, Rt::List(y)) if matches!(&r.kind, ExprKind::List(xs) if xs.len() == 1) && b.starts_with("Rc::new(vec![") => {
                    let item = b["Rc::new(vec![".len()..b.len() - 2].to_string();
                    (format!("vpush({}, {})?", a, coerce(item, y, &Rt::Dyn)), Rt::Dyn)
                }
                (Rt::List(x), Rt::List(y)) => {
                    let t = Rt::List(Box::new(join(x, y)));
                    let f = if t.strs() { "sapp" } else { "lcat" };
                    (format!("{}({}, {})", f, coerce(a, &at, &t), coerce(b, &bt, &t)), t)
                }
                // Dopisywany fragment i tekst idą prosto na koniec, bez bajtów pośrednich.
                (Rt::Bytes, Rt::Bytes) => {
                    let inner = |f: &str, end: &str| b.strip_prefix(f).and_then(|x| x.strip_suffix(end)).filter(|x| closed(&format!("{x})")));
                    let code = if let Some(x) = inner("slice_(", ")?") {
                        format!("add_part({}, {})?", a, x)
                    } else if let Some(x) = b.strip_prefix("to_bytes_(").and_then(|x| x.strip_suffix(')')) {
                        format!("add_text({}, {})", a, x)
                    } else {
                        format!("lcat({}, {})", a, b)
                    };
                    (code, Rt::Bytes)
                }
                (Rt::Int, Rt::Int) => (format!("iadd({}, {})?", a, b), Rt::Int),
                (Rt::Float, _) | (_, Rt::Float) => fl(a, b, "fadd", "add"),
                _ => {
                    // Lista bez elementów i lista z typem: wynik ma typ tej drugiej.
                    let known = [&at, &bt].into_iter().find(|t| matches!(t, Rt::List(_))).cloned();
                    let never = at == Rt::Never || bt == Rt::Never;
                    let (a, b) = dyn2(a, b);
                    let code = format!("add({}, {})?", a, b);
                    match known.filter(|_| never) {
                        Some(t) => (coerce(code, &Rt::Dyn, &t), t),
                        None => (code, if never { Rt::Never } else { Rt::Dyn }),
                    }
                }
            },
            "-" | "*" | "/" | "%" => {
                let (fi, fd) = match op {
                    "-" => ("isub", "sub"),
                    "*" => ("imul", "mul"),
                    "/" => ("idiv", "div"),
                    _ => ("irem", "rem"),
                };
                if at == Rt::Int && bt == Rt::Int {
                    (format!("{}({}, {})?", fi, a, b), Rt::Int)
                } else if (at == Rt::Float || bt == Rt::Float) && op != "%" {
                    fl(a, b, &format!("f{}", fd), fd)
                } else {
                    let (a, b) = dyn2(a, b);
                    (format!("{}({}, {})?", fd, a, b), if at == Rt::Never { Rt::Never } else { bt.of_unknown() })
                }
            }
            "==" | "!=" | "<" | "<=" | ">" | ">=" if (at == Rt::Float || bt == Rt::Float) && flt(&a, &at).is_some() && flt(&b, &bt).is_some() => {
                (format!("({} {} {})", flt(&a, &at).unwrap(), op, flt(&b, &bt).unwrap()), Rt::Bool)
            }
            "==" | "!=" => {
                let neg = if op == "!=" { "!" } else { "" };
                let code = match (&at, &bt) {
                    (Rt::Int, Rt::Int) | (Rt::Bool, Rt::Bool) => format!("({} {} {})", a, op, b),
                    (Rt::Str, Rt::Str) => str_cmp(op, l, &a, r, &b),
                    (Rt::List(_), _) if empty_list(r) => format!("{}({}).is_empty()", neg, by_ref(&a)),
                    (_, Rt::List(_)) if empty_list(l) => format!("{}({}).is_empty()", neg, by_ref(&b)),
                    (x, y) if x == y && !x.dynamic() => format!("{}({}).eqv({})", neg, by_ref(&a), by_ref(&b)),
                    _ => match unions::eq_uni(&a, &at, &b, &bt) {
                        Some(c) => format!("{}{}", neg, c),
                        None => {
                            let (a, b) = dyn2(a, b);
                            format!("{}eq(&{}, &{})", neg, a, b)
                        }
                    },
                };
                (code, Rt::Bool)
            }
            "<" | "<=" | ">" | ">=" => {
                let code = match (&at, &bt) {
                    (Rt::Int, Rt::Int) => format!("({} {} {})", a, op, b),
                    (Rt::Str, Rt::Str) => str_cmp(op, l, &a, r, &b),
                    _ => {
                        let (a, b) = dyn2(a, b);
                        format!("(cmp(&{}, &{})? {} 0)", a, b, op)
                    }
                };
                (code, Rt::Bool)
            }
            "&&" | "||" => (format!("({} {} {})", bool_code(a, &at), op, bool_code(b, &bt)), Rt::Bool),
            _ => unreachable!(),
        };
        (code, rt)
    }

    // Lista argumentów. Gdy któraś zmienna jest przenoszona albo argumenty nazwane zmieniają
    // kolejność, wartości trafiają do zmiennych tymczasowych w kolejności z args_order,
    // tej samej, którą przyjmuje analiza przeniesień.
    fn items(&mut self, items: &[&Expr], reorder: bool, cx: &mut Cx) -> (String, Vec<(String, Rt)>) {
        self.items_ref(items, reorder, &[], cx)
    }
    // refs[i]: argument idzie do parametru przez referencję, więc zmienna tymczasowa trzyma `&T`.
    fn items_ref(&mut self, items: &[&Expr], reorder: bool, refs: &[bool], cx: &mut Cx) -> (String, Vec<(String, Rt)>) {
        // Rust liczy argumenty po kolei, więc zmienne tymczasowe są potrzebne tylko wtedy, gdy
        // przenoszona zmienna stoi przed argumentem, który nie jest zmienną.
        let is_var = |x: &Expr| matches!(x.kind, ExprKind::Ident(_));
        let moved = items.iter().enumerate().any(|(i, x)| {
            is_var(x) && self.moves.contains(&key(x)) && items[i + 1..].iter().any(|y| !is_var(y))
        });
        if !(moved || reorder && items.len() > 1) {
            return (String::new(), items.iter().map(|x| self.ex(x, cx)).collect());
        }
        self.items_by(args_order(items), items, refs, cx)
    }
    fn items_by(&mut self, order: Vec<&Expr>, items: &[&Expr], refs: &[bool], cx: &mut Cx) -> (String, Vec<(String, Rt)>) {
        let mut pre = String::new();
        let mut out = vec![(String::new(), Rt::Dyn); items.len()];
        for (j, x) in order.iter().enumerate() {
            let i = items.iter().position(|y| std::ptr::eq(*y, *x)).unwrap();
            let t = cx.tmp();
            let (c, rt) = self.ex(x, cx);
            // Pustej liście typ nadaje dopiero miejsce użycia (coerce).
            if c == EMPTY {
                out[i] = (c, rt);
                continue;
            }
            if refs.get(i) == Some(&true) && !rt.dynamic() && !self.taken_later(x, &order[j + 1..]) {
                // Element listy, która sama jest wartością tymczasową, nie przeżyłby tego let.
                let temp = c.strip_prefix("at_(&(").is_some_and(|c| !c.starts_with("*"));
                let _ = write!(pre, "let {} = {}; ", t, if temp { by_ref(&c) } else { ref_arg(&c) });
                out[i] = (format!("(*{})", t), rt);
                continue;
            }
            let _ = write!(pre, "let {} = {}; ", t, c);
            out[i] = (t, rt);
        }
        (pre, out)
    }

    // `x with f: x.f + [y]`, gdy x jest tu czytane ostatni raz: stare pole przechodzi do nowej wartości,
    // a reszta rekordu zostaje na miejscu. Dzięki temu lista albo napis w rekordzie rośnie bez kopiowania.
    fn with_taken(&mut self, x: &Expr, n: &str, fields: &[(String, Expr)], cx: &mut Cx) -> Option<(String, Rt)> {
        let Some((Rt::Rec(r), k)) = cx.get(n) else { return None };
        if k == REF || !self.moves.contains(&key(x)) || self.boxed.contains(&r) {
            return None;
        }
        let fs: Vec<(Rt, TypeExpr)> =
            fields.iter().map(|(f, _)| self.field_rt(&r, f).map(|(rt, te)| (rt, te.clone()))).collect::<Option<_>>()?;
        let vals: Vec<&Expr> = fields.iter().map(|(_, val)| val).collect();
        let taken: Vec<usize> = fields
            .iter()
            .zip(&fs)
            .filter(|(_, (rt, _))| !rt.copy())
            .filter_map(|((f, _), _)| last_field_read(&vals, n, f))
            .collect();
        if taken.is_empty() {
            return None;
        }
        // Pola, które dostają nowe wartości, wychodzą z rekordu na stałe, więc nic nie trzeba w nie wstawiać.
        let left: Vec<usize> = taken.iter().map(|k| k + 1).filter(|k| self.moves.remove(k)).collect();
        self.moves.extend(taken);
        let (pre, xs) = self.items(&vals, fields.len() > 1, cx);
        self.moves.extend(left);
        let mut code = format!("{}{} {{ ", pre, Rt::Rec(r.clone()).rs());
        for (((f, val), (c, crt)), (frt, te)) in fields.iter().zip(xs).zip(&fs) {
            let wh = format!("Wh::Field({}, {})", q(&r), q(f));
            let val = if frt.dynamic() && is_push(val, n, f) {
                format!("conform_last(&{}, {}, &{})?", self.ty_static(te), coerce(c, &crt, &Rt::Dyn), wh)
            } else {
                self.conform_to(c, &crt, te, frt, &wh)
            };
            let _ = write!(code, "f_{}: {}, ", ident(f), val);
        }
        let _ = write!(code, "..{} }}", v(n));
        Some((format!("{{ {} }}", code), Rt::Rec(r)))
    }

    // Czy któreś z późniejszych wyrażeń przenosi zmienną (albo jej pole) czytaną w e.
    fn taken_later(&self, e: &Expr, later: &[&Expr]) -> bool {
        expr_names(e).iter().any(|n| later.iter().any(|y| taken_in(y, n, &self.moves)))
    }
    fn any_taken_later(&self, items: &[&Expr]) -> bool {
        let order = args_order(items);
        (0..order.len()).any(|i| self.taken_later(order[i], &order[i + 1..]))
    }

    // Słownik, z którego get wyjmuje wartość (moves::takes_value): funkcja i jej argumenty po kluczu.
    fn value_out(&self, m: &Expr, cx: &Cx) -> Option<(&'static str, String)> {
        let (n, f) = match &m.kind {
            ExprKind::Field { obj, name } => (&obj.kind, Some(name)),
            x => (x, None),
        };
        let ExprKind::Ident(n) = n else { return None };
        let (rt, _) = cx.get(n).filter(|x| x.1 != REF && takes_value(m, &self.moves))?;
        Some(match f {
            Some(f) if matches!(rt, Rt::Rec(_)) => ("map_take", format!("{}.f_{}", v(n), ident(f))),
            Some(f) => ("field_map_take", format!("{}, {}", v(n), q(f))),
            None => ("map_take", v(n)),
        })
    }

    // Zmienna z typem przekazywana przez referencję nie musi być przenoszona.
    fn unmove(&mut self, e: &Expr, cx: &Cx) {
        if let ExprKind::Ident(n) = &e.kind {
            if let Some((rt, _)) = cx.get(n) {
                if !rt.dynamic() {
                    self.moves.remove(&key(e));
                }
            }
        }
    }

    fn method(&mut self, obj: &Expr, name: &str, targs: &[TypeExpr], args: &[Arg], line: usize, cx: &mut Cx) -> (String, Rt) {
        let positional = targs.is_empty() && args.iter().all(|a| a.name.is_none());
        if let ("map", [l, f]) = (name, args) {
            return self.threads_map(&l.value, f, line, cx);
        }
        // map i filter z lambdą na liście z typem.
        if positional && args.len() == 1 && (name == "map" || name == "filter") {
            if let ExprKind::Lambda { param, body } = &args[0].value.kind {
                let tmp = cx.tmp;
                let (o, ot) = self.ex(obj, cx);
                if let Rt::List(et) = &ot {
                    if **et != Rt::Never {
                        let f = cx.tmp();
                        if name == "map" {
                            let own = ot.strs();
                            let (pre, clo, r) = self.lambda_t(param, body, et, None, false, !own, cx);
                            let lm = if own {
                                "smap"
                            } else if r == **et {
                                "lmap_same"
                            } else {
                                "lmap"
                            };
                            let code = format!("{{ let {} = {{ {}{} }}; {}({}, {})? }}", f, pre, clo, lm, o, f);
                            let code = if r == Rt::Str { format!("Strs::L({})", code) } else { code };
                            return (code, Rt::List(Box::new(r)));
                        }
                        let (pre, clo, _) = self.lambda_t(param, body, et, Some(&Rt::Bool), true, false, cx);
                        let lf = if ot.strs() { "sfilter" } else { "lfilter" };
                        let code = format!("{{ let {} = {{ {}{} }}; {}({}, {})? }}", f, pre, clo, lf, o, f);
                        return (code, ot.clone());
                    }
                }
                cx.tmp = tmp;
            }
        }
        if positional && name == "write" && args.len() == 1 && fusable(&args[0].value) && matches!(obj.kind, ExprKind::Ident(_)) {
            let tmp = cx.tmp;
            let b = cx.tmp();
            let caps = expr_names(&args[0].value).iter().any(|n| matches!(cx.get(n), Some((Rt::Cap(_), _))));
            if let Some(s) = self.sink(&args[0].value, &b, cx) {
                let (o, ot) = self.ex(obj, cx);
                if ot == Rt::Cap("Terminal".into()) {
                    if !caps {
                        let st = cx.tmp();
                        return (
                            format!(
                                "{{ let mut {b} = out_take(); let {st} = {b}.len(); let ok = (|| -> Result<(), Ctl> {{ {s}Ok(()) }})(); term_put({}, {b}, {st}, ok, {})? }}",
                                by_ref(&o),
                                line
                            ),
                            Rt::Dyn,
                        );
                    }
                    return (
                        format!("{{ let mut {b} = String::new(); {s}term_write({}, &{b}, {})? }}", by_ref(&o), line),
                        Rt::Dyn,
                    );
                }
            }
            cx.tmp = tmp;
        }
        let items: Vec<&Expr> = std::iter::once(obj).chain(args.iter().map(|a| &a.value)).collect();
        let reorder = args.iter().any(|a| a.name.is_some());
        let (pre, mut xs) = self.items(&items, reorder, cx);
        let (o, ot) = xs.remove(0);
        if positional {
            let tys: Vec<&Rt> = xs.iter().map(|(_, t)| t).collect();
            let fast = match (&ot, name, tys.as_slice()) {
                (Rt::List(_), "reverse", []) if ot.strs() => Some((format!("Strs::L(lrev(({}).list()))", o), ot.clone())),
                (Rt::List(_), "reverse", []) => Some((format!("lrev({})", o), ot.clone())),
                (Rt::Cap(c), "int", [Rt::Int, Rt::Int]) if c == "Random" => {
                    Some((format!("rnd_int({}, {}, {}, {})?", by_ref(&o), xs[0].0, xs[1].0, line), Rt::Int))
                }
                (Rt::Cap(c), "choice", [Rt::List(t)]) if c == "Random" => {
                    let list = if tys[0].strs() { format!("&({}).list()", xs[0].0) } else { by_ref(&xs[0].0) };
                    let t = if t.dynamic() { Rt::Dyn } else { (**t).clone() };
                    Some((format!("rnd_choice({}, {}, {})?", by_ref(&o), list, line), t))
                }
                (Rt::Cap(c), "write", [Rt::Str]) if c == "Terminal" => {
                    Some((format!("term_write({}, {}, {})?", by_ref(&o), by_ref(&xs[0].0), line), Rt::Dyn))
                }
                _ => None,
            };
            if let Some((code, rt)) = fast {
                return (wrap(pre, code), rt);
            }
        }
        // Rekordy z bazy od razu jako struktury.
        if let (Rt::Cap(_), "all", [t], [(coll, Rt::Str)]) = (&ot, name, targs, xs.as_slice()) {
            let rt = self.rt_of(t);
            if let Rt::Rec(n) = &rt {
                self.from_db.insert(n.clone());
                let code = format!("db_all::<{}>({}, {}, &{}, {})?", rt.rs(), by_ref(&o), by_ref(coll), self.ty(t, cx), line);
                return (wrap(pre, code), Rt::List(Box::new(rt)));
            }
        }
        let (pos, named) = arg_lists(args, xs);
        let ts: Vec<String> = targs.iter().map(|t| format!("{}.clone()", self.ty(t, cx))).collect();
        let code = format!(
            "call({}, {}, vec![{}], vec![{}], vec![{}], {})?",
            coerce(o, &ot, &Rt::Dyn),
            q(name),
            pos,
            named,
            ts.join(", "),
            line
        );
        let rt = match (&ot, name) {
            (Rt::Cap(c), "read" | "read_line") if c == "Terminal" => Rt::Str,
            (Rt::Cap(c), "token") if c == "Random" => Rt::Str,
            (Rt::Cap(c), "language" | "opened_link") if c == "Window" => Rt::Str,
            (Rt::List(t), "filter") if **t == Rt::Never => Rt::Never,
            (Rt::Cap(c), "read_bytes") if c == "Terminal" => Rt::Bytes,
            (Rt::Cap(c), "args" | "lines") if c == "Terminal" => Rt::List(Box::new(Rt::Str)),
            (Rt::Cap(c), "chunks") if c == "Terminal" => Rt::List(Box::new(Rt::Bytes)),
            (Rt::Cap(c), "pressed" | "held") if c == "Window" => Rt::List(Box::new(Rt::Str)),
            (Rt::Cap(c), "touched" | "fingers") if c == "Window" => Rt::List(Box::new(Rt::Int)),
            (Rt::Cap(c), "is_open") if c == "Window" => Rt::Bool,
            (Rt::Cap(c), _) if c == "Tcp" => match IO_METHODS.iter().find(|m| m.0 == c && m.1 == name).map(|m| m.3) {
                Some([t]) => self.rt_of(&crate::env::named(t)),
                Some(all @ [_, _, ..]) => self.union_rt(&all.iter().map(|t| crate::env::named(t)).collect::<Vec<_>>(), 0),
                _ => Rt::Dyn,
            },
            _ => Rt::Dyn,
        };
        (wrap(pre, if rt.dynamic() { code } else { format!("from_v::<{}>({})?", rt.rs(), code) }), rt)
    }

    // sort_by na liście z typem: ta sama lista w innej kolejności, bez zamiany elementów na V.
    fn sort_by(&mut self, args: &[Arg], cx: &mut Cx) -> Option<(String, Rt)> {
        let [xs, Arg { value: Expr { kind: ExprKind::Lambda { param, body }, .. }, .. }] = args else { return None };
        let tmp = cx.tmp;
        let (o, ot) = self.ex(&xs.value, cx);
        let Rt::List(et) = &ot else {
            cx.tmp = tmp;
            return None;
        };
        if et.dynamic() {
            cx.tmp = tmp;
            return None;
        }
        let same = matches!(body, LambdaBody::Expr(e) if matches!(&e.kind, ExprKind::Ident(n) if n == param));
        if same && ot.strs() {
            return Some((format!("ssort({})", o), ot));
        }
        let o = if ot.strs() { format!("({}).list()", o) } else { o };
        let code = if same && **et == Rt::Int {
            format!("lsort_same({})", o)
        } else {
            let f = cx.tmp();
            let (pre, clo, r) = self.lambda_t(param, body, et, None, true, false, cx);
            let sort = if matches!(r, Rt::Int | Rt::Str) { "lsort" } else { "lsort_v" };
            format!("{{ let {} = {{ {}{} }}; {}({}, {})? }}", f, pre, clo, sort, o, f)
        };
        Some((if ot.strs() { format!("Strs::L({})", code) } else { code }, ot))
    }

    fn call(&mut self, name: &str, args: &[Arg], _line: usize, cx: &mut Cx) -> (String, Rt) {
        let env = self.env;
        if let Some(info) = env.fns.get(name) {
            let d = info.decl();
            let (prm, ret) = self.sigs.get(name).cloned().unwrap_or((vec![Rt::Dyn; d.params.len()], Rt::Dyn));
            let brw = self.borrowed.get(name).cloned().unwrap_or_default();
            let mut i = 0;
            let mut refs = vec![];
            for a in args {
                let k = match &a.name {
                    Some(n) => d.params.iter().position(|p| &p.name == n),
                    None => {
                        i += 1;
                        Some(i - 1)
                    }
                };
                let r = k.and_then(|k| brw.get(k)) == Some(&true);
                if r {
                    self.unmove(&a.value, cx);
                }
                refs.push(r);
            }
            let mut slots: Vec<Option<(String, Rt)>> = vec![None; d.params.len()];
            let mut i = 0;
            let items: Vec<&Expr> = args.iter().map(|a| &a.value).collect();
            let reorder = args.iter().any(|a| a.name.is_some()) || self.any_taken_later(&items);
            let (pre, xs) = self.items_ref(&items, reorder, &refs, cx);
            for (a, x) in args.iter().zip(xs) {
                match &a.name {
                    Some(n) => {
                        if let Some(k) = d.params.iter().position(|p| &p.name == n) {
                            slots[k] = Some(x);
                        }
                    }
                    None => {
                        if i < slots.len() {
                            slots[i] = Some(x);
                        }
                        i += 1;
                    }
                }
            }
            let mut a = vec![];
            for (k, ((s, p), pr)) in slots.into_iter().zip(&d.params).zip(&prm).enumerate() {
                let (mut c, t) = s.unwrap_or_else(|| ("V::Unit".into(), Rt::Dyn));
                // Zmienna tymczasowa trzyma referencję, a zamiana typu potrzebuje własnej wartości.
                if &t != pr && c.starts_with("(*t") {
                    c.push_str(".clone()");
                }
                let arg = if pr.dynamic() || compatible(&t, pr) {
                    coerce(c, &t, pr)
                } else if let (Rt::Float, Some(c), true) = (pr, flt(&c, &t), self.check_fn(&p.ty, pr).is_none()) {
                    c
                } else {
                    // Warunek zależny od innych parametrów sprawdza sama funkcja.
                    let ty = self.ty_static(outer_cond(&p.ty).as_ref().map_or(&p.ty, |x| &x.0));
                    let wh = q(&format!("{}: parameter {}", name, p.name));
                    format!("arg_v::<{}>(&{}, {}, &Wh::S({}))?", pr.rs(), ty, coerce(c, &t, &Rt::Dyn), wh)
                };
                a.push(if brw.get(k) == Some(&true) { ref_arg(&arg) } else { arg });
            }
            let call = format!("f_{}({})?", ident(name), a.join(", "));
            // Warunek wyniku zależny od parametrów sprawdziła już funkcja, więc dalej to zwykły Int, Bool albo String.
            if ret == Rt::Dyn {
                if let Some(TypeExpr::Name { name: n, args, cond: Some(_), .. }) = &d.ret {
                    let base = match n.as_str() {
                        "Int" => Some(Rt::Int),
                        "Float" => Some(Rt::Float),
                        "Bool" => Some(Rt::Bool),
                        "String" => Some(Rt::Str),
                        "Bytes" => Some(Rt::Bytes),
                        _ => None,
                    };
                    if let (Some(b), true) = (base, args.is_empty()) {
                        return (wrap(pre, format!("from_v::<{}>({})?", b.rs(), call)), b);
                    }
                }
            }
            return (wrap(pre, call), ret);
        }
        if let Some(fs) = self.recs.get(name).cloned() {
            let exact = args.len() == fs.len()
                && fs.iter().all(|(f, _, _)| args.iter().filter(|a| a.name.as_deref() == Some(f.as_str())).count() == 1);
            if exact {
                let items: Vec<&Expr> = args.iter().map(|a| &a.value).collect();
                let (pre, xs) = self.items(&items, true, cx);
                let mut parts = vec![];
                for (f, te, frt) in &fs {
                    let k = args.iter().position(|a| a.name.as_deref() == Some(f.as_str())).unwrap();
                    let (c, t) = xs[k].clone();
                    let wh = format!("Wh::Field({}, {})", q(name), q(f));
                    parts.push(format!("f_{}: {}", ident(f), self.conform_to(c, &t, te, frt, &wh)));
                }
                let (n, parts) = (ident(name), parts.join(", "));
                let new = if self.boxed.contains(name) { format!("S_{n}(Rc::new(F_{n} {{ {parts} }}))") } else { format!("S_{n} {{ {parts} }}") };
                return (wrap(pre, new), Rt::Rec(name.to_string()));
            }
        }
        if env.record_fields(name).is_some() || env.variant_fields(name).is_some() {
            let items: Vec<&Expr> = args.iter().map(|a| &a.value).collect();
            let (pre, xs) = self.items(&items, false, cx);
            let fs: Vec<String> = args
                .iter()
                .zip(xs)
                .map(|(a, (c, t))| format!("({}, {})", q(&a.name.clone().unwrap_or_default()), coerce(c, &t, &Rt::Dyn)))
                .collect();
            let f = if env.record_fields(name).is_some() { "mk" } else { "mkv" };
            return (wrap(pre, format!("{}({}, vec![{}])?", f, q(name), fs.join(", "))), Rt::Dyn);
        }
        if name == RUN_MAIN {
            let items: Vec<&Expr> = args.iter().map(|a| &a.value).collect();
            let (pre, xs) = self.items(&items, args.len() > 1, cx);
            let [a, i] = [("args", "list(vec![])"), ("input", "s(\"\")")].map(|(n, none)| {
                let k = args.iter().position(|a| a.name.as_deref() == Some(n));
                k.map_or(none.to_string(), |k| coerce(xs[k].0.clone(), &xs[k].1, &Rt::Dyn))
            });
            return (wrap(pre, format!("b_run_main({}, {})?", a, i)), Rt::Dyn);
        }
        if let Some(name) = name.strip_prefix(crate::rustlib::CALL) {
            let items: Vec<&Expr> = args.iter().map(|a| &a.value).collect();
            let (pre, xs) = self.items(&items, false, cx);
            let xs: Vec<String> = xs.into_iter().map(|(c, t)| coerce(c, &t, &Rt::Dyn)).collect();
            let call = crate::rustlib::call_rs(env, name, &xs.join(", ")).unwrap_or_else(|| "V::Unit".into());
            return (wrap(pre, call), Rt::Dyn);
        }
        if name == "sort_by" {
            if let Some(r) = self.sort_by(args, cx) {
                return r;
            }
        }
        if let Some((arity, _)) = builtin_fn(name) {
            let items: Vec<&Expr> = args.iter().map(|a| &a.value).collect();
            // put(x.f, k, v) wyjmuje pole dopiero po policzeniu klucza i wartości.
            let (pre, xs) = match items.first() {
                Some(x) if takes(x, &self.moves) || matches!(x.kind, ExprKind::Field { .. }) && self.moves.contains(&key(x)) => self.items_by(call_order(name, &items), &items, &[], cx),
                _ => self.items(&items, self.any_taken_later(&items), cx),
            };
            if xs.len() == arity {
                let tys: Vec<&Rt> = xs.iter().map(|(_, t)| t).collect();
                let c = |k: usize| xs[k].0.clone();
                let s = |k: usize| str_ref(items[k], &xs[k].0);
                let fast = match (name, tys.as_slice()) {
                    ("len", [Rt::Str]) => Some((format!("slen({})", s(0)), Rt::Int)),
                    // len(to_bytes(x)): długość jest znana, więc kopia bajtów jest niepotrzebna.
                    ("len", [Rt::Bytes]) if c(0).strip_prefix("to_bytes_(").is_some_and(|x| closed(x)) => {
                        Some((format!("(({}).len() as i64)", &c(0)["to_bytes_(".len()..c(0).len() - 1]), Rt::Int))
                    }
                    ("bit_and" | "bit_or" | "bit_xor" | "shift_left" | "shift_right", [Rt::Int, Rt::Int]) => {
                        Some((format!("i_{}({}, {})?", name, c(0), c(1)), Rt::Int))
                    }
                    ("at", [Rt::Bytes, Rt::Int]) => {
                        Some((at_sum("byte_add", &c(0), &c(1)).unwrap_or_else(|| format!("byte_at({}, {})?", by_ref(&c(0)), c(1))), Rt::Int))
                    }
                    ("at", [Rt::List(t), Rt::Int]) if t.copy() => {
                        Some((at_sum("at_add", &c(0), &c(1)).unwrap_or_else(|| format!("at_({}, {})?", by_ref(&c(0)), c(1))), (**t).clone()))
                    }
                    ("bytes", [Rt::List(t)]) if **t == Rt::Never => Some(("bytes_(&[])?".into(), Rt::Bytes)),
                    ("bytes", [Rt::List(t)]) if **t == Rt::Int => Some((format!("bytes_({})?", by_ref(&c(0))), Rt::Bytes)),
                    ("to_bytes", [Rt::Str]) => Some((format!("to_bytes_({})", s(0)), Rt::Bytes)),
                    ("slice", [Rt::Bytes, Rt::Int, Rt::Int]) => Some((format!("slice_({}, {}, {})?", by_ref(&c(0)), c(1), c(2)), Rt::Bytes)),
                    // Tekst z fragmentu powstaje od razu, bez kopii bajtów po drodze.
                    ("to_text", [Rt::Bytes]) if c(0).strip_prefix("slice_(").and_then(|x| x.strip_suffix(")?")).is_some_and(|x| closed(x)) => {
                        Some(text_or_not(format!("slice_text({}", &c(0)["slice_(".len()..])))
                    }
                    ("to_text", [Rt::Bytes]) => Some(text_or_not(format!("text_({})", by_ref(&c(0))))),
                    ("to_json", [Rt::Str]) => Some((format!("text_json({})", s(0)), Rt::Str)),
                    ("len", [Rt::List(_) | Rt::Bytes]) => Some((format!("(({}).len() as i64)", by_ref(&c(0))), Rt::Int)),
                    ("at", [Rt::List(t), Rt::Int]) if !t.dynamic() => {
                        let f = if tys[0].strs() { "sat" } else { "at_" };
                        Some((format!("{}({}, {})?", f, by_ref(&c(0)), c(1)), (**t).clone()))
                    }
                    // Bez tego sam odczyt zamieniałby całą listę na V.
                    ("at", [Rt::List(t), Rt::Dyn]) if !t.dynamic() => {
                        let f = if tys[0].strs() { "sat" } else { "at_" };
                        Some((format!("{}({}, from_v::<i64>({})?)?", f, by_ref(&c(0)), c(1)), (**t).clone()))
                    }
                    ("replace_at", [Rt::Bytes, i @ (Rt::Int | Rt::Dyn), x @ (Rt::Int | Rt::Dyn)]) => {
                        Some((format!("bset({}, {}, {})?", c(0), coerce(c(1), i, &Rt::Int), coerce(c(2), x, &Rt::Int)), Rt::Bytes))
                    }
                    ("replace_at", [Rt::List(t), i @ (Rt::Int | Rt::Dyn), x]) => {
                        let el = join(t, x);
                        let to = Rt::List(Box::new(el.clone()));
                        let f = if to.strs() { "sset" } else { "lset" };
                        let (xs, i, x) = (coerce(c(0), tys[0], &to), coerce(c(1), i, &Rt::Int), coerce(c(2), x, &el));
                        Some((format!("{}({}, {}, {})?", f, xs, i, x), to))
                    }
                    // Złączenie świeżo podzielonego tekstu to zamiana, bez listy po drodze.
                    ("join", [Rt::List(_), Rt::Str])
                        if matches!(&items[0].kind, ExprKind::Call { name, .. } if name == "split") && c(0).starts_with("split_(") =>
                    {
                        Some((format!("swap_({}, {})", &c(0)["split_(".len()..c(0).len() - 1], s(1)), Rt::Str))
                    }
                    ("get", [m, k]) if m.dynamic() => {
                        let k = coerce(c(1), k, &Rt::Dyn);
                        Some((match self.value_out(items[0], cx) {
                            Some((f, m)) => format!("{}(&{}, &mut {})?", f, k, m),
                            None => format!("map_get({}, &{})?", by_ref(&c(0)), k),
                        }, Rt::Dyn))
                    }
                    ("has_key", [m, k]) if m.dynamic() => {
                        Some((format!("map_has({}, &{})?", by_ref(&c(0)), coerce(c(1), k, &Rt::Dyn)), Rt::Bool))
                    }
                    ("join", [Rt::List(t), Rt::Str])
                        if **t == Rt::Str
                            && matches!(&items[1].kind, ExprKind::Str(s) if s.is_empty())
                            && (!c(0).starts_with("(*") || c(0).ends_with(".clone()")) =>
                    {
                        Some((format!("Strs::text({})", c(0)), Rt::Str))
                    }
                    ("join", [Rt::List(t), Rt::Str]) if **t == Rt::Str => {
                        Some((format!("join_({}, {})", by_ref(&c(0)), s(1)), Rt::Str))
                    }
                    ("char", [Rt::Int]) => Some((format!("char_({})?", c(0)), Rt::Str)),
                    ("parse_int", [Rt::Str]) => {
                        let none = Rt::Rec("NotANumber".into());
                        let u = Rt::Uni(vec![Rt::Int, none.clone()]);
                        let (a, b) = (coerce("x".into(), &Rt::Int, &u), coerce(none.rs(), &none, &u));
                        Some((format!("match parse_({}) {{ Some(x) => {}, None => {} }}", s(0), a, b), u))
                    }
                    ("parse_ints", [Rt::Str]) => {
                        let (ints, none) = (Rt::List(Box::new(Rt::Int)), Rt::Rec("NotANumber".into()));
                        let u = Rt::Uni(vec![ints.clone(), none.clone()]);
                        let (a, b) = (coerce("Rc::new(x)".into(), &ints, &u), coerce(none.rs(), &none, &u));
                        Some((format!("match ints_({}) {{ Some(x) => {}, None => {} }}", s(0), a, b), u))
                    }
                    ("parse_float", [Rt::Str]) => {
                        let none = Rt::Rec("NotANumber".into());
                        let u = Rt::Uni(vec![Rt::Float, none.clone()]);
                        let (a, b) = (coerce("x".into(), &Rt::Float, &u), coerce(none.rs(), &none, &u));
                        Some((format!("match float_({}) {{ Some(x) => {}, None => {} }}", s(0), a, b), u))
                    }
                    ("matches", [Rt::Str, Rt::Str]) if matches!(&items[1].kind, ExprKind::Str(x) if Regex::new(x).is_ok()) => {
                        let ExprKind::Str(x) = &items[1].kind else { unreachable!() };
                        let re = self.konst("Regex", format!("regex_({})", q(x)));
                        Some((format!("matches_({}, {})", s(0), re), Rt::Bool))
                    }
                    ("to_string", [Rt::Int]) => Some((format!("int_str({})", c(0)), Rt::Str)),
                    ("to_string", [Rt::Str]) => Some((c(0), Rt::Str)),
                    ("contains", [Rt::List(t), Rt::Str]) if **t == Rt::Str => {
                        Some((format!("shas({}, {})", by_ref(&c(0)), s(1)), Rt::Bool))
                    }
                    ("contains", [Rt::List(t), x]) if **t == **x && !t.dynamic() => {
                        Some((format!("lhas({}, {})", by_ref(&c(0)), by_ref(&c(1))), Rt::Bool))
                    }
                    ("lower" | "upper", [Rt::Str]) => Some((format!("{}_({})", name, by_ref(&c(0))), Rt::Str)),
                    ("remove" | "drop_prefix", [Rt::Str, Rt::Str]) => {
                        Some((format!("{}_({}, {})", name, by_ref(&c(0)), s(1)), Rt::Str))
                    }
                    ("pad_left", [Rt::Str, Rt::Int, Rt::Str]) => {
                        Some((format!("pad_({}, {}, {})", by_ref(&c(0)), c(1), s(2)), Rt::Str))
                    }
                    ("only_digits", [Rt::Str]) => Some((format!("only_digits({})", s(0)), Rt::Bool)),
                    ("to_string", [Rt::Float]) => Some((format!("Str::from(float_text({}))", c(0)), Rt::Str)),
                    ("to_float", [Rt::Int | Rt::Float]) => Some((flt(&c(0), tys[0]).unwrap(), Rt::Float)),
                    ("sqrt", [Rt::Int | Rt::Float]) => Some((format!("fsqrt({})?", flt(&c(0), tys[0]).unwrap()), Rt::Float)),
                    ("floor", [Rt::Int]) => Some((c(0), Rt::Int)),
                    ("floor", [Rt::Float]) => Some((format!("ffloor({})?", c(0)), Rt::Int)),
                    ("abs", [Rt::Float | Rt::Int]) => Some((format!("({}).abs()", c(0)), tys[0].clone())),
                    ("min" | "max", [Rt::Int, Rt::Int]) => Some((format!("i{}({}, {})", name, c(0), c(1)), Rt::Int)),
                    ("min" | "max", [Rt::Int | Rt::Float, Rt::Int | Rt::Float]) => {
                        Some((format!("f{}({}, {})", name, flt(&c(0), tys[0]).unwrap(), flt(&c(1), tys[1]).unwrap()), Rt::Float))
                    }
                    ("round", [Rt::Float, Rt::Int]) => Some((format!("from_v::<f64>(fround({}, {})?)?", c(0), c(1)), Rt::Float)),
                    ("contains", [Rt::Str, Rt::Str]) => {
                        let ascii = match &items[1].kind {
                            ExprKind::Str(x) if x.len() == 1 => Some(x.as_bytes()[0]),
                            ExprKind::Call { name, args } if name == "char" && !env.fns.contains_key("char") => {
                                match args[0].value.kind {
                                    ExprKind::Int(x @ 0..=127) => Some(x as u8),
                                    _ => None,
                                }
                            }
                            _ => None,
                        };
                        let code = match ascii {
                            Some(x) => format!("has_byte({}, {x})", by_ref(&c(0))),
                            None => format!("str_contains({}, {})", s(0), s(1)),
                        };
                        Some((code, Rt::Bool))
                    }
                    ("starts_with", [Rt::Str, Rt::Str]) => Some((format!("starts_({}, {})", s(0), s(1)), Rt::Bool)),
                    ("trim", [Rt::Str]) => Some((format!("trim_({})", by_ref(&c(0))), Rt::Str)),
                    ("split", [Rt::Str, Rt::Str]) => {
                        Some((format!("split_({}, {})", by_ref(&c(0)), s(1)), Rt::List(Box::new(Rt::Str))))
                    }
                    ("chars", [Rt::Str]) => Some((format!("chars_({})", by_ref(&c(0))), Rt::List(Box::new(Rt::Str)))),
                    _ => None,
                };
                if let Some((code, rt)) = fast {
                    return (wrap(pre, code), rt);
                }
            }
            let first = xs.first().map(|(_, t)| t.clone());
            let real = xs.iter().any(|(_, t)| *t == Rt::Float);
            let mut a: Vec<String> = xs.into_iter().map(|(c, t)| coerce(c, &t, &Rt::Dyn)).collect();
            a.truncate(arity);
            while a.len() < arity {
                a.push("V::Unit".into());
            }
            let rt = match name {
                "to_string" | "to_json" | "trim" | "lower" | "upper" | "remove" | "drop_prefix" | "pad_left" | "join"
                | "char" | "to_hex" | "password_hash" => Rt::Str,
                "len" | "floor" | "bit_and" | "bit_or" | "bit_xor" | "shift_left" | "shift_right" => Rt::Int,
                "has_key" | "starts_with" | "contains" | "matches" | "only_digits" | "nip_checksum_ok" | "valid_email" | "password_matches" => Rt::Bool,
                "bytes" | "to_bytes" | "slice" | "sha256" => Rt::Bytes,
                "replace_at" => match first {
                    Some(t @ (Rt::Bytes | Rt::List(_))) => t,
                    t => t.unwrap_or(Rt::Dyn).of_unknown(),
                },
                "segments" | "split" | "chars" => Rt::List(Box::new(Rt::Str)),
                "at" if first == Some(Rt::List(Box::new(Rt::Never))) => Rt::Never,
                "to_float" | "sqrt" => Rt::Float,
                "min" | "max" if real => Rt::Float,
                _ => Rt::Dyn,
            };
            let code = format!("b_{}({})?", name, a.join(", "));
            let code = if rt.dynamic() { code } else { format!("from_v::<{}>({})?", rt.rs(), code) };
            return (wrap(pre, code), rt);
        }
        ("V::Unit".into(), Rt::Dyn)
    }
}

fn f64_lit(x: f64) -> String {
    format!("{:?}", x)
}

// Podpowiedzi dla generatora danych w property. Późniejsza podpowiedź tego samego pola wygrywa.
pub fn hints(c: &Expr) -> Hints {
    let mut h = Hints::default();
    let mut conj = vec![];
    flatten_and(c, &mut conj);
    let is_p = |e: &Expr| matches!(&e.kind, ExprKind::Ident(n) if n == VALUE);
    let len_of_p = |e: &Expr| matches!(&e.kind, ExprKind::Call { name, args } if name == "len" && args.len() == 1 && is_p(&args[0].value));
    let lit = |e: &Expr| -> Option<f64> {
        match &e.kind {
            ExprKind::Int(n) => Some(*n as f64),
            ExprKind::Dec(s) | ExprKind::Float(s) => s.parse().ok(),
            _ => None,
        }
    };
    let num = |e: &Expr| match &e.kind {
        ExprKind::Neg(x) => lit(x).map(|n| -n),
        _ => lit(e),
    };
    for e in conj {
        match &e.kind {
            ExprKind::Bin { op, l, r } if is_p(l) => {
                if let Some(n) = num(r) {
                    match *op {
                        ">" => (h.min, h.min_ex) = (Some(n), true),
                        ">=" => h.min = Some(n),
                        "<" => (h.max, h.max_ex) = (Some(n), true),
                        "<=" => h.max = Some(n),
                        _ => {}
                    }
                }
            }
            ExprKind::Bin { op, l, r } if len_of_p(l) => {
                if let Some(n) = num(r) {
                    let n = n as i64;
                    match *op {
                        "==" => h.len = Some(n),
                        ">" => h.minlen = Some(n + 1),
                        ">=" => h.minlen = Some(n),
                        "<" => h.maxlen = Some(n - 1),
                        "<=" => h.maxlen = Some(n),
                        _ => {}
                    }
                }
            }
            ExprKind::Call { name, args } if !args.is_empty() && is_p(&args[0].value) => {
                let s = args
                    .get(1)
                    .and_then(|a| if let ExprKind::Str(s) = &a.value.kind { Some(s.clone()) } else { None });
                match (name.as_str(), s) {
                    ("matches", Some(s)) => h.re = Some(Box::leak(s.into_boxed_str())),
                    ("starts_with", Some(s)) => h.prefix = Some(Box::leak(s.into_boxed_str())),
                    ("only_digits", _) | ("nip_checksum_ok", _) => h.digits = true,
                    ("valid_email", _) => h.email = true,
                    _ => {}
                }
            }
            _ => {}
        }
    }
    h
}

// Człon warunku, z którego da się policzyć część wartości (runtime::Link), np. `len(value.values) == value.rows * value.cols`.
pub struct LinkOf<'e> {
    pub path: Vec<&'e str>,
    pub len: bool,
    pub op: &'static str,
    pub own: bool,
    pub to: &'e Expr,
}

pub fn links(c: &Expr) -> Vec<LinkOf<'_>> {
    // Sprawdzana wartość, jej pole albo długość jednego z nich.
    fn place(e: &Expr) -> Option<Vec<&str>> {
        match &e.kind {
            ExprKind::Ident(n) if n == VALUE => Some(vec![]),
            ExprKind::Field { obj, name } => {
                let mut p = place(obj)?;
                p.push(name);
                Some(p)
            }
            _ => None,
        }
    }
    fn goal(e: &Expr) -> Option<(Vec<&str>, bool)> {
        match &e.kind {
            ExprKind::Call { name, args } if name == "len" && args.len() == 1 => Some((place(&args[0].value)?, true)),
            _ => Some((place(e)?, false)),
        }
    }
    let mut conj = vec![];
    flatten_and(c, &mut conj);
    let mut out = vec![];
    for e in conj {
        let ExprKind::Bin { op, l, r } = &e.kind else { continue };
        let (op, back) = match *op {
            "==" => ("==", "=="),
            ">" => (">", "<"),
            ">=" => (">=", "<="),
            "<" => ("<", ">"),
            "<=" => ("<=", ">="),
            _ => continue,
        };
        let ((path, len), op, to) = match (goal(l), goal(r)) {
            (Some(p), _) => (p, op, &**r),
            (None, Some(p)) => (p, back, &**l),
            _ => continue,
        };
        let own = crate::moves::expr_names(to).contains(VALUE);
        // Warunku na całej wartości, który sam ją czyta, nie da się policzyć, a stałą ma już Hints.
        let known = op != "==" || len;
        let fixed = matches!(&to.kind, ExprKind::Int(_) | ExprKind::Dec(_) | ExprKind::Float(_) | ExprKind::Neg(_));
        if path.is_empty() && (own || known && fixed && std::ptr::eq(to, &**r)) {
            continue;
        }
        out.push(LinkOf { path, len, op, own, to });
    }
    out
}

fn hints_rs(h: &Hints) -> String {
    let mut f: Vec<String> = vec![];
    let num = |x: Option<f64>| x.map(|n| format!("Some({})", f64_lit(n)));
    let int = |x: Option<i64>| x.map(|n| format!("Some({})", n));
    let text = |x: Option<&str>| x.map(|t| format!("Some({})", q(t)));
    let flag = |x: bool| x.then(|| "true".to_string());
    for (k, v) in [
        ("min", num(h.min)),
        ("min_ex", flag(h.min_ex)),
        ("max", num(h.max)),
        ("max_ex", flag(h.max_ex)),
        ("len", int(h.len)),
        ("minlen", int(h.minlen)),
        ("maxlen", int(h.maxlen)),
        ("re", text(h.re)),
        ("prefix", text(h.prefix)),
        ("digits", flag(h.digits)),
        ("email", flag(h.email)),
    ] {
        if let Some(v) = v {
            f.push(format!("{}: {}, ", k, v));
        }
    }
    format!("Hints {{ {}..Default::default() }}", f.concat())
}

fn flatten_and<'e>(e: &'e Expr, out: &mut Vec<&'e Expr>) {
    match &e.kind {
        ExprKind::Bin { op: "&&", l, r } => {
            flatten_and(l, out);
            flatten_and(r, out);
        }
        _ => out.push(e),
    }
}

// Argumenty metody uprawnienia: pozycyjne i nazwane.
fn arg_lists(args: &[Arg], xs: Vec<(String, Rt)>) -> (String, String) {
    let (mut pos, mut named) = (vec![], vec![]);
    for (a, (c, t)) in args.iter().zip(xs) {
        let c = coerce(c, &t, &Rt::Dyn);
        match &a.name {
            Some(n) => named.push(format!("({}, {})", q(n), c)),
            None => pos.push(c),
        }
    }
    (pos.join(", "), named.join(", "))
}

// Zasoby z sekcji jako Spec dla runtime; zasoby z `fakes` biorą opis z [resources.test].
fn spec_rs(project: &Project, env: &Env, section: &str, fakes: &[String]) -> String {
    let late = crate::late::of(project, env);
    let entries = project.toml.get(section).cloned().unwrap_or_default();
    let test = project.toml.get("resources.test").cloned().unwrap_or_default();
    let mut items = vec![];
    for e in &entries {
        let e = match test.iter().find(|t| fakes.contains(&e.key) && t.key == e.key) {
            Some(t) => t,
            None => e,
        };
        let get = |k: &str| match e.value.get(k) {
            Some(toml::Value::Str(s)) => Some(s.clone()),
            _ => None,
        };
        let opt = |x: Option<String>| match x {
            Some(s) => format!("Some({})", q(&s)),
            None => "None".into(),
        };
        let fake = match get("fake") {
            Some(f) => format!("Some(&f_{})", ident(&f)),
            None => "None".into(),
        };
        let seed = match e.value.get("seed") {
            Some(toml::Value::Int(n)) => Some(n.to_string()),
            _ => get("seed"),
        };
        let ty = get("type").unwrap_or_default();
        let args = match e.value.get("args") {
            Some(toml::Value::List(xs)) => {
                let a: Vec<String> = xs.iter().filter_map(|x| if let toml::Value::Str(s) = x { Some(q(s)) } else { None }).collect();
                format!("Some(&[{}])", a.join(", "))
            }
            _ => "None".into(),
        };
        // Pliki strony wchodzą do programu, więc działa on bez katalogu projektu. rustc nie kompiluje
        // drugi raz tego samego kodu, stąd skrót treści w komentarzu.
        let public = match get("static") {
            Some(dir) => {
                let files = crate::runtime::public_files(&project.root.join(dir)).unwrap_or_default();
                let one = |(name, at): &(String, std::path::PathBuf)| {
                    let mut h = std::hash::DefaultHasher::new();
                    std::fs::read(at).unwrap_or_default().hash(&mut h);
                    format!("({}, include_bytes!({}) as &[u8] /* {:016x} */)", q(name), q(&at.to_string_lossy()), h.finish())
                };
                format!("Some(Public::Files(&[{}]))", files.iter().map(one).collect::<Vec<_>>().join(", "))
            }
            None => "None".into(),
        };
        let late = match &late {
            Some(names) if ty == "Server" => format!("Some(&[{}])", names.iter().map(|n| q(n)).collect::<Vec<_>>().join(", ")),
            _ => "None".into(),
        };
        items.push(format!(
            "({}, Spec {{ mk: {}, ty: {}, url: {}, now: {}, fake: {}, seed: {}, seed_env: {}, listen: {}, token_env: {}, login_env: {}, ca: {}, dir: {}, args: {}, input: {}, cors: {}, public: {}, late: {} }})",
            q(&e.key),
            crate::runtime::maker(&ty).0,
            q(&ty),
            opt(get("url")),
            opt(get("now")),
            fake,
            opt(seed),
            opt(get("seed_env")),
            opt(get("listen")),
            opt(get("token_env")),
            opt(get("login_env")),
            opt(get("ca")),
            opt(get("dir")),
            args,
            opt(get("input")),
            opt(get("cors")),
            public,
            late
        ));
    }
    format!("fn spec() -> Vec<(&'static str, Spec)> {{\n    vec![{}]\n}}\n", items.join(", "))
}
