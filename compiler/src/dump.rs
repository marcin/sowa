// sowa dump ETAP ŚCIEŻKA: wynik jednego etapu jako tekst. Z tym wzorcem porównuje swoje wyniki kompilator
// napisany w Sowie (compiler-sowa/). To narzędzie do pracy nad kompilatorem, więc nie ma go w `sowa` bez
// argumentów.
//
//   tokens, tree     PLIK      tokeny i drzewo jednego pliku .sowa; plik z tests/ czyta jak `sowa test`
//   exprs, block     PLIK      wyrażenia z drzewa pliku w kolejności each_expr; block czyta plik jak blok z docs/
//   project          PROJEKT   drzewa wszystkich plików po złączeniu katalogów i bibliotek
//   load             PROJEKT   sowa.toml, docs/, CODEOWNERS i biblioteki, czyli to, czego nie ma w `project`
//   types            PROJEKT   nazwy z env.rs i typy z sygnatur po rozwinięciu
//   check            PROJEKT   błędy i uwagi z env.rs i check.rs
//   uses             PROJEKT   błędy z codegen.rs, w kolejności znalezienia
//   errors           PROJEKT   błędy i uwagi, które wypisuje `sowa build`, bez uwag o docs.lock
//   late             PROJEKT   kolekcje zapisywane po wysłaniu czegoś na zewnątrz (late.rs)
//   moves            PROJEKT   które odczyty zabierają wartość, dla każdej funkcji (moves.rs)
//   ir, tidy         PROJEKT   kod pośredni z lower.rs i po przyspieszeniu (inline.rs, opt.rs)
//   data             PROJEKT   dane programu: szesnastkowo, wspólne warianty i miejsca na funkcje
//   code             PROJEKT   rozkazy przed wpisaniem adresów i symbole, do których się odnoszą
//   image            PROJEKT   to, z czego powstaje plik programu: rozkazy z adresami, dane i miejsca na funkcje
//   helpers          KATALOG   nazwy funkcji runtime po kolei
//   template         KATALOG   zapisuje w nim szablony programów: {mini,full}.{bin,tab}

use crate::runtime::{pl, tr};
use crate::ast::*;
use crate::{check, codegen, env, lexer, library, moves, parser, project, sign};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write;
use std::path::Path;

pub const STAGES: [&str; 18] = [
    "tokens", "tree", "exprs", "block", "project", "load", "types", "check", "uses", "errors", "late", "moves", "ir", "tidy", "data",
    "code", "image", "helpers",
];

pub fn run(stage: &str, path: &str) -> Result<String, String> {
    match stage {
        "tokens" | "tree" | "exprs" | "block" => Ok(file(stage, path)),
        #[cfg(sowa_native)]
        "helpers" => Ok(crate::runtime::help::TABLE.iter().map(|(n, _)| format!("{n}\n")).collect()),
        #[cfg(sowa_native)]
        "template" => crate::native::image::export(Path::new(path)).map(|_| String::new()),
        _ if STAGES.contains(&stage) => whole(stage, Path::new(path)),
        _ => Err(t!("unknown stage {stage}; stages: {}, template", "nieznany etap {stage}; są: {}, template", STAGES.join(", "))),
    }
}

fn diags(kind: &str, ds: &[Diag]) -> String {
    ds.iter().map(|d| format!("{kind}: {d}\n")).collect()
}

fn file(stage: &str, path: &str) -> String {
    let src = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => return t!("error: {path}: {e}\n", "błąd: {path}: {e}\n"),
    };
    let tests = path.split('/').any(|d| d == "tests") && !path.contains("tests/natywny");
    let is_impl = path.split('/').any(|d| d == "impl");
    if stage == "tokens" {
        return match lexer::lex_file(&src, path, 1, tests) {
            Ok(ts) => ts.iter().map(|t| format!("{:?}\n", t)).collect(),
            Err(d) => diags(tr("error", "błąd"), &[d]),
        };
    }
    if stage == "block" {
        return parser::parse_block_src(&src, path, 1).map_or_else(|d| diags(tr("error", "błąd"), &[d]), |mut b| exprs(&mut b));
    }
    let r = if tests { parser::parse_tests(&src, path, "m") } else { parser::parse_file(&src, path, "m", is_impl) };
    if stage == "exprs" {
        return r.map_or_else(|d| diags(tr("error", "błąd"), &[d]), |mut f| {
            let mut s = String::new();
            for i in &mut f.items {
                if let Item::Fn(d) = i {
                    d.examples.iter_mut().for_each(|x| s += &exprs(&mut x.stmts));
                    d.body.iter_mut().for_each(|b| s += &exprs(b));
                }
            }
            f.tests.iter_mut().for_each(|t| s += &exprs(&mut t.stmts));
            s
        });
    }
    r.map_or_else(|d| diags(tr("error", "błąd"), &[d]), |f| tree(&f))
}

