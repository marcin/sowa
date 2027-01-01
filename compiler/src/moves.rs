// Przenoszenie zamiast klonowania w backendzie Rust.
//
// Wartości Sowy są niezmienne i liczone referencjami, więc `map` i `with` mogą zmienić listę albo
// rekord w miejscu, gdy nikt inny go nie trzyma. Żeby tak było, ostatni odczyt zmiennej przenosi
// wartość (std::mem::take) zamiast ją klonować. Analiza idzie od końca bloku i pamięta zmienne,
// które będą jeszcze czytane. W pętli za żywe uznaje wszystkie zmienne z jej ciała, poza `x = f(x)`,
// gdzie stara wartość x i tak znika. Gdy ostatni odczyt to pole (`x.f`), generator wyjmuje samo
// pole bez klonowania, a reszta rekordu znika razem ze zmienną. W `x with f: put(x.f, k, v)` pole f
// i tak dostanie nową wartość, więc jego ostatni odczyt też je wyjmuje, a reszta x zostaje (takes).
//
// Odczyt zmiennej nie ma skutków ubocznych, więc w liście argumentów generator liczy najpierw
// argumenty, które nie są samą zmienną, a zmienne na końcu (args_order). Analiza przyjmuje tę samą
// kolejność. Zmienne z otoczenia lambdy nie są przenoszone, bo domknięcie trzyma je dalej.

use crate::ast::*;
use std::collections::HashSet;

pub type Moves = HashSet<usize>;

pub const BY_REF: &[&str] = &[
    "len", "at", "join", "contains", "starts_with", "trim", "split", "chars", "lower", "upper", "remove", "drop_prefix",
    "only_digits", "get", "has_key", "keys", "values",
];

pub fn key(e: &Expr) -> usize {
    e as *const Expr as usize
}

// Czy odczyt `x.f` wyjmuje pole, a zostawia resztę x. W zbiorze to adres + 1, bo adresy wyrażeń są
// podzielne przez 8.
pub fn takes(e: &Expr, moves: &Moves) -> bool {
    moves.contains(&(key(e) + 1))
}
// Czy `get(m, k)` wyjmuje wartość ze słownika m, bo zaraz zastąpi ją put (adres + 2).
pub fn takes_value(m: &Expr, moves: &Moves) -> bool {
    moves.contains(&(key(m) + 2))
}

struct Occ<'e> {
    name: &'e str,
    at: usize,
    movable: bool,
    // Odczyt pola zmiennej (`x.f`): przeniesienie wyjmuje samo pole, a at to adres wyrażenia z polem.
    field: Option<&'e str>,
    // Zmienna przed `with`: pola, które dostaną nowe wartości.
    over: &'e [(String, Expr)],
    // Słownik czytany przez get: klucz.
    by: Option<&'e Expr>,
    to: To<'e>,
    // Odczyt tylko na chwilę: porównanie albo funkcja, która czyta przez referencję.
    seen: bool,
}

// Dokąd idzie wartość zmiennej. Porównaniu i pętli for wystarczy referencja, a argumentowi funkcji (nazwa,
// argumenty, numer) wtedy, gdy funkcja pożycza ten parametr.
#[derive(Clone, Copy)]
enum To<'e> {
    Owner,
    Reader,
    Arg(&'e str, &'e [Arg], usize),
    // Pole zmiennej wpisane bez zmian do rekordu, który funkcja od razu zwraca.
    Out,
}

impl Occ<'_> {
    fn taken(&self, moves: &Moves) -> bool {
        (0..3).any(|d| moves.contains(&(self.at + d)))
    }
    // Czy to odczyt zmiennej n albo jej pola f.
    fn touches(&self, n: &str, f: Option<&str>) -> bool {
        self.name == n && (f.is_none() || self.field.is_none() || self.field == f)
    }
}

// Kolejność listy argumentów: najpierw wyrażenia, potem same zmienne.
pub fn args_order<'e>(items: &[&'e Expr]) -> Vec<&'e Expr> {
    let (vars, rest): (Vec<&Expr>, Vec<&Expr>) = items.iter().partition(|e| matches!(e.kind, ExprKind::Ident(_)));
    rest.into_iter().chain(vars).collect()
}

