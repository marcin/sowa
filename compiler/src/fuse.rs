// Łączy pętlę, która buduje listę, z pętlą, która raz po tej liście przechodzi. Zamiast
//
//   lines = read_lines(text)
//   for line in lines
//     ...
//
// powstaje jedna pętla z ciałem read_lines, w której `out = out + [x]` to `line = x` i dalsze `...`.
//
// Funkcja dostaje drugą wersję, `nazwa__fused`, a pierwsza zostaje bez zmian. Program woła najpierw tę
// drugą, a gdy skończy się ona błędem, liczy wszystko od nowa pierwszą. Obie są czyste (uprawnienia to
// parametry), więc komunikat błędu jest zawsze taki jak bez łączenia, choć kolejność działań jest inna.

use crate::ast::*;
use crate::codegen::is_cap;
use crate::project::Project;
use crate::moves::{assigned, binders, block_names, expr_names};
use std::collections::{HashMap, HashSet};

pub const TAIL: &str = "__fused";
// Ciało pętli trafia w każde miejsce, w którym funkcja dopisuje do listy.
const MOST_SITES: usize = 3;
const MOST_STMTS: usize = 40;
// Ile razy z rzędu łączyć w jednej funkcji.
const ROUNDS: usize = 4;

// Pliki projektu i bibliotek z dodanymi wersjami funkcji.
pub fn fused(p: &Project) -> (Vec<SourceFile>, Vec<SourceFile>) {
    let (mut files, mut libs) = (p.files.clone(), p.lib_files.clone());
    add(&mut [&mut files, &mut libs]);
    (files, libs)
}

fn add(files: &mut [&mut Vec<SourceFile>]) {
    let mut fns: HashMap<String, FnDecl> = HashMap::new();
    let mut plain: HashSet<String> = HashSet::new();
    for it in files.iter().flat_map(|fs| fs.iter()).flat_map(|f| &f.items) {
        match it {
            Item::Fn(d) if d.body.is_some() => {
                fns.insert(d.name.clone(), d.clone());
            }
            // Rekord: jego pola sprawdza już konstruktor.
            Item::Type(TypeDecl { name, body: TypeBody::Record(_), .. }) => {
                plain.insert(name.clone());
            }
            _ => {}
        }
    }
    plain.extend(["String", "Int", "Bool"].map(String::from));
    for file in files.iter_mut().flat_map(|fs| fs.iter_mut()) {
        let mut new = vec![];
        for it in &file.items {
            let Item::Fn(d) = it else { continue };
            let Some(body) = &d.body else { continue };
            if d.params.iter().any(|p| is_cap(&p.ty)) || fns.contains_key(&format!("{}{TAIL}", d.name)) {
                continue;
            }
            let mut body = body.clone();
            let mut round = 0;
            while round < ROUNDS && join(d, &mut body, &fns, &plain, round) {
                round += 1;
            }
            if round > 0 {
                let name = format!("{}{TAIL}", d.name);
                new.push(Item::Fn(FnDecl { name, examples: vec![], properties: vec![], body: Some(body), ..d.clone() }));
            }
        }
        file.items.extend(new);
    }
}

// Łączy pierwszą parę pętli, którą się da. Nazwy z drugiej funkcji dostają końcówkę z numerem.
fn join(d: &FnDecl, body: &mut Vec<Stmt>, fns: &HashMap<String, FnDecl>, plain: &HashSet<String>, round: usize) -> bool {
    let mut taken = block_names(body);
    taken.extend(names_in(body));
    taken.extend(d.params.iter().map(|p| p.name.clone()));
    for k in 0..body.len() {
        let Stmt::For { var, iter, body: inner, .. } = &body[k] else { continue };
        // Wołanie stoi wprost w `for` albo w zmiennej, której nikt inny nie czyta.
        let (from, call) = match &iter.kind {
            ExprKind::Call { .. } => (k, iter),
            ExprKind::Ident(n) => {
                let set = |s: &Stmt| matches!(s, Stmt::Set { name, is_var: false, .. } if name == n);
                let Some(i) = body[..k].iter().rposition(set) else { continue };
                let Stmt::Set { expr, .. } = &body[i] else { continue };
                if d.params.iter().any(|p| &p.name == n) || reads(body, n) != 1 || body.iter().filter(|s| set(s)).count() != 1 {
                    continue;
                }
                (i, expr)
            }
            _ => continue,
        };
        let ExprKind::Call { name, args } = &call.kind else { continue };
        let Some(g) = fns.get(name).filter(|g| g.name != d.name) else { continue };
        // Zmienne między wołaniem a pętlą powstają teraz wcześniej, więc argumenty nie mogą się po drodze zmienić.
        let between = &body[from..k];
        let mut changed = HashSet::new();
        assigned(&between[between.len().min(1)..], &mut changed);
        if args.iter().any(|a| !expr_names(&a.value).is_disjoint(&changed)) {
            continue;
        }
        if !between.iter().chain(inner).all(calm) || binders(inner).contains(var) || size(inner) > MOST_STMTS {
            continue;
        }
        let mut set = HashSet::new();
        assigned(inner, &mut set);
        if set.contains(var) {
            continue;
        }
        let Some(made) = inline(g, args, var, inner, &taken, plain, round) else { continue };
        let mut new: Vec<Stmt> = body[..from].to_vec();
        new.extend_from_slice(&body[from + (from < k) as usize..k]);
        new.extend(made);
        new.extend_from_slice(&body[k + 1..]);
        *body = new;
        return true;
    }
    false
}