fn exprs(b: &mut [Stmt]) -> String {
    let mut s = String::new();
    each_expr(b, &mut |e| writeln!(s, "{} {}", e.line, crate::ast::quote(&e.to_string())).unwrap());
    s
}

// Po jednej linii na definicję, żeby różnicę było widać w diff.
fn tree(f: &crate::ast::SourceFile) -> String {
    let mut s = format!("plik {} {} impl {} test {} lib {}\n", f.path, f.module, f.is_impl, f.is_test, f.is_lib);
    for (kind, ds) in [("nagłówek", &f.header), ("luzem", &f.stray)] {
        ds.iter().for_each(|d| writeln!(s, "{kind} {d:?}").unwrap());
    }
    f.items.iter().for_each(|i| writeln!(s, "{i:?}").unwrap());
    f.tests.iter().for_each(|t| writeln!(s, "{t:?}").unwrap());
    s
}

fn loaded(p: &project::Project) -> String {
    let mut s = format!("projekt {} przypadki {} biblioteka {}\n", p.name, p.cases, library::is_library(p));
    for d in [&p.src_dir, &p.impl_dir, &p.docs_dir, &p.tests_dir].into_iter().chain(&p.dirs) {
        writeln!(s, "katalog {d}").unwrap();
    }
    for (name, es) in &p.toml {
        writeln!(s, "[{name}]").unwrap();
        es.iter().for_each(|e| writeln!(s, "{} {} {}", e.line, e.key, value(&e.value)).unwrap());
    }
    p.codeowners.iter().for_each(|(at, words)| writeln!(s, "właściciele {at} {}", words.join("|")).unwrap());
    for d in &p.docs {
        writeln!(s, "dokument {}\nkotwice {}", d.rel, d.anchors.join("|")).unwrap();
        for (kind, marks) in [("nagłówek", &d.headings), ("odnośnik", &d.refs)] {
            marks.iter().for_each(|(name, line)| writeln!(s, "{kind} {line} {name}").unwrap());
        }
        for ((line, code), steps) in d.blocks.iter().zip(&d.stmts) {
            writeln!(s, "blok {line}\n{code}").unwrap();
            match steps {
                Ok(b) => {
                    let mut f = crate::ast::SourceFile::new(&d.rel, "", false);
                    f.tests.push(crate::ast::TestDecl { name: String::new(), line: *line, stmts: b.clone(), nlines: 0 });
                    s += &tree(&f);
                }
                Err(e) => s += &diags(tr("error", "błąd"), std::slice::from_ref(e)),
            }
        }
    }
    s += &diags("zasada", &library::rules(p));
    for l in &p.libs {
        writeln!(s, "biblioteka {} {}", l.name, l.path).unwrap();
        s += &loaded(&l.proj);
        l.proj.files.iter().chain(&l.proj.tests).for_each(|f| s += &tree(f));
    }
    s
}

fn types(p: &project::Project, env: &env::Env) -> String {
    let mut s = String::new();
    let fields = |fs: Option<Vec<String>>| fs.map_or("-".into(), |f| format!("({})", f.join(", ")));
    for (n, (t, f)) in &env.types {
        writeln!(s, "typ {n} {}:{} {}", f.path, t.line, fields(env.record_fields(n))).unwrap();
    }
    for (n, v) in &env.variants {
        writeln!(s, "wariant {n} {}:{} {}", v.file, v.line, fields(env.variant_fields(n))).unwrap();
    }
    for (n, f) in &env.fns {
        let hint = crate::dirs::hint(n.rsplit('.').next().unwrap(), env.fns.keys());
        writeln!(s, "funkcja {n} {} {} {} {}{hint}", f.module(), f.is_foreign(), f.is_private(), f.body().is_some()).unwrap();
        writeln!(s, "{}", f.decl().signature()).unwrap();
    }
    let mut lines = vec![];
    for f in p.files.iter().chain(&p.tests).chain(&p.lib_files) {
        let mut one = |t: &crate::ast::TypeExpr| {
            let (base, conds) = env.flatten(t);
            let conds: Vec<String> = conds.iter().map(|c| c.to_string()).collect();
            lines.push(format!("{t}: {} {} {base} {}\n", env.leaves(t).join("|"), env.is_refine(t), conds.join("; ")));
        };
        for it in &f.items {
            match it {
                crate::ast::Item::Type(t) => match &t.body {
                    crate::ast::TypeBody::Rhs(ts) => ts.iter().for_each(&mut one),
                    crate::ast::TypeBody::Record(fs) => fs.iter().for_each(|x| one(&x.ty)),
                },
                crate::ast::Item::Fn(d) => d.params.iter().map(|x| &x.ty).chain(&d.ret).for_each(&mut one),
            }
        }
        crate::ast::each_expr_file(&mut f.clone(), &mut |e| {
            let rest: Vec<String> = env.try_rest(e).iter().map(|t| t.to_string()).collect();
            lines.push(format!("{} {e} -> {}\n", e.line, rest.join("|")));
        });
    }
    lines.sort();
    s + &lines.concat()
}

