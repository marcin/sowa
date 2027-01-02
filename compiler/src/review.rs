// sowa review --base REF: zmiany w znaczeniu specyfikacji względem wersji z gita.
//
// Bazę kompilator wyjmuje przez `git archive` do katalogu tymczasowego i wczytuje jak zwykły
// projekt. Potem porównuje sowa.toml, typy i sygnatury z src/, przykłady, property i bloki
// sowa w docs/. Każda zmiana dostaje kategorię, a lista idzie od najbardziej ryzykownej:
// uprawnienie, dane w bazie, osłabienie, usunięty test, psuje aplikacje (tylko w bibliotece),
// rozszerzenie, zwykłe. Czy warunek jest luźniejszy, rozstrzyga solver (solver.rs). Kod w impl/ jest tylko
// liczony, a zmienione pliki z katalogów `static` wymienione. W bibliotece raport sprawdza też, czy
// nowy kod spełnia przykłady ze starej wersji (`kept`), a na końcu stoi numer następnej (`version`).

use crate::runtime::{pl, tr};
use crate::ast::*;
use crate::cases;
use crate::check::glob_match;
use crate::env::is_cap;
use crate::env::{Env, BUILTIN_RECORDS};
use crate::gitlib;
use crate::project::{self, MdFile, Project};
use crate::solver::{self, Num, Verdict};
use crate::toml::{Entry, Value};
use crate::{ask, docslock, graph, library, plural, results, rustlib, short, stored, uses};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Cat {
    Cap,
    // Dane, które już są w bazie, nie pasują do nowego kodu.
    Data,
    Weak,
    Test,
    // Tylko w bibliotece: aplikacja, która z niej korzysta, może się przestać kompilować.
    Break,
    Wide,
    Plain,
}

impl Cat {
    fn label(self) -> &'static str {
        match self {
            Cat::Cap => tr("permission", "uprawnienie"),
            Cat::Data => tr("stored data", "dane w bazie"),
            Cat::Weak => tr("weakened", "osłabienie"),
            Cat::Test => tr("deleted test", "usunięty test"),
            Cat::Break => tr("breaks apps", "psuje aplikacje"),
            Cat::Wide => tr("extended", "rozszerzenie"),
            Cat::Plain => tr("ordinary", "zwykłe"),
        }
    }
}

// Ile zmiana waży dla aplikacji, które używają biblioteki.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    // Nie zmienia tego, co biblioteka obiecuje.
    Patch,
    // Obiecuje więcej, a stare użycia działają dalej.
    Minor,
    // Stare użycie może się nie skompilować albo dostać coś, czego dotąd nie było.
    Major,
}

// To, co widzi aplikacja: nazwy z src/<nazwa>.sowa w starej albo nowej wersji.
struct Api {
    names: BTreeSet<String>,
    // Typy, które aplikacja podaje w parametrach i które dostaje w wynikach, razem z typami w środku.
    inputs: BTreeSet<String>,
    outputs: BTreeSet<String>,
}

struct Change {
    cat: Cat,
    level: Level,
    sym: String,
    loc: String,
    text: String,
    note: Option<String>,
    // Typy uprawnień, które zmiana daje funkcji.
    caps: Vec<String>,
}

// Jedna strona porównania: baza albo bieżący projekt.
struct Side<'a> {
    p: &'a Project,
    env: &'a Env<'a>,
    lines: RefCell<BTreeMap<String, Vec<String>>>,
}

impl<'a> Side<'a> {
    fn lines(&self, path: &str) -> Vec<String> {
        let mut c = self.lines.borrow_mut();
        c.entry(path.to_string())
            .or_insert_with(|| {
                std::fs::read_to_string(self.p.root.join(path))
                    .unwrap_or_default()
                    .lines()
                    .map(|l| l.to_string())
                    .collect()
            })
            .clone()
    }

    fn spec_types(&self) -> BTreeMap<&'a str, (&'a TypeDecl, &'a SourceFile)> {
        let mut m = BTreeMap::new();
        for f in self.p.files.iter().filter(|f| !f.is_impl) {
            for it in &f.items {
                if let Item::Type(t) = it {
                    if !t.is_published() {
                        m.insert(t.name.as_str(), (t, f));
                    }
                }
            }
        }
        m
    }

    // Opisy przy liniach `type Form = forms.Form` w publicznym pliku biblioteki. Sam typ jest w spec_types.
    fn published(&self) -> BTreeMap<&'a str, (&'a TypeDecl, &'a SourceFile)> {
        let all = self.p.files.iter().flat_map(|f| f.items.iter().map(move |it| (it, f)));
        all.filter_map(|(it, f)| if let Item::Type(t) = it { Some((t.name.as_str(), (t, f))) } else { None }).filter(|(_, (t, _))| t.is_published()).collect()
    }

    fn spec_fns(&self) -> BTreeMap<&'a str, (&'a FnDecl, &'a SourceFile)> {
        let mut m = BTreeMap::new();
        for f in self.p.files.iter().filter(|f| !f.is_impl) {
            for it in &f.items {
                if let Item::Fn(d) = it {
                    m.insert(d.name.as_str(), (d, f));
                }
            }
        }
        m
    }

    // Funkcje z ciałem w tests/, np. atrapy serwerów.
    fn test_fns(&self) -> Vec<(&'a str, &'a FnDecl, &'a SourceFile)> {
        let all = self.env.fns.iter().filter(|(_, i)| i.is_test());
        all.filter_map(|(n, i)| i.imp.map(|(d, f)| (n.as_str(), d, f))).collect()
    }

    // Funkcje i typy, które widzi aplikacja, gdy ten projekt jest biblioteką.
    fn public(&self) -> BTreeSet<&'a str> {
        let files = self.p.files.iter().filter(|f| !f.is_impl && f.module == self.p.name);
        let items = files.flat_map(|f| &f.items);
        items
            .map(|it| match it {
                Item::Type(t) => t.name.as_str(),
                Item::Fn(d) => d.name.as_str(),
            })
            .collect()
    }

    // Nazwy typów z `t` i ze środka tych typów: pola, warianty, elementy listy.
    fn reach(&self, t: &TypeExpr, out: &mut BTreeSet<String>) {
        for a in t.alts() {
            let TypeExpr::Name { name, args, fields, .. } = a else { continue };
            args.iter().for_each(|x| self.reach(x, out));
            fields.iter().flatten().for_each(|f| self.reach(&f.ty, out));
            if !out.insert(name.clone()) {
                continue;
            }
            match self.env.types.get(name).map(|(t, _)| &t.body) {
                Some(TypeBody::Rhs(terms)) => terms.iter().for_each(|x| self.reach(x, out)),
                Some(TypeBody::Record(fs)) => fs.iter().for_each(|f| self.reach(&f.ty, out)),
                None => {
                    // Sam wariant w sygnaturze: liczy się też typ, w którym go zapisano.
                    let Some(v) = self.env.variants.get(name) else { continue };
                    v.fields.into_iter().flatten().for_each(|f| self.reach(&f.ty, out));
                    out.extend(self.env.owner(name).cloned());
                }
            }
        }
    }

    fn is_refine(&self, t: &TypeExpr) -> bool {
        self.env.is_refine(t)
    }

    fn flatten(&self, t: &TypeExpr) -> (String, Vec<Expr>) {
        self.env.flatten(t)
    }

    fn field_ty(&self, rec: &str, field: &str) -> Option<TypeExpr> {
        if let Some((_, fs)) = BUILTIN_RECORDS.iter().find(|(r, _)| *r == rec) {
            let (_, t) = fs.iter().find(|(f, _)| *f == field)?;
            return Some(TypeExpr::Name {
                name: t.to_string(),
                args: vec![],
                cond: None,
                fields: None,
                line: 0,
            });
        }
        match self.env.types.get(rec) {
            Some((
                TypeDecl {
                    body: TypeBody::Record(fs), ..
                },
                _,
            )) => fs.iter().find(|f| f.name == field).map(|f| f.ty.clone()),
            _ => None,
        }
    }

    // Linie pliku z testami, z pełnymi nazwami zamiast krótkich. Opis bloku `test` to zwykły tekst, więc zostaje.
    fn spelled(&self, f: &SourceFile) -> Vec<String> {
        let lines = self.lines(&f.path);
        if self.env.short.is_empty() && self.p.public.is_empty() {
            return lines;
        }
        let title = |i: usize| f.tests.iter().any(|t| t.line == i + 1);
        lines.iter().enumerate().map(|(i, l)| if title(i) { l.clone() } else { short::spelled(self.p, self.env, f, l) }).collect()
    }

    fn example_text(&self, f: &SourceFile, ex: &Example) -> String {
        cases::example_text(&self.spelled(f), ex)
    }

    // Testy z tests/ razem ze ścieżką pliku.
    fn case_texts(&self) -> Vec<(&'a str, cases::Text)> {
        let of = |f: &'a SourceFile| cases::texts(f, &self.spelled(f)).into_iter().map(move |t| (f.path.as_str(), t));
        self.p.tests.iter().chain(self.p.files.iter().filter(|f| f.is_test)).flat_map(of).collect()
    }

    fn in_cases(&self, name: &str, kind: &str, text: &str) -> bool {
        self.case_texts().iter().any(|(_, t)| t.owner == name && cases::covers(t.kind, kind) && t.shown == text)
    }

    fn in_spec(&self, t: &cases::Text) -> bool {
        let found = self.spec_fns().get(t.owner.as_str()).map(|(d, f)| self.tests(d, f));
        found.is_some_and(|ts| ts.iter().any(|(k, s, _)| cases::covers(k, t.kind) && *s == t.shown))
    }

    fn tests(&self, d: &FnDecl, f: &SourceFile) -> Vec<(&'static str, String, usize)> {
        let mut out: Vec<(&'static str, String, usize)> =
            d.examples.iter().map(|e| ("example", self.example_text(f, e), e.line)).collect();
        out.extend(d.properties.iter().map(|p| (p.kind(), p.expr.to_string(), p.line)));
        out
    }

    fn body_text(&self, name: &str) -> Option<String> {
        let (d, f) = self.env.fns.get(name)?.imp?;
        cases::body_text(d, &self.lines(&f.path))
    }

    fn is_test(&self, name: &str) -> bool {
        self.env.fns.get(name).is_some_and(|i| i.is_test())
    }

    fn md_text(&self, md: &MdFile) -> Vec<String> {
        self.lines(&format!("{}/{}", self.p.docs_dir, md.rel))
    }

    // Sekcje pliku .md: (kotwica, linia nagłówka, tekst bez bloków sowa).
    fn sections(&self, md: &MdFile) -> Vec<(String, usize, String)> {
        let ls = self.md_text(md);
        let mut out: Vec<(String, usize, String)> = vec![(String::new(), 1, String::new())];
        let mut fence: Option<bool> = None;
        for (i, l) in ls.iter().enumerate() {
            let t = l.trim_start();
            if t.starts_with("```") {
                let sowa = match fence.take() {
                    Some(s) => s,
                    None => {
                        fence = Some(t[3..].trim() == "sowa");
                        fence == Some(true)
                    }
                };
                // Znaczniki bloków sowa nie liczą się do tekstu, innych bloków tak.
                if !sowa {
                    let last = out.last_mut().unwrap();
                    last.2.push_str(t.trim_end());
                    last.2.push('\n');
                }
                continue;
            }
            if fence == Some(true) {
                continue;
            }
            if fence.is_none() && t.starts_with('#') {
                out.push((project::slug(t.trim_start_matches('#')), i + 1, String::new()));
                continue;
            }
            let last = out.last_mut().unwrap();
            last.2.push_str(l.trim_end());
            last.2.push('\n');
        }
        for s in out.iter_mut() {
            s.2 = s.2.trim().to_string();
        }
        out.retain(|s| !(s.0.is_empty() && s.2.is_empty()));
        out
    }
}

