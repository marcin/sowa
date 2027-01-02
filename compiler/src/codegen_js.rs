// Generator modułu JavaScriptu dla strony (`sowa build --target js`): funkcje z src/ bez uprawnień i tylko to,
// do czego one dochodzą. Błędy w programie znalazły już wcześniej check.rs i names.rs.
//
// Nazwy: zmienne v_nazwa, funkcje f_nazwa, wbudowane $b.nazwa, warianty bez danych $V.nazwa.
//
// Co generator umie, wynika z runtime.js. Nowy typ albo nowa funkcja języka, których tam nie ma, to dla
// `--target js` błąd „nie zna jeszcze …”, bez żadnej zmiany tutaj.

use crate::ast::*;
use crate::env::*;
use crate::html::Spot;
use crate::runtime::{pl, tr};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write;

const RUNTIME: &str = include_str!("runtime.js");

// Czy runtime.js ma typ prosty ($P), funkcję wbudowaną albo metodę listy ($b) o tej nazwie.
fn in_runtime(name: &str, kind: &str) -> bool {
    RUNTIME.contains(&format!("\n  {name}: {kind}"))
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
    tmp: usize,
    file: String,
}

impl Cx {
    fn new(file: &str) -> Cx {
        Cx { scopes: vec![HashSet::new()], ret: Ret::Conform, tmp: 0, file: file.to_string() }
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

struct Gen<'a> {
    env: &'a Env<'a>,
    // Miejsca, w których program używa czegoś, czego runtime.js nie zna.
    missing: Vec<Diag>,
    // Funkcje, typy i warianty, do których dochodzą funkcje dla strony. Tylko one trafiają do app.js.
    used: BTreeSet<String>,
}

fn js_str(s: &str) -> String {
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
    format!("v_{name}")
}

// Funkcja z katalogu jest w obiekcie o jego nazwie: `sales.total` to `sales = { total: … }`, a `sales.old.total`
// to `sales = { old: { total: … } }`.
fn by_dir(fns: Vec<(&str, String)>) -> BTreeMap<&str, String> {
    let (mut out, mut dirs) = (BTreeMap::new(), BTreeMap::<_, Vec<_>>::new());
    for (name, value) in fns {
        match name.split_once('.') {
            Some((dir, own)) => dirs.entry(dir).or_default().push((own, value)),
            None => _ = out.insert(name, value),
        }
    }
    for (dir, fns) in dirs {
        let fields: Vec<String> = by_dir(fns).into_iter().map(|(own, value)| format!("{own}: {value}")).collect();
        out.insert(dir, format!("{{ {} }}", fields.join(", ")));
    }
    out
}

// Treść app.js albo miejsca z tym, czego runtime.js nie zna.
pub fn module(env: &Env, fns: &[&FnDecl]) -> Result<String, Vec<Diag>> {
    let mut g = Gen { env, missing: vec![], used: BTreeSet::new() };
    let js = g.module(fns);
    if g.missing.is_empty() { Ok(js) } else { Err(g.missing) }
}

impl Gen<'_> {
    fn module(&mut self, fns: &[&FnDecl]) -> String {
        let env = self.env;
        let mut exports = vec![];
        for d in fns {
            self.uses(&d.name);
            let mut cx = Cx::new("");
            // Warunek z typu może używać wcześniejszych parametrów, więc typ powstaje z ich wartości.
            let (mut params, mut before) = (vec![], vec![]);
            for p in &d.params {
                params.push(format!("[{}, ({}) => {}]", js_str(&p.name), before.join(", "), self.ty(&p.ty, &mut cx)));
                cx.declare(&p.name);
                before.push(v(&p.name));
            }
            exports.push((d.name.as_str(), format!("$export({}, {}, [{}])", f_(&d.name), js_str(&d.name), params.join(", "))));
        }
        let (mut ends, mut names) = (String::new(), vec![]);
        for (name, value) in by_dir(exports) {
            writeln!(ends, "const $x_{name} = {value};").unwrap();
            names.push(format!("$x_{name} as {name}"));
        }
        // Wariant powstaje razem ze swoim typem. Te z runtime.js, np. NoValue, już są, więc nie pociągają za
        // sobą typu, który je wymienia (np. typu z biblioteki, którego strona nie używa).
        let known = RUNTIME.lines().find(|l| l.contains("$VD[n] = null")).unwrap_or("");
        let mut owner = HashMap::new();
        for (name, (t, _)) in &env.types {
            let TypeBody::Rhs(terms) = &t.body else { continue };
            for t in terms {
                if let TypeExpr::Name { name: v, .. } = t && !env.is_type(v) && !known.contains(&js_str(v)) {
                    owner.insert(v.as_str(), name.as_str());
                }
            }
        }
        let (mut types, mut code) = (String::new(), String::new());
        let mut done = BTreeSet::new();
        while let Some(n) = self.used.difference(&done).next().cloned() {
            self.fn_js(&n, &mut code);
            self.type_js(&n, &mut types);
            if let Some(t) = owner.get(n.as_str()) {
                self.uses(t);
            }
            done.insert(n);
        }
        let runtime: String = RUNTIME.lines().filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with("//")).flat_map(|l| [l, "\n"]).collect();
        format!("// sowa build --target js\n{runtime}{types}$init_variants();\n{code}{ends}export {{ {} }};\n", names.join(", "))
    }

    // Wiersz 0 mają typy ze wzorców; wartość takiego typu powstaje w innym miejscu, z wierszem.
    fn missing(&mut self, cx: &Cx, line: usize, name: &str) {
        let msg = t!("--target js does not support {} yet", "--target js nie zna jeszcze {}", name);
        if line > 0 && !self.missing.iter().any(|d| d.file == cx.file && d.line == line && d.msg == msg) {
            self.missing.push(Diag::new(&cx.file, line, msg));
        }
    }

    fn uses(&mut self, name: &str) {
        self.used.insert(name.to_string());
    }

    // ---------- typy ----------

    fn ty(&mut self, t: &TypeExpr, cx: &mut Cx) -> String {
        let (name, args, cond, line) = match t {
            TypeExpr::Union(v) => {
                let a: Vec<String> = v.iter().map(|x| self.ty(x, cx)).collect();
                return format!("$union([{}])", a.join(", "));
            }
            TypeExpr::Name { name, args, cond, line, .. } => (name, args, cond, *line),
        };
        self.uses(name);
        let base = if in_runtime(name, "{") {
            format!("$P.{name}")
        } else if name == "List" && args.len() == 1 {
            format!("$list({})", self.ty(&args[0], cx))
        } else if self.env.types.contains_key(name) || RUNTIME.contains(&format!("\n$T.{name} =")) {
            format!("$ref({})", js_str(name))
        } else if self.variant(name) {
            format!("$var({})", js_str(name))
        } else {
            self.missing(cx, line, name);
            return "$P.Any".into();
        };
        let Some(c) = cond else { return base };
        cx.scopes.push(HashSet::new());
        cx.declare(VALUE);
        let body = self.expr(c, cx);
        cx.scopes.pop();
        format!("$refine({}, ({}) => {}, {})", base, v(VALUE), body, js_str(&t.to_string()))
    }

    // Wariant z programu albo z runtime.js.
    fn variant(&self, name: &str) -> bool {
        let own = self.env.variants.get(name).is_some_and(|x| x.line > 0);
        own || RUNTIME.lines().any(|l| l.starts_with("for (const n of [") && l.contains(&js_str(name)))
    }

    fn fields(&mut self, fields: &[Field], cx: &mut Cx) -> String {
        let fs: Vec<String> = fields.iter().map(|f| format!("[{}, {}]", js_str(&f.name), self.ty(&f.ty, cx))).collect();
        format!("[{}]", fs.join(", "))
    }

    fn type_js(&mut self, name: &str, out: &mut String) {
        let env = self.env;
        let Some((t, f)) = env.types.get(name) else { return };
        let (n, mut cx) = (js_str(name), Cx::new(&f.path));
        let terms = match &t.body {
            TypeBody::Record(fields) => {
                let fs = self.fields(fields, &mut cx);
                writeln!(out, "$T[{n}] = $rec({n}, {fs});").unwrap();
                return;
            }
            TypeBody::Rhs(terms) => terms,
        };
        let mut alts = vec![];
        for term in terms {
            let TypeExpr::Name { name: tn, fields, .. } = term else { continue };
            if env.is_type(tn) {
                alts.push(self.ty(term, &mut cx));
                continue;
            }
            let fs = fields.as_ref().map_or("null".into(), |fs| self.fields(fs, &mut cx));
            writeln!(out, "$VD[{}] = {};", js_str(tn), fs).unwrap();
            alts.push(format!("$var({})", js_str(tn)));
        }
        let d = if alts.len() == 1 { alts.pop().unwrap() } else { format!("$union([{}])", alts.join(", ")) };
        writeln!(out, "$T[{n}] = $named({n}, {d});").unwrap();
    }

    // ---------- funkcje ----------

    fn fn_js(&mut self, name: &str, out: &mut String) {
        let env = self.env;
        let Some(info) = env.fns.get(name) else { return };
        let (Some(body), Some((d, f))) = (info.body(), info.imp) else { return };
        let mut cx = Cx::new(&f.path);
        let params: Vec<String> = d.params.iter().map(|p| v(&p.name)).collect();
        writeln!(out, "function {}({}) {{", f_(name), params.join(", ")).unwrap();
        for p in &d.params {
            let t = self.ty(&p.ty, &mut cx);
            cx.declare(&p.name);
            writeln!(out, "  {0} = $conform({t}, {0}, {1});", v(&p.name), js_str(&format!("{name}: parameter {}", p.name))).unwrap();
        }
        let t = d.ret.as_ref().map_or("$P.Any".into(), |r| self.ty(r, &mut cx));
        writeln!(out, "  const $rt = {t};\n  const $rtn = {};\n  try {{", js_str(&format!("{name}: result"))).unwrap();
        self.block(body, &mut cx, out, 2);
        writeln!(out, "  }} catch ($e) {{ if ($e instanceof $Ret) return $conform($rt, $e.v, $rtn); throw $e; }}\n}}").unwrap();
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
                let kw = match (*is_var, cx.has(name)) {
                    (true, _) => "let ",
                    (false, true) => "",
                    (false, false) => "const ",
                };
                writeln!(out, "{pad}{kw}{} = {e};", v(name)).unwrap();
                cx.declare(name);
            }
            Stmt::Return { expr, .. } => {
                let e = expr.as_ref().map_or("undefined".into(), |e| self.expr(e, cx));
                match cx.ret {
                    Ret::Conform => writeln!(out, "{pad}return $conform($rt, {e}, $rtn);").unwrap(),
                    Ret::Plain => writeln!(out, "{pad}return {e};").unwrap(),
                    Ret::Throw => writeln!(out, "{pad}throw new $Ret({e});").unwrap(),
                }
            }
            Stmt::Expr { expr, .. } => {
                let e = self.expr(expr, cx);
                writeln!(out, "{pad}{e};").unwrap();
            }
            Stmt::If { cond, then, els, .. } => {
                let c = self.expr(cond, cx);
                writeln!(out, "{pad}if ($bool({c})) {{").unwrap();
                self.block(then, cx, out, ind + 1);
                if let Some(e) = els {
                    writeln!(out, "{pad}}} else {{").unwrap();
                    self.block(e, cx, out, ind + 1);
                }
                writeln!(out, "{pad}}}").unwrap();
            }
            Stmt::While { cond, body, .. } => {
                let c = self.expr(cond, cx);
                writeln!(out, "{pad}while ($bool({c})) {{").unwrap();
                self.block(body, cx, out, ind + 1);
                writeln!(out, "{pad}}}").unwrap();
            }
            Stmt::For { var, iter, body, .. } => {
                let it = self.expr(iter, cx);
                writeln!(out, "{pad}for (const {} of $iter({it})) {{", v(var)).unwrap();
                cx.scopes.push(HashSet::new());
                cx.declare(var);
                self.block(body, cx, out, ind + 1);
                cx.scopes.pop();
                writeln!(out, "{pad}}}").unwrap();
            }
            Stmt::Match { subjects, arms, line } => self.match_js(subjects, arms, *line, cx, out, ind),
        }
    }

    fn match_js(&mut self, subjects: &[Expr], arms: &[Arm], line: usize, cx: &mut Cx, out: &mut String, ind: usize) {
        let pad = "  ".repeat(ind);
        writeln!(out, "{pad}{{").unwrap();
        let mut subs = vec![];
        for sub in subjects {
            let (t, e) = (cx.tmp(), self.expr(sub, cx));
            writeln!(out, "{pad}  const {t} = {e};").unwrap();
            subs.push(t);
        }
        for (i, arm) in arms.iter().enumerate() {
            let (mut conds, mut binds) = (vec![], vec![]);
            for (p, s) in arm.pats.iter().zip(&subs) {
                self.pat(p, s, cx, &mut conds, &mut binds);
            }
            let c = if conds.is_empty() { "true".to_string() } else { conds.join(" && ") };
            writeln!(out, "{pad}  {}if ({c}) {{", if i == 0 { "" } else { "else " }).unwrap();
            cx.scopes.push(HashSet::new());
            for (n, acc) in &binds {
                writeln!(out, "{pad}    const {} = {acc};", v(n)).unwrap();
                cx.declare(n);
            }
            self.block(&arm.body, cx, out, ind + 2);
            cx.scopes.pop();
            writeln!(out, "{pad}  }}").unwrap();
        }
        writeln!(out, "{pad}  else $nomatch([{}], {}, {line});\n{pad}}}", subs.join(", "), js_str(&cx.file)).unwrap();
    }

    fn pat(&mut self, p: &Pat, acc: &str, cx: &mut Cx, conds: &mut Vec<String>, binds: &mut Vec<(String, String)>) {
        match p {
            Pat::Wild => {}
            Pat::Str(s) => conds.push(format!("{acc} === {}", js_str(s))),
            Pat::Bind(n) => binds.push((n.clone(), acc.to_string())),
            Pat::List(ps) => {
                conds.push(format!("Array.isArray({acc}) && {acc}.length === {}", ps.len()));
                for (i, p) in ps.iter().enumerate() {
                    self.pat(p, &format!("{acc}[{i}]"), cx, conds, binds);
                }
            }
            Pat::Name { name, bind } => {
                let t = self.ty(&named(name), cx);
                conds.push(format!("$is({t}, {acc})"));
                binds.extend(bind.iter().map(|b| (b.clone(), acc.to_string())));
            }
        }
    }

    // ---------- wyrażenia ----------

    fn exprs<'e>(&mut self, xs: impl IntoIterator<Item = &'e Expr>, cx: &mut Cx) -> String {
        xs.into_iter().map(|x| self.expr(x, cx)).collect::<Vec<_>>().join(", ")
    }

    fn expr(&mut self, e: &Expr, cx: &mut Cx) -> String {
        match &e.kind {
            ExprKind::Int(n) => n.to_string(),
            ExprKind::Dec(s) => format!("$dec({})", js_str(s)),
            ExprKind::Float(s) => {
                self.missing(cx, e.line, "Float");
                s.clone()
            }
            ExprKind::Str(s) => js_str(s),
            ExprKind::Bool(b) => b.to_string(),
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
                            format!("[{put}, {}]", self.expr(x, cx))
                        }
                    })
                    .collect();
                format!("$html([{}])", parts.join(", "))
            }
            ExprKind::Ident(n) if cx.has(n) => v(n),
            ExprKind::Ident(n) => {
                self.uses(n);
                if !self.variant(n) {
                    self.missing(cx, e.line, n);
                }
                format!("$V[{}]", js_str(n))
            }
            ExprKind::List(xs) => format!("[{}]", self.exprs(xs, cx)),
            ExprKind::Call { name, args } => self.call(name, args, e.line, cx),
            ExprKind::Method { obj, name, args, .. } => {
                if !in_runtime(name, "(") {
                    self.missing(cx, e.line, name);
                }
                let all = self.exprs([&**obj].into_iter().chain(args.iter().map(|a| &a.value)), cx);
                format!("$b.{name}({all})")
            }
            ExprKind::Field { obj, name } => format!("$f({}, {})", self.expr(obj, cx), js_str(name)),
            ExprKind::Bin { op, l, r } => {
                let (a, b) = (self.expr(l, cx), self.expr(r, cx));
                match *op {
                    "+" => format!("$add({a}, {b})"),
                    "-" => format!("$sub({a}, {b})"),
                    "*" => format!("$mul({a}, {b})"),
                    "/" => format!("$div({a}, {b})"),
                    "%" => format!("$mod({a}, {b})"),
                    "==" => format!("$eq({a}, {b})"),
                    "!=" => format!("!$eq({a}, {b})"),
                    "&&" | "||" => format!("($bool({a}) {op} $bool({b}))"),
                    _ => format!("($cmp({a}, {b}) {op} 0)"),
                }
            }
            ExprKind::Not(x) => format!("!$bool({})", self.expr(x, cx)),
            ExprKind::Neg(x) => format!("$neg({})", self.expr(x, cx)),
            ExprKind::Is { e: x, ty, neg } => {
                let (a, t) = (self.expr(x, cx), self.ty(ty, cx));
                format!("{}$is({t}, {a})", if *neg { "!" } else { "" })
            }
            ExprKind::As { e: x, ty, alt } => {
                let (a, t) = (self.expr(x, cx), self.ty(ty, cx));
                let Some(alt) = alt.as_deref() else { return format!("$as_strict({t}, {a}, {})", js_str(&ty.to_string())) };
                let body = match alt {
                    Alt::Value(x) => format!("return {};", self.expr(x, cx)),
                    Alt::Return(x) => format!("throw new $Ret({});", x.as_ref().map_or("undefined".into(), |x| self.expr(x, cx))),
                    Alt::Block(stmts) => {
                        let mut b = String::from("\n");
                        let saved = std::mem::replace(&mut cx.ret, Ret::Throw);
                        self.block(stmts, cx, &mut b, 3);
                        cx.ret = saved;
                        b + "      $orblock_end();\n    "
                    }
                };
                let x = cx.tmp();
                format!("(({x}) => {{ if ({x} !== $FAIL) return {x}; {body} }})($as({t}, {a}))")
            }
            ExprKind::With { e: x, fields } => {
                let a = self.expr(x, cx);
                let fs: Vec<String> = fields.iter().map(|(n, x)| format!("{n}: {}", self.expr(x, cx))).collect();
                format!("$with({a}, {{{}}})", fs.join(", "))
            }
            ExprKind::Lambda { param, body } => {
                cx.scopes.push(HashSet::new());
                cx.declare(param);
                let saved = std::mem::replace(&mut cx.ret, Ret::Plain);
                let b = match body {
                    LambdaBody::Expr(x) => format!("return {}; ", self.expr(x, cx)),
                    LambdaBody::Block(stmts) => {
                        let mut b = String::from("\n");
                        self.block(stmts, cx, &mut b, 3);
                        b
                    }
                };
                cx.ret = saved;
                cx.scopes.pop();
                format!("(({}) => {{ try {{ {b}}} catch ($e) {{ return $leave($e); }} }})", v(param))
            }
            ExprKind::Try(x) => {
                // Warunki w typie błędu nie mogą odwoływać się do parametrów wołanej funkcji.
                let t = self.ty(&TypeExpr::Union(self.env.try_rest(x)), cx);
                format!("$try({}, {t})", self.expr(x, cx))
            }
        }
    }

    fn call(&mut self, name: &str, args: &[Arg], line: usize, cx: &mut Cx) -> String {
        let env = self.env;
        if let Some(info) = env.fns.get(name) {
            self.uses(name);
            // Argumenty liczą się w kolejności z wywołania, a nazwane mogą stać w innej niż parametry.
            let params = &info.decl().params;
            let at: Vec<usize> = args
                .iter()
                .enumerate()
                .map(|(i, a)| a.name.as_ref().map_or(i, |n| params.iter().position(|p| p.name == *n).unwrap_or(i)))
                .collect();
            let all = self.exprs(args.iter().map(|a| &a.value), cx);
            if at.iter().enumerate().all(|(i, k)| i == *k) {
                return format!("{}({all})", f_(name));
            }
            let order: Vec<String> = (0..params.len()).map(|k| format!("$a[{}]", at.iter().position(|x| *x == k).unwrap_or(k))).collect();
            return format!("(($a) => {}({}))([{all}])", f_(name), order.join(", "));
        }
        if env.record_fields(name).is_some() || env.variant_fields(name).is_some() {
            self.uses(name);
            let fs: Vec<String> = args.iter().map(|a| format!("{}: {}", a.name.clone().unwrap_or_default(), self.expr(&a.value, cx))).collect();
            let make = if env.record_fields(name).is_some() { "$mk" } else { "$mkv" };
            return format!("{make}({}, {{{}}})", js_str(name), fs.join(", "));
        }
        if name.starts_with(crate::rustlib::CALL) {
            self.missing(cx, line, tr("Rust libraries", "bibliotek w Ruście"));
        } else if !in_runtime(name, "(") {
            self.missing(cx, line, name);
        }
        format!("$b.{name}({})", self.exprs(args.iter().map(|a| &a.value), cx))
    }
}
