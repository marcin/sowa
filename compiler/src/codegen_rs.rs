// Generator Rusta dla `sowa build`, `sowa test --release` i `sowa run --release`: te same testy i ten sam program co
// codegen.rs, ale jako program w Ruście, który rustc kompiluje razem z runtime.rs do jednego pliku
// wykonywalnego.
//
// Nazwy: zmienne v_nazwa, funkcje f_nazwa, rekordy S_Nazwa, sprawdzenia warunków typu k_N, typy
// i stałe bez zmiennych z otoczenia to funkcje c_N z wartością w thread_local. Błąd idzie przez `?`.
// `or` i `try` są rozwinięte w miejscu: return w bloku `or` wychodzi z najbliższej funkcji albo
// lambdy, tak jak $Ret w JS.
//
// Typy w kompilacji (Rt): Int to i64, Bool to bool, String to Rc<str>, List<T> to Rc<Vec<T>>, a rekord
// użytkownika to struct. Reszta (Money, daty, warianty, unie, uprawnienia) to dynamiczne V z runtime.
// Typ zmiennej to złączenie typów wszystkich przypisanych do niej wartości. Generator liczy go
// punktem stałym: generuje ciało z podpowiedziami z poprzedniego przebiegu, aż przestaną się zmieniać.
// Warunek typu na wartości z typem w kompilacji sprawdza funkcja k_N; wartość, która raz przeszła
// sprawdzenie, nie jest sprawdzana znowu (pola rekordu, elementy listy).

use crate::ast::*;
use crate::env::*;
use crate::moves::*;
use crate::project::Project;
use crate::runtime::Hints;
use crate::toml;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write;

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

// Typ wartości znany w kompilacji. Never to typ elementu pustej listy.
#[derive(Clone, PartialEq, Debug)]
enum Rt {
    Never,
    Dyn,
    Int,
    Float,
    Bool,
    Str,
    Bytes,
    List(Box<Rt>),
    Rec(String),
    Cap(String),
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
    fn copy(&self) -> bool {
        matches!(self, Rt::Int | Rt::Float | Rt::Bool)
    }
    fn rs(&self) -> String {
        match self {
            Rt::Never | Rt::Dyn | Rt::Cap(_) => "V".into(),
            Rt::Int => "i64".into(),
            Rt::Float => "f64".into(),
            Rt::Bool => "bool".into(),
            Rt::Str => "Rc<str>".into(),
            Rt::Bytes => "Rc<Vec<u8>>".into(),
            Rt::List(t) => format!("Rc<Vec<{}>>", t.rs()),
            Rt::Rec(n) => format!("S_{}", ident(n)),
        }
    }
}

