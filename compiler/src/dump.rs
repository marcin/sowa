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
//   ir, tidy         PROJEKT   kod pośredni z lower.rs i po przyspieszeniu (inline.rs, opt.rs)
//   data             PROJEKT   dane programu: szesnastkowo, wspólne warianty i miejsca na funkcje
//   code             PROJEKT   rozkazy przed wpisaniem adresów i symbole, do których się odnoszą
//   image            PROJEKT   to, z czego powstaje plik programu: rozkazy z adresami, dane i miejsca na funkcje
//   helpers          KATALOG   nazwy funkcji runtime po kolei
//   template         KATALOG   zapisuje w nim szablony programów: {mini,full}.{bin,tab}

use crate::ast::{each_expr, Diag, Item, Stmt};
use crate::{check, env, lexer, library, parser, project};
use std::fmt::Write;
use std::path::Path;

pub const STAGES: [&str; 14] = [
    "tokens", "tree", "exprs", "block", "project", "load", "types", "check", "ir", "tidy", "data", "code", "image", "helpers",
];

pub fn run(stage: &str, path: &str) -> Result<String, String> {
    match stage {
        "tokens" | "tree" | "exprs" | "block" => Ok(file(stage, path)),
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
    if stage == "block" {
        return parser::parse_block_src(&src, path, 1).map_or_else(|d| diags("błąd", &[d]), |mut b| exprs(&mut b));
    }
    let r = if tests { parser::parse_tests(&src, path, "m") } else { parser::parse_file(&src, path, "m", is_impl) };
    if stage == "exprs" {
        return r.map_or_else(|d| diags("błąd", &[d]), |mut f| {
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
    r.map_or_else(|d| diags("błąd", &[d]), |f| tree(&f))
}

fn exprs(b: &mut [Stmt]) -> String {
    let mut s = String::new();
    each_expr(b, &mut |e| writeln!(s, "{} {}", e.line, crate::ast::quote(&e.to_string())).unwrap());
    s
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

fn loaded(p: &project::Project) -> String {
    let mut s = format!("projekt {} przypadki {} biblioteka {}\n", p.name, p.cases, library::is_library(p));
    for d in [&p.src_dir, &p.impl_dir, &p.docs_dir, &p.tests_dir].into_iter().chain(&p.dirs) {
        writeln!(s, "katalog {d}").unwrap();
    }
    for (name, es) in &p.toml {
        writeln!(s, "[{name}]").unwrap();
        es.iter().for_each(|e| writeln!(s, "{} {} {}", e.line, e.key, value(&e.value)).unwrap());
    }
    for (kind, rules) in [("właściciele", &p.codeowners), ("atrybuty", &p.gitattributes)] {
        rules.iter().for_each(|(at, words)| writeln!(s, "{kind} {at} {}", words.join("|")).unwrap());
    }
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
                Err(e) => s += &diags("błąd", std::slice::from_ref(e)),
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

fn whole(stage: &str, dir: &Path) -> Result<String, String> {
    let root = project::find_root(dir).ok_or_else(|| format!("nie ma sowa.toml w {} ani wyżej", dir.display()))?;
    let p = match project::load(&root) {
        Ok(p) => p,
        Err(ds) => return Ok(diags("błąd", &ds)),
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
        let (errors, warns) = check::check(&p, &env);
        return Ok(diags("biblioteka", &broken) + &diags("nazwy", &env.diags) + &diags("uwaga", &warns) + &diags("błąd", &errors));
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
    Err(format!("etap {stage} działa tylko na macOS na Apple Silicon"))
}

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
