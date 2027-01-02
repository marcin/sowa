// Które kolekcje jedno zapytanie może zapisać po tym, jak coś wysłało przez Http albo Tcp. Runtime
// pilnuje tylko tych kolekcji, żeby dwa zapytania po przeczytaniu tej samej wartości nie wysłały tego
// samego dwa razy. Wynik może zawierać za dużo, ale nigdy za mało.
//
// `clock.sleep`, `threads.map`, `password_hash` i `password_matches` liczą się jak wysłanie, bo serwer obsługuje
// w tym czasie inne zapytania.
//
// Każda funkcja ma podsumowanie: czy może coś wysłać, co może zapisać i co może zapisać po wysłaniu.
// Rekurencję rozwiązuje punkt stały. Instrukcje idą w kolejności wykonania ze stanem „już mogło wyjść”.
// Gałąź zakończona przez `return` oddaje stan false, więc nie przenosi go na kod za sobą.
//
// Zapytanie to lambda podana wprost do `web.serve`. Gdy serve dostaje coś innego albo lambda, która
// wysyła lub zapisuje, idzie do zmiennej albo do funkcji, nie wiadomo, kiedy się wykona: wtedy pilnowana
// jest każda kolekcja.

use crate::ast::*;
use crate::env::Env;
use crate::project::Project;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

// Nazwy kolekcji. all: każda, bo któraś nazwa nie jest znana.
#[derive(Default, Clone, PartialEq)]
struct Cols {
    all: bool,
    names: BTreeSet<String>,
}

impl Cols {
    fn add(&mut self, o: &Cols) {
        self.all |= o.all;
        self.names.extend(o.names.iter().cloned());
    }

    fn is_empty(&self) -> bool {
        !self.all && self.names.is_empty()
    }

    fn show(&self) -> String {
        if self.all {
            "*".into()
        } else if self.names.is_empty() {
            "-".into()
        } else {
            self.names.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(" ")
        }
    }
}

#[derive(Default, Clone, PartialEq)]
struct Sum {
    sends: bool,
    writes: Cols,
    late: Cols,
}

struct Walk<'a> {
    env: &'a Env<'a>,
    sums: BTreeMap<String, Sum>,
    // To, co zebrano z chodzenia po jednym ciele.
    sum: Sum,
    // Nazwy, pod którymi stoi baza: parametry Db i DbRead oraz parametr lambdy w transaction.
    db: HashSet<String>,
    // Nazwy, pod którymi stoi Threads.
    threads: HashSet<String>,
    // Stałe ze znanym tekstem i zmienne (`var`), które stałymi nie są.
    consts: HashMap<String, String>,
    vars: HashSet<String>,
    // Zapisy po wysłaniu w lambdach podanych do serve.
    served: Cols,
    // Nie wiadomo, co i kiedy się wykona.
    open: bool,
    // Coś w programie wysyła.
    sends: bool,
}

// Blok albo wyrażenie, po którym chodzi się więcej niż raz.
#[derive(Clone, Copy)]
enum Part<'e> {
    Stmts(&'e [Stmt]),
    Expr(&'e Expr),
    While(&'e Expr, &'e [Stmt]),
    Args(&'e [Arg]),
}

// Tekst, który oddaje funkcja bez parametrów z samym `return "…"`.
fn fixed<'e>(env: &Env<'e>, name: &str) -> Option<&'e str> {
    let info = env.fns.get(name)?;
    let (d, _) = info.imp?;
    let [Stmt::Return { expr: Some(Expr { kind: ExprKind::Str(s), .. }), .. }] = d.body.as_deref()? else { return None };
    d.params.is_empty().then_some(s.as_str())
}

impl<'a> Walk<'a> {
    fn text(&self, e: &Expr) -> Option<String> {
        match &e.kind {
            ExprKind::Str(s) => Some(s.clone()),
            ExprKind::Ident(n) => self.consts.get(n).cloned(),
            ExprKind::Call { name, args } if args.is_empty() => fixed(self.env, name).map(String::from),
            _ => None,
        }
    }

    fn forget(&mut self, name: &str) {
        self.consts.remove(name);
    }

