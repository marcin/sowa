// Generator JS dla Buna. Każda funkcja użytkownika jest async, każde jej wywołanie ma await.
// Warunki typów to synchroniczne domknięcia (v_value) => ..., więc nie wołają funkcji użytkownika.
//
// Nazwy: zmienne v_nazwa, funkcje f_nazwa, wbudowane $b.nazwa, warianty bez danych $V.Nazwa.
//
// Ten backend jest przestarzały (Deprecated) i nie dostaje nowych funkcji języka: ich użycie z --bun
// to błąd kompilacji.

use crate::runtime::{pl, tr};
use crate::ast::*;
use crate::cases::cases;
use crate::env::*;
use crate::html::Spot;
use crate::project::Project;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write;

// Typy, warianty i funkcje wbudowane, których nie ma w runtime.js.
const NOT_IN_BUN: [&str; 51] = [
    "Float", "Map", "Bytes", "Files", "ExecutableFiles", "Window", "Speaker", "Threads", "Tcp", "TcpError", "TlsStarted", "FileError", "NoFile", "FileRefused", "FileSaved",
    "NoKey", "NotText", "NoValue", "NoField",
    "parse_date", "NotADate", "parse_ints", "parse_float", "to_float", "to_money", "floor", "abs", "sqrt", "min", "max",
    "empty_map", "get", "put", "drop_key", "has_key", "keys", "values", "group_by",
    "bytes", "to_bytes", "to_text", "to_hex", "slice", "bit_and", "bit_or", "bit_xor", "shift_left", "shift_right",
    "replace_at", "password_hash", "password_matches",
];
// Czego nie ma jeszcze w runtime_web.js (--target js).
const NOT_IN_WEB: [&str; 32] = [
    "Float", "Map", "Bytes", "NoKey", "NotText", "parse_date", "NotADate", "parse_ints", "parse_float", "to_float", "floor", "sqrt",
    "empty_map", "get", "put", "drop_key", "has_key", "keys", "values", "group_by",
    "bytes", "to_bytes", "to_text", "to_hex", "slice", "bit_and", "bit_or", "bit_xor", "shift_left", "shift_right",
    "password_hash", "password_matches",
];
// Metody Terminal, Db, Clock i Random; o Files, ExecutableFiles, Window, Speaker i Threads mówi już typ parametru.
const METHODS_NOT_IN_BUN: [&str; 10] =
    ["args", "read_line", "lines", "read_bytes", "chunks", "write_bytes", "write_error", "delete", "sleep", "token"];

// Funkcja z katalogu jest w obiekcie o jego nazwie: `sales.total` to `sales = { total: … }`.
fn by_dir(fns: Vec<(&str, String)>) -> BTreeMap<&str, String> {
    let (mut out, mut dirs) = (BTreeMap::new(), BTreeMap::<_, Vec<_>>::new());
    for (name, value) in fns {
        match name.split_once('.') {
            Some((dir, own)) => dirs.entry(dir).or_default().push(format!("{own}: {value}")),
            None => _ = out.insert(name, value),
        }
    }
    out.extend(dirs.into_iter().map(|(dir, fns)| (dir, format!("{{ {} }}", fns.join(", ")))));
    out
}

fn no_bun(file: &str, line: usize, what: &str) -> Diag {
    Diag::new(file, line, t!("the Bun backend is outdated and does not support {}; run without --bun", "backend dla Buna jest przestarzały i nie zna {}; uruchom bez --bun", what))
}

// To, czego runtime.js nie umie poza kodem funkcji: biblioteki i serwer inny niż strony z Html.
pub fn project_not_in_bun(p: &Project, env: &Env) -> Vec<Diag> {
    let mut out = vec![];
    if !p.libs.is_empty() {
        out.push(no_bun("sowa.toml", 0, "[libraries]"));
    }
    if p.rust {
        out.push(no_bun(crate::rustlib::MANIFEST, 0, tr("Rust libraries", "bibliotek w Ruście")));
    }
    if let Some(d) = p.dirs.first() {
        out.push(no_bun(&format!("{}/{}", p.src_dir, d), 0, tr("directories in src/", "katalogów w src/")));
    }
    if crate::project::program_limits(&p.toml, &mut vec![]) != [0, 0, 0] {
        out.push(no_bun("sowa.toml", 0, "[program]"));
    }
    let servers: Vec<_> = p.toml.get("resources").into_iter().flatten().filter(|e| e.value.str("type") == Some("Server")).collect();
    for e in &servers {
        let fields = ["cors", "static"].into_iter().filter(|k| e.value.get(k).is_some());
        out.extend(fields.map(|k| no_bun("sowa.toml", e.line, &t!("the field {} in Server", "pola {} w Server", k))));
    }
    if servers.is_empty() {
        return out;
    }
    if let Some((TypeDecl { body: TypeBody::Record(fs), .. }, f)) = env.types.get("Request") {
        let new = fs.iter().filter(|x| ["query", "headers", "cookies"].contains(&x.name.as_str()));
        out.extend(new.map(|x| no_bun(&f.path, x.line, &t!("the field Request.{}", "pola Request.{}", x.name))));
    }
    for (name, code) in crate::runtime::RESPONSES {
        let Some(v) = env.variants.get(name) else { continue };
        if [201, 202, 204, 401, 403, 405, 500, 503].contains(&code) {
            out.push(no_bun(&v.file, v.line, &t!("the response {}", "odpowiedzi {}", name)));
        }
        let cookies = v.fields.into_iter().flatten().find(|x| x.name == "cookies");
        out.extend(cookies.map(|x| no_bun(&v.file, x.line, &t!("the field {}.cookies", "pola {}.cookies", name))));
        let body = v.fields.into_iter().flatten().find(|x| x.name == "body" && env.leaves(&x.ty) != ["Html"]);
        out.extend(body.map(|x| no_bun(&v.file, x.line, &t!("the response {} with a body other than Html", "odpowiedzi {} z treścią inną niż Html", name))));
    }
    out
}

