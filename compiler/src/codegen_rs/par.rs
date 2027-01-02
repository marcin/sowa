// Pętle równoległe: które pętle runtime może podzielić między wątki (moduł par w runtime.rs).
//
// Funkcja bez uprawnień nie ma skutków ubocznych, więc obroty pętli wiążą tylko zmienne, które pętla ustawia.
// Generator ustala, jak zmienia się każda z nich (Way), i pisze pętlę dwa razy: podzieloną i zwykłą. Która
// zostaje, wiadomo dopiero po wygenerowaniu wszystkich funkcji (settle): podzielona wymaga, żeby cały kod, do
// którego dochodzi, używał tylko tych funkcji runtime, które mogą działać naraz w kilku wątkach (SAFE).

use crate::runtime::{pl, tr};
use super::*;

// Znaczniki w kodzie: początek pętli podzielonej, zwykłej i koniec, stałe do policzenia przed wątkami, początek
// obrotu `while` i początek funkcji.
const PAR: &str = "//#P";
const SEQ: &str = "//#S";
const END: &str = "//#E";
const INIT: &str = "/*#C*/";
// threads.map, którego nie da się podzielić, lambda z pętlą i miejsce na odpowiedź, czy pętle w lambdzie się dzielą.
const NONE: &str = "//#N";
const LAMBDA: &str = "/*#L*/";
const INNER: &str = "/*#I*/";
const TURN: &str = "//#W";
pub(super) const START: &str = "//#R";

// Pętla podzielona, której ciało właśnie powstaje.
pub(super) struct ParCx {
    // Zmienne, o których kawałek musi wiedzieć, czy czytał je przed przypisaniem.
    guess: Vec<String>,
    // Ile lambd było dookoła pętli.
    pub depth: usize,
    // Ciało wychodzi z funkcji.
    pub leaves: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Way {
    // Pętla tylko do niej dopisuje.
    Acc,
    // W każdym obrocie zmienia się o tyle samo.
    Step(i64),
    // Zwykle na początku kawałka jest taka sama jak przed pętlą albo jak po poprzednim obrocie.
    Guess,
    // Zależy od wszystkich wcześniejszych obrotów.
    Chain,
}

// Przypisania zmiennych z otoczenia: nazwa, wyrażenie i czy wykonuje je każdy obrót.
pub(super) fn sets<'e>(ss: &'e [Stmt], top: bool, out: &mut Vec<(&'e str, &'e Expr, bool)>) {
    for s in ss {
        match s {
            Stmt::Set { name, expr, .. } => out.push((name, expr, top)),
            Stmt::If { then, els, .. } => {
                sets(then, false, out);
                sets(els.as_deref().unwrap_or(&[]), false, out);
            }
            Stmt::While { body, .. } | Stmt::For { body, .. } => sets(body, false, out),
            Stmt::Match { arms, .. } => arms.iter().for_each(|a| sets(&a.body, false, out)),
            Stmt::Return { .. } | Stmt::Expr { .. } => {}
        }
    }
}

// Czy w bloku jest druga pętla.
pub(super) fn loops(ss: &[Stmt]) -> bool {
    ss.iter().any(|s| match s {
        Stmt::While { .. } | Stmt::For { .. } => true,
        Stmt::If { then, els, .. } => loops(then) || els.as_deref().is_some_and(loops),
        Stmt::Match { arms, .. } => arms.iter().any(|a| loops(&a.body)),
        _ => false,
    })
}

// Czy blok zawsze zmienia x zależnie od jego wartości, także w pętli w środku, jak `i = i + 1`.
fn moves(ss: &[Stmt], x: &str) -> bool {
    ss.iter().any(|s| match s {
        Stmt::Set { name, expr, .. } => name == x && expr_names(expr).contains(x),
        Stmt::While { body, .. } | Stmt::For { body, .. } => moves(body, x),
        _ => false,
    })
}

// Czy wynik to x z czymś dopisanym na końcu: `x + a + b` albo funkcja, która do niego tylko dopisuje.
fn grows(e: &Expr, x: &str, env: &Env) -> bool {
    extends(e, x, env, &mut HashSet::new())
}
fn extends(e: &Expr, x: &str, env: &Env, seen: &mut HashSet<String>) -> bool {
    match &e.kind {
        ExprKind::Ident(n) => n == x,
        ExprKind::Bin { op: "+", l, .. } => extends(l, x, env, seen),
        ExprKind::Call { name, args } => args.first().is_some_and(|a| a.name.is_none() && extends(&a.value, x, env, seen)) && appends(name, env, seen),
        _ => false,
    }
}
// Czy funkcja używa pierwszego parametru tylko po to, żeby zwrócić go z czymś dopisanym. `seen`: funkcje już
// sprawdzone albo właśnie sprawdzane, bo mogą wołać siebie nawzajem.
fn appends(f: &str, env: &Env, seen: &mut HashSet<String>) -> bool {
    if !seen.insert(f.to_string()) {
        return true;
    }
    let Some((d, body)) = env.fns.get(f).and_then(|i| Some((i.imp?.0, i.body()?))) else { return false };
    let Some(x) = d.params.first().map(|p| p.name.as_str()) else { return false };
    let (mut ends, mut set, mut early) = (vec![], vec![], false);
    returns(body, &mut ends);
    sets(body, false, &mut set);
    each_expr(&mut body.clone(), &mut |e| match &e.kind {
        ExprKind::As { alt: Some(a), .. } => early |= !matches!(**a, Alt::Value(_)),
        ExprKind::Try(_) | ExprKind::Lambda { .. } => early = true,
        _ => {}
    });
    !early && !ends.is_empty() && all_reads(body).iter().filter(|n| *n == x).count() == ends.len() && set.iter().all(|s| s.0 != x) && ends.iter().all(|e| e.is_some_and(|e| extends(e, x, env, seen)))
}
fn returns<'s>(ss: &'s [Stmt], out: &mut Vec<Option<&'s Expr>>) {
    for s in ss {
        match s {
            Stmt::Return { expr, .. } => out.push(expr.as_ref()),
            Stmt::If { then, els, .. } => {
                returns(then, out);
                returns(els.as_deref().unwrap_or(&[]), out);
            }
            Stmt::While { body, .. } | Stmt::For { body, .. } => returns(body, out),
            Stmt::Match { arms, .. } => arms.iter().for_each(|a| returns(&a.body, out)),
            Stmt::Set { .. } | Stmt::Expr { .. } => {}
        }
    }
}
// `x + 1` albo `x - 1`.
fn stride(e: &Expr, x: &str) -> Option<i64> {
    let ExprKind::Bin { op: op @ ("+" | "-"), l, r } = &e.kind else { return None };
    match (&l.kind, &r.kind) {
        (ExprKind::Ident(n), ExprKind::Int(k)) if n == x => Some(if *op == "+" { *k } else { -k }),
        _ => None,
    }
}

