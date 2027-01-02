// Parser: tokeny → drzewo z ast.rs.

use crate::runtime::{pl, tr};
use crate::ast::*;
use crate::lexer::{HtmlPart, Tok, Token, lex, lex_file};

pub struct Parser {
    toks: Vec<Token>,
    pos: usize,
    file: String,
    // W ilu lambdach stoi czytany kod.
    lambdas: usize,
}

type R<T> = Result<T, Diag>;

pub const KEYWORDS: [&str; 18] = [
    "fn", "type", "return", "match", "if", "else", "for", "while", "in", "var", "try", "as", "or", "is", "not", "with", "true", "false",
];

// Każde `_` dostaje własną nazwę, np. `_$12` z linii 12, więc kilka w jednej funkcji się nie zderza. `$` nie może
// stać w programie. W jednej linii jest najwyżej jedno przypisanie albo `for`, a lambdy różni zagnieżdżenie.
fn dropped(name: String, line: usize, lambdas: usize) -> String {
    match (name.as_str(), lambdas) {
        ("_", 0) => format!("_${}", line),
        ("_", n) => format!("_${}_{}", line, n),
        _ => name,
    }
}

pub fn parse_file(src: &str, path: &str, module: &str, is_impl: bool) -> R<SourceFile> {
    let toks = lex(src, path, 1)?;
    let mut p = Parser {
        toks,
        pos: 0,
        file: path.to_string(),
        lambdas: 0,
    };
    p.file_items(path, module, is_impl)
}

// Plik z tests/: `fn` z testami pod spodem, bez ciała, i bloki `test`.
pub fn parse_tests(src: &str, path: &str, module: &str) -> R<SourceFile> {
    let toks = lex_file(src, path, 1, true)?;
    let mut p = Parser {
        toks,
        pos: 0,
        file: path.to_string(),
        lambdas: 0,
    };
    p.test_items(path, module)
}

// Blok kodu (przykład w .md): ciąg instrukcji na poziomie 0.
pub fn parse_block_src(src: &str, path: &str, first_line: usize) -> R<Vec<Stmt>> {
    let toks = lex(src, path, first_line)?;
    let mut p = Parser {
        toks,
        pos: 0,
        file: path.to_string(),
        lambdas: 0,
    };
    let mut out = vec![];
    p.skip_nl();
    while !p.at_eof() {
        out.push(p.stmt()?);
        p.skip_nl();
    }
    Ok(out)
}

pub fn parse_expr_src(src: &str, path: &str, line: usize) -> R<Expr> {
    parse_expr_in(src, path, line, 0)
}

fn parse_expr_in(src: &str, path: &str, line: usize, lambdas: usize) -> R<Expr> {
    let toks = lex(src, path, line)?;
    let mut p = Parser {
        toks,
        pos: 0,
        file: path.to_string(),
        lambdas,
    };
    let e = p.expr()?;
    p.skip_nl();
    if !p.at_eof() {
        return Err(p.err(tr("extra text in the expression", "nadmiarowy tekst w wyrażeniu")));
    }
    Ok(e)
}

