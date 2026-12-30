// sowa dump ETAP ŚCIEŻKA: wynik jednego etapu jako tekst. Z tym wzorcem porównuje swoje wyniki kompilator
// napisany w Sowie (compiler-sowa/). To narzędzie do pracy nad kompilatorem, więc nie ma go w `sowa` bez
// argumentów.
//
//   tokens, tree     PLIK      tokeny i drzewo jednego pliku .sowa; plik z tests/ czyta jak `sowa test`
//   project          PROJEKT   drzewa wszystkich plików po złączeniu katalogów i bibliotek
//   check            PROJEKT   błędy i uwagi z env.rs i check.rs
//   moves            PROJEKT   które odczyty zabierają wartość, dla każdej funkcji (moves.rs)
//   ir, tidy         PROJEKT   kod pośredni z lower.rs i po przyspieszeniu (inline.rs, opt.rs)
//   data             PROJEKT   dane programu: szesnastkowo, wspólne warianty i miejsca na funkcje
//   code             PROJEKT   rozkazy przed wpisaniem adresów i symbole, do których się odnoszą
//   helpers          KATALOG   nazwy funkcji runtime po kolei
//   template         KATALOG   zapisuje w nim szablony programów: {mini,full}.{bin,tab}

use crate::ast::*;
use crate::{check, env, lexer, library, moves, parser, project};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write;
use std::path::Path;

pub const STAGES: [&str; 10] = ["tokens", "tree", "project", "check", "moves", "ir", "tidy", "data", "code", "helpers"];

pub fn run(stage: &str, path: &str) -> Result<String, String> {
    match stage {
        "tokens" | "tree" => Ok(file(stage, path)),
        #[cfg(sowa_native)]
        "helpers" => Ok(crate::runtime::help::TABLE.iter().map(|(n, _)| format!("{n}\n")).collect()),
        #[cfg(sowa_native)]
        "template" => crate::native::image::export(Path::new(path)).map(|_| String::new()),
        _ if STAGES.contains(&stage) => whole(stage, Path::new(path)),
        _ => Err(format!("nieznany etap {stage}; są: {}, template", STAGES.join(", "))),
    }
}

fn diags(kind: &str, ds: &[Diag]) -> String {
    ds.iter().map(|d| format!("{kind}: {d}\n")).collect()
}

fn file(stage: &str, path: &str) -> String {
    let src = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => return format!("błąd: {path}: {e}\n"),
    };
    let tests = path.split('/').any(|d| d == "tests") && !path.contains("tests/natywny");
    let is_impl = path.split('/').any(|d| d == "impl");
    if stage == "tokens" {
        return match lexer::lex_file(&src, path, 1, tests) {
            Ok(ts) => ts.iter().map(|t| format!("{:?}\n", t)).collect(),
            Err(d) => diags("błąd", &[d]),
        };
    }
    let r = if tests { parser::parse_tests(&src, path, "m") } else { parser::parse_file(&src, path, "m", is_impl) };
    r.map_or_else(|d| diags("błąd", &[d]), |f| tree(&f))
}

// Po jednej linii na definicję, żeby różnicę było widać w diff.
fn tree(f: &crate::ast::SourceFile) -> String {
    let mut s = format!("plik {} {} impl {} lib {}\n", f.path, f.module, f.is_impl, f.is_lib);
    for (kind, ds) in [("nagłówek", &f.header), ("luzem", &f.stray)] {
        ds.iter().for_each(|d| writeln!(s, "{kind} {d:?}").unwrap());
    }
    f.items.iter().for_each(|i| writeln!(s, "{i:?}").unwrap());
    f.tests.iter().for_each(|t| writeln!(s, "{t:?}").unwrap());
    s
}

fn whole(stage: &str, dir: &Path) -> Result<String, String> {
    let root = project::find_root(dir).ok_or_else(|| format!("nie ma sowa.toml w {} ani wyżej", dir.display()))?;
    let p = match project::load(&root) {
        Ok(p) => p,
        Err(ds) => return Ok(diags("błąd", &ds)),
    };
    if stage == "project" {
        return Ok(p.files.iter().chain(&p.tests).chain(&p.lib_files).map(tree).collect());
    }
    let env = env::Env::of(&p);
    if stage == "check" {
        let broken: Vec<Diag> = p.libs.iter().flat_map(library::errors).collect();
        let (errors, warns) = check::check(&p, &env);
        return Ok(diags("biblioteka", &broken) + &diags("nazwy", &env.diags) + &diags("uwaga", &warns) + &diags("błąd", &errors));
    }
    if stage == "moves" {
        return Ok(env.fns.iter().filter_map(|(n, f)| Some(moves_of(n, f.decl(), f.body()?))).collect());
    }
    #[cfg(sowa_native)]
    {
        use crate::native::program;
        let mut l = program::lower(&p, &env, &check::resource_names(&p, "resources"), &[], true)?;
        if stage == "ir" {
            return Ok(program::show(&l.funcs));
        }
        if stage == "data" {
            let hex: String = l.data.chunks(32).map(|c| c.iter().map(|b| format!("{b:02x}")).collect::<String>() + "\n").collect();
            return Ok(format!("{hex}ones {}\nfns {:?}\n", l.ones, l.fns));
        }
        program::tidy(&mut l.funcs);
        if stage == "tidy" {
            return Ok(program::show(&l.funcs));
        }
        Ok(program::assemble(&l).show())
    }
    #[cfg(not(sowa_native))]
    Err(format!("etap {stage} działa tylko na macOS na Apple Silicon"))
}