fn way(x: &str, rt: &Rt, sets: &[(&str, &Expr, bool)], reads: &[String], env: &Env) -> Way {
    let own: Vec<&(&str, &Expr, bool)> = sets.iter().filter(|s| s.0 == x).collect();
    let once = own.len() == reads.iter().filter(|n| *n == x).count();
    let steps: Vec<Option<i64>> = own.iter().map(|s| stride(s.1, x)).collect();
    match (rt, &steps[..]) {
        (Rt::Int, [Some(k)]) if own[0].2 => return Way::Step(*k),
        (Rt::Int, _) if once && (steps.iter().all(|k| k.is_some_and(|k| k >= 0)) || steps.iter().all(|k| k.is_some_and(|k| k <= 0))) => return Way::Acc,
        (Rt::Str | Rt::Bytes | Rt::List(_), _) if once && own.iter().all(|s| grows(s.1, x, env)) => return Way::Acc,
        _ => {}
    }
    let chain = *rt != Rt::Bool && own.iter().any(|s| expr_names(s.1).contains(x));
    if chain { Way::Chain } else { Way::Guess }
}

// Czy instrukcje wołają funkcję programu albo mają w sobie pętlę. Inaczej obrót jest za krótki, żeby warto
// było pisać pętlę dwa razy.
pub(super) fn heavy(ss: &[Stmt], env: &Env) -> bool {
    ss.iter().any(|s| match s {
        Stmt::While { .. } | Stmt::For { .. } => true,
        Stmt::Set { expr, .. } | Stmt::Expr { expr, .. } => calls(expr, env),
        Stmt::Return { expr, .. } => expr.as_ref().is_some_and(|e| calls(e, env)),
        Stmt::If { cond, then, els, .. } => calls(cond, env) || heavy(then, env) || heavy(els.as_deref().unwrap_or(&[]), env),
        Stmt::Match { subjects, arms, .. } => subjects.iter().any(|e| calls(e, env)) || arms.iter().any(|a| heavy(&a.body, env)),
    })
}
fn calls(e: &Expr, env: &Env) -> bool {
    let mut found = false;
    node_expr(&mut e.clone(), &mut |n| {
        if let Node::Expr(Expr { kind: ExprKind::Call { name, .. }, .. }) = n {
            found |= env.fns.contains_key(name);
        }
    });
    found
}

// Początek obrotu `while`: w wątku pyta, czy przerwać kawałek. Samo pytanie trwa dłużej niż dodanie dwóch liczb,
// więc pętla z licznikiem, bez drugiej pętli i bez wywołań funkcji programu, pyta raz na 64 obroty.
pub(super) struct Turn {
    pub(super) start: String,
    // Warunek pętli po obrotach do następnego pytania. Jest, gdy `start` taką pętlę zapowiada.
    pub(super) leg: Option<String>,
}
impl Turn {
    pub(super) fn none() -> Turn {
        Turn { start: String::new(), leg: None }
    }
    // Linia, która jest tylko w kodzie z pytaniami.
    pub(super) fn line(&self, text: impl Fn(&str) -> String) -> String {
        self.leg.as_ref().map_or(String::new(), |c| format!("{TURN}{}\n", text(c)))
    }
}
// `until`: licznik i koniec z warunku `while licznik < koniec`, gdy koniec się w pętli nie zmienia. Wtedy samo
// pytanie, czy to już 64. obrót, też wychodzi z najkrótszej pętli: liczy ona do końca albo do wielokrotności 64.
pub(super) fn turn(body: &[Stmt], until: Option<(String, String)>, cx: &Cx, env: &Env) -> Turn {
    let mut all = vec![];
    sets(body, true, &mut all);
    let step = |(x, e, top): &(&str, &Expr, bool)| {
        let once = *top && all.iter().filter(|s| s.0 == *x).count() == 1 && matches!(cx.get(x), Some((Rt::Int, _)));
        stride(e, x).filter(|k| once && (1..64).contains(&k.abs())).map(|k| (v(x), k))
    };
    match all.iter().find_map(step).filter(|_| !heavy(body, env)) {
        // Licznik rośnie o k, więc na każde 64 kolejne liczby trafia dokładnie raz w k pierwszych.
        Some((x, k)) => {
            let ask = format!("{TURN}if {x} & 63 < {} {{ par::check_turns({})?; }}\n", k.abs(), 64 / k.abs());
            // Licznik, który maleje, nigdy nie doszedłby do wielokrotności 64 nad sobą, więc pętla nie pytałaby już wcale.
            match until.filter(|(i, _)| *i == x && k > 0) {
                Some((_, end)) => Turn { start: format!("{ask}{TURN}let leg = ({x} | 63).saturating_add(1).min({end});\n"), leg: Some(format!("{x} < leg")) },
                None => Turn { start: ask, leg: None },
            }
        }
        None => Turn { start: format!("{TURN}par::check()?;\n"), leg: None },
    }
}
// Kod z tymi pytaniami albo bez nich.
fn asks(code: &str, on: bool) -> String {
    let line = |l| match str::strip_prefix(l, TURN) {
        Some(ask) => Some(ask).filter(|_| on),
        None => Some(l),
    };
    code.split_inclusive('\n').filter_map(line).collect()
}