#[derive(Clone, Copy, PartialEq)]
enum Ret {
    // return w funkcji: sprawdź typ wyniku.
    Conform,
    // return w lambdzie.
    Plain,
    // return w bloku `or` (wyrażenie): rzuć $Ret, złapie go funkcja albo lambda.
    Throw,
}

struct Cx {
    scopes: Vec<HashSet<String>>,
    ret: Ret,
    // W warunku typu nie ma await.
    sync: bool,
    tmp: usize,
    file: String,
    // Kroki testu: tylko tu działa run_main.
    test: bool,
    // Parametr, którego typ jest teraz generowany. W swoim warunku to value, a nie nazwa.
    param: String,
    // Kroki testu i property: linia, która nie jest przypisaniem, jest sprawdzeniem, także w pętli, w `if` i w lambdzie.
    steps: bool,
}

pub struct Gen<'a> {
    env: &'a Env<'a>,
    pub diags: Vec<Diag>,
    // Miejsca, w których program używa czegoś, czego ten backend nie zna; błędy tylko z --bun.
    pub not_in_bun: Vec<Diag>,
    // --target js: funkcje bez uprawnień, więc bez async i await.
    web: bool,
    // Funkcje, typy i warianty, do których dochodzą funkcje dla strony. Tylko one trafiają do app.js.
    used: BTreeSet<String>,
}

pub fn js_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

// Funkcje z bibliotek i katalogów mają w nazwie kropkę.
fn f_(name: &str) -> String {
    format!("f_{}", name.replace('.', "$"))
}

fn v(name: &str) -> String {
    format!("v_{}", name)
}

impl Cx {
    fn new(file: &str, ret: Ret) -> Cx {
        Cx {
            scopes: vec![HashSet::new()],
            ret,
            sync: false,
            tmp: 0,
            file: file.to_string(),
            test: false,
            param: String::new(),
            steps: false,
        }
    }
    fn has(&self, n: &str) -> bool {
        self.scopes.iter().any(|s| s.contains(n))
    }
    fn declare(&mut self, n: &str) {
        self.scopes.last_mut().unwrap().insert(n.to_string());
    }
    fn tmp(&mut self) -> String {
        self.tmp += 1;
        format!("$t{}", self.tmp)
    }
}

