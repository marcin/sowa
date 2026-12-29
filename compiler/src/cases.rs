// Lista testów projektu, wspólna dla vm.rs i obu generatorów kodu: przykłady i property z src/, impl/
// i tests/, bloki `test` z tests/ i bloki sowa z docs/.

use crate::ast::*;
use crate::env::Env;
use crate::project::Project;

pub struct Case<'a> {
    // example, property, test albo doc.
    pub kind: &'static str,
    // Funkcja, pod którą stoi test; pusta dla bloków `test` i bloków sowa.
    pub fname: String,
    pub file: String,
    pub line: usize,
    pub src: String,
    // Zostają w pamięci do końca, bo analiza przeniesień pamięta adresy wyrażeń.
    pub stmts: &'static [Stmt],
    // Parametry property, bez uprawnień.
    pub params: Vec<&'a Param>,
}

pub fn cases<'a>(env: &Env<'a>, p: &'a Project) -> Vec<Case<'a>> {
    let mut out = vec![];
    for (name, info) in &env.fns {
        for (d, f) in [info.spec, info.imp].into_iter().flatten() {
            of_fn(name, d, f, &mut out);
        }
    }
    for f in &p.tests {
        for it in &f.items {
            if let Item::Fn(d) = it {
                of_fn(&d.name, d, f, &mut out);
            }
        }
        for t in &f.tests {
            out.push(Case {
                kind: "test",
                fname: String::new(),
                file: f.path.clone(),
                line: t.line,
                src: t.name.clone(),
                stmts: Vec::leak(t.stmts.clone()),
                params: vec![],
            });
        }
    }
    for md in &p.docs {
        for ((line, _), stmts) in md.blocks.iter().zip(&md.stmts) {
            // Błędy parsowania zgłasza generator JS.
            let Ok(stmts) = stmts else { continue };
            out.push(Case {
                kind: "doc",
                fname: String::new(),
                file: format!("{}/{}", p.docs_dir, md.rel),
                line: *line,
                src: "blok sowa".into(),
                stmts: Vec::leak(stmts.clone()),
                params: vec![],
            });
        }
    }
    out
}

fn of_fn<'a>(name: &str, d: &'a FnDecl, f: &SourceFile, out: &mut Vec<Case<'a>>) {
    for ex in &d.examples {
        let src = match ex.stmts.first() {
            Some(Stmt::Expr { expr, .. }) if !ex.multiline => expr.to_string(),
            _ if ex.multiline => format!("przykład {}", name),
            _ => String::new(),
        };
        out.push(Case {
            kind: "example",
            fname: name.into(),
            file: f.path.clone(),
            line: ex.line,
            src,
            stmts: Vec::leak(ex.stmts.clone()),
            params: vec![],
        });
    }
    for pr in &d.properties {
        out.push(Case {
            kind: "property",
            fname: name.into(),
            file: f.path.clone(),
            line: pr.line,
            src: pr.expr.to_string(),
            stmts: Vec::leak(vec![Stmt::Expr { expr: pr.expr.clone(), line: pr.line }]),
            params: d.params.iter().filter(|p| !crate::codegen::is_cap(&p.ty)).collect(),
        });
    }
}

// Test z pliku w tests/ do porównania dwóch wersji.
pub struct Text {
    // Funkcja (z katalogiem) albo opis bloku `test`.
    pub owner: String,
    pub kind: &'static str,
    // Treść z wcięciami, ale bez komentarzy i pustych linii.
    pub text: String,
    // To samo w jednej linii, dla człowieka.
    pub shown: String,
    pub line: usize,
}

impl Text {
    pub fn same(&self, o: &Text) -> bool {
        self.owner == o.owner && self.kind == o.kind && self.text == o.text
    }
}

fn body<'l>(lines: &'l [String], line: usize, n: usize) -> impl Iterator<Item = &'l str> {
    let all = lines.iter().skip(line.saturating_sub(1)).take(n.max(1)).map(|l| l.trim_end());
    all.filter(|l| !l.is_empty() && !l.trim_start().starts_with("//"))
}

pub fn example_text(lines: &[String], ex: &Example) -> String {
    if let ([Stmt::Expr { expr, .. }, ..], false) = (&ex.stmts[..], ex.multiline) {
        return expr.to_string();
    }
    let parts = body(lines, ex.line, ex.nlines).map(|l| l.trim().trim_start_matches("example").trim());
    parts.filter(|p| !p.is_empty()).collect::<Vec<_>>().join("; ")
}

pub fn texts(f: &SourceFile, lines: &[String]) -> Vec<Text> {
    let join = |line, n| body(lines, line, n).collect::<Vec<_>>().join("\n");
    let mut out = vec![];
    for it in &f.items {
        let Item::Fn(d) = it else { continue };
        let owner = match crate::dirs::of(f) {
            Some(dir) if !d.name.contains('.') => format!("{}.{}", dir, d.name),
            _ => d.name.clone(),
        };
        for x in &d.examples {
            let shown = example_text(lines, x);
            let text = if x.multiline { join(x.line, x.nlines) } else { shown.clone() };
            out.push(Text { owner: owner.clone(), kind: "example", text, shown, line: x.line });
        }
        for x in &d.properties {
            let shown = x.expr.to_string();
            out.push(Text { owner: owner.clone(), kind: "property", text: shown.clone(), shown, line: x.line });
        }
    }
    for t in &f.tests {
        out.push(Text { owner: t.name.clone(), kind: "test", text: join(t.line, t.nlines), shown: String::new(), line: t.line });
    }
    out
}