// Instrukcje, bez których zostaje to, co wyznacza stan następnego obrotu: `keep` to zmienne stanu bez Acc.
fn skipped(ss: &[Stmt], keep: &[&str]) -> HashSet<usize> {
    fn left<'e>(ss: &'e [Stmt], skip: &HashSet<usize>, reads: &mut HashSet<String>, out: &mut Vec<&'e Stmt>) {
        for s in ss.iter().filter(|s| !skip.contains(&stmt_key(s))) {
            let mut own = own_reads(s);
            // `x = x + …` nie jest potrzebne tylko dlatego, że samo czyta x.
            if let Stmt::Set { name, .. } = s {
                own.remove(name);
            }
            reads.extend(own);
            out.push(s);
            each_block(s, &mut |b| left(b, skip, reads, out));
        }
    }
    let mut skip = HashSet::new();
    loop {
        let (mut reads, mut all) = (HashSet::new(), vec![]);
        left(ss, &skip, &mut reads, &mut all);
        let was = skip.len();
        for s in all {
            let gone = match s {
                Stmt::Set { name, .. } => !keep.contains(&name.as_str()) && !reads.contains(name),
                Stmt::If { .. } | Stmt::For { .. } | Stmt::Match { .. } => {
                    let mut empty = true;
                    each_block(s, &mut |b| empty &= b.iter().all(|s| skip.contains(&stmt_key(s))));
                    empty
                }
                _ => false,
            };
            if gone {
                skip.insert(stmt_key(s));
            }
        }
        if skip.len() == was {
            return skip;
        }
    }
}
// Nazwy, które czytają instrukcje spoza `skip`.
fn left_reads(ss: &[Stmt], skip: &HashSet<usize>, out: &mut HashSet<String>) {
    for s in ss.iter().filter(|s| !skip.contains(&stmt_key(s))) {
        out.extend(own_reads(s));
        each_block(s, &mut |b| left_reads(b, skip, out));
    }
}
// Wywołania funkcji programu `x = f(…)`, których wynik zależy tylko od numeru obrotu: argumenty nie pochodzą
// od zmiennych stanu z `state`. Wątki mogą policzyć je przed pętlą.
fn ahead<'e>(ss: &'e [Stmt], state: &[&str], env: &Env) -> Vec<&'e Stmt> {
    fn walk<'e>(ss: &'e [Stmt], top: bool, bad: &mut HashSet<String>, env: &Env, out: &mut Vec<&'e Stmt>) {
        for s in ss {
            let clean = own_reads(s).is_disjoint(bad);
            match s {
                Stmt::Set { name, is_var, expr, .. } => {
                    if *is_var || !clean {
                        bad.insert(name.clone());
                    } else if matches!(&expr.kind, ExprKind::Call { name: f, .. } if env.fns.contains_key(f)) && top {
                        out.push(s);
                    }
                }
                Stmt::For { .. } => bad.extend(binders(std::slice::from_ref(s))),
                Stmt::Match { .. } if !clean => bad.extend(binders(std::slice::from_ref(s))),
                _ => {}
            }
            let inner = top && !matches!(s, Stmt::For { .. } | Stmt::While { .. });
            each_block(s, &mut |b| walk(b, inner, bad, env, out));
        }
    }
    let mut bad: HashSet<String> = state.iter().map(|n| n.to_string()).collect();
    loop {
        let (was, mut out) = (bad.len(), vec![]);
        walk(ss, true, &mut bad, env, &mut out);
        if bad.len() == was {
            out.retain(|s| matches!(s, Stmt::Set { name, .. } if !bad.contains(name)));
            return out;
        }
    }
}
fn each_block<'e>(s: &'e Stmt, f: &mut dyn FnMut(&'e [Stmt])) {
    match s {
        Stmt::If { then, els, .. } => {
            f(then);
            f(els.as_deref().unwrap_or(&[]));
        }
        Stmt::While { body, .. } | Stmt::For { body, .. } => f(body),
        Stmt::Match { arms, .. } => arms.iter().for_each(|a| f(&a.body)),
        _ => {}
    }
}
// Nazwy, które instrukcja czyta sama, bez instrukcji w środku.
fn own_reads(s: &Stmt) -> HashSet<String> {
    match s {
        Stmt::Set { expr, .. } | Stmt::Expr { expr, .. } | Stmt::Return { expr: Some(expr), .. } => expr_names(expr),
        Stmt::Return { expr: None, .. } => HashSet::new(),
        // Krótkie pętle bywają jednym wywołaniem (copy_loop, skip_loop).
        Stmt::While { cond, body, .. } if body.len() <= 2 => expr_names(cond).into_iter().chain(all_reads(body)).collect(),
        Stmt::If { cond, .. } | Stmt::While { cond, .. } => expr_names(cond),
        Stmt::For { iter, .. } => expr_names(iter),
        Stmt::Match { subjects, .. } => subjects.iter().flat_map(expr_names).collect(),
    }
}

pub(super) fn end(out: &mut String) {
    writeln!(out, "{END}").unwrap();
}

// Odczyty zmiennych w bloku, każdy osobno.
fn all_reads(ss: &[Stmt]) -> Vec<String> {
    let mut out = vec![];
    each_expr(&mut ss.to_vec(), &mut |e| {
        if let ExprKind::Ident(n) = &e.kind {
            out.push(n.clone());
        }
    });
    out
}
// Zmienne, które ustawiają bloki `or` i lambdy w wyrażeniach.
fn hidden_sets(ss: &[Stmt]) -> HashSet<String> {
    let mut out = HashSet::new();
    each_expr(&mut ss.to_vec(), &mut |e| match &e.kind {
        ExprKind::As { alt: Some(a), .. } => {
            if let Alt::Block(b) = &**a {
                assigned(b, &mut out);
            }
        }
        ExprKind::Lambda { body: LambdaBody::Block(b), .. } => assigned(b, &mut out),
        _ => {}
    });
    out
}

