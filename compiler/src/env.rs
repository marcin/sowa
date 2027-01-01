// Tablica nazw całego programu: typy, warianty i funkcje (src i impl razem).

use crate::runtime::{pl, tr};
use crate::ast::*;
use crate::project::Project;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

pub const PRIMS: [&str; 9] = ["Int", "Money", "Float", "String", "Bool", "Html", "Date", "DateTime", "Bytes"];
pub const CAPS: [&str; 14] = ["Db", "DbRead", "Clock", "Http", "Mailer", "Server", "Random", "Terminal", "Files", "ExecutableFiles", "Window", "Speaker", "Threads", "Tcp"];
// Typy, które mogą być kluczem słownika, poza wariantami bez danych. Float i Money nie: 0.1 + 0.2 i 0.3
// to jako Float dwa różne klucze.
pub const KEYS: [&str; 5] = ["Int", "String", "Bool", "Date", "DateTime"];

// `type Secret = String`. Działa jak każda inna nazwa typu String, a opis błędu nie pokazuje wartości tego typu
// (`secret` w runtime.rs).
pub const SECRET: &str = "Secret";
static SECRET_TYPE: LazyLock<(TypeDecl, SourceFile)> = LazyLock::new(|| {
    let decl = TypeDecl { name: SECRET.into(), line: 0, body: TypeBody::Rhs(vec![named("String")]), directives: vec![] };
    (decl, SourceFile::new("(built-in)", "", false))
});

// Wbudowane rekordy: nazwa → pola (nazwa, typ).
pub const BUILTIN_RECORDS: [(&str, &[(&str, &str)]); 3] = [
    ("HttpRequest", &[("method", "Method"), ("path", "String"), ("body", "String")]),
    ("HttpResponse", &[("status", "Int"), ("body", "String")]),
    ("ProgramResult", &[("output", "String"), ("errors", "String"), ("code", "Int")]),
];

// Uruchamia w teście cały program. Oba argumenty mają nazwy i oba można pominąć.
pub const RUN_MAIN: &str = "run_main";
pub const RUN_MAIN_ARGS: [(&str, &str); 2] = [("args", "List<String>"), ("input", "String")];

// Wbudowane unie wariantów bez danych: nazwa typu → warianty.
pub const BUILTIN_UNIONS: [(&str, &[&str]); 3] = [
    ("Method", &["Get", "Post", "Put", "Patch", "Delete"]),
    ("MailError", &["MailRejected", "MailTimeout"]),
    ("FileError", &["NoFile", "FileRefused"]),
];

// Wbudowane warianty bez typu-unii (zwracają je operacje wbudowane).
pub const BUILTIN_VARIANTS: [&str; 13] = [
    "HttpError", "DbError", "NoRow", "NotANumber", "NotADate", "Sent", "NoKey", "NotText", "FileSaved", "NoValue", "NoField", "TcpError", "TlsStarted",
];

// Wbudowane funkcje: nazwa, liczba argumentów, czy bierze lambdę.
pub const BUILTIN_FNS: [(&str, usize, bool); 58] = [
    ("segments", 1, false),
    ("parse_int", 1, false),
    ("parse_ints", 1, false),
    ("parse_money", 1, false),
    ("parse_date", 1, false),
    ("to_string", 1, false),
    ("to_json", 1, false),
    ("round", 2, false),
    ("sum", 1, false),
    ("distinct", 1, false),
    ("sort_by", 2, true),
    ("len", 1, false),
    ("trim", 1, false),
    ("remove", 2, false),
    ("drop_prefix", 2, false),
    ("pad_left", 3, false),
    ("starts_with", 2, false),
    ("contains", 2, false),
    ("matches", 2, false),
    ("only_digits", 1, false),
    ("nip_checksum_ok", 1, false),
    ("valid_email", 1, false),
    ("lower", 1, false),
    ("upper", 1, false),
    ("at", 2, false),
    ("replace_at", 3, false),
    ("join", 2, false),
    ("chars", 1, false),
    ("char", 1, false),
    ("split", 2, false),
    ("parse_float", 1, false),
    ("to_float", 1, false),
    ("to_money", 2, false),
    ("floor", 1, false),
    ("abs", 1, false),
    ("min", 2, false),
    ("max", 2, false),
    ("sqrt", 1, false),
    ("empty_map", 0, false),
    ("get", 2, false),
    ("put", 3, false),
    ("drop_key", 2, false),
    ("has_key", 2, false),
    ("keys", 1, false),
    ("values", 1, false),
    ("group_by", 2, true),
    ("bytes", 1, false),
    ("to_bytes", 1, false),
    ("to_text", 1, false),
    ("to_hex", 1, false),
    ("slice", 3, false),
    ("password_hash", 2, false),
    ("password_matches", 2, false),
    ("bit_and", 2, false),
    ("bit_or", 2, false),
    ("bit_xor", 2, false),
    ("shift_left", 2, false),
    ("shift_right", 2, false),
];

