// Unie i warianty jako typy Rusta. Wariant to struktura S_Nazwa (jak rekord), a unia to enum U_… z jednym
// polem na każdy atom: Int, Bool, String, listę, rekord albo wariant. `match`, `is`, `as`, `try` i `==`
// na takiej wartości nie przechodzą przez V. Czego nie da się tu zapisać, idzie dotychczasową drogą.

use super::*;
use std::cell::RefCell;

thread_local! {
    // Unie użyte w wygenerowanym kodzie (nazwa enuma i jego atomy) oraz użyte rekordy i warianty.
    static USED: RefCell<BTreeMap<String, Vec<Rt>>> = const { RefCell::new(BTreeMap::new()) };
    static RECS: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

pub(super) fn reset() {
    USED.with(|u| u.borrow_mut().clear());
    RECS.with(|r| r.borrow_mut().clear());
}

// Nazwa struktury rekordu albo wariantu; zapamiętuje, że jest użyta.
pub(super) fn rec(n: &str) -> String {
    RECS.with(|r| {
        if !r.borrow().contains(n) {
            r.borrow_mut().insert(n.to_string());
        }
    });
    format!("S_{}", ident(n))
}
pub(super) fn used(n: &str) -> bool {
    RECS.with(|r| r.borrow().contains(n))
}

// Nazwa atomu w enumie; małe litery nie kolidują z typami programu.
fn tag(t: &Rt) -> String {
    match t {
        Rt::Int => "int".into(),
        Rt::Float => "float".into(),
        Rt::Bool => "bool".into(),
        Rt::Str => "str".into(),
        Rt::Bytes => "bytes".into(),
        Rt::Rec(n) => ident(n),
        _ => "list".into(),
    }
}

fn arm(t: &Rt) -> String {
    format!("A_{}", tag(t))
}

// Nazwa enuma dla unii; zapamiętuje ją do wypisania w części wspólnej programu.
pub(super) fn name(atoms: &[Rt]) -> String {
    let mut n = String::from("U");
    for a in atoms {
        n.push('_');
        match a {
            Rt::List(e) => n.push_str(&format!("list_{}", e.rs().replace(|c: char| !c.is_ascii_alphanumeric(), "_"))),
            _ => n.push_str(&tag(a)),
        }
    }
    if n.len() > 60 {
        let h = n.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
        n = format!("{}_{:016x}", &n[..40], h);
    }
    USED.with(|u| u.borrow_mut().insert(n.clone(), atoms.to_vec()));
    n
}

// Unia dwóch typów, z których choć jeden to rekord, wariant albo unia. None, gdy nie ma typu w Ruście.
pub(super) fn merge(a: &Rt, b: &Rt) -> Option<Rt> {
    if !matches!(a, Rt::Rec(_) | Rt::Uni(_)) && !matches!(b, Rt::Rec(_) | Rt::Uni(_)) {
        return None;
    }
    of(a.atoms()?.into_iter().chain(b.atoms()?))
}

// Unia z atomów; dwie listy łączą się w jedną. Int obok Float zostaje w V, bo Int pasuje też do Float.
pub(super) fn of(atoms: impl Iterator<Item = Rt>) -> Option<Rt> {
    let mut out: Vec<Rt> = vec![];
    for a in atoms {
        if let Rt::List(_) = &a {
            if let Some(i) = out.iter().position(|x| matches!(x, Rt::List(_))) {
                out[i] = join(&out[i], &a);
                continue;
            }
        }
        if !out.contains(&a) {
            out.push(a);
        }
    }
    out.sort();
    if out.contains(&Rt::Int) && out.contains(&Rt::Float) {
        return None;
    }
    match out.len() {
        0 => None,
        1 => out.pop(),
        _ => Some(Rt::Uni(out)),
    }
}

impl Rt {
    // Typy, z których składa się wartość: jeden albo kilka dla unii. None dla V.
    pub(super) fn atoms(&self) -> Option<Vec<Rt>> {
        match self {
            Rt::Uni(xs) => Some(xs.clone()),
            t if t.dynamic() => None,
            t => Some(vec![t.clone()]),
        }
    }
}

// Zamiana na unię albo z unii bez V; None, gdy trzeba iść przez V.
pub(super) fn coerce_uni(code: &str, from: &Rt, to: &Rt) -> Option<String> {
    let home = |a: &Rt, to: &[Rt]| -> Option<Rt> {
        to.iter().find(|t| *t == a || matches!((*t, a), (Rt::List(_), Rt::List(_))) && compatible(a, t)).cloned()
    };
    match (from, to) {
        (Rt::Uni(xs), Rt::Uni(ys)) => {
            let mut arms = String::new();
            for x in xs {
                let y = home(x, ys)?;
                let _ = write!(arms, "{}::{}(x) => {}::{}({}), ", from.rs(), arm(x), to.rs(), arm(&y), coerce("x".into(), x, &y));
            }
            Some(format!("match {} {{ {}}}", code, arms))
        }
        (Rt::Int, Rt::Uni(ys)) if ys.contains(&Rt::Float) => Some(format!("{}::{}({} as f64)", to.rs(), arm(&Rt::Float), code)),
        (a, Rt::Uni(ys)) if !a.dynamic() => {
            let y = home(a, ys)?;
            Some(format!("{}::{}({})", to.rs(), arm(&y), coerce(code.to_string(), a, &y)))
        }
        _ => None,
    }
}

// Definicje enumów użytych w programie.
pub(super) fn enums_rs(out: &mut String) {
    let mut done: HashSet<String> = HashSet::new();
    loop {
        let next: Vec<(String, Vec<Rt>)> =
            USED.with(|u| u.borrow().iter().filter(|(n, _)| !done.contains(*n)).map(|(n, a)| (n.clone(), a.clone())).collect());
        if next.is_empty() {
            return;
        }
        for (n, atoms) in next {
            let (mut decl, mut tv, mut fv, mut eqv, mut weight) = (String::new(), String::new(), String::new(), String::new(), String::new());
            for a in &atoms {
                let (k, t) = (arm(a), a.rs());
                let kind = match a {
                    Rt::Rec(r) => r.clone(),
                    _ => tag(a),
                };
                let _ = write!(decl, "{}({}), ", k, t);
                let _ = write!(tv, "{}::{}(x) => x.tv(), ", n, k);
                let _ = write!(fv, "{} => Ok({}::{}(from_v(v)?)), ", q(&kind), n, k);
                let _ = write!(eqv, "({0}::{1}(a), {0}::{1}(b)) => a.eqv(b), ", n, k);
                let _ = write!(weight, "{}::{}(x) => x.weight(deep), ", n, k);
            }
            writeln!(
                out,
                "#[derive(Clone)]\nenum {n} {{ {decl}}}\nimpl Val for {n} {{\n    fn tv(self) -> V {{ match self {{ {tv}}} }}\n    fn fv(v: V) -> Result<Self, Ctl> {{ match kind(&v) {{ {fv}_ => bad(&v) }} }}\n    fn eqv(&self, o: &Self) -> bool {{ match (self, o) {{ {eqv}_ => false }} }}\n    fn weight(&self, deep: usize) -> usize {{ match self {{ {weight}}} }}\n}}\n",
            )
            .unwrap();
            done.insert(n);
        }
    }
}

// Typ bez warunków, które czytają parametry funkcji (`Int(value > start) | NoMatch`), i te warunki razem ze
// swoim składnikiem. Sprawdza je sama funkcja na wartości z typem, a nie typ w runtime.
pub(super) fn outer_cond(t: &TypeExpr) -> Option<(TypeExpr, Vec<(TypeExpr, &Expr)>)> {
    let one = |t| match t {
        &TypeExpr::Name { ref name, ref args, cond: Some(ref c), line, .. } if !simple(c) => {
            Some((TypeExpr::Name { name: name.clone(), args: args.clone(), cond: None, fields: None, line }, &**c))
        }
        _ => None,
    };
    let TypeExpr::Union(xs) = t else { return one(t).map(|(b, c)| (b.clone(), vec![(b, c)])) };
    let conds: Vec<_> = xs.iter().filter_map(one).collect();
    let base = xs.iter().map(|x| one(x).map_or_else(|| x.clone(), |(b, _)| b)).collect();
    (!conds.is_empty()).then_some((TypeExpr::Union(base), conds))
}

// Warunek w typie albo w typie, na który wskazuje nazwa (bez pól rekordów i wariantów: te sprawdza konstruktor).
fn has_cond(env: &Env, t: &TypeExpr, depth: usize) -> bool {
    match t {
        TypeExpr::Union(xs) => xs.iter().any(|x| has_cond(env, x, depth)),
        TypeExpr::Name { name, args, cond, .. } => {
            cond.is_some()
                || depth > 20
                || args.iter().any(|a| has_cond(env, a, depth + 1))
                || match env.find_type(name) {
                    Some((TypeDecl { body: TypeBody::Rhs(terms), .. }, _)) => terms.iter().any(|x| has_cond(env, x, depth + 1)),
                    _ => false,
                }
        }
    }
}

impl<'a> Gen<'a> {
    // Typ unii o podanych składnikach. Składnik z warunkiem musi być pojedynczym typem (sprawdza go check_uni).
    pub(super) fn union_rt(&self, terms: &[TypeExpr], depth: usize) -> Rt {
        let mut atoms = vec![];
        for t in terms {
            let rt = self.rt_of_d(t, depth + 1);
            if matches!(rt, Rt::Uni(_)) && has_cond(self.env, t, 0) {
                return Rt::Dyn;
            }
            match rt.atoms() {
                Some(a) => atoms.extend(a),
                None => return Rt::Dyn,
            }
        }
        // Lista jednego typu albo lista drugiego to nie to samo co lista ich unii.
        let mut lists = atoms.iter().filter(|a| matches!(a, Rt::List(_)));
        if lists.next().is_some_and(|a| lists.any(|b| a != b)) {
            return Rt::Dyn;
        }
        of(atoms.into_iter()).filter(|t| t.atoms().is_some_and(|a| a.iter().all(|x| !x.dynamic()))).unwrap_or(Rt::Dyn)
    }

    // Typ parametru albo wyniku funkcji. Składnik unii z warunkiem na parametrach musi być jedynym tego typu.
    pub(super) fn sig_rt(&self, t: &TypeExpr) -> Rt {
        let Some((base, conds)) = outer_cond(t) else { return self.rt_of(t) };
        let only = |b: &TypeExpr| {
            let a = self.rt_of(b);
            let TypeExpr::Union(xs) = &base else { return true };
            !matches!(a, Rt::Uni(_)) && xs.iter().filter(|x| self.rt_of(x).atoms().is_some_and(|s| s.contains(&a))).count() == 1
        };
        let rt = self.rt_of(&base);
        if !rt.dynamic() && conds.iter().all(|(b, _)| only(b)) { rt } else { self.rt_of(t) }
    }

    // Warunki z outer_cond na wartości typu rt, do której x jest referencją.
    pub(super) fn outer_ok(&mut self, conds: &[(TypeExpr, &Expr)], rt: &Rt, x: &str, cx: &mut Cx) -> String {
        // Jeden typ, także nazwana unia z warunkiem na całej wartości: `Color(contains(seen, value))`.
        if !matches!(rt, Rt::Uni(_)) || self.rt_of(&conds[0].0) == *rt {
            return self.cond_ok(conds[0].1, rt, x, cx);
        }
        let mut arms = String::new();
        for (b, c) in conds {
            let a = self.rt_of(b);
            let _ = write!(arms, "{}::{}(x) => {}, ", rt.rs(), arm(&a), self.cond_ok(c, &a, "x", cx));
        }
        format!("match {} {{ {}_ => true }}", x, arms)
    }

    // Warunki składników unii: wartość pasuje, gdy przejdzie sprawdzenie któregoś składnika o jej typie.
    pub(super) fn check_uni(&mut self, terms: &[TypeExpr], rt: &Rt, depth: usize) -> Option<String> {
        let atoms = rt.atoms()?;
        let mut ks: BTreeMap<Rt, Option<Vec<String>>> = BTreeMap::new();
        for t in terms {
            let Some(a) = self.rt_of(t).atoms() else { continue };
            for x in a {
                let home = atoms.iter().find(|y| **y == x || matches!((*y, &x), (Rt::List(_), Rt::List(_)))).cloned();
                let Some(home) = home else { continue };
                let k = if has_cond(self.env, t, 0) { self.check_fn_d(t, &home, depth + 1) } else { None };
                let e = ks.entry(home).or_insert(Some(vec![]));
                match k {
                    Some(k) => {
                        if let Some(v) = e {
                            v.push(k);
                        }
                    }
                    None => *e = None,
                }
            }
        }
        let mut arms = String::new();
        for (a, k) in ks {
            if let Some(k) = k.filter(|k| !k.is_empty()) {
                // Błąd w jednym z kilku warunków znaczy tylko: nie ten składnik (`Int(100 / value > 3) | Int(value == 0)` dla 0).
                let end = if k.len() > 1 { ".unwrap_or(false)" } else { "?" };
                let ok: Vec<String> = k.iter().map(|k| format!("{}(x){}", k, if self.sure.contains(k) { "" } else { end })).collect();
                let ok = ok.join(" || ");
                if atoms.len() == 1 {
                    return Some(format!("({})", ok));
                }
                let _ = write!(arms, "{}::{}(x) => {}, ", rt.rs(), arm(&a), ok);
            }
        }
        (!arms.is_empty()).then(|| format!("match x {{ {}_ => true }}", arms))
    }

    // Atomy typu z nazwy we wzorcu, w `is` i w `as` na wartości o atomach all; None, gdy typ ma warunek
    // albo listę, albo gdy Int z all pasuje do Float.
    fn plain_atoms(&self, t: &TypeExpr, all: &[Rt]) -> Option<Vec<Rt>> {
        if has_cond(self.env, t, 0) {
            return None;
        }
        let set = self.rt_of(t).atoms()?;
        let odd = set.iter().any(|x| matches!(x, Rt::List(_))) || set.contains(&Rt::Float) && all.contains(&Rt::Int);
        (!odd).then_some(set)
    }

    fn heads(&self, et: &Rt, hit: &[Rt], bind: &str) -> String {
        match et {
            Rt::Uni(_) => hit.iter().map(|a| format!("{}::{}({})", et.rs(), arm(a), bind)).collect::<Vec<_>>().join(" | "),
            _ => bind.to_string(),
        }
    }

    // `match` na jednej wartości, której typ to rekord, wariant albo unia. false, gdy trzeba iść przez V.
    pub(super) fn match_uni(&mut self, sub: &Expr, e: &str, et: &Rt, arms: &[Arm], line: usize, cx: &mut Cx, out: &mut String, ind: usize) -> bool {
        if !matches!(et, Rt::Rec(_) | Rt::Uni(_)) {
            return false;
        }
        let all = et.atoms().unwrap();
        let mut left = all.clone();
        let mut plan: Vec<(&Arm, Vec<Rt>, Option<&String>)> = vec![];
        for a in arms {
            let (set, bind) = match &a.pats[..] {
                [Pat::Wild] => (all.clone(), None),
                [Pat::Bind(n)] => (all.clone(), Some(n)),
                [Pat::Name { name, bind }] => {
                    let t = TypeExpr::Name { name: name.clone(), args: vec![], cond: None, fields: None, line: 0 };
                    match self.plain_atoms(&t, &all) {
                        Some(s) => (s, bind.as_ref()),
                        None => return false,
                    }
                }
                _ => return false,
            };
            if let Some(n) = bind {
                let mut set = HashSet::new();
                assigned(&a.body, &mut set);
                if set.contains(n) {
                    return false;
                }
            }
            let hit: Vec<Rt> = left.iter().filter(|x| set.contains(x)).cloned().collect();
            left.retain(|x| !hit.contains(x));
            if !hit.is_empty() {
                plan.push((a, hit, bind));
            }
        }
        let pad = "    ".repeat(ind);
        let kept = self.kept(sub, arms.iter().filter(|a| !matches!(a.pats[0], Pat::Wild | Pat::Name { bind: None, .. })));
        let place = Some(ref_arg(e)).filter(|p| kept && (clone_path(e).is_some() || p.starts_with("at_ref(")));
        match &place {
            Some(p) => writeln!(out, "{}match {} {{", pad, p).unwrap(),
            None => {
                let t = cx.tmp();
                writeln!(out, "{}let {} = {};\n{}match {} {{", pad, t, e, pad, t).unwrap();
            }
        }
        for (a, hit, bind) in plan {
            cx.scopes.push(HashMap::new());
            let mut pre = String::new();
            let head = match bind {
                None if hit.len() == all.len() => "_".to_string(),
                None => self.heads(et, &hit, "_"),
                Some(b) => {
                    let n = v(b);
                    let bt = of(hit.iter().cloned()).unwrap();
                    let by_ref = place.is_some() && !bt.copy();
                    cx.declare(b, bt.clone(), if by_ref { REF } else { 0 });
                    if hit.len() == 1 || bt == *et {
                        let head = match (place.is_some(), bt.copy()) {
                            (true, true) => {
                                let _ = write!(pre, "{}        let {}: {} = *{};\n", pad, n, bt.rs(), n);
                                n
                            }
                            (true, false) => n,
                            (false, _) => format!("mut {}", n),
                        };
                        if hit.len() == 1 { self.heads(et, &hit, &head) } else { head }
                    } else {
                        // Gałąź na kilka typów naraz: wartość w enumie z tymi typami.
                        let own = if place.is_some() { ".clone()" } else { "" };
                        let mut arms = String::new();
                        for h in &hit {
                            let _ = write!(arms, "{} => {}, ", self.heads(et, std::slice::from_ref(h), "x"), coerce("x".into(), h, &bt));
                        }
                        let _ = write!(pre, "{}        let {n}: {} = match {n}{} {{ {}_ => unreachable!() }};\n", pad, bt.rs(), own, arms);
                        if by_ref {
                            let _ = write!(pre, "{}        let {n} = &{n};\n", pad);
                        } else {
                            let _ = write!(pre, "{}        let mut {n} = {n};\n", pad);
                        }
                        format!("{} @ ({})", n, self.heads(et, &hit, "_"))
                    }
                }
            };
            writeln!(out, "{}    {} => {{", pad, head).unwrap();
            out.push_str(&pre);
            self.block(&a.body, cx, out, ind + 2);
            cx.scopes.pop();
            writeln!(out, "{}    }}", pad).unwrap();
        }
        if !left.is_empty() {
            let own = if place.is_some() { ".clone()" } else { "" };
            writeln!(out, "{}    t => return Err(par::fail(|| nomatch(vec![to_v(t{})], {}, {}))),", pad, own, q(&cx.file), line).unwrap();
        }
        writeln!(out, "{}}}", pad).unwrap();
        true
    }

    // Czy `match` może czytać wartość przez referencję: gałęzie, które nadają nazwę jej części, nie zmieniają
    // ani nie przenoszą zmiennych, z których ona pochodzi.
    fn kept<'x>(&self, sub: &Expr, mut arms: impl Iterator<Item = &'x Arm>) -> bool {
        let names = expr_names(sub);
        arms.all(|a| {
            let mut set = HashSet::new();
            assigned(&a.body, &mut set);
            names.iter().all(|n| !set.contains(n) && !taken_any(&a.body, n, &self.moves))
        })
    }

    // `match` na kilku wartościach: jedno `match` Rusta na krotce referencji. false, gdy trzeba iść przez V.
    pub(super) fn match_many(&mut self, subjects: &[Expr], codes: &[(String, String, Rt)], arms: &[Arm], line: usize, cx: &mut Cx, out: &mut String, ind: usize) -> bool {
        type Cell<'p> = Option<(Vec<Rt>, Option<&'p String>)>;
        let mut plan: Vec<(&Arm, Vec<Cell>)> = vec![];
        let mut open = true;
        for a in arms {
            let all_wild = matches!(&a.pats[..], [Pat::Wild]);
            let mut row: Vec<Cell> = vec![None; codes.len()];
            for (cell, (p, (_, _, et))) in row.iter_mut().zip(a.pats.iter().zip(codes)).filter(|_| !all_wild) {
                match p {
                    Pat::Wild => {}
                    Pat::Name { name, bind } if matches!(et, Rt::Rec(_) | Rt::Uni(_)) => {
                        let all = et.atoms().unwrap();
                        let t = TypeExpr::Name { name: name.clone(), args: vec![], cond: None, fields: None, line: 0 };
                        let Some(set) = self.plain_atoms(&t, &all) else { return false };
                        let hit: Vec<Rt> = all.into_iter().filter(|x| set.contains(x)).collect();
                        let mut set = HashSet::new();
                        assigned(&a.body, &mut set);
                        if hit.is_empty() || bind.as_ref().is_some_and(|b| hit.len() > 1 || set.contains(b)) {
                            return false;
                        }
                        *cell = Some((hit, bind.as_ref()));
                    }
                    _ => return false,
                }
            }
            if open {
                open = row.iter().any(Option::is_some);
                plan.push((a, row));
            }
        }
        let pad = "    ".repeat(ind);
        let mut subs = vec![];
        for (i, (sub, (t, e, _))) in subjects.iter().zip(codes).enumerate() {
            let named = plan.iter().filter(|(_, row)| matches!(&row[i], Some((_, Some(_))))).map(|(a, _)| *a);
            let place = clone_path(e).is_some() && self.kept(sub, named);
            writeln!(out, "{}let {} = {};", pad, t, if place { by_ref(e) } else { e.clone() }).unwrap();
            subs.push(if place { t.clone() } else { format!("&{}", t) });
        }
        writeln!(out, "{}match ({}) {{", pad, subs.join(", ")).unwrap();
        for (a, row) in plan {
            cx.scopes.push(HashMap::new());
            let mut pre = String::new();
            let mut heads = vec![];
            for (cell, (_, _, et)) in row.iter().zip(codes) {
                heads.push(match cell {
                    None => "_".to_string(),
                    Some((hit, None)) => self.heads(et, hit, "_"),
                    Some((hit, Some(b))) => {
                        let (n, bt) = (v(b), &hit[0]);
                        cx.declare(b, bt.clone(), if bt.copy() { 0 } else { REF });
                        if bt.copy() {
                            let _ = write!(pre, "{}        let {}: {} = *{};\n", pad, n, bt.rs(), n);
                        }
                        self.heads(et, hit, &n)
                    }
                });
            }
            write!(out, "{}    ({}) => {{\n{}", pad, heads.join(", "), pre).unwrap();
            self.block(&a.body, cx, out, ind + 2);
            cx.scopes.pop();
            writeln!(out, "{}    }}", pad).unwrap();
        }
        if open {
            let vals: Vec<String> = codes.iter().map(|(t, _, _)| format!("to_v({}.clone())", t)).collect();
            writeln!(out, "{}    _ => return Err(par::fail(|| nomatch(vec![{}], {}, {}))),", pad, vals.join(", "), q(&cx.file), line).unwrap();
        }
        writeln!(out, "{}}}", pad).unwrap();
        true
    }

    // `e is Typ` na wartości z typem.
    pub(super) fn is_uni(&self, e: &str, et: &Rt, ty: &TypeExpr) -> Option<String> {
        let all = match et {
            Rt::Rec(_) | Rt::Uni(_) => et.atoms()?,
            _ => return None,
        };
        let set = self.plain_atoms(ty, &all)?;
        let hit: Vec<Rt> = all.iter().filter(|x| set.contains(x)).cloned().collect();
        if hit.is_empty() || hit.len() == all.len() {
            return Some(format!("{{ let _ = {}; {} }}", ref_arg(e), !hit.is_empty()));
        }
        Some(format!("matches!({}, {})", ref_arg(e), self.heads(et, &hit, "_")))
    }

    // Atomy, które `as Typ` przepuszcza, typ wyniku i sprawdzenie warunku. Tekst rzutowany na rekord to
    // JSON, więc idzie przez V.
    pub(super) fn as_uni(&mut self, et: &Rt, ty: &TypeExpr) -> Option<(Vec<Rt>, Rt, Option<String>)> {
        let Rt::Uni(all) = et else {
            // Ten sam typ, np. `n as Int(value > 0)`: zostaje sam warunek.
            let rt = self.rt_of(ty);
            return if rt == *et && !rt.dynamic() { Some((vec![rt.clone()], rt.clone(), self.check_fn(ty, &rt))) } else { None };
        };
        let mut guard = None;
        let set = match self.plain_atoms(ty, all) {
            Some(s) => s,
            None => {
                let rt = self.rt_of(ty);
                if !matches!(rt, Rt::Int | Rt::Float | Rt::Bool | Rt::Str | Rt::Rec(_)) {
                    return None;
                }
                guard = self.check_fn(ty, &rt);
                vec![rt]
            }
        };
        if all.contains(&Rt::Str) && set.iter().any(|x| matches!(x, Rt::Rec(_))) {
            return None;
        }
        let hit: Vec<Rt> = all.iter().filter(|x| set.contains(x)).cloned().collect();
        let to = of(hit.iter().cloned())?;
        Some((hit, to, guard))
    }

    // `e as Typ` z wartości unii jako `match`; other to kod dla wartości innego typu. Err: opis typu i jego tekst do błędu.
    pub(super) fn as_code(&self, e: &str, et: &Rt, pick: &(Vec<Rt>, Rt, Option<String>), rt: &Rt, other: Result<String, (String, String)>) -> String {
        let (hit, to, guard) = pick;
        let place = clone_path(e).map(|p| format!("&{}", p));
        let own = if place.is_some() { ".clone()" } else { "" };
        let mut arms = String::new();
        for h in hit {
            let x = if place.is_some() && h.copy() { "(*x)".to_string() } else { format!("x{}", own) };
            let ok = match guard {
                Some(k) => format!(" if {}", self.k_ok(k, if place.is_some() { "x" } else { "&x" })),
                None => String::new(),
            };
            let val = coerce(coerce(x, h, to), to, rt);
            let _ = write!(arms, "{}{} => {}, ", self.heads(et, std::slice::from_ref(h), "x"), ok, val);
        }
        if guard.is_some() || et.atoms().is_some_and(|a| a.len() > hit.len()) {
            match other {
                Ok(o) => {
                    let _ = write!(arms, "_ => {} ", o);
                }
                Err((t, src)) => {
                    let _ = write!(arms, "x => return Err(as_err(&{}, to_v(x{}), {})) ", t, own, src);
                }
            }
        }
        // Nawias, bo Rust nie przyjmuje w tym miejscu gołego `S_X { .. }`.
        format!("match {} {{ {}}}", place.unwrap_or_else(|| format!("({})", e)), arms)
    }

    // `try f(..)`, gdy wynik f to unia: atomy błędów wracają przez return, reszta to wartość.
    pub(super) fn try_uni(&mut self, code: &str, et: &Rt, rest: &[TypeExpr], cx: &mut Cx) -> Option<(String, Rt)> {
        let Rt::Uni(all) = et else { return None };
        let mut errs = vec![];
        for t in rest {
            errs.extend(self.plain_atoms(t, all)?);
        }
        let (bad, ok): (Vec<Rt>, Vec<Rt>) = all.iter().cloned().partition(|x| errs.contains(x));
        let to = of(ok.iter().cloned())?;
        let mut arms = String::new();
        for x in &ok {
            let _ = write!(arms, "{} => {}, ", self.heads(et, std::slice::from_ref(x), "x"), coerce("x".into(), x, &to));
        }
        for b in &bad {
            let r = self.try_code(cx, "x".into(), b);
            let _ = write!(arms, "{} => {{ {} }} ", self.heads(et, std::slice::from_ref(b), "x"), r);
        }
        let t = cx.tmp();
        Some((format!("{{ let {} = {}; match {} {{ {}}} }}", t, code, t, arms), to))
    }
}

// Równość unii i wartości jednego z jej typów, np. `event == ItemStart`.
pub(super) fn eq_uni(a: &str, at: &Rt, b: &str, bt: &Rt) -> Option<String> {
    let (swap, ut, xt) = match (at, bt) {
        (Rt::Uni(_), Rt::Uni(_)) => return None,
        (Rt::Uni(_), _) => (false, at, bt),
        (_, Rt::Uni(_)) => (true, bt, at),
        _ => return None,
    };
    if !matches!(ut, Rt::Uni(all) if all.contains(xt)) {
        return None;
    }
    let test = |a: &str, b: &str| {
        let (u, x) = if swap { (b, a) } else { (a, b) };
        format!("matches!({}, {}::{}(x) if x.eqv({}))", u, ut.rs(), arm(xt), x)
    };
    let (a, b) = (ref_arg(a), ref_arg(b));
    // Obie strony liczone zawsze i po kolei, bo mogą się nie udać.
    Some(if fallible(&a) || fallible(&b) { format!("{{ let l = {}; let r = {}; {} }}", a, b, test("l", "r")) } else { test(&a, &b) })
}