impl Gen<'_> {
    // Przed instrukcją w podzielonej pętli: zmienne, które czyta, a kawałek jeszcze ich nie ustawił.
    pub(super) fn par_before(&self, s: &Stmt, cx: &Cx, out: &mut String, pad: &str) {
        let Some(p) = cx.par.as_ref().filter(|p| p.depth == cx.caps.len() && !p.guess.is_empty()) else { return };
        let reads = own_reads(s);
        for n in p.guess.iter().filter(|n| reads.contains(*n)) {
            writeln!(out, "{pad}u{0} |= !w{0};", v(n)).unwrap();
        }
    }
    pub(super) fn par_after(&self, s: &Stmt, cx: &Cx, out: &mut String, pad: &str) {
        let Some(p) = cx.par.as_ref().filter(|p| p.depth == cx.caps.len() && !p.guess.is_empty()) else { return };
        let mut set = HashSet::new();
        match s {
            Stmt::Set { name, .. } => drop(set.insert(name.clone())),
            Stmt::While { body, .. } if body.len() <= 2 => {
                // Pętla mogła nie zrobić ani jednego obrotu, więc liczą się tylko zmienne, które już czytała.
                assigned(body, &mut set);
                let reads = own_reads(s);
                set.retain(|n| reads.contains(n));
            }
            _ => {}
        }
        for n in p.guess.iter().filter(|n| set.contains(*n)) {
            writeln!(out, "{pad}w{} = true;", v(n)).unwrap();
        }
    }

    // Pętla podzielona: jej kod, a po nim powinna być ta sama pętla zwykła i `end`.
    pub(super) fn par_loop(&mut self, s: &Stmt, cx: &mut Cx, out: &mut String, ind: usize) -> bool {
        if !self.par || self.mut_on || cx.par.is_some() || matches!(cx.ret, Ret::Test | Ret::TestThrow) {
            return false;
        }
        let was = cx.par.take();
        let caps = cx.caps.len();
        let code = self.split_loop(s, cx, ind);
        cx.par = was;
        debug_assert!(caps == cx.caps.len());
        match code {
            Some(c) => {
                out.push_str(&c);
                writeln!(out, "{SEQ}").unwrap();
                true
            }
            None => false,
        }
    }
    // Liczba albo rekord z samych liczb.
    fn numbers(&self, t: &Rt) -> bool {
        match t {
            Rt::Int | Rt::Float => true,
            Rt::Rec(n) => self.recs.get(n).is_some_and(|fs| fs.iter().all(|f| matches!(f.2, Rt::Int | Rt::Float))),
            _ => false,
        }
    }
    fn split_loop(&mut self, s: &Stmt, cx: &mut Cx, ind: usize) -> Option<String> {
        let (body, turns) = match s {
            Stmt::For { iter, body, .. } => (body, expr_names(iter)),
            Stmt::While { cond, body, .. } => (body, expr_names(cond)),
            _ => return None,
        };
        if !heavy(body, self.env) {
            return None;
        }
        // Zmienne stanu.
        let mut list = vec![];
        sets(body, true, &mut list);
        let reads = all_reads(body);
        let local = bound_here(body);
        let mut names: Vec<&str> = list.iter().map(|s| s.0).filter(|n| cx.has(n)).collect();
        names.sort();
        names.dedup();
        if hidden_sets(body).iter().any(|n| cx.has(n)) {
            return None;
        }
        if names.is_empty() || names.len() > 8 || names.iter().any(|n| local.contains(*n)) {
            return None;
        }
        let mut state = vec![];
        for n in names {
            let (rt, key) = cx.get(n)?;
            if key == REF || rt.dynamic() || rt.unknown() {
                return None;
            }
            state.push((n, way(n, &rt, &list, &reads, self.env), rt));
        }
        // Liczba obrotów.
        let mut code = String::new();
        let pad = "    ".repeat(ind);
        let (n, xs, item) = match s {
            Stmt::For { iter, .. } => {
                if iter.lines_call().is_some() || state.iter().any(|x| turns.contains(x.0)) {
                    return None;
                }
                let (it, irt) = self.ex(iter, cx);
                let Rt::List(item) = &irt else { return None };
                if item.dynamic() || it.starts_with("chars_(") {
                    return None;
                }
                let xs = cx.tmp();
                writeln!(code, "{pad}    let {xs} = {};", by_ref(&it)).unwrap();
                (format!("{xs}.len()"), xs, Some((**item).clone()))
            }
            Stmt::While { cond, .. } => {
                let ExprKind::Bin { op: "<", l, r } = &cond.kind else { return None };
                let ExprKind::Ident(i) = &l.kind else { return None };
                let not: Vec<String> = state.iter().map(|x| x.0.to_string()).collect();
                if !state.iter().any(|x| x.0 == i && x.1 == Way::Step(1)) || !steady(r, &not.iter().collect::<Vec<_>>(), self.env) {
                    return None;
                }
                let (end, et) = self.ex(r, cx);
                if et != Rt::Int {
                    return None;
                }
                cx.used(i);
                let n = cx.tmp();
                writeln!(code, "{pad}    let {n} = i64::saturating_sub({end}, {}).max(0) as usize;", v(i)).unwrap();
                (n.clone(), n, None)
            }
            _ => return None,
        };
        // Stan, który zależy od wszystkich poprzednich obrotów, można policzyć wcześniej, gdy droga praca
        // służy tylko do dopisywania.
        let chain = state.iter().any(|x| x.1 == Way::Chain);
        let keep: Vec<&str> = state.iter().filter(|x| x.1 != Way::Acc).map(|x| x.0).collect();
        let skip = if chain { skipped(body, &keep) } else { HashSet::new() };
        let mut link = false;
        let lite = chain && has_heavy(body, &skip, self.env);
        if chain && !lite {
            let always = |x: &str| list.iter().any(|s| s.0 == x && s.2 && expr_names(s.1).contains(x));
            // Numer, którego pętla nigdzie nie zeruje, więc nie da się go zgadnąć przed obrotem.
            let cursor = |x: &str| moves(body, x) && list.iter().filter(|s| s.0 == x).all(|s| expr_names(s.1).contains(x));
            if state.iter().any(|x| x.1 == Way::Chain && matches!(x.2, Rt::Int | Rt::Float) && cursor(x.0)) {
                return None;
            }
            for x in state.iter().filter(|x| x.1 == Way::Chain && always(x.0)) {
                // Liczby prawie nigdy nie wracają do wartości początkowych, a to, co tylko rośnie, nigdy.
                let longer = || list.iter().filter(|s| s.0 == x.0).all(|s| grows(s.1, x.0, self.env));
                if self.numbers(&x.2) || longer() {
                    return None;
                }
                link = true;
            }
        }
        let (mut init, mut pats, mut done, mut back, mut guess) = (vec![], vec![], vec![], vec![], vec![]);
        for (name, way, rt) in &state {
            let n = v(name);
            let (a, b, c, d) = match way {
                Way::Acc => (format!("par::Acc({n})"), format!("par::Acc(mut {n})"), format!("par::Acc({n})"), format!("par::Acc({n})")),
                Way::Step(k) => (
                    format!("par::Step({n}, {k})"),
                    format!("par::Step(mut {n}, _)"),
                    format!("par::Step({n}, {k})"),
                    format!("par::Step({n}, _)"),
                ),
                _ if lite && matches!(rt, Rt::Str | Rt::List(_)) && list.iter().filter(|s| s.0 == *name).all(|s| grows(s.1, name, self.env)) => {
                    (format!("par::Tail({n})"), format!("par::Tail(mut {n})"), format!("par::Tail({n})"), format!("par::Tail({n})"))
                }
                _ if lite => {
                    (format!("par::Exact({n})"), format!("par::Exact(mut {n})"), format!("par::Exact({n})"), format!("par::Exact({n})"))
                }
                _ if link => {
                    (format!("par::Link({n})"), format!("par::Link(mut {n})"), format!("par::Link({n})"), format!("par::Link({n})"))
                }
                _ => {
                    guess.push(n.clone());
                    let g = format!("par::Guess {{ x: {n}, set: w{n}, used: u{n} }}");
                    (
                        format!("par::Guess::new({n})"),
                        format!("par::Guess {{ x: mut {n}, set: mut w{n}, used: mut u{n} }}"),
                        g,
                        format!("par::Guess {{ x: {n}, .. }}"),
                    )
                }
            };
            init.push(a);
            pats.push(b);
            done.push(c);
            back.push(d);
        }
        let tuple = |xs: &[String]| format!("({},)", xs.join(", "));
        let guessed: Vec<String> =
            if lite || link { vec![] } else { state.iter().filter(|x| matches!(x.1, Way::Guess | Way::Chain)).map(|x| x.0.to_string()).collect() };
        // Typy, które widzą wątki: zmiennych stanu i zmiennych z otoczenia.
        let mut types: Vec<String> = state.iter().map(|x| x.2.rs()).collect();
        types.extend(item.iter().map(|t| t.rs()));
        for n in reads.iter().chain(&turns) {
            if let Some((rt, _)) = cx.get(n).filter(|_| !local.contains(n)) {
                if rt.dynamic() {
                    return None;
                }
                types.push(rt.rs());
            }
        }
        let compared = |x: &(&str, Way, Rt)| if link { !matches!(x.1, Way::Acc | Way::Step(_)) } else { guessed.iter().any(|g| g == x.0) };
        let same: Vec<String> = state.iter().filter(|x| compared(x)).map(|x| x.2.rs()).collect();
        if lite {
            let state: Vec<&str> = state.iter().filter(|x| !matches!(x.1, Way::Step(_))).map(|x| x.0).collect();
            for s in ahead(body, &state, self.env).into_iter().filter(|s| !skip.contains(&stmt_key(s))) {
                let t = cx.tmp();
                writeln!(code, "{pad}    let {t} = par::Memo::new();").unwrap();
                self.memo.insert(stmt_key(s), t);
            }
        }
        let which = if lite { "each_after" } else if link { "each_link" } else { "each" };
        let mut memos: Vec<String> = self.memo.values().map(|m| format!("&{m}")).collect();
        memos.sort();
        let full = self.turns_code(s, &xs, item.as_ref(), body, guessed, cx, ind + 2);
        let Some(full) = full else {
            self.memo.clear();
            return None;
        };
        let tail = format!("{pad}        Ok({})\n{pad}    }}", tuple(&done));
        // Listy, do których pętla po liście tekstów tylko dopisuje: jej elementy trafiają tam zwykle po kolei.
        let near: Vec<String> = if which == "each" && item == Some(Rt::Str) {
            state.iter().filter(|x| x.1 == Way::Acc && x.2.strs()).map(|x| v(x.0)).collect()
        } else {
            vec![]
        };
        let first: String = near.iter().map(|n| format!("{pad}        {n} = near({n}, {xs}, lo, hi);\n")).collect();
        let after: String = near.iter().map(|n| format!("{pad}    {n} = kept({n});\n")).collect();
        let head = format!("|lo: usize, hi: usize, {}| {{\n", tuple(&pats));
        let mut second = String::new();
        if lite {
            let old = std::mem::replace(&mut self.skip, skip);
            // Zmienna stanu, której nikt tu nie czyta, liczy się dopiero po ostatnim obrocie.
            let mut read = HashSet::new();
            left_reads(body, &self.skip, &mut read);
            self.last = body
                .iter()
                .filter(|s| matches!(s, Stmt::Set { name, .. } if keep.contains(&name.as_str()) && !read.contains(name)))
                .filter(|s| matches!(s, Stmt::Set { name, .. } if list.iter().filter(|x| x.0 == name).count() == 1))
                .map(|s| stmt_key(s))
                .collect();
            // Element listy z otoczenia wystarczy czytać: ta lista nie zmienia się w pętli.
            let lets = self.ref_lets.clone();
            let outer = |n: &str| cx.has(n) && !local.contains(n) && !list.iter().any(|x| x.0 == n);
            self.ref_lets.extend(body.iter().filter(|s| {
                let Stmt::Set { name, expr: Expr { kind: ExprKind::Call { name: f, args }, .. }, .. } = s else { return false };
                let [xs, _] = &args[..] else { return false };
                let once = list.iter().filter(|x| x.0 == name).count() == 1;
                f == "at" && once && !cx.has(name) && matches!(&xs.value.kind, ExprKind::Ident(n) if outer(n))
            }).map(|s| stmt_key(s)));
            let code = self.turns_code(s, &xs, item.as_ref(), body, vec![], cx, ind + 2);
            self.skip = old;
            self.last.clear();
            self.ref_lets = lets;
            self.memo.clear();
            second = format!(", {head}{}{tail}, &[{}]", code?, memos.join(", "));
        }
        for (n, _, _) in &state {
            cx.used(n);
        }
        Some(format!(
            "{PAR} {} ; {}\n{pad}{{\n{code}{pad}    {} = par::{which}({n}, {}, || {{ {INIT} }}, {head}{first}{full}{tail}{second})?;\n{after}{pad}}}\n",
            types.join(" "),
            same.join(" "),
            tuple(&back),
            tuple(&init),
        ))
    }

    // threads.map(lista, lambda). Lambda z Http czeka na serwer, więc jej elementy to zadania w jednym wątku
    // (threads_http). Lambda, która tylko liczy, pracuje w kilku wątkach, jeśli wolno (SAFE). Inne liczą się po
    // kolei, jak w zwykłym map.
    pub(super) fn threads_map(&mut self, list: &Expr, f: &Arg, line: usize, cx: &mut Cx) -> (String, Rt) {
        let one = std::slice::from_ref(f);
        let ExprKind::Lambda { param, body } = &f.value.kind else { return self.method(list, "map", &[], one, line, cx) };
        let tmp = cx.tmp;
        let (o, ot) = self.ex(list, cx);
        let el = match &ot {
            Rt::List(t) if !t.dynamic() && **t != Rt::Never => (**t).clone(),
            t => {
                let empty = matches!(t, Rt::List(t) if **t == Rt::Never);
                cx.tmp = tmp;
                let (code, r) = self.method(list, "map", &[], one, line, cx);
                return (if empty { code } else { self.in_turn(code, line, cx) }, r);
            }
        };
        let mut names: Vec<String> = expr_names(&f.value).into_iter().filter(|n| n != param).collect();
        names.sort();
        let outer: Vec<Rt> = names.iter().filter_map(|n| cx.get(n)).map(|x| x.0).collect();
        let (xs, g) = (cx.tmp(), cx.tmp());
        let item = if ot.strs() { format!("{xs}.get(i)") } else { format!("{xs}[i].clone()") };
        let (code, r) = if outer.iter().any(|t| matches!(t, Rt::Cap(_))) {
            let (pre, clo, r) = self.lambda_t(param, body, &el, None, false, false, cx);
            (format!("let {g} = {{ {pre}{clo} }}; threads_http({xs}.len(), |i| {g}({item}))?"), r)
        } else {
            let (pre, clo, r) = self.lambda_t(param, body, &el, None, false, false, cx);
            let own = format!("let {g} = {{ {pre}{clo} }};");
            let all = if ot.strs() { "smap" } else { "lmap" };
            if outer.iter().any(|t| t.dynamic()) {
                (self.in_turn(format!("{own} {all}({xs}, {g})?"), line, cx), r)
            } else if !self.maps || self.mut_on || matches!(cx.ret, Ret::Test | Ret::TestThrow) {
                (format!("{own} {all}({xs}, {g})?"), r)
            } else {
                let types: Vec<String> = outer.iter().chain([&el, &r]).map(|t| t.rs()).collect();
                let head = format!("{PAR} {};;{}:{line}", types.join(" "), cx.file);
                // Pętle wprost w lambdzie są w dwóch wersjach: podzielone dla wątku programu, a zwykłe dla innych.
                let code = if self.par && matches!(body, LambdaBody::Block(b) if loops(b)) {
                    let w = cx.tmp();
                    cx.par = Some(ParCx { guess: vec![], depth: cx.caps.len(), leaves: false });
                    let (pre, clo, _) = self.lambda_t(param, body, &el, Some(&r), false, false, cx);
                    cx.par = None;
                    let par = format!("let {w} = {{ {pre}{clo} }}; {INIT} par::map({xs}.len(), {INNER}, |i| {g}({item}), |i| {w}({item}))?");
                    format!("{LAMBDA}{own}\n{head}\n {par}\n{SEQ}\n {all}({xs}, {g})?\n{END}\n ")
                } else {
                    let par = format!("{own} {INIT} par::map({xs}.len(), {INNER}, |i| {g}({item}), |i| {g}({item}))?");
                    format!("\n{head}\n {par}\n{SEQ}\n {own} {all}({xs}, {g})?\n{END}\n ")
                };
                (code, r)
            }
        };
        let code = format!("{{ let {xs} = {o}; {code} }}");
        (if r == Rt::Str { format!("Strs::L({code})") } else { code }, Rt::List(Box::new(r)))
    }

    // threads.map na wartościach, których typ jest znany dopiero w czasie działania: zawsze po kolei.
    fn in_turn(&self, code: String, line: usize, cx: &Cx) -> String {
        if !self.maps || self.mut_on || matches!(cx.ret, Ret::Test | Ret::TestThrow) { code } else { format!("{{\n{NONE} {}:{line}\n {code} }}", cx.file) }
    }

    // Obroty od lo do hi.
    #[allow(clippy::too_many_arguments)]
    fn turns_code(&mut self, s: &Stmt, xs: &str, item: Option<&Rt>, body: &[Stmt], guess: Vec<String>, cx: &mut Cx, ind: usize) -> Option<String> {
        let pad = "    ".repeat(ind);
        let mut out = String::new();
        cx.par = Some(ParCx { guess, depth: cx.caps.len(), leaves: false });
        match (s, item) {
            (Stmt::For { var, .. }, Some(rt)) => {
                let t = cx.tmp();
                if *rt == Rt::Str {
                    writeln!(out, "{pad}for (it, {t}) in (lo..hi).map(|i| (i, {xs}.get(i))) {{").unwrap();
                } else {
                    writeln!(out, "{pad}for (it, {t}) in (lo..hi).zip({xs}[lo..hi].iter()) {{").unwrap();
                }
                self.for_body(s, var, &t, rt, *rt == Rt::Str, body, cx, &mut out, ind);
            }
            _ => {
                writeln!(out, "{pad}for it in lo..hi {{").unwrap();
                self.block(body, cx, &mut out, ind + 1);
            }
        }
        writeln!(out, "{pad}}}").unwrap();
        let p = cx.par.take()?;
        (!p.leaves).then_some(out)
    }
}