// Metody: typ odbiorcy → dozwolone metody.
pub const CAP_METHODS: [(&str, &[&str]); 14] = [
    ("Db", &["get", "all", "save", "delete", "transaction"]),
    ("DbRead", &["get", "all"]),
    ("Clock", &["now", "today", "sleep"]),
    ("Http", &["get", "post", "put", "patch", "delete"]),
    ("Mailer", &["send"]),
    ("Server", &["serve"]),
    ("Random", &["int", "choice", "token"]),
    ("Terminal", &["args", "read", "read_line", "lines", "read_bytes", "chunks", "write", "write_bytes", "write_error", "exit"]),
    ("Files", &["read", "lines", "read_bytes", "chunks", "write", "write_bytes", "append", "list", "remove"]),
    ("ExecutableFiles", &["write"]),
    ("Window", &["is_open", "show", "set_title", "pressed", "held"]),
    ("Speaker", &["play"]),
    ("Threads", &["map"]),
    ("Tcp", &["url", "needs_tls", "login", "open", "push", "ask", "more", "start_tls", "nonce", "recall", "remember", "done", "close"]),
];
// Parametry i wynik metod Terminal, Files, ExecutableFiles, Window, Speaker i Tcp oraz clock.sleep i random.token.
pub const IO_METHODS: [(&str, &str, &[&str], &[&str]); 41] = [
    ("Clock", "sleep", &["ms"], &[]),
    ("Random", "token", &[], &["String"]),
    ("Terminal", "args", &[], &["List<String>"]),
    ("Terminal", "read", &[], &["String"]),
    ("Terminal", "read_line", &[], &["String"]),
    ("Terminal", "lines", &[], &["List<String>"]),
    ("Terminal", "read_bytes", &[], &["Bytes"]),
    ("Terminal", "chunks", &[], &["List<Bytes>"]),
    ("Terminal", "write", &["text"], &[]),
    ("Terminal", "write_bytes", &["bytes"], &[]),
    ("Terminal", "write_error", &["text"], &[]),
    ("Terminal", "exit", &["code"], &[]),
    ("Files", "read", &["path"], &["String", "NotText", "FileError"]),
    ("Files", "lines", &["path"], &["List<String>", "FileError"]),
    ("Files", "read_bytes", &["path"], &["Bytes", "FileError"]),
    ("Files", "chunks", &["path"], &["List<Bytes>", "FileError"]),
    ("Files", "write", &["path", "text"], &["FileSaved", "FileError"]),
    ("Files", "write_bytes", &["path", "bytes"], &["FileSaved", "FileError"]),
    ("Files", "append", &["path", "text"], &["FileSaved", "FileError"]),
    ("Files", "list", &["path"], &["List<String>", "FileError"]),
    ("Files", "remove", &["path"], &["FileSaved", "FileError"]),
    ("ExecutableFiles", "write", &["path", "bytes"], &["FileSaved", "FileError"]),
    ("Window", "is_open", &[], &["Bool"]),
    ("Window", "show", &["pixels", "width"], &[]),
    ("Window", "set_title", &["text"], &[]),
    ("Window", "pressed", &[], &["List<String>"]),
    ("Window", "held", &[], &["List<String>"]),
    ("Speaker", "play", &["samples"], &[]),
    ("Tcp", "url", &[], &["String"]),
    ("Tcp", "needs_tls", &[], &["Bool"]),
    ("Tcp", "login", &[], &["String", "TcpError"]),
    ("Tcp", "open", &[], &["Bool", "TcpError"]),
    ("Tcp", "push", &["bytes"], &[]),
    ("Tcp", "ask", &["bytes"], &["Bytes", "TcpError"]),
    ("Tcp", "more", &[], &["Bytes", "TcpError"]),
    ("Tcp", "start_tls", &[], &["TlsStarted", "TcpError"]),
    ("Tcp", "nonce", &[], &["Bytes"]),
    ("Tcp", "recall", &["key"], &["Bytes"]),
    ("Tcp", "remember", &["key", "bytes"], &[]),
    ("Tcp", "done", &[], &[]),
    ("Tcp", "close", &[], &[]),
];
// Parametry metod Db i DbRead. Klucz i wartość mogą mieć dowolny typ. Metody save i delete nie mają wyniku.
pub const DB_METHODS: [(&str, &[&str]); 5] = [
    ("get", &["collection", "key"]),
    ("all", &["collection"]),
    ("save", &["collection", "key", "value"]),
    ("delete", &["collection", "key"]),
    ("transaction", &["work"]),
];
// Parametry metod Http. `headers` można pominąć i zawsze ma nazwę: `api.get("/x", headers: …)`.
pub const HTTP_METHODS: [(&str, &[&str]); 5] = [
    ("get", &["path", "headers"]),
    ("post", &["path", "body", "headers"]),
    ("put", &["path", "body", "headers"]),
    ("patch", &["path", "body", "headers"]),
    ("delete", &["path", "headers"]),
];
// Nagłówki, które ustawia samo połączenie. Własny `host` mógłby zmienić serwer, a `content_length` koniec zapytania.
// Po `accept_encoding` odpowiedź przyszłaby skompresowana.
pub const CONNECTION_HEADERS: [&str; 10] = [
    "host", "content_length", "transfer_encoding", "connection", "keep_alive", "upgrade", "te", "trailer", "expect", "accept_encoding",
];
// Nagłówki, w których zawsze jest klucz albo hasło.
pub const SECRET_HEADERS: [&str; 3] = ["authorization", "proxy_authorization", "cookie"];
// Metody uprawnień, przed którymi może stać `try`: (typ, metoda, typ błędów). Metody o tej samej nazwie
// mają te same błędy, bo try_rest nie zna typu odbiorcy.
pub const CAP_TRY: [(&str, &str, &[&str]); 16] = [
    ("Mailer", "send", &["MailError"]),
    ("Files", "read", &["NotText", "FileError"]),
    ("Files", "lines", &["FileError"]),
    ("Files", "read_bytes", &["FileError"]),
    ("Files", "chunks", &["FileError"]),
    ("Files", "write", &["FileError"]),
    ("Files", "write_bytes", &["FileError"]),
    ("Files", "append", &["FileError"]),
    ("Files", "list", &["FileError"]),
    ("Files", "remove", &["FileError"]),
    ("ExecutableFiles", "write", &["FileError"]),
    ("Tcp", "login", &["TcpError"]),
    ("Tcp", "open", &["TcpError"]),
    ("Tcp", "ask", &["TcpError"]),
    ("Tcp", "more", &["TcpError"]),
    ("Tcp", "start_tls", &["TcpError"]),
];

