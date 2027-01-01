// `only = [...]` przy zasobie w sowa.toml: w których modułach wolno wywołać jego metodę. Przekazać zasób
// dalej może każdy. Uprawnienie idzie tylko przez parametry i nie ma drugiej nazwy, więc wystarczy przejść
// od main za argumentami wywołań.

use crate::runtime::pl;
use crate::ast::*;
use crate::check::{expr_exprs, param_of, stmt_exprs};
use crate::codegen::is_cap;
use crate::env::Env;
use crate::library::split;
use crate::project::Project;
use crate::toml::Value;
use std::collections::BTreeSet;

pub fn check(p: &Project, env: &Env) -> Vec<Diag> {
    let mut out = vec![];
    for e in p.toml.get("resources.test").into_iter().flatten().filter(|e| e.value.get("only").is_some()) {
        out.push(Diag::new("sowa.toml", e.line, t!("[resources.test] {}: only works only in [resources]", "[resources.test] {}: only działa tylko w [resources]", e.key)));
    }
    let known: BTreeSet<&str> = p.files.iter().filter(|f| !f.is_test).map(|f| f.module.as_str()).chain(p.libs.iter().map(|l| l.name.as_str())).collect();
    for e in p.toml.get("resources").into_iter().flatten() {
        let Some(v) = e.value.get("only") else { continue };
        let Some(only) = modules(v) else {
            let m = t!("[resources] {}: only must be a list of modules, e.g. [\"main\"]", "[resources] {}: only musi być listą modułów, np. [\"main\"]", e.key);
            out.push(Diag::new("sowa.toml", e.line, m));
            continue;
        };
        for m in only.iter().filter(|m| !known.contains(*m)) {
            let m = t!("[resources] {}: only: there is no module {}; a module is a path in {}/ without the extension",
                "[resources] {}: only: nie ma modułu {}; moduł to ścieżka w {}/ bez rozszerzenia", e.key, m, p.src_dir);
            out.push(Diag::new("sowa.toml", e.line, m));
        }
        let mut flow = Flow { env, resource: &e.key, only: &only, next: vec![("main", &e.key)], out: &mut out };
        // Lista rośnie w trakcie przejścia, a para (funkcja, parametr) stoi na niej raz.
        let mut i = 0;
        while let Some(&(name, param)) = flow.next.get(i) {
            flow.function(name, param);
            i += 1;
        }
    }
    out
}

fn modules(v: &Value) -> Option<Vec<&str>> {
    let Value::List(xs) = v else { return None };
    if xs.is_empty() {
        return None;
    }
    xs.iter().map(|x| if let Value::Str(s) = x { Some(s.as_str()) } else { None }).collect()
}

struct Flow<'a, 'o> {
    env: &'a Env<'a>,
    resource: &'a str,
    only: &'o [&'a str],
    next: Vec<(&'a str, &'a str)>,
    out: &'o mut Vec<Diag>,
}

impl<'a> Flow<'a, '_> {
    fn function(&mut self, name: &str, param: &'a str) {
        let Some((d, f)) = self.env.fns.get(name).and_then(|i| i.imp) else { return };
        for s in d.body.iter().flatten() {
            stmt_exprs(s, &mut |e| self.expr(e, f, &[param]));
        }
    }

    // names to nazwy zasobu w tym miejscu: parametr funkcji i `tx` z transaction. Wynik: czy wejść głębiej.
    fn expr(&mut self, e: &'a Expr, f: &'a SourceFile, names: &[&'a str]) -> bool {
        let named = |e: &'a Expr| match &e.kind {
            ExprKind::Ident(n) if names.contains(&n.as_str()) => Some(n.as_str()),
            _ => None,
        };
        match &e.kind {
            ExprKind::Method { obj, name, args, .. } => {
                let Some(n) = named(obj) else { return true };
                // Biblioteka liczy się cała, pod nazwą, która stoi w kodzie przed kropką.
                let module = if f.is_lib { split(&f.module).map_or("", |(lib, _)| lib) } else { &f.module };
                if !self.only.contains(&module) {
                    let m = t!(
                        "{}.{}: resource {} can be used only in {} (only in sowa.toml), and this is module {}; call a function from there and pass it {}",
                            "{}.{}: zasobu {} można używać tylko w {} (only w sowa.toml), a to moduł {}; wywołaj funkcję stamtąd i przekaż jej {}",
                        n,
                        name,
                        self.resource,
                        self.only.join(", "),
                        module,
                        n
                    );
                    self.out.push(Diag::new(&f.path, e.line, m));
                }
                if name != "transaction" {
                    return true;
                }
                for a in args {
                    let mut inner = names.to_vec();
                    if let ExprKind::Lambda { param, .. } = &a.value.kind {
                        inner.push(param);
                    }
                    expr_exprs(&a.value, &mut |e| self.expr(e, f, &inner));
                }
                false
            }
            ExprKind::Call { name, args } => {
                if let Some((name, i)) = self.env.fns.get_key_value(name) {
                    for (k, a) in args.iter().enumerate() {
                        let Some(p) = param_of(&i.decl().params, args, k) else { continue };
                        let step = (name.as_str(), p.name.as_str());
                        if named(&a.value).is_some() && is_cap(&p.ty) && !self.next.contains(&step) {
                            self.next.push(step);
                        }
                    }
                }
                true
            }
            _ => true,
        }
    }
}
