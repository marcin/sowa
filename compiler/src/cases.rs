// Lista testów projektu, wspólna dla vm.rs i obu generatorów kodu: przykłady, property i proof z src/, impl/
// i tests/, bloki `test` z tests/, warunki wyniku funkcji z src/ i bloki sowa z docs/.

use crate::runtime::pl;
use crate::ast::*;
use crate::codegen::is_cap;
use crate::env::Env;
use crate::project::Project;

pub struct Case<'a> {
    // example, property, proof, test, result (warunek wyniku) albo doc.
    pub kind: &'static str,
    // Funkcja, pod którą stoi test albo której wynik sprawdza; pusta dla bloków `test` i bloków sowa.
    pub fname: String,
    pub file: String,
    pub line: usize,
    pub src: String,
    // Zostają w pamięci do końca, bo analiza przeniesień pamięta adresy wyrażeń. Puste dla result.
    pub stmts: &'static [Stmt],
    // Parametry dla losowych danych, w property i proof bez uprawnień.
    pub params: Vec<&'a Param>,
}

impl Case<'_> {
    pub fn random(&self) -> bool {
        matches!(self.kind, "property" | "proof" | "result")
    }
}

// Funkcje, których warunek wyniku `sowa test` sprawdza na losowych danych: te ze specyfikacji, bo ich
// warunki czyta i zatwierdza człowiek. Uprawnień nie da się wylosować, a biblioteka ma własne testy.
fn sampled<'a>(env: &Env<'a>) -> Vec<(&'a FnDecl, &'a SourceFile)> {
    let has_cond = |d: &FnDecl| d.ret.iter().flat_map(|t| t.alts()).any(|t| !env.flatten(t).1.is_empty());
    let open = env.fns.values().filter(|i| i.body().is_some() && !i.is_foreign());
    open.filter_map(|i| i.spec).filter(|(d, _)| has_cond(d) && !d.params.iter().any(|p| is_cap(&p.ty))).collect()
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
    for (d, f) in sampled(env) {
        out.push(Case {
            kind: "result",
            fname: d.name.clone(),
            file: f.path.clone(),
            line: d.line,
            src: d.name.clone(),
            stmts: &[],
            params: d.params.iter().collect(),
        });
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
            _ if ex.multiline => t!("example {}", "przykład {}", name),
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
            kind: pr.kind(),
            fname: name.into(),
            file: f.path.clone(),
            line: pr.line,
            src: pr.expr.to_string(),
            stmts: Vec::leak(vec![Stmt::Expr { expr: pr.expr.clone(), line: pr.line }]),
            params: d.params.iter().filter(|p| !is_cap(&p.ty)).collect(),
        });
    }
}

// Rodzaj tekstu: funkcja z ciałem w tests/.
pub const BODY: &str = "ciało";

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
        self.kind == o.kind && self.covers(o)
    }

    // Czy ten test sprawdza wszystko to, co `o`.
    pub fn covers(&self, o: &Text) -> bool {
        self.owner == o.owner && covers(self.kind, o.kind) && self.text == o.text
    }
}

// proof obejmuje wszystkie dane, więc zastępuje property o tej samej treści, ale nie odwrotnie.
pub fn covers(kind: &str, old: &str) -> bool {
    kind == old || kind == "proof" && old == "property"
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

// Ciało funkcji bez komentarzy i pustych linii.
pub fn body_text(d: &FnDecl, lines: &[String]) -> Option<String> {
    let first = d.body.as_ref()?.first()?.line();
    Some(body(lines, first, d.line + d.nlines - first).collect::<Vec<_>>().join("\n"))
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
            out.push(Text { owner: owner.clone(), kind: x.kind(), text: shown.clone(), shown, line: x.line });
        }
        // Od ciała atrapy zależy, czy testy coś znaczą, więc też jest testem.
        if let Some(body) = body_text(d, lines) {
            out.push(Text { owner, kind: BODY, text: format!("{}\n{}", d.signature(), body), shown: String::new(), line: d.line });
        }
    }
    for t in &f.tests {
        out.push(Text { owner: t.name.clone(), kind: "test", text: join(t.line, t.nlines), shown: String::new(), line: t.line });
    }
    out
}