// Funkcje wbudowane, przed którymi może stać `try`: (funkcja, typ wyniku, błąd). Typ z get to typ
// wartości słownika.
pub const BUILTIN_TRY: [(&str, &str, &str); 7] = [
    ("parse_int", "Int", "NotANumber"),
    ("parse_ints", "List<Int>", "NotANumber"),
    ("parse_money", "Money", "NotANumber"),
    ("parse_float", "Float", "NotANumber"),
    ("parse_date", "Date", "NotADate"),
    ("to_text", "String", "NotText"),
    ("get", "", "NoKey"),
];

pub fn builtin_error(name: &str) -> Option<&'static str> {
    BUILTIN_TRY.iter().find(|(n, ..)| *n == name).map(|(_, _, e)| *e)
}

// Typ o samej nazwie. Linia 0: nie stoi w programie, tylko jest wywnioskowany.
pub fn named(n: &str) -> TypeExpr {
    TypeExpr::Name {
        name: n.to_string(),
        args: vec![],
        cond: None,
        fields: None,
        line: 0,
    }
}

pub fn is_cap(t: &TypeExpr) -> bool {
    matches!(t, TypeExpr::Name { name, .. } if CAPS.contains(&name.as_str()))
}

pub const LIST_METHODS: [&str; 3] = ["map", "filter", "reverse"];

