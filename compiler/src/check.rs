// sowa check: reguły projektu, których nie pilnuje sama składnia.
// Zwraca (błędy, uwagi). Nieznane nazwy i wywołania zgłasza names.rs.

use crate::runtime::{pl, tr};
use crate::dirs;
use crate::ast::*;
use crate::cases::{Case, cases};
use crate::env::*;
use crate::library;
use crate::moves::expr_names;
use crate::only;
use crate::project::{MdFile, Project};
use crate::returns::{open_ends, returns_value};
use crate::runtime::{own_name, RESPONSES};
use crate::toml::Value;
use crate::waits;
use std::collections::{BTreeMap, HashMap, HashSet};

pub fn resource_names(p: &Project, section: &str) -> Vec<String> {
    p.toml.get(section).map(|es| es.iter().map(|e| e.key.clone()).collect()).unwrap_or_default()
}

// Uprawnienia, które widać w przykładach i w testach: z parametrów main, a w bibliotece z jej [resources.test].
fn test_caps(p: &Project, env: &Env) -> Vec<Param> {
    if let Some(main) = env.fns.get("main") {
        return main.decl().params.clone();
    }
    let all = p.toml.get("resources.test").into_iter().flatten();
    all.filter_map(|e| Some(Param { name: e.key.clone(), ty: named(e.value.str("type")?), line: e.line })).collect()
}

// Pola zasobów, które nie mają własnych reguł, poza type i only.
const PLAIN_FIELDS: [(&str, &[&str]); 6] = [
    ("Db", &["url"]),
    ("DbRead", &["url"]),
    ("Http", &["url", "token_env", "fake"]),
    ("Clock", &["now"]),
    ("Random", &["seed", "seed_env"]),
    ("Tcp", &["url", "login_env", "ca", "fake"]),
];

// Sygnatura atrapy: dostaje to, co program wysłał, i zwraca odpowiedź.
const FAKES: [(&str, &str, &str, &str); 2] = [("Http", "req", "HttpRequest", "HttpResponse"), ("Tcp", "sent", "Bytes", "Bytes")];

struct Ck<'a> {
    p: &'a Project,
    // Typ parametru lambdy w db.transaction(tx => ...).
    db_ty: &'a TypeExpr,
    env: &'a Env<'a>,
    errs: Vec<Diag>,
    warns: Vec<Diag>,
    // Głębokość lambd: return w lambdzie nie wychodzi z funkcji, więc nie sprawdza typu wyniku.
    lam: usize,
    // Funkcja listowa, w której lambdzie stoi wyrażenie, np. map.
    each: Option<&'static str>,
    // Najbliższa lambda: ile zakresów stoi na zewnątrz i nazwa funkcji, która ją dostaje.
    inside: Option<(usize, String)>,
    // Treść sprawdzanej funkcji i pola, po których był już w niej `match` (no_value).
    body: Option<&'a [Stmt]>,
    // Linie, o których must_return powie „wynik tej linii ginie: napisz przed nią `return`”.
    unreturned: Vec<usize>,
    matched: Vec<String>,
    // Przebieg money_literals: literały, które zmieniają typ. None przy zwykłym sprawdzaniu, bo wtedy
    // kwota to już ExprKind::Dec, a reszta ExprKind::Float.
    money: Option<Literals>,
    // W tym przebiegu: zmienne zaczęte od Int, do których trafia kwota albo Float, po adresie pierwszej
    // wartości. Następny przebieg zna ich typ od początku.
    grown: HashMap<usize, TypeExpr>,
    // Działania, które w tym przebiegu dostały już dany typ (want).
    wanted: HashSet<(usize, String)>,
    // want jest w liście, z której at albo sum bierze liczbę: typ miejsca ma wtedy ta liczba, a nie lista.
    item: bool,
    // Int obok Float w liście albo w słowniku: adres wyrażenia i błąd. Czeka do końca, bo typ miejsca
    // może przyjmować oba, np. List<Int | Float>, a wtedy want go zdejmuje.
    mixes: Vec<(usize, Diag)>,
    // Typy rekordów podanych w `headers:` (header_types).
    sent: Vec<String>,
}

fn at_expr(e: &Expr) -> usize {
    &raw const *e as usize
}

// Literały, które zmieniają typ, po adresie wyrażenia.
#[derive(Default)]
pub struct Literals {
    // Z kropką, w miejscach na Money. Pozostałe są typu Float.
    pub money: HashSet<usize>,
    // Całkowite, w miejscach na Float i na Money.
    pub int_float: HashSet<usize>,
    pub int_money: HashSet<usize>,
    // Te, których typu nie zmienia sąsiad, bo miejsce ich listy albo słownika przyjmuje oba (keep).
    pub kept: HashSet<usize>,
}

// Typ literału wynika z miejsca (parametr, wynik, pole, zmienna, element listy, `as Money`) albo z drugiej
// strony działania. `var sum = 0`, do której trafia kwota, trzyma kwotę od początku. Widać to dopiero
// dalej w kodzie, więc przebieg powtarza się, aż przestanie przybywać takich zmiennych.
pub fn money_literals(p: &Project) -> Literals {
    let mut grown = HashMap::new();
    loop {
        let before = grown.len();
        let (found, now) = literals_pass(p, grown);
        if now.len() == before {
            return found;
        }
        grown = now;
    }
}

fn literals_pass(p: &Project, grown: HashMap<usize, TypeExpr>) -> (Literals, HashMap<usize, TypeExpr>) {
    let env = Env::of(p);
    let mut ck = Ck { money: Some(Literals::default()), grown, ..Ck::new(p, &env) };
    // Zasoby z main są widoczne w przykładach i w blokach w docs/.
    let caps: Vec<Param> = test_caps(p, &env);
    let none = no_fn();
    for f in p.files.iter().chain(&p.tests) {
        for t in &f.tests {
            ck.block(&t.stmts, &mut scope(&caps), f, &none);
        }
        for it in &f.items {
            match it {
                Item::Type(t) => ck.decl_conds(t, &mut Scopes::new(), f),
                Item::Fn(d) => {
                    let mut sc = scope(&[]);
                    for p in &d.params {
                        ck.conds(&p.ty, &mut sc, f, d);
                        sc.declare(&p.name, false, p.line, Some(p.ty.clone()));
                    }
                    if let Some(r) = &d.ret {
                        ck.conds(r, &mut sc, f, d);
                    }
                    if let Some(b) = &d.body {
                        ck.block(b, &mut sc, f, d);
                    }
                    let mut sc = scope(&[&caps[..], &d.params[..]].concat());
                    for p in &d.properties {
                        ck.expr(&p.expr, &mut sc, f, &none);
                    }
                    for x in &d.examples {
                        ck.block(&x.stmts, &mut scope(&caps), f, &none);
                    }
                }
            }
        }
    }
    if let Some(f) = p.files.first() {
        for b in p.docs.iter().flat_map(|m| m.stmts.iter().flatten()) {
            ck.block(b, &mut scope(&caps), f, &none);
        }
    }
    (ck.money.unwrap(), ck.grown)
}

fn scope(ps: &[Param]) -> Scopes {
    let mut sc = Scopes::new();
    for p in ps {
        sc.declare(&p.name, false, p.line, Some(p.ty.clone()));
    }
    sc
}

// Typ lambdy w komunikatach. W programie nie da się go zapisać, bo typy zaczynają się wielką literą, więc lambda
// nie pasuje do żadnego parametru, pola ani wyniku.
const LAMBDA: &str = "lambda";

// Lambda w tych funkcjach i metodach zawsze ma coś zwrócić.
const GIVES: [&str; 5] = ["map", "filter", "sort_by", "group_by", "serve"];

// Porównanie, `is` albo warunek z `&&`, `||` i `not`.
fn is_condition(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Bin { op, .. } => matches!(*op, "==" | "!=" | "<" | "<=" | ">" | ">=" | "&&" | "||"),
        ExprKind::Is { .. } | ExprKind::Not(_) => true,
        _ => false,
    }
}

// Kroki testów nie stoją w żadnej funkcji.
fn no_fn() -> FnDecl {
    FnDecl {
        name: String::new(),
        line: 0,
        params: vec![],
        ret: None,
        directives: vec![],
        examples: vec![],
        properties: vec![],
        body: None,
        order: vec![],
        nlines: 0,
    }
}

fn main_calls<'c>(env: &Env, cases: &'c [Case]) -> Vec<(&'c str, usize)> {
    let mut out = vec![];
    if env.fns.contains_key(RUN_MAIN) {
        return out;
    }
    for c in cases {
        let mut calls = vec![];
        c.stmts.iter().for_each(|s| stmt_calls(s, &mut calls));
        out.extend(calls.into_iter().filter(|(n, _)| n == RUN_MAIN).map(|(_, line)| (c.file.as_str(), line)));
    }
    out
}

// Czy któryś test uruchamia cały program.
pub fn runs_main(env: &Env, cases: &[Case]) -> bool {
    !main_calls(env, cases).is_empty()
}

pub fn check(p: &Project, env: &Env) -> (Vec<Diag>, Vec<Diag>) {
    let mut ck = Ck::new(p, env);
    ck.signatures();
    ck.resources();
    ck.errs.extend(waits::check(env));
    ck.docs();
    ck.tests();
    for f in &p.files {
        for it in &f.items {
            match it {
                Item::Fn(d) => {
                    ck.fn_types(d, f);
                    ck.directives(&d.directives, &d.order, f);
                    ck.sizes(d, f);
                    if let Some(body) = &d.body {
                        let mut sc = Scopes::new();
                        for pr in &d.params {
                            sc.declare(&pr.name, false, pr.line, Some(pr.ty.clone()));
                        }
                        ck.body = Some(body);
                        ck.matched.clear();
                        ck.unreturned = if d.ret.is_some() { ck.lost_results(body) } else { vec![] };
                        ck.block(body, &mut sc, f, d);
                        if let Some(t) = &d.ret {
                            ck.must_return(body, &t!("{} returns {}", "{} zwraca {}", d.name, t), f, d);
                        }
                        ck.body = None;
                        ck.unused(&mut sc, f, true);
                    }
                    ck.proofs(d, f);
                }
                Item::Type(t) => {
                    ck.directives(&t.directives, &[], f);
                    ck.type_decl(t, f);
                }
            }
        }
        for d in &f.header {
            ck.directive_ref(d, f);
        }
        for d in &f.stray {
            ck.errs
                .push(Diag::new(&f.path, d.line, t!("`{}` has no type or function below it", "`{}` bez typu ani funkcji pod spodem", d.kind)));
        }
    }
    ck.errs.extend(ck.mixes.into_iter().map(|(_, d)| d));
    (ck.errs, ck.warns)
}

// Typy rekordów, które program albo biblioteka podaje w `headers:`. Opis błędu nie pokazuje ich wartości.
// check nie wchodzi w ciała funkcji z bibliotek, więc to osobny przebieg, tylko po funkcjach z parametrem Http.
pub fn header_types(p: &Project, env: &Env) -> Vec<String> {
    let mut ck = Ck::new(p, env);
    for (d, f) in env.fns.values().filter_map(|i| i.imp) {
        if let Some(body) = d.body.as_ref().filter(|_| d.params.iter().any(|x| ck.cap(&x.ty).as_deref() == Some("Http"))) {
            ck.block(body, &mut scope(&d.params), f, d);
        }
    }
    ck.sent.sort();
    ck.sent.dedup();
    ck.sent
}

// Pole w `x with pole: wartość`: nazwa do komunikatu, typ i czy literał może ten typ przyjąć.
struct Place {
    name: String,
    ty: TypeExpr,
    literals: bool,
}

struct Var {
    name: String,
    is_var: bool,
    used: bool,
    line: usize,
    // Typ z sygnatury (parametr) albo wywnioskowany z wartości; None, gdy nieznany.
    ty: Option<TypeExpr>,
    // Dla var: adres pierwszej wartości i Int, który w niej stoi, np. n w `var x = n`.
    init: Option<(usize, Option<String>)>,
}

struct Scopes {
    s: Vec<Vec<Var>>,
    done: Vec<Var>,
}

impl Scopes {
    fn new() -> Self {
        Scopes { s: vec![vec![]], done: vec![] }
    }
    fn find(&mut self, n: &str) -> Option<&mut Var> {
        self.s.iter_mut().rev().flat_map(|s| s.iter_mut()).find(|v| v.name == n)
    }
    // Czy nazwa stoi w którymś z n pierwszych zakresów.
    fn within(&self, name: &str, n: usize) -> bool {
        self.s.iter().take(n).flatten().any(|v| v.name == name)
    }
    fn declare(&mut self, n: &str, is_var: bool, line: usize, ty: Option<TypeExpr>) {
        self.s.last_mut().unwrap().push(Var {
            name: n.to_string(),
            is_var,
            used: false,
            line,
            ty,
            init: None,
        });
    }
    fn push(&mut self) {
        self.s.push(vec![]);
    }
    fn pop(&mut self) {
        let s = self.s.pop().unwrap();
        self.done.extend(s);
    }
}

