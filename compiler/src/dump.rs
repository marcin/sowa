// sowa dump ETAP ŚCIEŻKA: wynik jednego etapu jako tekst. Z tym wzorcem porównuje swoje wyniki kompilator
// napisany w Sowie (compiler-sowa/). To narzędzie do pracy nad kompilatorem, więc nie ma go w `sowa` bez
// argumentów.
//
//   tokens, tree     PLIK      tokeny i drzewo jednego pliku .sowa; plik z tests/ czyta jak `sowa test`
//   exprs, block     PLIK      wyrażenia z drzewa pliku w kolejności each_expr; block czyta plik jak blok z docs/
//   project          PROJEKT   drzewa wszystkich plików po złączeniu katalogów i bibliotek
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

pub const STAGES: [&str; 12] =
    ["tokens", "tree", "exprs", "block", "project", "check", "ir", "tidy", "data", "code", "image", "helpers"];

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