// Wyrażenia funkcji w kolejności z pliku, najpierw całe, potem jego części, i lambdy z nazwami, które z nich widać.
#[derive(Default)]
struct Walk<'e> {
    exprs: Vec<&'e Expr>,
    // Adres instrukcji i numer jej pierwszego wyrażenia.
    sets: HashMap<usize, usize>,
    lambdas: Vec<(&'e str, &'e LambdaBody, HashSet<String>)>,
}

impl<'e> Walk<'e> {
    fn stmts(&mut self, ss: &'e [Stmt], scope: &HashSet<String>) {
        for s in ss {
            self.sets.insert(s as *const Stmt as usize, self.exprs.len());
            match s {
                Stmt::Set { expr, .. } | Stmt::Return { expr: Some(expr), .. } | Stmt::Expr { expr, .. } => self.expr(expr, scope),
                Stmt::Return { .. } => {}
                Stmt::If { cond, then, els, .. } => {
                    self.expr(cond, scope);
                    self.stmts(then, scope);
                    els.iter().for_each(|x| self.stmts(x, scope));
                }
                Stmt::For { iter: x, body, .. } | Stmt::While { cond: x, body, .. } => {
                    self.expr(x, scope);
                    self.stmts(body, scope);
                }
                Stmt::Match { subjects, arms, .. } => {
                    subjects.iter().for_each(|x| self.expr(x, scope));
                    arms.iter().for_each(|a| self.stmts(&a.body, scope));
                }
            }
        }
    }

    fn ty(&mut self, t: &'e TypeExpr, scope: &HashSet<String>) {
        match t {
            TypeExpr::Union(ts) => ts.iter().for_each(|t| self.ty(t, scope)),
            TypeExpr::Name { args, cond, fields, .. } => {
                args.iter().for_each(|t| self.ty(t, scope));
                cond.iter().for_each(|c| self.expr(&c.expr, scope));
                fields.iter().flatten().for_each(|f| self.ty(&f.ty, scope));
            }
        }
    }

    fn expr(&mut self, e: &'e Expr, scope: &HashSet<String>) {
        self.exprs.push(e);
        match &e.kind {
            ExprKind::Html(ps) => ps.iter().for_each(|p| {
                if let HtmlSeg::Expr(x) = p {
                    self.expr(x, scope);
                }
            }),
            ExprKind::List(xs) => xs.iter().for_each(|x| self.expr(x, scope)),
            ExprKind::Call { args, .. } => args.iter().for_each(|a| self.expr(&a.value, scope)),
            ExprKind::Method { obj, targs, args, .. } => {
                self.expr(obj, scope);
                targs.iter().for_each(|t| self.ty(t, scope));
                args.iter().for_each(|a| self.expr(&a.value, scope));
            }
            ExprKind::Field { obj: x, .. } | ExprKind::Not(x) | ExprKind::Neg(x) | ExprKind::Try(x) => self.expr(x, scope),
            ExprKind::Bin { l, r, .. } => {
                self.expr(l, scope);
                self.expr(r, scope);
            }
            ExprKind::Is { e, ty, .. } => {
                self.expr(e, scope);
                self.ty(ty, scope);
            }
            ExprKind::As { e, ty, alt } => {
                self.expr(e, scope);
                self.ty(ty, scope);
                match alt.as_deref() {
                    Some(Alt::Return(Some(x)) | Alt::Value(x)) => self.expr(x, scope),
                    Some(Alt::Block(ss)) => self.stmts(ss, scope),
                    Some(Alt::Return(None)) | None => {}
                }
            }
            ExprKind::With { e, fields } => {
                self.expr(e, scope);
                fields.iter().for_each(|(_, x)| self.expr(x, scope));
            }
            ExprKind::Lambda { param, body } => {
                self.lambdas.push((param, body, scope.clone()));
                let mut inner = scope.clone();
                inner.insert(param.clone());
                match body {
                    LambdaBody::Expr(x) => self.expr(x, &inner),
                    LambdaBody::Block(ss) => {
                        inner.extend(moves::bound(ss));
                        self.stmts(ss, &inner);
                    }
                }
            }
            ExprKind::Int(_) | ExprKind::Dec(_) | ExprKind::Float(_) | ExprKind::Str(_) | ExprKind::Bool(_) | ExprKind::Ident(_) => {}
        }
    }
}

fn joined<T: std::fmt::Display>(xs: impl IntoIterator<Item = T>) -> String {
    xs.into_iter().map(|x| format!(" {x}")).collect()
}

