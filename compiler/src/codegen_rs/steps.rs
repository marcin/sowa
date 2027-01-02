// Pętla `while i < koniec`, która w każdym obrocie dodaje do zmiennych stałe kroki (`i = i + 1`, `v = v + step`).
// Liczba obrotów jest znana z góry, więc wystarczy sprawdzić raz, przed pętlą, że żadna z tych zmiennych
// nie wyjdzie poza zakres Int. Gdy to się nie uda, działa zwykła pętla, która zgłosi błąd we właściwym obrocie.

use super::*;

// Zmienna i krok dodawany do niej w każdym obrocie.
struct Step {
    name: String,
    by: String,
    one: bool,
}

pub(super) struct Steps {
    // Warunek do sprawdzenia przed pętlą. Pusty, gdy brak przekroczenia wynika z samego `while`.
    pub(super) guard: String,
    pub(super) body: String,
}

fn ident(e: &Expr) -> Option<&str> {
    if let ExprKind::Ident(n) = &e.kind { Some(n) } else { None }
}

// `i < koniec` z warunku, także gdy stoi przed `&&` albo za nim.
fn bounds<'e>(e: &'e Expr, out: &mut Vec<(&'e str, &'e Expr)>) {
    match &e.kind {
        ExprKind::Bin { op: "&&", l, r } => {
            bounds(l, out);
            bounds(r, out);
        }
        ExprKind::Bin { op: "<", l, r } => out.extend(ident(l).map(|n| (n, &**r))),
        _ => {}
    }
}

impl Gen<'_> {
    // Liczba całkowita, która w pętli się nie zmienia: literał, zmienna albo długość listy.
    fn fixed(&mut self, e: &Expr, sets: &[(&str, &Expr, bool)], cx: &mut Cx) -> Option<String> {
        match &e.kind {
            ExprKind::Int(_) => {}
            ExprKind::Ident(n) if sets.iter().all(|s| s.0 != n) && matches!(cx.get(n), Some((Rt::Int, _))) => {}
            ExprKind::Call { name, args } if name == "len" && args.len() == 1 && !self.env.fns.contains_key("len") => {
                let n = ident(&args[0].value)?;
                if sets.iter().any(|s| s.0 == n) || !matches!(cx.get(n), Some((Rt::Bytes | Rt::List(_), _))) {
                    return None;
                }
            }
            _ => return None,
        }
        Some(self.ex(e, cx).0)
    }

    // Licznik i koniec z warunku `while licznik < koniec`, gdy koniec się w pętli nie zmienia.
    pub(super) fn until(&mut self, cond: &Expr, body: &[Stmt], cx: &mut Cx) -> Option<(String, String)> {
        let ExprKind::Bin { op: "<", l, r } = &cond.kind else { return None };
        if self.mut_on || cx.par.is_some() {
            return None;
        }
        let mut all = vec![];
        par::sets(body, true, &mut all);
        Some((v(ident(l)?), self.fixed(r, &all, cx)?))
    }

    // Ciało pętli bez sprawdzania sum po każdym kroku. `code` to gotowe ciało zwykłej pętli.
    pub(super) fn steps(&mut self, cond: &Expr, body: &[Stmt], code: &str, cx: &mut Cx) -> Option<Steps> {
        if self.mut_on || cx.par.is_some() {
            return None;
        }
        let (mut all, mut ends) = (vec![], vec![]);
        par::sets(body, true, &mut all);
        bounds(cond, &mut ends);
        let mut found = vec![];
        for (n, e, top) in &all {
            let ExprKind::Bin { op: "+", l, r } = &e.kind else { continue };
            if !top || ident(l) != Some(n) || all.iter().filter(|s| s.0 == *n).count() != 1 || !matches!(cx.get(n), Some((Rt::Int, _))) {
                continue;
            }
            let one = matches!(r.kind, ExprKind::Int(1));
            let Some(by) = self.fixed(r, &all, cx) else { continue };
            let slow = format!("{0} = iadd({0}, {by})?;", v(n));
            if code.matches(&slow).count() == 1 {
                found.push((slow, Step { name: v(n), by, one }));
            }
        }
        let (i, end) = *ends.iter().find(|(n, _)| found.iter().any(|(_, s)| s.name == v(n)))?;
        let at = found.iter().position(|(_, s)| s.name == v(i))?;
        let alone = found.len() == 1 && found[at].1.one;
        // Krok samego licznika musi być dodatni, żeby pętla się skończyła; literał bez minusa zawsze taki jest.
        let step = found[at].1.by.trim_end_matches("i64").parse::<i64>().ok().filter(|k| *k > 0);
        let end = if alone { None } else { step.and_then(|_| self.fixed(end, &all, cx)) };
        if end.is_none() || par::loops(body) {
            // `i < koniec`, a koniec mieści się w Int, więc i + 1 też.
            let (slow, s) = found.swap_remove(at);
            return s.one.then(|| Steps { guard: String::new(), body: code.replace(&slow, &format!("{0} = step_on({0}, 1i64);", s.name)) });
        }
        let (mut fast, mut hints, mut list) = (code.to_string(), String::new(), String::new());
        for (slow, s) in &found {
            let n = &s.name;
            fast = fast.replace(slow, &format!("{n} = step_on({n}, {});", s.by));
            let bits = ["i_bit_and", "i_shift_right"].iter().any(|f| code.contains(&format!("{f}({n}, ")));
            if bits {
                write!(hints, "not_neg({n}); ").unwrap();
            }
            write!(list, "({n}, {}, {bits}), ", s.by).unwrap();
        }
        let guard = format!("steps_ok({}, {}, {}, &[{}])", v(i), end?, found[at].1.by, list.trim_end_matches(", "));
        Some(Steps { guard, body: hints + "\n" + &fast })
    }
}
