// Projekt, który łamie `only`. Linia z błędem kończy się komentarzem `// błąd: fragment`.
// Korzystają z niego only.rs i kompilator_w_sowie.rs.
#![allow(dead_code)]

pub fn toml(ksef: &str, gus: &str, db: &str) -> String {
    format!("[project]\nname = \"app\"\n\n[resources]\nksef = {{ {ksef} }}\ngus = {{ {gus} }}\ndb = {{ {db} }}\n")
}

pub const ONLY: &[(&str, &str)] = &[
    (
        "sowa.toml",
        "[project]\nname = \"app\"\n\n[resources]\nksef = { type = \"Http\", url = \"https://ksef.example\", only = [\"ksef\"] }\ngus = { type = \"Http\", url = \"https://gus.example\" }\ndb = { type = \"Db\", url = \"memory\", only = [\"main\", \"tax/rate\"] }\n",
    ),
    ("src/main.sowa", "fn main(ksef: Http, gus: Http, db: Db)\n"),
    (
        "impl/main.impl.sowa",
        r#"fn main(ksef: Http, gus: Http, db: Db)
  send("a", http: ksef)
  _a = gus.post("/", "")
  order(gus, ksef)
  _b = db.transaction(tx => save(tx))
  _c = db.transaction(tx => tax.rate.keep(1, tx))
  _d = ksef.post("/", "") // błąd: ksef.post: zasobu ksef można używać tylko w ksef (only w sowa.toml), a to moduł main; wywołaj funkcję stamtąd i przekaż jej ksef
  helper(1, ksef)

fn helper(n: Int, inny: Http)
  if n > 0
    helper(n - 1, inny)
  _ = [1].map(x => inny.get("/")) // błąd: inny.get: zasobu ksef
"#,
    ),
    ("src/ksef.sowa", "fn send(body: String, http: Http)\n"),
    (
        "impl/ksef.impl.sowa",
        "fn send(body: String, http: Http)\n  _a = http.post(\"/\", body)\n  deeper(http)\n\nfn deeper(h: Http)\n  _a = h.post(\"/\", \"\")\n",
    ),
    ("src/orders.sowa", "fn order(a: Http, b: Http)\n\nfn save(db: DbRead)\n\nfn unused(ksef: Http)\n"),
    (
        "impl/orders.impl.sowa",
        r#"fn order(a: Http, b: Http)
  _a = a.post("/", "")
  send("b", b)
  _ = b.post("/", "") as String or "" // błąd: b.post: zasobu ksef

fn save(db: DbRead)
  match db.get("k", "a") // błąd: db.get: zasobu db można używać tylko w main, tax/rate
    _ => return

// Zasób ksef tu nie dochodzi: ta sama nazwa parametru nic nie znaczy.
fn unused(ksef: Http)
  _a = ksef.post("/", "")
"#,
    ),
    ("src/tax/rate.sowa", "fn keep(n: Int, db: Db)\n"),
    (
        "impl/tax/rate.impl.sowa",
        "fn keep(n: Int, db: Db)\n  db.save(\"k\", key: \"a\", value: n)\n  _a = db.transaction(tx => tx.save(\"k\", key: \"b\", value: n))\n",
    ),
];
