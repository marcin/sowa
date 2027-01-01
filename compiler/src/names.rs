// Użycia nazw w kodzie i w testach: nieznane nazwy, typy i funkcje, brakujące argumenty, `try` i warunki
// typów. Resztę błędów znajduje check.rs.

use crate::ast::*;
use crate::cases::cases;
use crate::env::*;
use crate::project::Project;
use crate::runtime::{pl, tr};
use std::collections::HashSet;

struct Uses<'a> {
    env: &'a Env<'a>,
    found: Vec<Diag>,
    file: String,
    scopes: Vec<HashSet<String>>,
    // Warunek typu: nie ma w nim wywołań funkcji użytkownika, metod, lambd, `or` ani `try`.
    in_cond: bool,
    // Kroki testu: tylko tu działa run_main.
    in_test: bool,
    // Parametr, którego typ jest teraz sprawdzany. W swoim warunku to value, a nie nazwa.
    param: String,
}

// Typy i treści funkcji, także z bibliotek.
pub fn uses(env: &Env) -> Vec<Diag> {
    let mut u = Uses::new(env);
    for (t, f) in env.types.values() {
        u.place(&f.path, false);
        match &t.body {
            TypeBody::Record(fields) => u.fields(fields),
            TypeBody::Rhs(terms) => terms.iter().for_each(|x| u.term(x)),
        }
    }
    for info in env.fns.values() {
        let Some(body) = info.body() else { continue };
        let (d, f) = info.imp.unwrap();
        u.place(&f.path, false);
        d.params.iter().for_each(|p| u.param(p));
        d.ret.iter().for_each(|t| u.ty(t));
        u.steps(body);
    }
    u.found
}

// Przykłady, property, proof, bloki `test` i bloki sowa z dokumentacji. `given` to nazwy z [resources.test].
pub fn test_uses(p: &Project, env: &Env, given: &[String]) -> Vec<Diag> {
    let mut u = Uses::new(env);
    // Warunek wyniku sprawdza już uses.
    for c in cases(env, p).iter().filter(|c| c.kind != "result") {
        u.place(&c.file, !c.random());
        // Typ może odwoływać się do wcześniejszych parametrów.
        c.params.iter().for_each(|p| u.param(p));
        given.iter().for_each(|n| u.declare(n));
        u.steps(c.stmts);
    }
    let bad = p.docs.iter().flat_map(|m| &m.stmts).filter_map(|s| s.as_ref().err());
    u.found.extend(bad.cloned());
    u.found
}