// Kolejność w put, drop_key i replace_at: pole zmiennej po kluczu i wartości, żeby w
// `put(x.f, k, (get(x.f, k) as Int or 0) + 1)` ostatni był ten odczyt, który zmienia słownik.
pub fn call_order<'e>(name: &str, items: &[&'e Expr]) -> Vec<&'e Expr> {
    let mut v = args_order(items);
    if ["put", "drop_key", "replace_at"].contains(&name) && items.first().is_some_and(|x| var_field(x).is_some()) {
        let n = v.iter().take_while(|x| !matches!(x.kind, ExprKind::Ident(_))).count();
        if let Some(i) = v.iter().position(|x| std::ptr::eq(*x, items[0])) {
            v[i..n].rotate_left(1);
        }
    }
    v
}

// `x.f` jako (x, f).
fn var_field(e: &Expr) -> Option<(&str, &str)> {
    let ExprKind::Field { obj, name } = &e.kind else { return None };
    let ExprKind::Ident(n) = &obj.kind else { return None };
    Some((n, name))
}

// Wartość x albo x.f czeka, aż policzą się następne (nieraz jako referencja), więc nie wolno im
// wyjąć z x tego pola.
fn hold(x: &Expr, rest: &mut [Occ]) {
    let (n, f) = match &x.kind {
        ExprKind::Ident(n) => (n.as_str(), None),
        _ => match var_field(x) {
            Some((n, f)) => (n, Some(f)),
            None => return,
        },
    };
    for o in rest.iter_mut().filter(|o| o.name == n && o.field.is_some() && (f.is_none() || o.field == f)) {
        o.movable = false;
        o.by = None;
    }
}

fn lend<'e>(x: &Expr, to: To<'e>, out: &mut [Occ<'e>]) {
    if let (ExprKind::Ident(_), Some(o)) = (&x.kind, out.iter_mut().find(|o| o.at == key(x))) {
        o.to = to;
    }
}

fn glance(x: &Expr, out: &mut [Occ]) {
    if let Some(o) = out.iter_mut().find(|o| o.at == key(x)) {
        o.seen = true;
    }
}

// Ten sam klucz w get i put: zmienna, jej pole albo tekst.
fn same_key(a: &Expr, b: &Expr) -> bool {
    match (&a.kind, &b.kind) {
        (ExprKind::Ident(x), ExprKind::Ident(y)) => x == y,
        (ExprKind::Str(x), ExprKind::Str(y)) => x == y,
        (ExprKind::Field { .. }, ExprKind::Field { .. }) => var_field(a).is_some() && var_field(a) == var_field(b),
        _ => false,
    }
}

fn in_order<'e>(order: Vec<&'e Expr>, out: &mut Vec<Occ<'e>>) {
    let from = out.len();
    for x in &order {
        occs(x, out);
    }
    for x in order.into_iter().filter(|x| var_field(x).is_some()) {
        if let Some(i) = out[from..].iter().position(|o| o.at == key(x)) {
            hold(x, &mut out[from + i + 1..]);
        }
    }
}