// Czy wśród pominiętych instrukcji jest wywołanie funkcji programu albo pętla.
fn has_heavy(ss: &[Stmt], skip: &HashSet<usize>, env: &Env) -> bool {
    ss.iter().any(|s| {
        if skip.contains(&stmt_key(s)) {
            return heavy(std::slice::from_ref(s), env);
        }
        let mut found = false;
        each_block(s, &mut |b| found |= has_heavy(b, skip, env));
        found
    })
}

// Nazwy, które w bloku zasłaniają zmienne z otoczenia: `var`, element `for` i wartość gałęzi `match`.
fn bound_here(ss: &[Stmt]) -> HashSet<String> {
    fn vars(ss: &[Stmt], out: &mut HashSet<String>) {
        for s in ss {
            if let Stmt::Set { name, is_var: true, .. } = s {
                out.insert(name.clone());
            }
            each_block(s, &mut |b| vars(b, out));
        }
    }
    let mut out = binders(ss);
    vars(ss, &mut out);
    out
}

// ---------- wybór ----------

// Nazwy z runtime i z Rusta, których wolno używać naraz w kilku wątkach: działają tylko na swoich argumentach
// i na pamięci swojego wątku. Każda inna nazwa zostawia pętlę zwykłą. Metody mają z przodu kropkę.
const SAFE: &str = "
    let mut pub fn const static if else for in while loop match return struct enum as move ref true false break continue _ e_
    i64 f64 bool usize u8 str Str Strs Rc Vec String Result Ok Err Ctl Type Option Some None Default default Fn Table
    std mem take replace new lit from inline always never cold allow matches unreachable x e l r a b c n lo hi it i o t cmp
    key_of ord_of max min saturating_sub saturating_add
    par each each_after each_link map check fail Memo Acc Step Exact Tail Guess Link set used
    .clone .len .is_empty .iter .get .map .zip .all .any .key .ord .as_str .eqv .eq .starts_with .ends_with .max .min .saturating_sub
    .x .set .used .add .list .text .peek .abs .step .piece .chunks_exact .remainder eight
    iadd isub imul idiv irem imin imax fsqrt ffloor fadd fsub fmul fdiv fmin fmax radd rsub rmul rdiv
    scat sadd scut sapp srange sone spush sext near kept lmap lmap_same lpush lext lset sset bset lcat lrev lfilter sfilter smap slen sat sat_is sat_eq at_ at_ref at_add at_add3 step_on steps_ok not_neg run_copy run_fill run_fill_bytes lset_in bset_in view view_mut
    chars_ char_ each_ pieces_ holes_ starts_ split_ join_ trim_ trimmed lower_ upper_ swap_ remove_ drop_prefix_ pad_ parse_ ints_ float_ matches_ Konst Regex only_digits str_contains has_byte shas lhas
    byte_at byte_add byte_add3 bytes_ to_bytes_ i_bit_and i_bit_or i_bit_xor i_shift_left i_shift_right slice_ slice_text add_part add_text text_ text_json float_text
    skip_ skip_ascii skip_bytes seek table find_text TABLE ASCII text of vec clone sbuf sdone push_int int_str L E S A P