// Ciało g, w którym zamiast dopisywania do listy stoi `inner` dla zmiennej var.
fn inline(g: &FnDecl, args: &[Arg], var: &str, inner: &[Stmt], taken: &HashSet<String>, plain: &HashSet<String>, round: usize) -> Option<Vec<Stmt>> {
    // Typy bez warunków i bez zamiany liczb: wartość wchodzi i wychodzi taka, jaka jest.
    let simple = |t: &TypeExpr| matches!(t, TypeExpr::Name { name, args, cond: None, .. } if args.is_empty() && plain.contains(name));
    let elem = match &g.ret {
        Some(TypeExpr::Name { name, args, cond: None, .. }) if name == "List" && args.len() == 1 => &args[0],
        _ => return None,
    };
    if !simple(elem) || !g.params.iter().all(|p| simple(&p.ty)) || args.len() != g.params.len() {
        return None;
    }
    let body = g.body.as_ref()?;
    let (Stmt::Return { expr: Some(Expr { kind: ExprKind::Ident(out), .. }), .. }, work) = body.split_last()? else { return None };
    if !work.iter().all(|s| calm(s) && !matches!(s, Stmt::Match { .. })) {
        return None;
    }
    let first = |s: &Stmt| matches!(s, Stmt::Set { name, is_var: true, expr: Expr { kind: ExprKind::List(xs), .. }, .. } if name == out && xs.is_empty());
    let at = work.iter().position(first)?;
    let mut rest: Vec<Stmt> = work[..at].to_vec();
    rest.extend_from_slice(&work[at + 1..]);

    let mut own = HashSet::new();
    assigned(&rest, &mut own);
    own.extend(binders(&rest));
    own.extend(g.params.iter().map(|p| p.name.clone()));
    // Funkcja podana przez nazwę, której druga funkcja używa dla zmiennej.
    if own.contains(out) && g.params.iter().any(|p| &p.name == out) || names_in(&rest).iter().any(|n| !own.contains(n) && n != out && taken.contains(n)) {
        return None;
    }
    let new_name = |n: &str| format!("{n}__{round}");
    if own.iter().any(|n| taken.contains(&new_name(n))) {
        return None;
    }
    let mut sites = 0;
    let rest = place(&rest, out, var, inner, &mut sites, &|e| {
        change(e, &|n| own.contains(n).then(|| ExprKind::Ident(new_name(n))));
    }, &new_name)?;
    if sites == 0 || sites > MOST_SITES {
        return None;
    }
    let mut made = vec![];
    for (i, a) in args.iter().enumerate() {
        let p = match &a.name {
            Some(n) => g.params.iter().find(|p| &p.name == n)?,
            None => &g.params[i],
        };
        made.push(Stmt::Set { name: new_name(&p.name), is_var: false, expr: a.value.clone(), line: a.value.line });
    }
    made.extend(rest);
    Some(made)
}