fn occs<'e>(e: &'e Expr, out: &mut Vec<Occ<'e>>) {
    let list = |items: Vec<&'e Expr>, out: &mut Vec<Occ<'e>>| in_order(args_order(&items), out);
    match &e.kind {
        ExprKind::Int(_) | ExprKind::Dec(_) | ExprKind::Float(_) | ExprKind::Str(_) | ExprKind::Bool(_) => {}
        ExprKind::Ident(n) => out.push(Occ { name: n, at: key(e), movable: true, field: None, over: &[], by: None, to: To::Owner, seen: false }),
        ExprKind::Html(segs) => {
            for s in segs {
                if let HtmlSeg::Expr(x) = s {
                    occs(x, out);
                }
            }
        }
        ExprKind::List(xs) => list(xs.iter().collect(), out),
        // Te funkcje czytają argument przez referencję.
        ExprKind::Call { name, args } if BY_REF.contains(&name.as_str()) => {
            let from = out.len();
            for x in args_order(&args.iter().map(|a| &a.value).collect::<Vec<_>>()) {
                match &x.kind {
                    ExprKind::Ident(n) => out.push(Occ { name: n, at: key(x), movable: false, field: None, over: &[], by: None, to: To::Owner, seen: false }),
                    _ => occs(x, out),
                }
            }
            for a in args {
                glance(&a.value, &mut out[from..]);
            }
            if let Some(a) = args.first().filter(|a| var_field(&a.value).is_some()) {
                if let Some(i) = out[from..].iter().position(|o| o.at == key(&a.value)) {
                    hold(&a.value, &mut out[from + i + 1..]);
                }
            }
            if let ("get", [m, k]) = (name.as_str(), args.as_slice()) {
                if let Some(o) = out[from..].iter_mut().find(|o| o.at == key(&m.value)) {
                    o.by = Some(&k.value);
                }
            }
        }
        ExprKind::Call { name, args } => {
            let from = out.len();
            in_order(call_order(name, &args.iter().map(|a| &a.value).collect::<Vec<_>>()), out);
            for (i, a) in args.iter().enumerate() {
                lend(&a.value, To::Arg(name, args, i), &mut out[from..]);
            }
        }
        ExprKind::Method { obj, targs, args, .. } => {
            list(std::iter::once(&**obj).chain(args.iter().map(|a| &a.value)).collect(), out);
            for t in targs {
                ty_names(t, out);
            }
        }
        ExprKind::Field { obj, name } => match &obj.kind {
            // Pole zmiennej: przy ostatnim odczycie zmiennej generator wyjmuje pole bez klonowania.
            ExprKind::Ident(n) => out.push(Occ { name: n, at: key(e), movable: true, field: Some(name), over: &[], by: None, to: To::Owner, seen: false }),
            _ => occs(obj, out),
        },
        ExprKind::Bin { op: "+", l, r } if right_first(l, r) => {
            occs(r, out);
            occs(l, out);
        }
        ExprKind::Bin { op, l, r } => {
            let start = out.len();
            occs(l, out);
            let from = out.len();
            occs(r, out);
            hold(l, &mut out[from..]);
            if matches!(*op, "==" | "!=" | "<" | "<=" | ">" | ">=") {
                for x in [l, r] {
                    lend(x, To::Reader, &mut out[start..]);
                    glance(x, &mut out[start..]);
                }
            }
        }
        ExprKind::Not(x) | ExprKind::Neg(x) | ExprKind::Try(x) => occs(x, out),
        ExprKind::Is { e: x, ty, .. } => {
            occs(x, out);
            ty_names(ty, out);
        }
        ExprKind::As { e: x, ty, alt } => {
            occs(x, out);
            ty_names(ty, out);
            if let Some(alt) = alt {
                match &**alt {
                    Alt::Value(v) | Alt::Return(Some(v)) => pinned(v, out),
                    Alt::Return(None) => {}
                    Alt::Block(ss) => pinned_stmts(ss, out),
                }
            }
        }
        ExprKind::With { e: x, fields } => {
            list(std::iter::once(&**x).chain(fields.iter().map(|(_, v)| v)).collect(), out);
            if let Some(o) = out.iter_mut().rev().find(|o| o.at == key(x) && o.field.is_none()) {
                o.over = fields;
            }
        }
        ExprKind::Lambda { body, .. } => match body {
            LambdaBody::Expr(x) => pinned(x, out),
            LambdaBody::Block(ss) => pinned_stmts(ss, out),
        },
    }
}