pub fn builtin_fn(name: &str) -> Option<(usize, bool)> {
    BUILTIN_FNS.iter().find(|(n, _, _)| *n == name).map(|(_, a, s)| (*a, *s))
}

pub struct VariantInfo<'a> {
    pub fields: Option<&'a Vec<Field>>,
    pub file: String,
    pub line: usize,
}

pub struct FnInfo<'a> {
    pub spec: Option<(&'a FnDecl, &'a SourceFile)>,
    pub imp: Option<(&'a FnDecl, &'a SourceFile)>,
}

impl<'a> FnInfo<'a> {
    pub fn decl(&self) -> &'a FnDecl {
        self.spec.or(self.imp).unwrap().0
    }
    pub fn module(&self) -> &'a str {
        &self.spec.or(self.imp).unwrap().1.module
    }
    pub fn body(&self) -> Option<&'a Vec<Stmt>> {
        self.imp.and_then(|(d, _)| d.body.as_ref())
    }
    // Funkcja z biblioteki, a nie z tego projektu.
    pub fn is_foreign(&self) -> bool {
        self.spec.or(self.imp).unwrap().1.is_lib
    }
    pub fn is_private(&self) -> bool {
        self.spec.is_none()
    }
    // Funkcja z ciałem w tests/.
    pub fn is_test(&self) -> bool {
        self.imp.is_some_and(|(_, f)| f.is_test)
    }
}

pub struct Env<'a> {
    pub types: BTreeMap<String, (&'a TypeDecl, &'a SourceFile)>,
    pub variants: BTreeMap<String, VariantInfo<'a>>,
    pub fns: BTreeMap<String, FnInfo<'a>>,
    pub diags: Vec<Diag>,
}

// Czy typ wymienia którąś z nazw: sam, w unii, jako element listy albo w polu wariantu.
pub fn names_any(t: &TypeExpr, names: &BTreeSet<&str>) -> bool {
    t.alts().into_iter().any(|a| match a {
        TypeExpr::Name { name, args, fields, .. } => {
            names.contains(name.as_str()) || args.iter().any(|x| names_any(x, names)) || fields.iter().flatten().any(|f| names_any(&f.ty, names))
        }
        _ => false,
    })
}

// Czy w bloku jest return z wartością.
fn gives(ss: &[Stmt]) -> bool {
    ss.iter().any(|s| match s {
        Stmt::Return { expr, .. } => expr.is_some(),
        Stmt::If { then, els, .. } => gives(then) || els.as_deref().is_some_and(gives),
        Stmt::While { body, .. } | Stmt::For { body, .. } => gives(body),
        Stmt::Match { arms, .. } => arms.iter().any(|a| gives(&a.body)),
        Stmt::Set { .. } | Stmt::Expr { .. } => false,
    })
}