fn join(a: &Rt, b: &Rt) -> Rt {
    match (a, b) {
        (Rt::Never, x) | (x, Rt::Never) => x.clone(),
        (Rt::List(x), Rt::List(y)) => Rt::List(Box::new(join(x, y))),
        _ if a == b => a.clone(),
        _ => Rt::Dyn,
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
    match (from, to) {
        (Rt::List(_), Rt::List(b)) => {
            if code == EMPTY {
                "Rc::new(Vec::new())".into()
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

struct Cx {
    // Zmienne w zakresach: typ i klucz deklaracji (0 dla typu ustalonego z góry).
    scopes: Vec<HashMap<String, (Rt, usize)>>,
    // Nazwy z otoczenia użyte w lambdzie albo warunku typu: trzeba je sklonować do domknięcia.
    caps: Vec<HashSet<String>>,
    ret: Ret,
    // Typ wyniku funkcji albo lambdy i typ z sygnatury.
    ret_rt: Rt,
    ret_te: Option<TypeExpr>,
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
    // Zmienne typu V, o których wiadomo, jaki rekord albo wariant trzymają: `Wariant x => ...` i parametr `x: Wariant`.
    named: HashMap<String, String>,
}

impl Cx {
    fn new(file: &str, ret: Ret) -> Cx {
        Cx {
            scopes: vec![HashMap::new()],
            caps: vec![],
            ret,
            ret_rt: Rt::Dyn,
            ret_te: None,
            fname: String::new(),
            rets: vec![],
            keep: None,
            tmp: 0,
            file: file.to_string(),
            hints: HashMap::new(),
            seen: HashMap::new(),
            named: HashMap::new(),
        }
    }
    fn has(&self, n: &str) -> bool {
        self.scopes.iter().any(|s| s.contains_key(n))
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
    consts: String,
    const_ids: HashMap<String, usize>,
    // Odczyty zmiennych, które przenoszą wartość zamiast ją klonować (moves.rs).
    moves: Moves,
    // Rekordy jako struct: pola w kolejności z definicji.
    recs: BTreeMap<String, RecFields<'a>>,
    // Typy parametrów i wyniku funkcji.
    sigs: HashMap<String, (Vec<Rt>, Rt)>,
    // Parametry przez referencję: ciało ich nie zmienia ani nie przenosi.
    borrowed: HashMap<String, Vec<bool>>,
    // Przypisania `x = at(xs, i)` z referencją do elementu (moves::ref_lets).
    ref_lets: HashSet<usize>,
    // Funkcje k_N według typu.
    checks: HashMap<String, Option<String>>,
    // Testy mutacyjne: funkcje, których ciała dostają mutanty (pusty zbiór = wszystkie poza main
    // i atrapami), i mutanty w kolejności numerów (mutate.rs).
    pub mutate: Option<HashSet<String>>,
    pub mutants: Vec<Mutant>,
    mut_on: bool,
    fakes: HashSet<String>,
}

pub struct Mutant {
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
    table.retain(|k, _| seen[k] == 1);
    if table.len() < 16 {
        table.clear();
    }
    table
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

// Warunek typu, który zależy tylko od sprawdzanej wartości i funkcji wbudowanych.
fn simple(e: &Expr, param: &str) -> bool {
    match &e.kind {
        ExprKind::Int(_) | ExprKind::Dec(_) | ExprKind::Float(_) | ExprKind::Str(_) | ExprKind::Bool(_) => true,
        ExprKind::Ident(n) => n == param,
        ExprKind::List(xs) => xs.iter().all(|x| simple(x, param)),
        ExprKind::Call { name, args } => builtin_fn(name).is_some() && args.iter().all(|a| simple(&a.value, param)),
        ExprKind::Field { obj, .. } => simple(obj, param),
        ExprKind::Bin { l, r, .. } => simple(l, param) && simple(r, param),
        ExprKind::Not(x) | ExprKind::Neg(x) => simple(x, param),
        _ => false,
    }
}

impl<'a> Gen<'a> {
    pub fn new(env: &'a Env<'a>) -> Gen<'a> {
        Gen {
            env,
            consts: String::new(),
            const_ids: HashMap::new(),
            moves: Moves::new(),
            recs: BTreeMap::new(),
            sigs: HashMap::new(),
            borrowed: HashMap::new(),
            ref_lets: HashSet::new(),
            checks: HashMap::new(),
            mutate: None,
            mutants: vec![],
            mut_on: false,
            fakes: HashSet::new(),
        }
    }

    // Zapisuje możliwy mutant; wykonuje go vm.rs. To samo wyrażenie bywa generowane dwa razy.
    fn mutant(&mut self, e: &Expr, op: Option<&'static str>, cx: &Cx, desc: String) {
        if self.mut_on && !self.mutants.iter().any(|m| m.at == key(e)) {
            let (file, fname) = (cx.file.clone(), cx.fname.clone());
            self.mutants.push(Mutant { file, line: e.line, fname, desc, at: key(e), op });
        }
    }

    // Stała liczona raz na wątek.
    fn konst(&mut self, ty: &str, expr: String) -> String {
        let key = format!("{}|{}", ty, expr);
        if let Some(id) = self.const_ids.get(&key) {
            return format!("c_{}()", id);
        }
        let id = self.const_ids.len() + 1;
        self.const_ids.insert(key, id);
        writeln!(
            self.consts,
            "fn c_{id}() -> {ty} {{ thread_local! {{ static C: {ty} = {expr}; }} C.with(|c| c.clone()) }}"
        )
        .unwrap();
        format!("c_{}()", id)
    }

    // ---------- typy w kompilacji ----------

    fn rt_of(&self, t: &TypeExpr) -> Rt {
        self.rt_of_d(t, 0)
    }

    fn rt_of_d(&self, t: &TypeExpr, depth: usize) -> Rt {
        if depth > 20 {
            return Rt::Dyn;
        }
        let TypeExpr::Name { name, args, cond, .. } = t else { return Rt::Dyn };
        if let Some(c) = cond {
            if !simple(&c.expr, &c.param) {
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
        self.fakes = fakes.clone();
        // Rekord, który zawiera sam siebie wprost (nie przez listę), zostaje dynamiczny.
        let mut cand: BTreeMap<String, &'a Vec<Field>> = BTreeMap::new();
        for (name, (t, _)) in &env.types {
            if let TypeBody::Record(fs) = &t.body {
                cand.insert(name.clone(), fs);
            }
        }
        loop {
            self.recs = cand
                .iter()
                .map(|(n, fs)| (n.clone(), fs.iter().map(|f| (f.name.clone(), &f.ty, Rt::Dyn)).collect()))
                .collect();
            let rts: BTreeMap<String, Vec<Rt>> =
                cand.iter().map(|(n, fs)| (n.clone(), fs.iter().map(|f| self.rt_of(&f.ty)).collect())).collect();
            let direct = |n: &str| -> Vec<String> {
                rts[n].iter().filter_map(|r| if let Rt::Rec(m) = r { Some(m.clone()) } else { None }).collect()
            };
            let mut cyclic = vec![];
            for n in cand.keys() {
                let mut stack = direct(n);
                let mut seen = HashSet::new();
                while let Some(m) = stack.pop() {
                    if &m == n {
                        cyclic.push(n.clone());
                        break;
                    }
                    if seen.insert(m.clone()) {
                        stack.extend(direct(&m));
                    }
                }
            }
            if cyclic.is_empty() {
                for (n, fs) in self.recs.iter_mut() {
                    for (f, r) in fs.iter_mut().zip(&rts[n]) {
                        f.2 = r.clone();
                    }
                }
                break;
            }
            for n in cyclic {
                cand.remove(&n);
            }
        }
        for (name, info) in &env.fns {
            let d = info.decl();
            let sig = if fakes.contains(name) || info.body().is_none() {
                (vec![Rt::Dyn; d.params.len()], Rt::Dyn)
            } else {
                let ps = d.params.iter().map(|p| self.rt_of(&p.ty)).collect();
                let ret = match (&d.ret, info.body()) {
                    (Some(r), Some(b)) if always_returns(b) => self.rt_of(r),
                    _ => Rt::Dyn,
                };
                (ps, ret)
            };
            if let Some(body) = info.body() {
                Live { outer: &HashSet::new(), moves: &mut self.moves }.body(body);
                self.ref_lets.extend(ref_lets(body, &self.moves));
                let mut set = HashSet::new();
                assigned(body, &mut set);
                let b = d
                    .params
                    .iter()
                    .zip(&sig.0)
                    .map(|(p, rt)| {
                        !rt.dynamic() && !rt.copy() && !set.contains(&p.name) && !moved_any(body, &p.name, &self.moves)
                    })
                    .collect();
                self.borrowed.insert(name.clone(), b);
            }
            self.sigs.insert(name.clone(), sig);
        }
    }

    fn structs_rs(&mut self, out: &mut String) {
        for (n, fs) in &self.recs {
            let s = format!("S_{}", ident(n));
            let decl: Vec<String> = fs.iter().map(|(f, _, rt)| format!("f_{}: {}", ident(f), rt.rs())).collect();
            let tv: Vec<String> = fs.iter().map(|(f, _, _)| format!("({}, self.f_{}.tv())", q(f), ident(f))).collect();
            let fv: Vec<String> = fs.iter().map(|(f, _, _)| format!("f_{}: from_v(fget(&o, {}))?", ident(f), q(f))).collect();
            let eqv: Vec<String> = fs.iter().map(|(f, _, _)| format!("self.f_{0}.eqv(&o.f_{0})", ident(f))).collect();
            writeln!(
                out,
                "#[derive(Clone)]\nstruct {s} {{ {} }}\nimpl Val for {s} {{\n    fn tv(self) -> V {{ V::Rec(Rc::new(Obj {{ n: {n}, f: vec![{}] }})) }}\n    fn fv(v: V) -> Result<Self, Ctl> {{ match v {{ V::Rec(o) if o.n == {n} => Ok({s} {{ {} }}), v => bad(&v) }} }}\n    fn eqv(&self, o: &Self) -> bool {{ true{} }}\n}}\n",
                decl.join(", "),
                tv.join(", "),
                fv.join(", "),
                eqv.iter().map(|e| format!(" && {}", e)).collect::<String>(),
                n = q(n),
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
        let TypeExpr::Name { name, args, cond, .. } = t else { return None };
        let mut body = String::new();
        if name == "List" {
            if let (Some(a), Rt::List(et)) = (args.first(), rt) {
                if let Some(k) = self.check_fn_d(a, et, depth + 1) {
                    let _ = write!(body, "for e in x.iter() {{ if !{}(e)? {{ return Ok(false); }} }} ", k);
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
                    let _ = write!(body, "if !{}(x)? {{ return Ok(false); }} ", k);
                }
            }
        }
        if let Some(c) = cond {
            let mut cx = Cx::new("", Ret::Plain);
            cx.ret_rt = Rt::Bool;
            cx.declare(&c.param, rt.clone(), 0);
            let (code, crt) = self.ex(&c.expr, &mut cx);
            let ok = if crt == Rt::Bool {
                code
            } else {
                format!("matches!({}, V::Bool(true))", coerce(code, &crt, &Rt::Dyn))
            };
            let _ = write!(body, "let {}: {} = x.clone(); if !({}) {{ return Ok(false); }} ", v(&c.param), rt.rs(), ok);
        }
        let r = if body.is_empty() {
            None
        } else {
            let id = self.checks.values().filter(|x| x.is_some()).count() + 1;
            writeln!(self.consts, "fn k_{}(x: &{}) -> Result<bool, Ctl> {{ {}Ok(true) }}", id, rt.rs(), body).unwrap();
            Some(format!("k_{}", id))
        };
        self.checks.insert(key, r.clone());
        r
    }

    // Wartość typu from jako wartość typu te (w kompilacji to), z tym samym błędem co conform.
    fn conform_to(&mut self, code: String, from: &Rt, te: &TypeExpr, to: &Rt, wh: &str) -> String {
        if let (Rt::Int, Rt::Float) = (from, to) {
            return self.conform_to(format!("({} as f64)", code), to, te, to, wh);
        }
        let t = self.ty_static(te);
        if to.dynamic() {
            return format!("conform(&{}, {}, &{})?", t, coerce(code, from, &Rt::Dyn), wh);
        }
        if compatible(from, to) {
            let c = coerce(code, from, to);
            return match self.check_fn(te, to) {
                None => c,
                Some(k) => format!(
                    "{{ let ck = {}; if !matches!({}(&ck), Ok(true)) {{ return Err(fail_conform(to_v(ck), &{}, &{})); }} ck }}",
                    c, k, t, wh
                ),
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
                        let h = hints_rs(&hints(c));
                        cx.caps.push(HashSet::new());
                        cx.scopes.push(HashMap::new());
                        // Domknięcie warunku ma własne kopie parametrów, także tych przekazanych przez referencję.
                        for n in expr_names(&c.expr) {
                            if let Some((rt, REF)) = cx.get(&n) {
                                cx.declare(&n, rt, 0);
                            }
                        }
                        cx.declare(&c.param, Rt::Dyn, 0);
                        let body = self.exd(&c.expr, cx);
                        cx.scopes.pop();
                        let caps = cx.pop_caps();
                        format!(
                            "trefine({}, {{ {}Rc::new(move |{}: V| -> R {{ {}Ok({}) }}) }}, {}, {})",
                            base,
                            clones(&caps),
                            v(&c.param),
                            clones(&caps),
                            body,
                            q(&src),
                            h
                        )
                    }
                }
            }
        }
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

    fn fns_rs(&mut self, out: &mut String) {
        let env = self.env;
        for (name, info) in &env.fns {
            let Some(body) = info.body() else { continue };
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
            writeln!(out, "fn f_{}({}) -> Result<{}, Ctl> {{", ident(name), params.join(", "), ret.rs()).unwrap();
            let path = f.path.clone();
            let mutate = self.mutate.as_ref().is_some_and(|m| m.is_empty() || m.contains(name)) && name != "main" && !self.fakes.contains(name);
            let start = self.mutants.len();
            let mk = || {
                let mut cx = Cx::new(&path, Ret::Conform);
                cx.fname = name.clone();
                cx.ret_rt = ret.clone();
                cx.ret_te = d.ret.clone();
                cx
            };
            let text = self.infer(&mk, &mut |g, cx| {
                let mut o = String::new();
                for ((p, rt), b) in d.params.iter().zip(&prm).zip(&brw) {
                    cx.declare(&p.name, rt.clone(), if *b { REF } else { 0 });
                    if let (Rt::Dyn, TypeExpr::Name { name: t, cond: None, .. }) = (rt, &p.ty) {
                        cx.named.insert(p.name.clone(), t.clone());
                    }
                    let wh = format!("Wh::S({})", q(&format!("{}: parametr {}", name, p.name)));
                    if rt.dynamic() {
                        let t = g.ty(&p.ty, cx);
                        writeln!(o, "    {} = conform(&{}, {}, &{})?;", v(&p.name), t, v(&p.name), wh).unwrap();
                    } else if let Some(k) = g.check_fn(&p.ty, rt) {
                        let t = g.ty_static(&p.ty);
                        writeln!(
                            o,
                            "    if !matches!({}(&{}), Ok(true)) {{ return Err(fail_conform(to_v({}.clone()), &{}, &{})); }}",
                            k,
                            v(&p.name),
                            v(&p.name),
                            t,
                            wh
                        )
                        .unwrap();
                    }
                }
                if ret.dynamic() {
                    let t = match &d.ret {
                        Some(r) => g.ty(r, cx),
                        None => "tany()".into(),
                    };
                    writeln!(o, "    let rt: T = {};", t).unwrap();
                    writeln!(o, "    let rtn: &str = {};", q(&format!("{}: wynik", name))).unwrap();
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
            out.push_str(&text);
            out.push_str("}\n\n");
        }
    }

    // Cały program testów bez runtime.
    pub fn tests_program(&mut self, project: &Project, test_res: &[String]) -> String {
        self.prepare(project);
        let mut out = String::new();
        self.structs_rs(&mut out);
        self.types_rs(&mut out);
        self.fns_rs(&mut out);
        let env = self.env;
        let mut tests: Vec<String> = vec![];
        let mut n = 0;
        for (name, info) in &env.fns {
            for (d, f) in [info.spec, info.imp].into_iter().flatten() {
                for ex in &d.examples {
                    let src = if ex.multiline {
                        format!("przykład {}", name)
                    } else {
                        ex_src(&ex.stmts)
                    };
                    n += 1;
                    let body = self.test_fn(&f.path, &ex.stmts, test_res, &[]);
                    writeln!(out, "fn t_{}(r: &Res, p: &[V]) -> R {{\n{}    Ok(V::Unit)\n}}\n", n, body).unwrap();
                    tests.push(format!(
                        "Test {{ kind: \"example\", fname: {}, file: {}, line: {}, src: {}, gens: None, run: &t_{} }}",
                        q(name),
                        q(&f.path),
                        ex.line,
                        q(&src),
                        n
                    ));
                }
                for pr in &d.properties {
                    let ps: Vec<&Param> = d.params.iter().filter(|p| !crate::codegen::is_cap(&p.ty)).collect();
                    let mut gens = vec![];
                    let mut cx = Cx::new(&f.path, Ret::Test);
                    // Typ może odwoływać się do wcześniejszych parametrów, czyli do wylosowanych już wartości.
                    let mut seen = String::new();
                    for (i, p) in ps.iter().enumerate() {
                        let t = self.ty(&p.ty, &mut cx);
                        gens.push(format!("{} => {{ {}Some(({}, {})) }}", i, seen, q(&p.name), t));
                        cx.declare(&p.name, Rt::Dyn, 0);
                        let _ = write!(seen, "let {} = p[{}].clone(); ", v(&p.name), i);
                    }
                    let stmts = vec![Stmt::Expr {
                        expr: pr.expr.clone(),
                        line: pr.line,
                    }];
                    n += 1;
                    let body = self.test_fn(&f.path, &stmts, test_res, &ps);
                    writeln!(out, "fn g_{}(i: usize, p: &[V]) -> Option<(&'static str, T)> {{ match i {{ {} _ => None }} }}", n, gens.concat()).unwrap();
                    writeln!(out, "fn t_{}(r: &Res, p: &[V]) -> R {{\n{}    Ok(V::Unit)\n}}\n", n, body).unwrap();
                    tests.push(format!(
                        "Test {{ kind: \"property\", fname: {}, file: {}, line: {}, src: {}, gens: Some(&g_{}), run: &t_{} }}",
                        q(name),
                        q(&f.path),
                        pr.line,
                        q(&pr.expr.to_string()),
                        n,
                        n
                    ));
                }
            }
        }
        for md in &project.docs {
            let path = format!("{}/{}", project.docs_dir, md.rel);
            for ((line, _), stmts) in md.blocks.iter().zip(&md.stmts) {
                // Błędy parsowania zgłasza już generator JS.
                let Ok(stmts) = stmts else { continue };
                n += 1;
                let body = self.test_fn(&path, stmts, test_res, &[]);
                writeln!(out, "fn t_{}(r: &Res, p: &[V]) -> R {{\n{}    Ok(V::Unit)\n}}\n", n, body).unwrap();
                tests.push(format!(
                    "Test {{ kind: \"doc\", fname: \"\", file: {}, line: {}, src: \"blok sowa\", gens: None, run: &t_{} }}",
                    q(&path),
                    line,
                    n
                ));
            }
        }
        writeln!(out, "fn tests() -> Vec<Test> {{\n    vec![\n        {}\n    ]\n}}\n", tests.join(",\n        ")).unwrap();
        out.push_str(&spec_rs(project, "resources.test", &[]));
        out.push_str("\nfn main() {\n    on_stack(|| {\n        init_types();\n        run_tests(tests(), spec());\n    });\n}\n\n// ---- stałe ----\n");
        out.push_str(&self.consts);
        out
    }

    // Program dla `sowa build` i `sowa run --release`: main dostaje zasoby z [resources] w kolejności parametrów.
    pub fn main_program(&mut self, project: &Project, fakes: &[String]) -> String {
        self.prepare(project);
        let mut out = String::new();
        self.structs_rs(&mut out);
        self.types_rs(&mut out);
        self.fns_rs(&mut out);
        let names = crate::check::resource_names(project, "resources");
        let args: Vec<String> = names.iter().map(|n| format!("res(r, {})?", q(n))).collect();
        out.push_str(&spec_rs(project, "resources", fakes));
        writeln!(
            out,
            "\nfn main() {{\n    on_stack(|| {{\n        init_types();\n        run_main(&|r| f_main({}).map(to_v), spec());\n    }});\n}}\n\n// ---- stałe ----",
            args.join(", ")
        )
        .unwrap();
        out.push_str(&self.consts);
        out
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

    fn test_body(&mut self, stmts: &[Stmt], cx: &mut Cx, test_res: &[String]) -> String {
        let mut out = String::new();
        let used = block_names(stmts);
        for r in test_res {
            if used.contains(r) && !cx.has(r) {
                cx.declare(r, Rt::Dyn, 0);
                writeln!(out, "    let mut {} = res(r, {})?;", v(r), q(r)).unwrap();
            }
        }
        for s in stmts {
            match s {
                Stmt::Expr { expr, .. } => {
                    let src = q(&expr.to_string());
                    match &expr.kind {
                        ExprKind::Bin { op: "==", l, r } => {
                            let a = self.exd(l, cx);
                            let b = self.exd(r, cx);
                            writeln!(out, "    check_eq({}, {}, {})?;", a, b, src).unwrap();
                        }
                        ExprKind::Is { e, ty, neg } => {
                            let a = self.exd(e, cx);
                            let t = self.ty(ty, cx);
                            writeln!(out, "    check_is({}, &{}, {}, {})?;", a, t, neg, src).unwrap();
                        }
                        _ => {
                            let a = self.exd(expr, cx);
                            writeln!(out, "    check({}, {})?;", a, src).unwrap();
                        }
                    }
                }
                _ => self.stmt(s, cx, &mut out, 1),
            }
        }
        out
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
        match cx.ret {
            Ret::Conform if cx.ret_rt.dynamic() => {
                format!("return conform(&rt, {}, &Wh::S(rtn));", coerce(code, rt, &Rt::Dyn))
            }
            Ret::Conform => {
                let wh = format!("Wh::S({})", q(&format!("{}: wynik", cx.fname)));
                let te = cx.ret_te.clone().unwrap();
                let to = cx.ret_rt.clone();
                format!("return Ok({});", self.conform_to(code, rt, &te, &to, &wh))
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

    fn stmt(&mut self, s: &Stmt, cx: &mut Cx, out: &mut String, ind: usize) {
        let pad = "    ".repeat(ind);
        match s {
            Stmt::Set { name, is_var, expr, .. } => {
                let (e, et) = self.ex(expr, cx);
                match cx.get(name) {
                    Some((vt, key)) if !*is_var => {
                        cx.observe(key, &et);
                        writeln!(out, "{}{} = {};", pad, v(name), coerce(e, &et, &vt)).unwrap();
                    }
                    None if self.ref_lets.contains(&stmt_key(s)) && !et.dynamic() && !et.copy() && e.starts_with("at_(") => {
                        writeln!(out, "{}let {}: &{} = {};", pad, v(name), et.rs(), ref_arg(&e)).unwrap();
                        cx.declare(name, et, REF);
                    }
                    _ => {
                        let key = stmt_key(s);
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
                let (c, ct) = self.ex(cond, cx);
                writeln!(out, "{}while {} {{", pad, bool_code(c, &ct)).unwrap();
                self.block(body, cx, out, ind + 1);
                writeln!(out, "{}}}", pad).unwrap();
            }
            Stmt::For { var, iter, body, .. } => {
                if let Some((m, tried)) = iter.lines_call() {
                    return self.for_lines(s, var, m, tried, body, cx, out, ind);
                }
                let (it, irt) = self.ex(iter, cx);
                let key = stmt_key(s);
                let t = cx.tmp();
                let et = match &irt {
                    Rt::List(e) => {
                        writeln!(out, "{}for {} in ({}).iter() {{", pad, t, it).unwrap();
                        (**e).clone()
                    }
                    _ => {
                        writeln!(out, "{}for {} in iter_({})?.iter() {{", pad, t, coerce(it, &irt, &Rt::Dyn)).unwrap();
                        Rt::Dyn
                    }
                };
                let dt = cx.hints.get(&key).cloned().unwrap_or_else(|| et.clone());
                cx.observe(key, &et);
                // Element, którego ciało pętli nie zmienia ani nie przenosi, jest czytany przez referencję.
                let mut set = HashSet::new();
                assigned(body, &mut set);
                let by_ref = dt == et && !et.dynamic() && !et.copy() && !set.contains(var) && !moved_any(body, var, &self.moves);
                if by_ref {
                    writeln!(out, "{}    let {}: &{} = {};", pad, v(var), et.rs(), t).unwrap();
                } else {
                    writeln!(out, "{}    let mut {}: {} = {};", pad, v(var), dt.rs(), coerce(format!("{}.clone()", t), &et, &dt))
                        .unwrap();
                }
                cx.scopes.push(HashMap::new());
                cx.declare(var, dt, if by_ref { REF } else { key });
                self.block(body, cx, out, ind + 1);
                cx.scopes.pop();
                writeln!(out, "{}}}", pad).unwrap();
            }
            Stmt::Match { subjects, arms, line } => {
                let mut subs = vec![];
                writeln!(out, "{}{{", pad).unwrap();
                for sub in subjects {
                    let t = cx.tmp();
                    let e = self.exd(sub, cx);
                    writeln!(out, "{}    let {} = {};", pad, t, e).unwrap();
                    subs.push(t);
                }
                let table = str_table(arms);
                if !table.is_empty() {
                    let rows: Vec<String> = table.iter().map(|(k, x)| format!("({}, {})", q(k), q(x))).collect();
                    writeln!(out, "{}    static TABLE: &[(&str, &str)] = &[{}];", pad, rows.join(", ")).unwrap();
                    let r = self.ret_code(cx, "Rc::<str>::from(x)".into(), &Rt::Str, cx.ret == Ret::TestThrow);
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
                    "{}    else {{ return Err(nomatch(vec![{}], {}, {})); }}",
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

    // `for line in x.lines(...)`: pamięć nie zależy od długości pliku.
    #[allow(clippy::too_many_arguments)]
    fn for_lines(&mut self, s: &Stmt, var: &str, m: &Expr, tried: bool, body: &[Stmt], cx: &mut Cx, out: &mut String, ind: usize) {
        let ExprKind::Method { obj, args, .. } = &m.kind else { unreachable!() };
        let pad = "    ".repeat(ind);
        let items: Vec<&Expr> = std::iter::once(&**obj).chain(args.iter().map(|a| &a.value)).collect();
        let (pre, mut xs) = self.items(&items, args.iter().any(|a| a.name.is_some()), cx);
        let (o, ot) = xs.remove(0);
        let (pos, named) = arg_lists(args, xs);
        let open = wrap(pre, format!("lines_open({}, vec![{}], vec![{}], {})?", coerce(o, &ot, &Rt::Dyn), pos, named, m.line));
        let (xs, x) = (cx.tmp(), cx.tmp());
        // Blok zamyka plik zaraz po pętli.
        if tried {
            let r = self.ret_code(cx, "e".into(), &Rt::Dyn, true);
            writeln!(out, "{}{{ let mut {} = match {} {{ Ok(l) => l, Err(e) => {{ {} }} }};", pad, xs, open, r).unwrap();
        } else {
            writeln!(out, "{}{{ let mut {} = for_lines({})?;", pad, xs, open).unwrap();
        }
        writeln!(out, "{}while let Some({}) = {}.next()? {{", pad, x, xs).unwrap();
        let key = stmt_key(s);
        let dt = cx.hints.get(&key).cloned().unwrap_or(Rt::Str);
        cx.observe(key, &Rt::Str);
        writeln!(out, "{}    let mut {}: {} = {};", pad, v(var), dt.rs(), coerce(x, &Rt::Str, &dt)).unwrap();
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
        if fusable(e) {
            let tmp = cx.tmp;
            let b = cx.tmp();
            if let Some(s) = self.sink(e, &b, cx) {
                return (format!("{{ let mut {b} = sbuf(); {s}sdone({b}) }}"), Rt::Str);
            }
            cx.tmp = tmp;
        }
        self.ex_plain(e, cx)
    }

    // Tekst dopisywany do bufora buf zamiast składania pośrednich list i tekstów: `a + b`,
    // `join(xs, sep)` i `join(xs.map(p => tekst), sep)`. None, gdy któraś część nie jest tekstem
    // znanym w kompilacji; wtedy nic nie zostaje w cx poza licznikiem zmiennych tymczasowych.
    fn sink(&mut self, e: &Expr, buf: &str, cx: &mut Cx) -> Option<String> {
        let tmp = cx.tmp;
        match &e.kind {
            ExprKind::Str(s) => return Some(format!("{}.push_str({}); ", buf, q(s))),
            ExprKind::Call { name, args }
                if conv(e) && args[0].name.is_none() && !self.env.fns.contains_key(name.as_str()) =>
            {
                if let (true, ExprKind::Int(n)) = (name == "char", &args[0].value.kind) {
                    if let Some(c) = u32::try_from(*n).ok().and_then(char::from_u32) {
                        return Some(format!("{}.push_str({}); ", buf, q(&c.to_string())));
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
                            let by_ref = !et.copy();
                            cx.scopes.push(HashMap::new());
                            cx.declare(param, (**et).clone(), if by_ref { REF } else { 0 });
                            let inner = self.sink(body, buf, cx);
                            cx.scopes.pop();
                            inner.map(|i| {
                                if by_ref {
                                    format!("let {}: &{} = {}; {}", v(param), et.rs(), t, i)
                                } else {
                                    format!("let mut {}: {} = {}.clone(); {}", v(param), et.rs(), t, i)
                                }
                            })
                        }
                        (Rt::List(et), None) if **et == Rt::Str => Some(format!("push_s(&mut {}, {}); ", buf, t)),
                        _ => None,
                    };
                    if let Some(inner) = inner {
                        let src = by_ref(&o);
                        return Some(if sep.is_empty() {
                            format!("for {} in ({}).iter() {{ {}}} ", t, src, inner)
                        } else {
                            let first = cx.tmp();
                            format!(
                                "{{ let mut {f} = true; for {t} in ({src}).iter() {{ if !{f} {{ {buf}.push_str({sep}); }} {f} = false; {inner}}} }} ",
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
            Some(format!("push_s(&mut {}, {}); ", buf, str_ref(e, &c)))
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
            ExprKind::Dec(s) => (self.konst("V", format!("dec_lit({})", q(s))), Rt::Dyn),
            ExprKind::Float(s) => match s.parse::<f64>() {
                Ok(x) if x.is_finite() => (format!("{:?}f64", x), Rt::Float),
                _ => (self.konst("V", format!("float_lit({})", q(s))), Rt::Dyn),
            },
            ExprKind::Str(s) => (self.konst("Rc<str>", format!("Rc::from({})", q(s))), Rt::Str),
            ExprKind::Bool(b) => {
                self.mutant(e, None, cx, format!("{} → {}", b, !b));
                (b.to_string(), Rt::Bool)
            }
            ExprKind::Html(segs) => {
                let h = format!("h{}", cx.tmp());
                let mut out = format!("{{ let mut {} = String::new(); ", h);
                for seg in segs {
                    match seg {
                        HtmlSeg::Lit(t) => {
                            let _ = write!(out, "{}.push_str({}); ", h, q(t));
                        }
                        HtmlSeg::Expr(x) => {
                            let x = self.exd(x, cx);
                            let _ = write!(out, "html_part(&mut {}, &{})?; ", h, x);
                        }
                    }
                }
                let _ = write!(out, "V::Html(Rc::from({})) }}", h);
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
                None if self.env.variants.contains_key(n) => (self.konst("V", format!("vsing({})", q(n))), Rt::Dyn),
                None => ("V::Unit".into(), Rt::Dyn),
            },
            ExprKind::List(xs) => {
                if xs.is_empty() {
                    return (EMPTY.into(), Rt::List(Box::new(Rt::Never)));
                }
                let (pre, a) = self.items(&xs.iter().collect::<Vec<_>>(), false, cx);
                let t = a.iter().fold(Rt::Never, |acc, (_, t)| join(&acc, t));
                let t = if t == Rt::Never { Rt::Dyn } else { t };
                let parts: Vec<String> = a.into_iter().map(|(c, rt)| coerce(c, &rt, &t)).collect();
                (wrap(pre, format!("Rc::new(vec![{}])", parts.join(", "))), Rt::List(Box::new(t)))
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
                                let take = frt.copy() || (k != REF && self.moves.contains(&key(e)));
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
                                None => (c, Rt::Dyn),
                            };
                        }
                    }
                }
                let (o, rt) = self.ex(obj, cx);
                if let Rt::Rec(r) = &rt {
                    if let Some((frt, _)) = self.field_rt(r, name) {
                        return (format!("({}).f_{}", o, ident(name)), frt);
                    }
                }
                (format!("field({}, {})?", coerce(o, &rt, &Rt::Dyn), q(name)), Rt::Dyn)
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
                    (format!("neg({})?", coerce(c, &t, &Rt::Dyn)), Rt::Dyn)
                }
            }
            ExprKind::Is { e: x, ty, neg } => {
                let a = self.exd(x, cx);
                let t = self.ty(ty, cx);
                (format!("{}is(&{}, &{})", if *neg { "!" } else { "" }, t, a), Rt::Bool)
            }
            ExprKind::As { e: x, ty, alt } => {
                let a = self.exd(x, cx);
                let t = self.ty(ty, cx);
                let src = q(&format!("{}", ty));
                // `as Int`, `as Bool` i `as String` dają wartość z typem, jeśli `or` też ją daje.
                let base = match ty {
                    TypeExpr::Name { name, args, cond: None, fields: None, .. } if args.is_empty() => match name.as_str() {
                        "Int" => Some((Rt::Int, "Int")),
                        "Float" => Some((Rt::Float, "Float")),
                        "Bool" => Some((Rt::Bool, "Bool")),
                        "String" => Some((Rt::Str, "Str")),
                        "Bytes" => Some((Rt::Bytes, "Bytes")),
                        _ => None,
                    },
                    _ => None,
                };
                let Some(alt) = alt.as_deref() else {
                    let code = format!("as_strict(&{}, {}, {})?", t, a, src);
                    return match base {
                        Some((rt, _)) => (format!("from_v::<{}>({})?", rt.rs(), code), rt),
                        None => (code, Rt::Dyn),
                    };
                };
                let tv = cx.tmp();
                let (body, bt) = match alt {
                    Alt::Value(x) => {
                        let (c, t) = self.ex(x, cx);
                        // `as Float or 1` daje Float także z `or`.
                        if self.env.flatten(ty).0 != "Float" {
                            (c, Some(t))
                        } else if let Some(c) = flt(&c, &t) {
                            (c, Some(Rt::Float))
                        } else {
                            (format!("widen({})", coerce(c, &t, &Rt::Dyn)), Some(Rt::Dyn))
                        }
                    }
                    Alt::Return(x) => {
                        let (r, rt) = match x {
                            Some(x) => self.ex(x, cx),
                            None => ("V::Unit".into(), Rt::Dyn),
                        };
                        (format!("{{ {} }}", self.ret_code(cx, r, &rt, true)), None)
                    }
                    Alt::Block(stmts) => {
                        let saved = cx.ret;
                        if cx.ret == Ret::Test {
                            cx.ret = Ret::TestThrow;
                        }
                        let mut b = String::new();
                        self.block(stmts, cx, &mut b, 3);
                        cx.ret = saved;
                        (format!("{{\n{}            return Err(orblock_end());\n        }}", b), None)
                    }
                };
                match base {
                    Some((rt, v)) if bt.is_none() || bt.as_ref() == Some(&rt) => {
                        let code = format!(
                            "match {} {{ V::{}({tv}) => {tv}, {tv} => match as_(&{}, {tv})? {{ Some({tv}) => from_v::<{}>({tv})?, None => {} }} }}",
                            a, v, t, rt.rs(), body
                        );
                        (code, rt)
                    }
                    _ => {
                        let body = match bt {
                            Some(t) => coerce(body, &t, &Rt::Dyn),
                            None => body,
                        };
                        (format!("match as_(&{}, {})? {{ Some({}) => {}, None => {} }}", t, a, tv, tv, body), Rt::Dyn)
                    }
                }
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
                let (pre, xs) = self.items(&items, false, cx);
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
                (wrap(pre, format!("with({}, vec![{}])?", a, fs.join(", "))), Rt::Dyn)
            }
            ExprKind::Lambda { param, body } => {
                let (pre, clo) = self.lambda(param, body, &Rt::Dyn, Some(&Rt::Dyn), false, cx);
                (format!("{{ {}V::Fn(Rc::new({})) }}", pre, clo), Rt::Dyn)
            }
            ExprKind::Try(x) => {
                let t = match &x.kind {
                    // Metoda uprawnienia z błędami (mail.send); typ odbiorcy sprawdza check.
                    ExprKind::Method { name, .. } => match CAP_TRY.iter().find(|(_, m, _)| m == name) {
                        Some((_, _, errs)) => {
                            let a: Vec<String> = errs.iter().map(|e| self.ty_static(&crate::vm::named(e).clone())).collect();
                            format!("tunion(vec![{}])", a.join(", "))
                        }
                        None => return ("V::Unit".into(), Rt::Dyn),
                    },
                    ExprKind::Call { name, .. } => {
                        let Some(info) = self.env.fns.get(name) else { return ("V::Unit".into(), Rt::Dyn) };
                        let d = info.decl();
                        let alts: Vec<TypeExpr> = d.ret.as_ref().map(|r| r.alts().into_iter().cloned().collect()).unwrap_or_default();
                        if alts.len() < 2 {
                            return self.ex(x, cx);
                        }
                        let rest = TypeExpr::Union(alts[1..].to_vec());
                        self.ty(&rest, cx)
                    }
                    _ => return ("V::Unit".into(), Rt::Dyn),
                };
                let c = self.exd(x, cx);
                let tv = cx.tmp();
                let r = self.ret_code(cx, tv.clone(), &Rt::Dyn, true);
                (format!("{{ let {} = {}; if is(&{}, &{}) {{ {} }} {} }}", tv, c, t, tv, r, tv), Rt::Dyn)
            }
        }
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
        let mut live = Live { outer: &outer, moves: &mut self.moves };
        match body {
            LambdaBody::Expr(x) => live.expr_body(x),
            LambdaBody::Block(stmts) => {
                live.body(stmts);
                assigned(stmts, &mut set);
                self.ref_lets.extend(ref_lets(stmts, &self.moves));
            }
        }
        // Zmienne-referencje trafiają do domknięcia jako kopie.
        let refs: Vec<(String, Rt)> = cx
            .scopes
            .iter()
            .flat_map(|s| s.iter())
            .filter(|(n, (_, k))| *k == REF && cx.get(n).map(|x| x.1) == Some(REF))
            .map(|(n, (rt, _))| (n.clone(), rt.clone()))
            .collect();
        cx.caps.push(HashSet::new());
        cx.scopes.push(HashMap::new());
        for (n, rt) in refs {
            cx.declare(&n, rt, 0);
        }
        cx.declare(param, prt.clone(), 0);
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
                let _ = write!(b, "            Ok({})\n        ", last);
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
        let clo = if by_ref {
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
        let (mut a, at) = self.ex(l, cx);
        // Lewa zmienna czytana przez referencję, a prawa strona ją przenosi: najpierw wartość.
        let mut pre = String::new();
        if let ExprKind::Ident(n) = &l.kind {
            if moved_in(r, n, &self.moves) {
                let t = cx.tmp();
                let _ = write!(pre, "let {} = {}; ", t, a);
                a = t;
            }
        }
        let (b, bt) = self.ex(r, cx);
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
            (Some(a), Some(b)) => (format!("{}({}, {})?", fast, a, b), Rt::Float),
            _ => {
                let (a, b) = dyn2(a, b);
                (format!("from_v::<f64>({}({}, {})?)?", slow, a, b), Rt::Float)
            }
        };
        let (code, rt) = match op {
            "+" => match (&at, &bt) {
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
                (Rt::List(x), Rt::List(y)) => {
                    let t = Rt::List(Box::new(join(x, y)));
                    (format!("lcat({}, {})", coerce(a, &at, &t), coerce(b, &bt, &t)), t)
                }
                (Rt::Bytes, Rt::Bytes) => (format!("lcat({}, {})", a, b), Rt::Bytes),
                (Rt::Int, Rt::Int) => (format!("iadd({}, {})?", a, b), Rt::Int),
                (Rt::Float, _) | (_, Rt::Float) => fl(a, b, "fadd", "add"),
                _ => {
                    let (a, b) = dyn2(a, b);
                    (format!("add({}, {})?", a, b), Rt::Dyn)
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
                    (format!("{}({}, {})?", fd, a, b), Rt::Dyn)
                }
            }
            "==" | "!=" | "<" | "<=" | ">" | ">=" if (at == Rt::Float || bt == Rt::Float) && flt(&a, &at).is_some() && flt(&b, &bt).is_some() => {
                (format!("({} {} {})", flt(&a, &at).unwrap(), op, flt(&b, &bt).unwrap()), Rt::Bool)
            }
            "==" | "!=" => {
                let neg = if op == "!=" { "!" } else { "" };
                let code = match (&at, &bt) {
                    (Rt::Int, Rt::Int) | (Rt::Bool, Rt::Bool) => format!("({} {} {})", a, op, b),
                    (Rt::Str, Rt::Str) => format!("({} {} {})", str_ref(l, &a), op, str_ref(r, &b)),
                    (x, y) if x == y && !x.dynamic() => format!("{}({}).eqv({})", neg, by_ref(&a), by_ref(&b)),
                    _ => {
                        let (a, b) = dyn2(a, b);
                        format!("{}eq(&{}, &{})", neg, a, b)
                    }
                };
                (code, Rt::Bool)
            }
            "<" | "<=" | ">" | ">=" => {
                let code = match (&at, &bt) {
                    (Rt::Int, Rt::Int) => format!("({} {} {})", a, op, b),
                    (Rt::Str, Rt::Str) => format!("({} {} {})", str_ref(l, &a), op, str_ref(r, &b)),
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
        for x in order {
            let i = items.iter().position(|y| std::ptr::eq(*y, x)).unwrap();
            let t = cx.tmp();
            let (c, rt) = self.ex(x, cx);
            if refs.get(i) == Some(&true) && !rt.dynamic() {
                let _ = write!(pre, "let {} = {}; ", t, ref_arg(&c));
                out[i] = (format!("(*{})", t), rt);
                continue;
            }
            let _ = write!(pre, "let {} = {}; ", t, c);
            out[i] = (t, rt);
        }
        (pre, out)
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
        // map i filter z lambdą na liście z typem.
        if positional && args.len() == 1 && (name == "map" || name == "filter") {
            if let ExprKind::Lambda { param, body } = &args[0].value.kind {
                let tmp = cx.tmp;
                let (o, ot) = self.ex(obj, cx);
                if let Rt::List(et) = &ot {
                    if **et != Rt::Never {
                        let f = cx.tmp();
                        if name == "map" {
                            let (pre, clo, r) = self.lambda_t(param, body, et, None, false, true, cx);
                            let lm = if r == **et { "lmap_same" } else { "lmap" };
                            let code = format!("{{ let {} = {{ {}{} }}; {}({}, {})? }}", f, pre, clo, lm, o, f);
                            return (code, Rt::List(Box::new(r)));
                        }
                        let (pre, clo, _) = self.lambda_t(param, body, et, Some(&Rt::Bool), true, false, cx);
                        let code = format!("{{ let {} = {{ {}{} }}; lfilter({}, {})? }}", f, pre, clo, o, f);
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
                (Rt::List(_), "reverse", []) => Some((format!("lrev({})", o), ot.clone())),
                (Rt::Cap(c), "int", [Rt::Int, Rt::Int]) if c == "Random" => {
                    Some((format!("rnd_int({}, {}, {}, {})?", by_ref(&o), xs[0].0, xs[1].0, line), Rt::Int))
                }
                (Rt::Cap(c), "choice", [Rt::List(t)]) if c == "Random" => {
                    let t = if t.dynamic() { Rt::Dyn } else { (**t).clone() };
                    Some((format!("rnd_choice({}, {}, {})?", by_ref(&o), by_ref(&xs[0].0), line), t))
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
        let (pos, named) = arg_lists(args, xs);
        let ts: Vec<String> = targs.iter().map(|t| self.ty(t, cx)).collect();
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
            (Rt::Cap(c), "read") if c == "Terminal" => Rt::Str,
            (Rt::Cap(c), "read_bytes") if c == "Terminal" => Rt::Bytes,
            (Rt::Cap(c), "args" | "lines") if c == "Terminal" => Rt::List(Box::new(Rt::Str)),
            _ => Rt::Dyn,
        };
        (wrap(pre, if rt.dynamic() { code } else { format!("from_v::<{}>({})?", rt.rs(), code) }), rt)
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
            let (pre, xs) = self.items_ref(&items, args.iter().any(|a| a.name.is_some()), &refs, cx);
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
                // Zmienna tymczasowa z items_ref trzyma `&T`, a zamiana typu bierze wartość.
                if t != *pr && c.starts_with("(*t") {
                    c += ".clone()";
                }
                let arg = if pr.dynamic() || compatible(&t, pr) {
                    coerce(c, &t, pr)
                } else if let (Rt::Float, Some(c), true) = (pr, flt(&c, &t), self.check_fn(&p.ty, pr).is_none()) {
                    c
                } else {
                    let ty = self.ty_static(&p.ty);
                    let wh = q(&format!("{}: parametr {}", name, p.name));
                    format!("from_v::<{}>(conform(&{}, {}, &Wh::S({}))?)?", pr.rs(), ty, coerce(c, &t, &Rt::Dyn), wh)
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
                return (wrap(pre, format!("S_{} {{ {} }}", ident(name), parts.join(", "))), Rt::Rec(name.to_string()));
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
        if let Some((arity, _)) = builtin_fn(name) {
            let items: Vec<&Expr> = args.iter().map(|a| &a.value).collect();
            // put(x.f, k, v) wyjmuje pole dopiero po policzeniu klucza i wartości.
            let (pre, xs) = match items.first() {
                Some(x) if takes(x, &self.moves) || matches!(x.kind, ExprKind::Field { .. }) && self.moves.contains(&key(x)) => self.items_by(call_order(name, &items), &items, &[], cx),
                _ => self.items(&items, false, cx),
            };
            if xs.len() == arity {
                let tys: Vec<&Rt> = xs.iter().map(|(_, t)| t).collect();
                let c = |k: usize| xs[k].0.clone();
                let s = |k: usize| str_ref(items[k], &xs[k].0);
                let fast = match (name, tys.as_slice()) {
                    ("len", [Rt::Str]) => Some((format!("slen({})", s(0)), Rt::Int)),
                    ("bit_and" | "bit_or" | "bit_xor" | "shift_left" | "shift_right", [Rt::Int, Rt::Int]) => {
                        Some((format!("i_{}({}, {})?", name, c(0), c(1)), Rt::Int))
                    }
                    ("at", [Rt::Bytes, Rt::Int]) => Some((format!("byte_at({}, {})?", by_ref(&c(0)), c(1)), Rt::Int)),
                    ("bytes", [Rt::List(t)]) if **t == Rt::Int => Some((format!("bytes_({})?", by_ref(&c(0))), Rt::Bytes)),
                    ("to_bytes", [Rt::Str]) => Some((format!("to_bytes_({})", s(0)), Rt::Bytes)),
                    ("len", [Rt::List(_) | Rt::Bytes]) => Some((format!("(({}).len() as i64)", by_ref(&c(0))), Rt::Int)),
                    ("at", [Rt::List(t), Rt::Int]) if !t.dynamic() => {
                        Some((format!("at_({}, {})?", by_ref(&c(0)), c(1)), (**t).clone()))
                    }
                    // Bez tego sam odczyt zamieniałby całą listę na V.
                    ("at", [Rt::List(t), Rt::Dyn]) if !t.dynamic() => {
                        Some((format!("at_({}, from_v::<i64>({})?)?", by_ref(&c(0)), c(1)), (**t).clone()))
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
                    ("join", [Rt::List(t), Rt::Str]) if **t == Rt::Str => {
                        Some((format!("join_({}, {})", by_ref(&c(0)), s(1)), Rt::Str))
                    }
                    ("char", [Rt::Int]) => Some((format!("char_({})?", c(0)), Rt::Str)),
                    ("to_string", [Rt::Int]) => Some((format!("Rc::<str>::from({}.to_string())", c(0)), Rt::Str)),
                    ("to_string", [Rt::Float]) => Some((format!("Rc::<str>::from(float_text({}))", c(0)), Rt::Str)),
                    ("to_float", [Rt::Int | Rt::Float]) => Some((flt(&c(0), tys[0]).unwrap(), Rt::Float)),
                    ("sqrt", [Rt::Int | Rt::Float]) => Some((format!("fsqrt({})?", flt(&c(0), tys[0]).unwrap()), Rt::Float)),
                    ("floor", [Rt::Float]) => Some((format!("ffloor({})?", c(0)), Rt::Int)),
                    ("abs", [Rt::Float | Rt::Int]) => Some((format!("({}).abs()", c(0)), tys[0].clone())),
                    ("round", [Rt::Float, Rt::Int]) => Some((format!("from_v::<f64>(fround({}, {})?)?", c(0), c(1)), Rt::Float)),
                    ("contains", [Rt::Str, Rt::Str]) => Some((format!("str_contains({}, {})", s(0), s(1)), Rt::Bool)),
                    ("starts_with", [Rt::Str, Rt::Str]) => Some((format!("({}).starts_with({})", s(0), s(1)), Rt::Bool)),
                    ("trim", [Rt::Str]) => Some((format!("trim_({})", s(0)), Rt::Str)),
                    ("split", [Rt::Str, Rt::Str]) => {
                        Some((format!("split_({}, {})", s(0), s(1)), Rt::List(Box::new(Rt::Str))))
                    }
                    ("chars", [Rt::Str]) => Some((format!("chars_({})", s(0)), Rt::List(Box::new(Rt::Str)))),
                    _ => None,
                };
                if let Some((code, rt)) = fast {
                    return (wrap(pre, code), rt);
                }
            }
            let mut a: Vec<String> = xs.into_iter().map(|(c, t)| coerce(c, &t, &Rt::Dyn)).collect();
            a.truncate(arity);
            while a.len() < arity {
                a.push("V::Unit".into());
            }
            let rt = match name {
                "to_string" | "to_json" | "trim" | "lower" | "upper" | "remove" | "drop_prefix" | "pad_left" | "join"
                | "char" | "to_hex" => Rt::Str,
                "len" | "floor" | "bit_and" | "bit_or" | "bit_xor" | "shift_left" | "shift_right" => Rt::Int,
                "has_key" | "starts_with" | "contains" | "matches" | "only_digits" | "nip_checksum_ok" | "valid_email" => Rt::Bool,
                "bytes" | "to_bytes" => Rt::Bytes,
                "segments" | "split" | "chars" => Rt::List(Box::new(Rt::Str)),
                "to_float" | "sqrt" => Rt::Float,
                _ => Rt::Dyn,
            };
            let code = format!("b_{}({})?", name, a.join(", "));
            let code = if rt.dynamic() { code } else { format!("from_v::<{}>({})?", rt.rs(), code) };
            return (wrap(pre, code), rt);
        }
        ("V::Unit".into(), Rt::Dyn)
    }
}

fn ex_src(stmts: &[Stmt]) -> String {
    match stmts.first() {
        Some(Stmt::Expr { expr, .. }) => expr.to_string(),
        _ => String::new(),
    }
}

fn f64_lit(x: f64) -> String {
    format!("{:?}", x)
}

// Te same podpowiedzi dla generatora co w codegen.rs.
// Podpowiedzi dla generatora danych w property. Późniejsza podpowiedź tego samego pola wygrywa.
pub fn hints(c: &Cond) -> Hints {
    let mut h = Hints::default();
    let mut conj = vec![];
    flatten_and(&c.expr, &mut conj);
    let is_p = |e: &Expr| matches!(&e.kind, ExprKind::Ident(n) if *n == c.param);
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
fn spec_rs(project: &Project, section: &str, fakes: &[String]) -> String {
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
        let args = match e.value.get("args") {
            Some(toml::Value::List(xs)) => {
                let a: Vec<String> = xs.iter().filter_map(|x| if let toml::Value::Str(s) = x { Some(q(s)) } else { None }).collect();
                format!("Some(&[{}])", a.join(", "))
            }
            _ => "None".into(),
        };
        items.push(format!(
            "({}, Spec {{ ty: {}, url: {}, now: {}, fake: {}, seed: {}, seed_env: {}, listen: {}, token_env: {}, server: {}, from: {}, login_env: {}, dir: {}, files: {}, args: {}, input: {} }})",
            q(&e.key),
            q(&get("type").unwrap_or_default()),
            opt(get("url")),
            opt(get("now")),
            fake,
            opt(seed),
            opt(get("seed_env")),
            opt(get("listen")),
            opt(get("token_env")),
            opt(get("server")),
            opt(get("from")),
            opt(get("login_env")),
            opt(get("dir")),
            if get("type").as_deref() == Some("Files") { "Some(files_new)" } else { "None" },
            args,
            opt(get("input"))
        ));
    }
    format!("fn spec() -> Vec<(&'static str, Spec)> {{\n    vec![{}]\n}}\n", items.join(", "))
}