// Odczyty, których nie wolno przenieść: w lambdzie, w warunku typu, w bloku `or`.
fn pinned<'e>(e: &'e Expr, out: &mut Vec<Occ<'e>>) {
    let from = out.len();
    occs(e, out);
    for o in &mut out[from..] {
        o.movable = false;
        o.by = None;
    }
}
fn pinned_stmts<'e>(ss: &'e [Stmt], out: &mut Vec<Occ<'e>>) {
    for s in ss {
        match s {
            Stmt::Return { expr: Some(expr), .. } => {
                let from = out.len();
                pinned(expr, out);
                let vs: Vec<&Expr> = match &expr.kind {
                    ExprKind::With { fields, .. } => fields.iter().map(|(_, v)| v).collect(),
                    ExprKind::Call { name, args } if name.starts_with(char::is_uppercase) => args.iter().map(|a| &a.value).collect(),
                    _ => vec![],
                };
                for v in vs.into_iter().filter(|v| var_field(v).is_some()) {
                    if let Some(o) = out[from..].iter_mut().find(|o| o.at == key(v)) {
                        o.to = To::Out;
                    }
                }
            }
            Stmt::Set { expr, .. } | Stmt::Expr { expr, .. } => pinned(expr, out),
            Stmt::Return { expr: None, .. } => {}
            Stmt::If { cond, then, els, .. } => {
                pinned(cond, out);
                pinned_stmts(then, out);
                if let Some(e) = els {
                    pinned_stmts(e, out);
                }
            }
            Stmt::While { cond, body, .. } => {
                pinned(cond, out);
                pinned_stmts(body, out);
            }
            Stmt::For { iter, body, .. } => {
                let from = out.len();
                pinned(iter, out);
                lend(iter, To::Reader, &mut out[from..]);
                glance(iter, &mut out[from..]);
                pinned_stmts(body, out);
            }
            Stmt::Match { subjects, arms, .. } => {
                for x in subjects {
                    let from = out.len();
                    pinned(x, out);
                    if binders(std::slice::from_ref(s)).is_empty() {
                        glance(x, &mut out[from..]);
                    }
                }
                for a in arms {
                    pinned_stmts(&a.body, out);
                }
            }
        }
    }
}
fn ty_names<'e>(t: &'e TypeExpr, out: &mut Vec<Occ<'e>>) {
    match t {
        TypeExpr::Union(xs) => {
            for x in xs {
                ty_names(x, out);
            }
        }
        TypeExpr::Name { args, cond, fields, .. } => {
            for a in args {
                ty_names(a, out);
            }
            if let Some(c) = cond {
                let mut inner = vec![];
                pinned(c, &mut inner);
                // Sprawdzana wartość to nie zmienna funkcji, która nazywa się tak samo.
                out.extend(inner.into_iter().filter(|x| x.name != VALUE));
            }
            for f in fields.iter().flatten() {
                ty_names(&f.ty, out);
            }
        }
    }
}

// Czy w wyrażeniu jest przenoszony odczyt zmiennej n. Wyjęte pole się nie liczy: zmienną
// z referencji generator i tak czyta wtedy przez klon pola.
pub fn moved_in(e: &Expr, n: &str, moves: &Moves) -> bool {
    let mut o = vec![];
    occs(e, &mut o);
    o.iter().any(|x| x.name == n && x.field.is_none() && moves.contains(&x.at))
}

// `xs + [f(xs)]` i `b + bytes([f(b)])`: prawa strona liczy się pierwsza, a potem zmienna po lewej może
// oddać wartość, więc dopisanie nie kopiuje całości. Odczyt zmiennej nie ma skutków, więc tego nie widać.
pub fn right_first(l: &Expr, r: &Expr) -> bool {
    let ExprKind::Ident(n) = &l.kind else { return false };
    let new = matches!(&r.kind, ExprKind::List(_)) || matches!(&r.kind, ExprKind::Call { name, .. } if name == "bytes");
    new && expr_names(r).contains(n)
}

// `x with f: x.f + [y]`: stara wartość pola f i tak znika. Zwraca adres ostatniego odczytu x.f przed
// samym x, o ile po nim nikt nie czyta ani x, ani x.f.
pub fn last_field_read(items: &[&Expr], x: &str, f: &str) -> Option<usize> {
    let mut o = vec![];
    for e in args_order(items) {
        occs(e, &mut o);
    }
    let last = o.iter().rev().find(|y| y.name == x && y.field.is_none_or(|p| p == f))?;
    (last.field.is_some() && last.movable).then_some(last.at)
}

// Czy wyrażenie albo blok przenosi zmienną n albo wyjmuje z niej pole.
pub fn taken_in(e: &Expr, n: &str, moves: &Moves) -> bool {
    let mut o = vec![];
    occs(e, &mut o);
    o.iter().any(|x| x.name == n && x.taken(moves))
}
pub fn taken_any(ss: &[Stmt], n: &str, moves: &Moves) -> bool {
    let mut o = vec![];
    pinned_stmts(ss, &mut o);
    o.iter().any(|x| x.name == n && x.taken(moves))
}
pub fn type_names(t: &TypeExpr) -> HashSet<String> {
    let mut o = vec![];
    ty_names(t, &mut o);
    o.into_iter().map(|x| x.name.to_string()).collect()
}