";

struct Item<'t> {
    words: HashSet<&'t str>,
    body: HashSet<&'t str>,
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b >= 128
}

// Nazwy z kodu, bez napisów, komentarzy i tego, co stoi w `par::fail(…)`: ten kod nie działa w wątkach.
fn code_words(code: &str) -> HashSet<&str> {
    let (b, mut i, mut out) = (code.as_bytes(), 0, HashSet::new());
    let text = |mut i: usize| {
        while b[i] != b'"' {
            i += 1 + (b[i] == b'\\') as usize;
        }
        i + 1
    };
    let mut skip = 0;
    while i < b.len() {
        match b[i] {
            b'"' => i = text(i + 1),
            b'\'' if b.get(i + 1) == Some(&b'\\') => i += 2 + b[i + 3..].iter().position(|x| *x == b'\'').unwrap_or(0) + 2,
            b'\'' if b.get(i + 2) == Some(&b'\'') => i += 3,
            b'/' if b.get(i + 1) == Some(&b'/') => i += b[i..].iter().position(|x| *x == b'\n').unwrap_or(b.len() - i),
            b'/' if b.get(i + 1) == Some(&b'*') => i += code[i..].find("*/").map_or(b.len() - i, |n| n + 2),
            b'(' if skip > 0 => (skip, i) = (skip + 1, i + 1),
            b')' if skip > 0 => {
                skip -= 1;
                // Nawias samego `par::fail(`.
                skip -= (skip == 1) as usize;
                i += 1;
            }
            x if x.is_ascii_digit() => {
                while i < b.len() && (is_word(b[i]) || (b[i] == b'.' && b.get(i + 1).is_some_and(|x| x.is_ascii_digit()))) {
                    i += 1;
                }
            }
            x if is_word(x) => {
                let from = i;
                while i < b.len() && is_word(b[i]) {
                    i += 1;
                }
                let dot = from > 0 && b[from - 1] == b'.' && !(from > 1 && b[from - 2] == b'.');
                // `f_x: …` to pole rekordu, a nie funkcja.
                let field = code[from..].starts_with("f_") && b.get(i) == Some(&b':') && b.get(i + 1) != Some(&b':');
                if skip == 0 && !field {
                    out.insert(&code[from - dot as usize..i]);
                    if &code[from..i] == "fail" && code[..from].ends_with("par::") {
                        skip = 1;
                    }
                }
            }
            _ => i += 1,
        }
    }
    out
}