enum TyCmp {
    Same,
    Stricter,
    Looser(String),
    Unknown,
}

struct Rv<'a> {
    old: Side<'a>,
    new: Side<'a>,
    // None, gdy projekt nie jest biblioteką.
    api: Option<Api>,
    out: RefCell<Vec<Change>>,
}

const ARROW: &str = "  →  ";
// Najdłuższa linia powodu, dla którego przykład nie przechodzi.
const WHY: usize = 100;

impl<'a> Rv<'a> {
    fn new(old: (&'a Project, &'a Env<'a>), new: (&'a Project, &'a Env<'a>)) -> Rv<'a> {
        let side = |(p, env): (&'a Project, &'a Env<'a>)| Side { p, env, lines: RefCell::new(BTreeMap::new()) };
        let (old, new) = (side(old), side(new));
        let api = library::is_library(new.p).then(|| {
            let was = old.public();
            let (mut inputs, mut outputs) = (BTreeSet::new(), BTreeSet::new());
            for (d, _) in old.spec_fns().into_iter().filter(|(n, _)| was.contains(n)).map(|(_, x)| x) {
                d.params.iter().for_each(|p| old.reach(&p.ty, &mut inputs));
                d.ret.iter().for_each(|r| old.reach(r, &mut outputs));
            }
            Api { names: was.into_iter().chain(new.public()).map(str::to_string).collect(), inputs, outputs }
        });
        Rv { old, new, api, out: RefCell::new(vec![]) }
    }

    // Wszystkie zmiany w specyfikacji i testach, od najbardziej ryzykownej.
    fn changes(&self) -> Vec<Change> {
        self.toml();
        self.library();
        self.types();
        self.fns();
        self.cases();
        self.docs();
        self.kept();
        self.stored();
        let mut all = self.out.take();
        // Kolejność kategorii jest stała, a w kategorii zostaje kolejność z plików.
        all.sort_by_key(|c| c.cat);
        all
    }

    // Kolekcje, w których zostaną wartości sprzed zmiany typu.
    fn stored(&self) {
        let implies = |base: &str, old: &[Expr], new: &[Expr]| {
            let num = |e: &Expr| self.num(e, base, &[]);
            let dom = |e: &Expr| self.domain(&self.term_base(e, base, &[])?);
            solver::implies(old, new, &num, &dom)
        };
        for r in stored::rows(self.old.env, self.new.env, &implies) {
            self.out.borrow_mut().push(Change {
                cat: Cat::Data,
                level: if r.open && self.api.is_some() { Level::Major } else { Level::Patch },
                sym: r.coll,
                loc: r.at,
                text: r.text,
                note: r.note,
                caps: vec![],
            });
        }
    }

    // Przykłady ze starej wersji biblioteki, których nowy kod nie spełnia: aplikacja mogła na nich polegać.
    // Kodu w Ruście raport nie uruchamia, bo nikt go jeszcze nie zatwierdził.
    fn kept(&self) {
        let same = self.out.borrow().is_empty() && self.impl_stats().0 == 0;
        if self.api.is_none() || same || [&self.old, &self.new].iter().any(|s| rustlib::used(s.p)) {
            return;
        }
        let (of, nf, public) = (self.old.spec_fns(), self.new.spec_fns(), self.old.public());
        let all = of.iter().filter(|(n, _)| public.contains(*n) && nf.contains_key(*n));
        let all: Vec<(&str, usize)> = all.flat_map(|(n, (d, _))| (0..d.examples.len()).map(|i| (*n, i))).collect();
        for ((name, i), why) in all.iter().zip(ask::kept(self.old.p, self.new.p, &all)) {
            let Some(why) = why else { continue };
            let why = why.lines().map(|l| results::cut(l, WHY)).collect::<Vec<_>>().join("\n");
            let (o, ofile) = of[name];
            let ex = &o.examples[i.to_owned()];
            let (text, was) = (self.old.example_text(ofile, ex), format!("{}:{}", ofile.path, ex.line));
            // Usunięty przykład jest już na liście.
            if let Some(c) = self.out.borrow_mut().iter_mut().find(|c| c.cat == Cat::Test && c.sym == *name && c.loc == was) {
                c.note = Some(t!("the new version does not satisfy it\n{}", "nowa wersja go nie spełnia\n{}", why));
                continue;
            }
            let (d, f) = nf[name];
            let here = d.examples.iter().find(|e| self.new.example_text(f, e) == text).map(|e| format!("{}:{}", f.path, e.line));
            let moved = || self.new.case_texts().into_iter().find(|(_, t)| t.owner == *name && t.shown == text).map(|(p, t)| format!("{}:{}", p, t.line));
            let loc = here.or_else(moved).unwrap_or(was);
            self.push_api(Level::Major, Cat::Break, name, loc, t!("no longer passes: example {}", "już nie przechodzi: example {}", text), Some(why));
        }
    }

    fn push(&self, cat: Cat, sym: &str, loc: String, text: String, note: Option<String>) {
        self.push_api(Level::Patch, cat, sym, loc, text, note);
    }

    // Zmiana, którą może zauważyć aplikacja, gdy `sym` jest publiczną częścią biblioteki.
    fn push_api(&self, level: Level, cat: Cat, sym: &str, loc: String, text: String, note: Option<String>) {
        let level = self.level(sym, level);
        self.out.borrow_mut().push(Change {
            cat: if level == Level::Major && cat > Cat::Break { Cat::Break } else { cat },
            level,
            sym: sym.to_string(),
            loc,
            text,
            note,
            caps: vec![],
        });
    }

    fn level(&self, sym: &str, level: Level) -> Level {
        if self.api.as_ref().is_some_and(|a| a.names.contains(sym)) { level } else { Level::Patch }
    }

    // Ile waży ostrzejszy i luźniejszy typ. Aplikacja podaje wartość w parametrze, więc psuje ją ostrzejszy,
    // a wynik czyta, więc psuje ją luźniejszy. Typu, którego nie ma w żadnej funkcji, używa sama na oba sposoby.
    fn risk(&self, ty: &str) -> (Level, Level) {
        let Some(a) = &self.api else { return (Level::Patch, Level::Patch) };
        let (given, got) = (a.inputs.contains(ty), a.outputs.contains(ty));
        let of = |bad: bool| if bad { Level::Major } else { Level::Minor };
        (of(given || !got), of(got || !given))
    }

    fn push_cap(&self, level: Level, sym: &str, loc: String, text: String, caps: Vec<String>) {
        self.out.borrow_mut().push(Change {
            cat: Cat::Cap,
            level: self.level(sym, level),
            sym: sym.to_string(),
            loc,
            text,
            note: None,
            caps,
        });
    }

    // Czy term z warunku to liczba: value, value.pole, parametr funkcji.
    fn term_base(&self, e: &Expr, subject: &str, params: &[&Param]) -> Option<String> {
        match &e.kind {
            ExprKind::Ident(n) if n == VALUE => Some(subject.to_string()),
            ExprKind::Ident(n) => {
                let p = params.iter().find(|p| &p.name == n)?;
                Some(self.new.flatten(&p.ty).0)
            }
            ExprKind::Field { obj, name } => {
                let b = self.term_base(obj, subject, params)?;
                let t = self.new.field_ty(&b, name).or_else(|| self.old.field_ty(&b, name))?;
                let (nb, _) = if self.new.env.is_type(&t.to_string()) { self.new.flatten(&t) } else { self.old.flatten(&t) };
                Some(nb)
            }
            _ => None,
        }
    }

    fn num(&self, e: &Expr, subject: &str, params: &[&Param]) -> Option<Num> {
        match self.term_base(e, subject, params)?.as_str() {
            "Int" => Some(Num::Int),
            "Money" => Some(Num::Money),
            _ => None,
        }
    }

    // Warianty unii bez danych, np. InvoiceStatus → Issued, Paid; None dla innych typów.
    fn domain(&self, ty: &str) -> Option<Vec<String>> {
        let env = self.new.env;
        let t = TypeExpr::Name {
            name: ty.to_string(),
            args: vec![],
            cond: None,
            fields: None,
            line: 0,
        };
        let ls = env.leaves(&t);
        let plain = |v: &String| env.variants.get(v).is_some_and(|i| i.fields.is_none()) || crate::env::BUILTIN_UNIONS.iter().any(|(_, vs)| vs.contains(&v.as_str()));
        (ls.len() > 1 && ls.iter().all(plain)).then_some(ls)
    }

    fn cmp_ty(&self, old: &TypeExpr, new: &TypeExpr, params: &[&Param]) -> TyCmp {
        let oa: Vec<(String, Vec<Expr>)> = old.alts().iter().map(|t| self.old.flatten(t)).collect();
        let na: Vec<(String, Vec<Expr>)> = new.alts().iter().map(|t| self.new.flatten(t)).collect();
        if oa.len() == 1 && na.len() == 1 && oa[0].0 != na[0].0 {
            return TyCmp::Unknown;
        }
        let mut added = vec![];
        let mut stricter = oa.iter().any(|(ob, _)| !na.iter().any(|(b, _)| b == ob));
        let mut looser = None;
        let mut unknown = false;
        for (b, nc) in &na {
            let Some((_, oc)) = oa.iter().find(|(ob, _)| ob == b) else {
                added.push(b.clone());
                continue;
            };
            let num = |e: &Expr| self.num(e, b, params);
            let dom = |e: &Expr| -> Option<Vec<String>> { self.domain(&self.term_base(e, b, params)?) };
            match solver::implies(nc, oc, &num, &dom) {
                Verdict::Implied => {
                    if solver::implies(oc, nc, &num, &dom) != Verdict::Implied {
                        stricter = true;
                    }
                }
                Verdict::Counter(s) => {
                    looser.get_or_insert(t!("allows e.g. {}", "dopuszcza np. {}", s));
                }
                Verdict::Unknown => unknown = true,
            }
        }
        if !added.is_empty() {
            let w = if added.len() == 1 { tr("new variant", "nowy wariant") } else { tr("new variants", "nowe warianty") };
            return TyCmp::Looser(format!("{} {}", w, added.join(", ")));
        }
        if let Some(n) = looser {
            return TyCmp::Looser(n);
        }
        if unknown {
            TyCmp::Unknown
        } else if stricter {
            TyCmp::Stricter
        } else {
            TyCmp::Same
        }
    }

    // `risk`: ile waży dla aplikacji ostrzejszy i luźniejszy warunek w tym miejscu.
    fn emit(&self, c: TyCmp, looser: Cat, risk: (Level, Level), sym: &str, loc: String, text: String) {
        match c {
            TyCmp::Same => self.push(Cat::Plain, sym, loc, text, Some(tr("same meaning", "to samo znaczenie").into())),
            TyCmp::Stricter => self.push_api(risk.0, Cat::Plain, sym, loc, text, Some(tr("stricter condition", "ostrzejszy warunek").into())),
            TyCmp::Looser(n) => self.push_api(risk.1, looser, sym, loc, text, Some(n)),
            TyCmp::Unknown => self.push_api(Level::Major, looser, sym, loc, text, Some(tr("could not compare", "nie udało się porównać").into())),
        }
    }