pub fn block_names(ss: &[Stmt]) -> HashSet<String> {
    let mut o = vec![];
    pinned_stmts(ss, &mut o);
    o.into_iter().map(|x| x.name.to_string()).collect()
}
// Zmienne czytane w bloku albo po nim (live), zanim blok nada im nową wartość. Na końcu obrotu pętli
// potrzebne są te z następnego obrotu, więc zmienną ustawianą na początku obrotu można przenieść.
fn needed(ss: &[Stmt], mut live: HashSet<String>) -> HashSet<String> {
    for s in ss.iter().rev() {
        match s {
            Stmt::Set { name, expr, .. } => {
                live.remove(name);
                live.extend(expr_names(expr));
            }
            Stmt::Expr { expr, .. } => live.extend(expr_names(expr)),
            Stmt::Return { expr, .. } => live = expr.as_ref().map(expr_names).unwrap_or_default(),
            Stmt::If { cond, then, els, .. } => {
                let other = needed(els.as_deref().unwrap_or(&[]), live.clone());
                live = needed(then, live);
                live.extend(other);
                live.extend(expr_names(cond));
            }
            _ => live.extend(block_names(std::slice::from_ref(s))),
        }
    }
    live
}
pub fn expr_names(e: &Expr) -> HashSet<String> {
    let mut o = vec![];
    occs(e, &mut o);
    o.into_iter().map(|x| x.name.to_string()).collect()
}

// Ile razy pętla czyta n, razem z warunkiem i lambdami.
pub fn reads_of(cond: &Expr, body: &[Stmt], n: &str) -> usize {
    let mut o = vec![];
    occs(cond, &mut o);
    pinned_stmts(body, &mut o);
    o.iter().filter(|x| x.name == n).count()
}

// Nazwy przypisywane w bloku, bez zagnieżdżonych lambd.
pub fn assigned(ss: &[Stmt], out: &mut HashSet<String>) {
    for s in ss {
        match s {
            Stmt::Set { name, .. } => {
                out.insert(name.clone());
            }
            Stmt::If { then, els, .. } => {
                assigned(then, out);
                if let Some(e) = els {
                    assigned(e, out);
                }
            }
            Stmt::While { body, .. } | Stmt::For { body, .. } => assigned(body, out),
            Stmt::Match { arms, .. } => {
                for a in arms {
                    assigned(&a.body, out);
                }
            }
            Stmt::Return { .. } | Stmt::Expr { .. } => {}
        }
    }
}

// Nazwy, które blok wprowadza sam: zmienne, element `for` i wartość gałęzi `match`.
pub fn bound(ss: &[Stmt]) -> HashSet<String> {
    let mut out = binders(ss);
    assigned(ss, &mut out);
    out
}
// To samo bez zmiennych: element `for` i wartość gałęzi `match`.
pub fn binders(ss: &[Stmt]) -> HashSet<String> {
    let mut out = HashSet::new();
    fn walk(ss: &[Stmt], out: &mut HashSet<String>) {
        for s in ss {
            match s {
                Stmt::If { then, els, .. } => {
                    walk(then, out);
                    if let Some(e) = els {
                        walk(e, out);
                    }
                }
                Stmt::While { body, .. } => walk(body, out),
                Stmt::For { var, body, .. } => {
                    out.insert(var.clone());
                    walk(body, out);
                }
                Stmt::Match { arms, .. } => {
                    for a in arms {
                        for p in &a.pats {
                            pat(p, out);
                        }
                        walk(&a.body, out);
                    }
                }
                Stmt::Set { .. } | Stmt::Return { .. } | Stmt::Expr { .. } => {}
            }
        }
    }
    fn pat(p: &Pat, out: &mut HashSet<String>) {
        match p {
            Pat::Bind(n) | Pat::Name { bind: Some(n), .. } => {
                out.insert(n.clone());
            }
            Pat::List(xs) => {
                for x in xs {
                    pat(x, out);
                }
            }
            _ => {}
        }
    }
    walk(ss, &mut out);
    out
}

// Zmienne z tej listy będą jeszcze czytane po bloku, więc żaden odczyt ich nie przenosi.
pub fn keep_all(ss: &[Stmt], names: &HashSet<String>, moves: &mut Moves) {
    let mut o = vec![];
    pinned_stmts(ss, &mut o);
    for x in o {
        if names.contains(x.name) {
            moves.remove(&x.at);
        }
    }
}