impl<'a> Gen<'a> {
    pub fn new(env: &'a Env<'a>) -> Gen<'a> {
        Gen { env, diags: vec![], not_in_bun: vec![], web: false, used: BTreeSet::new() }
    }

    fn err(&mut self, cx: &Cx, line: usize, msg: impl Into<String>) {
        self.diags.push(Diag::new(&cx.file, line, msg));
    }

    // Wiersz 0 mają typy ze wzorców; wartość takiego typu powstaje w innym miejscu, z wierszem.
    fn not_in_bun(&mut self, cx: &Cx, line: usize, name: &str) {
        let msg = if self.web {
            t!("--target js does not support {} yet", "--target js nie zna jeszcze {}", name)
        } else {
            t!("the Bun backend is outdated and does not support {}; run without --bun", "backend dla Buna jest przestarzały i nie zna {}; uruchom bez --bun", name)
        };
        if line > 0 && !self.not_in_bun.iter().any(|d| d.file == cx.file && d.line == line && d.msg == msg) {
            self.not_in_bun.push(Diag::new(&cx.file, line, msg));
        }
    }

    fn missing(&self, name: &str) -> bool {
        if self.web { NOT_IN_WEB.contains(&name) } else { NOT_IN_BUN.contains(&name) }
    }

    fn uses(&mut self, name: &str) {
        if self.web {
            self.used.insert(name.to_string());
        }
    }

    // ---------- typy ----------

    fn param_ty(&mut self, p: &Param, cx: &mut Cx) -> String {
        cx.param.clone_from(&p.name);
        let t = self.ty(&p.ty, cx);
        cx.param.clear();
        t
    }

    fn ty(&mut self, t: &TypeExpr, cx: &mut Cx) -> String {
        match t {
            TypeExpr::Union(v) => {
                let a: Vec<String> = v.iter().map(|x| self.ty(x, cx)).collect();
                format!("$union([{}])", a.join(", "))
            }
            TypeExpr::Name { name, args, cond, line, .. } => {
                self.uses(name);
                let base = if self.missing(name) {
                    self.not_in_bun(cx, *line, name);
                    args.iter().for_each(|a| {
                        self.ty(a, cx);
                    });
                    "$P.Any".into()
                } else if PRIMS.contains(&name.as_str()) {
                    format!("$P.{}", name)
                } else if name == "List" {
                    let e = match args.first() {
                        Some(a) => self.ty(a, cx),
                        None => "$P.Any".into(),
                    };
                    format!("$list({})", e)
                } else if CAPS.contains(&name.as_str()) {
                    format!("$cap({})", js_str(name))
                } else if self.env.is_type(name) {
                    format!("$ref({})", js_str(name))
                } else if self.env.variants.contains_key(name) {
                    format!("$var({})", js_str(name))
                } else {
                    self.err(cx, *line, t!("unknown type {}", "nieznany typ {}", name));
                    "$P.Any".into()
                };
                match cond {
                    None => base,
                    Some(c) => {
                        let src = format!("{}", t);
                        let hints = hints(c);
                        let sync = cx.sync;
                        cx.sync = true;
                        if cx.has(VALUE) && crate::moves::expr_names(&c.expr).contains(VALUE) {
                            self.err(cx, *line, tr("in a type condition `value` is the value being checked; give the other `value` a different name", "w warunku typu `value` to sprawdzana wartość; drugie `value` nazwij inaczej"));
                        }
                        cx.scopes.push(HashSet::new());
                        cx.declare(&c.param);
                        let body = self.expr(&c.expr, cx);
                        cx.scopes.pop();
                        cx.sync = sync;
                        format!("$refine({}, ({}) => {}, {}, {})", base, v(&c.param), body, js_str(&src), hints)
                    }
                }
            }
        }
    }

    // ---------- program ----------

    pub fn types_js(&mut self, out: &mut String) {
        for name in self.env.types.keys() {
            self.type_js(name, out);
        }
        writeln!(out, "$init_variants();").unwrap();
    }

    fn type_js(&mut self, name: &str, out: &mut String) {
        let env = self.env;
        if let Some((t, f)) = env.types.get(name) {
            let mut cx = Cx::new(&f.path, Ret::Plain);
            match &t.body {
                TypeBody::Record(fields) => {
                    let fs: Vec<String> = fields
                        .iter()
                        .map(|fl| format!("[{}, {}]", js_str(&fl.name), self.ty(&fl.ty, &mut cx)))
                        .collect();
                    writeln!(out, "$T[{}] = $rec({}, [{}]);", js_str(name), js_str(name), fs.join(", ")).unwrap();
                }
                TypeBody::Rhs(terms) => {
                    let mut alts = vec![];
                    for term in terms {
                        let TypeExpr::Name { name: tn, fields, .. } = term else { continue };
                        if env.is_type(tn) {
                            alts.push(self.ty(term, &mut cx));
                        } else {
                            match fields {
                                Some(fs) => {
                                    let fs: Vec<String> = fs.iter().map(|fl| format!("[{}, {}]", js_str(&fl.name), self.ty(&fl.ty, &mut cx))).collect();
                                    writeln!(out, "$VD[{}] = [{}];", js_str(tn), fs.join(", ")).unwrap();
                                }
                                None => {
                                    writeln!(out, "$VD[{}] = null;", js_str(tn)).unwrap();
                                }
                            }
                            alts.push(format!("$var({})", js_str(tn)));
                        }
                    }
                    let d = if alts.len() == 1 {
                        alts.pop().unwrap()
                    } else {
                        format!("$union([{}])", alts.join(", "))
                    };
                    writeln!(out, "$T[{}] = $named({}, {});", js_str(name), js_str(name), d).unwrap();
                }
            }
        }
    }

    pub fn fns_js(&mut self, out: &mut String) {
        let env = self.env;
        let mut names = vec![];
        for (name, info) in &env.fns {
            if info.body().is_some() {
                names.push(name.clone());
                self.fn_js(name, info, out);
            }
        }
        let fs: Vec<String> = names.iter().map(|n| format!("{}: f_{}", n, n)).collect();
        writeln!(out, "const $FNS = {{{}}};", fs.join(", ")).unwrap();
    }

    fn fn_js(&mut self, name: &str, info: &FnInfo, out: &mut String) {
        if let (Some(body), Some((d, f))) = (info.body(), info.imp) {
            let mut cx = Cx::new(&f.path, Ret::Conform);
            let params: Vec<String> = d.params.iter().map(|p| v(&p.name)).collect();
            writeln!(out, "{}function {}({}) {{", self.async_(), f_(name), params.join(", ")).unwrap();
            for p in &d.params {
                let t = self.param_ty(p, &mut cx);
                cx.declare(&p.name);
                writeln!(
                    out,
                    "  {} = $conform({}, {}, {});",
                    v(&p.name),
                    t,
                    v(&p.name),
                    js_str(&format!("{}: parameter {}", name, p.name))
                )
                .unwrap();
            }
            match &d.ret {
                Some(r) => {
                    let t = self.ty(r, &mut cx);
                    writeln!(out, "  const $rt = {};", t).unwrap();
                }
                None => writeln!(out, "  const $rt = $P.Any;").unwrap(),
            }
            writeln!(out, "  const $rtn = {};", js_str(&format!("{}: result", name))).unwrap();
            writeln!(out, "  try {{").unwrap();
            let mut b = String::new();
            self.block(body, &mut cx, &mut b, 2);
            out.push_str(&b);
            writeln!(out, "  }} catch ($e) {{ if ($e instanceof $Ret) return $conform($rt, $e.v, $rtn); throw $e; }}").unwrap();
            writeln!(out, "}}").unwrap();
        }
    }

    // Kod programu bez punktu wejścia.
    pub fn program(&mut self) -> String {
        let mut out = String::new();
        out.push_str(include_str!("runtime.js"));
        out.push_str(include_str!("runtime_bun.js"));
        out.push_str("\n// ---- program ----\n");
        self.types_js(&mut out);
        self.fns_js(&mut out);
        out
    }

    // Moduł app.js dla strony: funkcje z src/ bez uprawnień i tylko to, do czego dochodzą.
    pub fn web(&mut self, fns: &[&FnDecl]) -> String {
        self.web = true;
        let env = self.env;
        let mut exports = vec![];
        let mut ends = String::new();
        for d in fns {
            self.uses(&d.name);
            let mut cx = Cx::new("", Ret::Plain);
            // Warunek z typu może używać wcześniejszych parametrów, więc typ powstaje z ich wartości.
            let (mut params, mut before) = (vec![], vec![]);
            for p in &d.params {
                params.push(format!("[{}, ({}) => {}]", js_str(&p.name), before.join(", "), self.param_ty(p, &mut cx)));
                cx.declare(&p.name);
                before.push(v(&p.name));
            }
            exports.push((d.name.as_str(), format!("$export({}, {}, [{}])", f_(&d.name), js_str(&d.name), params.join(", "))));
        }
        let mut names = vec![];
        for (name, value) in by_dir(exports) {
            writeln!(ends, "const $x_{name} = {value};").unwrap();
            names.push(format!("$x_{name} as {name}"));
        }
        let mut owner = HashMap::new();
        for (name, (t, _)) in &env.types {
            if let TypeBody::Rhs(terms) = &t.body {
                for t in terms {
                    if let TypeExpr::Name { name: v, .. } = t && !env.is_type(v) {
                        owner.insert(v.as_str(), name.as_str());
                    }
                }
            }
        }
        let (mut types, mut code) = (String::new(), String::new());
        let mut done = BTreeSet::new();
        while let Some(n) = self.used.difference(&done).next().cloned() {
            if let Some(info) = env.fns.get(&n) {
                self.fn_js(&n, info, &mut code);
            }
            self.type_js(&n, &mut types);
            if let Some(t) = owner.get(n.as_str()) {
                self.uses(t);
            }
            done.insert(n);
        }
        let runtime = [include_str!("runtime.js"), include_str!("runtime_web.js")].concat();
        let runtime: String = runtime.lines().filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with("//")).flat_map(|l| [l, "\n"]).collect();
        format!("// sowa build --target js\n{runtime}{types}$init_variants();\n{code}{ends}export {{ {} }};\n", names.join(", "))
    }

    // Testy: przykłady, property, proof, bloki `test` i bloki sowa z dokumentacji.
    pub fn tests(&mut self, project: &Project, test_res: &[String]) -> String {
        let mut out = String::from("const $TESTS = [];\n");
        // Warunków wyniku Bun nie sprawdza na losowych danych.
        for c in cases(self.env, project).iter().filter(|c| c.kind != "result") {
            let mut cx = Cx::new(&c.file, Ret::Plain);
            cx.test = !c.random();
            let mut gens = vec![];
            // Typ może odwoływać się do wcześniejszych parametrów, czyli do wylosowanych już wartości.
            let mut seen = String::new();
            for p in &c.params {
                let t = self.param_ty(p, &mut cx);
                gens.push(format!("[{}, ($p) => {{ {}return {}; }}]", js_str(&p.name), seen, t));
                cx.declare(&p.name);
                let _ = write!(seen, "const {} = $p[{}]; ", v(&p.name), js_str(&p.name));
            }
            let body = self.test_body(c.stmts, &mut cx, test_res);
            writeln!(
                out,
                "$TESTS.push({{kind: {}, fn: {}, file: {}, line: {}, src: {}, gens: [{}], run: async ($R, $p) => {{\n  {}\n{}}}}});",
                js_str(c.kind),
                js_str(&c.fname),
                js_str(&c.file),
                c.line,
                js_str(&c.src),
                gens.join(", "),
                seen,
                body
            )
            .unwrap();
        }
        let bad = project.docs.iter().flat_map(|m| &m.stmts).filter_map(|s| s.as_ref().err());
        self.diags.extend(bad.cloned());
        out
    }

    fn test_body(&mut self, stmts: &[Stmt], cx: &mut Cx, test_res: &[String]) -> String {
        let mut out = String::new();
        for r in test_res {
            if !cx.has(r) {
                cx.declare(r);
                writeln!(out, "  const {} = $R[{}];", v(r), js_str(r)).unwrap();
            }
        }
        cx.steps = true;
        for s in stmts {
            self.stmt(s, cx, &mut out, 1);
        }
        out
    }

    fn assertion(&mut self, expr: &Expr, line: usize, cx: &mut Cx) -> String {
        let src = js_str(&expr.to_string());
        match &expr.kind {
            ExprKind::Bin { op: "==", l, r } => {
                let a = self.expr(l, cx);
                let b = self.expr(r, cx);
                format!("$check_eq({}, {}, {}, {});", a, b, src, line)
            }
            ExprKind::Is { e, ty, neg } => {
                let a = self.expr(e, cx);
                let t = self.ty(ty, cx);
                format!("$check_is({}, {}, {}, {}, {});", a, t, neg, src, line)
            }
            _ => {
                let check = if self.env.no_result(expr) { "$check_done" } else { "$check" };
                let a = self.expr(expr, cx);
                format!("{}({}, {}, {});", check, a, src, line)
            }
        }
    }

    // ---------- instrukcje ----------

    fn block(&mut self, stmts: &[Stmt], cx: &mut Cx, out: &mut String, ind: usize) {
        cx.scopes.push(HashSet::new());
        for s in stmts {
            self.stmt(s, cx, out, ind);
        }
        cx.scopes.pop();
    }

    fn stmt(&mut self, s: &Stmt, cx: &mut Cx, out: &mut String, ind: usize) {
        let pad = "  ".repeat(ind);
        match s {
            Stmt::Set { name, is_var, expr, .. } => {
                let e = self.expr(expr, cx);
                if !*is_var && cx.has(name) {
                    writeln!(out, "{}{} = {};", pad, v(name), e).unwrap();
                } else {
                    let kw = if *is_var { "let" } else { "const" };
                    writeln!(out, "{}{} {} = {};", pad, kw, v(name), e).unwrap();
                    cx.declare(name);
                }
            }
            Stmt::Return { expr, .. } => {
                let e = match expr {
                    Some(e) => self.expr(e, cx),
                    None => "undefined".into(),
                };
                match cx.ret {
                    Ret::Conform => writeln!(out, "{}return $conform($rt, {}, $rtn);", pad, e).unwrap(),
                    Ret::Plain => writeln!(out, "{}return {};", pad, e).unwrap(),
                    Ret::Throw => writeln!(out, "{}throw new $Ret({});", pad, e).unwrap(),
                }
            }
            Stmt::Expr { expr, line } if cx.steps => {
                let c = self.assertion(expr, *line, cx);
                writeln!(out, "{}{}", pad, c).unwrap();
            }
            Stmt::Expr { expr, .. } => {
                let e = self.expr(expr, cx);
                writeln!(out, "{}{};", pad, e).unwrap();
            }
            Stmt::If { cond, then, els, .. } => {
                let c = self.expr(cond, cx);
                writeln!(out, "{}if ($bool({})) {{", pad, c).unwrap();
                self.block(then, cx, out, ind + 1);
                if let Some(e) = els {
                    writeln!(out, "{}}} else {{", pad).unwrap();
                    self.block(e, cx, out, ind + 1);
                }
                writeln!(out, "{}}}", pad).unwrap();
            }
            Stmt::While { cond, body, .. } => {
                let c = self.expr(cond, cx);
                writeln!(out, "{}while ($bool({})) {{", pad, c).unwrap();
                self.block(body, cx, out, ind + 1);
                writeln!(out, "{}}}", pad).unwrap();
            }
            Stmt::For { var, iter, body, .. } => {
                let it = self.expr(iter, cx);
                writeln!(out, "{}for (const {} of $iter({})) {{", pad, v(var), it).unwrap();
                cx.scopes.push(HashSet::new());
                cx.declare(var);
                self.block(body, cx, out, ind + 1);
                cx.scopes.pop();
                writeln!(out, "{}}}", pad).unwrap();
            }
            Stmt::Match { subjects, arms, line } => {
                let mut subs = vec![];
                writeln!(out, "{}{{", pad).unwrap();
                for sub in subjects {
                    let t = cx.tmp();
                    let e = self.expr(sub, cx);
                    writeln!(out, "{}  const {} = {};", pad, t, e).unwrap();
                    subs.push(t);
                }
                let mut first = true;
                for arm in arms {
                    let mut conds = vec![];
                    let mut binds = vec![];
                    let all_wild = arm.pats.len() == 1 && matches!(arm.pats[0], Pat::Wild);
                    if !all_wild {
                        if arm.pats.len() != subs.len() {
                            self.err(cx, arm.line, t!("the branch has {} patterns, and match has {} values", "gałąź ma {} wzorców, a match {} wartości", arm.pats.len(), subs.len()));
                        }
                        for (p, s) in arm.pats.iter().zip(subs.iter()) {
                            self.pat(p, s, cx, &mut conds, &mut binds);
                        }
                    }
                    let c = if conds.is_empty() { "true".to_string() } else { conds.join(" && ") };
                    writeln!(out, "{}  {}if ({}) {{", pad, if first { "" } else { "else " }, c).unwrap();
                    first = false;
                    cx.scopes.push(HashSet::new());
                    for (n, acc) in &binds {
                        writeln!(out, "{}    const {} = {};", pad, v(n), acc).unwrap();
                        cx.declare(n);
                    }
                    self.block(&arm.body, cx, out, ind + 2);
                    cx.scopes.pop();
                    writeln!(out, "{}  }}", pad).unwrap();
                }
                writeln!(out, "{}  else $nomatch([{}], {}, {});", pad, subs.join(", "), js_str(&cx.file), line).unwrap();
                writeln!(out, "{}}}", pad).unwrap();
            }
        }
    }

    fn pat(&mut self, p: &Pat, acc: &str, cx: &mut Cx, conds: &mut Vec<String>, binds: &mut Vec<(String, String)>) {
        match p {
            Pat::Wild => {}
            Pat::Str(s) => conds.push(format!("{} === {}", acc, js_str(s))),
            Pat::Bind(n) => binds.push((n.clone(), acc.to_string())),
            Pat::List(ps) => {
                conds.push(format!("Array.isArray({}) && {}.length === {}", acc, acc, ps.len()));
                for (i, p) in ps.iter().enumerate() {
                    self.pat(p, &format!("{}[{}]", acc, i), cx, conds, binds);
                }
            }
            Pat::Name { name, bind } => {
                if self.env.variants.contains_key(name) && !self.env.is_type(name) {
                    self.uses(name);
                    conds.push(format!("$isv({}, {})", acc, js_str(name)));
                } else if self.env.is_type(name) {
                    let t = self.ty(
                        &TypeExpr::Name {
                            name: name.clone(),
                            args: vec![],
                            cond: None,
                            fields: None,
                            line: 0,
                        },
                        cx,
                    );
                    conds.push(format!("$is({}, {})", t, acc));
                } else {
                    self.err(cx, 0, t!("unknown variant or type {} in the pattern", "nieznany wariant albo typ {} we wzorcu", name));
                }
                if let Some(b) = bind {
                    binds.push((b.clone(), acc.to_string()));
                }
            }
        }
    }

    // ---------- wyrażenia ----------

    fn aw(&self, cx: &Cx, e: String) -> String {
        if cx.sync || self.web { e } else { format!("(await {})", e) }
    }

    fn async_(&self) -> &'static str {
        if self.web { "" } else { "async " }
    }

    fn expr(&mut self, e: &Expr, cx: &mut Cx) -> String {
        match &e.kind {
            ExprKind::Int(n) => format!("{}", n),
            ExprKind::Dec(s) => format!("$dec({})", js_str(s)),
            ExprKind::Float(s) => {
                self.not_in_bun(cx, e.line, "Float");
                s.clone()
            }
            ExprKind::Str(s) => js_str(s),
            ExprKind::Bool(b) => format!("{}", b),
            ExprKind::Html(segs) => {
                let mut places = crate::html::known_places(segs).into_iter();
                let parts: Vec<String> = segs
                    .iter()
                    .map(|s| match s {
                        HtmlSeg::Lit(t) => format!("[$html_part, $raw({})]", js_str(t)),
                        HtmlSeg::Expr(x) => {
                            let put = match places.next().unwrap() {
                                Spot::Text => "$html_part",
                                Spot::Attr => "$html_attr",
                                Spot::Url => "$html_url",
                                Spot::Tag => "$html_tag",
                            };
                            format!("[{}, {}]", put, self.expr(x, cx))
                        }
                    })
                    .collect();
                format!("$html([{}])", parts.join(", "))
            }
            ExprKind::Ident(n) => {
                if cx.has(n) {
                    v(n)
                } else if self.env.variants.contains_key(n) {
                    self.uses(n);
                    if self.missing(n) {
                        self.not_in_bun(cx, e.line, n);
                    }
                    format!("$V[{}]", js_str(n))
                } else {
                    let hint = match n.as_str() {
                        own if own == cx.param => tr("; in the type of a parameter its value is called `value`", "; w typie parametru jego wartość nazywa się `value`"),
                        "break" => tr("; there is no break: move the loop to a function and leave it with return", "; nie ma break: przenieś pętlę do funkcji i wyjdź z niej przez return"),
                        "continue" => tr("; there is no continue: put the rest of the loop under if", "; nie ma continue: resztę pętli włóż pod if"),
                        "NaN" => tr("; there is no NaN or infinity", "; nie ma NaN ani nieskończoności"),
                        "rust" => tr("; only Rust libraries from [libraries] have the prefix rust.", "; przedrostek rust. mają tylko biblioteki w Ruście z [libraries]"),
                        _ if self.env.fns.keys().any(|k| crate::library::split(k).is_some_and(|(l, _)| l.strip_prefix("rust.") == Some(n))) => {
                            &t!("; this is a Rust library, so write rust.{}", "; to biblioteka w Ruście, więc napisz rust.{}", n)
                        }
                        _ => &crate::dirs::hint(n, self.env.variants.keys()),
                    };
                    self.err(cx, e.line, t!("unknown name {}{}", "nieznana nazwa {}{}", n, hint));
                    "undefined".into()
                }
            }
            ExprKind::List(xs) => {
                let a: Vec<String> = xs.iter().map(|x| self.expr(x, cx)).collect();
                format!("[{}]", a.join(", "))
            }
            ExprKind::Call { name, args } => self.call(name, args, e.line, cx),
            ExprKind::Method { obj, name, targs, args } => {
                if cx.sync {
                    self.err(cx, e.line, tr("a type condition cannot have method calls", "w warunku typu nie ma wywołań metod"));
                }
                if METHODS_NOT_IN_BUN.contains(&name.as_str()) {
                    self.not_in_bun(cx, e.line, &t!("the method {}", "metody {}", name));
                }
                let o = self.expr(obj, cx);
                let mut pos = vec![];
                let mut named = vec![];
                for a in args {
                    let x = self.expr(&a.value, cx);
                    match &a.name {
                        Some(n) => named.push(format!("{}: {}", n, x)),
                        None => pos.push(x),
                    }
                }
                let ts: Vec<String> = targs.iter().map(|t| self.ty(t, cx)).collect();
                let call = format!(
                    "$call({}, {}, [{}], {{{}}}, [{}], {})",
                    o,
                    js_str(name),
                    pos.join(", "),
                    named.join(", "),
                    ts.join(", "),
                    e.line
                );
                self.aw(cx, call)
            }
            ExprKind::Field { obj, name } => {
                let o = self.expr(obj, cx);
                format!("$f({}, {})", o, js_str(name))
            }
            ExprKind::Bin { op, l, r } => {
                let a = self.expr(l, cx);
                let b = self.expr(r, cx);
                match *op {
                    "+" => format!("$add({}, {})", a, b),
                    "-" => format!("$sub({}, {})", a, b),
                    "*" => format!("$mul({}, {})", a, b),
                    "/" => format!("$div({}, {})", a, b),
                    "%" => format!("$mod({}, {})", a, b),
                    "==" => format!("$eq({}, {})", a, b),
                    "!=" => format!("!$eq({}, {})", a, b),
                    "<" | "<=" | ">" | ">=" => format!("($cmp({}, {}) {} 0)", a, b, op),
                    "&&" => format!("($bool({}) && $bool({}))", a, b),
                    "||" => format!("($bool({}) || $bool({}))", a, b),
                    _ => unreachable!(),
                }
            }
            ExprKind::Not(x) => format!("!$bool({})", self.expr(x, cx)),
            ExprKind::Neg(x) => format!("$neg({})", self.expr(x, cx)),
            ExprKind::Is { e: x, ty, neg } => {
                let a = self.expr(x, cx);
                let t = self.ty(ty, cx);
                format!("{}$is({}, {})", if *neg { "!" } else { "" }, t, a)
            }
            ExprKind::As { e: x, ty, alt } => {
                let a = self.expr(x, cx);
                let t = self.ty(ty, cx);
                let src = js_str(&format!("{}", ty));
                match alt.as_deref() {
                    None => format!("$as_strict({}, {}, {})", t, a, src),
                    Some(alt) => {
                        if cx.sync {
                            self.err(cx, e.line, tr("a type condition cannot have `or`", "w warunku typu nie ma `or`"));
                        }
                        let tv = cx.tmp();
                        let body = match alt {
                            Alt::Value(x) => format!("return {};", self.expr(x, cx)),
                            Alt::Return(x) => {
                                let r = match x {
                                    Some(x) => self.expr(x, cx),
                                    None => "undefined".into(),
                                };
                                format!("throw new $Ret({});", r)
                            }
                            Alt::Block(stmts) => {
                                let saved = cx.ret;
                                cx.ret = Ret::Throw;
                                let mut b = String::new();
                                self.block(stmts, cx, &mut b, 3);
                                cx.ret = saved;
                                format!("\n{}      $orblock_end();\n    ", b)
                            }
                        };
                        self.aw(cx, format!("({}({}) => {{ if ({} !== $FAIL) return {}; {} }})($as({}, {}))", self.async_(), tv, tv, tv, body, t, a))
                    }
                }
            }
            ExprKind::With { e: x, fields } => {
                let a = self.expr(x, cx);
                let fs: Vec<String> = fields.iter().map(|(n, val)| format!("{}: {}", n, self.expr(val, cx))).collect();
                format!("$with({}, {{{}}})", a, fs.join(", "))
            }
            ExprKind::Lambda { param, body } => {
                if cx.sync {
                    self.err(cx, e.line, tr("a type condition cannot have lambdas", "w warunku typu nie ma lambd"));
                }
                cx.scopes.push(HashSet::new());
                cx.declare(param);
                let saved = cx.ret;
                cx.ret = Ret::Plain;
                let out = match body {
                    LambdaBody::Expr(x) => {
                        let b = self.expr(x, cx);
                        format!(
                            "({}({}) => {{ try {{ return {}; }} catch ($e) {{ return $leave($e, {}); }} }})",
                            self.async_(),
                            v(param),
                            b,
                            v(param)
                        )
                    }
                    LambdaBody::Block(stmts) => {
                        let mut b = String::new();
                        self.block(stmts, cx, &mut b, 3);
                        format!(
                            "({}({}) => {{ try {{\n{}  }} catch ($e) {{ return $leave($e, {}); }} }})",
                            self.async_(),
                            v(param),
                            b,
                            v(param)
                        )
                    }
                };
                cx.ret = saved;
                cx.scopes.pop();
                out
            }
            ExprKind::Try(x) => {
                if cx.sync {
                    self.err(cx, e.line, tr("a type condition cannot have `try`", "w warunku typu nie ma `try`"));
                    return "undefined".into();
                }
                let rest = self.env.try_rest(x);
                if rest.is_empty() {
                    let ExprKind::Call { name, .. } = &x.kind else {
                        self.err(cx, e.line, tr("`try` stands only before a function call or a permission method with errors",
                            "`try` stoi tylko przed wywołaniem funkcji albo metodą uprawnienia z błędami"));
                        return "undefined".into();
                    };
                    let told = self.diags.len();
                    let c = self.expr(x, cx);
                    // O nieznanej funkcji mówi już samo wywołanie.
                    if self.diags.len() == told {
                        self.err(cx, e.line, t!("`try`: the result {} has no error variants", "`try`: wynik {} nie ma wariantów błędu", name));
                    }
                    return c;
                }
                // Warunki w typie błędu nie mogą odwoływać się do parametrów wołanej funkcji.
                let t = self.ty(&TypeExpr::Union(rest), cx);
                let c = self.expr(x, cx);
                format!("$try({}, {})", c, t)
            }
        }
    }

    // Ten backend nie uruchamia programu w teście, ale to on zgłasza błędy w krokach testów.
    fn run_main(&mut self, args: &[Arg], line: usize, cx: &mut Cx) {
        for (i, a) in args.iter().enumerate() {
            self.expr(&a.value, cx);
            let known = a.name.as_deref().is_some_and(|n| RUN_MAIN_ARGS.iter().any(|(k, _)| *k == n));
            if !known || args[..i].iter().any(|b| b.name == a.name) {
                self.err(cx, line, tr("run_main takes at most args and input, with names: run_main(args: [\"file.txt\"], input: \"Marta\\n\")",
                    "run_main bierze najwyżej args i input, z nazwami: run_main(args: [\"plik.txt\"], input: \"Marta\\n\")"));
                break;
            }
        }
        if cx.test {
            self.not_in_bun(cx, line, RUN_MAIN);
        } else {
            self.err(cx, line, tr("run_main runs the program only in tests: in example, in a `test` block and in a sowa block in docs/",
                "run_main uruchamia program tylko w testach: w example, w bloku `test` i w bloku sowa w docs/"));
        }
    }

    fn call(&mut self, name: &str, args: &[Arg], line: usize, cx: &mut Cx) -> String {
        let env = self.env;
        if let Some(info) = env.fns.get(name) {
            if cx.sync {
                self.err(cx, line, t!("a type condition cannot call the function {}: conditions are pure and simple", "warunek typu nie może wołać funkcji {}: warunki są czyste i proste", name));
                return "undefined".into();
            }
            let d = info.decl();
            let mut slots: Vec<Option<String>> = vec![None; d.params.len()];
            let mut i = 0;
            for a in args {
                let x = self.expr(&a.value, cx);
                match &a.name {
                    Some(n) => match d.params.iter().position(|p| &p.name == n) {
                        Some(k) => slots[k] = Some(x),
                        None => self.err(cx, line, t!("{} has no parameter {}", "{} nie ma parametru {}", name, n)),
                    },
                    None => {
                        if i < slots.len() {
                            slots[i] = Some(x);
                        } else {
                            self.err(cx, line, t!("too many arguments for {}", "za dużo argumentów dla {}", name));
                        }
                        i += 1;
                    }
                }
            }
            let a: Vec<String> = slots
                .into_iter()
                .enumerate()
                .map(|(k, s)| {
                    s.unwrap_or_else(|| {
                        self.diags
                            .push(Diag::new(&cx.file, line, t!("missing argument {} for {}", "brak argumentu {} dla {}", d.params[k].name, name)));
                        "undefined".into()
                    })
                })
                .collect();
            self.uses(name);
            return self.aw(cx, format!("{}({})", f_(name), a.join(", ")));
        }
        if env.record_fields(name).is_some() || env.variant_fields(name).is_some() {
            let fs: Vec<String> = args
                .iter()
                .map(|a| {
                    let x = self.expr(&a.value, cx);
                    format!("{}: {}", a.name.clone().unwrap_or_default(), x)
                })
                .collect();
            self.uses(name);
            let f = if env.record_fields(name).is_some() { "$mk" } else { "$mkv" };
            return format!("{}({}, {{{}}})", f, js_str(name), fs.join(", "));
        }
        if name == RUN_MAIN {
            self.run_main(args, line, cx);
            return "undefined".into();
        }
        // Biblioteki i tak nie działają w Bunie (project_not_in_bun), a ten generator chodzi też przy check.
        if name.starts_with(crate::rustlib::CALL) {
            if self.web {
                self.not_in_bun(cx, line, tr("Rust libraries", "bibliotek w Ruście"));
            }
            return "undefined".into();
        }
        if let Some((_, is_async)) = builtin_fn(name) {
            if self.missing(name) {
                self.not_in_bun(cx, line, name);
            }
            let a: Vec<String> = args.iter().map(|a| self.expr(&a.value, cx)).collect();
            let c = format!("$b.{}({})", name, a.join(", "));
            if is_async {
                if cx.sync {
                    self.err(cx, line, t!("a type condition cannot have {}", "w warunku typu nie ma {}", name));
                }
                return self.aw(cx, c);
            }
            return c;
        }
        let hint = match name {
            "print" | "println" => tr("; terminal.write(…) writes text, and terminal: Terminal must be a function parameter",
                "; tekst wypisuje terminal.write(…), a terminal: Terminal musi być parametrem funkcji"),
            "float" => tr("; to_float(n) converts an Int, and parse_float(s) a text", "; Int zamienia to_float(n), a napis parse_float(s)"),
            "int" => tr("; floor(x) converts a Float to Int, and parse_int(s) a text", "; Float na Int zamienia floor(x), a napis parse_int(s)"),
            "str" => tr("; to_string(x) makes a text from a value", "; napis z wartości robi to_string(x)"),
            "Map" | "dict" | "HashMap" => tr("; an empty map is empty_map()", "; pusty słownik to empty_map()"),
            _ => &crate::dirs::hint(name, self.env.fns.keys().chain(self.env.types.keys()).chain(self.env.variants.keys())),
        };
        self.err(cx, line, t!("unknown function {}{}", "nieznana funkcja {}{}", name, hint));
        "undefined".into()
    }
}