    // `value <= 100  →  value <= 1000`, gdy zmienia się tylko warunek, a inaczej całe typy.
    fn change_text(old: &TypeExpr, new: &TypeExpr) -> String {
        // W unii z jednym zmienionym członem wystarczy ten człon.
        let (oa, na) = (old.alts(), new.alts());
        if oa.len() > 1 && oa.len() == na.len() {
            let diff: Vec<usize> = (0..oa.len()).filter(|i| oa[*i].to_string() != na[*i].to_string()).collect();
            if diff.len() == 1 {
                return Rv::change_text(oa[diff[0]], na[diff[0]]);
            }
        }
        if let (
            TypeExpr::Name {
                name: a,
                args: aa,
                cond: Some(ca),
                ..
            },
            TypeExpr::Name {
                name: b,
                args: ba,
                cond: Some(cb),
                ..
            },
        ) = (old, new)
        {
            if a == b && aa.len() == ba.len() {
                return format!("{}{}{}", ca, ARROW, cb);
            }
        }
        format!("{}{}{}", old, ARROW, new)
    }

    // ---------- biblioteka ----------

    // Nazwa i to, co widać z aplikacji. Ten sam typ albo funkcja w innym pliku src/ to dla projektu żadna zmiana,
    // a dla aplikacji wszystko: publiczny jest tylko src/<nazwa>.sowa.
    fn library(&self) {
        let Some(api) = &self.api else { return };
        let (old, new) = (&self.old.p.name, &self.new.p.name);
        if old != new {
            self.out.borrow_mut().push(Change {
                cat: Cat::Break,
                level: Level::Major,
                sym: new.clone(),
                loc: "sowa.toml".into(),
                text: t!("library name: {}{}{}", "nazwa biblioteki: {}{}{}", old, ARROW, new),
                note: None,
                caps: vec![],
            });
        }
        let places = |s: &Side| -> BTreeMap<String, String> {
            let types = s.spec_types().into_iter().map(|(n, (t, f))| (n.to_string(), format!("{}:{}", f.path, t.line)));
            types.chain(s.spec_fns().into_iter().map(|(n, (d, f))| (n.to_string(), format!("{}:{}", f.path, d.line)))).collect()
        };
        let (was, now, before, after) = (self.old.public(), self.new.public(), places(&self.old), places(&self.new));
        for name in &api.names {
            let (Some(_), Some(loc)) = (before.get(name), after.get(name)) else { continue };
            let (level, text) = match (was.contains(name.as_str()), now.contains(name.as_str())) {
                (true, false) => (Level::Major, t!("no longer in {}/{}.sowa, so apps cannot see it", "już nie w {}/{}.sowa, więc aplikacja tego nie widzi", self.new.p.src_dir, new)),
                (false, true) => (Level::Minor, t!("now in {}/{}.sowa, so apps can see it", "teraz w {}/{}.sowa, więc widzi to aplikacja", self.new.p.src_dir, new)),
                _ => continue,
            };
            self.push_api(level, Cat::Plain, name, loc.clone(), text, None);
        }
    }

    // ---------- sowa.toml ----------

    // Nowa biblioteka mogła dojść tylko dlatego, że używa jej inna, a w kodzie projektu tego nie widać.
    fn users(&self, e: &Entry) -> String {
        let libs = &self.new.p.libs;
        let Some(this) = libs.iter().find(|l| l.name == e.key) else { return String::new() };
        let users: Vec<&str> = libs.iter().filter(|l| l.proj.libs.iter().any(|x| x.path == this.path)).map(|l| &*l.name).collect();
        if users.is_empty() { String::new() } else { t!(", used by {}", ", używa jej {}", users.join(", ")) }
    }