// Kod bez podzielonych pętli.
fn plain(code: &str) -> String {
    let (mut out, mut par) = (String::new(), false);
    for l in code.split_inclusive('\n') {
        if l.starts_with(PAR) {
            par = true;
        } else if l.starts_with(SEQ) {
            par = false;
        } else if !par && !l.starts_with(END) && !l.starts_with(NONE) {
            out.push_str(l);
        }
    }
    out
}

// Znacznik podzielonej pętli rozłożony na części.
struct Mark<'t> {
    types: &'t str,
    same: &'t str,
    // Plik i linia threads.map.
    place: Option<&'t str>,
    // Pętla podzielona i kod za znacznikiem zwykłej.
    body: &'t str,
    seq: &'t str,
}
fn mark(code: &str) -> Mark<'_> {
    let s = code.find(SEQ).unwrap();
    let (head, body) = code[..s].split_once('\n').unwrap();
    let mut parts = head[PAR.len()..].splitn(3, ';');
    let mut part = || parts.next();
    Mark { types: part().unwrap(), same: part().unwrap(), place: part(), body, seq: code[s..].split_once('\n').unwrap().1 }
}
impl Mark<'_> {
    fn choose(&self, g: &Graph) -> Result<HashSet<String>, Vec<String>> {
        let mut words = code_words(self.body);
        words.extend(code_words(self.types));
        choose(g, &words, &code_words(self.same))
    }
}

// Definicja zaczyna się na początku wiersza: `pub fn f_x(`, `struct S_X {`.
fn defined(line: &str) -> Option<&str> {
    let l = line.strip_prefix("pub ").unwrap_or(line);
    let l = ["fn ", "static ", "struct ", "enum "].iter().find_map(|k| l.strip_prefix(k))?;
    Some(&l[..l.bytes().position(|b| !is_word(b)).unwrap_or(l.len())])
}
fn own_name(w: &str) -> bool {
    ["f_", "k_", "q_", "r_", "C_", "S_", "U_", "F_"].iter().any(|p| w.starts_with(p))
}
fn local_name(w: &str) -> bool {
    let digits = |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit());
    ["v_", "A_", ".f_", "uv_", "wv_", ".A_"].iter().any(|p| w.starts_with(p)) || w.strip_prefix(['t', 'c']).is_some_and(digits)
}

struct Graph<'t> {
    items: HashMap<&'t str, Item<'t>>,
    safe: HashSet<&'t str>,
}
impl<'t> Graph<'t> {
    // Definicje, do których dochodzi kod z tymi nazwami, albo nazwa, której wątkom nie wolno używać.
    fn reach(&self, words: HashSet<&'t str>) -> Result<HashSet<&'t str>, Vec<String>> {
        let mut bad: Vec<String> = vec![];
        let (mut seen, mut todo) = (HashSet::new(), words.into_iter().collect::<Vec<_>>());
        while let Some(w) = todo.pop() {
            if self.safe.contains(w) || local_name(w) || seen.contains(w) {
                continue;
            }
            match self.items.get(w) {
                Some(x) if own_name(w) => {
                    seen.insert(w);
                    todo.extend(x.words.iter().copied());
                }
                _ => {
                    seen.insert(w);
                    bad.push(w.to_string());
                }
            }
        }
        if bad.is_empty() { Ok(seen) } else { Err(bad) }
    }
    // Funkcje, do których dochodzi kod z tymi nazwami, i to, czego każda używa.
    fn users<'g>(&'g self, words: &HashSet<&'g str>) -> Vec<(&'g str, &'g HashSet<&'t str>)> {
        let (mut out, mut seen) = (vec![], HashSet::new());
        let mut todo: Vec<&str> = words.iter().copied().collect();
        while let Some(w) = todo.pop() {
            let Some((k, x)) = self.items.get_key_value(w) else { continue };
            if seen.insert(k) {
                out.push((*k, &x.words));
                todo.extend(x.words.iter().copied());
            }
        }
        out
    }
}

// Nazwa z runtime jako to, co widać w kodzie w Sowie. None: tej nazwy nie ma jak pokazać.
fn told(w: &str) -> Option<&str> {
    let name = w.strip_prefix("b_").or(w.strip_prefix("i_")).unwrap_or(w).trim_end_matches('_');
    Some(match name {
        "lsort" | "lsort_v" | "lsort_same" | "ssort" => "sort_by",
        "fround" => "round",
        "byte_at" | "byte_add" | "bytes" | "to_bytes" | "slice" | "add_part" | "add_text" => "Bytes",
        "slice_text" | "text" => "to_text",
        "text_json" => "to_json",
        "empty_map" | "put" | "get" | "drop_key" | "has_key" | "keys" | "values" => "Map",
        _ if name.starts_with("map_") => "Map",
        // Te działają w wątkach, gdy typ jest znany.
        "len" | "at" | "replace_at" | "to_string" | "join" | "contains" | "abs" | "min" | "max" | "floor" | "to_float" => return None,
        _ => crate::env::BUILTIN_FNS.iter().find(|x| x.0 == name)?.0,
    })
}
// Funkcja programu, z której powstała funkcja f_… w Ruście.
fn sowa_name<'e>(env: &'e Env, f: &str) -> Option<&'e str> {
    let f = f.strip_prefix("f_")?;
    env.fns.keys().find(|n| f == ident(n)).map(|n| n.as_str())
}
// Dlaczego threads.map albo pętla nie może pracować w wątkach.
fn reason(env: &Env, g: &Graph, words: &HashSet<&str>, bad: &[String]) -> String {
    if bad.iter().any(|w| w == FLOATS) {
        return tr("a variable with Float passes from turn to turn", "zmienna z Float przechodzi z obrotu do obrotu").into();
    }
    let users = g.users(words);
    let mut all: Vec<String> = vec![];
    for w in bad {
        let Some(name) = told(w) else { continue };
        let mut fns: Vec<&str> = users
            .iter()
            .filter(|(_, uses)| uses.contains(w.as_str()))
            .filter_map(|(f, _)| sowa_name(env, f))
            .collect();
        fns.sort();
        let at = if words.contains(w.as_str()) { None } else { fns.first() };
        all.push(at.map_or(name.to_string(), |f| t!("{name} (in function {f})", "{name} (w funkcji {f})")));
    }
    all.sort();
    all.dedup();
    if all.is_empty() { unknown().into() } else { t!("these do not work in threads yet: {}", "w wątkach nie działa jeszcze: {}", all.join(", ")) }
}
// Powód z `choose`, który nie jest nazwą z runtime.
const FLOATS: &str = "Float";
fn unknown() -> &'static str {
    tr("the type of a value is known only at run time", "typ wartości jest znany dopiero w czasie działania")
}

