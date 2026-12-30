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
}
