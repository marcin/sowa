// Drzewo składni Sowy. Parser buduje je z tokenów, a check i generatory tylko czytają.

use std::fmt;

#[derive(Debug, Clone)]
pub struct Diag {
    pub file: String,
    pub line: usize,
    pub msg: String,
}

impl Diag {
    pub fn new(file: &str, line: usize, msg: impl Into<String>) -> Diag {
        Diag {
            file: file.to_string(),
            line,
            msg: msg.into(),
        }
    }
}

impl fmt::Display for Diag {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if self.line > 0 {
            write!(f, "{}:{}: {}", self.file, self.line, self.msg)
        } else {
            write!(f, "{}: {}", self.file, self.msg)
        }
    }
}

#[derive(Debug, Clone)]
pub enum TypeExpr {
    // Name<args>(cond) albo Name(pole: Typ, ...) w definicji wariantu.
    Name {
        name: String,
        args: Vec<TypeExpr>,
        cond: Option<Box<Cond>>,
        fields: Option<Vec<Field>>,
        line: usize,
    },
    Union(Vec<TypeExpr>),
}

impl TypeExpr {
    pub fn alts(&self) -> Vec<&TypeExpr> {
        match self {
            TypeExpr::Union(v) => v.iter().collect(),
            t => vec![t],
        }
    }
}

#[derive(Debug, Clone)]
pub struct Cond {
    pub param: String,
    pub named: bool,
    pub expr: Expr,
}

