// Pętla, która podmienia elementy po kolei, a każdy przepisuje z innej listy albo ustawia na to samo:
//   while i < end
//     out = replace_at(out, i, at(source, j))
//     i = i + 1
//     j = j + 1
// Przed nią powstaje jedno kopiowanie (run_copy) albo wypełnienie (run_fill) całego kawałka. Gdy jakiś numer
// jest zły, nic się nie kopiuje i zwykła pętla, która stoi dalej, zgłasza błąd we właściwym obrocie.

use super::*;

// `n = n + 1`: n.
fn next(s: &Stmt) -> Option<&String> {
    let Stmt::Set { name, is_var: false, expr, .. } = s else { return None };
    let ExprKind::Bin { op: "+", l, r } = &expr.kind else { return None };
    (matches!(&l.kind, ExprKind::Ident(x) if x == name) && matches!(r.kind, ExprKind::Int(1))).then_some(name)
}

impl Gen<'_> {
    pub(super) fn run_loop(&mut self, cond: &Expr, body: &[Stmt], cx: &mut Cx) -> Option<String> {
        if self.mut_on || cx.par.is_some() || ["at", "len", "replace_at"].iter().any(|f| self.env.fns.contains_key(*f)) {
            return None;
        }
        let ExprKind::Bin { op: "<", l: i, r: end } = &cond.kind else { return None };
        let ExprKind::Ident(i) = &i.kind else { return None };
        let [Stmt::Set { name: out, is_var: false, expr, .. }, steps @ ..] = body else { return None };
        let steps: Vec<&String> = steps.iter().map(next).collect::<Option<_>>()?;
        let (spot, x) = views::replaced(out, expr)?;
        let int = |n: &str| matches!(cx.get(n), Some((Rt::Int, k)) if k != REF);
        let once = steps.iter().filter(|n| **n == i).count() == 1 && (steps.len() == 1 || steps.len() == 2 && steps[0] != steps[1]);
        if !once || !steps.iter().all(|n| int(n)) || !matches!(&spot.kind, ExprKind::Ident(n) if n == i) {
            return None;
        }
        let same: Vec<&String> = steps.iter().copied().chain([out]).collect();
        if same.iter().filter(|n| **n == out).count() > 1 || !steady(end, &same, self.env) {
            return None;
        }
        let (rt, k) = cx.get(out)?;
        let el = match &rt {
            Rt::Bytes => Rt::Int,
            Rt::List(t) if t.copy() => (**t).clone(),
            _ => return None,
        };
        if k == REF || cx.views.get(out) == Some(&false) {
            return None;
        }
        let (e, et) = self.ex(end, cx);
        if et != Rt::Int {
            return None;
        }
        let run = match &x.kind {
            ExprKind::Call { name, args } if name == "at" && args.len() == 2 && args.iter().all(|a| a.name.is_none()) => {
                let (ExprKind::Ident(xs), ExprKind::Ident(j)) = (&args[0].value.kind, &args[1].value.kind) else { return None };
                if same.contains(&xs) || cx.get(xs)?.0 != rt || !steps.contains(&j) {
                    return None;
                }
                format!("run_copy(o, {}, {e}, view(&{}), {})", v(i), v(xs), v(j))
            }
            // Drugi licznik nic by tu nie zmieniał, więc nie ma go po co obsługiwać.
            ExprKind::Int(_) | ExprKind::Bool(_) | ExprKind::Float(_) if steps.len() == 1 => self.run_fill(x, &rt, &el, i, &e, cx)?,
            ExprKind::Ident(n) if steps.len() == 1 && !same.contains(&n) => self.run_fill(x, &rt, &el, i, &e, cx)?,
            _ => return None,
        };
        let list = if cx.views.contains_key(out) { format!("&mut *{}", v(out)) } else { format!("view_mut(&mut {})", v(out)) };
        let moved: String = steps.iter().map(|n| format!(" {} += n;", v(n))).collect();
        Some(format!("if {} < {e} {{ let o = {list}; let n = {run};{moved} }}", v(i)))
    }

    fn run_fill(&mut self, x: &Expr, rt: &Rt, el: &Rt, i: &str, end: &str, cx: &mut Cx) -> Option<String> {
        let (x, xt) = self.ex(x, cx);
        let f = if *rt == Rt::Bytes { "run_fill_bytes" } else { "run_fill" };
        (xt == *el).then(|| format!("{f}(o, {}, {end}, {x})", v(i)))
    }

    // `while i < len(b) && at(b, i) < x` z samym `i = i + 1`, gdzie b to bajty, a x liczba albo zmienna.
    // Każde porównanie to zakres bajtów, więc pętla w runtime sprawdza wiele naraz.
    pub(super) fn skip_run(&mut self, i: &str, b: &Expr, test: &Expr, cx: &mut Cx) -> Option<String> {
        let ExprKind::Bin { op, l, r } = &test.kind else { return None };
        let ExprKind::Ident(list) = &b.kind else { return None };
        let spot = |e: &Expr| matches!(&e.kind, ExprKind::Call { name, .. } if name == "at") && first_at(e, list, i).is_some();
        let (op, x) = match (spot(l), spot(r)) {
            (true, false) => (*op, r),
            (false, true) => (["<", ">", "<=", ">="].iter().zip([">", "<", ">=", "<="]).find(|o| o.0 == op).map_or(*op, |o| o.1), l),
            _ => return None,
        };
        let plain = match &x.kind {
            ExprKind::Int(_) => true,
            ExprKind::Ident(n) => n != i && cx.get(n).is_some_and(|x| x.0 == Rt::Int),
            _ => false,
        };
        let ik = cx.get(i).filter(|(t, k)| *t == Rt::Int && *k != REF)?.1;
        if !plain || cx.par.is_some() {
            return None;
        }
        let (b, x) = (by_ref(&self.ex(b, cx).0), self.ex(x, cx).0);
        let range = match op {
            "<" => format!("0, i64::saturating_sub({x}, 1), true"),
            "<=" => format!("0, {x}, true"),
            ">" => format!("i64::saturating_add({x}, 1), 255, true"),
            ">=" => format!("{x}, 255, true"),
            "==" => format!("{x}, {x}, true"),
            "!=" => format!("{x}, {x}, false"),
            _ => return None,
        };
        cx.used(i);
        cx.observe(ik, &Rt::Int);
        Some(format!("{i} = skip_bytes({b}, {i}, {range})?;", i = v(i)))
    }
}
