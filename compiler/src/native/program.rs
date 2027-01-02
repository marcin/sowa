// Cały program: funkcje osiągalne z main, opisy typów i zasobów, kod maszynowy i dane.
//
// Kolejne etapy to zwykłe funkcje na zwykłych danych: drzewo → kod pośredni (lower, expr, call, flow) →
// rozkazy (arm) → plik (image) albo pamięć (jit). Kompilator Sowy w Sowie może przejąć je po jednym.

use crate::runtime::tr;
use super::arm;
use super::data::Desc;
use super::func::Gen;
use super::ir::*;
use super::lower::*;
use crate::ast::*;
use crate::env::Env;
use crate::project::Project;
use crate::toml;

pub struct Program {
    pub code: arm::Code,
    pub data: Vec<u8>,
    // Ile jest wspólnych bloków wariantów bez pól.
    pub ones: usize,
    // Miejsca w danych, w które trzeba wpisać położenie funkcji.
    pub fns: Vec<(u32, u32)>,
}

// Kod pośredni wszystkich funkcji i dane, zanim powstaną rozkazy.
pub struct Lowered {
    pub funcs: Vec<Option<Func>>,
    pub data: Vec<u8>,
    pub ones: usize,
    pub fns: Vec<(u32, u32)>,
    pub helps: arm::Helps,
}

// Program main z zasobami `res` (w kolejności parametrów main). Err: czego ten kompilator nie umie.
pub fn compile(project: &Project, env: &Env, res: &[String], fakes: &[String], embed: bool) -> Result<Program, String> {
    let mut l = lower(project, env, res, fakes, embed)?;
    tidy(&mut l.funcs);
    if std::env::var_os("SOWA_IR").is_some() {
        eprint!("{}", show(&l.funcs));
    }
    Ok(Program { code: assemble(&l), ones: l.ones, data: l.data, fns: l.fns })
}

pub fn tidy(funcs: &mut [Option<Func>]) {
    super::inline::inline(funcs);
    for f in funcs.iter_mut().flatten() {
        super::opt::tidy(f);
    }
}

pub fn show(funcs: &[Option<Func>]) -> String {
    funcs.iter().enumerate().filter_map(|(i, f)| f.as_ref().map(|f| f.show(i) + "\n")).collect()
}

pub fn assemble(l: &Lowered) -> arm::Code {
    let mut code = arm::Code::default();
    for (i, f) in l.funcs.iter().enumerate() {
        if let Some(f) = f {
            arm::function(&mut code, i as u32, f, &l.helps);
        }
    }
    code.thunks(&l.helps);
    code
}

pub fn lower(project: &Project, env: &Env, res: &[String], fakes: &[String], embed: bool) -> Result<Lowered, String> {
    let mut l = Low::new(env);
    // Na początku danych leży położenie nagłówka.
    l.data.b.extend([0; 4]);
    l.program();
    if !l.fns.contains_key("main") {
        return Err(tr("the program has no main function", "program nie ma funkcji main").into());
    }
    let main = l.entry("main", res.len());
    let mut specs = Desc::default();
    let entries = project.toml.get("resources").cloned().unwrap_or_default();
    let test = project.toml.get("resources.test").cloned().unwrap_or_default();
    specs.n(entries.len() as u32);
    let late = crate::late::of(project, env);
    for e in &entries {
        // Zasoby z `fakes` biorą opis z [resources.test].
        let e = test.iter().find(|t| fakes.contains(&e.key) && t.key == e.key).unwrap_or(e);
        l.spec(project, e, embed, late.as_deref(), &mut specs)?;
    }
    let defs = l.defs();
    while let Some(j) = l.jobs.pop() {
        l.job(&j);
        if let Some(o) = &l.odd {
            return Err(o.clone());
        }
    }

    let mut head = Desc::default();
    let reps = std::mem::take(&mut l.rep_descs);
    head.n(reps.len() as u32);
    for r in &reps {
        head.add(r);
    }
    let types = std::mem::take(&mut l.types);
    head.n(types.len() as u32);
    for t in &types {
        head.n(l.data.put(t));
    }
    head.add(&defs);
    head.f(main);
    // Najwyższy bit liczby zasobów: za nią są limity z [program]. Następny: a potem ustawienia serwera.
    // Bez nich dane programu są takie jak bez limitów i ustawień.
    let limits = crate::project::program_limits(&project.toml, &mut vec![]);
    let setup = crate::project::server_setup(&project.toml);
    let (limited, set) = (limits != [0; 3], setup != [0; 2]);
    head.n(res.len() as u32 | (limited as u32) << 31 | (set as u32) << 30);
    for n in limits.iter().filter(|_| limited).chain(setup.iter().filter(|_| set)) {
        head.n(*n);
    }
    for n in res {
        head.s(&mut l.data, n);
    }
    head.add(&specs);
    let at = l.data.put(&head);
    l.data.b[..4].copy_from_slice(&at.to_le_bytes());

    let n = |s: &str| l.helps[s];
    let helps = arm::Helps {
        free: n("free"),
        err_int: n("err_int"),
        err_mul: n("err_mul"),
        err_fin: n("err_fin"),
        err_div: n("err_div"),
        err_at: n("err_at"),
        err_rem: n("err_rem"),
    };
    Ok(Lowered { funcs: l.funcs, ones: l.ones.len(), data: l.data.b, fns: l.data.fns, helps })
}