pub struct Live<'a> {
    // Nazwy z otoczenia lambdy.
    pub outer: &'a HashSet<String>,
    pub moves: &'a mut Moves,
    // Czy ostatni odczyt, który tylko zagląda do zmiennej (seen), zostawia ją na miejscu.
    pub look: bool,
}

impl Live<'_> {
    pub fn body(&mut self, ss: &[Stmt]) {
        self.block(ss, HashSet::new());
    }
    pub fn expr_body(&mut self, e: &Expr) {
        self.mark(e, |_| true);
        self.replaced(e, e, &[]);
    }

    // Zaznacza ostatnie odczyty w wyrażeniu i zwraca wszystkie czytane nazwy.
    fn mark(&mut self, e: &Expr, dead: impl Fn(&str) -> bool) -> HashSet<String> {
        let mut o = vec![];
        occs(e, &mut o);
        for (i, x) in o.iter().enumerate() {
            if x.movable && !(self.look && x.seen) && !self.outer.contains(x.name) && dead(x.name) && !o[i + 1..].iter().any(|y| y.name == x.name) {
                self.moves.insert(x.at);
                for (f, _) in x.over {
                    let last = o[..i].iter().rev().find(|y| y.name == x.name && y.field.is_none_or(|g| g == f));
                    if let Some(y) = last.filter(|y| y.movable && y.field.is_some()) {
                        self.moves.insert(y.at + 1);
                    }
                }
            }
        }
        o.into_iter().map(|x| x.name.to_string()).collect()
    }

    fn block(&mut self, ss: &[Stmt], mut live: HashSet<String>) -> HashSet<String> {
        for (i, s) in ss.iter().enumerate().rev() {
            live = self.stmt(s, live);
            if let Stmt::Set { expr, .. } | Stmt::Return { expr: Some(expr), .. } = s {
                self.replaced(expr, expr, &ss[..i]);
            }
        }
        live
    }

    // `put(m, k, E)` zastępuje wartość spod k, więc jedyny odczyt m przed nim, `get(m, k)` w E albo we
    // wcześniejszej instrukcji bloku, wyjmuje ją ze słownika. Bez tego lista albo słownik w słowniku
    // kopiowałyby się przy każdej zmianie. top to całe wyrażenie instrukcji, before to instrukcje przed nią.
    fn replaced(&mut self, top: &Expr, e: &Expr, before: &[Stmt]) {
        match &e.kind {
            ExprKind::With { fields, .. } => {
                for (_, v) in fields {
                    self.replaced(top, v, before);
                }
            }
            ExprKind::Call { name, args } if name == "put" && args.len() == 3 => {
                let (m, k) = (&args[0].value, &args[1].value);
                let path = match &m.kind {
                    ExprKind::Ident(n) if self.moves.contains(&key(m)) => Some((n.as_str(), None)),
                    _ if takes(m, self.moves) || self.moves.contains(&key(m)) => var_field(m).map(|(n, f)| (n, Some(f))),
                    _ => None,
                };
                if let Some((n, f)) = path.filter(|_| same_key(k, k)) {
                    let mut o = vec![];
                    occs(top, &mut o);
                    let used: Vec<&Occ> = o.iter().filter(|x| x.touches(n, f)).take_while(|x| x.at != key(m)).collect();
                    match used.as_slice() {
                        [] => self.value_before(before, n, f, k),
                        [g] if g.by.is_some_and(|x| same_key(x, k)) => {
                            self.moves.insert(g.at + 2);
                        }
                        _ => {}
                    }
                }
                self.replaced(top, &args[2].value, before);
            }
            _ => {}
        }
    }
    fn value_before(&mut self, ss: &[Stmt], n: &str, f: Option<&str>, k: &Expr) {
        for s in ss.iter().rev() {
            let one = std::slice::from_ref(s);
            let mut set = HashSet::new();
            assigned(one, &mut set);
            if set.contains(n) || expr_names(k).iter().any(|x| set.contains(x)) {
                return;
            }
            let mut o = vec![];
            match s {
                Stmt::Set { expr, .. } => occs(expr, &mut o),
                _ => pinned_stmts(one, &mut o),
            }
            o.retain(|x| x.touches(n, f));
            if let [g] = o.as_slice() {
                if g.by.is_some_and(|x| same_key(x, k)) {
                    self.moves.insert(g.at + 2);
                }
            }
            if o.is_empty() {
                continue;
            }
            if let Stmt::If { then, els, .. } = s {
                self.value_before(then, n, f, k);
                self.value_before(els.as_deref().unwrap_or(&[]), n, f, k);
            }
            return;
        }
    }

    fn stmt(&mut self, s: &Stmt, live: HashSet<String>) -> HashSet<String> {
        match s {
            Stmt::Set { name, expr, .. } => {
                let used = self.mark(expr, |y| y == name || !live.contains(y));
                let mut l = live;
                l.remove(name);
                l.extend(used);
                l
            }
            Stmt::Return { expr, .. } => match expr {
                Some(e) => self.mark(e, |_| true),
                None => HashSet::new(),
            },
            Stmt::Expr { expr, .. } => {
                let used = self.mark(expr, |y| !live.contains(y));
                let mut l = live;
                l.extend(used);
                l
            }
            Stmt::If { cond, then, els, .. } => {
                let mut both = self.block(then, live.clone());
                match els {
                    Some(e) => both.extend(self.block(e, live)),
                    None => both.extend(live),
                }
                let used = self.mark(cond, |y| !both.contains(y));
                both.extend(used);
                both
            }
            Stmt::While { cond, body, .. } => {
                let mut l = live;
                l.extend(expr_names(cond));
                l.extend(needed(body, l.clone()));
                self.block(body, l.clone());
                l
            }
            Stmt::For { iter, body, .. } => {
                let mut l = live;
                l.extend(needed(body, l.clone()));
                self.block(body, l.clone());
                let used = self.mark(iter, |y| !l.contains(y));
                l.extend(used);
                l
            }
            Stmt::Match { subjects, arms, .. } => {
                let mut l = HashSet::new();
                for a in arms {
                    l.extend(self.block(&a.body, live.clone()));
                }
                for x in subjects {
                    l.extend(expr_names(x));
                }
                l
            }
        }
    }
}