    fn toml(&self) {
        let sec = |p: &'a Project, s: &str| -> &'a Vec<Entry> { p.toml.get(s).unwrap_or(empty_ref()) };
        for (s, cat_new, cat_changed, what) in [
            ("resources", Cat::Cap, Cat::Cap, tr("resource", "zasób")),
            ("resources.test", Cat::Test, Cat::Test, tr("test resource", "zasób testowy")),
            // Biblioteka to cudzy kod w programie, więc stoi na górze, choć sama nie dostaje uprawnień.
            (library::SECTION, Cat::Cap, Cat::Cap, tr("library", "biblioteka")),
        ] {
            let git = |e: &'a Entry| gitlib::pin(e).ok().filter(|_| s == library::SECTION && gitlib::is_git(e));
            let desc = |e: &'a Entry| {
                if s != library::SECTION {
                    return res_desc(&e.value);
                }
                let Some((rust, mut path)) = library::dir(e) else { return val_text(&e.value) };
                if let Some(pin) = git(e) {
                    path = if pin.is_branch() {
                        t!("{} from branch {} (unreleased code)", "{} z gałęzi {} (niewydany kod)", pin.url, pin.version)
                    } else {
                        format!("{} {}", pin.url, pin.version)
                    };
                }
                let rust = if rust { tr(", Rust code: can read files and use the network", ", kod w Ruście: może czytać pliki i łączyć się z siecią") } else { "" };
                let name = e.value.str("name").map_or(String::new(), |n| t!(" ({} as {})", " ({} jako {})", n, e.key));
                format!("{}{}{}", path, name, rust)
            };
            let adj = |m: &str, f: &str| if s == library::SECTION { f.to_string() } else { m.to_string() };
            let (o, n) = (sec(self.old.p, s), sec(self.new.p, s));
            // Linia 0: zasób bez wpisu, wzięty z parametru main. Nowy albo usunięty widać w sygnaturze main.
            let at = |line: usize| if line == 0 { "sowa.toml".to_string() } else { format!("sowa.toml:{}", line) };
            for e in n {
                let loc = at(e.line);
                match o.iter().find(|x| x.key == e.key) {
                    None if e.line == 0 => {}
                    None => {
                        let note = git(e).and_then(|p| gitlib::link(&p, None));
                        let users = if s == library::SECTION { self.users(e) } else { String::new() };
                        self.push(cat_new, &e.key, loc, format!("{} {} {}{}", adj(tr("new", "nowy"), "nowa"), what, desc(e), users), note)
                    }
                    Some(x) if val_text(&x.value) != val_text(&e.value) => {
                        let (was, now) = (git(x), git(e));
                        let same = was.as_ref().zip(now.as_ref()).filter(|_| desc(x) == desc(e)).map(|(a, b)| a.hash == b.hash);
                        let text = match same {
                            // Np. zniknęło pole commit z dawnego wpisu.
                            Some(true) => t!("{}, the same contents", "{}, ta sama treść", desc(e)),
                            // Wydana wersja nie powinna się zmieniać, więc inny hash przy tym samym numerze to sygnał ataku.
                            Some(false) => t!("{}, but with different contents than before", "{}, ale z inną treścią niż dotąd", desc(e)),
                            None => format!("{}{}{}", desc(x), ARROW, desc(e)),
                        };
                        let text = format!("{} {}: {}", adj(tr("changed", "zmieniony"), tr("changed", "zmieniona")), what, text);
                        let note = now.as_ref().filter(|_| same != Some(true)).map(|p| {
                            let more = t!("what changed in it: sowa review --base REF {}", "co się w niej zmieniło: sowa review --base REF {}", gitlib::place(e));
                            gitlib::link(p, was.as_ref()).map_or(more.clone(), |l| format!("{}\n{}", more, l))
                        });
                        // Aplikacja ma jedną wersję każdej biblioteki, więc musi zmienić tę razem ze swoim kodem, który jej używa.
                        let moves = was.as_ref().zip(now.as_ref()).is_some_and(|(a, b)| {
                            gitlib::same_url(a.url) != gitlib::same_url(b.url) || gitlib::series(a.version) != gitlib::series(b.version)
                        });
                        self.out.borrow_mut().push(Change {
                            cat: if same == Some(true) { Cat::Plain } else { cat_changed },
                            level: if moves && self.api.is_some() { Level::Major } else { Level::Patch },
                            sym: e.key.clone(),
                            loc,
                            text,
                            note,
                            caps: vec![],
                        });
                    }
                    _ => {}
                }
            }
            for x in o {
                if x.line > 0 && !n.iter().any(|e| e.key == x.key) {
                    let cat = if s == "resources.test" { Cat::Test } else { Cat::Plain };
                    self.push(cat, &x.key, at(x.line), format!("{} {}", adj(tr("deleted", "usunięty"), tr("deleted", "usunięta")), what), None);
                }
            }
        }
        self.rust_code();
        // Pozostałe sekcje. [review] mówi, kto zatwierdza, więc stoi przy uprawnieniach.
        let mut names: BTreeSet<&String> = self.new.p.toml.keys().collect();
        names.extend(self.old.p.toml.keys());
        for s in names {
            if s == "resources" || s == "resources.test" || s == library::SECTION {
                continue;
            }
            // Limit czasu i pamięci programu chroni gospodarza, więc jego podniesienie i usunięcie to osłabienie.
            if s == "program" {
                let (o, n) = (sec(self.old.p, s), sec(self.new.p, s));
                for e in n {
                    let (loc, new) = (format!("sowa.toml:{}", e.line), val_text(&e.value));
                    match (o.iter().find(|x| x.key == e.key), &e.value) {
                        (None, _) if !self.old.p.toml.is_empty() => {
                            self.push(Cat::Plain, &e.key, loc, format!("[program] {} = {}", e.key, new), None)
                        }
                        (Some(x), value) if val_text(&x.value) != new => {
                            let looser = matches!((&x.value, value), (Value::Int(a), Value::Int(b)) if b > a);
                            let text = format!("[program] {}: {}{}{}", e.key, val_text(&x.value), ARROW, new);
                            self.push(if looser { Cat::Weak } else { Cat::Plain }, &e.key, loc, text, None);
                        }
                        _ => {}
                    }
                }
                for x in o {
                    if !n.iter().any(|e| e.key == x.key) {
                        let text = t!("deleted limit [program] {} (was {})", "usunięty limit [program] {} (było {})", x.key, val_text(&x.value));
                        self.push(Cat::Weak, &x.key, "sowa.toml".into(), text, None);
                    }
                }
                continue;
            }
            let cat = if s == "review" { Cat::Cap } else { Cat::Plain };
            let (o, n) = (sec(self.old.p, s), sec(self.new.p, s));
            if s == "test" {
                // Bez wpisu obowiązuje liczba domyślna, więc tekst podaje obie. Mniej losowych danych to słabsze testy.
                let (a, b) = (self.old.p.cases, self.new.p.cases);
                if a != b {
                    let line = n.first().or(o.first()).map_or(0, |e| e.line);
                    let text = t!("[test] cases: {}{}{} random inputs per result condition", "[test] cases: {}{}{} losowych danych na warunek wyniku", a, ARROW, b);
                    self.push(if b < a { Cat::Test } else { Cat::Plain }, "cases", format!("sowa.toml:{}", line), text, None);
                }
                continue;
            }
            let label = |k: &str| if s.is_empty() { k.to_string() } else { format!("[{}] {}", s, k) };
            for e in n {
                let loc = format!("sowa.toml:{}", e.line);
                match o.iter().find(|x| x.key == e.key) {
                    None if !self.old.p.toml.is_empty() => {
                        self.push(cat, &e.key, loc, format!("{} = {}", label(&e.key), val_text(&e.value)), None)
                    }
                    Some(x) if val_text(&x.value) != val_text(&e.value) => self.push(
                        cat,
                        &e.key,
                        loc,
                        format!("{}: {}{}{}", label(&e.key), val_text(&x.value), ARROW, val_text(&e.value)),
                        None,
                    ),
                    _ => {}
                }
            }
            for x in o {
                if !n.iter().any(|e| e.key == x.key) {
                    self.push(cat, &x.key, format!("sowa.toml:{}", x.line), t!("deleted {}", "usunięte {}", label(&x.key)), None);
                }
            }
        }
    }

    // Adres zasobu przy parametrze-uprawnieniu: `(mail: smtp://smtp.webid.pl:587)`.
    fn annot(&self, pname: &str, ty: &str) -> String {
        let want = if ty == "DbRead" { "Db" } else { ty };
        let res = self.new.p.toml.get("resources").cloned().unwrap_or_default();
        let of_type: Vec<&Entry> = res.iter().filter(|e| e.value.str("type") == Some(want)).collect();
        let e = of_type
            .iter()
            .find(|e| e.key == pname)
            .or_else(|| if of_type.len() == 1 { of_type.first() } else { None });
        match e {
            Some(e) => match first_field(&e.value) {
                Some(v) => format!("{}: {}", e.key, v),
                None => e.key.clone(),
            },
            None => pname.to_string(),
        }
    }

    // ---------- typy ----------

    fn dirs(&self, sym: &str, loc: &str, od: &[Directive], nd: &[Directive]) {
        let text = |ds: &[Directive], k: &str| -> Vec<String> {
            ds.iter().filter(|d| d.kind == k).map(|d| d.text.split_whitespace().collect::<Vec<_>>().join(" ")).collect()
        };
        let (a, b) = (text(od, "desc"), text(nd, "desc"));
        if a != b {
            let w = if a.is_empty() {
                tr("new desc", "nowy desc")
            } else if b.is_empty() {
                tr("deleted desc", "usunięty desc")
            } else {
                tr("changed desc", "zmieniony desc")
            };
            self.push(Cat::Plain, sym, loc.to_string(), w.into(), None);
        }
        for k in ["doc", "why"] {
            let (a, b) = (text(od, k), text(nd, k));
            for x in b.iter().filter(|x| !a.contains(x)) {
                self.push(Cat::Plain, sym, loc.to_string(), t!("new {} {}", "nowy {} {}", k, x), None);
            }
            for x in a.iter().filter(|x| !b.contains(x)) {
                self.push(Cat::Plain, sym, loc.to_string(), t!("deleted {} {}", "usunięty {} {}", k, x), None);
            }
        }
    }

    // Funkcje ze specyfikacji, w których wyniku może stać ten człon unii.
    fn in_results(&self, term: &TypeExpr) -> Vec<String> {
        let leaves = self.new.env.leaves(term);
        let mut out = vec![];
        for (name, (d, _)) in self.new.spec_fns() {
            if let Some(r) = &d.ret {
                let rl = self.new.env.leaves(r);
                if leaves.iter().any(|l| rl.contains(l)) {
                    out.push(name.to_string());
                }
            }
        }
        out
    }

    fn fields(&self, sym: &str, path: &str, prefix: &str, of: &[Field], nf: &[Field]) {
        for f in nf {
            let loc = format!("{}:{}", path, f.line);
            match of.iter().find(|x| x.name == f.name) {
                None => self.push_api(Level::Major, Cat::Plain, sym, loc, t!("{}new field {}: {}", "{}nowe pole {}: {}", prefix, f.name, f.ty), None),
                Some(x) if x.ty.to_string() != f.ty.to_string() => {
                    let c = self.cmp_ty(&x.ty, &f.ty, &[]);
                    self.emit(c, Cat::Weak, self.risk(sym), sym, loc, t!("{}field {}: {}", "{}pole {}: {}", prefix, f.name, Rv::change_text(&x.ty, &f.ty)));
                }
                _ => {}
            }
        }
        for x in of.iter().filter(|x| !nf.iter().any(|f| f.name == x.name)) {
            self.push_api(Level::Major, Cat::Plain, sym, format!("{}:{}", path, x.line), t!("{}deleted field {}", "{}usunięte pole {}", prefix, x.name), None);
        }
    }

    fn types(&self) {
        let (ot, nt) = (self.old.spec_types(), self.new.spec_types());
        for (name, (t, f)) in &nt {
            let loc = format!("{}:{}", f.path, t.line);
            let Some((o, _)) = ot.get(name) else {
                self.push_api(Level::Minor, Cat::Plain, name, loc, tr("new type", "nowy typ").into(), None);
                continue;
            };
            self.dirs(name, &loc, &o.directives, &t.directives);
            match (&o.body, &t.body) {
                (TypeBody::Record(a), TypeBody::Record(b)) => self.fields(name, &f.path, "", a, b),
                (TypeBody::Rhs(a), TypeBody::Rhs(b))
                    if a.len() == 1 && b.len() == 1 && self.old.is_refine(&a[0]) && self.new.is_refine(&b[0]) =>
                {
                    if a[0].to_string() != b[0].to_string() {
                        let c = self.cmp_ty(&a[0], &b[0], &[]);
                        self.emit(c, Cat::Weak, self.risk(name), name, loc, Rv::change_text(&a[0], &b[0]));
                    }
                }
                (TypeBody::Rhs(a), TypeBody::Rhs(b))
                    if !(a.len() == 1 && self.old.is_refine(&a[0])) && !(b.len() == 1 && self.new.is_refine(&b[0])) =>
                {
                    let key = |t: &TypeExpr| match t {
                        TypeExpr::Name { name, .. } => name.clone(),
                        t => t.to_string(),
                    };
                    // Warianty po rozwinięciu nazw unii: `type E = FileError` ma te same, co
                    // `type E = NoFile | FileRefused`.
                    let (ol, nl) = (
                        self.old.env.leaves(&TypeExpr::Union(a.clone())),
                        self.new.env.leaves(&TypeExpr::Union(b.clone())),
                    );
                    let line_of = |v: &str| {
                        b.iter()
                            .find_map(|x| match x {
                                TypeExpr::Name { name, line, .. } if name == v => Some(*line),
                                _ => None,
                            })
                            .unwrap_or(t.line)
                    };
                    for v in nl.iter().filter(|v| !ol.contains(v)) {
                        let tloc = format!("{}:{}", f.path, line_of(v));
                        let leaf = TypeExpr::Name {
                            name: v.clone(),
                            args: vec![],
                            cond: None,
                            fields: None,
                            line: 0,
                        };
                        let fns = self.in_results(&leaf);
                        if fns.is_empty() {
                            self.push_api(self.risk(name).1, Cat::Plain, name, tloc, t!("new variant {}", "nowy wariant {}", v), None);
                        } else {
                            let mut list = fns.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
                            if fns.len() > 3 {
                                list.push_str(&t!(" and {} more", " i {} innych", fns.len() - 3));
                            }
                            self.push_api(self.risk(name).1, Cat::Weak, name, tloc, t!("new variant {}", "nowy wariant {}", v), Some(t!("in the result of {}", "w wyniku {}", list)));
                        }
                    }
                    for v in ol.iter().filter(|v| !nl.contains(v)) {
                        self.push_api(Level::Major, Cat::Plain, name, loc.clone(), t!("deleted variant {}", "usunięty wariant {}", v), None);
                    }
                    // Ten sam człon po obu stronach: pola wariantu albo warunek.
                    for term in b {
                        let Some(x) = a.iter().find(|x| key(x) == key(term)) else { continue };
                        let tl = match term {
                            TypeExpr::Name { line, .. } => *line,
                            _ => t.line,
                        };
                        let tloc = format!("{}:{}", f.path, tl);
                        if let (TypeExpr::Name { fields: Some(fa), .. }, TypeExpr::Name { fields: Some(fb), .. }) = (x, term) {
                            self.fields(name, &f.path, &format!("{}: ", key(term)), fa, fb);
                        } else if x.to_string() != term.to_string() && self.new.is_refine(term) {
                            let c = self.cmp_ty(x, term, &[]);
                            self.emit(c, Cat::Weak, self.risk(name), name, tloc, Rv::change_text(x, term));
                        }
                    }
                }
                _ => {
                    let show = |t: &TypeDecl| docslock::type_text(t).replace('\n', ";");
                    self.push_api(
                        Level::Major,
                        Cat::Weak,
                        name,
                        loc,
                        format!("{}{}{}", show(o), ARROW, show(t)),
                        Some(tr("could not compare", "nie udało się porównać").into()),
                    );
                }
            }
        }
        for (name, (o, f)) in &ot {
            if !nt.contains_key(name) {
                self.push_api(Level::Major, Cat::Plain, name, format!("{}:{}", f.path, o.line), tr("deleted type", "usunięty typ").into(), None);
            }
        }
        let was = self.old.published();
        for (name, (t, f)) in self.new.published().into_iter().filter(|(n, _)| ot.contains_key(n)) {
            self.dirs(name, &format!("{}:{}", f.path, t.line), was.get(name).map_or(&[], |(o, _)| &o.directives), &t.directives);
        }
    }

    // ---------- funkcje ----------

    fn fns(&self) {
        let (of, nf) = (self.old.spec_fns(), self.new.spec_fns());
        for (name, (d, f)) in &nf {
            let loc = format!("{}:{}", f.path, d.line);
            let Some((o, ofile)) = of.get(name) else {
                let caps: Vec<&Param> = d.params.iter().filter(|p| is_cap(&p.ty)).collect();
                if caps.is_empty() {
                    self.push_api(Level::Minor, Cat::Plain, name, loc, tr("new function", "nowa funkcja").into(), None);
                } else {
                    let tys: Vec<String> = caps.iter().map(|p| p.ty.to_string()).collect();
                    let res: Vec<String> = caps.iter().map(|p| self.annot(&p.name, &p.ty.to_string())).collect();
                    let mut uniq = tys.clone();
                    uniq.dedup();
                    self.push_cap(Level::Minor, name, loc, t!("new function with {} ({})", "nowa funkcja z {} ({})", uniq.join(", "), res.join(", ")), tys);
                }
                continue;
            };
            self.dirs(name, &loc, &o.directives, &d.directives);
            let params: Vec<&Param> = d.params.iter().chain(o.params.iter()).collect();
            for p in &d.params {
                let ploc = format!("{}:{}", f.path, p.line);
                let pt = p.ty.to_string();
                match o.params.iter().find(|x| x.name == p.name) {
                    None if is_cap(&p.ty) => self.push_cap(
                        Level::Major,
                        name,
                        ploc,
                        t!("new permission {} ({})", "nowe uprawnienie {} ({})", pt, self.annot(&p.name, &pt)),
                        vec![pt.clone()],
                    ),
                    None => self.push_api(Level::Major, Cat::Plain, name, ploc, t!("new parameter {}: {}", "nowy parametr {}: {}", p.name, pt), None),
                    Some(x) if x.ty.to_string() != pt => {
                        let xt = x.ty.to_string();
                        if is_cap(&x.ty) || is_cap(&p.ty) {
                            let narrower = xt == "Db" && pt == "DbRead" || !is_cap(&p.ty);
                            let text = t!("permission {}: {}{}{}", "uprawnienie {}: {}{}{}", p.name, xt, ARROW, pt);
                            if narrower {
                                self.push_api(Level::Major, Cat::Plain, name, ploc, text, None);
                            } else {
                                let t = format!("{} ({})", text, self.annot(&p.name, &pt));
                                self.push_cap(Level::Major, name, ploc, t, vec![pt.clone()]);
                            }
                        } else {
                            let c = self.cmp_ty(&x.ty, &p.ty, &params);
                            self.emit(c, Cat::Wide, (Level::Major, Level::Minor), name, ploc, t!("parameter {}: {}", "parametr {}: {}", p.name, Rv::change_text(&x.ty, &p.ty)));
                        }
                    }
                    _ => {}
                }
            }
            for x in o.params.iter().filter(|x| !d.params.iter().any(|p| p.name == x.name)) {
                let t = if is_cap(&x.ty) {
                    t!("no longer takes permission {}: {}", "bez uprawnienia {}: {}", x.name, x.ty)
                } else {
                    t!("deleted parameter {}", "usunięty parametr {}", x.name)
                };
                self.push_api(Level::Major, Cat::Plain, name, loc.clone(), t, None);
            }
            // Argumenty podaje się po kolei, więc ta sama lista w innej kolejności zmienia stare wywołania.
            let common = |a: &FnDecl, b: &FnDecl| -> Vec<String> {
                let both = a.params.iter().filter(|p| b.params.iter().any(|x| x.name == p.name));
                both.map(|p| p.name.clone()).collect()
            };
            let (was, now) = (common(o, d), common(d, o));
            if was != now {
                let text = t!("parameter order: {}{}{}", "kolejność parametrów: {}{}{}", was.join(", "), ARROW, now.join(", "));
                self.push_api(Level::Major, Cat::Plain, name, loc.clone(), text, None);
            }
            match (&o.ret, &d.ret) {
                (Some(a), Some(b)) if a.to_string() != b.to_string() => {
                    let c = self.cmp_ty(a, b, &params);
                    // `try` oddaje wyżej wszystko poza pierwszym członem, a bez innych członów to błąd.
                    let (oa, na) = (a.alts(), b.alts());
                    let same_try = self.old.flatten(oa[0]).0 == self.new.flatten(na[0]).0 && (oa.len() == 1 || na.len() > 1);
                    let stricter = if same_try { Level::Minor } else { Level::Major };
                    self.emit(c, Cat::Weak, (stricter, Level::Major), name, loc.clone(), t!("result: {}", "wynik: {}", Rv::change_text(a, b)));
                }
                (None, Some(b)) => self.push_api(Level::Minor, Cat::Plain, name, loc.clone(), t!("result: none{}{}", "wynik: brak{}{}", ARROW, b), None),
                (Some(a), None) => self.push_api(
                    Level::Major,
                    Cat::Weak,
                    name,
                    loc.clone(),
                    t!("result: {}{}none", "wynik: {}{}brak", a, ARROW),
                    Some(tr("could not compare", "nie udało się porównać").into()),
                ),
                _ => {}
            }
            let (ot, nt) = (self.old.tests(o, ofile), self.new.tests(d, f));
            // To samo twierdzenie, tylko pod innym słowem: property zmienione na proof albo odwrotnie.
            let other = |ts: &[(&str, String, usize)], k: &str, text: &str| {
                let of = |k2: &str| cases::covers(k, k2) || cases::covers(k2, k);
                ts.iter().find(|(k2, t2, _)| *k2 != k && of(k2) && t2 == text).map(|t| t.2)
            };
            for (k, text, line) in &ot {
                if !nt.iter().any(|(k2, t2, _)| k2 == k && t2 == text) {
                    let loc = format!("{}:{}", ofile.path, line);
                    if let Some(now) = other(&nt, k, text) {
                        let loc = format!("{}:{}", f.path, now);
                        if *k == "proof" {
                            let note = tr("no proof, checked only on random inputs", "bez dowodu, sprawdzane tylko na losowych danych");
                            self.push_api(Level::Major, Cat::Weak, name, loc, format!("proof{}property: {}", ARROW, text), Some(note.into()));
                        } else {
                            self.push(Cat::Plain, name, loc, format!("property{}proof: {}", ARROW, text), Some(tr("stronger test", "mocniejszy test").into()));
                        }
                        continue;
                    }
                    if self.new.in_cases(name, k, text) {
                        self.push(Cat::Plain, name, loc, t!("{} moved to {}/", "{} przeniesiony do {}/", k, self.new.p.tests_dir), None);
                    } else {
                        self.push_api(Level::Major, Cat::Test, name, loc, format!("{} {}", k, text), None);
                    }
                }
            }
            for (k, text, line) in &nt {
                if !ot.iter().any(|(k2, t2, _)| k2 == k && t2 == text) && other(&ot, k, text).is_none() {
                    self.push(Cat::Plain, name, format!("{}:{}", f.path, line), t!("new {}", "nowy {}", k), None);
                }
            }
        }
        for (name, (o, f)) in &of {
            if nf.contains_key(name) {
                continue;
            }
            let loc = format!("{}:{}", f.path, o.line);
            if let Some((_, d, to)) = self.new.test_fns().into_iter().find(|x| x.0 == *name) {
                let (at, moved) = (format!("{}:{}", to.path, d.line), t!("moved to {}/", "przeniesiona do {}/", self.new.p.tests_dir));
                if self.new.body_text(name) == self.old.body_text(name) {
                    self.push_api(Level::Major, Cat::Plain, name, at, moved, None);
                } else {
                    self.push_api(Level::Major, Cat::Test, name, at, t!("{} and changed", "{} i zmieniona", moved), None);
                }
                for (k, text, line) in self.old.tests(o, f).iter().filter(|(k, text, _)| !self.new.in_cases(name, k, text)) {
                    self.push(Cat::Test, name, format!("{}:{}", f.path, line), format!("{} {}", k, text), None);
                }
            } else if o.examples.len() + o.properties.len() > 0 {
                self.push_api(Level::Major, Cat::Test, name, loc, t!("deleted function ({})", "usunięta funkcja ({})", counts(&[o])), None);
            } else {
                self.push_api(Level::Major, Cat::Plain, name, loc, tr("deleted function", "usunięta funkcja").into(), None);
            }
        }
        // Nagłówki plików.
        for f in self.new.p.files.iter().filter(|f| !f.is_impl) {
            if let Some(o) = self.old.p.files.iter().find(|x| x.path == f.path) {
                self.dirs(&f.path, &format!("{}:1", f.path), &o.header, &f.header);
            }
        }
    }

    // ---------- tests/ ----------

    // Dodane testy to jedna linia na funkcję albo plik. Usunięte i zmienione stoją po kolei.
    fn cases(&self) {
        let (old, new) = (self.old.case_texts(), self.new.case_texts());
        let fns = self.new.spec_fns();
        for (name, d, f) in self.new.test_fns() {
            if let Some((_, o, _)) = self.old.test_fns().iter().find(|x| x.0 == name) {
                self.dirs(name, &format!("{}:{}", f.path, d.line), &o.directives, &d.directives);
            }
        }
        let mut added: Vec<(&str, &str, usize, usize)> = vec![];
        for (path, t) in new.iter().filter(|(_, t)| t.kind != cases::BODY) {
            if old.iter().any(|(_, o)| o.same(t)) || self.old.in_spec(t) || t.kind == "test" && old.iter().any(|(p, o)| p == path && o.kind == "test" && o.owner == t.owner) {
                continue;
            }
            let sym = if t.kind == "test" { "test" } else { t.owner.as_str() };
            match added.iter_mut().find(|(s, p, ..)| *s == sym && p == path) {
                Some(x) => x.3 += 1,
                None => added.push((sym, path, t.line, 1)),
            }
        }
        let mut gone: Vec<(&str, &str, usize, usize)> = vec![];
        for (path, t) in &old {
            if new.iter().any(|(_, n)| n.same(t)) || self.new.in_spec(t) {
                continue;
            }
            if t.kind == cases::BODY {
                let (at, what) = match new.iter().find(|(_, n)| n.kind == cases::BODY && n.owner == t.owner) {
                    Some((p, n)) => (format!("{}:{}", p, n.line), tr("changed test function", "zmieniona funkcja do testów")),
                    None => (format!("{}:{}", path, t.line), tr("deleted test function", "usunięta funkcja do testów")),
                };
                self.push(Cat::Test, &t.owner, at, what.into(), None);
                continue;
            }
            if t.kind != "test" && !fns.contains_key(t.owner.as_str()) && !self.new.is_test(&t.owner) {
                match gone.iter_mut().find(|(s, p, ..)| *s == t.owner && p == path) {
                    Some(x) => x.3 += 1,
                    None => gone.push((&t.owner, path, t.line, 1)),
                }
                continue;
            }
            let loc = |line: usize| format!("{}:{}", path, line);
            if t.kind != "test" {
                self.push(Cat::Test, &t.owner, loc(t.line), format!("{} {}", t.kind, t.shown), None);
            } else if let Some((_, n)) = new.iter().find(|(p, n)| p == path && n.kind == "test" && n.owner == t.owner) {
                self.push(Cat::Test, "test", loc(n.line), t!("{}: changed steps", "{}: zmienione kroki", t.owner), None);
            } else {
                self.push(Cat::Test, "test", loc(t.line), t.owner.clone(), None);
            }
        }
        for (sym, path, line, n) in gone {
            let text = t!("deleted with the function: {}", "usunięte razem z funkcją: {}", plural(n, ["test", "tests"], ["test", "testy", "testów"]));
            self.push(Cat::Test, sym, format!("{}:{}", path, line), text, None);
        }
        for (sym, path, line, n) in added {
            self.push(Cat::Plain, sym, format!("{}:{}", path, line), plural(n, ["new test", "new tests"], ["nowy test", "nowe testy", "nowych testów"]), None);
        }
    }

    // ---------- docs/ ----------

    fn docs(&self) {
        let norm = |c: &str| -> String {
            c.lines().map(|l| l.trim()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
        };
        let first = |c: &str| -> String {
            let l = c.lines().map(|l| l.trim()).find(|l| !l.is_empty()).unwrap_or("");
            if c.lines().filter(|l| !l.trim().is_empty()).count() > 1 {
                format!("{} …", l)
            } else {
                l.to_string()
            }
        };
        let dd = |p: &Project| p.docs_dir.clone();
        for md in &self.new.p.docs {
            let path = format!("{}/{}", dd(self.new.p), md.rel);
            let Some(o) = self.old.p.docs.iter().find(|x| x.rel == md.rel) else {
                self.push(Cat::Plain, &md.rel, format!("{}:1", path), tr("new file", "nowy plik").into(), None);
                continue;
            };
            let opath = format!("{}/{}", dd(self.old.p), o.rel);
            for (line, code) in &o.blocks {
                if !md.blocks.iter().any(|(_, c)| norm(c) == norm(code)) {
                    let sym = docslock::section_of(o, *line);
                    self.push(Cat::Test, &sym, format!("{}:{}", opath, line), t!("sowa block: {}", "blok sowa: {}", first(code)), None);
                }
            }
            for (line, code) in &md.blocks {
                if !o.blocks.iter().any(|(_, c)| norm(c) == norm(code)) {
                    let sym = docslock::section_of(md, *line);
                    self.push(Cat::Plain, &sym, format!("{}:{}", path, line), tr("new sowa block", "nowy blok sowa").into(), None);
                }
            }
            let (os, ns) = (self.old.sections(o), self.new.sections(md));
            let sym = |a: &str| if a.is_empty() { md.rel.clone() } else { format!("{}#{}", md.rel, a) };
            for (a, line, text) in &ns {
                let loc = format!("{}:{}", path, line);
                match os.iter().find(|x| &x.0 == a) {
                    None => self.push(Cat::Plain, &sym(a), loc, tr("new section", "nowa sekcja").into(), None),
                    Some(x) if &x.2 != text => self.push(Cat::Plain, &sym(a), loc, tr("changed text", "zmieniony tekst").into(), None),
                    _ => {}
                }
            }
            for (a, line, _) in os.iter().filter(|x| !ns.iter().any(|y| y.0 == x.0)) {
                self.push(Cat::Plain, &sym(a), format!("{}:{}", opath, line), tr("deleted section", "usunięta sekcja").into(), None);
            }
        }
        for o in &self.old.p.docs {
            if self.new.p.docs.iter().any(|x| x.rel == o.rel) {
                continue;
            }
            let opath = format!("{}/{}", dd(self.old.p), o.rel);
            self.push(Cat::Plain, &o.rel, format!("{}:1", opath), tr("deleted file", "usunięty plik").into(), None);
            for (line, code) in &o.blocks {
                let sym = docslock::section_of(o, *line);
                self.push(Cat::Test, &sym, format!("{}:{}", opath, line), t!("sowa block: {}", "blok sowa: {}", first(code)), None);
            }
        }
    }

    // Kod biblioteki w Ruście może zrobić wszystko, więc jego zmiana stoi przy uprawnieniach.
    fn rust_code(&self) {
        let read = |s: &Side| if s.p.rust { crate::rustlib::files(&s.p.root) } else { BTreeMap::new() };
        let (old, new) = (read(&self.old), read(&self.new));
        let names: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
        let names: Vec<&str> = names.into_iter().filter(|f| old.get(*f) != new.get(*f)).map(String::as_str).collect();
        if !names.is_empty() {
            let what = match (old.is_empty(), new.is_empty()) {
                (true, _) => tr("new", "nowy"),
                (_, true) => tr("deleted", "usunięty"),
                _ => tr("changed", "zmieniony"),
            };
            let cat = if new.is_empty() { Cat::Plain } else { Cat::Cap };
            self.push(cat, "rust", "rust/".into(), t!("{} Rust code that the compiler does not check: {}", "{} kod w Ruście, którego kompilator nie sprawdza: {}", what, names.join(", ")), None);
        }
    }

    // ---------- impl/ ----------

    // (zmienione pliki, zmienione linie, pliki z właścicielem w CODEOWNERS i ich zmienione linie)
    // Funkcje z ciałem w plikach impl/, których plik impl/ (a ze `spec` także plik src/)
    // zmienił się od bazy.
    fn changed_fns(&self, spec: bool) -> HashSet<String> {
        let changed = |path: &str| {
            let text = |s: &Side| if s.p.files.iter().any(|f| f.path == path) { s.lines(path) } else { vec![] };
            changed_lines(&text(&self.old), &text(&self.new)) > 0
        };
        self.new
            .env
            .fns
            .iter()
            .filter(|(n, i)| i.body().is_some() && !i.is_test() && *n != "main" && (changed(&i.imp.unwrap().1.path) || spec && i.spec.is_some_and(|(_, f)| changed(&f.path))))
            .map(|(n, _)| n.clone())
            .collect()
    }

    fn impl_stats(&self) -> (usize, usize, Vec<(String, usize)>) {
        let mut paths: BTreeSet<String> = BTreeSet::new();
        for s in [&self.old, &self.new] {
            paths.extend(s.p.files.iter().filter(|f| f.is_impl && !f.is_test).map(|f| f.path.clone()));
        }
        let (mut files, mut lines, mut owned) = (0, 0, vec![]);
        for path in paths {
            let text = |s: &Side| -> Vec<String> {
                if s.p.files.iter().any(|f| f.path == path) {
                    s.lines(&path)
                } else {
                    vec![]
                }
            };
            let n = changed_lines(&text(&self.old), &text(&self.new));
            if n == 0 {
                continue;
            }
            files += 1;
            lines += n;
            if self.new.p.codeowners.iter().any(|(pat, _)| glob_match(pat, &path)) {
                owned.push((path, n));
            }
        }
        (files, lines, owned)
    }

    // Zmienione pliki z katalogu `static` zasobów tego typu: Server ma w nim stronę, a Files dane programu.
    fn embedded(&self, ty: &str) -> Vec<String> {
        let read = |s: &Side| -> BTreeMap<String, Vec<u8>> {
            let dirs = s.p.toml.get("resources").into_iter().flatten().filter(|e| e.value.str("type") == Some(ty)).filter_map(|e| e.value.str("static"));
            let files = dirs.flat_map(|d| crate::runtime::public_files(&s.p.root.join(d)).unwrap_or_default().into_iter().map(move |(n, at)| (d, n, at)));
            files.map(|(d, n, at)| (format!("{}/{}", d, n), std::fs::read(at).unwrap_or_default())).collect()
        };
        let (old, new) = (read(&self.old), read(&self.new));
        let paths: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
        paths.into_iter().filter(|f| old.get(*f) != new.get(*f)).cloned().collect()
    }
}