impl<'a> Env<'a> {
    // Projekt razem z funkcjami jego bibliotek.
    pub fn of(p: &'a Project) -> Env<'a> {
        Env::build(p.files.iter().chain(&p.lib_files))
    }

    pub fn build(files: impl IntoIterator<Item = &'a SourceFile>) -> Env<'a> {
        let files: Vec<&'a SourceFile> = files.into_iter().collect();
        let mut env = Env {
            types: BTreeMap::new(),
            variants: BTreeMap::new(),
            fns: BTreeMap::new(),
            diags: vec![],
        };
        for (_, vs) in BUILTIN_UNIONS {
            for v in vs.iter() {
                env.variants.insert(
                    v.to_string(),
                    VariantInfo {
                        fields: None,
                        file: "(built-in)".into(),
                        line: 0,
                    },
                );
            }
        }
        for v in BUILTIN_VARIANTS {
            env.variants.insert(
                v.to_string(),
                VariantInfo {
                    fields: None,
                    file: "(built-in)".into(),
                    line: 0,
                },
            );
        }
        // Najpierw nazwy typów, bo od nich zależy, czy człon unii to nowy wariant.
        for &f in &files {
            for it in &f.items {
                if let Item::Type(t) = it {
                    if env.is_builtin_type(&t.name) {
                        env.diags.push(Diag::new(&f.path, t.line, t!("type {} is built in", "typ {} jest wbudowany", t.name)));
                    } else if let Some((_, pf)) = env.types.get(&t.name) {
                        env.diags
                            .push(Diag::new(&f.path, t.line, t!("type {} is already defined in {}", "typ {} jest już zdefiniowany w {}", t.name, pf.path)));
                    } else {
                        env.types.insert(t.name.clone(), (t, f));
                    }
                }
            }
        }
        for &f in &files {
            for it in &f.items {
                match it {
                    Item::Type(t) => {
                        if let TypeBody::Rhs(terms) = &t.body {
                            for term in terms {
                                if let TypeExpr::Name {
                                    name,
                                    fields,
                                    line,
                                    args,
                                    cond,
                                } = term
                                {
                                    if env.is_type(name) {
                                        continue;
                                    }
                                    if !args.is_empty() || cond.is_some() {
                                        env.diags.push(Diag::new(&f.path, *line, t!("unknown type {}", "nieznany typ {}", name)));
                                        continue;
                                    }
                                    if let Some(prev) = env.variants.get(name) {
                                        // Wbudowany błąd może być członem własnej unii: type Blad = NotText | FileError.
                                        if prev.line == 0 && fields.is_none() && terms.len() > 1 {
                                            continue;
                                        }
                                        let at = match prev.line {
                                            0 => tr("built-in", "wbudowany").to_string(),
                                            n => format!("{}:{}", prev.file, n),
                                        };
                                        env.diags.push(Diag::new(
                                            &f.path,
                                            *line,
                                            t!(
                                                "variant {} is already defined ({}); variant names are unique in a directory",
                                                "wariant {} jest już zdefiniowany ({}); nazwy wariantów są unikalne w katalogu",
                                                name, at
                                            ),
                                        ));
                                        continue;
                                    }
                                    env.variants.insert(
                                        name.clone(),
                                        VariantInfo {
                                            fields: fields.as_ref(),
                                            file: f.path.clone(),
                                            line: *line,
                                        },
                                    );
                                }
                            }
                        }
                    }
                    Item::Fn(d) => {
                        let e = env.fns.entry(d.name.clone()).or_insert(FnInfo { spec: None, imp: None });
                        let slot = if f.is_impl { &mut e.imp } else { &mut e.spec };
                        if let Some((_, pf)) = slot {
                            let msg = t!("function {} is already defined in {}; function names are unique in a directory",
                                "funkcja {} jest już zdefiniowana w {}; nazwy funkcji są unikalne w katalogu", d.name, pf.path);
                            env.diags.push(Diag::new(&f.path, d.line, msg));
                        } else {
                            *slot = Some((d, f));
                        }
                    }
                }
            }
        }
        env
    }

    pub fn is_builtin_type(&self, n: &str) -> bool {
        PRIMS.contains(&n) || CAPS.contains(&n) || n == "List" || n == "Map" || n == SECRET || BUILTIN_RECORDS.iter().any(|(r, _)| *r == n) || BUILTIN_UNIONS.iter().any(|(r, _)| *r == n)
    }

    pub fn is_type(&self, n: &str) -> bool {
        self.is_builtin_type(n) || self.types.contains_key(n)
    }

    // Definicja typu o tej nazwie. W `types` są tylko typy programu, więc wbudowany Secret jest osobno.
    pub fn find_type(&self, n: &str) -> Option<(&'a TypeDecl, &'a SourceFile)> {
        if n == SECRET {
            return Some((&SECRET_TYPE.0, &SECRET_TYPE.1));
        }
        self.types.get(n).copied()
    }

    // Czy to wartość, której opis błędu nie pokazuje: Secret, typ oparty na nim, unia albo lista z nim. Pola rekordów
    // mają własne typy, więc tu się nie liczą.
    pub fn is_secret(&self, t: &TypeExpr) -> bool {
        self.secret_in(t, &mut vec![])
    }

    // Typ może zawierać sam siebie, więc do każdej nazwy zagląda raz.
    fn secret_in(&self, t: &TypeExpr, seen: &mut Vec<String>) -> bool {
        t.alts().into_iter().any(|a| {
            let TypeExpr::Name { name, args, .. } = a else { return false };
            if name == SECRET || args.iter().any(|x| self.secret_in(x, seen)) {
                return true;
            }
            let Some(TypeBody::Rhs(ts)) = self.find_type(name).map(|(d, _)| &d.body) else { return false };
            if seen.contains(name) {
                return false;
            }
            seen.push(name.clone());
            ts.iter().any(|x| self.secret_in(x, seen))
        })
    }

    // Nazwy typów i wariantów, które mają w środku Secret, także w polach. Liczone raz na program, bo przechodzenie
    // typów od nowa dla każdego parametru dokładało `sowa test` dużego programu 27% instrukcji.
    pub fn secret_names(&self) -> BTreeSet<&str> {
        let mut out = BTreeSet::from([SECRET]);
        loop {
            let before = out.len();
            for (n, (d, _)) in &self.types {
                let has = match &d.body {
                    TypeBody::Rhs(ts) => ts.iter().any(|t| names_any(t, &out)),
                    TypeBody::Record(fs) => fs.iter().any(|f| names_any(&f.ty, &out)),
                };
                if has {
                    out.insert(n);
                }
            }
            for (n, v) in &self.variants {
                if v.fields.is_some_and(|fs| fs.iter().any(|f| names_any(&f.ty, &out))) {
                    out.insert(n);
                }
            }
            if out.len() == before {
                return out;
            }
        }
    }

    // Pola rekordu (użytkownika albo wbudowanego) jako (nazwa, tekst typu) do komunikatów i sprawdzeń.
    pub fn record_fields(&self, n: &str) -> Option<Vec<String>> {
        if let Some((_, fs)) = BUILTIN_RECORDS.iter().find(|(r, _)| *r == n) {
            return Some(fs.iter().map(|(f, _)| f.to_string()).collect());
        }
        match self.find_type(n) {
            Some((
                TypeDecl {
                    body: TypeBody::Record(fs), ..
                },
                _,
            )) => Some(fs.iter().map(|f| f.name.clone()).collect()),
            _ => None,
        }
    }

    pub fn variant_fields(&self, n: &str) -> Option<Vec<String>> {
        self.variants
            .get(n)
            .and_then(|v| v.fields.map(|fs| fs.iter().map(|f| f.name.clone()).collect()))
    }

    // Wywołanie, które nic nie zwraca, np. `db.save(…)`. W teście to krok, a nie sprawdzenie. Typu odbiorcy tu nie znamy,
    // a Files.write i Http.delete mają wynik, choć Terminal.write i Db.delete go nie mają, więc brak wyniku potwierdza
    // jeszcze rt::check_done.
    pub fn no_result(&self, x: &Expr) -> bool {
        match &x.kind {
            ExprKind::Call { name, .. } => self.fns.get(name).is_some_and(|f| f.decl().ret.is_none()),
            ExprKind::Method { name, args, .. } if name == "transaction" => match args.last().map(|a| &a.value.kind) {
                Some(ExprKind::Lambda { body: LambdaBody::Expr(x), .. }) => self.no_result(x),
                Some(ExprKind::Lambda { body: LambdaBody::Block(b), .. }) => !gives(b),
                _ => false,
            },
            ExprKind::Method { name, .. } => matches!(name.as_str(), "save" | "delete") || IO_METHODS.iter().any(|m| m.1 == name && m.3.is_empty()),
            _ => false,
        }
    }

    // Błędy, które `try` przed wywołaniem x oddaje wyżej. Typ odbiorcy metody sprawdza check.
    pub fn try_rest(&self, x: &Expr) -> Vec<TypeExpr> {
        match &x.kind {
            ExprKind::Call { name, .. } => match self.fns.get(name) {
                Some(f) => f.decl().ret.iter().flat_map(|r| r.alts().into_iter().skip(1).cloned()).collect(),
                None => builtin_error(name).map(named).into_iter().collect(),
            },
            ExprKind::Method { name, .. } => CAP_TRY
                .iter()
                .find(|(_, m, _)| m == name)
                .map_or(vec![], |(_, _, es)| es.iter().map(|e| named(e)).collect()),
            _ => vec![],
        }
    }

    // Błędy w typie: warianty, które stoją w nim po pierwszej możliwości, tak jak w sygnaturze.
    pub fn errors_in(&self, t: &TypeExpr) -> Vec<String> {
        let fails = |t: &&&TypeExpr| self.leaves(t).iter().any(|l| self.variants.contains_key(l));
        t.alts().iter().skip(1).filter(fails).map(|t| t.to_string()).collect()
    }

    // Liście typu: nazwy wariantów i typów, po rozwinięciu unii nazwanych.
    pub fn leaves(&self, t: &TypeExpr) -> Vec<String> {
        let mut out = vec![];
        self.leaves_into(t, &mut out, 0);
        out
    }

    fn leaves_into(&self, t: &TypeExpr, out: &mut Vec<String>, depth: usize) {
        if depth > 20 {
            return;
        }
        for a in t.alts() {
            if let TypeExpr::Name { name, .. } = a {
                if let Some((_, vs)) = BUILTIN_UNIONS.iter().find(|(u, _)| *u == name) {
                    out.extend(vs.iter().map(|v| v.to_string()));
                    continue;
                }
                match self.find_type(name) {
                    Some((
                        TypeDecl {
                            body: TypeBody::Rhs(terms), ..
                        },
                        _,
                    )) if terms.len() > 1 || !self.is_single_refine(terms) => {
                        for term in terms {
                            self.leaves_into(term, out, depth + 1);
                        }
                    }
                    _ => out.push(name.clone()),
                }
            }
        }
    }

    // Zawężenie albo inna nazwa typu (`type Percent = Int(...)`), a nie unia ani rekord.
    pub fn is_refine(&self, t: &TypeExpr) -> bool {
        match t {
            TypeExpr::Name { name, fields: None, cond, .. } if self.is_type(name) => cond.is_some() || self.leaves(t) == [name.clone()],
            _ => false,
        }
    }

    // Typ bazowy po rozwinięciu zawężeń i warunki ze wszystkich poziomów, z parametrem value.
    pub fn flatten(&self, t: &TypeExpr) -> (String, Vec<Expr>) {
        self.flatten_in(t, 0)
    }

    fn flatten_in(&self, t: &TypeExpr, depth: usize) -> (String, Vec<Expr>) {
        let TypeExpr::Name { name, args, cond, .. } = t else {
            return (t.to_string(), vec![]);
        };
        let own: Vec<Expr> = cond.as_deref().cloned().into_iter().collect();
        if let Some((TypeDecl { body: TypeBody::Rhs(ts), .. }, _)) = self.find_type(name) {
            if ts.len() == 1 && self.is_refine(&ts[0]) && depth < 20 {
                let (b, mut cs) = self.flatten_in(&ts[0], depth + 1);
                cs.extend(own);
                return (b, cs);
            }
        }
        let base = if args.is_empty() {
            name.clone()
        } else {
            let a: Vec<String> = args.iter().map(|x| x.to_string()).collect();
            format!("{}<{}>", name, a.join(", "))
        };
        (base, own)
    }

    // `type Quantity = Int(value > 0)` to zawężenie, a nie unia: jego liść to sama nazwa.
    // `type SendError = MailError` bez warunku to inna nazwa tej samej unii, więc się rozwija.
    fn is_single_refine(&self, terms: &[TypeExpr]) -> bool {
        terms.len() == 1
            && matches!(&terms[0], TypeExpr::Name { name, cond, .. } if self.is_type(name) && (cond.is_some() || !self.is_union(name, 0)))
    }

    fn is_union(&self, n: &str, depth: usize) -> bool {
        if BUILTIN_UNIONS.iter().any(|(u, _)| *u == n) {
            return true;
        }
        match self.find_type(n) {
            Some((TypeDecl { body: TypeBody::Rhs(ts), .. }, _)) => {
                ts.len() > 1
                    || (depth < 20 && matches!(&ts[0], TypeExpr::Name { name, cond: None, .. } if self.is_union(name, depth + 1)))
            }
            _ => false,
        }
    }
}