// Instrukcje g po zmianie nazw. None: lista jest używana inaczej niż do dopisywania na końcu.
fn place(ss: &[Stmt], out: &str, var: &str, inner: &[Stmt], sites: &mut usize, fix: &dyn Fn(&mut Expr), new_name: &dyn Fn(&str) -> String) -> Option<Vec<Stmt>> {
    let mut made = vec![];
    let expr = |e: &Expr| {
        let mut e = e.clone();
        let free = !expr_names(&e).contains(out);
        fix(&mut e);
        free.then_some(e)
    };
    let mut here = 0;
    for s in ss {
        made.push(match s {
            Stmt::Set { name, expr: e, line, .. } if name == out => {
                let ExprKind::Bin { op: "+", l, r } = &e.kind else { return None };
                if !matches!(&l.kind, ExprKind::Ident(n) if n == out) {
                    return None;
                }
                *sites += 1;
                here += 1;
                // Drugie ciało w tym samym bloku deklarowałoby te same zmienne.
                if here > 1 {
                    return None;
                }
                let r = expr(r)?;
                match r.kind {
                    ExprKind::List(mut xs) if xs.len() == 1 => {
                        made.extend(element(xs.pop().unwrap(), var, inner, *line));
                        continue;
                    }
                    ExprKind::Call { .. } => Stmt::For { var: var.to_string(), iter: r, body: inner.to_vec(), line: *line },
                    _ => return None,
                }
            }
            Stmt::Set { name, is_var, expr: e, line } => Stmt::Set { name: new_name(name), is_var: *is_var, expr: expr(e)?, line: *line },
            Stmt::Expr { expr: e, line } => Stmt::Expr { expr: expr(e)?, line: *line },
            Stmt::If { cond, then, els, line } => Stmt::If {
                cond: expr(cond)?,
                then: place(then, out, var, inner, sites, fix, new_name)?,
                els: match els {
                    Some(b) => Some(place(b, out, var, inner, sites, fix, new_name)?),
                    None => None,
                },
                line: *line,
            },
            Stmt::For { var: v, iter, body, line } => {
                Stmt::For { var: new_name(v), iter: expr(iter)?, body: place(body, out, var, inner, sites, fix, new_name)?, line: *line }
            }
            Stmt::While { cond, body, line } => {
                Stmt::While { cond: expr(cond)?, body: place(body, out, var, inner, sites, fix, new_name)?, line: *line }
            }
            Stmt::Return { .. } | Stmt::Match { .. } => return None,
        });
    }
    Some(made)
}

// `var = x` i ciało. Rekord, z którego ciało bierze tylko pola, nie powstaje: każde pole to osobna zmienna,
// a pole ze zmiennej to po prostu ta zmienna.
fn element(x: Expr, var: &str, inner: &[Stmt], line: usize) -> Vec<Stmt> {
    let mut made = vec![];
    let mut body = inner.to_vec();
    if let ExprKind::Call { args, .. } = &x.kind
        && !args.is_empty()
        && args.iter().all(|a| a.name.is_some())
        && x.is_record()
        && only_fields(inner, var)
    {
        let mut fields: HashMap<String, String> = HashMap::new();
        for a in args {
            let field = a.name.clone().unwrap();
            let name = match &a.value.kind {
                ExprKind::Ident(n) => n.clone(),
                _ => {
                    let n = format!("{var}__{field}");
                    made.push(Stmt::Set { name: n.clone(), is_var: false, expr: a.value.clone(), line });
                    n
                }
            };
            fields.insert(field, name);
        }
        each(&mut body, &mut |e| {
            if let ExprKind::Field { obj, name } = &e.kind
                && matches!(&obj.kind, ExprKind::Ident(n) if n == var)
            {
                e.kind = ExprKind::Ident(fields[name].clone());
            }
        });
    } else {
        made.push(Stmt::Set { name: var.to_string(), is_var: false, expr: x, line });
    }
    made.extend(body);
    made
}

impl Expr {
    fn is_record(&self) -> bool {
        matches!(&self.kind, ExprKind::Call { name, .. } if name.rsplit('.').next().unwrap().starts_with(char::is_uppercase))
    }
}

fn only_fields(ss: &[Stmt], var: &str) -> bool {
    let mut b = ss.to_vec();
    let (mut all, mut fields) = (0, 0);
    each(&mut b, &mut |e| match &e.kind {
        ExprKind::Ident(n) if n == var => all += 1,
        ExprKind::Field { obj, .. } if matches!(&obj.kind, ExprKind::Ident(n) if n == var) => fields += 1,
        _ => {}
    });
    all == fields
}

// Instrukcja, która zawsze dochodzi do końca albo kończy się błędem, i w której zmiana nazw jest prosta.
fn calm(s: &Stmt) -> bool {
    let mut ok = true;
    let mut b = vec![s.clone()];
    fn returns(ss: &[Stmt]) -> bool {
        ss.iter().any(|s| match s {
            Stmt::Return { .. } => true,
            Stmt::If { then, els, .. } => returns(then) || els.as_ref().is_some_and(|b| returns(b)),
            Stmt::For { body, .. } | Stmt::While { body, .. } => returns(body),
            Stmt::Match { arms, .. } => arms.iter().any(|a| returns(&a.body)),
            Stmt::Set { .. } | Stmt::Expr { .. } => false,
        })
    }
    fn bare(t: &TypeExpr) -> bool {
        match t {
            TypeExpr::Name { args, cond, .. } => cond.is_none() && args.iter().all(bare),
            TypeExpr::Union(xs) => xs.iter().all(bare),
        }
    }
    each(&mut b, &mut |e| {
        ok &= match &e.kind {
            ExprKind::Try(_) | ExprKind::Html(_) | ExprKind::Lambda { .. } => false,
            ExprKind::As { ty, alt, .. } => bare(ty) && matches!(alt.as_deref(), None | Some(Alt::Value(_))),
            ExprKind::Is { ty, .. } => bare(ty),
            ExprKind::Method { targs, .. } => targs.is_empty(),
            _ => true,
        }
    });
    ok && !returns(&b)
}