fn empty_ref() -> &'static Vec<Entry> {
    static EMPTY: Vec<Entry> = Vec::new();
    &EMPTY
}

fn val_text(v: &Value) -> String {
    match v {
        Value::Str(s) => s.clone(),
        Value::Int(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::List(xs) => format!("[{}]", xs.iter().map(val_text).collect::<Vec<_>>().join(", ")),
        Value::Table(kv) => {
            let a: Vec<String> = kv.iter().map(|(k, v)| format!("{} = {}", k, val_text(v))).collect();
            format!("{{ {} }}", a.join(", "))
        }
    }
}

// Teksty w cudzysłowie: argument może być pusty, a wejście ma zwykle wiele wierszy.
fn quoted(v: &Value) -> String {
    match v {
        Value::Str(s) => format!("{:?}", s),
        Value::List(xs) => format!("[{}]", xs.iter().map(quoted).collect::<Vec<_>>().join(", ")),
        _ => val_text(v),
    }
}

pub fn first_field(v: &Value) -> Option<String> {
    let Value::Table(kv) = v else { return None };
    kv.iter().find_map(|(k, x)| match x {
        Value::Str(s) if k != "type" && !k.ends_with("_env") => Some(s.clone()),
        _ => None,
    })
}

// `Tcp: smtp://smtp.webid.pl:587?from=faktury@webid.pl, login z SMTP_LOGIN`
fn res_desc(v: &Value) -> String {
    let ty = v.str("type").unwrap_or("?");
    let mut parts = vec![];
    // Domyślny adres też zatwierdza człowiek, więc musi go widzieć.
    if ty == "Server" && v.get("listen").is_none() {
        parts.push(t!("listens on {}", "nasłuch {}", crate::runtime::LISTEN));
    }
    if let Value::Table(kv) = v {
        for (k, x) in kv {
            if k == "type" {
                continue;
            }
            let s = val_text(x);
            parts.push(match k.as_str() {
                "listen" => t!("listens on {}", "nasłuch {}", s),
                "static" if ty == "Files" => t!("embedded files from {}", "wbudowane pliki z {}", s),
                "static" => t!("site files from {}", "pliki strony z {}", s),
                "cors" if s == "*" => tr("access from any site in a browser", "dostęp z każdej strony w przeglądarce").into(),
                "cors" => t!("access from site {}", "dostęp ze strony {}", s),
                "processes" if ty == "Server" => t!("processes: {}", "procesy: {}", s),
                "max_body_mb" if ty == "Server" => t!("request body up to {} MB", "treść żądania do {} MB", s),
                "log" if s == "false" => tr("no log of requests", "bez logu zapytań").into(),
                "log" => continue,
                "ca" => t!("trusted certificate from {}", "zaufany certyfikat z {}", s),
                "only" => t!("only in {}", "tylko w {}", s.trim_matches(['[', ']'])),
                "now" => t!("clock stopped at {}", "zegar zatrzymany na {}", s),
                "fake" => t!("fake {}", "atrapa {}", s),
                "args" => t!("arguments {}", "argumenty {}", quoted(x)),
                "input" => t!("input {}", "wejście {}", quoted(x)),
                k if k.ends_with("_env") => t!("{} from {}", "{} z {}", &k[..k.len() - 4], s),
                _ if s == "memory" => tr("in memory", "w pamięci").into(),
                _ => s,
            });
        }
    }
    if parts.is_empty() {
        ty.to_string()
    } else {
        format!("{}: {}", ty, parts.join(", "))
    }
}

// Linie dodane plus usunięte, z najdłuższego wspólnego podciągu.
fn changed_lines(a: &[String], b: &[String]) -> usize {
    let mut s = 0;
    while s < a.len() && s < b.len() && a[s] == b[s] {
        s += 1;
    }
    let mut e = 0;
    while e < a.len() - s && e < b.len() - s && a[a.len() - 1 - e] == b[b.len() - 1 - e] {
        e += 1;
    }
    let (a, b) = (&a[s..a.len() - e], &b[s..b.len() - e]);
    if a.len() * b.len() > 16_000_000 {
        return a.len() + b.len();
    }
    let mut prev = vec![0u32; b.len() + 1];
    for x in a {
        let mut cur = vec![0u32; b.len() + 1];
        for (j, y) in b.iter().enumerate() {
            cur[j + 1] = if x == y { prev[j] + 1 } else { prev[j + 1].max(cur[j]) };
        }
        prev = cur;
    }
    a.len() + b.len() - 2 * prev[b.len()] as usize
}

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .map_err(|e| format!("git: {}", e))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_string())
}