    fn part(&mut self, p: Part, s: bool) -> bool {
        match p {
            Part::Stmts(b) => self.stmts(b, s),
            Part::Expr(e) => self.expr(e, s),
            Part::While(cond, body) => {
                let c = self.expr(cond, s);
                self.stmts(body, c)
            }
            Part::Args(args) => {
                let mut s = s;
                for a in args {
                    s = self.expr(&a.value, s);
                }
                s
            }
        }
    }

    // Może się wykonać po sobie samym: pętla, lambda albo argumenty, które kod może policzyć w innej
    // kolejności. Gdy coś w środku wysyła, całość zaczyna się ze stanem „już wyszło”.
    fn again(&mut self, p: Part, s: bool) -> bool {
        let before = std::mem::replace(&mut self.sum.sends, false);
        self.part(p, s);
        let sends = self.sum.sends;
        self.sum.sends |= before;
        let s = s || sends;
        if sends {
            self.part(p, s);
        }
        s
    }

    fn stmts(&mut self, b: &[Stmt], mut s: bool) -> bool {
        for x in b {
            s = self.stmt(x, s);
        }
        s
    }

    // Oddaje stan po instrukcji.
    fn stmt(&mut self, x: &Stmt, s: bool) -> bool {
        match x {
            Stmt::Set { name, is_var, expr, .. } => {
                let s = self.expr(expr, s);
                if *is_var {
                    self.vars.insert(name.clone());
                }
                let text = self.text(expr).filter(|_| !self.vars.contains(name));
                match text {
                    Some(t) => _ = self.consts.insert(name.clone(), t),
                    None => self.forget(name),
                }
                s
            }
            Stmt::Return { expr, .. } => {
                if let Some(e) = expr {
                    self.expr(e, s);
                }
                false
            }
            Stmt::Expr { expr, .. } => self.expr(expr, s),
            Stmt::If { cond, then, els, .. } => {
                let c = self.expr(cond, s);
                let a = self.stmts(then, c);
                let b = self.stmts(els.as_deref().unwrap_or_default(), c);
                c || a || b
            }
            Stmt::For { var, iter, body, .. } => {
                let c = self.expr(iter, s);
                self.forget(var);
                self.again(Part::Stmts(body), c)
            }
            Stmt::While { cond, body, .. } => self.again(Part::While(cond, body), s),
            Stmt::Match { subjects, arms, .. } => {
                let mut c = s;
                for e in subjects {
                    c = self.expr(e, c);
                }
                let mut out = c;
                for arm in arms {
                    for p in &arm.pats {
                        self.pat(p);
                    }
                    out |= self.stmts(&arm.body, c);
                }
                out
            }
        }
    }

    fn pat(&mut self, p: &Pat) {
        match p {
            Pat::Bind(n) | Pat::Name { bind: Some(n), .. } => self.forget(n),
            Pat::List(ps) => ps.iter().for_each(|p| self.pat(p)),
            _ => {}
        }
    }

    // Lambda, którą woła od razu to, co ją dostaje: map, filter, sort_by, group_by, transaction.
    fn inline(&mut self, param: &str, body: &LambdaBody, db: bool, s: bool) -> bool {
        let had = self.db.contains(param);
        if db {
            self.db.insert(param.into());
        } else {
            self.db.remove(param);
        }
        self.forget(param);
        let part = match body {
            LambdaBody::Expr(x) => Part::Expr(x),
            LambdaBody::Block(b) => Part::Stmts(b),
        };
        let s = self.again(part, s);
        if had {
            self.db.insert(param.into());
        } else {
            self.db.remove(param);
        }
        s
    }

    // Lambda podana do serve to jedno zapytanie albo jedna praca w tle: zaczyna się przed wysłaniem i wykonuje raz.
    fn serve(&mut self, param: &str, body: &LambdaBody) {
        let outer = std::mem::take(&mut self.sum);
        let had = self.db.remove(param);
        self.forget(param);
        match body {
            LambdaBody::Expr(x) => self.expr(x, false),
            LambdaBody::Block(b) => self.stmts(b, false),
        };
        if had {
            self.db.insert(param.into());
        }
        let one = std::mem::replace(&mut self.sum, outer);
        self.served.add(&one.late);
    }