#[derive(Debug, Clone)]
pub struct Field {
    pub name: String,
    pub ty: TypeExpr,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct Directive {
    pub kind: String,
    pub text: String,
    pub line: usize,
    pub lines: usize,
}

#[derive(Debug, Clone)]
pub enum TypeBody {
    Rhs(Vec<TypeExpr>),
    Record(Vec<Field>),
}

#[derive(Debug, Clone)]
pub struct TypeDecl {
    pub name: String,
    pub line: usize,
    pub body: TypeBody,
    pub directives: Vec<Directive>,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub ty: TypeExpr,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct Example {
    pub line: usize,
    pub stmts: Vec<Stmt>,
    pub multiline: bool,
    pub nlines: usize,
}

#[derive(Debug, Clone)]
pub struct Property {
    pub line: usize,
    pub expr: Expr,
    // proof: `sowa check` ma to udowodnić dla wszystkich danych, a nie tylko sprawdzić na losowych.
    pub proof: bool,
}

impl Property {
    pub fn kind(&self) -> &'static str {
        if self.proof { "proof" } else { "property" }
    }
}

// Blok `test opis` z pliku w tests/: test złożony, zwykle całego programu.
#[derive(Debug, Clone)]
pub struct TestDecl {
    pub name: String,
    pub line: usize,
    pub stmts: Vec<Stmt>,
    pub nlines: usize,
}

#[derive(Debug, Clone)]
pub struct FnDecl {
    pub name: String,
    pub line: usize,
    pub params: Vec<Param>,
    pub ret: Option<TypeExpr>,
    pub directives: Vec<Directive>,
    pub examples: Vec<Example>,
    pub properties: Vec<Property>,
    pub body: Option<Vec<Stmt>>,
    // Kolejność linii pod sygnaturą (desc, doc, why, example, property, proof) do sprawdzenia.
    pub order: Vec<(String, usize)>,
    // Od sygnatury do ostatniej linii ciała.
    pub nlines: usize,
}

impl FnDecl {
    pub fn signature(&self) -> String {
        let params: Vec<String> = self.params.iter().map(|p| format!("{}: {}", p.name, p.ty)).collect();
        match &self.ret {
            Some(r) => format!("fn {}({}) -> {}", self.name, params.join(", "), r),
            None => format!("fn {}({})", self.name, params.join(", ")),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Item {
    Type(TypeDecl),
    Fn(FnDecl),
}

#[derive(Debug, Clone)]
pub struct SourceFile {
    pub path: String,
    pub module: String,
    pub is_impl: bool,
    // Funkcje z tests/: program ich nie woła, są tylko do testów, np. atrapa serwera.
    pub is_test: bool,
    // Plik biblioteki z [libraries], a nie tego projektu.
    pub is_lib: bool,
    // Treść pliku: opis błędu pokazuje z niej linię.
    pub text: String,
    pub header: Vec<Directive>,
    pub items: Vec<Item>,
    // Bloki `test`, tylko w plikach z tests/.
    pub tests: Vec<TestDecl>,
    pub stray: Vec<Directive>,
}

impl SourceFile {
    pub fn new(path: &str, module: &str, is_impl: bool) -> SourceFile {
        SourceFile {
            path: path.into(),
            module: module.into(),
            is_impl,
            is_test: false,
            is_lib: false,
            text: String::new(),
            header: vec![],
            items: vec![],
            tests: vec![],
            stray: vec![],
        }
    }
}

// Linie zostają w drzewie dla przyszłych komunikatów, nawet jeśli dziś nikt ich nie czyta.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum Stmt {
    Set {
        name: String,
        is_var: bool,
        expr: Expr,
        line: usize,
    },
    Return {
        expr: Option<Expr>,
        line: usize,
    },
    Expr {
        expr: Expr,
        line: usize,
    },
    If {
        cond: Expr,
        then: Vec<Stmt>,
        els: Option<Vec<Stmt>>,
        line: usize,
    },
    For {
        var: String,
        iter: Expr,
        body: Vec<Stmt>,
        line: usize,
    },
    While {
        cond: Expr,
        body: Vec<Stmt>,
        line: usize,
    },
    Match {
        subjects: Vec<Expr>,
        arms: Vec<Arm>,
        line: usize,
    },
}

impl Stmt {
    pub fn line(&self) -> usize {
        use Stmt::*;
        let (Set { line, .. } | Return { line, .. } | Expr { line, .. } | If { line, .. } | For { line, .. } | While { line, .. } | Match { line, .. }) = self;
        *line
    }
}

#[derive(Debug, Clone)]
pub struct Arm {
    pub pats: Vec<Pat>,
    pub body: Vec<Stmt>,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub enum Pat {
    Wild,
    Str(String),
    List(Vec<Pat>),
    Bind(String),
    Name { name: String, bind: Option<String> },
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct Arg {
    pub name: Option<String>,
    pub value: Expr,
}

#[derive(Debug, Clone)]
pub enum HtmlSeg {
    Lit(String),
    Expr(Expr),
}

#[derive(Debug, Clone)]
pub enum Alt {
    Return(Option<Expr>),
    Value(Expr),
    Block(Vec<Stmt>),
}

#[derive(Debug, Clone)]
pub enum LambdaBody {
    Expr(Box<Expr>),
    Block(Vec<Stmt>),
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    Int(i64),
    // Zapis z kropką: Dec to Money, a Float to Float. Parser daje zawsze Dec, a check::literals
    // zamienia na Float te, których nic nie wiąże z Money.
    Dec(String),
    Float(String),
    Str(String),
    Bool(bool),
    Html(Vec<HtmlSeg>),
    Ident(String),
    List(Vec<Expr>),
    Call {
        name: String,
        args: Vec<Arg>,
    },
    Method {
        obj: Box<Expr>,
        name: String,
        targs: Vec<TypeExpr>,
        args: Vec<Arg>,
    },
    Field {
        obj: Box<Expr>,
        name: String,
    },
    Bin {
        op: &'static str,
        l: Box<Expr>,
        r: Box<Expr>,
    },
    Not(Box<Expr>),
    Neg(Box<Expr>),
    Is {
        e: Box<Expr>,
        ty: TypeExpr,
        neg: bool,
    },
    As {
        e: Box<Expr>,
        ty: TypeExpr,
        alt: Option<Box<Alt>>,
    },
    With {
        e: Box<Expr>,
        fields: Vec<(String, Expr)>,
    },
    Lambda {
        param: String,
        body: LambdaBody,
    },
    Try(Box<Expr>),
}

impl Expr {
    // `x.lines(...)`, `x.chunks(...)` albo to samo po `try`: metoda i czy stoi przed nią try. W `for` czytamy
    // wtedy po jednym wierszu albo kawałku, zamiast całej listy naraz.
    pub fn lines_call(&self) -> Option<(&Expr, bool)> {
        let (m, tried) = match &self.kind {
            ExprKind::Try(x) => (&**x, true),
            _ => (self, false),
        };
        matches!(&m.kind, ExprKind::Method { name, .. } if name == "lines" || name == "chunks").then_some((m, tried))
    }
}

// Wypisywanie: sygnatury do porównania src z impl, warunki w komunikatach i testach.

impl fmt::Display for TypeExpr {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            TypeExpr::Union(v) => {
                let parts: Vec<String> = v.iter().map(|t| t.to_string()).collect();
                write!(f, "{}", parts.join(" | "))
            }
            TypeExpr::Name { name, args, cond, fields, .. } => {
                write!(f, "{}", name)?;
                if !args.is_empty() {
                    let a: Vec<String> = args.iter().map(|t| t.to_string()).collect();
                    write!(f, "<{}>", a.join(", "))?;
                }
                if let Some(fs) = fields {
                    let a: Vec<String> = fs.iter().map(|x| format!("{}: {}", x.name, x.ty)).collect();
                    write!(f, "({})", a.join(", "))?;
                }
                if let Some(c) = cond {
                    if c.named {
                        write!(f, "({} => {})", c.param, c.expr)?;
                    } else {
                        write!(f, "({})", c.expr)?;
                    }
                }
                Ok(())
            }
        }
    }
}

fn prec(op: &str) -> u8 {
    match op {
        "||" => 1,
        "&&" => 2,
        "==" | "!=" | "<" | "<=" | ">" | ">=" => 4,
        "+" | "-" => 6,
        "*" | "/" | "%" => 7,
        _ => 9,
    }
}

// Jak mocno wiąże zapis wyrażenia. 0: jego koniec wziąłby do środka to, co stoi dalej (`x as T or y`,
// `r with a: 1`, `x => y`), więc jako część innego wyrażenia ma nawias.
fn eprec(e: &Expr) -> u8 {
    match &e.kind {
        ExprKind::Bin { op, .. } => prec(op),
        ExprKind::Not(_) => 3,
        ExprKind::Is { .. } => 4,
        ExprKind::As { .. } | ExprKind::With { .. } | ExprKind::Lambda { .. } => 0,
        ExprKind::Neg(_) | ExprKind::Try(_) => 8,
        _ => 10,
    }
}

// Wyrażenie w miejscu, gdzie bez nawiasu stoi tylko to, co wiąże co najmniej tak mocno jak liczba obok.
pub struct Part<'a>(&'a Expr, u8);

const PLAIN: u8 = 0;
const PARENS: u8 = u8::MAX;

impl fmt::Display for Part<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if eprec(self.0) < self.1 {
            write!(f, "({})", self.0)
        } else {
            write!(f, "{}", self.0)
        }
    }
}