impl<'a> Uses<'a> {
    fn new(env: &'a Env<'a>) -> Uses<'a> {
        Uses { env, found: vec![], file: String::new(), scopes: vec![], in_cond: false, in_test: false, param: String::new() }
    }

    fn place(&mut self, file: &str, in_test: bool) {
        self.file = file.to_string();
        self.scopes = vec![HashSet::new()];
        self.in_test = in_test;
    }

    fn has(&self, n: &str) -> bool {
        self.scopes.iter().any(|s| s.contains(n))
    }

    fn declare(&mut self, n: &str) {
        self.scopes.last_mut().unwrap().insert(n.to_string());
    }

    fn err(&mut self, line: usize, msg: impl Into<String>) {
        self.found.push(Diag::new(&self.file, line, msg));
    }

    // ---------- typy ----------

    fn param(&mut self, p: &Param) {
        self.param.clone_from(&p.name);
        self.ty(&p.ty);
        self.param.clear();
        self.declare(&p.name);
    }

    fn fields(&mut self, fields: &[Field]) {
        fields.iter().for_each(|f| self.ty(&f.ty));
    }

    fn term(&mut self, t: &TypeExpr) {
        let TypeExpr::Name { name, fields, .. } = t else { return };
        if self.env.is_type(name) {
            self.ty(t);
        } else if let Some(fs) = fields {
            self.fields(fs);
        }
    }

    fn ty(&mut self, t: &TypeExpr) {
        let (name, args, cond, line) = match t {
            TypeExpr::Union(v) => return v.iter().for_each(|x| self.ty(x)),
            TypeExpr::Name { name, args, cond, line, .. } => (name, args, cond, *line),
        };
        if !self.env.is_type(name) && !self.env.variants.contains_key(name) {
            let hint = crate::dirs::type_hint(self.env, name);
            self.err(line, t!("unknown type {}{}", "nieznany typ {}{}", name, hint));
        }
        args.iter().for_each(|a| self.ty(a));
        let Some(c) = cond else { return };
        if self.has(VALUE) && crate::moves::expr_names(c).contains(VALUE) {
            self.err(line, tr("in a type condition `value` is the value being checked; give the other `value` a different name", "w warunku typu `value` to sprawdzana wartość; drugie `value` nazwij inaczej"));
        }
        let was = std::mem::replace(&mut self.in_cond, true);
        self.scopes.push(HashSet::new());
        self.declare(VALUE);
        self.expr(c);
        self.scopes.pop();
        self.in_cond = was;
    }

    // ---------- instrukcje ----------

    fn steps(&mut self, stmts: &[Stmt]) {
        stmts.iter().for_each(|s| self.stmt(s));
    }

    fn block(&mut self, stmts: &[Stmt]) {
        self.scopes.push(HashSet::new());
        self.steps(stmts);
        self.scopes.pop();
    }

    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Set { name, expr, .. } => {
                self.expr(expr);
                self.declare(name);
            }
            Stmt::Return { expr, .. } => expr.iter().for_each(|e| self.expr(e)),
            Stmt::Expr { expr, .. } => self.expr(expr),
            Stmt::If { cond, then, els, .. } => {
                self.expr(cond);
                self.block(then);
                els.iter().for_each(|e| self.block(e));
            }
            Stmt::While { cond, body, .. } => {
                self.expr(cond);
                self.block(body);
            }
            Stmt::For { var, iter, body, .. } => {
                self.expr(iter);
                self.scopes.push(HashSet::new());
                self.declare(var);
                self.steps(body);
                self.scopes.pop();
            }
            Stmt::Match { subjects, arms, .. } => {
                subjects.iter().for_each(|x| self.expr(x));
                for arm in arms {
                    self.scopes.push(HashSet::new());
                    if !matches!(arm.pats[..], [Pat::Wild]) {
                        if arm.pats.len() != subjects.len() {
                            self.err(arm.line, t!("the branch has {} patterns, and match has {} values", "gałąź ma {} wzorców, a match {} wartości", arm.pats.len(), subjects.len()));
                        }
                        arm.pats.iter().take(subjects.len()).for_each(|p| self.pat(p));
                    }
                    self.steps(&arm.body);
                    self.scopes.pop();
                }
            }
        }
    }

    fn pat(&mut self, p: &Pat) {
        match p {
            Pat::Wild | Pat::Str(_) => {}
            Pat::Bind(n) => self.declare(n),
            Pat::List(ps) => ps.iter().for_each(|p| self.pat(p)),
            Pat::Name { name, bind } => {
                if !self.env.variants.contains_key(name) && !self.env.is_type(name) {
                    self.err(0, t!("unknown variant or type {} in the pattern", "nieznany wariant albo typ {} we wzorcu", name));
                }
                bind.iter().for_each(|b| self.declare(b));
            }
        }
    }

    // ---------- wyrażenia ----------

    fn args(&mut self, args: &[Arg]) {
        args.iter().for_each(|a| self.expr(&a.value));
    }

    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Int(_) | ExprKind::Dec(_) | ExprKind::Float(_) | ExprKind::Str(_) | ExprKind::Bool(_) => {}
            ExprKind::Html(segs) => {
                for s in segs {
                    if let HtmlSeg::Expr(x) = s {
                        self.expr(x);
                    }
                }
            }
            ExprKind::Ident(n) => self.name(n, e.line),
            ExprKind::List(xs) => xs.iter().for_each(|x| self.expr(x)),
            ExprKind::Call { name, args } => self.call(name, args, e.line),
            ExprKind::Method { obj, targs, args, .. } => {
                if self.in_cond {
                    self.err(e.line, tr("a type condition cannot have method calls", "w warunku typu nie ma wywołań metod"));
                }
                self.expr(obj);
                self.args(args);
                targs.iter().for_each(|t| self.ty(t));
            }
            ExprKind::Field { obj, .. } => self.expr(obj),
            ExprKind::Bin { l, r, .. } => {
                self.expr(l);
                self.expr(r);
            }
            ExprKind::Not(x) | ExprKind::Neg(x) => self.expr(x),
            ExprKind::Is { e: x, ty, .. } => {
                self.expr(x);
                self.ty(ty);
            }
            ExprKind::As { e: x, ty, alt } => {
                self.expr(x);
                self.ty(ty);
                let Some(alt) = alt.as_deref() else { return };
                if self.in_cond {
                    self.err(e.line, tr("a type condition cannot have `or`", "w warunku typu nie ma `or`"));
                }
                match alt {
                    Alt::Value(x) => self.expr(x),
                    Alt::Return(x) => x.iter().for_each(|x| self.expr(x)),
                    Alt::Block(stmts) => self.block(stmts),
                }
            }
            ExprKind::With { e: x, fields } => {
                self.expr(x);
                fields.iter().for_each(|(_, x)| self.expr(x));
            }
            ExprKind::Lambda { param, body } => {
                if self.in_cond {
                    self.err(e.line, tr("a type condition cannot have lambdas", "w warunku typu nie ma lambd"));
                }
                self.scopes.push(HashSet::new());
                self.declare(param);
                match body {
                    LambdaBody::Expr(x) => self.expr(x),
                    LambdaBody::Block(stmts) => self.steps(stmts),
                }
                self.scopes.pop();
            }
            ExprKind::Try(x) => self.try_(x, e.line),
        }
    }

    fn name(&mut self, n: &str, line: usize) {
        if self.has(n) || self.env.variants.contains_key(n) {
            return;
        }
        let hint = match n {
            own if own == self.param => tr("; in the type of a parameter its value is called `value`", "; w typie parametru jego wartość nazywa się `value`"),
            "break" => tr("; there is no break: move the loop to a function and leave it with return", "; nie ma break: przenieś pętlę do funkcji i wyjdź z niej przez return"),
            "continue" => tr("; there is no continue: put the rest of the loop under if", "; nie ma continue: resztę pętli włóż pod if"),
            "NaN" => tr("; there is no NaN or infinity", "; nie ma NaN ani nieskończoności"),
            "rust" => tr("; only Rust libraries from [libraries] have the prefix rust.", "; przedrostek rust. mają tylko biblioteki w Ruście z [libraries]"),
            _ if self.env.fns.keys().any(|k| crate::library::split(k).is_some_and(|(l, _)| l.strip_prefix("rust.") == Some(n))) => {
                &t!("; this is a Rust library, so write rust.{}", "; to biblioteka w Ruście, więc napisz rust.{}", n)
            }
            _ => &crate::dirs::hint(n, self.env.variants.keys()),
        };
        self.err(line, t!("unknown name {}{}", "nieznana nazwa {}{}", n, hint));
    }

    fn try_(&mut self, x: &Expr, line: usize) {
        if self.in_cond {
            return self.err(line, tr("a type condition cannot have `try`", "w warunku typu nie ma `try`"));
        }
        let rest = self.env.try_rest(x);
        if !rest.is_empty() {
            // Warunki w typie błędu nie mogą odwoływać się do parametrów wołanej funkcji.
            rest.iter().for_each(|t| self.ty(t));
            return self.expr(x);
        }
        let ExprKind::Call { name, .. } = &x.kind else {
            return self.err(line, tr("`try` stands only before a function call or a permission method with errors",
                "`try` stoi tylko przed wywołaniem funkcji albo metodą uprawnienia z błędami"));
        };
        let told = self.found.len();
        self.expr(x);
        // O nieznanej funkcji mówi już samo wywołanie.
        if self.found.len() == told {
            self.err(line, t!("`try`: the result {} has no error variants", "`try`: wynik {} nie ma wariantów błędu", name));
        }
    }

    fn run_main(&mut self, args: &[Arg], line: usize) {
        for (i, a) in args.iter().enumerate() {
            self.expr(&a.value);
            let known = a.name.as_deref().is_some_and(|n| RUN_MAIN_ARGS.iter().any(|(k, _)| *k == n));
            if !known || args[..i].iter().any(|b| b.name == a.name) {
                self.err(line, tr("run_main takes at most args and input, with names: run_main(args: [\"file.txt\"], input: \"Marta\\n\")",
                    "run_main bierze najwyżej args i input, z nazwami: run_main(args: [\"plik.txt\"], input: \"Marta\\n\")"));
                break;
            }
        }
        if !self.in_test {
            self.err(line, tr("run_main runs the program only in tests: in example, in a `test` block and in a sowa block in docs/",
                "run_main uruchamia program tylko w testach: w example, w bloku `test` i w bloku sowa w docs/"));
        }
    }

    fn call(&mut self, name: &str, args: &[Arg], line: usize) {
        let env = self.env;
        if let Some(info) = env.fns.get(name) {
            if self.in_cond {
                return self.err(line, t!("a type condition cannot call the function {}: conditions are pure and simple", "warunek typu nie może wołać funkcji {}: warunki są czyste i proste", name));
            }
            return self.fn_call(name, &info.decl().params, args, line);
        }
        if env.record_fields(name).is_some() || env.variant_fields(name).is_some() {
            return self.args(args);
        }
        if name == RUN_MAIN {
            return self.run_main(args, line);
        }
        // Wywołanie z ciała, które rustlib.rs dopisuje bibliotece w Ruście.
        if name.starts_with(crate::rustlib::CALL) {
            return;
        }
        if let Some((_, lambda)) = builtin_fn(name) {
            self.args(args);
            if lambda && self.in_cond {
                self.err(line, t!("a type condition cannot have {}", "w warunku typu nie ma {}", name));
            }
            return;
        }
        let hint = match name {
            "print" | "println" => tr("; terminal.write(…) writes text, and terminal: Terminal must be a function parameter",
                "; tekst wypisuje terminal.write(…), a terminal: Terminal musi być parametrem funkcji"),
            "float" => tr("; to_float(n) converts an Int, and parse_float(s) a text", "; Int zamienia to_float(n), a napis parse_float(s)"),
            "int" => tr("; floor(x) converts a Float to Int, and parse_int(s) a text", "; Float na Int zamienia floor(x), a napis parse_int(s)"),
            "str" => tr("; to_string(x) makes a text from a value", "; napis z wartości robi to_string(x)"),
            "Map" | "dict" | "HashMap" => tr("; an empty map is empty_map()", "; pusty słownik to empty_map()"),
            _ => &crate::dirs::hint(name, env.fns.keys().chain(env.types.keys()).chain(env.variants.keys())),
        };
        self.err(line, t!("unknown function {}{}", "nieznana funkcja {}{}", name, hint));
    }

    fn fn_call(&mut self, name: &str, params: &[Param], args: &[Arg], line: usize) {
        let mut given = vec![false; params.len()];
        let mut next = 0;
        for a in args {
            self.expr(&a.value);
            match &a.name {
                Some(n) => match params.iter().position(|p| &p.name == n) {
                    Some(k) => given[k] = true,
                    None => self.err(line, t!("{} has no parameter {}", "{} nie ma parametru {}", name, n)),
                },
                None => {
                    match given.get_mut(next) {
                        Some(x) => *x = true,
                        None => self.err(line, t!("too many arguments for {}", "za dużo argumentów dla {}", name)),
                    }
                    next += 1;
                }
            }
        }
        for (p, _) in params.iter().zip(&given).filter(|(_, given)| !**given) {
            self.err(line, t!("missing argument {} for {}", "brak argumentu {} dla {}", p.name, name));
        }
    }
}