    fn effect(&mut self, obj: &Expr, name: &str, args: &[Arg], s: bool) -> bool {
        let one_of = |set: &HashSet<String>| matches!(&obj.kind, ExprKind::Ident(n) if set.contains(n));
        let (db, threads) = (one_of(&self.db), one_of(&self.threads));
        match name {
            "post" | "put" | "patch" | "send" | "sleep" | "open" | "start_tls" | "push" | "ask" | "more" => {}
            "get" | "delete" if !db => {}
            "map" if threads => {}
            "save" | "delete" => {
                let col = args.iter().find(|a| a.name.as_deref() == Some("collection"));
                let col = col.or_else(|| args.iter().find(|a| a.name.is_none()));
                let mut one = Cols::default();
                match col.and_then(|a| self.text(&a.value)) {
                    Some(t) => _ = one.names.insert(t),
                    None => one.all = true,
                }
                self.sum.writes.add(&one);
                if s {
                    self.sum.late.add(&one);
                }
                return s;
            }
            _ => return s,
        }
        self.sum.sends = true;
        self.sends = true;
        true
    }

    // Oddaje stan po wyrażeniu.
    fn expr(&mut self, e: &Expr, s: bool) -> bool {
        match &e.kind {
            ExprKind::Int(_) | ExprKind::Dec(_) | ExprKind::Float(_) | ExprKind::Str(_) | ExprKind::Bool(_) | ExprKind::Ident(_) => s,
            ExprKind::Html(segs) => {
                let mut s = s;
                for x in segs {
                    if let HtmlSeg::Expr(x) = x {
                        s = self.expr(x, s);
                    }
                }
                s
            }
            ExprKind::List(xs) => {
                let mut s = s;
                for x in xs {
                    s = self.expr(x, s);
                }
                s
            }
            ExprKind::Call { name, args } => {
                let user = self.env.fns.contains_key(name);
                let mut c = s;
                // Argumenty z nazwami funkcja może dostać w kolejności parametrów.
                if args.iter().any(|a| a.name.is_some()) {
                    c = self.again(Part::Args(args), c);
                } else {
                    for a in args {
                        c = match &a.value.kind {
                            ExprKind::Lambda { param, body } if !user && (name == "sort_by" || name == "group_by") => {
                                self.inline(param, body, false, c)
                            }
                            _ => self.expr(&a.value, c),
                        };
                    }
                }
                // W serwerze hasło liczy osobny wątek, a inne zapytania idą dalej, więc to też czekanie.
                if !user && (name == "password_hash" || name == "password_matches") {
                    self.sum.sends = true;
                    self.sends = true;
                    return true;
                }
                let Some(g) = self.sums.get(name).cloned() else { return c };
                self.sum.late.add(if c { &g.writes } else { &g.late });
                self.sum.writes.add(&g.writes);
                self.sum.sends |= g.sends;
                c || g.sends
            }
            ExprKind::Method { obj, name, args, .. } => {
                let mut c = self.expr(obj, s);
                if name == "serve" {
                    // Obsługa zapytania i praca w tle: jedno jej wywołanie jest jak jedno zapytanie.
                    let lambda = |a: &Arg| matches!(a.value.kind, ExprKind::Lambda { .. });
                    if !args.is_empty() && args.iter().all(lambda) {
                        for a in args {
                            if let ExprKind::Lambda { param, body } = &a.value.kind {
                                self.serve(param, body);
                            }
                        }
                        return c;
                    }
                    self.open = true;
                }
                if args.len() > 1 && args.iter().any(|a| a.name.is_some()) {
                    c = self.again(Part::Args(args), c);
                } else {
                    for a in args {
                        c = match &a.value.kind {
                            ExprKind::Lambda { param, body } => self.inline(param, body, name == "transaction", c),
                            _ => self.expr(&a.value, c),
                        };
                    }
                }
                self.effect(obj, name, args, c)
            }
            ExprKind::Field { obj: x, .. } | ExprKind::Not(x) | ExprKind::Neg(x) | ExprKind::Try(x) | ExprKind::Is { e: x, .. } => {
                self.expr(x, s)
            }
            ExprKind::Bin { l, r, .. } => {
                let c = self.expr(l, s);
                self.expr(r, c)
            }
            ExprKind::As { e, alt, .. } => {
                let c = self.expr(e, s);
                match alt.as_deref() {
                    Some(Alt::Value(x)) => c | self.expr(x, c),
                    Some(Alt::Block(b)) => c | self.stmts(b, c),
                    Some(Alt::Return(Some(x))) => {
                        self.expr(x, c);
                        c
                    }
                    Some(Alt::Return(None)) | None => c,
                }
            }
            ExprKind::With { e, fields } => {
                let mut c = self.expr(e, s);
                for (_, x) in fields {
                    c = self.expr(x, c);
                }
                c
            }
            // Lambda, której nikt tu nie woła: trafia do zmiennej, listy albo funkcji.
            ExprKind::Lambda { param, body } => {
                let outer = std::mem::take(&mut self.sum);
                let c = self.inline(param, body, false, s);
                let one = std::mem::replace(&mut self.sum, outer);
                self.open |= one.sends || !one.writes.is_empty();
                self.sum.sends |= one.sends;
                self.sum.writes.add(&one.writes);
                self.sum.late.add(&one.late);
                c
            }
        }
    }