// Czy któryś odczyt zmiennej n w bloku przenosi wartość.
pub fn moved_any(ss: &[Stmt], n: &str, moves: &Moves) -> bool {
    let mut o = vec![];
    pinned_stmts(ss, &mut o);
    o.iter().any(|x| x.name == n && x.field.is_none() && moves.contains(&x.at))
}

// Czy blok wyjmuje ze zmiennej n któreś pole. Bez pól, które od razu idą do wyniku: tam kopia referencji
// kosztuje tyle co przeniesienie, a parametr można wtedy pożyczyć.
pub fn split_kept(ss: &[Stmt], n: &str, moves: &Moves) -> bool {
    let mut o = vec![];
    pinned_stmts(ss, &mut o);
    o.iter().any(|x| x.name == n && x.field.is_some() && x.taken(moves) && !matches!(x.to, To::Out))
}

// Argumenty (funkcja, jej argumenty, numer), do których idzie zmienna n przy ostatnim odczycie. None: coś
// potrzebuje jej własnej wartości albo wyjmuje z niej pole.
pub fn lent_to<'e>(ss: &'e [Stmt], n: &str, moves: &Moves) -> Option<Vec<(&'e str, &'e [Arg], usize)>> {
    let mut o = vec![];
    pinned_stmts(ss, &mut o);
    let mut out = vec![];
    for x in o.iter().filter(|x| x.name == n && x.taken(moves)) {
        match x.to {
            To::Arg(f, args, i) => out.push((f, args, i)),
            To::Reader | To::Out => {}
            To::Owner => return None,
        }
    }
    Some(out)
}
// Zmienna n nie jest już w bloku przenoszona.
pub fn keep_one(ss: &[Stmt], n: &str, moves: &mut Moves) {
    let mut o = vec![];
    pinned_stmts(ss, &mut o);
    for x in o.iter().filter(|x| x.name == n && (x.field.is_none() || matches!(x.to, To::Out))) {
        for d in 0..if x.field.is_none() { 1 } else { 3 } {
            moves.remove(&(x.at + d));
        }
    }
}