fn size(ss: &[Stmt]) -> usize {
    ss.iter()
        .map(|s| match s {
            Stmt::If { then, els, .. } => 1 + size(then) + els.as_ref().map_or(0, |b| size(b)),
            Stmt::For { body, .. } | Stmt::While { body, .. } => 1 + size(body),
            Stmt::Match { arms, .. } => 1 + arms.iter().map(|a| size(&a.body)).sum::<usize>(),
            _ => 1,
        })
        .sum()
}

// Ile razy blok czyta zmienną.
fn reads(ss: &[Stmt], n: &str) -> usize {
    let mut k = 0;
    each(&mut ss.to_vec(), &mut |e| k += matches!(&e.kind, ExprKind::Ident(x) if x == n) as usize);
    // Lambdy i html każdy widzi inaczej, więc na wszelki wypadek liczą się podwójnie.
    if k == 1 && !block_names(ss).contains(n) { 2 } else { k }
}

fn names_in(ss: &[Stmt]) -> HashSet<String> {
    let mut out = binders(ss);
    assigned(ss, &mut out);
    each(&mut ss.to_vec(), &mut |e| {
        if let ExprKind::Ident(n) = &e.kind {
            out.insert(n.clone());
        }
    });
    out
}

fn change(e: &mut Expr, f: &dyn Fn(&str) -> Option<ExprKind>) {
    each_in(e, &mut |x| {
        if let ExprKind::Ident(n) = &x.kind
            && let Some(k) = f(n)
        {
            x.kind = k;
        }
    });
}

// Każde wyrażenie bloku, od całości do części.
fn each(ss: &mut [Stmt], f: &mut dyn FnMut(&mut Expr)) {
    for s in ss {
        match s {
            Stmt::Set { expr, .. } | Stmt::Expr { expr, .. } => each_in(expr, f),
            Stmt::Return { expr, .. } => {
                if let Some(e) = expr {
                    each_in(e, f);
                }
            }
            Stmt::If { cond, then, els, .. } => {
                each_in(cond, f);
                each(then, f);
                if let Some(b) = els {
                    each(b, f);
                }
            }
            Stmt::For { iter: e, body, .. } | Stmt::While { cond: e, body, .. } => {
                each_in(e, f);
                each(body, f);
            }
            Stmt::Match { subjects, arms, .. } => {
                subjects.iter_mut().for_each(|e| each_in(e, f));
                arms.iter_mut().for_each(|a| each(&mut a.body, f));
            }
        }
    }
}

fn each_in(e: &mut Expr, f: &mut dyn FnMut(&mut Expr)) {
    f(e);
    match &mut e.kind {
        ExprKind::Int(_) | ExprKind::Dec(_) | ExprKind::Float(_) | ExprKind::Str(_) | ExprKind::Bool(_) | ExprKind::Ident(_) => {}
        ExprKind::Html(segs) => {
            for s in segs {
                if let HtmlSeg::Expr(x) = s {
                    each_in(x, f);
                }
            }
        }
        ExprKind::List(xs) => xs.iter_mut().for_each(|x| each_in(x, f)),
        ExprKind::Call { args, .. } => args.iter_mut().for_each(|a| each_in(&mut a.value, f)),
        ExprKind::Method { obj, args, .. } => {
            each_in(obj, f);
            args.iter_mut().for_each(|a| each_in(&mut a.value, f));
        }
        ExprKind::Field { obj: x, .. } | ExprKind::Not(x) | ExprKind::Neg(x) | ExprKind::Is { e: x, .. } | ExprKind::Try(x) => each_in(x, f),
        ExprKind::Bin { l, r, .. } => {
            each_in(l, f);
            each_in(r, f);
        }
        ExprKind::As { e: x, alt, .. } => {
            each_in(x, f);
            match alt.as_deref_mut() {
                Some(Alt::Value(v)) | Some(Alt::Return(Some(v))) => each_in(v, f),
                Some(Alt::Block(b)) => each(b, f),
                _ => {}
            }
        }
        ExprKind::With { e: x, fields } => {
            each_in(x, f);
            fields.iter_mut().for_each(|(_, v)| each_in(v, f));
        }
        ExprKind::Lambda { body, .. } => match body {
            LambdaBody::Expr(x) => each_in(x, f),
            LambdaBody::Block(b) => each(b, f),
        },
    }
}