    // Podsumowanie funkcji przy obecnych podsumowaniach tych, które woła.
    fn func(&mut self, d: &FnDecl, body: &[Stmt]) -> Sum {
        self.sum = Sum::default();
        self.consts.clear();
        self.vars.clear();
        let is_db = |t: &TypeExpr| matches!(t, TypeExpr::Name { name, .. } if name == "Db" || name == "DbRead");
        self.db = d.params.iter().filter(|p| is_db(&p.ty)).map(|p| p.name.clone()).collect();
        let is_threads = |t: &TypeExpr| matches!(t, TypeExpr::Name { name, .. } if name == "Threads");
        self.threads = d.params.iter().filter(|p| is_threads(&p.ty)).map(|p| p.name.clone()).collect();
        self.stmts(body, false);
        std::mem::take(&mut self.sum)
    }
}

fn analyze<'a>(env: &'a Env<'a>) -> Walk<'a> {
    let mut w = Walk {
        env,
        sums: env.fns.keys().map(|n| (n.clone(), Sum::default())).collect(),
        sum: Sum::default(),
        db: HashSet::new(),
        threads: HashSet::new(),
        consts: HashMap::new(),
        vars: HashSet::new(),
        served: Cols::default(),
        open: false,
        sends: false,
    };
    // Podsumowania tylko rosną, więc pętla się kończy. To samo served i open.
    loop {
        let mut changed = false;
        for (name, info) in &env.fns {
            let Some((d, _)) = info.imp else { continue };
            let Some(body) = &d.body else { continue };
            let sum = w.func(d, body);
            if w.sums[name] != sum {
                w.sums.insert(name.clone(), sum);
                changed = true;
            }
        }
        if !changed {
            return w;
        }
    }
}

fn has_server(project: &Project) -> bool {
    project.toml.get("resources").into_iter().flatten().any(|e| e.value.str("type") == Some("Server"))
}

// None: program nie ma serwera albo niczego nie wysyła.
fn result(project: &Project, w: &Walk) -> Option<Cols> {
    (has_server(project) && w.sends).then(|| Cols { all: w.open || w.served.all, names: w.served.names.clone() })
}

// Pole `late` zasobu Server: posortowane nazwy albo samo "*", gdy to może być każda kolekcja.
pub fn of(project: &Project, env: &Env) -> Option<Vec<String>> {
    if !has_server(project) {
        return None;
    }
    let cols = result(project, &analyze(env))?;
    Some(if cols.all { vec!["*".into()] } else { cols.names.into_iter().collect() })
}

// sowa dump late: podsumowania funkcji, które coś wysyłają albo zapisują, i wynik.
pub fn dump(project: &Project, env: &Env) -> String {
    let w = analyze(env);
    let mut out = String::new();
    for (name, s) in &w.sums {
        if *s != Sum::default() {
            let sends = if s.sends { "tak" } else { "nie" };
            out += &format!("{name}: wysyła {sends}, zapisuje {}, po wysłaniu {}\n", s.writes.show(), s.late.show());
        }
    }
    out += &format!("serve: {}\n", w.served.show());
    if w.open {
        out += "nie wiadomo, co się wykona\n";
    }
    out += &match result(project, &w) {
        None => "wynik: nie dotyczy\n".into(),
        Some(c) if c.all => "wynik: *\n".to_string(),
        Some(c) => format!("wynik: {}\n", c.show()),
    };
    out
}