// Wartość po `or`: działanie ma nawias, tak jak wymaga parser.
pub fn after_or(e: &Expr) -> Part<'_> {
    fn single(e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Bin { .. } | ExprKind::Is { .. } | ExprKind::With { .. } => false,
            ExprKind::Not(x) => eprec(x) < 3 || single(x),
            _ => true,
        }
    }
    Part(e, if single(e) { PLAIN } else { PARENS })
}

// Argumenty albo pola po przecinku. `with` przed kolejną nazwą ma nawias, bo wziąłby ją za swoje pole.
fn values_str(xs: &[(Option<&String>, &Expr)]) -> String {
    fn open(e: &Expr) -> bool {
        match &e.kind {
            ExprKind::With { .. } => true,
            ExprKind::Lambda { body: LambdaBody::Expr(x), .. } => open(x),
            ExprKind::As { alt: Some(a), .. } => match &**a {
                Alt::Return(Some(x)) => open(x),
                Alt::Value(x) => !matches!(x.kind, ExprKind::With { .. }) && open(x), // samo `with` ma już nawias
                _ => false,
            },
            _ => false,
        }
    }
    let mut out = String::new();
    for (i, (n, v)) in xs.iter().enumerate() {
        let next = xs.get(i + 1).is_some_and(|(n, _)| n.is_some());
        let sep = if i > 0 { ", " } else { "" };
        let name = n.map(|n| format!("{}: ", n)).unwrap_or_default();
        out.push_str(&format!("{}{}{}", sep, name, Part(v, if next && open(v) { PARENS } else { PLAIN })));
    }
    out
}

fn args_str(args: &[Arg]) -> String {
    values_str(&args.iter().map(|a| (a.name.as_ref(), &a.value)).collect::<Vec<_>>())
}

pub fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

// Sprawdzana wartość w warunku typu, np. `Int(value >= 0)`.
pub const VALUE: &str = "value";