fn sorted(xs: HashSet<String>) -> BTreeSet<String> {
    xs.into_iter().collect()
}

// Wyrażenia, które są w a, a nie ma ich w b: numer, linia i m (moved), t (takes) albo v (takes_value).
fn marks(es: &[&Expr], a: &moves::Moves, b: &moves::Moves) -> String {
    let flag = |e: &Expr, d: usize| a.contains(&(moves::key(e) + d)) && !b.contains(&(moves::key(e) + d));
    let one = |(i, e): (usize, &&Expr)| {
        let f: String = "mtv".chars().enumerate().filter(|(d, _)| flag(e, *d)).map(|(_, c)| c).collect();
        (!f.is_empty()).then(|| format!("{i}:{}{f}", e.line))
    };
    joined(es.iter().enumerate().filter_map(one))
}

// Odpowiedzi wszystkich funkcji z moves.rs, o które pyta generator, o każdą zmienną i każde złożone wyrażenie.
fn moves_of(name: &str, f: &FnDecl, body: &[Stmt]) -> String {
    let mut scope = moves::bound(body);
    scope.extend(f.params.iter().map(|p| p.name.clone()));
    let mut w = Walk::default();
    w.stmts(body, &scope);
    let none = HashSet::new();
    let mut known = moves::Moves::new();
    moves::Live { outer: &none, moves: &mut known, look: true }.body(body);
    let mut s = format!("fn {name}\n");
    writeln!(s, " body{}", marks(&w.exprs, &known, &moves::Moves::new())).unwrap();
    variables(&mut s, body, &w, &scope, &known);
    for (i, (param, body, seen)) in w.lambdas.iter().enumerate() {
        let run = |outer: &HashSet<String>, known: &mut moves::Moves| {
            let mut l = moves::Live { outer, moves: known, look: true };
            match body {
                LambdaBody::Expr(x) => l.expr_body(x),
                LambdaBody::Block(ss) => l.body(ss),
            }
        };
        let mut alone = known.clone();
        run(&none, &mut alone);
        writeln!(s, " lambda {i} alone{}", marks(&w.exprs, &alone, &known)).unwrap();
        let before = known.clone();
        let outer: HashSet<String> = seen.iter().filter(|n| n != param).cloned().collect();
        run(&outer, &mut known);
        writeln!(s, " lambda {i}{}", marks(&w.exprs, &known, &before)).unwrap();
    }
    if !w.lambdas.is_empty() {
        variables(&mut s, body, &w, &scope, &known);
    }
    writeln!(s, " assigned{}", joined(sorted({
        let mut out = HashSet::new();
        moves::assigned(body, &mut out);
        out
    })))
    .unwrap();
    for t in f.params.iter().map(|p| &p.ty).chain(&f.ret) {
        writeln!(s, " type{}", joined(sorted(moves::type_names(t)))).unwrap();
    }
    for (i, e) in w.exprs.iter().enumerate() {
        part(&mut s, i, e, &known);
    }
    s
}

fn variables(s: &mut String, body: &[Stmt], w: &Walk, scope: &HashSet<String>, known: &moves::Moves) {
    for n in sorted(scope.clone()) {
        let lent = match moves::lent_to(body, &n, known) {
            Some(to) => joined(to.iter().map(|(f, args, i)| format!("{f}/{}/{i}", args.len()))),
            None => " no".into(),
        };
        let mut kept = known.clone();
        moves::keep_one(body, &n, &mut kept);
        let (any, split) = (moves::taken_any(body, &n, known), moves::split_kept(body, &n, known));
        writeln!(s, " {n} taken {any} split {split} lent{lent} keep{}", marks(&w.exprs, known, &kept)).unwrap();
    }
    writeln!(s, " refs{}", joined(moves::ref_lets(body, known).iter().map(|k| w.sets[k]))).unwrap();
}

fn part(s: &mut String, i: usize, e: &Expr, known: &moves::Moves) {
    match &e.kind {
        ExprKind::Call { name, args } => {
            let xs: Vec<&Expr> = args.iter().map(|a| &a.value).collect();
            let at = |v: Vec<&Expr>| joined(v.iter().map(|x| xs.iter().position(|y| std::ptr::eq(*x, *y)).unwrap()));
            writeln!(s, " {i} args{} call{}", at(moves::args_order(&xs)), at(moves::call_order(name, &xs))).unwrap();
        }
        ExprKind::Bin { l, r, .. } => writeln!(s, " {i} right_first {}", moves::right_first(l, r)).unwrap(),
        ExprKind::With { .. } | ExprKind::Lambda { .. } | ExprKind::As { .. } | ExprKind::Method { .. } => {}
        _ => return,
    }
    let names = sorted(moves::expr_names(e));
    let taken = names.iter().filter(|n| moves::taken_in(e, n, known));
    writeln!(s, " {i} names{} taken{}", joined(&names), joined(taken)).unwrap();
}