impl<'a> Ck<'a> {
    fn new(p: &'a Project, env: &'a Env<'a>) -> Ck<'a> {
        Ck {
            p,
            env,
            db_ty: Box::leak(Box::new(named("Db"))),
            errs: vec![],
            warns: vec![],
            lam: 0,
            each: None,
            inside: None,
            body: None,
            unreturned: vec![],
            matched: vec![],
            money: None,
            grown: HashMap::new(),
            wanted: HashSet::new(),
            item: false,
            mixes: vec![],
            sent: vec![],
        }
    }

    fn err(&mut self, f: &str, line: usize, m: impl Into<String>) {
        self.errs.push(Diag::new(f, line, m));
    }

    // ---------- src a impl ----------

    fn signatures(&mut self) {
        // Funkcje bibliotek sprawdza library::errors, razem z całym ich projektem.
        for (name, info) in self.env.fns.iter().filter(|(_, i)| !i.is_foreign()) {
            match (info.spec, info.imp) {
                (Some((s, sf)), Some((i, imf))) => {
                    if s.signature() != i.signature() {
                        self.err(
                            &imf.path,
                            i.line,
                            t!(
                                "signature differs from the spec ({}:{}):\n  src:  {}\n  impl: {}", "sygnatura różni się od specyfikacji ({}:{}):\n  src:  {}\n  impl: {}",
                                sf.path,
                                s.line,
                                s.signature(),
                                i.signature()
                            ),
                        );
                    }
                    if sf.module != imf.module {
                        self.err(
                            &imf.path,
                            i.line,
                            t!(
                                "{} is in the spec {}, so its body belongs in {}/{}.impl.sowa", "{} jest w specyfikacji {}, więc jego ciało należy do {}/{}.impl.sowa",
                                name, sf.path, self.p.impl_dir, sf.module
                            ),
                        );
                    }
                    if s.body.is_some() {
                        self.err(&sf.path, s.line, tr("the spec in src/ has no function bodies", "specyfikacja w src/ nie ma ciała funkcji"));
                    }
                    if !i.examples.is_empty() || !i.properties.is_empty() {
                        // Przykłady w impl są dozwolone dla funkcji prywatnych; tu to podwójne miejsce.
                        self.warns
                            .push(Diag::new(&imf.path, i.line, tr("examples of a function with a spec belong in src/", "przykłady funkcji ze specyfikacją należą do src/")));
                    }
                }
                (Some((s, sf)), None) => {
                    self.err(&sf.path, s.line, t!("{} has no body in {}/{}.impl.sowa", "{} nie ma ciała w {}/{}.impl.sowa", name, self.p.impl_dir, sf.module));
                }
                (None, Some((i, imf))) => {
                    if i.body.is_none() {
                        self.err(&imf.path, i.line, t!("{} has no body", "{} nie ma ciała", name));
                    }
                }
                (None, None) => {}
            }
        }
        // Funkcje prywatne (tylko w impl) wołane z innego modułu. Testy mogą wołać każdą.
        for f in self.p.files.iter().filter(|f| !f.is_test) {
            for it in &f.items {
                if let Item::Fn(d) = it {
                    self.no_test_fns(d, f);
                    if let Some(b) = &d.body {
                        let mut calls = vec![];
                        for s in b {
                            stmt_calls(s, &mut calls);
                        }
                        for (c, line) in calls {
                            if let Some(info) = self.env.fns.get(&c) {
                                if info.is_private() && !info.is_test() && info.module() != f.module {
                                    let m = t!(
                                        "{} is private in {}/{}.impl.sowa; to call it from {}, add it to {}/{}.sowa",
                                            "{} jest prywatna w {}/{}.impl.sowa; żeby wołać ją z {}, dodaj ją do {}/{}.sowa",
                                        c,
                                        self.p.impl_dir,
                                        info.module(),
                                        f.module,
                                        self.p.src_dir,
                                        info.module()
                                    );
                                    self.err(&f.path, line, m);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Funkcja z tests/ jest tylko do testów, więc program, także jego przykłady w src/, jej nie woła.
    fn no_test_fns(&mut self, d: &FnDecl, f: &SourceFile) {
        let mut calls = vec![];
        d.body.iter().flatten().for_each(|s| stmt_calls(s, &mut calls));
        d.examples.iter().flat_map(|x| &x.stmts).for_each(|s| stmt_calls(s, &mut calls));
        for x in &d.properties {
            stmt_calls(&Stmt::Expr { expr: x.expr.clone(), line: x.line }, &mut calls);
        }
        for (c, line) in calls {
            let Some((_, home)) = self.env.fns.get(&c).and_then(|i| i.imp).filter(|(_, h)| h.is_test) else { continue };
            let m = t!("{} is in {}, so it is only for tests; {}/ and {}/ cannot call it", "{} stoi w {}, więc jest tylko do testów; {}/ i {}/ nie mogą jej wołać", c, home.path, self.p.src_dir, self.p.impl_dir);
            self.err(&f.path, line, m);
        }
    }

    // ---------- typy w sygnaturach ----------

    fn fn_types(&mut self, d: &'a FnDecl, f: &SourceFile) {
        let mut names: HashSet<&str> = HashSet::new();
        if d.name == RUN_MAIN {
            self.err(&f.path, d.line, tr("run_main runs the whole program in tests; give this function another name",
                "run_main to w testach uruchomienie całego programu; nazwij tę funkcję inaczej"));
        }
        for p in &d.params {
            if !names.insert(&p.name) {
                self.err(&f.path, p.line, t!("parameter {} is repeated", "parametr {} powtarza się", p.name));
            }
            self.type_known(&p.ty, f);
            self.no_nested_cap(&p.ty, f, false);
        }
        if let Some(r) = &d.ret {
            self.type_known(r, f);
            self.no_nested_cap(r, f, true);
        }
        // Sygnatura z src/ powtarza się w impl/, więc jej warunki wystarczy sprawdzić raz.
        if d.body.is_none() || self.env.fns.get(&d.name).is_some_and(|i| i.spec.is_none()) {
            let mut sc = Scopes::new();
            for p in &d.params {
                self.conds(&p.ty, &mut sc, f, &no_fn());
                sc.declare(&p.name, false, p.line, Some(p.ty.clone()));
            }
            if let Some(r) = &d.ret {
                self.conds(r, &mut sc, f, &no_fn());
            }
        }
    }

    fn dir_hint(&self, name: &str) -> String {
        dirs::type_hint(self.env, name)
    }

    fn type_known(&mut self, t: &TypeExpr, f: &SourceFile) {
        for a in t.alts() {
            if let TypeExpr::Name { name, args, line, .. } = a {
                if !self.env.is_type(name) && !self.env.variants.contains_key(name) {
                    let hint = self.dir_hint(name);
                    self.err(&f.path, *line, t!("unknown type {}{}", "nieznany typ {}{}", name, hint));
                }
                if name == "List" && args.len() != 1 {
                    self.err(&f.path, *line, tr("List takes one type: List<T>", "List bierze jeden typ: List<T>"));
                }
                if name == "Map" {
                    match args.first() {
                        Some(k) if args.len() == 2 => {
                            if let Some(bad) = self.bad_key(k) {
                                let m = t!("{} cannot be a map key; a key is {} or a variant without data", "{} nie może być kluczem słownika; klucz to {} albo wariant bez danych", bad, KEYS.join(", "));
                                self.err(&f.path, *line, m);
                            }
                        }
                        _ => self.err(&f.path, *line, tr("Map takes two types, the key and the values: Map<K, V>", "Map bierze dwa typy, klucza i wartości: Map<K, V>")),
                    }
                }
                for x in args {
                    self.type_known(x, f);
                }
            }
        }
    }

    // Liść typu klucza, który kluczem być nie może; None, gdy klucz jest dobry albo typ nieznany.
    fn bad_key(&self, k: &TypeExpr) -> Option<String> {
        self.flat(k).into_iter().find_map(|t| {
            let TypeExpr::Name { name, .. } = &t else { return None };
            let ok = KEYS.contains(&name.as_str()) || (!self.env.is_type(name) && self.env.variant_fields(name).is_none());
            (!ok).then(|| name.clone())
        })
    }

    fn no_nested_cap(&mut self, t: &TypeExpr, f: &SourceFile, in_ret: bool) {
        for a in t.alts() {
            if let TypeExpr::Name { name, args, line, .. } = a {
                if CAPS.contains(&name.as_str()) && in_ret {
                    self.err(&f.path, *line, t!("{} is a permission: it cannot be the result of a function", "{} to uprawnienie: nie może być wynikiem funkcji", name));
                }
                for x in args {
                    if is_cap(x) {
                        self.err(&f.path, *line, tr("permissions cannot be elements of lists or maps", "uprawnienia nie mogą być elementami list ani słowników"));
                    }
                    self.no_nested_cap(x, f, in_ret);
                }
            }
        }
    }

    fn type_decl(&mut self, t: &'a TypeDecl, f: &SourceFile) {
        match &t.body {
            TypeBody::Record(fs) => {
                let mut seen = HashSet::new();
                for fl in fs {
                    if !seen.insert(&fl.name) {
                        self.err(&f.path, fl.line, t!("field {} is repeated", "pole {} powtarza się", fl.name));
                    }
                    if is_cap(&fl.ty) {
                        self.err(&f.path, fl.line, tr("a permission cannot be a record field", "uprawnienie nie może być polem rekordu"));
                    }
                    self.type_known(&fl.ty, f);
                    self.json_names(&fl.ty, fl.line, f);
                }
            }
            TypeBody::Rhs(terms) => {
                for term in terms {
                    if let TypeExpr::Name { name, fields, .. } = term {
                        if self.env.is_type(name) {
                            self.type_known(term, f);
                        }
                        for fl in fields.iter().flatten() {
                            if is_cap(&fl.ty) {
                                self.err(&f.path, fl.line, tr("a permission cannot be a variant field", "uprawnienie nie może być polem wariantu"));
                            }
                            self.type_known(&fl.ty, f);
                            self.json_names(&fl.ty, fl.line, f);
                        }
                    }
                }
            }
        }
        self.decl_conds(t, &mut Scopes::new(), f);
    }

    // W JSON-ie wariant z biblioteki stoi bez jej nazwy, więc w jednym polu nie mogą się spotkać `Empty`
    // i `lib.Empty`: po odczytaniu nie byłoby wiadomo, który to.
    fn json_names(&mut self, t: &TypeExpr, line: usize, f: &SourceFile) {
        // Unia może zawierać listę samej siebie, więc każdy typ raz.
        let (mut todo, mut done) = (vec![t.clone()], HashSet::new());
        while let Some(t) = todo.pop() {
            if !done.insert(t.to_string()) {
                continue;
            }
            let mut seen: BTreeMap<String, String> = BTreeMap::new();
            for x in self.flat(&t) {
                let TypeExpr::Name { name, args, .. } = x else { continue };
                todo.extend(args);
                if !self.env.variants.contains_key(&name) {
                    continue;
                }
                let first = seen.entry(own_name(&name).to_string()).or_insert_with(|| name.clone());
                if *first != name {
                    let m = t!("{} and {} have the same name in JSON, so they cannot be in one field", "{} i {} mają w JSON-ie tę samą nazwę, więc nie mogą być w jednym polu", first, name);
                    self.err(&f.path, line, m);
                }
            }
        }
    }

    // ---------- tests/ ----------

    fn tests(&mut self) {
        let caps: Vec<Param> = test_caps(self.p, self.env);
        let none = no_fn();
        let p = self.p;
        for f in &p.tests {
            for it in &f.items {
                let Item::Fn(d) = it else { continue };
                self.tested(d, f);
                for x in &d.examples {
                    self.block(&x.stmts, &mut scope(&caps), f, &none);
                }
                self.proofs(d, f);
            }
            let mut names: HashMap<&str, usize> = HashMap::new();
            for t in &f.tests {
                if let Some(old) = names.insert(&t.name, t.line) {
                    self.err(&f.path, t.line, t!("a test with this description is already in line {}; descriptions tell tests apart in reports",
                        "test o tym opisie stoi już w linii {}; opisy odróżniają testy w raportach", old));
                }
                self.block(&t.stmts, &mut scope(&caps), f, &none);
            }
        }
        self.whole_program();
    }

    // `fn` w tests/ to ta sama sygnatura co w src/, a pod nią same testy.
    fn tested(&mut self, d: &FnDecl, f: &SourceFile) {
        let p = self.p;
        let Some((s, sf)) = self.env.fns.get(&d.name).filter(|i| !i.is_foreign()).and_then(|i| i.spec) else {
            let m = match self.env.fns.get(&d.name) {
                Some(i) if i.is_foreign() => t!("{} is from a library; its tests belong to the library", "{} jest z biblioteki; jej testy należą do biblioteki", d.name),
                Some(FnInfo { imp: Some((_, home)), .. }) if home.is_test => t!("{} is in {}, so its tests belong there", "{} stoi w {}, więc jej testy należą właśnie tam", d.name, home.path),
                Some(i) => {
                    let m = i.module();
                    t!("{} is private in {}/{}.impl.sowa, so its tests belong there", "{} jest prywatna w {}/{}.impl.sowa, więc jej testy należą właśnie tam", d.name, p.impl_dir, m)
                }
                None => t!("there is no function {1} in {0}/", "w {}/ nie ma funkcji {}", p.src_dir, d.name),
            };
            return self.err(&f.path, d.line, m);
        };
        if sf.module != f.module {
            let m = t!("{} is in {}, so its tests belong in {}/{}.test.sowa", "{} jest w {}, więc jej testy należą do {}/{}.test.sowa", d.name, sf.path, p.tests_dir, sf.module);
            self.err(&f.path, d.line, m);
        } else if s.signature() != d.signature() {
            let m = t!(
                "signature differs from the spec ({}:{}):\n  {}: {}\n  {}: {}", "sygnatura różni się od specyfikacji ({}:{}):\n  {}: {}\n  {}: {}",
                sf.path,
                s.line,
                p.src_dir,
                s.signature(),
                p.tests_dir,
                d.signature()
            );
            self.err(&f.path, d.line, m);
        }
        if d.body.is_some() {
            self.err(&f.path, d.line, t!("the body of {} belongs in {}/{}.impl.sowa; this file is only for tests", "ciało {} należy do {}/{}.impl.sowa; tu są same testy", d.name, p.impl_dir, sf.module));
        }
        if let Some(x) = d.directives.first() {
            self.err(&f.path, x.line, t!("`{}` belongs in {}; this file is only for tests", "`{}` należy do {}; tu są same testy", x.kind, sf.path));
        }
        if d.examples.is_empty() && d.properties.is_empty() {
            self.err(&f.path, d.line, t!("there is no test under {}: add `example` or `property`", "pod {} nie ma żadnego testu: dopisz `example` albo `property`", d.name));
        }
    }

    // run_main potrzebuje main i zasobu testowego dla każdego parametru main.
    fn whole_program(&mut self) {
        let cases = cases(self.env, self.p);
        let calls = main_calls(self.env, &cases);
        let Some(&(file, line)) = calls.first() else { return };
        let Some(main) = self.env.fns.get("main") else {
            return self.err(file, line, tr("run_main runs the function main, and this project does not have it", "run_main uruchamia funkcję main, a ten projekt jej nie ma"));
        };
        let test = resource_names(self.p, "resources.test");
        for x in &main.decl().params {
            if self.cap(&x.ty).as_deref() == Some("Server") {
                let m = t!("run_main will not run main with a server ({}: Server), because a server never ends; test the function that handles the request",
                    "run_main nie uruchomi main z serwerem ({}: Server), bo serwer działa bez końca; testuj funkcję, która obsługuje żądanie", x.name);
                return self.err(file, line, m);
            }
            if !test.contains(&x.name) {
                let m = t!("run_main runs main, and main takes {}: {}, which is not in [resources.test] in sowa.toml",
                    "run_main uruchamia main, a main dostaje {}: {}, którego nie ma w [resources.test] w sowa.toml", x.name, x.ty);
                self.err(file, line, m);
            }
        }
    }

    // ---------- zasoby i main ----------

    fn resources(&mut self) {
        let res = resource_names(self.p, "resources");
        let test = resource_names(self.p, "resources.test");
        let Some(main) = self.env.fns.get("main") else {
            if library::is_library(self.p) {
                self.errs.extend(library::rules(self.p));
                self.resource_fields();
            } else {
                let m = t!(
                    "the project has no function main (a library is a project without main and without resources, and what it offers is in {}/{}.sowa)",
                        "projekt nie ma funkcji main (a biblioteka to projekt bez main i bez zasobów, a to, co udostępnia, stoi w {}/{}.sowa)",
                    self.p.src_dir, self.p.name
                );
                self.err("sowa.toml", 0, m);
            }
            return;
        };
        let (d, f) = main.spec.or(main.imp).unwrap();
        let params: Vec<&str> = d.params.iter().map(|p| p.name.as_str()).collect();
        if params != res.iter().map(|s| s.as_str()).collect::<Vec<_>>() {
            self.err(
                &f.path,
                d.line,
                t!(
                    "the parameters of main ({}) must match the resources from [resources] in sowa.toml ({})",
                        "parametry main ({}) muszą odpowiadać zasobom z [resources] w sowa.toml ({})",
                    params.join(", "),
                    res.join(", ")
                ),
            );
        }
        for p in &d.params {
            if !is_cap(&p.ty) {
                self.err(&f.path, p.line, t!("main takes only permissions, and {} has type {}", "main dostaje tylko uprawnienia, a {} ma typ {}", p.name, p.ty));
                continue;
            }
            let TypeExpr::Name { name: ty, .. } = &p.ty else { continue };
            for (sec, list) in [("resources", &res), ("resources.test", &test)] {
                if !list.contains(&p.name) {
                    continue;
                }
                let entry = self.p.toml[sec].iter().find(|e| e.key == p.name).unwrap();
                let declared = entry.value.str("type").unwrap_or("");
                if declared != ty {
                    self.err(
                        "sowa.toml",
                        entry.line,
                        t!("[{}] {}: type = \"{}\", but main has {}: {}", "[{}] {}: type = \"{}\", a main ma {}: {}", sec, p.name, declared, p.name, ty),
                    );
                }
            }
        }
        for t in &test {
            if !res.contains(t) {
                let line = self.p.toml["resources.test"].iter().find(|e| &e.key == t).unwrap().line;
                self.err("sowa.toml", line, t!("[resources.test] {}: it is not in [resources]", "[resources.test] {}: nie ma go w [resources]", t));
            }
        }
        self.resource_fields();
    }

    // Pola zasobów i atrapy. Biblioteka ma tylko [resources.test].
    fn resource_fields(&mut self) {
        // args i input zastępują wiersz poleceń i wejście programu, więc mają sens tylko w testach.
        for sec in ["resources", "resources.test"] {
            for e in self.p.toml.get(sec).cloned().unwrap_or_default() {
                let Value::Table(fields) = &e.value else { continue };
                if e.value.str("type") != Some("Terminal") {
                    continue;
                }
                for (k, v) in fields {
                    let msg = match (k.as_str(), v) {
                        ("type" | "only", _) => continue,
                        ("args", _) if sec == "resources" => tr("works only in [resources.test]; the program gets arguments from the command line: sowa run -- ARGUMENTS",
                            "działa tylko w [resources.test]; program dostaje argumenty z wiersza poleceń: sowa run -- ARGUMENTY"),
                        ("input", _) if sec == "resources" => tr("works only in [resources.test]; the program reads standard input", "działa tylko w [resources.test]; program czyta standardowe wejście"),
                        ("args", Value::List(xs)) if xs.iter().all(|x| matches!(x, Value::Str(_))) => continue,
                        ("args", _) => tr("must be a list of texts, e.g. [\"data.txt\", \"5\"]", "musi być listą tekstów, np. [\"dane.txt\", \"5\"]"),
                        ("input", Value::Str(_)) => continue,
                        ("input", _) => tr("must be text, e.g. \"one\\ntwo\"", "musi być tekstem, np. \"raz\\ndwa\""),
                        _ => tr("is not a field of Terminal (the fields are args, input and only)", "nie jest polem Terminal (są args, input i only)"),
                    };
                    self.err("sowa.toml", e.line, format!("[{}] {}: {} {}", sec, e.key, k, msg));
                }
            }
        }
        for sec in ["resources", "resources.test"] {
            for e in self.p.toml.get(sec).cloned().unwrap_or_default() {
                let Value::Table(fields) = &e.value else { continue };
                if let Some(ty @ ("Window" | "Speaker" | "Threads")) = e.value.str("type") {
                    for (k, _) in fields.iter().filter(|(k, _)| k != "type" && k != "only") {
                        self.err("sowa.toml", e.line, t!("[{}] {}: {} is not a field of {} (the only field is only)", "[{}] {}: {} nie jest polem {} (jest tylko only)", sec, e.key, k, ty));
                    }
                }
            }
        }
        // Files i ExecutableFiles potrzebują katalogu z plikami, także w testach.
        for (sec, example) in [("resources", "."), ("resources.test", "memory")] {
            for e in self.p.toml.get(sec).cloned().unwrap_or_default() {
                let Value::Table(fields) = &e.value else { continue };
                let Some(ty @ ("Files" | "ExecutableFiles")) = e.value.str("type") else { continue };
                let files = ty == "Files";
                let has = |k: &str| fields.iter().any(|(f, _)| f == k);
                let mut msgs = vec![];
                for (k, v) in fields {
                    msgs.push(match (k.as_str(), v) {
                        ("type" | "only", _) | ("dir", Value::Str(_)) => continue,
                        ("dir", _) => t!("dir must be text, e.g. dir = \"{}\"", "dir musi być tekstem, np. dir = \"{}\"", example),
                        ("static", Value::Str(s)) if files => match self.not_public(s) {
                            Some(m) => format!("static {}", m),
                            None => continue,
                        },
                        ("static", _) if files => t!("static must be a directory with files, e.g. \"{}/public\"", "static musi być katalogiem z plikami, np. \"{}/public\"", self.p.impl_dir),
                        _ => t!("{} is not a field of {} ({})", "{} nie jest polem {} ({})", k, ty, if files { tr("the fields are dir, static and only", "są dir, static i only") } else { tr("the fields are dir and only", "są dir i only") }),
                    });
                }
                match (has("dir"), files && has("static")) {
                    (true, true) => msgs.push(tr("dir and static exclude each other: static is a directory built into the program, read-only",
                        "dir i static się wykluczają: static to katalog wbudowany w program, tylko do odczytu").into()),
                    (false, false) => msgs.push(t!("dir is missing: the directory with files, e.g. dir = \"{}\"", "brakuje dir, czyli katalogu z plikami, np. dir = \"{}\"", example)),
                    _ => {}
                }
                for m in msgs {
                    self.err("sowa.toml", e.line, format!("[{}] {}: {}", sec, e.key, m));
                }
            }
        }
        // Server: literówka w nazwie pola nie może po cichu wyłączyć plików strony ani CORS.
        for sec in ["resources", "resources.test"] {
            for e in self.p.toml.get(sec).cloned().unwrap_or_default() {
                let Value::Table(fields) = &e.value else { continue };
                if e.value.str("type") != Some("Server") {
                    continue;
                }
                for (k, v) in fields {
                    let msg = match (k.as_str(), v) {
                        ("type" | "only", _) => continue,
                        ("listen", Value::Str(s)) if is_listen(s) => continue,
                        ("listen", _) => tr("must be an address with a port, e.g. \"127.0.0.1:7777\"", "musi być adresem z portem, np. \"127.0.0.1:7777\"").into(),
                        ("cors", Value::Str(s)) if s == "*" || is_origin(s) => continue,
                        ("cors", _) => tr("must be a page address without a path, e.g. \"https://app.example\", or \"*\", which means any page",
                            "musi być adresem strony bez ścieżki, np. \"https://app.example\", albo \"*\", czyli każdą stroną").into(),
                        ("static", Value::Str(s)) => match self.not_public(s) {
                            Some(m) => m,
                            None => continue,
                        },
                        ("static", _) => t!("must be a directory with the page files, e.g. \"{}/public\"", "musi być katalogiem z plikami strony, np. \"{}/public\"", self.p.impl_dir),
                        ("processes", Value::Int(1)) => continue,
                        ("processes", Value::Int(2..=256)) if sec == "resources" => match self.shared() {
                            Some(m) => m,
                            None => continue,
                        },
                        ("processes", Value::Int(2..=256)) => continue,
                        ("processes", _) => tr("must be a whole number from 1 to 256", "musi być liczbą całkowitą od 1 do 256").into(),
                        ("log", Value::Bool(_)) => continue,
                        ("log", _) => tr("must be true or false", "musi być true albo false").into(),
                        ("max_body_mb", Value::Int(1..=1024)) => continue,
                        ("max_body_mb", _) => tr("must be a whole number from 1 to 1024", "musi być liczbą całkowitą od 1 do 1024").into(),
                        _ => tr("is not a field of Server (the fields are listen, cors, static, processes, log, max_body_mb and only)", "nie jest polem Server (są listen, cors, static, processes, log, max_body_mb i only)").into(),
                    };
                    self.err("sowa.toml", e.line, format!("[{}] {}: {} {}", sec, e.key, k, msg));
                }
            }
        }
        // Pozostałe typy: literówka nie może po cichu wyłączyć only ani nazwy zmiennej z tokenem.
        for sec in ["resources", "resources.test"] {
            for e in self.p.toml.get(sec).cloned().unwrap_or_default() {
                let Value::Table(fields) = &e.value else { continue };
                let ty = e.value.str("type").unwrap_or("");
                let Some((_, have)) = PLAIN_FIELDS.iter().find(|(t, _)| *t == ty) else { continue };
                for (k, _) in fields.iter().filter(|(k, _)| k != "type" && k != "only" && !have.contains(&k.as_str())) {
                    let m = t!("[{}] {}: {} is not a field of {} (the fields are {} and only)", "[{}] {}: {} nie jest polem {} (są {} i only)", sec, e.key, k, ty, have.join(", "));
                    self.err("sowa.toml", e.line, m);
                }
            }
        }
        // Tcp: program łączy się tylko pod ten adres, więc musi w nim stać serwer i port, ale nie hasło.
        for sec in ["resources", "resources.test"] {
            for e in self.p.toml.get(sec).cloned().unwrap_or_default() {
                if e.value.str("type") != Some("Tcp") {
                    continue;
                }
                let example = tr("e.g. \"postgres://127.0.0.1:5432/shop\"", "np. \"postgres://127.0.0.1:5432/sklep\"");
                let m = match e.value.str("url").map(|u| crate::runtime::tcp_url(u)) {
                    Some(None) => t!("url must be an address with a port, {}", "url musi być adresem z portem, {}", example),
                    Some(Some(u)) if u.user.is_some_and(|u| u.contains(':')) => {
                        tr("url must not contain a password; set login_env to the name of an environment variable with user:password",
                            "w url nie może stać hasło; wpisz login_env, czyli nazwę zmiennej środowiskowej z użytkownik:hasło").into()
                    }
                    None if sec == "resources" => t!("missing url, {}", "brakuje url, {}", example),
                    None if e.value.str("fake").is_none() => t!("set fake to a function that answers instead of the server, or set url, {}", "podaj fake, czyli funkcję, która odpowiada zamiast serwera, albo url, {}", example),
                    _ => continue,
                };
                self.err("sowa.toml", e.line, format!("[{}] {}: {}", sec, e.key, m));
            }
        }
        self.errs.extend(only::check(self.p, self.env));
        // Atrapa to kod tylko do testów, więc stoi w tests/, także gdy odpowiada za nią biblioteka.
        let entries = self.p.toml.get("resources.test").cloned().unwrap_or_default();
        for e in entries {
            let Some(fake) = e.value.str("fake") else { continue };
            let Some(info) = self.env.fns.get(fake) else {
                self.err("sowa.toml", e.line, t!("fake {} does not exist", "atrapa {} nie istnieje", fake));
                continue;
            };
            if !info.is_test() {
                let tests = &self.p.tests_dir;
                let m = t!("fake {} must be in {}/, because it is code only for tests; move the whole function, e.g. to {}/fakes.test.sowa",
                    "atrapa {} musi stać w {}/, bo to kod tylko do testów; przenieś całą funkcję np. do {}/fakes.test.sowa", fake, tests, tests);
                self.err("sowa.toml", e.line, m);
            }
            let d = info.decl();
            let (_, arg, from, to) = FAKES.iter().find(|x| Some(x.0) == e.value.str("type")).unwrap_or(&FAKES[0]);
            let ok = d.params.len() == 1 && d.params[0].ty.to_string() == *from && d.ret.as_ref().is_some_and(|r| r.to_string() == *to);
            if !ok {
                self.err(
                    "sowa.toml",
                    e.line,
                    t!("fake {} must have the signature fn {}({}: {}) -> {}", "atrapa {} musi mieć sygnaturę fn {}({}: {}) -> {}", fake, fake, arg, from, to),
                );
            }
        }
    }

    // Dlaczego serwer nie może działać w kilku procesach. Program jest pisany tak, jakby zapytania szły po jednym, a tego
    // pilnuje tylko jeden proces. Baza za Tcp sama pilnuje swoich danych.
    fn shared(&self) -> Option<String> {
        self.p.toml.get("resources")?.iter().find_map(|e| {
            let ty = e.value.str("type")?;
            let why = match ty {
                "Db" => tr("another process could change the data between get and save", "między get a save mógłby wejść inny proces"),
                "Files" | "ExecutableFiles" if e.value.get("dir").is_some() => {
                    tr("another process could change a file between read and write", "między read a write mógłby wejść inny proces")
                }
                "Window" => tr("a window belongs to one process", "okno należy do jednego procesu"),
                _ => return None,
            };
            Some(t!("cannot be used with {} ({}): {}", "nie działa razem z {} ({}): {}", e.key, ty, why))
        })
    }

    // Dlaczego katalog nie może być w `static`. Serwer pokazuje go całemu światu, a Files wbudowuje w program,
    // więc musi leżeć w impl/, obok kodu, a nie obok bazy i sekretów. Dowiązanie też odpada: zmieniłoby
    // zawartość bez zmiany w sowa.toml.
    fn not_public(&self, dir: &str) -> Option<String> {
        let within = dir.strip_prefix(&self.p.impl_dir).and_then(|r| r.strip_prefix('/')).unwrap_or("");
        if within.split('/').any(|x| matches!(x, "" | "." | "..")) {
            let i = &self.p.impl_dir;
            return Some(t!("must be a directory in {}/, e.g. \"{}/public\": everyone can see everything in it",
                "musi być katalogiem w {}/, np. \"{}/public\": wszystko, co w nim leży, widzi każdy", i, i));
        }
        let mut at = self.p.root.join(&self.p.impl_dir);
        for x in within.split('/') {
            at.push(x);
            match at.symlink_metadata() {
                Ok(m) if m.is_dir() => {}
                Ok(m) if m.is_symlink() => return Some(tr("must not lead through a symbolic link", "nie może prowadzić przez dowiązanie symboliczne").into()),
                Ok(_) => return Some(tr("must be a directory, but it is a file", "musi być katalogiem, a jest plikiem").into()),
                Err(_) => return Some(t!("points to a directory that does not exist: {}", "wskazuje katalog, którego nie ma: {}", dir)),
            }
        }
        None
    }

    // Argumenty web.serve: obsługa zapytania, a z nazwą `background` praca w tle. Bez nazwy nie byłoby widać,
    // która lambda jest która.
    fn serve_args(&mut self, args: &[Arg], line: usize, sc: &mut Scopes, f: &SourceFile) {
        let handlers: Vec<_> = args.iter().filter(|a| a.name.as_deref().is_none_or(|n| n == "handler")).collect();
        if let [a] = &handlers[..] {
            self.only_lambda("Server.serve", &a.value, line, sc, f);
        } else {
            let hint = if handlers.len() > 1 { tr("; background work goes by name: background: () => …", "; pracę w tle podaje się z nazwą: background: () => …") } else { "" };
            self.err(&f.path, line, t!("{}.{} takes {}, but it gets {}{}", "{}.{} bierze {}, a dostaje {}{}", "Server", "serve", arguments(1), handlers.len(), hint));
        }
        let params = "handler, background";
        if args.iter().filter(|a| a.name.as_deref() == Some("background")).count() > 1 {
            self.err(&f.path, line, t!("{}.{} {} {}; parameters: {}", "{}.{} {} {}; parametry: {}", "Server", "serve", tr("gets twice", "dostaje dwa razy"), "background", params));
        }
        for n in args.iter().filter_map(|a| a.name.as_deref()).filter(|n| !["handler", "background"].contains(n)) {
            self.err(&f.path, line, t!("{}.{} {} {}; parameters: {}", "{}.{} {} {}; parametry: {}", "Server", "serve", tr("has no parameter", "nie ma parametru"), n, params));
        }
    }

    // web.serve(req => …): pola żądania, które serwer wypełnia, i odpowiedzi, które umie wysłać.
    fn serve(&mut self, req: TypeExpr, args: &[Arg], line: usize, sc: &mut Scopes, f: &SourceFile) {
        // Rekordy z ciasteczkami z Request i z odpowiedzi, każdy raz.
        let mut jars: Vec<String> = vec![];
        if let Some((TypeDecl { body: TypeBody::Record(fs), .. }, file)) = self.env.types.get("Request") {
            for x in fs {
                if x.name == "headers" || x.name == "cookies" {
                    match self.base(&x.ty, 0).filter(|r| self.record(r).is_some()) {
                        Some(r) if x.name == "headers" => self.web_record(&r, true),
                        Some(r) => jars.push(r),
                        None => self.err(&file.path, x.line, not_web_record("Request", &x.name)),
                    }
                    continue;
                }
                let (want, ok) = match x.name.as_str() {
                    "method" => ("Method", self.env.leaves(&x.ty) == self.env.leaves(&named("Method"))),
                    "path" | "query" => ("String", self.base(&x.ty, 0).as_deref() == Some("String")),
                    // Tekst albo bajty, gdy program przyjmuje też pliki.
                    "body" => (tr("String or Bytes", "String albo Bytes"), matches!(self.base(&x.ty, 0).as_deref(), Some("String" | "Bytes"))),
                    _ => {
                        let m = t!("the server does not know the field Request.{}; it knows method, path, query, body, headers and cookies",
                            "serwer nie zna pola Request.{}; są method, path, query, body, headers i cookies", x.name);
                        self.err(&file.path, x.line, m);
                        continue;
                    }
                };
                if !ok {
                    self.err(&file.path, x.line, t!("the server gives {1} in Request.{0}, but the field has type {2}", "serwer daje w Request.{} {}, a pole ma typ {}", x.name, want, x.ty));
                }
            }
        }
        let handler = args.iter().find(|a| a.name.as_deref() != Some("background"));
        let answer = self.lambda_ty(handler.map(|a| &a.value), Some(req), sc);
        for l in answer.iter().flat_map(|t| self.env.leaves(t)) {
            let name = own_name(&l);
            if !RESPONSES.iter().any(|(v, _)| *v == name) {
                let all: Vec<&str> = RESPONSES.iter().map(|(v, _)| *v).collect();
                self.err(&f.path, line, t!("the server does not know the response {}; it knows {}", "serwer nie zna odpowiedzi {}; są {}", l, all.join(", ")));
                continue;
            }
            let Some(v) = self.env.variants.get(&l) else { continue };
            let (file, at) = (v.file.clone(), v.line);
            let fields = v.fields.map(|fs| fs.as_slice()).unwrap_or_default();
            let (own, hint) = match name {
                "Redirect" => ("to", tr("the address goes in the field to", "adres stoi w polu to")),
                "NoContent" => ("", tr("this response has no body", "ta odpowiedź nie ma treści")),
                "MethodNotAllowed" => ("allow", tr("the allowed methods go in the field allow", "dozwolone metody stoją w polu allow")),
                _ => ("body", tr("the body goes in the field body", "treść stoi w polu body")),
            };
            for x in fields.iter().filter(|x| x.name != own && x.name != "cookies") {
                self.err(&file, x.line, t!("the server does not send the field {}.{}; {}", "serwer nie wysyła pola {}.{}; {}", l, x.name, hint));
            }
            if name == "Redirect" && !fields.iter().any(|x| x.name == "to") {
                self.err(&file, at, t!("{} must have the field to, which is the address", "{} musi mieć pole to, czyli adres", l));
            }
            if name == "MethodNotAllowed" && !fields.iter().any(|x| x.name == "allow" && x.ty.to_string() == "List<Method>") {
                self.err(&file, at, t!("{} must have the field allow: List<Method>, which lists the allowed methods", "{} musi mieć pole allow: List<Method>, czyli listę dozwolonych metod", l));
            }
            for x in fields.iter().filter(|x| x.name == "cookies") {
                match self.base(&x.ty, 0).filter(|r| self.record(r).is_some()) {
                    Some(r) if jars.contains(&r) => {}
                    Some(r) => jars.push(r),
                    None => self.err(&file, x.line, not_web_record(&l, "cookies")),
                }
            }
            for x in fields.iter().filter(|x| x.name == "body" && self.env.leaves(&x.ty).iter().any(|t| t == "Bytes")) {
                self.err(&file, x.line, t!("the server does not send bare Bytes; give {}.body the type File and send File(name: \"invoice.pdf\", content: …)",
                    "serwer nie wysyła samych Bytes; daj {}.body typ File i odpowiedz File(name: \"faktura.pdf\", content: …)", l));
            }
        }
        for r in jars {
            self.web_record(&r, false);
        }
    }

    // Rekord, którego pola to nagłówki albo ciasteczka.
    fn web_record(&mut self, r: &str, headers: bool) {
        let Some((TypeDecl { body: TypeBody::Record(fs), .. }, file)) = self.env.types.get(r) else { return };
        for x in fs {
            if !x.name.is_ascii() {
                self.err(&file.path, x.line, header_name(r, &x.name));
            }
            if headers && x.name.eq_ignore_ascii_case("cookie") {
                self.err(&file.path, x.line, t!("{}.{}: cookies are in Request.cookies, not in the headers", "{}.{}: ciasteczka są w Request.cookies, a nie w nagłówkach", r, x.name));
            }
            if !["String | NoField", "NoField | String"].contains(&x.ty.to_string().as_str()) {
                self.err(&file.path, x.line, t!("{}.{} must have the type String | NoField, because a request may come without it", "{}.{} musi mieć typ String | NoField, bo żądanie może przyjść bez tego", r, x.name));
            }
        }
    }

    // ---------- dokumentacja ----------

    fn doc_target(&mut self, text: &str, file: &str, line: usize) {
        let t = text.trim();
        let (path, anchor) = match t.split_once('#') {
            Some((p, a)) => (p, Some(a)),
            None => (t, None),
        };
        let Some(md) = self.p.docs.iter().find(|m| m.rel == path) else {
            self.err(file, line, t!("there is no file {}/{}", "nie ma pliku {}/{}", self.p.docs_dir, path));
            return;
        };
        if let Some(a) = anchor {
            if !md.anchors.iter().any(|x| x == a) {
                self.err(file, line, t!("{}/{} has no heading #{}", "{}/{} nie ma nagłówka #{}", self.p.docs_dir, path, a));
            }
        }
    }

    fn directive_ref(&mut self, d: &Directive, f: &SourceFile) {
        match d.kind.as_str() {
            "doc" | "why" => self.doc_target(&d.text, &f.path, d.line),
            "desc" => {
                for name in brace_refs(&d.text) {
                    if ![&dirs::full(f, &name), &name, &dirs::short(&name)].iter().any(|n| self.symbol_exists(n) || self.p.public.contains_key(*n)) {
                        self.err(&f.path, d.line, t!("desc refers to {{{}}}, which does not exist", "desc odwołuje się do {{{}}}, którego nie ma", name));
                    }
                }
            }
            _ => {}
        }
    }

    fn symbol_exists(&self, n: &str) -> bool {
        self.env.is_type(n) || self.env.short.contains_key(n) || self.env.variants.contains_key(n) || self.env.fns.contains_key(n) || builtin_fn(n).is_some()
    }

    fn directives(&mut self, ds: &[Directive], order: &[(String, usize)], f: &SourceFile) {
        for d in ds {
            self.directive_ref(d, f);
            if d.kind == "desc" && d.lines > 3 {
                self.warns
                    .push(Diag::new(&f.path, d.line, t!("desc has {} lines; a longer description belongs in docs/", "desc ma {} linie; dłuższy opis należy do docs/", d.lines)));
            }
        }
        const RANK: [&str; 6] = ["desc", "doc", "why", "example", "property", "proof"];
        let mut last = 0;
        for (k, line) in order {
            let Some(r) = RANK.iter().position(|x| x == k) else { continue };
            if r < last {
                self.err(
                    &f.path,
                    *line,
                    t!("`{}` comes after `{}`; the order is {}", "`{}` stoi po `{}`; kolejność to {}", k, RANK[last], RANK.join(", ")),
                );
            }
            last = last.max(r);
        }
    }

    fn sizes(&mut self, d: &FnDecl, f: &SourceFile) {
        // W tests/ dalsze przypadki są już na miejscu.
        if !f.is_test && d.examples.len() + d.properties.len() > 3 {
            self.warns.push(Diag::new(
                &f.path,
                d.line,
                t!(
                    "{} has {} examples, property and proof lines; more than 3 usually means that the rule belongs in docs/, and further cases in {}/",
                        "{} ma {} przykładów, property i proof; więcej niż 3 zwykle znaczy, że reguła należy do docs/, a dalsze przypadki do {}/",
                    d.name,
                    d.examples.len() + d.properties.len(),
                    self.p.tests_dir
                ),
            ));
        }
        for ex in &d.examples {
            if ex.nlines > 5 {
                self.warns.push(Diag::new(
                    &f.path,
                    ex.line,
                    t!("this example has {} lines; longer scenarios belong in docs/ or in a `test` block in {}/",
                        "przykład ma {} linii; dłuższe scenariusze należą do docs/ albo do bloku `test` w {}/", ex.nlines, self.p.tests_dir),
                ));
            }
        }
    }

    fn docs(&mut self) {
        let docs: Vec<&MdFile> = self.p.docs.iter().collect();
        for md in docs {
            for (name, line) in &md.refs {
                if !self.symbol_exists(name) {
                    let path = format!("{}/{}", self.p.docs_dir, md.rel);
                    self.err(&path, *line, t!("the reference {{{}}} does not point to a type or a function", "odnośnik {{{}}} nie wskazuje typu ani funkcji", name));
                }
            }
        }
    }

    // ---------- ciała funkcji ----------

    fn unused(&mut self, sc: &mut Scopes, f: &SourceFile, all: bool) {
        if all {
            while sc.s.len() > 0 {
                sc.pop();
            }
        }
        for v in sc.done.drain(..) {
            if v.name == library::RUST && library::any_rust(self.p) {
                let m = t!("{0} is taken, because {0}. comes before libraries in Rust; use another name", "{0} jest zajęte, bo {0}. stoi przed bibliotekami w Ruście; zmień nazwę", v.name);
                self.errs.push(Diag::new(&f.path, v.line, m));
            }
            if self.p.libs.iter().any(|l| l.name == v.name && !l.proj.rust) {
                self.errs.push(Diag::new(&f.path, v.line, t!("{} is the name of a library from [libraries]; use another name", "{} to nazwa biblioteki z [libraries]; zmień nazwę", v.name)));
            }
            if self.p.dirs.contains(&v.name) {
                let m = t!("{} is the name of a directory in {}/; use another name", "{} to nazwa katalogu w {}/; zmień nazwę", v.name, self.p.src_dir);
                self.errs.push(Diag::new(&f.path, v.line, m));
            }
            // library::rename_all i short.rs zmieniają nazwy wariantów i nie rozróżniają zmiennych.
            let renamed = |n: &str| self.env.is_short_variant(n) || self.env.variants.contains_key(n) && (n.contains('.') || library::is_library(self.p));
            if renamed(&dirs::full(f, &v.name)) || renamed(&v.name) {
                self.errs.push(Diag::new(&f.path, v.line, t!("{} is the name of a variant; use another name for the variable", "{} to nazwa wariantu; zmień nazwę zmiennej", v.name)));
            }
            if !v.used && !v.name.starts_with('_') {
                self.warns.push(Diag::new(&f.path, v.line, t!("{} is not used", "{} nie jest używane", v.name)));
            }
        }
    }

    fn block(&mut self, stmts: &'a [Stmt], sc: &mut Scopes, f: &SourceFile, d: &FnDecl) {
        sc.push();
        for s in stmts {
            self.stmt(s, sc, f, d);
        }
        sc.pop();
    }

    fn stmt(&mut self, s: &'a Stmt, sc: &mut Scopes, f: &SourceFile, d: &FnDecl) {
        match s {
            Stmt::Set { name, is_var, expr, line } => {
                self.expr(expr, sc, f, d);
                if let ExprKind::Method { obj, name: m, .. } = &expr.kind {
                    let io = self.io_method(obj, m, sc).filter(|x| x.3.is_empty()).map(|x| x.0);
                    let db = self.db_method(obj, m, sc).filter(|_| matches!(m.as_str(), "save" | "delete")).map(|x| x.0);
                    if let Some(cap) = io.or(db) {
                        self.err(&f.path, *line, t!("{}.{} has no result, so there is nothing to assign to {}", "{}.{} nie ma wyniku, więc nie ma czego przypisać do {}", cap, m, shown(name)));
                    }
                }
                if let Some(t) = sc.find(name).and_then(|v| v.ty.clone()) {
                    self.want(expr, &t, sc);
                }
                let mut t = self.local_ty(expr, sc);
                if *is_var {
                    if let Some(g) = self.grown.get(&at_expr(expr)).cloned() {
                        self.want(expr, &g, sc);
                        t = Some(g);
                    }
                    if sc.find(name).is_some() {
                        self.err(&f.path, *line, t!("{} is already defined; names do not shadow each other", "{} jest już zdefiniowane; nazwy się nie przesłaniają", name));
                    }
                    sc.declare(name, true, *line, t);
                    let int = self.int_in(expr, sc).map(|x| x.to_string());
                    sc.find(name).unwrap().init = Some((at_expr(expr), int));
                } else {
                    match sc.find(name) {
                        Some(v) if v.is_var => {
                            v.used = true;
                            let old = v.ty.clone();
                            self.lost(name, *line, sc, f);
                            self.reassign(name, old, t, expr, *line, sc, f);
                        }
                        Some(_) => self.err(&f.path, *line, t!("{} does not change, use var", "{} jest niezmienne, użyj var", name)),
                        None => sc.declare(name, false, *line, t),
                    }
                }
            }
            Stmt::Return { expr, line } => {
                if let Some(e) = expr {
                    self.full_return(e, *line, sc, f, d);
                } else {
                    self.empty_return(*line, f, d);
                }
            }
            Stmt::Expr { expr, line } => {
                self.expr(expr, sc, f, d);
                // W teście taka linia jest sprawdzeniem (d bez nazwy), a w funkcji nic nie robi.
                if !d.name.is_empty() && is_condition(expr) {
                    let m = tr(
                        "the result of this condition is lost: write `return` or `if` before it, or move it to a test",
                        "wynik tego warunku ginie: napisz przed nim `return` albo `if` lub przenieś go do testu",
                    );
                    self.err(&f.path, *line, m);
                }
                // Z przyzwyczajenia: put(m, k, v) albo replace_at(xs, i, v) jako instrukcja nic nie zmienia.
                let call = match &expr.kind {
                    ExprKind::Call { name, args } => Some((name.as_str(), args.first().map(|a| &a.value))),
                    _ => None,
                };
                if let Some((op, to)) = call.filter(|(n, _)| matches!(*n, "put" | "drop_key" | "replace_at") && !self.env.fns.contains_key(*n)) {
                    let fix = match to.map(|t| &t.kind) {
                        Some(ExprKind::Ident(n)) => t!("write {n} = {op}({n}, …)", "napisz {n} = {op}({n}, …)"),
                        _ => tr("the result must be assigned", "wynik trzeba przypisać").to_string(),
                    };
                    let what = if op == "replace_at" { tr("the list, it only returns a new one", "listy, tylko zwraca nową") } else { tr("the map, it only returns a new one", "słownika, tylko zwraca nowy") };
                    self.err(&f.path, *line, t!("{op} does not change {what}: {fix}", "{op} nie zmienia {what}: {fix}"));
                }
                if !d.name.is_empty() {
                    self.lost_error(expr, *line, sc, f);
                }
            }
            Stmt::If { cond, then, els, line } => {
                self.expr(cond, sc, f, d);
                self.want_bool(cond, tr("the if condition", "warunek if"), *line, sc, f);
                self.block(then, sc, f, d);
                if let Some(e) = els {
                    self.block(e, sc, f, d);
                }
            }
            Stmt::While { cond, body, line } => {
                self.expr(cond, sc, f, d);
                self.want_bool(cond, tr("the while condition", "warunek while"), *line, sc, f);
                self.block(body, sc, f, d);
            }
            Stmt::For { var, iter, body, line } => {
                self.expr(iter, sc, f, d);
                let t = self.ty(iter, sc);
                self.iterable(iter, t.as_ref(), *line, sc, f);
                let el = t.and_then(|t| self.elem(&t));
                sc.push();
                self.bind(var, *line, sc, f, el);
                self.block(body, sc, f, d);
                sc.pop();
            }
            Stmt::Match { subjects, arms, line } => {
                for e in subjects {
                    self.expr(e, sc, f, d);
                }
                let tys: Vec<Option<TypeExpr>> = subjects.iter().map(|e| self.local_ty(e, sc)).collect();
                self.matched.extend(subjects.iter().filter(|e| matches!(e.kind, ExprKind::Field { .. })).map(|e| e.to_string()));
                for arm in arms {
                    sc.push();
                    for (k, p) in arm.pats.iter().enumerate() {
                        let t = tys.get(k).cloned().flatten();
                        self.pat(p, t, arm.line, sc, f);
                    }
                    self.block(&arm.body, sc, f, d);
                    sc.pop();
                }
                self.exhaustive(subjects, arms, *line, sc, f);
            }
        }
    }

    // `return` z wartością i `or return` z wartością.
    fn full_return(&mut self, e: &'a Expr, line: usize, sc: &mut Scopes, f: &SourceFile, d: &FnDecl) {
        self.expr(e, sc, f, d);
        if self.inside.as_ref().is_some_and(|(_, of)| of == "background") {
            self.err(&f.path, line, tr("nobody reads the result of background: write return without a value", "wyniku pracy w tle nikt nie czyta: napisz return bez wartości"));
            return;
        }
        self.want_ret(e, sc, d);
        self.ret_fits(e, line, sc, f, d);
    }

    // `return` bez wartości w funkcji z wynikiem albo w lambdzie, która ma coś zwrócić.
    fn empty_return(&mut self, line: usize, f: &SourceFile, d: &FnDecl) {
        let m = match (&self.inside, &d.ret) {
            (Some((_, of)), _) if GIVES.contains(&of.as_str()) => {
                t!("return without a value, but a lambda in {of} must return one: write return <value>", "return bez wartości, a lambda w {of} ma ją zwrócić: napisz return <wartość>")
            }
            (None, Some(t)) => t!("return without a value, but the function returns {t}: write return <value>", "return bez wartości, a funkcja zwraca {t}: napisz return <wartość>"),
            _ => return,
        };
        self.err(&f.path, line, m);
    }

    // Blok, który ma coś zwrócić, kończy się przez `return` na każdej drodze. what: kto zwraca, np. „twice zwraca Int”.
    fn must_return(&mut self, b: &[Stmt], what: &str, f: &SourceFile, d: &FnDecl) {
        for s in open_ends(b) {
            let why = match s {
                // Ma już swój błąd: „wynik tego warunku ginie”.
                Stmt::Expr { expr, .. } if !d.name.is_empty() && is_condition(expr) => continue,
                Stmt::Expr { expr, .. } if self.has_result(expr) => tr("the result of this line is lost: write `return` before it", "wynik tej linii ginie: napisz przed nią `return`"),
                Stmt::If { .. } => tr("it ends without `return` when the condition of this `if` is false", "gdy warunek tego `if` nie jest spełniony, kończy się bez `return`"),
                Stmt::For { .. } | Stmt::While { .. } => tr("it ends without `return` after this loop", "po tej pętli kończy się bez `return`"),
                _ => tr("it ends here without `return`", "tu kończy się bez `return`"),
            };
            self.err(&f.path, s.line(), t!("{}, but {}", "{}, ale {}", what, why));
        }
    }

    // Linie na końcu bloku, który ma coś zwrócić: dają wynik, ale bez `return`.
    fn lost_results(&self, b: &[Stmt]) -> Vec<usize> {
        open_ends(b).into_iter().filter(|s| matches!(s, Stmt::Expr { expr, .. } if self.has_result(expr))).map(|s| s.line()).collect()
    }

    // Czy linia z samym wyrażeniem daje wartość, którą warto zwrócić. Metody uprawnień często jej nie mają.
    fn has_result(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Call { name, .. } => self.env.fns.get(name).is_none_or(|i| i.decl().ret.is_some()),
            ExprKind::Method { name, .. } => matches!(name.as_str(), "map" | "filter"),
            ExprKind::Try(e) => self.has_result(e),
            _ => true,
        }
    }

    // Wywołanie w osobnej linii funkcji, którego wynik może być błędem: program nie zauważyłby, że się nie udało.
    fn lost_error(&mut self, e: &Expr, line: usize, sc: &mut Scopes, f: &SourceFile) {
        // Tu brakuje `return` i mówi o tym must_return.
        if self.unreturned.contains(&line) {
            return;
        }
        let (name, cap) = match &e.kind {
            ExprKind::Call { name, .. } => (name.clone(), String::new()),
            ExprKind::Method { obj, name, .. } => match self.ty(obj, sc).and_then(|t| self.cap(&t)) {
                Some(cap) => (format!("{}.{}", cap, name), cap),
                None => (name.clone(), String::new()),
            },
            _ => return,
        };
        // Wynik tych metod ma w sobie błąd, ale ty go nie podaje.
        let known = match name.as_str() {
            "Db.transaction" => Some("DbError"),
            "Http.get" | "Http.post" | "Http.put" | "Http.patch" | "Http.delete" => Some("HttpError"),
            _ => None,
        };
        let m = match (known, self.ty(e, sc)) {
            (Some(err), _) => t!("{} can fail, and the result is lost: handle {}", "{} może się nie udać, a wynik ginie: obsłuż {}", name, err),
            (None, None) => return,
            (None, Some(t)) => {
                let item = self.elem(&t).filter(|_| self.base(&t, 0).as_deref() == Some("List"));
                let own = item.as_ref().unwrap_or(&t);
                let errs = self.env.errors_in(own).join(", ");
                let all = self.env.leaves(own);
                let tries = self.can_try() && (cap.is_empty() || CAP_TRY.iter().any(|(c, m, _)| name == format!("{}.{}", c, m)));
                // Unia pod własną nazwą, np. `type Saving = Saved | DiskFull`, nie mówi, co jest błędem.
                let named = errs.is_empty() && all.len() > 1 && all.iter().any(|l| self.env.may_be_error(l));
                if errs.is_empty() && !named {
                    return;
                } else if item.is_some() {
                    let what = if named { all.join(", ") } else { errs };
                    t!("the list from {} can contain {}, and it is lost: write a for loop", "lista z {} może zawierać {}, a wynik ginie: napisz pętlę for", name, what)
                } else if named {
                    t!("the result of {} is lost, and it can be {}: handle it with `match`", "wynik {} ginie, a może to być {}: obsłuż go przez `match`", name, all.join(" | "))
                } else if tries {
                    t!("{} can fail, and the result is lost: write `try` before the call or handle {}", "{} może się nie udać, a wynik ginie: napisz `try` przed wywołaniem albo obsłuż {}", name, errs)
                } else {
                    t!("{} can fail, and the result is lost: handle {}", "{} może się nie udać, a wynik ginie: obsłuż {}", name, errs)
                }
            }
        };
        self.err(&f.path, line, m);
    }

    // Lambda dostaje kopię zmiennych z zewnątrz, więc przypisanie do nich ginie po jej wykonaniu.
    fn lost(&mut self, name: &str, line: usize, sc: &Scopes, f: &SourceFile) {
        let Some((_, of)) = self.inside.as_ref().filter(|(n, _)| sc.within(name, *n)) else { return };
        let hint = match of.as_str() {
            "map" | "filter" | "sort_by" | "group_by" => tr("write a for loop", "napisz pętlę for"),
            "transaction" => tr("a transaction returns a value as its result, with `return`", "wartość z transakcji oddaje jej wynik, czyli `return`"),
            "background" => tr("keep it in the database", "trzymaj to w bazie"),
            _ => tr("a lambda returns a value with `return`", "wartość z lambdy oddaje `return`"),
        };
        self.err(&f.path, line, t!("{} is from outside the lambda {}, so the assignment in it is lost; {}", "{} jest spoza lambdy {}, więc przypisanie w niej ginie; {}", name, of, hint));
    }

    // for działa na liście. Słownik i bajty mają na to własne funkcje.
    fn iterable(&mut self, e: &Expr, t: Option<&TypeExpr>, line: usize, sc: &mut Scopes, f: &SourceFile) {
        if self.unhandled(e, None, "for", line, sc, f) {
            return;
        }
        let Some(k) = t.and_then(|t| self.base(t, 0)).filter(|k| k != "List") else { return };
        let hint = match k.as_str() {
            "Map" => tr("; to go over the keys of a map, write `for k in keys(m)`", "; po kluczach słownika idzie `for k in keys(m)`"),
            "Bytes" => tr("; at(b, i) gives byte number i", "; bajt o numerze i daje at(b, i)"),
            "String" => tr("; chars(s) gives the characters of a text", "; znaki tekstu daje chars(s)"),
            _ => "",
        };
        self.err(&f.path, line, t!("for works on a list, but it gets {}{}", "for działa na liście, a dostaje {}{}", k, hint));
    }

    // Wywołanie, które może zwrócić błąd (get, files.read, funkcja z unią w wyniku), w miejscu, w którym
    // ten błąd się nie mieści. Zmiennej to nie dotyczy: mógł ją wcześniej sprawdzić `is`. Z pól liczą się
    // tylko te, które mogą mieć NoValue (no_value).
    fn unhandled(&mut self, e: &Expr, want: Option<&TypeExpr>, what: &str, line: usize, sc: &mut Scopes, f: &SourceFile) -> bool {
        let tries = match &e.kind {
            ExprKind::Call { name, .. } => self.env.fns.contains_key(name) || builtin_error(name).is_some(),
            ExprKind::Method { obj, name, .. } => self.io_method(obj, name, sc).is_some(),
            ExprKind::Field { .. } => return self.no_value(e, want, what, line, sc, f),
            _ => return false,
        };
        let Some(t) = self.ty(e, sc) else { return false };
        let mut left = self.env.leaves(&t);
        // Wartością jest pierwsza możliwość, która nie jest wariantem. Rekord po niej to błąd.
        let Some(value) = left.iter().position(|l| !self.env.variants.contains_key(l)) else { return false };
        left.remove(value);
        let room = want.map(|w| self.env.leaves(w)).unwrap_or_default();
        let base = |l: &str| self.base(&named(l), 0);
        left.retain(|l| self.env.may_be_error(l) && !room.iter().any(|w| w == l || base(l).is_some_and(|b| base(w) == Some(b))));
        if left.is_empty() {
            return false;
        }
        let val = t.alts().first().map(|v| v.to_string()).unwrap_or_default();
        let how = if tries && self.can_try() { tr("`try` before the call, ", "`try` przed wywołaniem, ") } else { "" };
        self.err(&f.path, line, t!("{} gets {}; handle {}: {}`as {} or …` or `match`", "{} dostaje {}; obsłuż {}: {}`as {} or …` albo `match`", what, t, left.join(", "), how, val));
        true
    }

    // Pole, które może mieć NoValue albo NoField, w miejscu, w którym one się nie mieszczą. Pola, które ta sama
    // funkcja sprawdza przez `is`, `==` albo `match`, to nie dotyczy: checker nie śledzi przebiegu programu.
    fn no_value(&mut self, e: &Expr, want: Option<&TypeExpr>, what: &str, line: usize, sc: &mut Scopes, f: &SourceFile) -> bool {
        let is_none = |l: &String| l == "NoValue" || l == "NoField";
        let (Some(body), Some(t)) = (self.body, self.ty(e, sc)) else { return false };
        let leaves = self.env.leaves(&t);
        let room = want.map(|w| self.env.leaves(w)).unwrap_or_default();
        let left: Vec<&str> = leaves.iter().filter(|l| is_none(l) && !room.contains(l)).map(|l| l.as_str()).collect();
        let Some(val) = leaves.iter().find(|l| !is_none(l)).filter(|_| !left.is_empty()) else { return false };
        let text = e.to_string();
        let mut tested = self.matched.contains(&text);
        each_expr(&mut body.to_vec(), &mut |x| match &x.kind {
            ExprKind::Is { e: x, .. } => tested |= x.to_string() == text,
            ExprKind::Bin { op: "==" | "!=", l, r } => tested |= l.to_string() == text || r.to_string() == text,
            _ => {}
        });
        if tested {
            return false;
        }
        let left = left.join(tr(" and ", " i "));
        self.err(&f.path, line, t!("{} gets {} from {}; handle {}: `as {} or …` or `match`", "{} dostaje {} z {}; obsłuż {}: `as {} or …` albo `match`", what, leaves.join(" | "), text, left, val));
        true
    }

    // Metoda z env::IO_METHODS.
    #[allow(clippy::type_complexity)]
    fn io_method(&self, obj: &Expr, name: &str, sc: &mut Scopes) -> Option<&'static (&'static str, &'static str, &'static [&'static str], &'static [&'static str])> {
        let cap = self.ty(obj, sc).and_then(|t| self.cap(&t))?;
        IO_METHODS.iter().find(|(c, m, ..)| *c == cap && *m == name)
    }

    // threads.map(lista, lambda). Lambda może pracować w kilku wątkach naraz, więc z uprawnień działa w niej
    // tylko Http: kolejność zapisów w bazie, wypisanych wierszy albo wylosowanych liczb byłaby za każdym razem inna.
    fn threads_map(&mut self, targs: &[TypeExpr], args: &[Arg], line: usize, sc: &mut Scopes, f: &SourceFile) {
        let (true, [list, each]) = (targs.is_empty() && args.iter().all(|a| a.name.is_none()), args) else {
            return self.err(&f.path, line, tr("Threads.map takes a list and a lambda: threads.map(list, x => …)", "Threads.map bierze listę i lambdę: threads.map(lista, x => …)"));
        };
        if !matches!(each.value.kind, ExprKind::Lambda { .. }) {
            return self.err(&f.path, line, tr("Threads.map takes a list and a lambda: threads.map(list, x => …)", "Threads.map bierze listę i lambdę: threads.map(lista, x => …)"));
        }
        if !self.unhandled(&list.value, None, "Threads.map", line, sc, f) {
            if let Some(have) = self.kind(&list.value, sc).filter(|k| k != "List") {
                self.err(&f.path, line, t!("Threads.map takes a List, but it gets {}", "Threads.map bierze List, a dostaje {}", have));
            }
        }
        let mut names: Vec<String> = expr_names(&each.value).into_iter().collect();
        names.sort();
        for n in names {
            let cap = sc.find(&n).and_then(|v| v.ty.clone()).and_then(|t| self.cap(&t));
            if let Some(cap) = cap.filter(|c| c != "Http") {
                self.err(
                    &f.path,
                    line,
                    t!("a lambda in threads.map runs in several threads at once, so the only permission it can use is Http, not {} ({}); do this after threads.map",
                        "lambda w threads.map działa w kilku wątkach naraz, więc z uprawnień może używać tylko Http, a nie {} ({}); zrób to po threads.map", n, cap),
                );
            }
        }
    }

    // `headers:` w metodzie Http. Typ musi być znany, bo połączenie ustawia część nagłówków samo, a opis błędu ma
    // nie pokazywać wartości.
    fn sent_headers(&mut self, name: &str, x: &Expr, line: usize, sc: &mut Scopes, f: &SourceFile) {
        if self.unhandled(x, None, &format!("Http.{}", name), line, sc, f) {
            return;
        }
        let ty = self.ty(x, sc);
        let r = ty.as_ref().and_then(|t| self.base(t, 0));
        let Some((r, fs)) = r.and_then(|r| self.record(&r).map(|fs| (r, fs))) else {
            let have = ty.map_or_else(|| tr("a value of unknown type", "wartość nieznanego typu").into(), |t| t.to_string());
            return self.err(&f.path, line, t!("Http.{}: headers takes a record with one field for each header, but it gets {}",
                "Http.{}: headers bierze rekord z jednym polem na nagłówek, a dostaje {}", name, have));
        };
        self.sent.push(r.clone());
        let file = self.env.types[&r].1.path.clone();
        for x in fs {
            if !x.name.is_ascii() {
                self.err(&file, x.line, header_name(&r, &x.name));
            }
            if CONNECTION_HEADERS.iter().any(|h| x.name.eq_ignore_ascii_case(h)) {
                self.err(&file, x.line, t!("{}.{}: the connection sets this header itself", "{}.{}: ten nagłówek ustawia samo połączenie", r, x.name));
            }
            let kinds: Vec<Option<String>> = x.ty.alts().into_iter().filter(|t| t.to_string() != "NoField").map(|t| self.base(t, 0)).collect();
            if kinds.len() != 1 || kinds[0].as_deref() != Some("String") {
                self.err(&file, x.line, t!("{}.{} must have the type String or String | NoField, because it is a header", "{}.{} musi mieć typ String albo String | NoField, bo to nagłówek", r, x.name));
            }
        }
    }

    // Metoda Http z env::HTTP_METHODS: parametry.
    fn http_method(&self, obj: &Expr, name: &str, sc: &mut Scopes) -> Option<(&'static str, &'static [&'static str])> {
        self.ty(obj, sc).and_then(|t| self.cap(&t)).filter(|c| c == "Http")?;
        HTTP_METHODS.iter().find(|(m, _)| *m == name).map(|(_, ps)| ("Http", *ps))
    }

    // Metoda bazy z env::DB_METHODS: typ uprawnienia i parametry.
    fn db_method(&self, obj: &Expr, name: &str, sc: &mut Scopes) -> Option<(&'static str, &'static [&'static str])> {
        let cap = self.ty(obj, sc).and_then(|t| self.cap(&t))?;
        let (cap, _) = CAP_METHODS.iter().find(|(c, ms)| c.starts_with("Db") && *c == cap && ms.contains(&name))?;
        DB_METHODS.iter().find(|(m, _)| *m == name).map(|(_, ps)| (*cap, *ps))
    }

    // Argumenty metody uprawnienia: liczba, nazwy i typy. Tylko `headers` można pominąć.
    fn method_args(&mut self, cap: &str, name: &str, params: &'static [&'static str], args: &'a [Arg], line: usize, sc: &mut Scopes, f: &SourceFile) {
        let can = params.contains(&"headers");
        let n = params.len() - can as usize;
        let (headers, args): (Vec<&Arg>, Vec<&Arg>) = args.iter().partition(|a| can && a.name.as_deref() == Some("headers"));
        if args.len() != n {
            let hint = if can && args.len() > n { tr("; headers go by name: headers: …", "; nagłówki podaje się z nazwą: headers: …") } else { "" };
            self.err(&f.path, line, t!("{}.{} takes {}, but it gets {}{}", "{}.{} bierze {}, a dostaje {}{}", cap, name, arguments(n), args.len(), hint));
        }
        let (mut pos, mut given) = (params.iter(), vec![]);
        for a in args.into_iter().take(n) {
            let p = a.name.as_deref().or_else(|| pos.next().copied()).unwrap_or("");
            if !params.contains(&p) || given.contains(&p) {
                let what = if given.contains(&p) { tr("gets twice", "dostaje dwa razy") } else { tr("has no parameter", "nie ma parametru") };
                self.err(&f.path, line, t!("{}.{} {} {}; parameters: {}", "{}.{} {} {}; parametry: {}", cap, name, what, p, params.join(", ")));
                continue;
            }
            given.push(p);
            let want = match p {
                "key" | "value" => {
                    self.no_lambda(&format!("{}.{}", cap, name), &a.value, line, sc, f);
                    continue;
                }
                "work" => {
                    self.only_lambda(&format!("{}.{}", cap, name), &a.value, line, sc, f);
                    continue;
                }
                "bytes" => "Bytes",
                "code" | "width" | "ms" => "Int",
                "pixels" | "samples" => "List",
                _ => "String",
            };
            if self.unhandled(&a.value, None, &format!("{}.{}", cap, name), line, sc, f) {
                continue;
            }
            if let Some(have) = self.kind(&a.value, sc).filter(|h| h != want) {
                self.err(&f.path, line, t!("{}.{} takes {}, but it gets {}", "{}.{} bierze {}, a dostaje {}", cap, name, want, have));
            }
        }
        if headers.len() > 1 {
            self.err(&f.path, line, t!("{}.{} {} {}; parameters: {}", "{}.{} {} {}; parametry: {}", cap, name, tr("gets twice", "dostaje dwa razy"), "headers", params.join(", ")));
        }
        for a in headers {
            self.sent_headers(name, &a.value, line, sc, f);
        }
    }

    fn bind(&mut self, n: &str, line: usize, sc: &mut Scopes, f: &SourceFile, ty: Option<TypeExpr>) {
        if sc.find(n).is_some() {
            self.err(&f.path, line, t!("{} is already defined; names do not shadow each other", "{} jest już zdefiniowane; nazwy się nie przesłaniają", n));
        }
        sc.declare(n, false, line, ty);
    }

    // Wzorzec dostaje typ podmiotu: `x` cały, `[a, b]` element listy, `Wariant v` sam wariant.
    fn pat(&mut self, p: &Pat, ty: Option<TypeExpr>, line: usize, sc: &mut Scopes, f: &SourceFile) {
        match p {
            Pat::Wild | Pat::Str(_) => {}
            Pat::Bind(n) => self.bind(n, line, sc, f, ty),
            Pat::List(ps) => {
                let el = ty.and_then(|t| self.elem(&t));
                for p in ps {
                    self.pat(p, el.clone(), line, sc, f);
                }
            }
            Pat::Name { name, bind } => {
                if !self.env.variants.contains_key(name) && !self.env.is_type(name) {
                    let hint = self.dir_hint(name);
                    self.err(&f.path, line, t!("unknown variant or type {}{}", "nieznany wariant albo typ {}{}", name, hint));
                }
                if let Some(b) = bind {
                    // `List xs` i `Map m` biorą typ elementów z typu podmiotu.
                    let full = ty.map(|t| self.flat(&t)).unwrap_or_default();
                    let full = full.into_iter().find(|t| matches!(t, TypeExpr::Name { name: n, args, .. } if n == name && !args.is_empty()));
                    self.bind(b, line, sc, f, Some(full.unwrap_or_else(|| named(name))));
                }
            }
        }
    }

    // Typ nowej zmiennej lokalnej. Uprawnienia idą dalej tylko przez nazwę parametru, więc zmienna
    // z przypisanym uprawnieniem nie dostaje jego typu.
    fn local_ty(&self, e: &Expr, sc: &mut Scopes) -> Option<TypeExpr> {
        self.ty(e, sc).filter(|t| !is_cap(t))
    }

    // `x = wartość` dla var: typ nie może się zmienić. Int i Money się mieszają, a zmienna z Int, do
    // której trafia Money, ma odtąd typ Money. Tak samo elementy listy i słownika; `[]` i empty_map()
    // dostają typ z pierwszej wartości, w której jest znany.
    #[allow(clippy::too_many_arguments)]
    fn reassign(&mut self, n: &str, old: Option<TypeExpr>, new: Option<TypeExpr>, e: &Expr, line: usize, sc: &mut Scopes, f: &SourceFile) {
        let (Some(old), Some(new)) = (old, new) else { return };
        let (Some(a), Some(b)) = (self.base(&old, 0), self.base(&new, 0)) else { return };
        if self.blend(&old, &new) {
            // Zmienna z Int dzieliłaby dalej całkowicie.
            let hint = self.to_real(&old, e, sc);
            self.err(
                &f.path,
                line,
                t!("{} has type {}, but it gets {}{}", "{} ma typ {}, a dostaje {}{}", n, self.shown(&old), self.shown(&new), hint),
            );
            return;
        }
        if a == b && (self.open(&old) || self.open(&new)) {
            return;
        }
        let upgrade = match (self.clash(&old, &new), self.clash(&new, &old)) {
            (Some(_), None) => true,
            (Some((a, b)), Some(_)) => {
                self.err(&f.path, line, t!("{} has type {}, but it gets {}{}", "{} ma typ {}, a dostaje {}{}", n, old, self.shown(&new), mixed(&a, &b)));
                false
            }
            (None, _) => self.vague(&old) && !self.vague(&new),
        };
        if upgrade {
            let init = sc.find(n).and_then(|v| v.init.clone());
            if let Some((at, int)) = init.filter(|_| self.blend(&new, &old)) {
                if self.money.is_some() {
                    self.grown.insert(at, new.clone());
                } else if let Some(int) = int {
                    let m = t!("{} has type {}, but it gets {}; start with {}", "{} ma typ {}, a dostaje {}; zacznij od {}", n, self.shown(&old), self.shown(&new), self.convert(&new, &int));
                    self.err(&f.path, line, m);
                }
            }
            if let Some(v) = sc.find(n) {
                v.ty = Some(new);
            }
        }
    }

    // Typ zgadnięty z wartości: bez warunków, a wariant to cała unia, w której go zapisano.
    fn loose(&self, t: TypeExpr) -> TypeExpr {
        let TypeExpr::Name { name, .. } = &t else { return t };
        if self.env.variants.get(name).is_some_and(|v| v.line != 0) {
            return self.env.owner(name).map_or(t.clone(), |n| named(n));
        }
        self.base(&t, 0).filter(|b| b != "List" && b != "Map").map_or(t, |b| named(&b))
    }

    // Wspólny typ dwóch zgadniętych: szerszy z nich, a gdy żaden nie obejmuje drugiego, unia.
    fn grow(&self, a: TypeExpr, b: TypeExpr) -> TypeExpr {
        if self.clash(&a, &b).is_none() {
            return a;
        }
        if self.clash(&b, &a).is_none() {
            return b;
        }
        TypeExpr::Union(a.alts().iter().chain(b.alts().iter()).map(|t| (*t).clone()).collect())
    }

    // Wspólny typ elementów listy zapisanej w kodzie. Bywa długa, a typów jest w niej kilka: każdy raz.
    fn joined(&self, xs: &[Expr], sc: &mut Scopes) -> Option<TypeExpr> {
        let mut ts = self.types(xs, sc).into_iter().map(|(t, _)| t);
        if xs.len() == 1 {
            ts.next()
        } else {
            ts.map(|t| self.loose(t)).reduce(|a, b| self.grow(a, b))
        }
    }

    // Typy wyrażeń, każdy raz, z pierwszym wyrażeniem, które taki ma.
    fn types<'e>(&self, xs: impl IntoIterator<Item = &'e Expr>, sc: &mut Scopes) -> Vec<(TypeExpr, &'e Expr)> {
        let mut seen = HashSet::new();
        xs.into_iter()
            .filter_map(|x| Some((self.ty(x, sc)?, x)))
            .filter(|(t, _)| seen.insert(t.to_string()))
            .collect()
    }

    // Liczby w typie, także głębiej w listach i słownikach: droga do nich, czy bywają Int i czy Float albo Money.
    fn nums(&self, t: &TypeExpr) -> (String, bool, bool) {
        let (mut t, mut path) = (t.clone(), String::new());
        while path.len() < 20 {
            let (k, x) = match (self.elem(&t), self.entry(&t)) {
                (Some(x), _) => ('L', x),
                (_, Some((_, v))) => ('M', v),
                _ => break,
            };
            path.push(k);
            t = x;
        }
        let ts = self.flat(&t);
        let has = |n: &str| ts.iter().any(|t| self.base(t, 0).as_deref() == Some(n));
        (path, has("Int"), has("Float") || has("Money"))
    }

    // Czy w miejscu, w którym typ real ma same Float albo Money, typ int ma same Int. Taka liczba zostaje
    // Int, więc dalej dzieli całkowicie, choć typ obiecuje ułamki.
    fn blend(&self, real: &TypeExpr, int: &TypeExpr) -> bool {
        let (a, b) = (self.nums(real), self.nums(int));
        a.0 == b.0 && (a.1, a.2) == (false, true) && (b.1, b.2) == (true, false)
    }

    // Elementy listy albo strony `+`, w których Int stoi obok Float albo Money. W przebiegu money_literals literały
    // nie mają jeszcze typu.
    fn mix(&mut self, e: &Expr, what: &str, xs: &[&Expr], sc: &mut Scopes, f: &SourceFile) {
        if self.money.is_some() {
            return;
        }
        let ts = self.types(xs.iter().copied(), sc);
        let pair = ts.iter().find_map(|(a, x)| ts.iter().find(|(b, _)| self.blend(b, a)).map(|(b, _)| (a, b, *x)));
        if let Some((int, real, x)) = pair {
            let m = t!("{} mixes {} and {}{}", "{} łączy {} i {}{}", what, self.shown(int), self.shown(real), self.to_real(real, x, sc));
            self.mixes.push((at_expr(e), Diag::new(&f.path, e.line, m)));
        }
    }

    // Podpowiedź przy Int w miejscu na typ real: e ma typ z Int. Gdy widać, która to liczba, jest w podpowiedzi.
    fn to_real(&self, real: &TypeExpr, e: &Expr, sc: &mut Scopes) -> String {
        match self.int_in(e, sc) {
            Some(x) => t!("; write {}", "; napisz {}", self.convert(real, &x.to_string())),
            None => t!("; {} converts an Int, and a constant is written with a point, e.g. 3.0", "; Int zamienia {}, a stałą zapisuje się z kropką, np. 3.0", self.convert(real, "n")),
        }
    }

    fn convert(&self, real: &TypeExpr, int: &str) -> String {
        if self.has_money(real) {
            format!("to_money({}, 2)", int)
        } else {
            format!("to_float({})", int)
        }
    }

    fn has_money(&self, t: &TypeExpr) -> bool {
        let inner = self.elem(t).or_else(|| self.entry(t).map(|e| e.1));
        inner.map_or_else(|| self.flat(t).iter().any(|t| self.base(t, 0).as_deref() == Some("Money")), |t| self.has_money(&t))
    }

    fn int_in<'e>(&self, e: &'e Expr, sc: &mut Scopes) -> Option<&'e Expr> {
        match &e.kind {
            ExprKind::List(xs) => xs.iter().find_map(|x| self.int_in(x, sc)),
            _ => self.kind(e, sc).filter(|k| k == "Int").map(|_| e),
        }
    }

    // Warianty i rekordy bywają częścią większej unii, której zgadnięty typ jeszcze nie widzi.
    fn open(&self, t: &TypeExpr) -> bool {
        self.flat(t).iter().any(|t| match t {
            TypeExpr::Name { name, args, .. } => self.env.variants.contains_key(name) || self.record(name).is_some() || args.iter().any(|a| self.open(a)),
            TypeExpr::Union(_) => true,
        })
    }

    // Lista bez znanego elementu albo słownik bez znanych typów: `[]`, empty_map().
    fn vague(&self, t: &TypeExpr) -> bool {
        match self.base(t, 0).as_deref() {
            Some("List") => self.elem(t).is_none_or(|e| self.vague(&e)),
            Some("Map") => self.entry(t).is_none_or(|(_, v)| self.vague(&v)),
            _ => false,
        }
    }

    // Pierwsza niezgodność podstaw typów (oczekiwana, dostana), także w elementach list i słowników.
    // None, gdy have pasuje do want albo któregoś z typów nie widać.
    fn clash(&self, want: &TypeExpr, have: &TypeExpr) -> Option<(String, String)> {
        let (ws, hs) = (self.flat(want), self.flat(have));
        let name = |t: &TypeExpr| match t {
            TypeExpr::Name { name, .. } if self.env.variants.contains_key(name) => Some(name.clone()),
            t => self.base(t, 0),
        };
        let mut first = None;
        for h in &hs {
            let hn = name(h)?;
            for w in &ws {
                let wn = name(w)?;
                let inner = match wn.as_str() {
                    _ if !fits(&wn, &hn) => Some((wn, hn.clone())),
                    "List" => self.elem(w).zip(self.elem(h)).and_then(|(w, h)| self.clash(&w, &h)),
                    "Map" => self.entry(w).zip(self.entry(h)).and_then(|(w, h)| self.clash(&w.0, &h.0).or_else(|| self.clash(&w.1, &h.1))),
                    _ => None,
                };
                // Gdy pasuje choć jedna możliwość, resztą zajmują się unhandled, try i match.
                inner.as_ref()?;
                first = first.or(inner);
            }
        }
        first
    }

    // Typ w komunikacie: podstawa, a przy liście i słowniku także elementy.
    fn shown(&self, t: &TypeExpr) -> String {
        match self.base(t, 0) {
            Some(b) if b != "List" && b != "Map" => b,
            _ => t.to_string(),
        }
    }

    // return w funkcji: wartość o znanym typie musi pasować do którejś możliwości wyniku.
    fn ret_fits(&mut self, e: &Expr, line: usize, sc: &mut Scopes, f: &SourceFile, d: &FnDecl) {
        let Some(ret) = d.ret.as_ref().filter(|_| self.lam == 0) else { return };
        if self.unhandled(e, Some(ret), "return", line, sc, f) {
            return;
        }
        if let Some((have, hint)) = self.misfit(ret, e, sc) {
            self.err(&f.path, line, t!("{} returns {}, but return gives {}{}", "{} zwraca {}, a return daje {}{}", d.name, ret, have, hint));
        }
    }

    // Typ wyrażenia, które nie pasuje do want, i podpowiedź.
    fn misfit(&self, want: &TypeExpr, e: &Expr, sc: &mut Scopes) -> Option<(String, &'static str)> {
        let have = self.ty(e, sc)?;
        let (a, b) = self.clash(want, &have)?;
        Some((self.shown(&have), mixed(&a, &b)))
    }

    // Dowód ma sens tylko dla kodu, który się wykona, więc linia proof przechodzi to samo co ciało funkcji.
    fn proofs(&mut self, d: &'a FnDecl, f: &SourceFile) {
        for c in d.properties.iter().filter(|c| c.proof) {
            self.expr(&c.expr, &mut scope(&d.params), f, &no_fn());
            self.want_bool(&c.expr, tr("the proof", "twierdzenie"), c.line, &mut scope(&d.params), f);
        }
    }

    fn want_bool(&mut self, e: &Expr, what: &str, line: usize, sc: &mut Scopes, f: &SourceFile) {
        if let Some(k) = self.kind(e, sc).filter(|k| k != "Bool") {
            self.err(&f.path, line, t!("{} must be Bool, but it is {}", "{} musi być Bool, a jest {}", what, k));
        }
    }

    // match po wyniku funkcji albo zmiennej o znanym typie: każdy liść typu musi mieć gałąź (albo `_`).
    fn exhaustive(&mut self, subjects: &[Expr], arms: &[Arm], line: usize, sc: &mut Scopes, f: &SourceFile) {
        if arms.iter().any(|a| a.pats.iter().all(|p| matches!(p, Pat::Wild | Pat::Bind(_)))) {
            return;
        }
        for (k, subj) in subjects.iter().enumerate() {
            let Some(ty) = self.ty(subj, sc) else { continue };
            let leaves = self.env.leaves(&ty);
            // Wartości jednego typu prostego gałęzie dzielą warunkami i stałymi, a tego się tu nie liczy.
            let plain = |l: &str| self.base(&named(l), 0).filter(|b| PRIMS.contains(&b.as_str()) || b == "List" || b == "Map");
            if leaves.len() == 1 && plain(&leaves[0]).is_some() {
                continue;
            }
            let mut covered: HashSet<String> = HashSet::new();
            let mut bases: HashSet<String> = HashSet::new();
            for a in arms {
                match a.pats.get(k) {
                    Some(Pat::Wild) | Some(Pat::Bind(_)) => return,
                    Some(Pat::Name { name, .. }) => {
                        covered.insert(name.clone());
                        covered.extend(self.env.leaves(&named(name)));
                        bases.extend(plain(name));
                    }
                    Some(Pat::List(_)) => _ = bases.insert("List".into()),
                    Some(Pat::Str(_)) => _ = bases.insert("String".into()),
                    _ => {}
                }
            }
            let hit = |l: &String| covered.contains(l) || plain(l).is_some_and(|b| covered.contains(&b) || (b == *l && bases.contains(&b)));
            if subjects.len() > 1 {
                continue;
            }
            let missing: Vec<&String> = leaves.iter().filter(|l| !hit(l)).collect();
            if !missing.is_empty() {
                let m: Vec<&str> = missing.iter().map(|s| s.as_str()).collect();
                self.err(&f.path, line, t!("match does not handle: {} (add branches or `_`)", "match nie obsługuje: {} (dodaj gałęzie albo `_`)", m.join(", ")));
            }
        }
    }

    // Typ wyrażenia, gdy da się go ustalić bez pełnej inferencji: stałe, zmienne (parametry i lokalne),
    // pola, wywołania, konstruktory, operatory, `as`, `with`, `try` i metody list. W innych razach None.
    fn ty(&self, e: &Expr, sc: &mut Scopes) -> Option<TypeExpr> {
        let n = |s: &str| Some(named(s));
        match &e.kind {
            ExprKind::Int(_) => n(match &self.money {
                Some(m) if m.int_float.contains(&at_expr(e)) => "Float",
                Some(m) if m.int_money.contains(&at_expr(e)) => "Money",
                _ => "Int",
            }),
            ExprKind::Dec(_) => n(match &self.money {
                Some(m) if !m.money.contains(&at_expr(e)) => "Float",
                _ => "Money",
            }),
            ExprKind::Float(_) => n("Float"),
            ExprKind::Str(_) => n("String"),
            ExprKind::Bool(_) | ExprKind::Not(_) | ExprKind::Is { .. } => n("Bool"),
            ExprKind::Html(_) => n("Html"),
            ExprKind::List(xs) => Some(list_of(self.joined(xs, sc))),
            ExprKind::Ident(x) => match sc.find(x) {
                Some(v) => v.ty.clone(),
                None if self.env.variants.contains_key(x) => n(x),
                None => None,
            },
            ExprKind::Field { obj, name } => {
                let t = self.ty(obj, sc)?;
                self.field_ty(&t, name)
            }
            ExprKind::Call { name, args } => {
                if let Some(i) = self.env.fns.get(name) {
                    return i.decl().ret.clone();
                }
                if self.env.record_fields(name).is_some() || self.env.variants.contains_key(name) {
                    return n(name);
                }
                let arg = |k: usize, sc: &mut Scopes| args.get(k).and_then(|a| self.ty(&a.value, sc));
                match name.as_str() {
                    RUN_MAIN => n("ProgramResult"),
                    "len" | "floor" | "bit_and" | "bit_or" | "bit_xor" | "shift_left" | "shift_right" => n("Int"),
                    "to_float" | "sqrt" => n("Float"),
                    "to_money" => n("Money"),
                    "round" | "abs" => arg(0, sc).and_then(|t| self.base(&t, 0)).filter(|k| is_num(k)).map(|k| named(&k)),
                    "min" | "max" => {
                        let (a, b) = (arg(0, sc)?, arg(1, sc)?);
                        number(&self.base(&a, 0)?, &self.base(&b, 0)?).and_then(n)
                    }
                    "sum" => {
                        let el = arg(0, sc).and_then(|t| self.elem(&t))?;
                        self.base(&el, 0).filter(|k| is_num(k)).map(|k| named(&k))
                    }
                    "bytes" | "to_bytes" | "slice" | "sha256" => n("Bytes"),
                    "empty_map" => n("Map"),
                    "drop_key" => arg(0, sc),
                    "has_key" => n("Bool"),
                    "get" => {
                        let (_, v) = arg(0, sc).and_then(|t| self.entry(&t))?;
                        Some(match v {
                            TypeExpr::Union(mut a) => {
                                a.push(named("NoKey"));
                                TypeExpr::Union(a)
                            }
                            v => TypeExpr::Union(vec![v, named("NoKey")]),
                        })
                    }
                    "put" => {
                        let m = arg(0, sc)?;
                        // Słownik z empty_map() bierze typ z wpisów, a słownik z sygnatury już go ma.
                        let (k, v) = match (self.entry(&m), &m) {
                            (Some(_), TypeExpr::Name { line: 1.., .. }) => return Some(m),
                            (Some((k, v)), _) => (self.grow(k, self.loose(arg(1, sc)?)), self.grow(v, self.loose(arg(2, sc)?))),
                            (None, _) => (self.loose(arg(1, sc)?), self.loose(arg(2, sc)?)),
                        };
                        Some(map_of(k, v))
                    }
                    "replace_at" => {
                        let l = arg(0, sc)?;
                        // Typ zgadnięty z literału rośnie z nowym elementem, a typ z sygnatury zostaje.
                        match (&l, self.elem(&l)) {
                            (TypeExpr::Name { line: 0, .. }, Some(t)) => Some(list_of(Some(self.grow(t, self.loose(arg(2, sc)?))))),
                            _ => Some(l),
                        }
                    }
                    "keys" => Some(list_of(arg(0, sc).and_then(|t| self.entry(&t)).map(|e| e.0))),
                    "values" => Some(list_of(arg(0, sc).and_then(|t| self.entry(&t)).map(|e| e.1))),
                    "group_by" => {
                        let l = arg(0, sc)?;
                        let k = self.lambda_ty(args.get(1).map(|a| &a.value), self.elem(&l), sc);
                        Some(k.map_or(named("Map"), |k| map_of(k, l)))
                    }
                    "password_hash" | "to_hex" | "to_string" | "to_json" | "trim" | "lower" | "upper" | "remove" | "drop_prefix" | "pad_left" | "join" | "char" => n("String"),
                    "starts_with" | "contains" | "matches" | "only_digits" | "nip_checksum_ok" | "valid_email" | "password_matches" => n("Bool"),
                    "segments" | "split" | "chars" => Some(list_of(n("String"))),
                    "at" => match arg(0, sc)? {
                        t if self.base(&t, 0).as_deref() == Some("Bytes") => n("Int"),
                        t => self.elem(&t),
                    },
                    "distinct" | "sort_by" => arg(0, sc),
                    // Funkcja z błędem w wyniku, np. parse_int.
                    _ => BUILTIN_TRY
                        .iter()
                        .find(|(n, ..)| n == name)
                        .map(|(_, t, e)| TypeExpr::Union(vec![named_or_list(t), named(e)])),
                }
            }
            ExprKind::Method { obj, name, args, targs } => {
                let t = self.ty(obj, sc)?;
                let b = match self.cap(&t) {
                    Some(c) => c,
                    None => self.base(&t, 0)?,
                };
                match (b.as_str(), name.as_str()) {
                    ("List", "filter" | "reverse") => Some(t),
                    ("List", "map") => {
                        let r = self.lambda_ty(args.first().map(|a| &a.value), self.elem(&t), sc);
                        Some(list_of(r))
                    }
                    ("Threads", "map") => {
                        let el = args.first().and_then(|a| self.ty(&a.value, sc)).and_then(|t| self.elem(&t));
                        Some(list_of(self.lambda_ty(args.get(1).map(|a| &a.value), el, sc)))
                    }
                    ("Clock", "now") => n("DateTime"),
                    ("Clock", "today") => n("Date"),
                    ("Random", "int") => n("Int"),
                    ("Random", "choice") => args.first().and_then(|a| self.ty(&a.value, sc)).and_then(|t| self.elem(&t)),
                    ("Db" | "DbRead", "get") => Some(TypeExpr::Union(vec![targs.first()?.clone(), named("NoRow")])),
                    ("Db" | "DbRead", "all") => Some(list_of(Some(targs.first()?.clone()))),
                    (c, m) => {
                        let ret = IO_METHODS.iter().find(|x| x.0 == c && x.1 == m)?.3;
                        let one = |s: &&str| named_or_list(s);
                        match ret {
                            [] => None,
                            [t] => Some(one(t)),
                            ts => Some(TypeExpr::Union(ts.iter().map(one).collect())),
                        }
                    }
                }
            }
            ExprKind::Bin { op, l, r } => match *op {
                "==" | "!=" | "<" | ">" | "<=" | ">=" | "&&" | "||" => n("Bool"),
                _ => {
                    let (lt, rt) = (self.ty(l, sc)?, self.ty(r, sc)?);
                    let (a, b) = (self.base(&lt, 0)?, self.base(&rt, 0)?);
                    match (a.as_str(), b.as_str()) {
                        (a, b) if is_num(a) && is_num(b) => number(a, b).and_then(n),
                        ("String", "String") if *op == "+" => n("String"),
                        ("Bytes", "Bytes") if *op == "+" => n("Bytes"),
                        ("List", "List") if *op == "+" => Some(if self.elem(&lt).is_none() || self.blend(&rt, &lt) { rt } else { lt }),
                        _ => None,
                    }
                }
            },
            ExprKind::Neg(x) => self.ty(x, sc),
            ExprKind::As { ty, .. } => Some(ty.clone()),
            ExprKind::With { e: x, .. } => self.ty(x, sc),
            // `try f(...)` daje pierwszy wariant wyniku: resztę, czyli błędy, zabiera try.
            ExprKind::Try(x) => match self.ty(x, sc)? {
                TypeExpr::Union(mut v) => {
                    // Wartość w słowniku też może być unią, więc z wyniku get znika tylko NoKey.
                    let get = matches!(&x.kind, ExprKind::Call { name, .. } if name == "get" && !self.env.fns.contains_key(name));
                    v.truncate(if get { v.len() - 1 } else { 1 });
                    if v.len() == 1 { v.pop() } else { Some(TypeExpr::Union(v)) }
                }
                t => Some(t),
            },
            // `try` zamiast wyniku lambdy jest już błędem, więc drugiego o tej samej lambdzie nie ma.
            ExprKind::Lambda { body: LambdaBody::Expr(x), .. } if matches!(x.kind, ExprKind::Try(_)) => None,
            ExprKind::Lambda { .. } => Some(named(LAMBDA)),
        }
    }

    // Typ wyniku lambdy `x => wyrażenie` dla elementu typu el; blok i nieznane typy dają None.
    fn lambda_ty(&self, l: Option<&Expr>, el: Option<TypeExpr>, sc: &mut Scopes) -> Option<TypeExpr> {
        let Some(ExprKind::Lambda { param, body: LambdaBody::Expr(x) }) = l.map(|e| &e.kind) else { return None };
        sc.push();
        sc.declare(param, false, 0, el);
        let r = self.ty(x, sc);
        sc.s.pop();
        r
    }

    // ---------- literały z kropką ----------

    // Alternatywy typu za aliasami i zawężeniami: typ prosty, List, Map, rekord albo wariant.
    fn flat(&self, t: &TypeExpr) -> Vec<TypeExpr> {
        fn go(env: &Env, t: &TypeExpr, depth: usize, out: &mut Vec<TypeExpr>) {
            match t {
                TypeExpr::Union(v) => v.iter().for_each(|t| go(env, t, depth, out)),
                TypeExpr::Name { name, .. } => match env.types.get(name) {
                    Some((TypeDecl { body: TypeBody::Rhs(ts), .. }, _)) if depth < 20 => ts.iter().for_each(|t| go(env, t, depth + 1, out)),
                    _ => match BUILTIN_UNIONS.iter().find(|(n, _)| n == name) {
                        Some((_, vs)) => out.extend(vs.iter().map(|v| named(v))),
                        None => out.push(t.clone()),
                    },
                },
            }
        }
        let mut out = vec![];
        go(self.env, t, 0, &mut out);
        out
    }

    // W zwykłym przebiegu want ma co robić tylko wtedy, gdy jest co zdjąć z mixes.
    fn idle(&self) -> bool {
        self.money.is_none() && self.mixes.is_empty()
    }

    // Miejsce, w którym stoi e, ma typ t. Literał z kropką staje się kwotą, gdy t dopuszcza Money,
    // a nie dopuszcza Float (przebieg money_literals). Miejsce na Int i Float przyjmuje je razem.
    fn want(&mut self, e: &Expr, t: &TypeExpr, sc: &mut Scopes) {
        if self.idle() {
            return;
        }
        let ts = self.flat(t);
        if !self.mixes.is_empty() && ts.iter().any(|t| matches!(self.nums(t), (_, true, true))) {
            self.mixes.retain(|(at, _)| *at != at_expr(e));
        }
        let has = |n: &str| ts.iter().any(|t| matches!(t, TypeExpr::Name { name, .. } if name == n));
        // Tekst, data ani Int nie zmieniają typu żadnego literału.
        if !has("Money") && !has("Float") && ts.iter().all(|t| matches!(t, TypeExpr::Name { args, .. } if args.is_empty())) {
            return;
        }
        let args = |n: &str, k: usize| -> Vec<TypeExpr> {
            ts.iter()
                .filter_map(|t| match t {
                    TypeExpr::Name { name, args, .. } if name == n => args.get(k).cloned(),
                    _ => None,
                })
                .collect()
        };
        match &e.kind {
            ExprKind::Int(_) | ExprKind::Dec(_) if self.money.as_ref().is_some_and(|m| m.kept.contains(&at_expr(e))) => {}
            ExprKind::Dec(_) if has("Money") && !has("Float") => _ = self.money.as_mut().map(|m| m.money.insert(at_expr(e))),
            // `as Float or 1`, `x = 1` dla zmiennej Float albo Money: bez tego dalsze `/ 2` dzieliłoby całkowicie.
            ExprKind::Int(_) if has("Float") && !has("Int") && !has("Money") => _ = self.money.as_mut().map(|m| m.int_float.insert(at_expr(e))),
            ExprKind::Int(_) if has("Money") && !has("Int") && !has("Float") => _ = self.money.as_mut().map(|m| m.int_money.insert(at_expr(e))),
            ExprKind::Neg(x) => self.want(x, t, sc),
            ExprKind::Bin { op, l, r } if matches!(*op, "+" | "-" | "*" | "/") => self.want_sides(e, l, r, t, sc),
            ExprKind::List(xs) => {
                for el in args("List", 0) {
                    for x in xs {
                        self.want(x, &el, sc);
                        self.keep(x, &el);
                    }
                }
            }
            ExprKind::Call { name, args: a } if !self.env.fns.contains_key(name) => match (name.as_str(), a.as_slice()) {
                ("round", [x, _]) | ("abs", [x]) | ("distinct", [x]) | ("sort_by", [x, _]) | ("drop_key", [x, _]) => self.want(&x.value, t, sc),
                ("min" | "max", [a, b]) => self.want_sides(e, &a.value, &b.value, t, sc),
                ("sum", [x]) | ("at", [x, _]) => {
                    let item = std::mem::replace(&mut self.item, true);
                    self.want(&x.value, &list_of(Some(t.clone())), sc);
                    self.item = item;
                }
                ("put", [m, _, v]) => {
                    self.want(&m.value, t, sc);
                    for x in args("Map", 1) {
                        self.want(&v.value, &x, sc);
                        self.keep(&v.value, &x);
                    }
                }
                ("replace_at", [l, _, v]) => {
                    self.want(&l.value, t, sc);
                    for x in args("List", 0) {
                        self.want(&v.value, &x, sc);
                        self.keep(&v.value, &x);
                    }
                }
                _ => {}
            },
            ExprKind::Method { obj, name, args: a, .. } => match name.as_str() {
                "filter" | "reverse" => self.want(obj, t, sc),
                "map" => {
                    for el in args("List", 0) {
                        if let Some(ExprKind::Lambda { body, .. }) = a.last().map(|a| &a.value.kind) {
                            match body {
                                LambdaBody::Expr(x) => self.want(x, &el, sc),
                                LambdaBody::Block(b) => self.want_returns(b, &el, sc),
                            }
                        }
                    }
                }
                _ => {}
            },
            ExprKind::As { alt, .. } => {
                if let Some(Alt::Value(v)) = alt.as_deref() {
                    self.want(v, t, sc);
                }
            }
            _ => {}
        }
    }

    // Działanie na dwóch liczbach stoi w miejscu na typ t: mają go obie strony.
    fn want_sides(&mut self, e: &Expr, l: &Expr, r: &Expr, t: &TypeExpr, sc: &mut Scopes) {
        // `to_float(x) * 0.5` w miejscu na Money to błąd typu, a nie kwota.
        let float = |x: &Expr, sc: &mut Scopes| !literal(x) && self.kind(x, sc).as_deref() == Some("Float");
        // W `a + b + c + …` każde działanie podaje typ całej lewej stronie: drugi raz nic to nie zmieni.
        let at = (at_expr(e), t.to_string());
        if !self.wanted.contains(&at) && !float(l, sc) && !float(r, sc) {
            self.wanted.insert(at);
            self.want(l, t, sc);
            self.want(r, t, sc);
        }
    }

    // e to element listy albo wartość słownika, a t to typ elementu z miejsca tej listy. Gdy t przyjmuje
    // i taki literał, i kwotę albo Float, literał zostaje sobą: `[1, price]` w List<Int | Money> zaczyna się
    // od Int. Wcześniej mógł dostać typ sąsiada (want_same), bo miejsca listy jeszcze nie było widać.
    // W `at([3, price], 0) / n` lista nie ma swojego typu, więc 3 to kwota i dzielenie nie ucina groszy.
    fn keep(&mut self, e: &Expr, t: &TypeExpr) {
        if self.item {
            return;
        }
        match &e.kind {
            ExprKind::Neg(x) => self.keep(x, t),
            ExprKind::Bin { l, r, .. } if literal(e) => {
                self.keep(l, t);
                self.keep(r, t);
            }
            ExprKind::Int(_) | ExprKind::Dec(_) => {
                let ts = self.flat(t);
                let has = |n: &str| ts.iter().any(|t| matches!(t, TypeExpr::Name { name, .. } if name == n));
                let both = match e.kind {
                    ExprKind::Int(_) => has("Int") && (has("Float") || has("Money")),
                    _ => has("Float") && has("Money"),
                };
                if let (true, Some(found)) = (both, self.money.as_mut()) {
                    let at = at_expr(e);
                    found.int_float.remove(&at);
                    found.int_money.remove(&at);
                    found.money.remove(&at);
                    found.kept.insert(at);
                }
            }
            _ => {}
        }
    }

    fn want_returns(&mut self, b: &[Stmt], t: &TypeExpr, sc: &mut Scopes) {
        for s in b {
            match s {
                Stmt::Return { expr: Some(e), .. } => self.want(e, t, sc),
                Stmt::If { then, els, .. } => {
                    self.want_returns(then, t, sc);
                    self.want_returns(els.as_deref().unwrap_or(&[]), t, sc);
                }
                Stmt::For { body, .. } | Stmt::While { body, .. } => self.want_returns(body, t, sc),
                Stmt::Match { arms, .. } => arms.iter().for_each(|a| self.want_returns(&a.body, t, sc)),
                _ => {}
            }
        }
    }

    fn want_ret(&mut self, e: &Expr, sc: &mut Scopes, d: &FnDecl) {
        if let (0, Some(r)) = (self.lam, &d.ret) {
            self.want(e, r, sc);
        }
    }

    // Strony działania albo porównania i elementy listy: każda dostaje typ pozostałych.
    fn want_same(&mut self, xs: &[&Expr], sc: &mut Scopes) {
        if self.idle() {
            return;
        }
        let ts = self.types(xs.iter().copied().filter(|x| !literal(x)), sc);
        for x in xs {
            for (t, _) in &ts {
                self.want(x, t, sc);
            }
        }
    }

    fn decl_conds(&mut self, t: &'a TypeDecl, sc: &mut Scopes, f: &SourceFile) {
        match &t.body {
            TypeBody::Rhs(ts) => ts.iter().for_each(|t| self.conds(t, sc, f, &no_fn())),
            TypeBody::Record(fs) => self.field_conds(fs, sc, f, &no_fn()),
        }
    }

    // Warunki w typie: `Money(value > 0.5)`. value ma typ bez warunku.
    fn conds(&mut self, t: &'a TypeExpr, sc: &mut Scopes, f: &SourceFile, d: &FnDecl) {
        match t {
            TypeExpr::Union(v) => v.iter().for_each(|t| self.conds(t, sc, f, d)),
            TypeExpr::Name { name, args, cond, fields, line } => {
                args.iter().for_each(|t| self.conds(t, sc, f, d));
                if let Some(c) = cond {
                    let base = TypeExpr::Name { name: name.clone(), args: args.clone(), cond: None, fields: None, line: *line };
                    sc.push();
                    sc.declare(VALUE, false, *line, Some(base));
                    self.expr(c, sc, f, d);
                    self.want_bool(c, tr("the type condition", "warunek typu"), *line, sc, f);
                    // Bez sc.pop(): value nie jest zmienną z programu, więc jego nazwy nikt nie zmieni.
                    sc.s.pop();
                }
                if let Some(fs) = fields {
                    self.field_conds(fs, sc, f, d);
                }
            }
        }
    }

    fn field_conds(&mut self, fs: &'a [Field], sc: &mut Scopes, f: &SourceFile, d: &FnDecl) {
        sc.push();
        for x in fs {
            self.conds(&x.ty, sc, f, d);
            sc.declare(&x.name, false, x.line, Some(x.ty.clone()));
        }
        sc.pop();
    }

    // Typ pola rekordu, wbudowanego rekordu albo wariantu z danymi.
    fn field_ty(&self, t: &TypeExpr, name: &str) -> Option<TypeExpr> {
        if let Some(r) = self.base(t, 0) {
            if self.is_record(&r) {
                return self.record_field(&r, name);
            }
        }
        let TypeExpr::Name { name: v, .. } = t else { return None };
        let fs = self.env.variants.get(v)?.fields?;
        fs.iter().find(|x| x.name == name).map(|x| x.ty.clone())
    }

    // Pole w `x with name: wartość`, gdy x ma typ t. Gdy ma je kilka możliwości typu, wartość może pasować do
    // którejkolwiek: checker nie śledzi, co już sprawdziło `is`.
    fn with_field(&self, t: &TypeExpr, name: &str) -> Option<Place> {
        let mut owners: Vec<String> = vec![];
        let mut types: Vec<TypeExpr> = vec![];
        for x in self.flat(t) {
            let (TypeExpr::Name { name: owner, .. }, Some(ty)) = (&x, self.field_ty(&x, name)) else { continue };
            if !owners.contains(owner) {
                owners.push(owner.clone());
            }
            if types.iter().all(|t| t.to_string() != ty.to_string()) {
                types.push(ty);
            }
        }
        let owner = match (owners.as_slice(), t) {
            ([], _) => return None,
            ([one], _) => one,
            (_, TypeExpr::Name { name, .. }) => name,
            _ => &format!("({})", t),
        };
        let name = format!("{}.{}", owner, name);
        if types.len() == 1 {
            return Some(Place { name, ty: types.remove(0), literals: true });
        }
        let mut alts: Vec<TypeExpr> = vec![];
        for x in types.iter().flat_map(|t| t.alts()) {
            if alts.iter().all(|a| a.to_string() != x.to_string()) {
                alts.push(x.clone());
            }
        }
        let ty = TypeExpr::Union(alts);
        // `[1, 2]` zamienione na List<Float> nie pasowałoby już do wariantu, w którym pole ma typ List<Int>.
        let lists = self.flat(&ty).iter().filter(|x| self.inner_numbers(x)).count();
        Some(Place { name, ty, literals: lists < 2 })
    }

    // Lista albo słownik, w których są liczby, także głębiej.
    fn inner_numbers(&self, t: &TypeExpr) -> bool {
        let (path, int, real) = self.nums(t);
        !path.is_empty() && (int || real)
    }

    // Komunikat o polu, którego nie ma żadna z możliwości typu obj. Gdy ma je choć jedna, o resztę dba
    // program: checker nie śledzi, co już sprawdziło `is`. read: to odczyt `obj.name`, a nie `with`, więc
    // ktoś mógł chcieć wywołać funkcję.
    fn no_field(&self, obj: &Expr, name: &str, read: bool, sc: &mut Scopes) -> Option<String> {
        let t = self.ty(obj, sc)?;
        let mut all: Vec<String> = vec![];
        for x in self.flat(&t) {
            all.extend(self.fields_in(&x)?.into_iter().filter(|n| !all.contains(n)).collect::<Vec<_>>());
        }
        if all.iter().any(|n| n == name) {
            return None;
        }
        let kind = self.base(&t, 0).unwrap_or_default();
        let hint = if read && (builtin_fn(name).is_some() || self.env.fns.contains_key(name)) {
            t!("; it is a function: {}({})", "; to funkcja: {}({})", name, obj)
        } else if read && ["length", "size", "count"].contains(&name) && ["String", "List", "Map", "Bytes"].contains(&kind.as_str()) {
            t!("; len({}) gives the length", "; długość daje len({})", obj)
        } else if !all.is_empty() {
            t!("; it has: {}", "; dostępne: {}", all.join(", "))
        } else {
            String::new()
        };
        Some(t!("{} has no field {}{}", "{} nie ma pola {}{}", self.shown(&t), name, hint))
    }

    // Nazwy pól jednej możliwości z flat: rekordu, wariantu albo daty. None, gdy typ jest nieznany.
    fn fields_in(&self, t: &TypeExpr) -> Option<Vec<String>> {
        let TypeExpr::Name { name, .. } = t else { return None };
        let parts: &[&str] = match name.as_str() {
            "Date" => &["year", "month", "day"],
            "DateTime" => &["year", "month", "day", "hour", "minute", "second"],
            _ if PRIMS.contains(&name.as_str()) || name == "List" || name == "Map" || name == LAMBDA => &[],
            _ => {
                let of_variant = || self.env.variants.get(name).map(|v| v.fields.iter().flat_map(|fs| fs.iter().map(|x| x.name.clone())).collect());
                return self.env.record_fields(name).or_else(of_variant);
            }
        };
        Some(parts.iter().map(|x| x.to_string()).collect())
    }

    // Typ elementu listy, także za aliasem (`type Lines = List<Line>`); None, gdy nieznany.
    fn elem(&self, t: &TypeExpr) -> Option<TypeExpr> {
        self.generic(t, "List")?.into_iter().next()
    }

    // Typ klucza i wartości słownika; None, gdy nieznany, np. dla empty_map().
    fn entry(&self, t: &TypeExpr) -> Option<(TypeExpr, TypeExpr)> {
        let mut a = self.generic(t, "Map")?.into_iter();
        Some((a.next()?, a.next()?))
    }

    // Argumenty typu List albo Map, także za aliasem.
    fn generic(&self, t: &TypeExpr, want: &str) -> Option<Vec<TypeExpr>> {
        let mut t = t;
        for _ in 0..20 {
            let TypeExpr::Name { name, args, .. } = t else { return None };
            if name == want {
                return Some(args.clone());
            }
            match self.env.types.get(name) {
                Some((TypeDecl { body: TypeBody::Rhs(ts), .. }, _)) if ts.len() == 1 => t = &ts[0],
                _ => return None,
            }
        }
        None
    }

    fn expr(&mut self, e: &'a Expr, sc: &mut Scopes, f: &SourceFile, d: &FnDecl) {
        match &e.kind {
            ExprKind::Ident(n) => {
                if let Some(v) = sc.find(n) {
                    v.used = true;
                }
                if let Some(cap) = self.ty(e, sc).and_then(|t| self.cap(&t)) {
                    self.err(&f.path, e.line, t!("{} is a permission ({}): you can only call its method or pass it to a function as a parameter",
                        "{} to uprawnienie ({}): można tylko wywołać jego metodę albo przekazać je funkcji w parametrze", n, cap));
                }
            }
            ExprKind::Html(segs) => {
                let places = crate::html::places(segs);
                let mut k = 0;
                for s in segs {
                    if let HtmlSeg::Expr(x) = s {
                        self.expr(x, sc, f, d);
                        if places.as_ref().is_ok_and(|p| p[k] == crate::html::Spot::Tag) {
                            if let Some(t) = self.kind(x, sc).filter(|t| t != "Html" && t != "List") {
                                self.err(&f.path, x.line, t!("only Html with attributes can go in a tag, e.g. html\" checked\", not {}",
                                    "w tagu można wstawić tylko Html z atrybutami, np. html\" checked\", a jest {}", t));
                            }
                        } else {
                            self.no_lambda("html", x, x.line, sc, f);
                        }
                        k += 1;
                    }
                }
                if let Err((k, m)) = places {
                    let line = match segs.get(k) {
                        Some(HtmlSeg::Expr(x)) => x.line,
                        _ => e.line,
                    };
                    self.err(&f.path, line, m);
                }
            }
            ExprKind::List(xs) => {
                for x in xs {
                    self.expr(x, sc, f, d);
                }
                let xs: Vec<&Expr> = xs.iter().collect();
                self.want_same(&xs, sc);
                self.mix(e, tr("the list", "lista"), &xs, sc, f);
            }
            ExprKind::Call { name, args } => {
                // Lambda w sort_by(lista, x => ...) dostaje element listy.
                let el = match args.first() {
                    Some(a) if !self.env.fns.contains_key(name) => self.ty(&a.value, sc).and_then(|t| self.elem(&t)),
                    _ => None,
                };
                let ps = self.env.fns.get(name).map(|i| &i.decl().params);
                for (k, a) in args.iter().enumerate() {
                    if ps.and_then(|ps| param_of(ps, args, k)).is_some_and(|p| is_cap(&p.ty)) {
                        self.cap_or_expr(&a.value, sc, f, d);
                    } else {
                        self.lambda(name, &a.value, el.clone(), sc, f, d);
                    }
                }
                self.want_args(name, args, sc);
                self.constructor(name, args, e.line, f);
                if !self.env.fns.contains_key(name) {
                    for a in args {
                        let Some(n) = a.name.as_deref() else { continue };
                        if let Some(ty) = self.field_ty(&named(name), n) {
                            self.field_fits(&format!("{}.{}", name, n), &ty, &a.value, e.line, sc, f);
                        }
                    }
                }
                if let Some(info) = self.env.fns.get(name) {
                    self.cap_args(info.decl(), args, sc, e.line, f);
                    self.arg_types(info.decl(), args, sc, e.line, f);
                } else if name == RUN_MAIN {
                    // Nazwy argumentów sprawdza names.rs.
                    for a in args {
                        let Some((n, t)) = RUN_MAIN_ARGS.iter().find(|(n, _)| a.name.as_deref() == Some(*n)) else { continue };
                        let t = if *n == "args" { list_of(Some(named("String"))) } else { named(t) };
                        if let Some((have, hint)) = self.misfit(&t, &a.value, sc) {
                            self.err(&f.path, e.line, t!("run_main has a parameter {}: {}, but it gets {}{}", "run_main ma parametr {}: {}, a dostaje {}{}", n, t, have, hint));
                        }
                    }
                } else if let Some((n, _)) = builtin_fn(name) {
                    if args.iter().any(|a| a.name.is_some()) {
                        self.err(&f.path, e.line, t!("{} takes its arguments in order, without names", "{} bierze argumenty po kolei, bez nazw", name));
                    } else if args.len() != n {
                        self.err(&f.path, e.line, t!("{} takes {}, but it gets {}", "{} bierze {}, a dostaje {}", name, arguments(n), args.len()));
                    } else {
                        self.builtin_args(e, name, args, sc, f);
                    }
                }
            }
            ExprKind::Method { obj, name, targs, args } => {
                self.cap_or_expr(obj, sc, f, d);
                let ot = self.ty(obj, sc);
                // Parametr lambdy: Db w transaction, żądanie w serve, element listy w map i filter.
                let serve = name == "serve" && ot.as_ref().and_then(|t| self.cap(t)).as_deref() == Some("Server");
                let threads = name == "map" && ot.as_ref().and_then(|t| self.cap(t)).as_deref() == Some("Threads");
                let pt = match name.as_str() {
                    "map" if threads => args.first().and_then(|a| self.ty(&a.value, sc)).and_then(|t| self.elem(&t)),
                    "transaction" => Some(self.db_ty.clone()),
                    // Własny rekord Request zastępuje wbudowany HttpRequest.
                    "serve" if serve => Some(named(if self.record("Request").is_some() { "Request" } else { "HttpRequest" })),
                    "map" | "filter" => ot.as_ref().and_then(|t| self.elem(t)),
                    _ => None,
                };
                for a in args {
                    if serve && a.name.as_deref() == Some("background") {
                        if !matches!(&a.value.kind, ExprKind::Lambda { param, .. } if param.is_empty()) {
                            self.err(&f.path, e.line, tr("background takes a lambda without a parameter: () => …", "background bierze lambdę bez parametru: () => …"));
                        }
                        self.lambda("background", &a.value, None, sc, f, d);
                    } else {
                        self.lambda(name, &a.value, pt.clone(), sc, f, d);
                    }
                }
                if let (ExprKind::Ident(o), Some(TypeExpr::Name { name: t, .. })) = (&obj.kind, &ot) {
                    if let Some((_, ms)) = CAP_METHODS.iter().find(|(c, _)| c == t) {
                        if !ms.contains(&name.as_str()) {
                            self.err(&f.path, e.line, t!("{} ({}) has no method {}; it has: {}", "{} ({}) nie ma metody {}; dostępne: {}", o, t, name, ms.join(", ")));
                        }
                    }
                }
                if threads {
                    self.threads_map(targs, args, e.line, sc, f);
                }
                if let Some(req) = pt.filter(|_| serve) {
                    self.serve_args(args, e.line, sc, f);
                    self.serve(req, args, e.line, sc, f);
                }
                let io = self.io_method(obj, name, sc).map(|(cap, _, params, _)| (*cap, *params));
                if let Some((cap, params)) = io.or_else(|| self.db_method(obj, name, sc)).or_else(|| self.http_method(obj, name, sc)) {
                    self.method_args(cap, name, params, args, e.line, sc, f);
                }
                match self.kind(obj, sc).as_deref() {
                    Some("List") if LIST_METHODS.contains(&name.as_str()) => {
                        if let ("map" | "filter", [a]) = (name.as_str(), &args[..]) {
                            self.only_lambda(name, &a.value, e.line, sc, f);
                        }
                    }
                    Some(k) if builtin_fn(name).is_some() || self.env.fns.contains_key(name) => {
                        self.err(&f.path, e.line, t!("{} has no method {}; it is a function: {}({})", "{} nie ma metody {}; to funkcja: {}({})", k, name, name, if args.is_empty() { "x" } else { "x, …" }));
                    }
                    Some("List") => self.err(&f.path, e.line, t!("a list has no method {}; it has: {}", "lista nie ma metody {}; dostępne: {}", name, LIST_METHODS.join(", "))),
                    Some(k) => self.err(&f.path, e.line, t!("{} has no method {}; only lists ({}) and permissions have methods", "{} nie ma metody {}; metody mają tylko listy ({}) i uprawnienia", k, name, LIST_METHODS.join(", "))),
                    None => {}
                }
            }
            ExprKind::Field { obj, name } => {
                self.cap_or_expr(obj, sc, f, d);
                if let Some(c) = self.ty(obj, sc).and_then(|t| self.cap(&t)) {
                    let m = if CAP_METHODS.iter().any(|(t, ms)| *t == c && ms.contains(&name.as_str())) {
                        t!("{} is a method of {}, and a call needs parentheses: {}.{}()", "{} to metoda {}, a wywołanie ma nawiasy: {}.{}()", name, c, obj, name)
                    } else {
                        t!("{} ({}) has no field {}", "{} ({}) nie ma pola {}", obj, c, name)
                    };
                    self.err(&f.path, e.line, m);
                } else if let Some(m) = self.no_field(obj, name, true, sc) {
                    self.err(&f.path, e.line, m);
                }
            }
            ExprKind::Not(x) => {
                self.expr(x, sc, f, d);
                self.want_bool(x, tr("the argument of !", "argument !"), e.line, sc, f);
            }
            ExprKind::Neg(x) => {
                self.expr(x, sc, f, d);
                if let Some(k) = self.kind(x, sc).filter(|k| !is_num(k)) {
                    self.err(&f.path, e.line, t!("minus works on numbers, but it gets {}", "minus działa na liczbach, a dostaje {}", k));
                }
            }
            ExprKind::Bin { op, l, r } => {
                self.expr(l, sc, f, d);
                self.expr(r, sc, f, d);
                self.want_same(&[l, r], sc);
                if *op == "==" || *op == "!=" {
                    for side in [l, r] {
                        if let ExprKind::Ident(n) = &side.kind {
                            if sc.find(n).is_none() && self.env.variant_fields(n).is_some() {
                                self.err(&f.path, e.line, t!("{} has data; to compare with it, write `is {}`", "{} ma dane; porównanie z nim to `is {}`", n, n));
                            }
                        }
                    }
                }
                self.bin_types(op, l, r, e.line, sc, f);
                if *op == "+" && [l, r].iter().all(|x| self.kind(x, sc).as_deref() == Some("List")) {
                    self.mix(e, "+", &[l, r], sc, f);
                }
            }
            ExprKind::Is { e: x, ty, .. } => {
                self.expr(x, sc, f, d);
                if self.money.is_none() {
                    self.type_known(ty, f);
                }
                self.conds(ty, sc, f, d);
            }
            ExprKind::As { e: x, ty, alt } => {
                self.expr(x, sc, f, d);
                self.want(x, ty, sc);
                if let Some((have, to)) = self.kind(x, sc).zip(self.base(ty, 0)) {
                    if let Some(hint) = never_as(&have, &to) {
                        self.err(&f.path, e.line, t!("{} is never {}; {}", "{} nigdy nie jest {}; {}", have, to, hint));
                    }
                    // W JSON-ie klucz jest tekstem, więc słownik z innym kluczem nigdy by nie wyszedł.
                    let key = self.entry(ty).and_then(|(k, _)| self.base(&k, 0));
                    if let Some(k) = key.filter(|k| have == "String" && k != "String") {
                        self.err(&f.path, e.line, t!("String is never a map with the key {}; in JSON a key can only be String",
                            "String nigdy nie jest słownikiem z kluczem {}; w JSON-ie kluczem może być tylko String", k));
                    }
                }
                if self.money.is_none() {
                    self.type_known(ty, f);
                }
                self.conds(ty, sc, f, d);
                match alt.as_deref() {
                    Some(Alt::Value(v)) => {
                        self.expr(v, sc, f, d);
                        self.want(v, ty, sc);
                        // `as Float or n` daje Float, ale elementów listy ani słownika `or` nie zamienia.
                        let have = self.ty(v, sc).filter(|h| self.base(h, 0).as_deref() != Some("Int") && self.blend(ty, h));
                        if let Some(have) = have {
                            let hint = self.to_real(ty, v, sc);
                            self.err(&f.path, e.line, t!("after `or` there is {}, but it must be {}{}", "po `or` stoi {}, a ma być {}{}", have, ty, hint));
                        }
                    }
                    Some(Alt::Return(Some(v))) => self.full_return(v, e.line, sc, f, d),
                    Some(Alt::Block(b)) => {
                        self.block(b, sc, f, d);
                        for s in open_ends(b) {
                            self.err(&f.path, s.line(), tr("the block after `or` must end with return", "blok po `or` musi zakończyć się return"));
                        }
                    }
                    Some(Alt::Return(None)) => self.empty_return(e.line, f, d),
                    None => {}
                }
            }
            ExprKind::With { e: x, fields } => {
                self.expr(x, sc, f, d);
                let t = self.ty(x, sc);
                let places: Vec<_> = fields.iter().map(|(n, _)| self.with_field(t.as_ref()?, n)).collect();
                for ((_, v), place) in fields.iter().zip(&places) {
                    self.expr(v, sc, f, d);
                    if let Some(p) = place.as_ref().filter(|p| p.literals) {
                        self.want(v, &p.ty, sc);
                    }
                }
                for (n, _) in fields {
                    if let Some(m) = self.no_field(x, n, false, sc) {
                        self.err(&f.path, e.line, m);
                    }
                }
                for ((_, v), place) in fields.iter().zip(&places) {
                    if let Some(p) = place {
                        self.field_fits(&p.name, &p.ty, v, e.line, sc, f);
                    }
                }
            }
            ExprKind::Lambda { .. } => self.lambda("", e, None, sc, f, d),
            ExprKind::Try(x) => {
                self.expr(x, sc, f, d);
                match self.each {
                    // Błąd oddany przez lambdę byłby elementem listy, a funkcja liczyłaby dalej.
                    Some(name) => self.err(
                        &f.path,
                        e.line,
                        t!("`try` does not work in the lambda {}, because it does not end the function; write a for loop",
                            "`try` nie działa w lambdzie {}, bo nie kończy funkcji; napisz pętlę for", name),
                    ),
                    None if self.can_try() => self.try_errors(x, e.line, sc, f, d),
                    None => self.err(
                        &f.path,
                        e.line,
                        tr("`try` in a lambda works only directly in db.transaction(tx => …); handle the error or write a for loop",
                            "`try` w lambdzie działa tylko wprost w db.transaction(tx => …); obsłuż błąd albo napisz pętlę for"),
                    ),
                }
            }
            _ => {}
        }
    }

    // Czy `try` wie, co kończy: funkcję albo transakcję. Lambda ze zmiennej może trafić wszędzie, także do map,
    // a w serve błąd byłby odpowiedzią.
    fn can_try(&self) -> bool {
        self.inside.as_ref().is_none_or(|(_, of)| of == "transaction")
    }

    // Miejsce, w którym może stać nazwa uprawnienia: przed metodą albo w argumencie, którego parametr nim jest.
    // Wszędzie indziej uprawnienie dostałoby drugą nazwę i nie byłoby widać, dokąd idzie.
    fn cap_or_expr(&mut self, e: &'a Expr, sc: &mut Scopes, f: &SourceFile, d: &FnDecl) {
        match &e.kind {
            ExprKind::Ident(n) => _ = sc.find(n).map(|v| v.used = true),
            _ => self.expr(e, sc, f, d),
        }
    }

    // Argumenty funkcji i pola konstruktora: literał dostaje typ parametru albo pola.
    fn want_args(&mut self, name: &str, args: &[Arg], sc: &mut Scopes) {
        if self.idle() {
            return;
        }
        if let Some(info) = self.env.fns.get(name) {
            let ps = &info.decl().params;
            for (i, a) in args.iter().enumerate() {
                let p = match &a.name {
                    Some(n) => ps.iter().find(|p| &p.name == n),
                    None => ps.get(i),
                };
                if let Some(p) = p {
                    self.want(&a.value, &p.ty, sc);
                }
            }
            return;
        }
        for a in args {
            if let Some(t) = a.name.as_ref().and_then(|n| self.field_ty(&named(name), n)) {
                self.want(&a.value, &t, sc);
            }
        }
        match (name, args) {
            ("put", [m, _, v]) => {
                if let Some((_, t)) = self.ty(&m.value, sc).and_then(|t| self.entry(&t)) {
                    self.want(&v.value, &t, sc);
                }
            }
            ("contains", [l, x]) | ("replace_at", [l, _, x]) => {
                if let Some(t) = self.ty(&l.value, sc).and_then(|t| self.elem(&t)) {
                    self.want(&x.value, &t, sc);
                }
            }
            ("min" | "max", [a, b]) => self.want_same(&[&a.value, &b.value], sc),
            _ => {}
        }
    }

    // Argumenty wbudowanych funkcji, gdy ich typ jest znany.
    fn builtin_args(&mut self, e: &Expr, name: &str, args: &[Arg], sc: &mut Scopes, f: &SourceFile) {
        let line = e.line;
        const NUM: &[&str] = &["Int", "Money", "Float"];
        const TEXT: &[&str] = &["String"];
        if name == "to_string" || name == "to_json" {
            return self.no_lambda(name, &args[0].value, line, sc, f);
        }
        let want: &[&[&str]] = match name {
            "parse_int" | "parse_ints" | "parse_money" | "parse_float" | "parse_date" | "to_bytes" => &[TEXT],
            "trim" | "lower" | "upper" | "chars" | "segments" | "only_digits" | "nip_checksum_ok" | "valid_email" => &[TEXT],
            "starts_with" | "drop_prefix" | "remove" | "split" | "matches" | "password_hash" | "password_matches" => &[TEXT, TEXT],
            "pad_left" => &[TEXT, &["Int"], TEXT],
            "char" => &[&["Int"]],
            "contains" => &[&["List", "String"]],
            "join" => &[&["List"], TEXT],
            "to_float" | "floor" | "abs" => &[NUM],
            "min" | "max" => &[NUM, NUM],
            "round" => &[NUM, &["Int"]],
            "to_money" => &[&["Int", "Float"], &["Int"]],
            "sqrt" => &[&["Int", "Float"]],
            "get" | "put" | "drop_key" | "has_key" | "keys" | "values" => &[&["Map"]],
            "group_by" | "sort_by" | "bytes" | "sum" | "distinct" => &[&["List"]],
            "to_text" | "to_hex" | "sha256" => &[&["Bytes"]],
            "slice" => &[&["Bytes"], &["Int"], &["Int"]],
            "len" => &[&["String", "List", "Map", "Bytes"]],
            "at" | "replace_at" => &[&["List", "Bytes"], &["Int"]],
            "bit_and" | "bit_or" | "bit_xor" | "shift_left" | "shift_right" => &[&["Int"], &["Int"]],
            _ => return,
        };
        for (a, w) in args.iter().zip(want) {
            if self.unhandled(&a.value, None, name, line, sc, f) {
                continue;
            }
            if let Some(have) = self.kind(&a.value, sc).filter(|h| !w.contains(&h.as_str())) {
                let hint = match (name, have.as_str()) {
                    ("to_money", "Money") => tr("; this is already an amount, and round(amount, places) rounds it", "; to już jest kwota, a zaokrągla ją round(kwota, miejsca)"),
                    ("bytes", "String") => tr("; to_bytes(s) makes bytes from text", "; bajty z tekstu robi to_bytes(s)"),
                    (_, "Int" | "Money" | "Float" | "Bool" | "Date" | "DateTime") if *w == TEXT && !name.starts_with("parse_") => tr("; to_string(x) makes text", "; tekst robi to_string(x)"),
                    ("sqrt", "Money") => tr("; sqrt(to_float(amount)) gives the square root of an amount", "; pierwiastek z kwoty liczy sqrt(to_float(kwota))"),
                    ("contains", "Map") => tr("; has_key(m, k) checks whether a key is in a map", "; czy klucz jest w słowniku, sprawdza has_key(m, k)"),
                    ("contains", "Bytes") => tr("; at(b, i) gives byte number i", "; bajt o numerze i daje at(b, i)"),
                    ("join", "Map") => tr("; join works only on a list; keys(m) or values(m) gives a list", "; join działa tylko na liście; listę daje keys(m) albo values(m)"),
                    ("join", "Bytes") => tr("; join works only on a list; to_text(b) gives text from bytes", "; join działa tylko na liście; tekst z bajtów daje to_text(b)"),
                    _ => "",
                };
                self.err(&f.path, line, t!("{} takes {}, but it gets {}{}", "{} bierze {}, a dostaje {}{}", name, w.join(tr(" or ", " albo ")), have, hint));
            }
        }
        if name == "min" || name == "max" {
            if let (Some(a), Some(b)) = (self.kind(&args[0].value, sc), self.kind(&args[1].value, sc)) {
                if is_num(&a) && is_num(&b) && number(&a, &b).is_none() {
                    self.err(&f.path, line, t!("{} does not work on {} and {}{}", "{} nie działa na {} i {}{}", name, a, b, mixed(&a, &b)));
                }
            }
            return;
        }
        if (name == "group_by" || name == "sort_by") && !matches!(args[1].value.kind, ExprKind::Lambda { .. }) {
            self.err(&f.path, line, t!("{0} takes a list and a lambda: {0}(list, x => key)", "{0} bierze listę i lambdę: {0}(lista, x => klucz)", name));
        }
        if ["bytes", "sum", "join", "contains"].contains(&name) {
            let Some(l) = self.ty(&args[0].value, sc) else { return };
            let el = self.elem(&l).and_then(|t| self.base(&t, 0));
            // contains porównuje wartości tak jak ==, a w tekście szuka tekstu.
            if name == "contains" {
                let want = if self.base(&l, 0).as_deref() == Some("String") { Some("String".to_string()) } else { el };
                if let (Some(w), Some(have)) = (want, self.kind(&args[1].value, sc)) {
                    if !fits(&w, &have) && !fits(&have, &w) {
                        self.err(&f.path, line, t!("contains looks for {} in {}, but it gets {}", "contains szuka {} w {}, a dostaje {}", w, l, have));
                    }
                }
                return;
            }
            let what = match name {
                "sum" => tr("numbers", "liczb"),
                "join" => "String",
                _ => tr("Int from 0 to 255", "Int od 0 do 255"),
            };
            let ok = |k: &str| match name {
                "sum" => is_num(k),
                "join" => k == "String",
                _ => k == "Int",
            };
            if let Some(k) = el.filter(|k| !ok(k)) {
                self.err(&f.path, line, t!("{} takes a list of {}, but it gets {} (an element is {})", "{} bierze listę {}, a dostaje {} (element {})", name, what, l, k));
            }
            return;
        }
        // Nowy element musi pasować do typu listy, a w bajtach być liczbą.
        if name == "replace_at" {
            let Some(l) = self.ty(&args[0].value, sc) else { return };
            let bytes = self.base(&l, 0).as_deref() == Some("Bytes");
            let Some(t) = (if bytes { Some(named("Int")) } else { self.elem(&l) }) else { return };
            let guessed = !bytes && matches!(l, TypeExpr::Name { line: 0, .. });
            if guessed || !self.unhandled(&args[2].value, Some(&t), name, line, sc, f) {
                let what = if bytes { tr("replace_at: byte", "replace_at: bajt") } else { tr("replace_at: list element", "replace_at: element listy") };
                self.new_value(e, what, &t, args, guessed, sc, f);
            }
            return;
        }
        // Klucz i wartość muszą pasować do typu słownika.
        if want != [&["Map"]] || args.len() < 2 {
            if name == "group_by" {
                let el = self.ty(&args[0].value, sc).and_then(|t| self.elem(&t));
                if let Some(bad) = self.lambda_ty(Some(&args[1].value), el, sc).and_then(|k| self.bad_key(&k)) {
                    self.err(&f.path, line, t!("group_by: {} cannot be a map key", "group_by: {} nie może być kluczem słownika", bad));
                }
            }
            return;
        }
        let Some((k, v)) = self.ty(&args[0].value, sc).and_then(|t| self.entry(&t)) else {
            if let Some(bad) = self.ty(&args[1].value, sc).and_then(|k| self.bad_key(&k)) {
                self.err(&f.path, line, t!("{}: {} cannot be a map key", "{}: {} nie może być kluczem słownika", name, bad));
            }
            return;
        };
        // Typ słownika z empty_map() rośnie z wpisami, więc błędem jest tylko to, czego nie łączy żadna unia
        // z sygnatury: klucz innego typu prostego albo kwota obok Float.
        let guessed = matches!(self.ty(&args[0].value, sc), Some(TypeExpr::Name { line: 0, .. }));
        if let Some((have, hint)) = self.misfit(&k, &args[1].value, sc) {
            let open = self.open(&k) || self.ty(&args[1].value, sc).is_some_and(|h| self.open(&h));
            if !(guessed && hint.is_empty() && open) {
                self.err(&f.path, line, t!("{}: the map key has type {}, but it gets {}{}", "{}: klucz słownika ma typ {}, a dostaje {}{}", name, k, have, hint));
            }
        }
        if args.len() > 2 {
            self.new_value(e, tr("put: the map value", "put: wartość słownika"), &v, args, guessed, sc, f);
        }
    }

    // Wartość args[2], która trafia do słownika albo listy args[0] na miejsce typu t. guessed: typ jest zgadnięty
    // z wartości i rośnie razem z nimi.
    #[allow(clippy::too_many_arguments)]
    fn new_value(&mut self, e: &Expr, what: &str, t: &TypeExpr, args: &[Arg], guessed: bool, sc: &mut Scopes, f: &SourceFile) {
        let (all, x) = (&args[0].value, &args[2].value);
        if let (None, Some(have)) = (&self.money, self.ty(x, sc)) {
            let int = self.blend(t, &have);
            if int || guessed && self.blend(&have, t) {
                let hint = if int { self.to_real(t, x, sc) } else { self.to_real(&have, all, sc) };
                let m = t!("{} has type {}, but it gets {}{}", "{} ma typ {}, a dostaje {}{}", what, self.shown(t), self.shown(&have), hint);
                self.mixes.push((at_expr(e), Diag::new(&f.path, e.line, m)));
            }
        }
        if let Some((have, hint)) = self.misfit(t, x, sc).filter(|m| !guessed || !m.1.is_empty()) {
            self.err(&f.path, e.line, t!("{} has type {}, but it gets {}{}", "{} ma typ {}, a dostaje {}{}", what, t, have, hint));
        }
    }

    // Miejsce na dowolną wartość: tekst, zapis w bazie i stronę da się zrobić ze wszystkiego oprócz lambdy.
    fn no_lambda(&mut self, what: &str, x: &Expr, line: usize, sc: &mut Scopes, f: &SourceFile) {
        if self.kind(x, sc).as_deref() == Some(LAMBDA) {
            self.err(&f.path, line, t!("{} takes a value, but it gets a lambda", "{} bierze wartość, a dostaje lambdę", what));
        }
    }

    // Miejsce na lambdę: `xs.map(3)` i `db.transaction(3)` nie mają czego wywołać.
    fn only_lambda(&mut self, what: &str, x: &Expr, line: usize, sc: &mut Scopes, f: &SourceFile) {
        if let Some(have) = self.kind(x, sc).filter(|k| k != LAMBDA) {
            self.err(&f.path, line, t!("{} takes a lambda, but it gets {}", "{} bierze lambdę, a dostaje {}", what, have));
        }
    }

    // Argument funkcji albo metody name: lambda z parametrem typu pt (None: nieznany) albo zwykłe wyrażenie.
    fn lambda(&mut self, name: &str, e: &'a Expr, pt: Option<TypeExpr>, sc: &mut Scopes, f: &SourceFile, d: &FnDecl) {
        let ExprKind::Lambda { param, body } = &e.kind else {
            return self.expr(e, sc, f, d);
        };
        sc.push();
        if !param.is_empty() {
            self.bind(param, e.line, sc, f, pt);
        } else if name != "background" {
            self.err(&f.path, e.line, tr("a lambda without a parameter works only in web.serve(…, background: () => …)", "lambda bez parametru działa tylko w web.serve(…, background: () => …)"));
        }
        self.lam += 1;
        let each = ["map", "filter", "sort_by", "group_by"].into_iter().find(|n| *n == name);
        let outer = std::mem::replace(&mut self.each, each);
        let outside = self.inside.replace((sc.s.len() - 1, name.to_string()));
        match body {
            LambdaBody::Expr(x) => {
                self.expr(x, sc, f, d);
                // Wyniku pracy w tle nikt nie czyta, więc jest jak osobna linia funkcji.
                if name == "background" {
                    self.lost_error(x, e.line, sc, f);
                }
            }
            LambdaBody::Block(b) => {
                // Transakcja może nie mieć wyniku, a praca w tle nigdy go nie ma.
                let gives = GIVES.contains(&name) || name != "background" && returns_value(b);
                if gives {
                    let lines = self.lost_results(b);
                    self.unreturned.extend(lines);
                }
                self.block(b, sc, f, d);
                if gives {
                    self.must_return(b, &t!("a lambda in {} must return a value", "lambda w {} ma zwrócić wartość", name), f, d);
                }
            }
        }
        self.each = outer;
        self.inside = outside;
        self.lam -= 1;
        sc.pop();
    }

    // Operatory na wartościach o znanej podstawie typu. Int i Money liczą się razem, `+` łączy też
    // teksty i listy, a porównania wymagają tego samego typu po obu stronach.
    fn bin_types(&mut self, op: &str, l: &Expr, r: &Expr, line: usize, sc: &mut Scopes, f: &SourceFile) {
        if op == "&&" || op == "||" {
            for x in [l, r] {
                if let Some(k) = self.kind(x, sc).filter(|k| k != "Bool") {
                    self.err(&f.path, line, t!("{} joins Bool values, but it gets {}", "{} łączy wartości Bool, a dostaje {}", op, k));
                }
            }
            return;
        }
        if op != "==" && op != "!=" && [l, r].into_iter().any(|x| self.unhandled(x, None, op, line, sc, f)) {
            return;
        }
        let (Some(a), Some(b)) = (self.kind(l, sc), self.kind(r, sc)) else { return };
        let ok = match op {
            "==" | "!=" => fits(&a, &b) || fits(&b, &a),
            "<" | ">" | "<=" | ">=" => (fits(&a, &b) || fits(&b, &a)) && ["Int", "Money", "Float", "String", "Date", "DateTime"].contains(&a.as_str()),
            "+" => (fits(&a, &b) || fits(&b, &a)) && (is_num(&a) || ["String", "List", "Bytes"].contains(&a.as_str())),
            "%" => a == "Int" && b == "Int",
            _ => is_num(&a) && (fits(&a, &b) || fits(&b, &a)),
        };
        if !ok {
            self.err(&f.path, line, t!("{} does not work on {} and {}{}", "{} nie działa na {} i {}{}", op, a, b, mixed(&a, &b)));
        }
    }

    // Argument o znanej podstawie typu musi pasować do parametru; uprawnienia sprawdza cap_args.
    fn arg_types(&mut self, callee: &FnDecl, args: &[Arg], sc: &mut Scopes, line: usize, f: &SourceFile) {
        let mut i = 0;
        for a in args {
            let p = match &a.name {
                Some(n) => callee.params.iter().find(|p| &p.name == n),
                None => {
                    i += 1;
                    callee.params.get(i - 1)
                }
            };
            let Some(p) = p else { continue };
            if self.unhandled(&a.value, Some(&p.ty), &t!("{}: parameter {}", "{}: parametr {}", callee.name, p.name), line, sc, f) {
                continue;
            }
            if let Some((have, hint)) = self.misfit(&p.ty, &a.value, sc) {
                self.err(&f.path, line, t!("{} has a parameter {}: {}, but it gets {}{}", "{} ma parametr {}: {}, a dostaje {}{}", callee.name, p.name, p.ty, have, hint));
            }
        }
    }

    // Uprawnienie przekazane dalej musi pasować: Db można dać tam, gdzie DbRead.
    fn cap_args(&mut self, callee: &FnDecl, args: &[Arg], sc: &mut Scopes, line: usize, f: &SourceFile) {
        let mut i = 0;
        for a in args {
            let p = match &a.name {
                Some(n) => callee.params.iter().find(|p| &p.name == n),
                None => {
                    i += 1;
                    callee.params.get(i - 1)
                }
            };
            let Some(p) = p else { continue };
            let TypeExpr::Name { name: want, .. } = &p.ty else { continue };
            if !CAPS.contains(&want.as_str()) {
                continue;
            }
            let have = match &a.value.kind {
                ExprKind::Ident(n) => {
                    sc.find(n)
                        .and_then(|v| v.ty.as_ref())
                        .and_then(|t| if let TypeExpr::Name { name, .. } = t { Some(name.clone()) } else { None })
                }
                _ => None,
            };
            match have {
                Some(h) if &h == want || (h == "Db" && want == "DbRead") => {}
                Some(h) => self.err(&f.path, line, t!("{} has a parameter {}: {}, but it gets {}", "{} ma parametr {}: {}, a dostaje {}", callee.name, p.name, want, h)),
                None => self.err(
                    &f.path,
                    line,
                    t!(
                        "{} has a parameter {}: {}; a permission is passed only by the name of a parameter",
                            "{} ma parametr {}: {}; uprawnienie przekazuje się tylko przez nazwę parametru",
                        callee.name, p.name, want
                    ),
                ),
            }
        }
    }

    fn constructor(&mut self, name: &str, args: &[Arg], line: usize, f: &SourceFile) {
        let fields = self.env.record_fields(name).or_else(|| self.env.variant_fields(name));
        let Some(fields) = fields else { return };
        if self.env.fns.contains_key(name) {
            return;
        }
        let given: Vec<String> = args.iter().filter_map(|a| a.name.clone()).collect();
        if given.len() != args.len() {
            self.err(&f.path, line, t!("{}(...) takes fields by name: {}", "{}(...) bierze pola po nazwie: {}", name, fields.join(", ")));
            return;
        }
        let missing: Vec<&String> = fields.iter().filter(|x| !given.contains(x)).collect();
        let extra: Vec<&String> = given.iter().filter(|x| !fields.contains(x)).collect();
        if !missing.is_empty() {
            self.err(
                &f.path,
                line,
                t!("{}: missing fields {}", "{}: brak pól {}", name, missing.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")),
            );
        }
        if !extra.is_empty() {
            self.err(
                &f.path,
                line,
                t!("{} has no fields {}", "{} nie ma pól {}", name, extra.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")),
            );
        }
    }

    fn record(&self, n: &str) -> Option<&'a Vec<Field>> {
        match self.env.types.get(n) {
            Some((TypeDecl { body: TypeBody::Record(fs), .. }, _)) => Some(fs),
            _ => None,
        }
    }

    // Rekord z programu albo wbudowany. `base` pyta o to przy prawie każdym wyrażeniu, więc nic tu nie kopiuje.
    fn is_record(&self, n: &str) -> bool {
        self.record(n).is_some() || BUILTIN_RECORDS.iter().any(|(r, _)| *r == n)
    }

    // Typ pola rekordu, także wbudowanego.
    fn record_field(&self, r: &str, field: &str) -> Option<TypeExpr> {
        if let Some(fs) = self.record(r) {
            return fs.iter().find(|x| x.name == field).map(|x| x.ty.clone());
        }
        let (_, fs) = BUILTIN_RECORDS.iter().find(|(b, _)| *b == r)?;
        fs.iter().find(|(x, _)| *x == field).map(|(_, t)| named(t))
    }

    // Podstawa typu: Int, Bool, String, List albo nazwa rekordu. Zawężenie i alias (`type Channel =
    // Int(...)`) prowadzą do podstawy, a unia, wariant i reszta typów nie mają podstawy (None).
    fn base(&self, t: &TypeExpr, depth: usize) -> Option<String> {
        let TypeExpr::Name { name, .. } = t else { return None };
        if PRIMS.contains(&name.as_str()) || name == "List" || name == "Map" || name == LAMBDA || self.is_record(name) {
            return Some(name.clone());
        }
        match self.env.types.get(name) {
            Some((TypeDecl { body: TypeBody::Rhs(ts), .. }, _)) if ts.len() == 1 && depth < 20 => self.base(&ts[0], depth + 1),
            _ => None,
        }
    }

    // Nazwa typu uprawnienia (Db, Http...), gdy t nim jest.
    fn cap(&self, t: &TypeExpr) -> Option<String> {
        match t {
            TypeExpr::Name { name, .. } if CAPS.contains(&name.as_str()) => Some(name.clone()),
            _ => None,
        }
    }

    // Podstawa typu wyrażenia (Int, String, List, nazwa rekordu...), gdy typ jest znany.
    fn kind(&self, e: &Expr, sc: &mut Scopes) -> Option<String> {
        self.ty(e, sc).and_then(|t| self.base(&t, 0))
    }

    // Pole name typu ty w `x with pole: wartość` i w `R(pole: wartość)`: wartość o znanej podstawie typu musi do
    // niego pasować. Int pasuje też do Money. O polu, którego nie ma, mówią constructor i no_field.
    fn field_fits(&mut self, name: &str, ty: &TypeExpr, v: &Expr, line: usize, sc: &mut Scopes, f: &SourceFile) {
        if self.unhandled(v, Some(ty), &t!("field {}", "pole {}", name), line, sc, f) {
            return;
        }
        if let Some((have, hint)) = self.misfit(ty, v, sc) {
            self.err(&f.path, line, t!("field {} has type {}, but it gets {}{}", "pole {} ma typ {}, a dostaje {}{}", name, ty, have, hint));
        }
    }

    // `try f(...)`: błędy f muszą mieścić się w wyniku funkcji, w której stoi try.
    fn try_errors(&mut self, x: &Expr, line: usize, sc: &mut Scopes, f: &SourceFile, d: &FnDecl) {
        let errs: Vec<String> = self.env.try_rest(x).iter().flat_map(|t| self.env.leaves(t)).collect();
        let name = match &x.kind {
            ExprKind::Call { name, .. } if !errs.is_empty() => name.clone(),
            // Metoda uprawnienia z błędami, np. files.read.
            ExprKind::Method { obj, name, .. } => {
                let cap = self.ty(obj, sc).and_then(|t| self.cap(&t)).unwrap_or_default();
                if !CAP_TRY.iter().any(|(c, m, _)| *c == cap && m == name) {
                    let can: Vec<String> = CAP_TRY.iter().map(|(c, m, _)| format!("{}.{}", c, m)).collect();
                    self.err(
                        &f.path,
                        line,
                        t!("`try` before a method works only with {}, but here it is {}.{}", "`try` przed metodą stoi tylko przy {}, a tu jest {}.{}", can.join(", "), cap, name),
                    );
                    return;
                }
                format!("{}.{}", cap, name)
            }
            _ => return,
        };
        // Test (no_fn) nie ma wyniku: błąd po try kończy go porażką.
        if d.name.is_empty() {
            return;
        }
        // try w przykładzie albo w lambdzie w transakcji: sprawdza je runtime.
        let Some(own) = &d.ret else {
            self.err(
                &f.path,
                line,
                t!("try {}: the result of function {} has no room for the errors {}", "try {}: funkcja {} nie ma w wyniku miejsca na błędy {}", name, d.name, errs.join(", ")),
            );
            return;
        };
        let mine: BTreeMap<String, ()> = self.env.leaves(own).into_iter().map(|l| (l, ())).collect();
        let missing: Vec<&String> = errs.iter().filter(|e| !mine.contains_key(*e)).collect();
        if !missing.is_empty() {
            let m: Vec<&str> = missing.iter().map(|s| s.as_str()).collect();
            self.err(&f.path, line, t!("try {}: the result {} does not include the errors {}", "try {}: wynik {} nie obejmuje błędów {}", name, d.name, m.join(", ")));
        }
    }
}

// Adres i port, na których słucha serwer.
fn is_listen(s: &str) -> bool {
    s.rsplit_once(':').is_some_and(|(host, port)| !host.is_empty() && port.parse::<u16>().is_ok())
}

// Adres strony w postaci, w jakiej przeglądarka podaje go w nagłówku Origin.
fn is_origin(s: &str) -> bool {
    let host = s.strip_prefix("https://").or_else(|| s.strip_prefix("http://")).unwrap_or("");
    !host.is_empty() && host.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || ".-:[]".contains(c))
}

// Lista z elementem typu el; List bez argumentu, gdy element nieznany.
fn list_of(el: Option<TypeExpr>) -> TypeExpr {
    TypeExpr::Name {
        name: "List".into(),
        args: el.into_iter().collect(),
        cond: None,
        fields: None,
        line: 0,
    }
}

fn map_of(k: TypeExpr, v: TypeExpr) -> TypeExpr {
    TypeExpr::Name { name: "Map".into(), args: vec![k, v], cond: None, fields: None, line: 0 }
}

// `as` nie przelicza wartości, więc przy tych parach zawsze wyszłoby to, co stoi po `or`. Podpowiedź, czego użyć.
fn never_as(have: &str, to: &str) -> Option<&'static str> {
    Some(match (have, to) {
        ("String", "Int") => tr("parse_int(s) gives a number from text", "liczbę z napisu daje parse_int(s)"),
        ("String", "Float") => tr("parse_float(s) gives a number from text", "liczbę z napisu daje parse_float(s)"),
        ("String", "Money") => tr("parse_money(s) gives an amount from text", "kwotę z napisu daje parse_money(s)"),
        ("String", "Date") => tr("parse_date(s) gives a date from text", "datę z napisu daje parse_date(s)"),
        ("String", "DateTime") => tr("to read a date with time, use `as` with a record that has such a field", "datę z godziną czyta się przez `as` na rekord z takim polem"),
        ("String", "Bytes") => tr("to_bytes(s) gives bytes from text", "bajty z napisu daje to_bytes(s)"),
        ("Bytes", "String") => tr("to_text(b) gives text from bytes", "napis z bajtów daje to_text(b)"),
        ("Float", "Int") => tr("floor(x) gives a whole number", "liczbę całkowitą daje floor(x)"),
        ("Float", "Money") => tr("to_money(x, 2) gives an amount", "kwotę daje to_money(x, 2)"),
        ("Money", "Float") => tr("to_float(x) gives a Float from an amount", "Float z kwoty daje to_float(x)"),
        _ => return None,
    })
}

// Wartość o podstawie typu have pasuje tam, gdzie want. Int pasuje też do Money i do Float.
fn fits(want: &str, have: &str) -> bool {
    want == have || (have == "Int" && (want == "Money" || want == "Float"))
}

fn is_num(k: &str) -> bool {
    k == "Int" || k == "Money" || k == "Float"
}

// Typ wyniku działania na dwóch liczbach: Int zamienia się na kwotę albo Float, a kwota i Float się nie łączą.
fn number(a: &str, b: &str) -> Option<&'static str> {
    match (a, b) {
        ("Int", "Int") => Some("Int"),
        ("Int" | "Money", "Int" | "Money") => Some("Money"),
        ("Int" | "Float", "Int" | "Float") => Some("Float"),
        _ => None,
    }
}

// Typ z tabel w env.rs, np. "Int" albo "List<Int>".
fn named_or_list(t: &str) -> TypeExpr {
    match t.strip_prefix("List<").and_then(|t| t.strip_suffix('>')) {
        Some(el) => list_of(Some(named(el))),
        None => named(t),
    }
}

fn arguments(n: usize) -> String {
    crate::plural(n, ["argument", "arguments"], ["argument", "argumenty", "argumentów"])
}

// Podpowiedź przy zmieszaniu Money i Float.
fn mixed(a: &str, b: &str) -> &'static str {
    match (a, b) {
        ("Money", "Float") | ("Float", "Money") => {
            tr("; to_money(x, places) makes an amount from a Float, to_float(x) makes a Float from an amount, and a constant amount is written `0.5 as Money`",
                "; kwotę z Float robi to_money(x, miejsca), Float z kwoty to_float(x), a stałą kwotę zapisuje się `0.5 as Money`")
        }
        _ => "",
    }
}

// Wyrażenie z samych liczb, np. `-0.5` albo `2 * 0.5`: jego typ zależy od miejsca.
fn literal(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Int(_) | ExprKind::Dec(_) | ExprKind::Float(_) => true,
        ExprKind::Neg(x) => literal(x),
        ExprKind::Bin { op, l, r } => matches!(*op, "+" | "-" | "*" | "/") && literal(l) && literal(r),
        _ => false,
    }
}

fn brace_refs(text: &str) -> Vec<String> {
    let mut out = vec![];
    let cs: Vec<char> = text.chars().collect();
    let mut in_tick = false;
    let mut i = 0;
    while i < cs.len() {
        if cs[i] == '`' {
            in_tick = !in_tick;
        } else if cs[i] == '{' && !in_tick {
            let mut k = i + 1;
            let mut n = String::new();
            while k < cs.len() && (cs[k].is_alphanumeric() || matches!(cs[k], '_' | '.')) {
                n.push(cs[k]);
                k += 1;
            }
            if k < cs.len() && cs[k] == '}' && !n.is_empty() {
                out.push(n);
            }
        }
        i += 1;
    }
    out
}

fn stmt_calls(s: &Stmt, out: &mut Vec<(String, usize)>) {
    stmt_exprs(s, &mut |e| {
        if let ExprKind::Call { name, .. } = &e.kind {
            out.push((name.clone(), e.line));
        }
        true
    });
}

// Parametr, do którego trafia k-ty argument: po nazwie, a bez niej po miejscu.
pub fn param_of<'p>(params: &'p [Param], args: &[Arg], k: usize) -> Option<&'p Param> {
    match &args[k].name {
        Some(n) => params.iter().find(|p| &p.name == n),
        None => params.get(args[..k].iter().filter(|a| a.name.is_none()).count()),
    }
}

// Wyrażenia po kolei, od zewnątrz. g mówi, czy wejść w głąb wyrażenia.
pub fn stmt_exprs<'e>(s: &'e Stmt, g: &mut dyn FnMut(&'e Expr) -> bool) {
    match s {
        Stmt::Set { expr, .. } | Stmt::Expr { expr, .. } => expr_exprs(expr, g),
        Stmt::Return { expr, .. } => {
            if let Some(e) = expr {
                expr_exprs(e, g)
            }
        }
        Stmt::If { cond, then, els, .. } => {
            expr_exprs(cond, g);
            for s in then.iter().chain(els.iter().flatten()) {
                stmt_exprs(s, g);
            }
        }
        Stmt::While { cond: iter, body, .. } | Stmt::For { iter, body, .. } => {
            expr_exprs(iter, g);
            for s in body {
                stmt_exprs(s, g);
            }
        }
        Stmt::Match { subjects, arms, .. } => {
            for e in subjects {
                expr_exprs(e, g);
            }
            for a in arms {
                for s in &a.body {
                    stmt_exprs(s, g);
                }
            }
        }
    }
}

pub fn expr_exprs<'e>(e: &'e Expr, g: &mut dyn FnMut(&'e Expr) -> bool) {
    if !g(e) {
        return;
    }
    match &e.kind {
        ExprKind::Call { args, .. } => {
            for a in args {
                expr_exprs(&a.value, g);
            }
        }
        ExprKind::Method { obj, args, .. } => {
            expr_exprs(obj, g);
            for a in args {
                expr_exprs(&a.value, g);
            }
        }
        ExprKind::Html(segs) => {
            for s in segs {
                if let HtmlSeg::Expr(x) = s {
                    expr_exprs(x, g);
                }
            }
        }
        ExprKind::List(xs) => xs.iter().for_each(|x| expr_exprs(x, g)),
        ExprKind::Field { obj, .. } | ExprKind::Not(obj) | ExprKind::Neg(obj) | ExprKind::Try(obj) => expr_exprs(obj, g),
        ExprKind::Bin { l, r, .. } => {
            expr_exprs(l, g);
            expr_exprs(r, g);
        }
        ExprKind::Is { e, .. } => expr_exprs(e, g),
        ExprKind::As { e, alt, .. } => {
            expr_exprs(e, g);
            match alt.as_deref() {
                Some(Alt::Value(v)) | Some(Alt::Return(Some(v))) => expr_exprs(v, g),
                Some(Alt::Block(b)) => b.iter().for_each(|s| stmt_exprs(s, g)),
                _ => {}
            }
        }
        ExprKind::With { e, fields } => {
            expr_exprs(e, g);
            fields.iter().for_each(|(_, v)| expr_exprs(v, g));
        }
        ExprKind::Lambda { body, .. } => match body {
            LambdaBody::Expr(x) => expr_exprs(x, g),
            LambdaBody::Block(b) => b.iter().for_each(|s| stmt_exprs(s, g)),
        },
        _ => {}
    }
}

// Wzorce z CODEOWNERS: `*` w obrębie segmentu, `**` przez katalogi,
// wzorzec bez `/` pasuje do nazwy pliku w dowolnym katalogu.
pub fn glob_match(pat: &str, path: &str) -> bool {
    let p = pat.trim_start_matches('/');
    if !p.contains('/') {
        return path.rsplit('/').next().map(|n| glob(p, n)).unwrap_or(false) || glob(p, path);
    }
    glob(p, path) || (p.ends_with('/') && path.starts_with(p))
}

fn glob(p: &str, s: &str) -> bool {
    let p: Vec<char> = p.chars().collect();
    let s: Vec<char> = s.chars().collect();
    fn go(p: &[char], s: &[char]) -> bool {
        match p.first() {
            None => s.is_empty(),
            Some('*') if p.get(1) == Some(&'*') => (0..=s.len()).any(|i| go(&p[2..], &s[i..])),
            Some('*') => (0..=s.len()).take_while(|&i| i == 0 || s[i - 1] != '/').any(|i| go(&p[1..], &s[i..])),
            Some(c) => !s.is_empty() && s[0] == *c && go(&p[1..], &s[1..]),
        }
    }
    go(&p, &s)
}

fn header_name(r: &str, field: &str) -> String {
    t!("{}.{}: the name of a header or cookie has only ASCII letters, digits and _", "{}.{}: nazwa nagłówka i ciasteczka ma tylko litery ASCII, cyfry i _", r, field)
}

fn not_web_record(owner: &str, field: &str) -> String {
    let e = if field == "headers" { "authorization: String | NoField" } else { "session: String | NoField" };
    t!("{}.{} must be a record with a field for each name, e.g. {}", "{}.{} musi być rekordem z polem na każdą nazwę, np. {}", owner, field, e)
}