// Drzewo z gita (REF:katalog) rozpakowane w `dir`.
fn unpack(top: &Path, tree: &str, dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
    let tar = dir.with_extension("tar");
    git(top, &["archive", "--format=tar", "-o", &tar.to_string_lossy(), tree])?;
    let st = Command::new("tar").arg("-xf").arg(&tar).arg("-C").arg(dir).status().map_err(|e| format!("tar: {}", e))?;
    if !st.success() {
        return Err(t!("tar did not unpack {}", "tar nie rozpakował {}", tree));
    }
    // results.rs uruchamia tę wersję, a gotowy program z gita nie musi pochodzić z jej kodu.
    let _ = std::fs::remove_dir_all(dir.join(".sowa"));
    Ok(())
}

// Projekt z REF w katalogu tymczasowym; None, gdy w REF go jeszcze nie było.
fn load_base(root: &Path, reference: &str, tmp: &Path) -> Result<Option<Project>, String> {
    // Źródeł biblioteki z gita nie ma w repozytorium aplikacji, ale jej wpis z REF mówi, skąd wziąć poprzednie.
    if let Some((app, key)) = gitlib::used_by(root) {
        let base = load_base(&app, reference, tmp)?;
        return Ok(base.and_then(|p| p.libs.into_iter().find(|l| l.name == key)).map(|l| Arc::unwrap_or_clone(l.proj)));
    }
    let prefix = git(root, &["rev-parse", "--show-prefix"]).map_err(|e| t!("sowa review needs a git repository: {}", "sowa review potrzebuje repozytorium git: {}", e))?;
    git(root, &["rev-parse", "--verify", "--quiet", &format!("{}^{{commit}}", reference)])
        .map_err(|_| t!("--base {}: no such commit or branch", "--base {}: nie ma takiego commitu ani gałęzi", reference))?;
    // archive i ls-tree z podkatalogu biorą ścieżki od niego, więc idą z katalogu głównego.
    let top = PathBuf::from(git(root, &["rev-parse", "--show-toplevel"])?);
    let tree = format!("{}:{}", reference, prefix);
    if git(&top, &["cat-file", "-e", &format!("{}sowa.toml", tree)]).is_err() {
        return Ok(None);
    }
    // Ten sam układ co w repozytorium, bo results.rs uruchamia tę wersję, a ona szuka bibliotek obok siebie.
    let repo = tmp.join("repo");
    let dir = repo.join(&prefix);
    unpack(&top, &tree, &dir)?;
    project::rename_old(&dir);
    gitlib::reuse(root, &dir);
    // Biblioteka z tego samego repozytorium też jest z REF, a spoza niego bierze się z dysku.
    let lib = |path: &str| match library::in_repo(&prefix, path) {
        _ if path.starts_with(gitlib::DIR) => dir.join(path),
        Some(rel) => {
            let dir = repo.join(&rel);
            // Gdy w REF jej nie ma, katalog zostaje pusty i load_with zgłasza brak sowa.toml.
            let _ = unpack(&top, &format!("{}:{}", reference, rel), &dir);
            project::rename_old(&dir);
            dir
        }
        None => root.join(path),
    };
    project::load_with(&dir, &lib).map(Some).map_err(|ds| {
        let msgs: Vec<String> = ds.iter().take(5).map(|d| d.to_string()).collect();
        t!("--base {}: the base project does not load:\n  {}", "--base {}: projekt w bazie się nie wczytuje:\n  {}", reference, msgs.join("\n  "))
    })
}