pub fn is_cap(t: &TypeExpr) -> bool {
    matches!(t, TypeExpr::Name { name, .. } if CAPS.contains(&name.as_str()))
}

// Podpowiedzi dla generatora w property: z warunku typu, bez rozwiązywania go.
fn hints(c: &Cond) -> String {
    let mut h: Vec<String> = vec![];
    let mut conj = vec![];
    flatten_and(&c.expr, &mut conj);
    let is_p = |e: &Expr| matches!(&e.kind, ExprKind::Ident(n) if *n == c.param);
    let len_of_p = |e: &Expr| matches!(&e.kind, ExprKind::Call { name, args } if name == "len" && args.len() == 1 && is_p(&args[0].value));
    let num = |e: &Expr| match &e.kind {
        ExprKind::Int(n) => Some(n.to_string()),
        ExprKind::Dec(s) => Some(s.clone()),
        ExprKind::Neg(x) => match &x.kind {
            ExprKind::Int(n) => Some(format!("-{}", n)),
            _ => None,
        },
        _ => None,
    };
    for e in conj {
        match &e.kind {
            ExprKind::Bin { op, l, r } if is_p(l) => {
                if let Some(n) = num(r) {
                    match *op {
                        ">" => h.push(format!("min: {}, min_ex: true", n)),
                        ">=" => h.push(format!("min: {}", n)),
                        "<" => h.push(format!("max: {}, max_ex: true", n)),
                        "<=" => h.push(format!("max: {}", n)),
                        _ => {}
                    }
                }
            }
            ExprKind::Bin { op, l, r } if len_of_p(l) => {
                if let Some(n) = num(r) {
                    match *op {
                        "==" => h.push(format!("len: {}", n)),
                        ">" => h.push(format!("minlen: {} + 1", n)),
                        ">=" => h.push(format!("minlen: {}", n)),
                        "<" => h.push(format!("maxlen: {} - 1", n)),
                        "<=" => h.push(format!("maxlen: {}", n)),
                        _ => {}
                    }
                }
            }
            ExprKind::Call { name, args } if !args.is_empty() && is_p(&args[0].value) => {
                let s = args
                    .get(1)
                    .and_then(|a| if let ExprKind::Str(s) = &a.value.kind { Some(s.clone()) } else { None });
                match (name.as_str(), s) {
                    ("matches", Some(s)) => h.push(format!("re: {}", js_str(&s))),
                    ("starts_with", Some(s)) => h.push(format!("prefix: {}", js_str(&s))),
                    ("only_digits", _) => h.push("digits: true".into()),
                    ("valid_email", _) => h.push("email: true".into()),
                    ("nip_checksum_ok", _) => h.push("digits: true".into()),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    format!("{{{}}}", h.join(", "))
}

fn flatten_and<'e>(e: &'e Expr, out: &mut Vec<&'e Expr>) {
    match &e.kind {
        ExprKind::Bin { op: "&&", l, r } => {
            flatten_and(l, out);
            flatten_and(r, out);
        }
        _ => out.push(e),
    }
}