impl Parser {
    fn err(&self, msg: impl Into<String>) -> Diag {
        Diag::new(&self.file, self.line(), msg)
    }
    fn line(&self) -> usize {
        self.toks.get(self.pos).map(|t| t.line).unwrap_or(0)
    }
    fn peek(&self) -> &Tok {
        &self.toks[self.pos.min(self.toks.len() - 1)].tok
    }
    fn peek_at(&self, n: usize) -> &Tok {
        &self.toks[(self.pos + n).min(self.toks.len() - 1)].tok
    }
    fn next(&mut self) -> Tok {
        let t = self.peek().clone();
        if self.pos < self.toks.len() {
            self.pos += 1;
        }
        t
    }
    fn at_eof(&self) -> bool {
        matches!(self.peek(), Tok::Eof)
    }
    fn is_sym(&self, s: &str) -> bool {
        matches!(self.peek(), Tok::Sym(x) if *x == s)
    }
    fn is_kw(&self, s: &str) -> bool {
        matches!(self.peek(), Tok::Ident(x) if x == s)
    }
    fn eat_sym(&mut self, s: &str) -> bool {
        if self.is_sym(s) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn eat_kw(&mut self, s: &str) -> bool {
        if self.is_kw(s) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn expect_sym(&mut self, s: &str) -> R<()> {
        if self.eat_sym(s) {
            Ok(())
        } else {
            Err(self.err(t!("expected `{}`, found {}", "oczekiwano `{}`, jest {}", s, show(self.peek()))))
        }
    }
    fn ident(&mut self) -> R<String> {
        match self.peek().clone() {
            Tok::Ident(s) if !KEYWORDS.contains(&s.as_str()) => {
                self.pos += 1;
                Ok(s)
            }
            t => Err(self.err(t!("expected a name, found {}", "oczekiwano nazwy, jest {}", show(&t)))),
        }
    }
    fn skip_nl(&mut self) {
        while matches!(self.peek(), Tok::Newline) {
            self.pos += 1;
        }
    }
    // Linia, na której kończy się przeczytany tekst. Newline i Dedent stoją już w linii następnego.
    fn last_line(&self) -> usize {
        let text = self.toks[..self.pos].iter().rev().find(|t| !matches!(t.tok, Tok::Newline | Tok::Dedent));
        text.map_or(1, |t| t.end)
    }
    fn end_line(&mut self) -> R<()> {
        match self.peek() {
            Tok::Newline => {
                self.pos += 1;
                Ok(())
            }
            Tok::Dedent | Tok::Eof => Ok(()),
            t => {
                let hint = match (self.pos.checked_sub(1).map(|i| &self.toks[i].tok), t) {
                    (_, Tok::Sym("|")) => tr("; bit_or(a, b) joins bits, and `||` joins conditions", "; bity łączy bit_or(a, b), a warunki `||`").into(),
                    (Some(Tok::Ident(f)), Tok::Ident(_) | Tok::Int(_) | Tok::Dec(_) | Tok::Str(_)) if crate::env::BUILTIN_FNS.iter().any(|b| b.0 == f) => {
                        t!("; a function call has parentheses: {f}(…)", "; wywołanie funkcji ma nawiasy: {f}(…)")
                    }
                    _ => String::new(),
                };
                Err(self.err(t!("expected the end of the line, found {}{}", "oczekiwano końca linii, jest {}{}", show(t), hint)))
            }
        }
    }

    fn test_items(&mut self, path: &str, module: &str) -> R<SourceFile> {
        let mut f = SourceFile { is_test: true, ..SourceFile::new(path, module, false) };
        self.skip_nl();
        while !self.at_eof() {
            match self.peek().clone() {
                Tok::Directive(kind, name, _) if kind == "test" => {
                    let line = self.line();
                    if name.is_empty() {
                        return Err(self.err(tr("after `test` put a short description of what is checked, e.g. test The program greets by name",
                            "po `test` stoi krótki opis tego, co się sprawdza, np. test Program wita po imieniu")));
                    }
                    self.pos += 1;
                    if !(matches!(self.peek(), Tok::Newline) && matches!(self.peek_at(1), Tok::Indent)) {
                        return Err(self.err(tr("there are no indented steps under `test`", "pod `test` brakuje wciętych kroków")));
                    }
                    let stmts = self.block()?;
                    f.tests.push(TestDecl { name, line, stmts, nlines: self.last_line() - line + 1 });
                }
                Tok::Ident(k) if k == "fn" => {
                    let d = self.fn_decl()?;
                    f.items.push(Item::Fn(d));
                }
                Tok::Ident(k) if k == "type" => return Err(self.err(tr("types belong in the spec, and there are only tests here", "typy stoją w specyfikacji, a tu są same testy"))),
                Tok::Directive(kind, ..) => return Err(self.err(t!("`{}` belongs in the spec, and there are only tests here", "`{}` stoi w specyfikacji, a tu są same testy", kind))),
                t => return Err(self.err(t!("expected `fn` or `test`, found {}", "oczekiwano `fn` albo `test`, jest {}", show(&t)))),
            }
            self.skip_nl();
        }
        Ok(f)
    }

    fn file_items(&mut self, path: &str, module: &str, is_impl: bool) -> R<SourceFile> {
        let mut f = SourceFile::new(path, module, is_impl);
        self.skip_nl();
        while !self.at_eof() {
            match self.peek().clone() {
                Tok::Directive(kind, text, n) => {
                    let d = Directive {
                        kind,
                        text,
                        line: self.line(),
                        lines: n,
                    };
                    self.pos += 1;
                    if f.items.is_empty() {
                        f.header.push(d);
                    } else {
                        f.stray.push(d);
                    }
                    self.end_line()?;
                }
                Tok::Ident(k) if k == "type" => {
                    let t = self.type_decl()?;
                    f.items.push(Item::Type(t));
                }
                Tok::Ident(k) if k == "fn" => {
                    let d = self.fn_decl()?;
                    f.items.push(Item::Fn(d));
                }
                Tok::Ident(k) if k == "test" => return Err(self.err(tr("a `test` block belongs in files in tests/", "blok `test` stoi w plikach w tests/"))),
                t => return Err(self.err(t!("expected `fn` or `type`, found {}", "oczekiwano `fn` albo `type`, jest {}", show(&t)))),
            }
            self.skip_nl();
        }
        Ok(f)
    }

    fn directives_block(&mut self, out: &mut Vec<Directive>) -> R<()> {
        while let Tok::Directive(kind, text, n) = self.peek().clone() {
            out.push(Directive {
                kind,
                text,
                line: self.line(),
                lines: n,
            });
            self.pos += 1;
            self.end_line()?;
            self.skip_nl();
        }
        Ok(())
    }

    fn type_decl(&mut self) -> R<TypeDecl> {
        let line = self.line();
        self.pos += 1; // type
        let name = self.ident()?;
        let mut directives = vec![];
        if self.eat_sym("=") {
            let rhs = self.type_expr()?;
            let terms = match rhs {
                TypeExpr::Union(v) => v,
                t => vec![t],
            };
            self.end_line()?;
            if matches!(self.peek(), Tok::Indent) {
                self.pos += 1;
                self.skip_nl();
                self.directives_block(&mut directives)?;
                if !matches!(self.peek(), Tok::Dedent) {
                    return Err(self.err(tr("only desc, doc and why can stand under a type", "pod typem mogą stać tylko desc, doc i why")));
                }
                self.pos += 1;
            }
            let short = matches!(&terms[..], [TypeExpr::Name { name, args, cond: None, fields: None, .. }] if name.contains('.') && args.is_empty());
            return Ok(TypeDecl {
                name,
                line,
                short,
                body: TypeBody::Rhs(terms),
                directives,
            });
        }
        self.end_line()?;
        let mut fields = vec![];
        if matches!(self.peek(), Tok::Indent) {
            self.pos += 1;
            self.skip_nl();
            self.directives_block(&mut directives)?;
            while !matches!(self.peek(), Tok::Dedent | Tok::Eof) {
                let fl = self.line();
                let fname = self.ident()?;
                self.expect_sym(":")?;
                let ty = self.type_expr()?;
                fields.push(Field { name: fname, ty, line: fl });
                self.end_line()?;
                self.skip_nl();
            }
            self.pos += 1;
        }
        Ok(TypeDecl {
            name,
            line,
            short: false,
            body: TypeBody::Record(fields),
            directives,
        })
    }

    pub fn type_expr(&mut self) -> R<TypeExpr> {
        let mut alts = vec![self.type_term()?];
        while self.is_sym("|") {
            self.pos += 1;
            alts.push(self.type_term()?);
        }
        if alts.len() == 1 {
            Ok(alts.pop().unwrap())
        } else {
            Ok(TypeExpr::Union(alts))
        }
    }

    // Typ albo wariant z biblioteki lub katalogu: `slownie.Currency` i `orders.old.Status` to jedna nazwa z kropkami.
    fn lib_name(&mut self, mut name: String) -> R<String> {
        let mut last = name.clone();
        while !last.starts_with(char::is_uppercase) && self.eat_sym(".") {
            last = self.ident()?;
            name = format!("{}.{}", name, last);
        }
        Ok(name)
    }

    fn type_term(&mut self) -> R<TypeExpr> {
        let line = self.line();
        let name = self.ident()?;
        let name = self.lib_name(name)?;
        let mut args = vec![];
        if self.is_sym("<") {
            self.pos += 1;
            loop {
                args.push(self.type_expr()?);
                if !self.eat_sym(",") {
                    break;
                }
            }
            self.expect_sym(">")?;
        }
        let mut cond = None;
        let mut fields = None;
        if self.is_sym("(") {
            self.pos += 1;
            let is_fields = matches!(self.peek(), Tok::Ident(_)) && matches!(self.peek_at(1), Tok::Sym(":"));
            if is_fields {
                let mut fs = vec![];
                while !self.is_sym(")") {
                    let fl = self.line();
                    let fname = self.ident()?;
                    self.expect_sym(":")?;
                    let ty = self.type_expr()?;
                    fs.push(Field { name: fname, ty, line: fl });
                    if !self.eat_sym(",") {
                        break;
                    }
                }
                fields = Some(fs);
            } else {
                if let (Tok::Ident(n), Tok::Sym("=>")) = (self.peek(), self.peek_at(1)) {
                    return Err(self.err(t!("a type condition has no name of its own: remove `{} =>` and call the checked value `value`",
                        "warunek typu nie ma własnej nazwy: usuń `{} =>`, a sprawdzaną wartość nazwij `value`", n)));
                }
                cond = Some(Box::new(self.expr()?));
            }
            self.expect_sym(")")?;
        }
        Ok(TypeExpr::Name {
            name,
            args,
            cond,
            fields,
            line,
        })
    }

    fn fn_decl(&mut self) -> R<FnDecl> {
        let line = self.line();
        self.pos += 1; // fn
        let name = self.ident()?;
        self.expect_sym("(")?;
        let mut params = vec![];
        while !self.is_sym(")") {
            let pl = self.line();
            let pname = self.ident()?;
            self.expect_sym(":")?;
            let ty = self.type_expr()?;
            params.push(Param { name: pname, ty, line: pl });
            if !self.eat_sym(",") {
                break;
            }
        }
        self.expect_sym(")")?;
        let ret = if self.eat_sym("->") { Some(self.type_expr()?) } else { None };
        self.end_line()?;
        let mut d = FnDecl {
            name,
            line,
            params,
            ret,
            directives: vec![],
            examples: vec![],
            properties: vec![],
            body: None,
            order: vec![],
            nlines: self.last_line() - line + 1,
        };
        if !matches!(self.peek(), Tok::Indent) {
            return Ok(d);
        }
        self.pos += 1;
        self.skip_nl();
        let mut body = vec![];
        loop {
            self.skip_nl();
            match self.peek().clone() {
                Tok::Dedent => {
                    self.pos += 1;
                    break;
                }
                Tok::Eof => break,
                Tok::Directive(kind, text, n) => {
                    if !body.is_empty() {
                        return Err(self.err(t!("`{}` must stand before the function code", "`{}` musi stać przed kodem funkcji", kind)));
                    }
                    d.order.push((kind.clone(), self.line()));
                    d.directives.push(Directive {
                        kind,
                        text,
                        line: self.line(),
                        lines: n,
                    });
                    self.pos += 1;
                    self.end_line()?;
                }
                Tok::Ident(k) if k == "example" => {
                    let el = self.line();
                    self.pos += 1;
                    d.order.push(("example".into(), el));
                    if matches!(self.peek(), Tok::Newline) && matches!(self.peek_at(1), Tok::Indent) {
                        let stmts = self.block()?;
                        d.examples.push(Example {
                            line: el,
                            stmts,
                            multiline: true,
                            nlines: self.last_line() - el + 1,
                        });
                    } else {
                        let e = self.expr()?;
                        let nlines = self.last_line() - el + 1;
                        self.end_line()?;
                        d.examples.push(Example {
                            line: el,
                            stmts: vec![Stmt::Expr { expr: e, line: el }],
                            multiline: false,
                            nlines,
                        });
                    }
                }
                Tok::Ident(k) if k == "property" || k == "proof" => {
                    let pl = self.line();
                    self.pos += 1;
                    let e = self.expr()?;
                    self.end_line()?;
                    let p = Property { line: pl, expr: e, proof: k == "proof" };
                    d.order.push((p.kind().into(), pl));
                    d.properties.push(p);
                }
                _ => {
                    body.push(self.stmt()?);
                }
            }
        }
        if !body.is_empty() {
            d.body = Some(body);
        }
        d.nlines = self.last_line() - line + 1;
        Ok(d)
    }

    fn block(&mut self) -> R<Vec<Stmt>> {
        if matches!(self.peek(), Tok::Newline) {
            self.pos += 1;
        }
        if !matches!(self.peek(), Tok::Indent) {
            return Err(self.err(tr("expected an indented block", "oczekiwano bloku z wcięciem")));
        }
        self.pos += 1;
        let mut out = vec![];
        loop {
            self.skip_nl();
            match self.peek() {
                Tok::Dedent => {
                    self.pos += 1;
                    break;
                }
                Tok::Eof => break,
                _ => out.push(self.stmt()?),
            }
        }
        Ok(out)
    }

    fn stmt(&mut self) -> R<Stmt> {
        let line = self.line();
        if self.eat_kw("return") {
            if matches!(self.peek(), Tok::Newline | Tok::Dedent | Tok::Eof) {
                self.end_line()?;
                return Ok(Stmt::Return { expr: None, line });
            }
            let e = self.expr()?;
            self.end_stmt()?;
            return Ok(Stmt::Return { expr: Some(e), line });
        }
        if self.eat_kw("var") {
            if matches!(self.peek(), Tok::Ident(n) if n == "_") {
                return Err(self.err(tr("`_` drops a value, so it has no `var`", "`_` pomija wartość, więc nie ma przy nim `var`")));
            }
            let name = self.ident()?;
            self.expect_sym("=")?;
            let e = self.expr()?;
            self.end_stmt()?;
            return Ok(Stmt::Set {
                name,
                is_var: true,
                expr: e,
                line,
            });
        }
        if self.eat_kw("if") {
            let cond = self.expr()?;
            let then = self.block()?;
            let mut els = None;
            if self.is_kw("else") {
                self.pos += 1;
                if self.is_kw("if") {
                    els = Some(vec![self.stmt()?]);
                } else {
                    els = Some(self.block()?);
                }
            }
            return Ok(Stmt::If { cond, then, els, line });
        }
        if self.eat_kw("for") {
            if self.is_sym("(") {
                return Err(self.err(tr("for has one variable and goes over a list; for a map: `for k in keys(m)`, and get(m, k) gives the value",
                    "for ma jedną zmienną i idzie po liście; po słowniku: `for k in keys(m)`, a wartość daje get(m, k)")));
            }
            let var = dropped(self.ident()?, line, 0);
            if !self.eat_kw("in") {
                if self.is_sym(",") {
                    return Err(self.err(tr("for has one variable and goes over a list; for a map: `for k in keys(m)`, and get(m, k) gives the value",
                        "for ma jedną zmienną i idzie po liście; po słowniku: `for k in keys(m)`, a wartość daje get(m, k)")));
                }
                return Err(self.err(tr("expected `in`", "oczekiwano `in`")));
            }
            let iter = self.expr()?;
            let body = self.block()?;
            return Ok(Stmt::For { var, iter, body, line });
        }
        if self.eat_kw("while") {
            let cond = self.expr()?;
            let body = self.block()?;
            return Ok(Stmt::While { cond, body, line });
        }
        if self.eat_kw("match") {
            let mut subjects = vec![self.expr()?];
            while self.eat_sym(",") {
                subjects.push(self.expr()?);
            }
            self.end_line()?;
            if !matches!(self.peek(), Tok::Indent) {
                return Err(self.err(tr("expected indented `match` branches", "oczekiwano gałęzi `match` z wcięciem")));
            }
            self.pos += 1;
            let mut arms = vec![];
            loop {
                self.skip_nl();
                if matches!(self.peek(), Tok::Dedent) {
                    self.pos += 1;
                    break;
                }
                if self.at_eof() {
                    break;
                }
                arms.push(self.arm()?);
            }
            return Ok(Stmt::Match { subjects, arms, line });
        }
        if let (Tok::Ident(n), Tok::Sym("=")) = (self.peek(), self.peek_at(1)) {
            if !KEYWORDS.contains(&n.as_str()) {
                let n = dropped(n.clone(), line, 0);
                self.pos += 2;
                let e = self.expr()?;
                self.end_stmt()?;
                return Ok(Stmt::Set {
                    name: n,
                    is_var: false,
                    expr: e,
                    line,
                });
            }
        }
        let e = self.expr()?;
        self.end_stmt()?;
        Ok(Stmt::Expr { expr: e, line })
    }

    // Po wyrażeniu kończącym się blokiem (`or` z blokiem, lambda z blokiem) nie ma już końca linii.
    fn end_stmt(&mut self) -> R<()> {
        if matches!(self.toks.get(self.pos.wrapping_sub(1)).map(|t| &t.tok), Some(Tok::Dedent)) {
            return Ok(());
        }
        self.end_line()
    }

    fn arm(&mut self) -> R<Arm> {
        let line = self.line();
        let mut pats = vec![self.pattern()?];
        while self.eat_sym(",") {
            pats.push(self.pattern()?);
        }
        self.expect_sym("=>")?;
        let body = if matches!(self.peek(), Tok::Newline) {
            self.block()?
        } else {
            vec![self.stmt()?]
        };
        Ok(Arm { pats, body, line })
    }

    fn pattern(&mut self) -> R<Pat> {
        match self.peek().clone() {
            Tok::Str(s) => {
                self.pos += 1;
                Ok(Pat::Str(s))
            }
            Tok::Sym("[") => {
                self.pos += 1;
                let mut v = vec![];
                while !self.is_sym("]") {
                    v.push(self.pattern()?);
                    if !self.eat_sym(",") {
                        break;
                    }
                }
                self.expect_sym("]")?;
                Ok(Pat::List(v))
            }
            Tok::Ident(n) if n == "_" => {
                self.pos += 1;
                Ok(Pat::Wild)
            }
            Tok::Ident(n) => {
                self.pos += 1;
                let n = self.lib_name(n)?;
                if n.starts_with(char::is_uppercase) || n.contains('.') {
                    let bind = if let Tok::Ident(b) = self.peek().clone() {
                        self.pos += 1;
                        Some(b).filter(|b| b != "_")
                    } else {
                        None
                    };
                    Ok(Pat::Name { name: n, bind })
                } else {
                    Ok(Pat::Bind(n))
                }
            }
            t => Err(self.err(t!("expected a pattern, found {}", "oczekiwano wzorca, jest {}", show(&t)))),
        }
    }

    // Wyrażenia, od najniższego priorytetu.
    pub fn expr(&mut self) -> R<Expr> {
        let (param, size) = match (self.peek(), self.peek_at(1), self.peek_at(2)) {
            (Tok::Ident(n), Tok::Sym("=>"), _) if !KEYWORDS.contains(&n.as_str()) => (n.clone(), 2),
            // `() => …`: lambda bez parametru.
            (Tok::Sym("("), Tok::Sym(")"), Tok::Sym("=>")) => (String::new(), 3),
            _ => return self.or_expr(),
        };
        let line = self.line();
        self.lambdas += 1;
        let param = dropped(param, line, self.lambdas);
        self.pos += size;
        let body = if matches!(self.peek(), Tok::Indent) || (matches!(self.peek(), Tok::Newline) && matches!(self.peek_at(1), Tok::Indent)) {
            LambdaBody::Block(self.block()?)
        } else {
            LambdaBody::Expr(Box::new(self.expr()?))
        };
        self.lambdas -= 1;
        Ok(Expr { kind: ExprKind::Lambda { param, body }, line })
    }

    fn bin(l: Expr, op: &'static str, r: Expr) -> Expr {
        let line = l.line;
        Expr {
            kind: ExprKind::Bin {
                op,
                l: Box::new(l),
                r: Box::new(r),
            },
            line,
        }
    }

    fn or_expr(&mut self) -> R<Expr> {
        let mut l = self.and_expr()?;
        while self.eat_sym("||") {
            let r = self.and_expr()?;
            l = Self::bin(l, "||", r);
        }
        // `or` bez `as` przed nim: to nie jest lub logiczne.
        if self.is_kw("or") {
            return Err(self.err(tr("`or` stands only after `as Type`; logical or is `||`", "`or` stoi tylko po `as Typ`; lub logiczne to `||`")));
        }
        Ok(l)
    }

    fn and_expr(&mut self) -> R<Expr> {
        let mut l = self.not_expr()?;
        while self.eat_sym("&&") {
            let r = self.not_expr()?;
            l = Self::bin(l, "&&", r);
        }
        Ok(l)
    }

    fn not_expr(&mut self) -> R<Expr> {
        let line = self.line();
        if self.eat_kw("not") {
            let e = self.not_expr()?;
            return Ok(Expr {
                kind: ExprKind::Not(Box::new(e)),
                line,
            });
        }
        self.cmp_expr()
    }

    fn cmp_expr(&mut self) -> R<Expr> {
        let l = self.as_expr()?;
        for op in ["==", "!=", "<=", ">=", "<", ">"] {
            if self.is_sym(op) {
                self.pos += 1;
                let r = self.as_expr()?;
                let op: &'static str = match op {
                    "==" => "==",
                    "!=" => "!=",
                    "<=" => "<=",
                    ">=" => ">=",
                    "<" => "<",
                    _ => ">",
                };
                return Ok(Self::bin(l, op, r));
            }
        }
        if self.is_kw("is") {
            self.pos += 1;
            let neg = self.eat_kw("not");
            let ty = self.type_expr()?;
            let line = l.line;
            return Ok(Expr {
                kind: ExprKind::Is { e: Box::new(l), ty, neg },
                line,
            });
        }
        Ok(l)
    }

    // `as Typ` albo `as Typ or …` po wyrażeniu e.
    fn as_type(&mut self, e: Expr) -> R<Expr> {
        self.pos += 1; // as
        let ty = self.type_expr()?;
        let mut alt = None;
        if self.eat_kw("or") {
            alt = Some(Box::new(if self.eat_kw("return") {
                if matches!(self.peek(), Tok::Newline | Tok::Dedent | Tok::Eof | Tok::Sym(")")) {
                    Alt::Return(None)
                } else {
                    Alt::Return(Some(self.expr()?))
                }
            } else if matches!(self.peek(), Tok::Newline) && matches!(self.peek_at(1), Tok::Indent) {
                Alt::Block(self.block()?)
            } else {
                Alt::Value(self.or_value()?)
            }));
        }
        let line = e.line;
        Ok(Expr {
            kind: ExprKind::As { e: Box::new(e), ty, alt },
            line,
        })
    }

    // Wartość po `or`: jedna, także z `not`, `-` albo `try` z przodu i z dalszym `as Typ or …`. Działanie
    // wymaga nawiasu, bo `x as Int or 0 + 1` czyta się dwojako.
    fn or_value(&mut self) -> R<Expr> {
        if matches!(self.peek_at(1), Tok::Sym("=>")) {
            return self.expr();
        }
        let start = self.pos;
        let mut nots = vec![];
        while self.is_kw("not") {
            nots.push(self.line());
            self.pos += 1;
        }
        let mut one = self.unary()?;
        let typed = self.is_kw("as");
        while self.is_kw("as") {
            one = self.as_type(one)?;
        }
        for line in nots.into_iter().rev() {
            let kind = ExprKind::Not(Box::new(one));
            one = Expr { kind, line };
        }
        let more = match self.peek() {
            // Po `as Typ` działanie na liczbach i tak nie pasuje do składni.
            Tok::Sym("+" | "-" | "*" | "/" | "%") => !typed,
            Tok::Sym("==" | "!=" | "<=" | ">=" | "<" | ">" | "&&" | "||") => true,
            _ => self.is_kw("is") || self.is_kw("with"),
        };
        if !more {
            return Ok(one);
        }
        self.pos = start;
        let all = self.expr()?;
        let msg = t!(
            "after `or` there is one value, and an operation needs parentheses: `{}` or `… or ({})`",
                "po `or` stoi jedna wartość, a działanie wymaga nawiasu: `{}` albo `… or ({})`",
            split_or(&all, &one),
            all
        );
        Err(Diag::new(&self.file, self.toks[start].line, msg))
    }

    fn as_expr(&mut self) -> R<Expr> {
        let mut e = self.add_expr()?;
        loop {
            if self.is_kw("as") {
                e = self.as_type(e)?;
                continue;
            }
            if self.is_kw("with") {
                self.pos += 1;
                let mut fields = vec![];
                loop {
                    let n = self.ident()?;
                    self.expect_sym(":")?;
                    // Wartość pola to całe wyrażenie do przecinka, jak argument w P(pole: wartość):
                    // `p with ok: p.n >= 0` to `p with ok: (p.n >= 0)`.
                    let v = self.expr()?;
                    fields.push((n, v));
                    // Kolejne pole tylko wtedy, gdy po przecinku stoi `nazwa:`.
                    if self.is_sym(",") && matches!(self.peek_at(1), Tok::Ident(_)) && matches!(self.peek_at(2), Tok::Sym(":")) {
                        self.pos += 1;
                        continue;
                    }
                    break;
                }
                let line = e.line;
                e = Expr {
                    kind: ExprKind::With { e: Box::new(e), fields },
                    line,
                };
                continue;
            }
            return Ok(e);
        }
    }

    fn add_expr(&mut self) -> R<Expr> {
        let mut l = self.mul_expr()?;
        loop {
            let op = if self.is_sym("+") {
                "+"
            } else if self.is_sym("-") {
                "-"
            } else {
                return Ok(l);
            };
            self.pos += 1;
            let r = self.mul_expr()?;
            l = Self::bin(l, op, r);
        }
    }

    fn mul_expr(&mut self) -> R<Expr> {
        let mut l = self.unary()?;
        loop {
            let op = if self.is_sym("*") {
                "*"
            } else if self.is_sym("/") {
                "/"
            } else if self.is_sym("%") {
                "%"
            } else {
                return Ok(l);
            };
            self.pos += 1;
            let r = self.unary()?;
            l = Self::bin(l, op, r);
        }
    }

    fn unary(&mut self) -> R<Expr> {
        let line = self.line();
        if self.eat_sym("-") {
            let e = self.unary()?;
            return Ok(Expr {
                kind: ExprKind::Neg(Box::new(e)),
                line,
            });
        }
        if self.eat_kw("try") {
            let e = self.unary()?;
            return Ok(Expr {
                kind: ExprKind::Try(Box::new(e)),
                line,
            });
        }
        self.postfix()
    }

    fn args(&mut self) -> R<Vec<Arg>> {
        // `(` już zjedzony.
        let mut args = vec![];
        while !self.is_sym(")") {
            let named = matches!(self.peek(), Tok::Ident(_)) && matches!(self.peek_at(1), Tok::Sym(":"));
            if named {
                let n = self.ident()?;
                self.pos += 1;
                let v = self.expr()?;
                args.push(Arg { name: Some(n), value: v });
            } else {
                let v = self.expr()?;
                args.push(Arg { name: None, value: v });
            }
            if !self.eat_sym(",") {
                break;
            }
        }
        self.expect_sym(")")?;
        Ok(args)
    }

    fn try_type_args(&mut self) -> Option<Vec<TypeExpr>> {
        let save = self.pos;
        if !self.eat_sym("<") {
            return None;
        }
        let mut v = vec![];
        loop {
            match self.type_expr() {
                Ok(t) => v.push(t),
                Err(_) => {
                    self.pos = save;
                    return None;
                }
            }
            if !self.eat_sym(",") {
                break;
            }
        }
        if self.eat_sym(">") && self.is_sym("(") {
            return Some(v);
        }
        self.pos = save;
        None
    }

    fn postfix(&mut self) -> R<Expr> {
        let mut e = self.primary()?;
        loop {
            if self.is_sym("[") && self.pos > 0 && self.toks[self.pos - 1].line == self.line() {
                return Err(self.err(tr("there is no indexing with [ ]: at(xs, i) gives a list element or byte, and get(m, k) a map entry; xs = replace_at(xs, i, x) and m = put(m, k, v) change them",
                    "nie ma indeksowania [ ]: element listy albo bajt daje at(xs, i), a wpis słownika get(m, k); zmienia je xs = replace_at(xs, i, x) i m = put(m, k, v)")));
            }
            if self.is_sym("(") {
                if let ExprKind::Ident(name) = &e.kind {
                    let name = name.clone();
                    self.pos += 1;
                    let args = self.args()?;
                    e = Expr {
                        kind: ExprKind::Call { name, args },
                        line: e.line,
                    };
                    continue;
                }
                return Err(self.err(tr("only a function can be called, by its name", "wywołać można tylko funkcję po nazwie")));
            }
            if self.is_sym(".") {
                let line = self.line();
                self.pos += 1;
                let name = self.ident()?;
                let targs = self.try_type_args().unwrap_or_default();
                if self.is_sym("(") {
                    self.pos += 1;
                    let args = self.args()?;
                    e = Expr {
                        kind: ExprKind::Method {
                            obj: Box::new(e),
                            name,
                            targs,
                            args,
                        },
                        line,
                    };
                } else {
                    let line = e.line;
                    e = Expr {
                        kind: ExprKind::Field { obj: Box::new(e), name },
                        line,
                    };
                }
                continue;
            }
            return Ok(e);
        }
    }

    fn primary(&mut self) -> R<Expr> {
        let line = self.line();
        let t = self.next();
        let kind = match t {
            Tok::Int(n) => ExprKind::Int(n),
            Tok::Dec(s) => ExprKind::Dec(s),
            Tok::Str(s) => ExprKind::Str(s),
            Tok::Html(parts) => {
                let mut segs = vec![];
                for p in parts {
                    match p {
                        HtmlPart::Lit(s) => segs.push(HtmlSeg::Lit(s)),
                        HtmlPart::Expr(src, l) => segs.push(HtmlSeg::Expr(parse_expr_in(&src, &self.file, l, self.lambdas)?)),
                    }
                }
                ExprKind::Html(segs)
            }
            Tok::Ident(s) if s == "true" => ExprKind::Bool(true),
            Tok::Ident(s) if s == "false" => ExprKind::Bool(false),
            Tok::Ident(s) if s == "_" => {
                self.pos -= 1;
                return Err(self.err(tr("`_` drops a value, so it cannot be read; give the value a name", "`_` pomija wartość, więc nie da się go odczytać; nadaj wartości nazwę")));
            }
            Tok::Ident(s) if !KEYWORDS.contains(&s.as_str()) => ExprKind::Ident(s),
            Tok::Sym("[") => {
                let mut v = vec![];
                while !self.is_sym("]") {
                    v.push(self.expr()?);
                    if !self.eat_sym(",") {
                        break;
                    }
                }
                self.expect_sym("]")?;
                ExprKind::List(v)
            }
            Tok::Sym("(") => {
                let e = self.expr()?;
                self.expect_sym(")")?;
                return Ok(e);
            }
            t => {
                self.pos -= 1;
                let hint = match (&t, self.pos.checked_sub(1).map(|i| &self.toks[i].tok)) {
                    (Tok::Sym("{"), _) => tr("; empty_map() makes a map, and put(m, k, v) adds entries", "; słownik tworzy empty_map(), a wpisy dodaje put(m, k, v)"),
                    (Tok::Sym("."), _) if matches!(self.toks.get(self.pos + 1).map(|x| &x.tok), Some(Tok::Int(_) | Tok::Dec(_))) => tr("; there must be a digit before the dot, e.g. 0.5", "; przed kropką musi być cyfra, np. 0.5"),
                    (Tok::Sym("<"), Some(Tok::Sym("<"))) => tr("; shift_left(a, n) shifts bits", "; bity przesuwa shift_left(a, n)"),
                    (Tok::Sym(">"), Some(Tok::Sym(">"))) => tr("; shift_right(a, n) shifts bits", "; bity przesuwa shift_right(a, n)"),
                    _ => "",
                };
                return Err(self.err(t!("expected an expression, found {}{}", "oczekiwano wyrażenia, jest {}{}", show(&t), hint)));
            }
        };
        Ok(Expr { kind, line })
    }
}

// Działanie all zaczyna się od wartości one. Zapis, w którym do nawiasu z `or` należy tylko one:
// z `0 + 1` robi `(… or 0) + 1`.
fn split_or(mut all: &Expr, one: &Expr) -> Expr {
    fn go(e: &Expr, first: &str, group: &ExprKind) -> Expr {
        let left = |x: &Expr| Box::new(go(x, first, group));
        let kind = match &e.kind {
            _ if e.to_string() == first => group.clone(),
            ExprKind::Bin { op, l, r } => ExprKind::Bin { op, l: left(l), r: r.clone() },
            ExprKind::Is { e: x, ty, neg } => ExprKind::Is {
                e: left(x),
                ty: ty.clone(),
                neg: *neg,
            },
            ExprKind::As { e: x, ty, alt } => ExprKind::As {
                e: left(x),
                ty: ty.clone(),
                alt: alt.clone(),
            },
            ExprKind::With { e: x, fields } => ExprKind::With {
                e: left(x),
                fields: fields.clone(),
            },
            k => k.clone(),
        };
        Expr { kind, line: e.line }
    }
    let group = ExprKind::Ident(format!("(… or {})", after_or(one)));
    // `not` obejmuje całe porównanie, a tu ma zostać przy samej wartości: `(… or not a) == b`.
    let mut first = one;
    while let (ExprKind::Not(a), ExprKind::Not(o)) = (&all.kind, &first.kind) {
        (all, first) = (a, o);
    }
    go(all, &first.to_string(), &group)
}

fn show(t: &Tok) -> String {
    match t {
        Tok::Ident(s) => format!("`{}`", s),
        Tok::Int(n) => format!("`{}`", n),
        Tok::Dec(s) => format!("`{}`", s),
        Tok::Str(s) => t!("text {}", "tekst {}", quote(s)),
        Tok::Html(_) => "html\"...\"".into(),
        Tok::Directive(k, _, _) => format!("`{}`", k),
        Tok::Sym(s) => format!("`{}`", s),
        Tok::Newline => tr("the end of the line", "koniec linii").into(),
        Tok::Indent => tr("an indent", "wcięcie").into(),
        Tok::Dedent => tr("the end of the block", "koniec bloku").into(),
        Tok::Eof => tr("the end of the file", "koniec pliku").into(),
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_expr_src, parse_file};
    use crate::ast::Item;

    fn read(s: &str) -> Result<String, String> {
        parse_expr_src(s, "t.sowa", 1).map(|e| e.to_string()).map_err(|d| d.to_string())
    }

    // Działanie po `or` czyta się dwojako, więc komunikat podaje oba zapisy, a każdy z nich jest poprawny.
    #[test]
    fn dzialanie_po_or_wymaga_nawiasu() {
        for (rest, first, second) in [
            ("0 + 1", "(… or 0) + 1", "… or (0 + 1)"),
            ("a - b", "(… or a) - b", "… or (a - b)"),
            ("a * 2 + 1", "(… or a) * 2 + 1", "… or (a * 2 + 1)"),
            ("-a / 2", "(… or -a) / 2", "… or (-a / 2)"),
            ("(a + b) % 2", "(… or (a + b)) % 2", "… or ((a + b) % 2)"),
            ("a == b", "(… or a) == b", "… or (a == b)"),
            ("a.len > 0 && b", "(… or a.len) > 0 && b", "… or (a.len > 0 && b)"),
            ("a || b", "(… or a) || b", "… or (a || b)"),
            ("not a == b", "(… or not a) == b", "… or (not a == b)"),
            ("not not a && b", "(… or not not a) && b", "… or (not not a && b)"),
            ("a is not Int", "(… or a) is not Int", "… or (a is not Int)"),
            ("r with a: 1, b: 2", "(… or r) with a: 1, b: 2", "… or (r with a: 1, b: 2)"),
            ("try f(a) + 1", "(… or try f(a)) + 1", "… or (try f(a) + 1)"),
            ("b as Int == c", "(… or b as Int) == c", "… or ((b as Int) == c)"),
            ("b as Int or c + 1", "(… or c) + 1", "… or (c + 1)"),
        ] {
            let msg = read(&format!("x as T or {}", rest)).unwrap_err();
            assert!(
                msg.ends_with(&format!("działanie wymaga nawiasu: `{}` albo `{}`", first, second)),
                "{}\n{}",
                rest,
                msg
            );
            for s in [first, second] {
                let s = s.replace('…', "x as T");
                assert_eq!(read(&s), Ok(s));
            }
        }
    }

    #[test]
    fn jedna_wartosc_po_or_bez_nawiasu() {
        for rest in [
            "0",
            "-1",
            "not a",
            "try f(a)",
            "a.len",
            "f(a + 1, b > 0)",
            "[a + 1]",
            "b as Int or c as Int or 0",
            "k => k + 1",
            "return a + b > 0",
            "b as Int or return a + b",
        ] {
            let s = format!("x as T or {}", rest);
            assert_eq!(read(&s), Ok(s));
        }
    }

    // Długość przykładu to jego linie, bez pustych i bez komentarza do następnej funkcji.
    #[test]
    fn dlugosc_przykladu() {
        let src = r#"
fn a(x: Int) -> Html
  example a(1) == a(1)
  example a(1)
    == a(1)

  example
    b = a(1)

    b == html"
      <p>
        {b}
      </p>
      "

// Komentarz do c.
fn c() -> Int
  example
    c() == 1
"#;
        let f = parse_file(src, "t.sowa", "t", false).unwrap();
        let lines: Vec<usize> = f
            .items
            .iter()
            .flat_map(|it| match it {
                Item::Fn(d) => d.examples.iter().map(|e| e.nlines).collect(),
                _ => vec![],
            })
            .collect();
        assert_eq!(lines, [1, 2, 8, 2]);
    }
}