impl Program {
    // Wpisuje w dane położenie funkcji względem początku kodu.
    pub fn place(&mut self) {
        for (at, id) in &self.fns {
            // Opisy z odrzuconych prób mogą wspominać funkcje, których nie ma.
            if let Some(o) = self.code.fn_at(*id) {
                let at = *at as usize;
                self.data[at..at + 4].copy_from_slice(&(o as u32).to_le_bytes());
            }
        }
    }
    pub fn bytes(&self) -> Vec<u8> {
        self.code.w.iter().flat_map(|w| w.to_le_bytes()).collect()
    }
}

impl<'a> Low<'a> {
    // Funkcja będzie potrzebna.
    pub fn want(&mut self, name: &str) -> u32 {
        let s = &self.fns[name];
        let (n, id) = (s.name, s.id);
        if self.asked.insert(id) {
            self.jobs.push(Job::Fun(n));
        }
        id
    }
    // To samo dla wersji, która wskazane argumenty dostaje jako Dyn.
    pub fn want_any(&mut self, name: &str, dyns: &[bool]) -> u32 {
        let s = &self.fns[name];
        let (n, key) = (s.name, (s.id, dyns.to_vec()));
        if let Some(id) = self.anys.get(&key) {
            return *id;
        }
        let id = self.funcs.len() as u32;
        self.funcs.push(None);
        self.jobs.push(Job::Any(n, dyns.to_vec(), id));
        self.anys.insert(key, id);
        id
    }
    // Funkcja, którą woła runtime: (0, *argumenty V, *wynik) → błąd.
    fn entry(&mut self, name: &str, given: usize) -> u32 {
        let id = self.funcs.len() as u32;
        self.funcs.push(None);
        self.fix(&mut |g| {
            g.b = Gen::new(name);
            g.scopes = vec![vec![]];
            g.rets = vec![];
            let (env, arg, out) = (g.b.int(), g.b.int(), g.b.int());
            g.b.f.params = vec![env, arg, out];
            let n = g.fns[name].params.len();
            let mut vs: Vec<Val> =
                (0..given).map(|i| g.owned(Kt::Dyn, At::M(Mem { base: Base::Reg(arg), off: 32 * i as i32 }))).collect();
            for v in vs.split_off(n.min(given)) {
                g.done(v);
            }
            vs.resize_with(n, Val::unit);
            let ret = g.fns[name].ret.clone();
            let any = g.want_any(name, &vec![true; n]);
            let v = g.call_sig(any, &ret, &vec![Kt::Dyn; n], &vec![false; n], vs);
            let v = g.to_dyn(v);
            let at = g.own(v);
            g.store(at, &Kt::Dyn, Mem { base: Base::Reg(out), off: 0 });
            g.b.ret(None);
        });
        let g = std::mem::replace(&mut self.b, Gen::new(""));
        self.funcs[id as usize] = Some(g.f);
        id
    }