// Warunek z parametrem `from` jako warunek z value.
pub fn rename(e: &Expr, from: &str) -> Expr {
    if from == VALUE {
        return e.clone();
    }
    subst(e, &|n| {
        (n == from).then(|| Expr {
            kind: ExprKind::Ident(VALUE.into()),
            line: e.line,
        })
    })
}

// Wyrażenie z identyfikatorami zamienionymi przez f. Lambda zasłania swój parametr, a lambdy
// z blokiem zostają bez zmian.
pub fn subst(e: &Expr, f: &dyn Fn(&str) -> Option<Expr>) -> Expr {
    let r = |x: &Expr| Box::new(subst(x, f));
    let args = |a: &[Arg]| -> Vec<Arg> {
        a.iter()
            .map(|a| Arg {
                name: a.name.clone(),
                value: subst(&a.value, f),
            })
            .collect()
    };
    let kind = match &e.kind {
        ExprKind::Ident(n) => match f(n) {
            Some(x) => return x,
            None => ExprKind::Ident(n.clone()),
        },
        ExprKind::Field { obj, name } => ExprKind::Field {
            obj: r(obj),
            name: name.clone(),
        },
        ExprKind::Call { name, args: a } => ExprKind::Call {
            name: name.clone(),
            args: args(a),
        },
        ExprKind::Method { obj, name, targs, args: a } => ExprKind::Method {
            obj: r(obj),
            name: name.clone(),
            targs: targs.clone(),
            args: args(a),
        },
        ExprKind::Bin { op, l, r: rr } => ExprKind::Bin { op, l: r(l), r: r(rr) },
        ExprKind::Not(x) => ExprKind::Not(r(x)),
        ExprKind::Neg(x) => ExprKind::Neg(r(x)),
        ExprKind::Try(x) => ExprKind::Try(r(x)),
        ExprKind::List(v) => ExprKind::List(v.iter().map(|x| subst(x, f)).collect()),
        ExprKind::Is { e: x, ty, neg } => ExprKind::Is {
            e: r(x),
            ty: ty.clone(),
            neg: *neg,
        },
        ExprKind::With { e: x, fields } => ExprKind::With {
            e: r(x),
            fields: fields.iter().map(|(n, v)| (n.clone(), subst(v, f))).collect(),
        },
        ExprKind::Lambda {
            param,
            body: LambdaBody::Expr(b),
        } => {
            let g = |n: &str| if n == param { None } else { f(n) };
            ExprKind::Lambda {
                param: param.clone(),
                body: LambdaBody::Expr(Box::new(subst(b, &g))),
            }
        }
        k => k.clone(),
    };
    Expr { kind, line: e.line }
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match &self.kind {
            ExprKind::Int(n) => write!(f, "{}", n),
            ExprKind::Dec(s) | ExprKind::Float(s) => write!(f, "{}", s),
            ExprKind::Str(s) => write!(f, "{}", quote(s)),
            ExprKind::Bool(b) => write!(f, "{}", b),
            ExprKind::Html(segs) => {
                write!(f, "html\"")?;
                for s in segs {
                    match s {
                        HtmlSeg::Lit(t) => write!(f, "{}", t)?,
                        HtmlSeg::Expr(e) => write!(f, "{{{}}}", e)?,
                    }
                }
                write!(f, "\"")
            }
            ExprKind::Ident(n) => write!(f, "{}", n),
            ExprKind::List(v) => {
                let a: Vec<String> = v.iter().map(|e| e.to_string()).collect();
                write!(f, "[{}]", a.join(", "))
            }
            ExprKind::Call { name, args } => write!(f, "{}({})", name, args_str(args)),
            ExprKind::Method { obj, name, targs, args } => {
                write!(f, "{}.{}", Part(obj, 10), name)?;
                if !targs.is_empty() {
                    let a: Vec<String> = targs.iter().map(|t| t.to_string()).collect();
                    write!(f, "<{}>", a.join(", "))?;
                }
                write!(f, "({})", args_str(args))
            }
            ExprKind::Field { obj, name } => write!(f, "{}.{}", Part(obj, 10), name),
            ExprKind::Bin { op, l, r } => {
                let p = prec(op);
                // Porównania się nie łączą, więc nawias ma także lewe.
                write!(f, "{} {} {}", Part(l, if p == 4 { 5 } else { p }), op, Part(r, p + 1))
            }
            ExprKind::Not(e) => write!(f, "not {}", Part(e, 3)),
            ExprKind::Neg(e) => write!(f, "-{}", Part(e, 8)),
            ExprKind::Is { e, ty, neg } => write!(f, "{} is {}{}", Part(e, 5), if *neg { "not " } else { "" }, ty),
            ExprKind::As { e, ty, alt } => {
                write!(f, "{} as {}", Part(e, 8), ty)?;
                match alt.as_deref() {
                    None => Ok(()),
                    Some(Alt::Return(Some(x))) => write!(f, " or return {}", x),
                    Some(Alt::Return(None)) => write!(f, " or return"),
                    Some(Alt::Value(x)) => write!(f, " or {}", after_or(x)),
                    Some(Alt::Block(_)) => write!(f, " or ..."),
                }
            }
            ExprKind::With { e, fields } => {
                let a: Vec<_> = fields.iter().map(|(n, v)| (Some(n), v)).collect();
                write!(f, "{} with {}", Part(e, 8), values_str(&a))
            }
            ExprKind::Lambda { param, body } => match body {
                LambdaBody::Expr(e) => write!(f, "{} => {}", param, e),
                LambdaBody::Block(_) => write!(f, "{} => ...", param),
            },
            ExprKind::Try(e) => write!(f, "try {}", Part(e, 8)),
        }
    }
}

