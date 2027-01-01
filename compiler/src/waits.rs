// W `db.transaction` nie wolno czekać na Http, Mailer, Tcp ani `clock.sleep`: transakcja trzyma całą bazę, więc
// czekałyby z nią wszystkie inne żądania serwera. Liczy się też czekanie w funkcji, którą transakcja woła,
// i w lambdzie ze zmiennej.
//
// Uprawnienie może być tylko parametrem i nic go nie przesłania, więc wystarczy typ parametru. Lambdy schowanej
// w liście analiza nie śledzi: taki program działa, tylko serwer wtedy czeka.

use crate::ast::*;
use crate::check::expr_exprs;
use crate::env::Env;
use crate::runtime::{pl, tr};
use std::collections::HashMap;

pub fn check(env: &Env) -> Vec<Diag> {
    // Funkcja bez tych uprawnień ani nie czeka, ani nie ma transakcji.
    let ours = |d: &FnDecl| d.params.iter().any(|p| cap(&p.ty) == Some("Db") || cap(&p.ty).is_some_and(|c| !waiting(c).is_empty()));
    let fns: Vec<_> = env.fns.iter().filter_map(|(n, i)| i.imp.map(|(d, f)| (n.as_str(), d, f))).filter(|x| ours(x.1)).collect();
    let Some(&(name, owner, file)) = fns.first() else { return vec![] };
    let mut w = Walk { waits: HashMap::new(), name, owner, file, inside: None, what: None, errs: vec![] };
    // `waits` tylko rośnie, więc pętla się kończy, a błędy z ostatniego przejścia są pełne.
    loop {
        let before = w.waits.len();
        w.errs.clear();
        for &(name, d, f) in &fns {
            (w.name, w.owner, w.file) = (name, d, f);
            w.stmts(d.body.as_deref().unwrap_or_default());
            if let Some(what) = w.what.take() {
                w.waits.entry(name.into()).or_insert(what);
            }
        }
        if w.waits.len() == before {
            return w.errs;
        }
    }
}

fn cap(t: &TypeExpr) -> Option<&str> {
    if let TypeExpr::Name { name, .. } = t { Some(name) } else { None }
}

// Metody, które czekają.
fn waiting(cap: &str) -> &'static [&'static str] {
    match cap {
        "Http" => &["get", "post", "put", "patch", "delete"],
        "Mailer" => &["send"],
        "Tcp" => &["open", "start_tls", "push", "ask", "more"],
        "Clock" => &["sleep"],
        _ => &[],
    }
}

struct Walk<'a> {
    // Na co czeka funkcja albo lambda ze zmiennej (`funkcja zmienna`), np. "api.post".
    waits: HashMap<String, String>,
    // Funkcja, po której teraz idziemy.
    name: &'a str,
    owner: &'a FnDecl,
    file: &'a SourceFile,
    // Transakcja, w której stoi kod, np. "db.transaction".
    inside: Option<String>,
    // Pierwsze czekanie w tym, po czym teraz idziemy.
    what: Option<String>,
    errs: Vec<Diag>,
}

impl Walk<'_> {
    fn var(&self, name: &str) -> String {
        format!("{} {}", self.name, name)
    }

    // by: funkcja albo zmienna, przez którą program czeka.
    fn found(&mut self, line: usize, by: Option<&str>, what: String) {
        if let Some(tx) = &self.inside {
            let start = match by {
                Some(n) => t!("{n} in {tx} calls {what}", "{n} w {tx} wywołuje {what}"),
                None => t!("{what} in {tx}", "{what} w {tx}"),
            };
            let why = if what.ends_with(".sleep") {
                tr("the whole database would wait with the program; wait before or after the transaction", "cała baza czekałaby razem z programem; poczekaj przed transakcją albo po niej")
            } else {
                tr("the whole database would wait for another server; do it before or after the transaction", "cała baza czekałaby na odpowiedź obcego serwera; zrób to przed transakcją albo po niej")
            };
            self.errs.push(Diag::new(&self.file.path, line, format!("{start}: {why}")));
        }
        self.what.get_or_insert(what);
    }

    fn stmts(&mut self, b: &[Stmt]) {
        for s in b {
            match s {
                Stmt::Set { name, expr, .. } => self.set(name, expr),
                Stmt::Expr { expr, .. } | Stmt::Return { expr: Some(expr), .. } => self.expr(expr),
                Stmt::Return { expr: None, .. } => {}
                Stmt::If { cond, then, els, .. } => {
                    self.expr(cond);
                    self.stmts(then);
                    self.stmts(els.as_deref().unwrap_or_default());
                }
                Stmt::While { cond: x, body, .. } | Stmt::For { iter: x, body, .. } => {
                    self.expr(x);
                    self.stmts(body);
                }
                Stmt::Match { subjects, arms, .. } => {
                    subjects.iter().for_each(|x| self.expr(x));
                    arms.iter().for_each(|a| self.stmts(&a.body));
                }
            }
        }
    }

    fn set(&mut self, name: &str, value: &Expr) {
        let before = self.what.take();
        self.expr(value);
        // Lambda z wnętrza transakcji ma już swój błąd.
        if let (Some(what), None, ExprKind::Lambda { .. } | ExprKind::Ident(_)) = (&self.what, &self.inside, &value.kind) {
            self.waits.entry(self.var(name)).or_insert(what.clone());
        }
        self.what = before.or(self.what.take());
    }

    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Ident(n) => {
                if let Some(what) = self.waits.get(&self.var(n)).cloned() {
                    self.found(e.line, Some(n), what);
                }
            }
            ExprKind::Call { name, args } => {
                if let Some(what) = self.waits.get(name).cloned() {
                    self.found(e.line, Some(name), what);
                }
                args.iter().for_each(|a| self.expr(&a.value));
            }
            ExprKind::Method { obj, name, args, .. } => {
                self.expr(obj);
                let outer = self.inside.clone();
                if let ExprKind::Ident(n) = &obj.kind {
                    let what = format!("{n}.{name}");
                    let of = self.owner.params.iter().find(|p| p.name == *n).and_then(|p| cap(&p.ty));
                    if of.is_some_and(|c| waiting(c).contains(&name.as_str())) {
                        self.found(e.line, None, what);
                    } else if name == "transaction" && outer.is_none() {
                        self.inside = Some(what);
                    }
                }
                args.iter().for_each(|a| self.expr(&a.value));
                self.inside = outer;
            }
            ExprKind::Lambda { body: LambdaBody::Block(b), .. } => self.stmts(b),
            ExprKind::As { e, alt, .. } => {
                self.expr(e);
                match alt.as_deref() {
                    Some(Alt::Value(x) | Alt::Return(Some(x))) => self.expr(x),
                    Some(Alt::Block(b)) => self.stmts(b),
                    _ => {}
                }
            }
            // W pozostałych są tylko wyrażenia.
            _ => {
                let mut top = true;
                expr_exprs(e, &mut |x| {
                    if !std::mem::take(&mut top) {
                        self.expr(x);
                        return false;
                    }
                    true
                });
            }
        }
    }
}