fn empty_project(p: &Project) -> Project {
    Project {
        root: PathBuf::new(),
        name: p.name.clone(),
        toml: Default::default(),
        src_dir: p.src_dir.clone(),
        impl_dir: p.impl_dir.clone(),
        docs_dir: p.docs_dir.clone(),
        tests_dir: p.tests_dir.clone(),
        files: vec![],
        tests: vec![],
        docs: vec![],
        codeowners: vec![],
        libs: vec![],
        lib_files: vec![],
        rust: false,
        dirs: vec![],
        public: BTreeMap::new(),
        cases: p.cases,
    }
}

fn pad(s: &str, w: usize) -> String {
    let n = s.chars().count();
    format!("{}{}", s, " ".repeat(w.saturating_sub(n)))
}

// Raport mówi tylko o tym, co się zmieniło. Bez zmian jest pusty.
pub fn review(p: &Project, env: &Env, reference: &str, mutate: bool) -> Result<String, String> {
    let tmp = gitlib::Temp::new()?;
    load_base(&p.root, reference, &tmp.0).map(|base| {
        let mut text = report(p, env, base, mutate);
        if let Some(v) = (!text.is_empty()).then(|| version(p, env, &tmp.0)).flatten() {
            text.push_str(&format!("\n{}\n", v));
        }
        visible(&text)
    })
}

// Tekst z repozytorium bez znaków, które w terminalu albo w PR ukryłyby część raportu lub zmieniły kolejność
// liter: sterujących (ESC), kierunku pisma i niewidocznych. Widać ich kod, np. \u{202e}.
pub fn visible(s: &str) -> String {
    let hidden = |c: char| {
        c.is_control() && !matches!(c, '\n' | '\t')
            || matches!(c, '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}')
            || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{feff}' | '\u{ffa0}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
    };
    if !s.contains(hidden) {
        return s.to_string();
    }
    s.chars().map(|c| if hidden(c) { c.escape_unicode().to_string() } else { c.to_string() }).collect()
}

// Numer, pod którym biblioteka może wyjść: `Wersja: 2.0.0 (ostatnia to 1.0.1), bo …`. Liczy się od ostatniego
// wydania, a nie od REF, bo na main mogą być zmiany, których jeszcze nikt nie wydał. None, gdy wydania nie było
// albo nic się od niego nie zmieniło. Tagi należą do biblioteki tylko wtedy, gdy ma ona własne repozytorium.
fn version(p: &Project, env: &Env, tmp: &Path) -> Option<String> {
    if !library::is_library(p) || !git(&p.root, &["rev-parse", "--show-prefix"]).ok()?.is_empty() {
        return None;
    }
    let tags = |args: &[&str]| -> Option<Vec<[u32; 3]>> {
        let out = git(&p.root, args).ok()?;
        Some(out.lines().filter_map(|t| gitlib::numbers(t.strip_prefix('v')?)).collect())
    };
    let [a, b, c] = tags(&["tag", "--merged", "HEAD"])?.into_iter().max()?;
    let last = format!("{}.{}.{}", a, b, c);
    // Osobny katalog, bo w tmp leżą już pliki z REF.
    let base = match load_base(&p.root, &format!("refs/tags/v{}", last), &tmp.join("last")) {
        Ok(base) => base?,
        Err(e) => return Some(t!("Version: cannot work it out, because the last one ({}) does not load:\n  {}", "Wersja: nie da się jej policzyć, bo ostatnia ({}) się nie wczytuje:\n  {}", last, e)),
    };
    let benv = Env::of(&base);
    let rv = Rv::new((&base, &benv), (p, env));
    let all = rv.changes();
    if all.is_empty() && rv.impl_stats().0 == 0 {
        return None;
    }
    let level = all.iter().map(|c| c.level).max().unwrap_or(Level::Patch);
    let mut syms: Vec<&str> = vec![];
    for c in all.iter().filter(|c| c.level == level) {
        if !syms.contains(&c.sym.as_str()) {
            syms.push(&c.sym);
        }
    }
    let more = if syms.len() > 5 { t!(" and {}", " i {}", plural(syms.len() - 5, ["other", "others"], ["inna", "inne", "innych"])) } else { String::new() };
    let list = format!("{}{}", syms.iter().take(5).copied().collect::<Vec<_>>().join(", "), more);
    // W 0.x pierwsza liczba zostaje także po zmianie, która może zepsuć aplikacje: o 1.0.0 decyduje człowiek.
    let next = if level == Level::Major && a > 0 { [a + 1, 0, 0] } else { gitlib::following([a, b, c]) };
    let why = match level {
        Level::Major => t!("it can break apps: {}", "może zepsuć aplikacje: {}", list),
        Level::Minor => t!("it gives apps more: {}", "daje aplikacjom więcej: {}", list),
        Level::Patch => tr("it does not change what the library promises to apps", "nie zmienia tego, co biblioteka obiecuje aplikacjom").to_string(),
    };
    let text = next.map(|n| n.to_string()).join(".");
    // Np. tag na gałęzi, którą scalono jednym nowym commitem, albo wydanie nowsze niż ta gałąź.
    let taken = tags(&["tag"])?.contains(&next);
    let mut note = if taken { t!("\n  note: tag v{} already exists, but not on this branch", "\n  uwaga: tag v{} już jest, ale poza tą gałęzią", text) } else { String::new() };
    // Agent w repozytorium biblioteki nie widzi zasad z repozytorium Sowy, a ten raport ma zawsze.
    if level == Level::Major {
        note += tr("\n  a person decides on this release: AI does not release a breaking change on its own", "\n  o tym wydaniu decyduje człowiek: AI samo nie wydaje zmiany, która może zepsuć aplikacje");
    }
    Some(t!("Version: {} (the last one is {}), because {}{}", "Wersja: {} (ostatnia to {}), bo {}{}", text, last, why, note))
}

// `warunki wyniku: 3 udowodnione, 1 sprawdzany w runtime (line_net)` dla zmienionych funkcji
// z warunkiem w typie wyniku. Warunek bez dowodu sprawdza runtime przy każdym return.
fn proofs(env: &Env, fns: &HashSet<String>) -> String {
    let mut fns: Vec<&String> = fns.iter().collect();
    fns.sort();
    let res: Vec<(&String, bool)> = fns.into_iter().filter_map(|f| crate::prove::prove(env, f).map(|ok| (f, ok))).collect();
    if res.is_empty() {
        return String::new();
    }
    let open: Vec<&str> = res.iter().filter(|(_, ok)| !ok).map(|(f, _)| f.as_str()).collect();
    let mut parts = vec![];
    if open.len() < res.len() {
        parts.push(plural(res.len() - open.len(), ["proven", "proven"], ["udowodniony", "udowodnione", "udowodnionych"]));
    }
    if !open.is_empty() {
        parts.push(t!(
            "{} at runtime ({})", "{} w runtime ({})",
            plural(open.len(), ["checked", "checked"], ["sprawdzany", "sprawdzane", "sprawdzanych"]),
            open.join(", ")
        ));
    }
    t!("      result conditions: {}\n", "      warunki wyniku: {}\n", parts.join(", "))
}

// Ile testów stoi pod sygnaturami, np. „3 example, 1 property”; proof tylko wtedy, gdy jakiś jest.
fn counts(fns: &[&FnDecl]) -> String {
    let ex: usize = fns.iter().map(|d| d.examples.len()).sum();
    let of = |proof: bool| fns.iter().flat_map(|d| &d.properties).filter(|p| p.proof == proof).count();
    let proofs = if of(true) > 0 { format!(", {} proof", of(true)) } else { String::new() };
    format!("{} example, {} property{}", ex, of(false), proofs)
}

