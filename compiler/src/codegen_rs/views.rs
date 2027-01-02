// Pętla, która tylko czyta elementy listy (`at`, `len`) albo je podmienia (`xs = replace_at(xs, i, x)`):
// przed pętlą lista staje się wycinkiem o tej samej nazwie, więc w środku nie trzeba co obrót zaglądać
// do licznika referencji ani do adresu elementów. Kod w pętli jest ten sam, bo at_ i byte_at biorą wycinek.

use super::*;

// Ile razy wyrażenie czyta n jako listę w at(n, …) i len(n). Reszty odczytów tu nie ma.
fn peeks(e: &Expr, n: &str) -> usize {
    match &e.kind {
        ExprKind::Call { name, args } => {
            let list = (name == "at" || name == "len") && args.iter().all(|a| a.name.is_none());
            args.iter()
                .enumerate()
                .map(|(i, a)| match &a.value.kind {
                    ExprKind::Ident(x) => usize::from(list && i == 0 && x == n),
                    _ => peeks(&a.value, n),
                })
                .sum()
        }
        ExprKind::List(xs) => xs.iter().map(|x| peeks(x, n)).sum(),
        ExprKind::Field { obj, .. } => peeks(obj, n),
        ExprKind::Bin { l, r, .. } => peeks(l, n) + peeks(r, n),
        ExprKind::Not(x) | ExprKind::Neg(x) => peeks(x, n),
        ExprKind::With { e, fields } => peeks(e, n) + fields.iter().map(|(_, x)| peeks(x, n)).sum::<usize>(),
        _ => 0,
    }
}

// `n = replace_at(n, i, x)`: i oraz x.
pub(super) fn replaced<'a>(name: &str, e: &'a Expr) -> Option<(&'a Expr, &'a Expr)> {
    let ExprKind::Call { name: f, args } = &e.kind else { return None };
    match &args[..] {
        [xs, i, x] if f == "replace_at" && args.iter().all(|a| a.name.is_none()) => {
            matches!(&xs.value.kind, ExprKind::Ident(n) if n == name).then_some((&i.value, &x.value))
        }
        _ => None,
    }
}

// Odczyty n w bloku, które wycinek obsłuży, i liczba podmian. None, gdy blok zmienia n inaczej.
fn uses(ss: &[Stmt], n: &str) -> Option<(usize, usize)> {
    let mut sum = (0, 0);
    let mut add = |x: (usize, usize)| sum = (sum.0 + x.0, sum.1 + x.1);
    for s in ss {
        match s {
            Stmt::Set { name, expr, .. } if name == n => {
                let (i, x) = replaced(n, expr)?;
                add((1 + peeks(i, n) + peeks(x, n), 1));
            }
            Stmt::Set { expr: e, .. } | Stmt::Expr { expr: e, .. } | Stmt::Return { expr: Some(e), .. } => add((peeks(e, n), 0)),
            Stmt::Return { expr: None, .. } => {}
            Stmt::If { cond, then, els, .. } => {
                add((peeks(cond, n), 0));
                add(uses(then, n)?);
                if let Some(b) = els {
                    add(uses(b, n)?);
                }
            }
            Stmt::While { cond, body, .. } => {
                add((peeks(cond, n), 0));
                add(uses(body, n)?);
            }
            Stmt::For { iter, body, .. } => {
                add((peeks(iter, n), 0));
                add(uses(body, n)?);
            }
            _ => {}
        }
    }
    Some(sum)
}