fn value(v: &crate::toml::Value) -> String {
    use crate::toml::Value::*;
    match v {
        Str(t) => format!("\"{t}\""),
        Int(n) => n.to_string(),
        Bool(b) => b.to_string(),
        List(vs) => format!("[{}]", vs.iter().map(value).collect::<Vec<_>>().join(", ")),
        Table(fs) => format!("{{{}}}", fs.iter().map(|(k, v)| format!("{k} = {}", value(v))).collect::<Vec<_>>().join(", ")),
    }
}

// Jak w main.rs.
fn errors(p: &project::Project, env: &env::Env, generated: Vec<Diag>) -> String {
    let broken: Vec<Diag> = p.libs.iter().flat_map(library::errors).collect();
    if !broken.is_empty() {
        return diags(tr("error", "błąd"), &broken);
    }
    let (checked, mut warns) = check::check(p, env, false);
    let (review, more) = sign::diags(p);
    warns.extend(more);
    let mut all: Vec<Diag> = env.diags.iter().cloned().chain(generated).chain(checked).chain(review).collect();
    all.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    all.dedup_by(|a, b| a.file == b.file && a.line == b.line && a.msg == b.msg);
    diags(tr("warning", "uwaga"), &warns) + &diags(tr("error", "błąd"), &all)
}

fn whole(stage: &str, dir: &Path) -> Result<String, String> {
    let root = project::find_root(dir).ok_or_else(|| t!("there is no sowa.toml in {} or above", "nie ma sowa.toml w {} ani wyżej", dir.display()))?;
    let p = match project::load(&root) {
        Ok(p) => p,
        Err(ds) => return Ok(diags(tr("error", "błąd"), &ds)),
    };
    if stage == "project" {
        return Ok(p.files.iter().chain(&p.tests).chain(&p.lib_files).map(tree).collect());
    }
    if stage == "load" {
        return Ok(loaded(&p));
    }
    let env = env::Env::of(&p);
    if stage == "types" {
        return Ok(types(&p, &env));
    }
    if stage == "check" {
        let broken: Vec<Diag> = p.libs.iter().flat_map(library::errors).collect();
        let (errors, warns) = check::check(&p, &env, false);
        return Ok(diags("biblioteka", &broken) + &diags("nazwy", &env.diags) + &diags(tr("warning", "uwaga"), &warns) + &diags(tr("error", "błąd"), &errors));
    }
    if stage == "uses" || stage == "errors" {
        let mut g = codegen::Gen::new(&env);
        g.program();
        if stage == "uses" {
            g.tests(&p, &check::resource_names(&p, "resources.test"));
            return Ok(diags(tr("error", "błąd"), &g.diags));
        }
        return Ok(errors(&p, &env, g.diags));
    }
    if stage == "late" {
        return Ok(crate::late::dump(&p, &env));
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
            return Ok(format!("{}ones {}\nfns {:?}\n", hex(&l.data), l.ones, l.fns));
        }
        program::tidy(&mut l.funcs);
        if stage == "tidy" {
            return Ok(program::show(&l.funcs));
        }
        if stage == "image" {
            return image(&p, l);
        }
        Ok(program::assemble(&l).show())
    }
    #[cfg(not(sowa_native))]
    Err(t!("stage {stage} works only on macOS on Apple Silicon", "etap {stage} działa tylko na macOS na Apple Silicon"))
}

#[cfg(sowa_native)]
fn hex(b: &[u8]) -> String {
    b.chunks(32).map(|c| c.iter().map(|b| format!("{b:02x}")).collect::<String>() + "\n").collect()
}

#[cfg(sowa_native)]
fn image(p: &project::Project, l: crate::native::program::Lowered) -> Result<String, String> {
    use crate::native::{build, program};
    let mut done = program::Program { code: program::assemble(&l), ones: l.ones, data: l.data, fns: l.fns };
    let kind = build::kind(p);
    build::link(kind, &mut done)?;
    let mut s = format!("{kind:?}\n{}\n", done.fns.len());
    for (at, id) in &done.fns {
        // Druga liczba to rozkaz, od którego zaczyna się funkcja, albo -1.
        writeln!(s, "{at} {}", done.code.fn_at(*id).map_or(-1, |o| o as i64 / 4)).unwrap();
    }
    Ok(s + &hex(&done.data) + "\n" + &hex(&done.bytes()))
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