fn report(p: &Project, env: &Env, base: Option<Project>, mutate: bool) -> String {
    let fresh = base.is_none();
    let base = base.unwrap_or_else(|| empty_project(p));
    let benv = Env::of(&base);
    let rv = Rv::new((&base, &benv), (p, env));
    let mut all = rv.changes();
    let summary = if fresh {
        let n = all.iter().filter(|c| c.cat == Cat::Plain).count();
        all.retain(|c| c.cat != Cat::Plain);
        let ts = rv.new.spec_types().len();
        let fs = rv.new.spec_fns();
        let pure = fs.values().filter(|(d, _)| !d.params.iter().any(|x| is_cap(&x.ty))).count();
        let tests = counts(&fs.values().map(|(d, _)| *d).collect::<Vec<_>>());
        let bl: usize = p.docs.iter().map(|m| m.blocks.len()).sum();
        let ts2 = rv.new.case_texts().iter().filter(|(_, t)| t.kind != cases::BODY).count();
        let more = if ts2 > 0 { t!(", {} in {}/", ", {} w {}/", plural(ts2, ["test", "tests"], ["test", "testy", "testów"]), p.tests_dir) } else { String::new() };
        (n > 0).then(|| {
            t!(
                "{}, {}, {}, {} in {}/{}", "{}, {}, {}, {} sowa w {}/{}",
                plural(ts, ["type", "types"], ["typ", "typy", "typów"]),
                plural(pure, ["pure function", "pure functions"], ["czysta funkcja", "czyste funkcje", "czystych funkcji"]),
                tests,
                plural(bl, ["sowa block", "sowa blocks"], ["blok", "bloki", "bloków"]),
                p.docs_dir,
                more
            )
        })
    } else {
        None
    };

    let mut o = String::new();
    let cases = if p.tests.is_empty() && base.tests.is_empty() { String::new() } else { format!("{}/, ", p.tests_dir) };
    let head = t!("Spec ({}/, {}/, {}sowa.toml)", "Specyfikacja ({}/, {}/, {}sowa.toml)", p.src_dir, p.docs_dir, cases);
    let count = plural(all.len(), ["change", "changes"], ["zmiana", "zmiany", "zmian"]);
    if fresh {
        let rest = if summary.is_some() { tr(", the rest is ordinary", ", reszta zwykła") } else { "" };
        o.push_str(&t!("{}: new project, {}{}\n", "{}: nowy projekt, {}{}\n", head, count, rest));
    } else if !all.is_empty() {
        o.push_str(&format!("{}: {}\n", head, count));
    }
    if !all.is_empty() {
        o.push('\n');
    }
    let iw = format!("[{}]", all.len()).len().max(4);
    // Bardzo długie symbole i miejsca (sekcje .md) wychodzą poza kolumnę, żeby nie rozpychać reszty.
    let fits: Vec<&Change> = all.iter().filter(|c| c.sym.chars().count() <= 24).collect();
    let sw = fits.iter().map(|c| c.sym.chars().count()).max().unwrap_or(0) + 2;
    let lw = fits.iter().map(|c| c.loc.chars().count()).max().unwrap_or(0) + 3;
    // „psuje aplikacje” jest najdłuższe, a stoi tylko w bibliotekach.
    let cw = if all.iter().any(|c| c.cat == Cat::Break) { 17 } else { 16 };
    let indent = 1 + iw + 1 + cw + sw + lw;
    let last_cap = all.iter().rposition(|c| c.cat == Cat::Cap);
    for (i, c) in all.iter().enumerate() {
        o.push_str(&format!(
            " {:>iw$} {}{}{}{}\n",
            format!("[{}]", i + 1),
            pad(c.cat.label(), cw),
            pad(&c.sym, sw.max(c.sym.chars().count() + 2)),
            pad(&c.loc, lw.max(c.loc.chars().count() + 2)),
            c.text,
            iw = iw
        ));
        if let Some(n) = &c.note {
            n.lines().for_each(|l| o.push_str(&format!("{}{}\n", " ".repeat(indent), l)));
        }
        if Some(i) == last_cap {
            o.push_str(&holders(&all, &rv.new));
        }
    }
    if let Some(s) = summary {
        o.push_str(&t!("{}ordinary: {}\n", "{}zwykłe: {}\n", " ".repeat(6), s));
    }

    // Testy przechodzą tylko wobec atrap, więc człowiek czyta je jak specyfikację.
    let read = rv.new.test_fns().into_iter().filter(|(n, ..)| rv.new.body_text(n) != rv.old.body_text(n));
    let read: Vec<String> = read.map(|(n, d, f)| format!("{} ({}:{})", n, f.path, d.line)).collect();
    if !read.is_empty() {
        o.push_str(&t!("\nTest functions ({}/), to read: {}\n", "\nFunkcje do testów ({}/), do przeczytania: {}\n", p.tests_dir, read.join(", ")));
    }

    if !fresh {
        let (og, ng) = (graph::nodes(&benv), graph::nodes(env));
        let changed = graph::changed(&og, &ng);
        let res = p.toml.get("resources").map_or(&[][..], |r| r);
        o.push_str(&uses::text((&benv, &og), (env, &ng), &changed, res));
        o.push_str(&results::text((&base, &benv, &og), (p, env, &ng), &changed));
    }

    let (files, lines, owned) = rv.impl_stats();
    o.push('\n');
    let code = t!("Code ({}/)", "Kod ({}/)", p.impl_dir);
    if files == 0 {
        // Kod ten sam: niżej mogą być jeszcze pliki strony i warunki funkcji ze zmienioną sygnaturą.
    } else if owned.is_empty() {
        o.push_str(&t!(
            "{}: {}, {}, no review needed.\n", "{}: {}, {}, nie wymaga przeglądu.\n",
            code,
            plural(files, ["file", "files"], ["plik", "pliki", "plików"]),
            plural(lines, ["line", "lines"], ["linia", "linie", "linii"])
        ));
    } else {
        o.push_str(&format!(
            "{}: {}, {}.\n",
            code,
            plural(files, ["file", "files"], ["plik", "pliki", "plików"]),
            plural(lines, ["line", "lines"], ["linia", "linie", "linii"])
        ));
        let list: Vec<String> = owned.iter().map(|(f, n)| format!("{} ({})", f, plural(*n, ["line", "lines"], ["linia", "linie", "linii"]))).collect();
        o.push_str(&t!("      to read (CODEOWNERS): {}\n", "      do przeczytania (CODEOWNERS): {}\n", list.join(", ")));
        if owned.len() < files {
            o.push_str(tr("      the rest needs no review\n", "      reszta nie wymaga przeglądu\n"));
        }
    }
    for (ty, label) in [("Server", tr("Site", "Strona")), ("Files", tr("Embedded in the program", "Wbudowane w program"))] {
        let all = rv.embedded(ty);
        if all.is_empty() {
            continue;
        }
        let more = if all.len() > 5 { t!(" and {}", " i {}", plural(all.len() - 5, ["other", "others"], ["inny", "inne", "innych"])) } else { String::new() };
        let list = all.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
        o.push_str(&format!("{}: {}: {}{}.\n", label, plural(all.len(), ["file", "files"], ["plik", "pliki", "plików"]), list, more));
        if ty == "Server" {
            o.push_str(tr("      browser scripts are not limited by the permissions in sowa.toml\n", "      skryptów w przeglądarce nie ograniczają uprawnienia z sowa.toml\n"));
        }
    }
    // Bez części „Kod” ten wiersz nie ma pod czym stać, więc jest osobną częścią.
    let proven = proofs(env, &rv.changed_fns(true));
    o.push_str(&if files == 0 { proven.replace(tr("      result", "      warunki"), tr("Result", "Warunki")) } else { proven });
    if mutate && !o.trim().is_empty() {
        let fns = rv.changed_fns(false);
        if fns.is_empty() {
            o.push_str(tr("      mutations: the changes do not touch function bodies\n", "      mutacje: zmiany nie dotykają ciał funkcji\n"));
        } else {
            match crate::mutate::run(p, env, fns) {
                Ok(r) => o.push_str(&format!("      {}", crate::mutate::text(&r, "      "))),
                Err(e) => o.push_str(&t!("      mutations: {}\n", "      mutacje: {}\n", e.lines().last().unwrap_or(""))),
            }
        }
    }

    let unlocked = !fresh && base.root.join(docslock::FILE).exists() && !p.root.join(docslock::FILE).exists();
    // Puste linie rozdzielają części, a każdej z nich może nie być.
    let mut o = o.trim_start_matches('\n').replace("\n\n\n", "\n\n");
    if o.trim().is_empty() && !unlocked {
        return String::new();
    }
    match docslock::pending(p, env) {
        None if unlocked => o.push_str(&t!("\nDeleted {}: the docs in {}/ are no longer tracked.\n", "\nUsunięty {}: opisy w {}/ nie są już śledzone.\n", docslock::FILE, p.docs_dir)),
        None => {}
        Some(pd) if pd.is_empty() => {}
        Some(pd) => {
            // Po jednym wierszu na plik: `plik.md: cały plik, #sekcja, #sekcja`.
            let mut by: Vec<(String, Vec<String>)> = vec![];
            for x in &pd {
                let (file, part) = match x.target.split_once('#') {
                    Some((f, a)) => (f.to_string(), format!("#{}", a)),
                    None => (x.target.clone(), tr("whole file", "cały plik").to_string()),
                };
                match by.iter_mut().find(|(f, _)| *f == file) {
                    Some((_, ps)) => ps.push(part),
                    None => by.push((file, vec![part])),
                }
            }
            let line = |(f, ps): &(String, Vec<String>)| format!("{}{}", f, if ps == &[tr("whole file", "cały plik")] { String::new() } else { format!(": {}", ps.join(", ")) });
            if by.len() == 1 && by[0].1.len() == 1 {
                o.push_str(&t!("\nDocs to review ({}): {}\n", "\nOpisy do przejrzenia ({}): {}\n", docslock::FILE, pd[0].target));
            } else {
                o.push_str(&t!("\nDocs to review ({}):\n", "\nOpisy do przejrzenia ({}):\n", docslock::FILE));
                for b in &by {
                    o.push_str(&format!("      {}\n", line(b)));
                }
            }
            o.push_str(tr("      after reviewing: sowa review --confirm-docs\n", "      po przejrzeniu: sowa review --confirm-docs\n"));
        }
    }
    o.trim_start_matches('\n').to_string()
}

// `Http (ksef) mają tylko: main, handle, post_ksef` dla uprawnień, które pojawiły się w zmianie.
fn holders(all: &[Change], new: &Side) -> String {
    let mut tys: Vec<String> = vec![];
    for c in all {
        for t in &c.caps {
            if !tys.contains(t) {
                tys.push(t.clone());
            }
        }
    }
    let mut o = String::new();
    let res = new.p.toml.get("resources").cloned().unwrap_or_default();
    let mut first = true;
    for t in tys {
        let mut who = vec![];
        for f in new.p.files.iter().filter(|f| !f.is_impl) {
            for it in &f.items {
                if let Item::Fn(d) = it {
                    if d.params.iter().any(|p| p.ty.to_string() == t) {
                        who.push(d.name.clone());
                    }
                }
            }
        }
        let want = if t == "DbRead" { "Db" } else { t.as_str() };
        let names: Vec<&str> = res.iter().filter(|e| e.value.str("type") == Some(want)).map(|e| e.key.as_str()).collect();
        let label = if names.is_empty() { t.clone() } else { format!("{} ({})", t, names.join(", ")) };
        if first {
            o.push('\n');
            first = false;
        }
        let verb = tr("is taken only by", if who.len() == 1 { "ma tylko" } else { "mają tylko" });
        o.push_str(&format!("      {} {}: {}\n", label, verb, who.join(", ")));
    }
    if !first {
        o.push('\n');
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_characters() {
        assert_eq!(visible("żółć\n\tα <= 100 → 👍"), "żółć\n\tα <= 100 → 👍");
        assert_eq!(visible("a\u{1b}[2Kb\rc\u{202e}d\u{200b}"), "a\\u{1b}[2Kb\\u{d}c\\u{202e}d\\u{200b}");
    }

    #[test]
    fn terminal_in_one_line() {
        let t = crate::toml::parse("[a]\nt = { type = \"Terminal\", args = [\"\", \"a b\"], input = \"raz\\ndwa\\n\" }\n").unwrap();
        assert_eq!(res_desc(&t["a"][0].value), r#"Terminal: argumenty ["", "a b"], wejście "raz\ndwa\n""#);
    }
}