// Parametr n, do którego funkcja tylko zagląda, zostaje na miejscu do jej końca, żeby opis błędu miał go z
// czego pokazać. Nic się przez to nie kopiuje, bo jego zawartości nie trzyma żadna inna zmienna. `plain`:
// pole, które jest samą liczbą, kwotą albo datą.
pub fn keep_seen(ss: &[Stmt], n: &str, plain: impl Fn(&str) -> bool, moves: &mut Moves) {
    let mut o = vec![];
    pinned_stmts(ss, &mut o);
    o.retain(|x| x.name == n);
    if o.iter().all(|x| x.seen || x.field.is_some_and(&plain)) {
        for x in o {
            moves.remove(&x.at);
        }
    }
}

// Secret zostaje w parametrze n do końca funkcji (`whole`) albo w jego polu, żeby opis błędu wiedział, jakiego tekstu
// nie pokazać, gdy dalej idzie już jako String. `rest`: w rekordzie jest takie pole, więc ostatni odczyt innego pola
// wyjmuje samo to pole (adres + 1), a nie zabiera całego rekordu.
pub fn keep_secret(ss: &[Stmt], n: &str, whole: bool, rest: bool, field: impl Fn(&str) -> bool, moves: &mut Moves) {
    let mut o = vec![];
    pinned_stmts(ss, &mut o);
    for x in o.iter().filter(|x| x.name == n) {
        let keep = x.field.map_or(whole, &field);
        if (keep || rest && x.field.is_some()) && moves.remove(&x.at) && !keep {
            moves.insert(x.at + 1);
        }
    }
}

fn sets<'e>(ss: &'e [Stmt], out: &mut Vec<&'e Stmt>) {
    for s in ss {
        match s {
            Stmt::Set { .. } => out.push(s),
            Stmt::If { then, els, .. } => {
                sets(then, out);
                if let Some(e) = els {
                    sets(e, out);
                }
            }
            Stmt::While { body, .. } | Stmt::For { body, .. } => sets(body, out),
            Stmt::Match { arms, .. } => {
                for a in arms {
                    sets(&a.body, out);
                }
            }
            Stmt::Return { .. } | Stmt::Expr { .. } => {}
        }
    }
}

// Przypisania `x = y.f.g`, które mogą trzymać referencję do pola zamiast kopii: x i y nie są w bloku
// zmieniane ani przenoszone i nikt nie wyjmuje pola z y. Zwraca adresy instrukcji.
pub fn field_lets(ss: &[Stmt], moves: &Moves) -> Vec<usize> {
    let mut all = vec![];
    sets(ss, &mut all);
    let mut ch = HashSet::new();
    assigned(ss, &mut ch);
    let mut out = vec![];
    for s in &all {
        let Stmt::Set { name, expr, .. } = s else { continue };
        let mut e = expr;
        while let ExprKind::Field { obj, .. } = &e.kind {
            e = obj;
        }
        let (ExprKind::Field { .. }, ExprKind::Ident(src)) = (&expr.kind, &e.kind) else { continue };
        let once = all.iter().filter(|t| matches!(t, Stmt::Set { name: m, .. } if m == name)).count() == 1;
        if once && !ch.contains(src) && !taken_any(ss, name, moves) && !taken_any(ss, src, moves) {
            out.push(*s as *const Stmt as usize);
        }
    }
    out
}

// Przypisania `x = at(xs, i)`, które mogą trzymać referencję do elementu zamiast kopii: x i xs nie
// są w bloku zmieniane ani przenoszone. Zwraca adresy instrukcji.
pub fn ref_lets(ss: &[Stmt], moves: &Moves) -> Vec<usize> {
    let mut all = vec![];
    sets(ss, &mut all);
    let mut ch = HashSet::new();
    assigned(ss, &mut ch);
    let mut out = vec![];
    for s in &all {
        let Stmt::Set { name, expr, .. } = s else { continue };
        let ExprKind::Call { name: f, args } = &expr.kind else { continue };
        if f != "at" || args.len() != 2 || args.iter().any(|a| a.name.is_some()) {
            continue;
        }
        let ExprKind::Ident(src) = &args[0].value.kind else { continue };
        let once = all.iter().filter(|t| matches!(t, Stmt::Set { name: m, .. } if m == name)).count() == 1;
        if once && !ch.contains(src) && !moved_any(ss, name, moves) && !moved_any(ss, src, moves) {
            out.push(*s as *const Stmt as usize);
        }
    }
    out
}