    // Typy programu, w tej samej kolejności co w vm.rs.
    fn defs(&mut self) -> Desc {
        let env = self.env;
        let mut n = 0;
        let mut all = Desc::default();
        for (name, (d, f)) in &env.types {
            self.file = &f.path;
            let mut out = vec![];
            self.fix(&mut |g| {
                g.scopes = vec![vec![]];
                out = g.def(name, &d.body);
            });
            n += out.len() as u32;
            for d in &out {
                all.add(d);
            }
        }
        let mut r = Desc::default();
        r.n(n).add(&all);
        r
    }
    fn def(&mut self, name: &str, body: &TypeBody) -> Vec<Desc> {
        let mut out = vec![];
        match body {
            TypeBody::Record(fs) => {
                let mut d = Desc::default();
                d.n(0).s(&mut self.data, name);
                self.def_fields(fs, &mut d);
                out.push(d);
            }
            TypeBody::Rhs(terms) => {
                let mut alts = vec![];
                for t in terms {
                    let TypeExpr::Name { name: tn, fields, .. } = t else { continue };
                    let mut a = Desc::default();
                    if self.env.is_type(tn) {
                        self.ty_desc(t, &[], &mut a);
                    } else {
                        let mut d = Desc::default();
                        d.n(if fields.is_some() { 2 } else { 1 }).s(&mut self.data, tn);
                        if let Some(fs) = fields {
                            self.def_fields(fs, &mut d);
                        }
                        out.push(d);
                        a.n(6).s(&mut self.data, tn);
                    }
                    alts.push(a);
                }
                let mut d = Desc::default();
                d.n(3).s(&mut self.data, name);
                if alts.len() != 1 {
                    d.n(7).n(alts.len() as u32);
                }
                for a in &alts {
                    d.add(a);
                }
                out.push(d);
            }
        }
        out
    }
    fn def_fields(&mut self, fs: &[Field], d: &mut Desc) {
        d.n(fs.len() as u32);
        for f in fs {
            d.s(&mut self.data, &f.name);
            self.ty_desc(&f.ty, &[], d);
        }
    }

    // Zasób z sowa.toml.
    fn spec(&mut self, project: &Project, e: &toml::Entry, embed: bool, late: Option<&[String]>, d: &mut Desc) -> Result<(), String> {
        let get = |k: &str| match e.value.get(k) {
            Some(toml::Value::Str(s)) => Some(s.to_string()),
            _ => None,
        };
        d.s(&mut self.data, &e.key).s(&mut self.data, &get("type").unwrap_or_default());
        for k in ["url", "now", "seed", "seed_env", "listen", "token_env", "login_env", "ca", "dir", "input", "cors"] {
            let v = match (k, e.value.get(k)) {
                ("seed", Some(toml::Value::Int(n))) => Some(n.to_string()),
                _ => get(k),
            };
            d.opt(&mut self.data, v.as_deref());
        }
        match get("fake") {
            Some(f) if self.fns.contains_key(f.as_str()) => {
                let id = self.entry(&f, 1);
                d.f(id);
            }
            _ => _ = d.n(0),
        }
        match e.value.get("args") {
            Some(toml::Value::List(xs)) => {
                let xs: Vec<&String> = xs.iter().filter_map(|x| if let toml::Value::Str(s) = x { Some(s) } else { None }).collect();
                d.n(1).n(xs.len() as u32);
                for x in xs {
                    d.s(&mut self.data, x);
                }
            }
            _ => _ = d.n(0),
        }
        match get("static") {
            None => _ = d.n(0),
            Some(dir) if !embed => _ = d.n(1).s(&mut self.data, &dir),
            Some(dir) => {
                let files = crate::runtime::public_files(&project.root.join(dir)).unwrap_or_default();
                d.n(2).n(files.len() as u32);
                for (n, at) in &files {
                    let b = std::fs::read(at).map_err(|e| format!("{}: {}", at.display(), e))?;
                    d.s(&mut self.data, n).bytes(&mut self.data, &b);
                }
            }
        }
        if get("type").as_deref() == Some("Server") {
            match late {
                None => _ = d.n(0),
                Some(names) => {
                    d.n(1).n(names.len() as u32);
                    for n in names {
                        d.s(&mut self.data, n);
                    }
                }
            }
        }
        Ok(())
    }
}