// Wybiera pętle i usuwa znaczniki. `root` to kod z definicjami rekordów i unii. Ostrzega o każdym threads.map,
// który będzie liczył po kolei: program o wątki poprosił, a z wyniku nie widać, że ich nie ma.
pub(super) fn settle(env: &Env, root: &str, units: &mut [(String, String)]) {
    let show = std::env::var_os("SOWA_PAR").is_some();
    let flat: Vec<String> = units.iter().map(|(_, c)| plain(c)).collect();
    let safe: HashSet<&str> = SAFE.split_whitespace().collect();
    let mut items: HashMap<&str, Item> = HashMap::new();
    for code in flat.iter().map(|x| x.as_str()).chain([root]) {
        let mut at: Vec<(usize, &str)> = vec![];
        let mut pos = 0;
        for l in code.split_inclusive('\n') {
            match defined(l) {
                Some(n) if own_name(n) => at.push((pos, n)),
                // Każdy inny wiersz od początku kolumny kończy poprzednią definicję.
                _ if !l.starts_with([' ', '}', '\n', '/']) => at.push((pos, "")),
                _ => {}
            }
            pos += l.len();
        }
        for (k, (from, n)) in at.iter().enumerate() {
            if !n.is_empty() {
                let end = at.get(k + 1).map_or(code.len(), |x| x.0);
                // Stałą liczy wątek programu przed pętlą, a wątki tylko ją czytają: liczy się jej typ.
                let text = &code[*from..end];
                let text = if n.starts_with("C_") { text.split(" = ").next().unwrap().trim_start_matches("pub static") } else { text };
                // Bez nagłówka, w którym każda funkcja ma swoją nazwę.
                let body = text.split_once('\n').map_or("", |x| x.1);
                items.insert(n, Item { words: code_words(text), body: code_words(body) });
            }
        }
    }
    let graph = Graph { items, safe };
    // Funkcje, w których jest pętla podzielona.
    let mut split: HashSet<String> = HashSet::new();
    if units.iter().any(|(_, c)| c.contains(INNER)) {
        for (name, code) in units.iter() {
            let mut marks = code.match_indices(PAR).map(|(p, _)| mark(&code[p..]));
            if marks.any(|m| m.place.is_none() && m.choose(&graph).is_ok()) {
                split.insert(name.clone());
            }
        }
    }
    let mut turns: Vec<(String, String)> = vec![];
    // Funkcje, do których dochodzą wątki.
    let mut shared: HashSet<String> = HashSet::new();
    for (name, code) in units.iter_mut() {
        for l in code.lines().filter_map(|l| l.strip_prefix(NONE)) {
            turns.push((l.trim().into(), unknown().into()));
        }
        if !code.contains(PAR) {
            continue;
        }
        let mut out = String::new();
        let mut rest = code.as_str();
        let func = sowa_name(env, name).unwrap_or(name);
        while let Some(p) = rest.find(PAR) {
            out.push_str(&rest[..p]);
            let m = mark(&rest[p..]);
            match m.choose(&graph) {
                Ok(seen) => {
                    let mut consts: Vec<String> = seen.iter().filter(|n| n.starts_with("C_")).map(|n| format!("{n}.get();")).collect();
                    consts.sort();
                    let direct = out.find(LAMBDA).is_some_and(|i| out[i..].contains("par::each"));
                    let inner = direct || seen.iter().any(|n| split.contains(n));
                    shared.extend(seen);
                    let body = m.body.replace(INIT, &consts.join(" ")).replace(INNER, if inner { "true" } else { "false" });
                    out.push_str(&asks(&body, true));
                    if show {
                        eprintln!("{}", t!("{func}: parallel loop", "{func}: pętla równoległa"));
                    }
                    rest = after(m.seq);
                }
                // W zwykłej pętli mogą być następne podzielone.
                Err(bad) => {
                    let mut words = code_words(m.body);
                    words.extend(code_words(m.types));
                    let why = reason(env, &graph, &words, &bad);
                    if show {
                        eprintln!("{}", t!("{func}: plain loop, because {why}", "{func}: pętla zwykła, bo {why}"));
                    }
                    if let Some(place) = m.place {
                        turns.push((place.into(), why));
                    }
                    rest = m.seq;
                }
            }
            if m.place.is_some() {
                out = out.replace(LAMBDA, "");
            }
        }
        out.push_str(rest);
        *code = out.replace(&format!("{END}\n"), "");
    }
    // Połączone pętle (fuse.rs) powtarzają ten sam kod w kilku funkcjach.
    turns.sort_by_cached_key(|(place, _)| place.rsplit_once(':').map(|(f, l)| (f.to_string(), l.parse::<usize>().unwrap_or(0))));
    turns.dedup_by(|a, b| a.0 == b.0);
    for (place, why) in turns {
        eprintln!("{}", t!("warning: {place}: threads.map runs one by one here, because {why}", "uwaga: {place}: threads.map liczy tu po kolei, bo {why}"));
    }
    // Funkcja rekurencyjna: dochodzi do siebie samej.
    let back = |n: &str| graph.items.get(n).is_some_and(|x| graph.reach(x.body.clone()).is_ok_and(|r| r.contains(n)));
    for (name, code) in units.iter_mut() {
        let here = shared.contains(name.as_str());
        let start = if here && back(name) { "par::check()?;\n" } else { "" };
        *code = asks(code, here).replace(&format!("{START}\n"), start);
    }
}
// Kod za końcem pętli, w której mogą być inne.
fn after(mut code: &str) -> &str {
    let mut open = 1;
    while open > 0 {
        let (line, rest) = code.split_once('\n').unwrap();
        open += line.starts_with(PAR) as usize;
        open -= line.starts_with(END) as usize;
        code = rest;
    }
    code
}
// Definicje, do których dochodzi pętla podzielona, albo powód, dla którego zostaje zwykła. `same` to typy
// zmiennych, które trzeba porównać: Float się nie nadaje, bo -0 równa się 0.
fn choose(g: &Graph, words: &HashSet<&str>, same: &HashSet<&str>) -> Result<HashSet<String>, Vec<String>> {
    if same.contains("f64") || from_words(g, same)?.iter().any(|n| g.items[n].words.contains("f64")) {
        return Err(vec![FLOATS.into()]);
    }
    Ok(from_words(g, words)?.into_iter().map(String::from).collect())
}
fn from_words<'t>(g: &Graph<'t>, words: &HashSet<&str>) -> Result<HashSet<&'t str>, Vec<String>> {
    let (mut start, mut bad) = (HashSet::new(), vec![]);
    for w in words {
        match g.items.get_key_value::<str>(w) {
            Some((k, _)) => drop(start.insert(*k)),
            None if g.safe.contains(w) || local_name(w) => {}
            None => bad.push(w.to_string()),
        }
    }
    match g.reach(start) {
        Ok(x) if bad.is_empty() => Ok(x),
        x => {
            bad.extend(x.err().unwrap_or_default());
            Err(bad)
        }
    }
}