impl Gen<'_> {
    // Listy, które pętla może czytać przez wycinek: nazwa, typ elementu i czy je zmienia.
    pub(super) fn views(&self, cond: &Expr, body: &[Stmt], cx: &Cx) -> Vec<(String, String, bool)> {
        if self.mut_on || cx.par.is_some() || ["len", "at", "replace_at"].iter().any(|f| self.env.fns.contains_key(*f)) {
            return vec![];
        }
        let mut names: Vec<String> = block_names(body).into_iter().collect();
        names.sort();
        let mut out = vec![];
        for n in names {
            let Some((rt, k)) = cx.get(&n) else { continue };
            let el = match &rt {
                Rt::Bytes => "u8".to_string(),
                Rt::List(t) if t.copy() => t.rs(),
                _ => continue,
            };
            let Some((seen, sets)) = uses(body, &n) else { continue };
            if cx.views.contains_key(&n) || k == REF && sets > 0 {
                continue;
            }
            // Wycinek do zmiany kopiuje listę, którą trzyma ktoś jeszcze, więc bierze się go tylko wtedy,
            // gdy pierwszy obrót i tak ją podmieni.
            let first = || body.iter().any(|s| matches!(s, Stmt::Set { name, .. } if *name == n));
            let in_cond = peeks(cond, &n);
            if sets > 0 && (!first() || expr_names(cond).contains(&n)) || seen + in_cond != reads_of(cond, body, &n) {
                continue;
            }
            out.push((n, el, sets > 0));
        }
        out
    }

    // `for x in xs`, które podmienia elementy innej listy. Krótkie ciało jest zapisane dwa razy: dla ósemek
    // i dla reszty. Podmiana może skończyć się błędem, a pętli z wyjściem w środku Rust sam nie rozwija.
    pub(super) fn for_views(&mut self, s: &Stmt, it: &str, irt: &Rt, cx: &mut Cx, ind: usize) -> Option<String> {
        let (Stmt::For { var, iter, body, .. }, Rt::List(et)) = (s, irt) else { return None };
        if irt.strs() || et.dynamic() || ["chars_(", "split_("].iter().any(|f| it.starts_with(f)) {
            return None;
        }
        let views = self.views(iter, body, cx);
        if !views.iter().any(|x| x.2) || views.iter().any(|x| x.0 == *var) {
            return None;
        }
        let (pad, all, t) = ("    ".repeat(ind), cx.tmp(), cx.tmp());
        // Pusta lista nie ma obrotu, który by coś podmienił, więc nie ma też po co robić kopii.
        let mut out = format!("{pad}{{\n{pad}let {all}: &[{}] = &({it});\n{pad}if !{all}.is_empty() {{\n", et.rs());
        for (n, el, sets) in &views {
            let x = v(n);
            match sets {
                true => writeln!(out, "{pad}let {x}: &mut [{el}] = view_mut(&mut {x});").unwrap(),
                false => writeln!(out, "{pad}let {x}: &[{el}] = view(&{x});").unwrap(),
            }
            cx.views.insert(n.clone(), *sets);
        }
        let mut code = String::new();
        self.for_body(s, var, &t, et, false, body, cx, &mut code, ind);
        for (n, ..) in &views {
            cx.views.remove(n);
        }
        if par::heavy(body, self.env) || code.len() > 1500 {
            write!(out, "{pad}for {t} in {all}.iter() {{\n{code}{pad}}}\n").unwrap();
        } else {
            write!(out, "{pad}for eight in {all}.chunks_exact(8) {{ for {t} in eight {{\n{code}{pad}}} }}\n").unwrap();
            write!(out, "{pad}for {t} in {all}.chunks_exact(8).remainder() {{\n{code}{pad}}}\n").unwrap();
        }
        write!(out, "{pad}}}\n{pad}}}\n").unwrap();
        Some(out)
    }

    // Podmiana elementu przez wycinek. None: zmienna nie jest wycinkiem do zmiany.
    pub(super) fn set_view(&mut self, name: &str, expr: &Expr, cx: &mut Cx) -> Option<String> {
        if cx.views.get(name) != Some(&true) {
            return None;
        }
        let (i, x) = replaced(name, expr)?;
        let (rt, key) = cx.get(name)?;
        let ((i, it), (x, xt)) = (self.ex(i, cx), self.ex(x, cx));
        let (f, el) = match &rt {
            Rt::Bytes => ("bset_in", Rt::Int),
            Rt::List(t) => ("lset_in", (**t).clone()),
            _ => return None,
        };
        // Element innego typu zmienia typ listy, a wtedy cały kod funkcji powstaje jeszcze raz.
        cx.observe(key, &if rt == Rt::Bytes { rt.clone() } else { Rt::List(Box::new(join(&el, &xt))) });
        let (a, b) = (cx.tmp(), cx.tmp());
        Some(format!("let {a} = {}; let {b} = {}; {f}({}, {a}, {b})?;", coerce(i, &it, &Rt::Int), coerce(x, &xt, &el), v(name)))
    }
}
