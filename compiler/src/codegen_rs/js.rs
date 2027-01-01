// Funkcje programu, które strona woła z JavaScriptu po `sowa build --target wasm`, bez `main`:
//
//   const app = await load("app.wasm");
//   app.apply_discount(200, 25)
//
// To funkcje z src/ bez uprawnień, z danymi, które mają zapis w JSON-ie. Każda jest eksportem app.wasm
// o nazwie `sowa:` i nazwie funkcji, więc sowa.js zna je bez osobnej listy. Argumenty i wynik to JSON,
// czytany i pisany tak samo jak w serwerze, a warunki z typów sprawdza zwykłe wywołanie funkcji.

use super::*;
use crate::ast::FnDecl;

// Czy wartości typu `t` przechodzą między JavaScriptem a programem. `input`: z JavaScriptu do programu.
fn passes(env: &Env, t: &TypeExpr, input: bool, seen: &mut HashSet<String>) -> bool {
    t.alts().into_iter().all(|a| {
        let TypeExpr::Name { name, args, .. } = a else { return false };
        match name.as_str() {
            "Bytes" => return false,
            // Html powstaje tylko w programie, więc tekst ze strony nim nie zostanie.
            "Html" => return !input,
            "Map" if args.first().is_some_and(|k| env.flatten(k).0 != "String") => return false,
            _ if crate::codegen::is_cap(a) => return false,
            _ => {}
        }
        if !args.iter().all(|x| passes(env, x, input, seen)) {
            return false;
        }
        // Typ, który zawiera sam siebie, sprawdza się raz.
        if !seen.insert(name.clone()) {
            return true;
        }
        let mut fields = |fs: &[Field]| fs.iter().all(|f| passes(env, &f.ty, input, seen));
        match env.types.get(name).map(|(d, _)| &d.body) {
            Some(TypeBody::Record(fs)) => fields(fs),
            Some(TypeBody::Rhs(ts)) => ts.iter().all(|x| passes(env, x, input, seen)),
            None => env.variants.get(name).and_then(|v| v.fields).is_none_or(|fs| fields(fs)),
        }
    })
}

// Funkcje dla JavaScriptu. Biblioteka udostępnia tylko src/<nazwa>.sowa, tak jak innym projektom.
pub fn functions<'a>(p: &Project, env: &Env<'a>) -> Vec<&'a FnDecl> {
    let library = crate::library::is_library(p);
    let specs = env.fns.values().filter_map(|f| f.spec);
    let own = specs.filter(|(_, f)| !f.is_impl && !f.is_test && !f.is_lib && (!library || f.module == p.name));
    own.map(|(d, _)| d)
        .filter(|d| {
            let out = d.ret.as_ref().is_some_and(|t| passes(env, t, false, &mut HashSet::new()));
            out && d.name != "main" && d.params.iter().all(|x| passes(env, &x.ty, true, &mut HashSet::new()))
        })
        .collect()
}

impl Gen<'_> {
    pub(super) fn js_rs(&mut self, project: &Project, out: &mut String) {
        for (i, d) in functions(project, self.env).into_iter().enumerate() {
            let args = d.params.iter().map(|p| Arg { name: None, value: Expr { kind: ExprKind::Ident(p.name.clone()), line: d.line } });
            let call = Expr { kind: ExprKind::Call { name: d.name.clone(), args: args.collect() }, line: d.line };
            let code = self.infer(&|| Cx::new("", Ret::Test), &mut |g, cx| {
                let mut body = String::new();
                for p in &d.params {
                    let t = g.ty(&p.ty, cx);
                    cx.declare(&p.name, Rt::Dyn, 0);
                    writeln!(body, "        let mut {} = p.next(&{}, {})?;", v(&p.name), t, q(&format!("{}: parametr {}", d.name, p.name))).unwrap();
                }
                writeln!(body, "        Ok({})", g.exd(&call, cx)).unwrap();
                body
            });
            writeln!(
                out,
                "#[unsafe(export_name = {})]\nextern \"C\" fn js_{}(len: usize) -> i32 {{\n    js::call(len, init_types, |p| {{\n{}    }})\n}}",
                q(&format!("sowa:{}", d.name)),
                i,
                code
            )
            .unwrap();
        }
    }
}