// Miejsce w drzewie, które zmienia przejście. Typ to jeden człon, a nie cała unia; wzorzec nie zna swojej
// linii, więc dostaje linię gałęzi.
pub enum Node<'a> {
    Expr(&'a mut Expr),
    Type(&'a mut TypeExpr),
    Pat(&'a mut Pat, usize),
}

pub fn each_expr_file(f: &mut SourceFile, g: &mut dyn FnMut(&mut Expr)) {
    each_node_file(f, &mut |n| {
        if let Node::Expr(e) = n {
            g(e)
        }
    })
}

pub fn each_expr(b: &mut [Stmt], g: &mut dyn FnMut(&mut Expr)) {
    each_node(b, &mut |n| {
        if let Node::Expr(e) = n {
            g(e)
        }
    })
}

// Przejście po wszystkich wyrażeniach, typach i wzorcach w miejscu, od najgłębszych: także w warunkach
// typów, przykładach, property i proof.
pub fn each_node_file(f: &mut SourceFile, g: &mut dyn FnMut(Node)) {
    for it in &mut f.items {
        match it {
            Item::Type(t) => match &mut t.body {
                TypeBody::Rhs(ts) => ts.iter_mut().for_each(|t| node_ty(t, g)),
                TypeBody::Record(fs) => fs.iter_mut().for_each(|x| node_ty(&mut x.ty, g)),
            },
            Item::Fn(d) => {
                d.params.iter_mut().for_each(|p| node_ty(&mut p.ty, g));
                d.ret.iter_mut().for_each(|t| node_ty(t, g));
                d.examples.iter_mut().for_each(|x| each_node(&mut x.stmts, g));
                d.properties.iter_mut().for_each(|p| node_expr(&mut p.expr, g));
                d.body.iter_mut().for_each(|b| each_node(b, g));
            }
        }
    }
    f.tests.iter_mut().for_each(|t| each_node(&mut t.stmts, g));
}

pub fn node_ty(t: &mut TypeExpr, g: &mut dyn FnMut(Node)) {
    match t {
        TypeExpr::Union(v) => v.iter_mut().for_each(|t| node_ty(t, g)),
        TypeExpr::Name { args, cond, fields, .. } => {
            args.iter_mut().for_each(|t| node_ty(t, g));
            cond.iter_mut().for_each(|c| node_expr(&mut c.expr, g));
            fields.iter_mut().flatten().for_each(|x| node_ty(&mut x.ty, g));
            g(Node::Type(t));
        }
    }
}

fn node_pat(p: &mut Pat, line: usize, g: &mut dyn FnMut(Node)) {
    if let Pat::List(ps) = p {
        ps.iter_mut().for_each(|p| node_pat(p, line, g));
    }
    g(Node::Pat(p, line));
}

pub fn each_node(b: &mut [Stmt], g: &mut dyn FnMut(Node)) {
    for s in b {
        match s {
            Stmt::Set { expr, .. } | Stmt::Expr { expr, .. } => node_expr(expr, g),
            Stmt::Return { expr, .. } => expr.iter_mut().for_each(|e| node_expr(e, g)),
            Stmt::If { cond, then, els, .. } => {
                node_expr(cond, g);
                each_node(then, g);
                els.iter_mut().for_each(|b| each_node(b, g));
            }
            Stmt::For { iter: e, body, .. } | Stmt::While { cond: e, body, .. } => {
                node_expr(e, g);
                each_node(body, g);
            }
            Stmt::Match { subjects, arms, .. } => {
                subjects.iter_mut().for_each(|e| node_expr(e, g));
                for a in arms {
                    a.pats.iter_mut().for_each(|p| node_pat(p, a.line, g));
                    each_node(&mut a.body, g);
                }
            }
        }
    }
}

pub fn node_expr(e: &mut Expr, g: &mut dyn FnMut(Node)) {
    match &mut e.kind {
        ExprKind::Int(_) | ExprKind::Dec(_) | ExprKind::Float(_) | ExprKind::Str(_) | ExprKind::Bool(_) | ExprKind::Ident(_) => {}
        ExprKind::Html(segs) => {
            for s in segs {
                if let HtmlSeg::Expr(x) = s {
                    node_expr(x, g);
                }
            }
        }
        ExprKind::List(v) => v.iter_mut().for_each(|x| node_expr(x, g)),
        ExprKind::Call { args, .. } => args.iter_mut().for_each(|a| node_expr(&mut a.value, g)),
        ExprKind::Method { obj, targs, args, .. } => {
            node_expr(obj, g);
            targs.iter_mut().for_each(|t| node_ty(t, g));
            args.iter_mut().for_each(|a| node_expr(&mut a.value, g));
        }
        ExprKind::Field { obj: x, .. } | ExprKind::Not(x) | ExprKind::Neg(x) | ExprKind::Try(x) => node_expr(x, g),
        ExprKind::Bin { l, r, .. } => {
            node_expr(l, g);
            node_expr(r, g);
        }
        ExprKind::Is { e: x, ty, .. } => {
            node_expr(x, g);
            node_ty(ty, g);
        }
        ExprKind::As { e: x, ty, alt } => {
            node_expr(x, g);
            node_ty(ty, g);
            match alt.as_deref_mut() {
                Some(Alt::Value(v)) | Some(Alt::Return(Some(v))) => node_expr(v, g),
                Some(Alt::Block(b)) => each_node(b, g),
                _ => {}
            }
        }
        ExprKind::With { e: x, fields } => {
            node_expr(x, g);
            fields.iter_mut().for_each(|(_, v)| node_expr(v, g));
        }
        ExprKind::Lambda { body, .. } => match body {
            LambdaBody::Expr(x) => node_expr(x, g),
            LambdaBody::Block(b) => each_node(b, g),
        },
    }
    g(Node::Expr(e));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_expr_src;

    // Losowe wyrażenie, jakie potrafi zapisać program.
    struct Random(u64);

    impl Random {
        fn below(&mut self, n: u64) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0 % n
        }

        fn ty(&mut self, depth: usize) -> TypeExpr {
            let name = |name: &str, args, cond| TypeExpr::Name {
                name: name.into(),
                args,
                cond,
                fields: None,
                line: 1,
            };
            match self.below(8) {
                0 if depth > 0 => name("List", vec![self.ty(depth - 1)], None),
                1 if depth > 0 => {
                    // `Money(k => …)` to warunek z nazwanym parametrem, nie warunek, który jest funkcją.
                    let cond = match self.expr(depth - 1) {
                        Expr {
                            kind:
                                ExprKind::Lambda {
                                    param,
                                    body: LambdaBody::Expr(x),
                                },
                            ..
                        } => Cond { param, named: true, expr: *x },
                        expr => Cond {
                            param: VALUE.into(),
                            named: false,
                            expr,
                        },
                    };
                    name("Money", vec![], Some(Box::new(cond)))
                }
                2 => TypeExpr::Union(vec![name("Int", vec![], None), name("NoKey", vec![], None)]),
                _ => name("Flag", vec![], None),
            }
        }

        fn args(&mut self, depth: usize, named: bool) -> Vec<Arg> {
            let one = |r: &mut Random, i| Arg {
                name: (named || r.below(3) == 0).then(|| format!("p{}", i)),
                value: r.expr(depth),
            };
            (0..self.below(3) + named as u64).map(|i| one(self, i)).collect()
        }

        fn expr(&mut self, depth: usize) -> Expr {
            let kind = match self.below(if depth == 0 { 6 } else { 22 }) {
                0 => ExprKind::Int(self.below(10) as i64),
                1 => ExprKind::Dec("0.5".into()),
                2 => ExprKind::Str("a \"b\" \\ {c}\n".into()),
                3 => ExprKind::Bool(self.below(2) == 0),
                4 | 5 => ExprKind::Ident(["a", "b", VALUE][self.below(3) as usize].into()),
                6 => ExprKind::List((0..self.below(3)).map(|_| self.expr(depth - 1)).collect()),
                7 => ExprKind::Call {
                    name: "f".into(),
                    args: self.args(depth - 1, false),
                },
                8 => {
                    let targs = (0..self.below(2)).map(|_| self.ty(depth - 1)).collect();
                    ExprKind::Method {
                        obj: self.sub(depth),
                        name: "m".into(),
                        targs,
                        args: self.args(depth - 1, false),
                    }
                }
                9 => ExprKind::Field {
                    obj: self.sub(depth),
                    name: "x".into(),
                },
                10 => ExprKind::Not(self.sub(depth)),
                11 => ExprKind::Neg(self.sub(depth)),
                12 => ExprKind::Try(self.sub(depth)),
                13 => ExprKind::Is {
                    e: self.sub(depth),
                    ty: self.ty(depth - 1),
                    neg: self.below(2) == 0,
                },
                14 | 15 => {
                    let alt = match self.below(5) {
                        0 => None,
                        1 => Some(Box::new(Alt::Return(Some(self.expr(depth - 1))))),
                        _ => Some(Box::new(Alt::Value(self.expr(depth - 1)))),
                    };
                    ExprKind::As {
                        e: self.sub(depth),
                        ty: self.ty(depth - 1),
                        alt,
                    }
                }
                16 => ExprKind::With {
                    e: self.sub(depth),
                    fields: self.args(depth - 1, true).into_iter().map(|a| (a.name.unwrap(), a.value)).collect(),
                },
                17 => ExprKind::Lambda {
                    param: "k".into(),
                    body: LambdaBody::Expr(self.sub(depth)),
                },
                _ => {
                    let ops = ["||", "&&", "==", "!=", "<", "<=", ">", ">=", "+", "-", "*", "/", "%"];
                    let op = ops[self.below(ops.len() as u64) as usize];
                    ExprKind::Bin {
                        op,
                        l: self.sub(depth),
                        r: self.sub(depth),
                    }
                }
            };
            Expr { kind, line: 1 }
        }

        fn sub(&mut self, depth: usize) -> Box<Expr> {
            Box::new(self.expr(depth - 1))
        }
    }

    // Z zapisu korzysta `sowa review`: gdyby dwa różne warunki wyglądały tak samo, ukryłby zmianę.
    #[test]
    fn wypisane_wyrazenie_czyta_sie_tak_samo() {
        let mut r = Random(20261227);
        for _ in 0..200_000 {
            let e = r.expr(4);
            let text = e.to_string();
            let back = parse_expr_src(&text, "t.sowa", 1).unwrap_or_else(|d| panic!("{}\n{}", d, text));
            assert_eq!(format!("{:?}", back), format!("{:?}", e), "{}", text);
        }
    }

    #[test]
    fn nawiasy_tylko_tam_gdzie_trzeba() {
        for s in [
            "not (a && b)",
            "not a && b",
            "not a == b",
            "a - (b - c)",
            "a + b * c == d && e",
            "(a + b).x",
            "-(a + b)",
            "-a + b",
            "try f(a) + 1",
            "(try f(a)).x",
            "a as Int or b as Int or 0",
            "a as Int or (0 + 1)",
            "(a as Int or 0) + 1",
            "(a as Int or 0) == b",
            "a == (b as Int or 0)",
            "a as Flag or not b",
            "a as Flag or (not b == c)",
            "a as Int or return b + 1",
            "f((a with x: 1), y: 2)",
            "f(a with x: 1, y: 2)",
            "f((a as R or b as R or return c with x: 1), y: 2)",
            "f(a as R or (b with x: 1), y: 2)",
            "xs.map(k => k with x: 1)",
        ] {
            assert_eq!(parse_expr_src(s, "t.sowa", 1).unwrap().to_string(), s);
        }
    }
}
