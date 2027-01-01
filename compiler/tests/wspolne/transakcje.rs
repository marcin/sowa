// Projekt, w którym transakcja czeka na sieć albo na zegar, a clock.sleep dostaje złe argumenty. Linia z błędem kończy się komentarzem `// błąd: fragment`.
// Korzystają z niego transakcje.rs i kompilator_w_sowie.rs.
#![allow(dead_code)]

pub const WAITS: &[(&str, &str)] = &[
    (
        "sowa.toml",
        "[project]\nname = \"app\"\n\n[resources]\ndb = { type = \"Db\", url = \"memory\" }\nother = { type = \"Db\", url = \"memory\" }\napi = { type = \"Http\", url = \"https://api.example\" }\nmail = { type = \"Mailer\", server = \"127.0.0.1:25\", from = \"a@example.com\" }\nnet = { type = \"Tcp\", url = \"x://host.example:1\" }\nthreads = { type = \"Threads\" }\nclock = { type = \"Clock\" }\n\n[libraries]\nbank = { path = \"bank\" }\n",
    ),
    ("src/main.sowa", "fn main(db: Db, other: Db, api: Http, mail: Mailer, net: Tcp, threads: Threads, clock: Clock)\n"),
    (
        "impl/main.impl.sowa",
        r#"fn main(db: Db, other: Db, api: Http, mail: Mailer, net: Tcp, threads: Threads, clock: Clock)
  direct(db, api, mail, net)
  through(db, api)
  stored(db, api)
  parallel(db, api, threads)
  nested(db, other, api)
  outside(db, api, mail)
  library(db, api)
  asleep(db, clock)

fn direct(db: Db, api: Http, mail: Mailer, net: Tcp)
  _a = db.transaction(tx =>
    _b = api.post("/", "x") // błąd: api.post w db.transaction: cała baza czekałaby na odpowiedź obcego serwera; zrób to przed transakcją albo po niej
    tx.save("docs", key: "a", value: 1)
  )
  _c = db.transaction(tx => [1, 2].map(x => api.get("/"))) // błąd: api.get w db.transaction: cała baza
  _d = db.transaction(tx =>
    for x in tx.all<Int>("docs")
      if x > 1
        _ = mail.send("a@example.com", "Temat", html"<b>Treść</b>") // błąd: mail.send w db.transaction: cała baza
    _ = net.url()
    opened = net.open() as Bool or return 0 // błąd: net.open w db.transaction: cała baza
    return len(net.ask(to_bytes("x")) as Bytes or return 1) // błąd: net.ask w db.transaction: cała baza
  )

// Czekanie ukryte w funkcjach, także takich, które wołają siebie nawzajem.
fn through(db: Db, api: Http)
  _a = db.transaction(tx => notify("a", api)) // błąd: notify w db.transaction wywołuje http.post: cała baza
  _b = db.transaction(tx =>
    save(tx, 1)
    return even(4, api) // błąd: even w db.transaction wywołuje api.get: cała baza
  )

fn save(db: Db, n: Int)
  db.save("docs", key: "n", value: n)

fn notify(key: String, api: Http) -> Bool
  return deeper(key, api)

fn deeper(key: String, http: Http) -> Bool
  match http.post("/" + key, "")
    HttpResponse => return true
    HttpError => return false

fn even(n: Int, api: Http) -> Bool
  if n == 0
    return true
  return odd(n - 1, api)

fn odd(n: Int, api: Http) -> Bool
  if n == 0
    return api.get("/") is HttpResponse
  return even(n - 1, api)

// Lambda w zmiennej czeka dopiero tam, gdzie ktoś jej używa.
fn stored(db: Db, api: Http)
  fetch = x => notify(x, api)
  again = fetch
  first = ["a"].map(fetch)
  _a = db.transaction(tx => ["a", "b"].map(again)) // błąd: again w db.transaction wywołuje http.post: cała baza
  _b = db.transaction(tx => len(first))

fn parallel(db: Db, api: Http, threads: Threads)
  _a = db.transaction(tx =>
    parts = threads.map(["a", "b"], x => notify(x, api)) // błąd: notify w db.transaction wywołuje http.post: cała baza
    tx.save("docs", key: "parts", value: len(parts))
  )

// Jeden błąd, choć transakcje są dwie. Nazwa jest z tej zewnętrznej.
fn nested(db: Db, other: Db, api: Http)
  _a = db.transaction(tx =>
    _b = other.transaction(o =>
      o.save("docs", key: "a", value: 1)
      return notify("a", api) // błąd: notify w db.transaction wywołuje http.post: cała baza
    )
  )
  _c = db.transaction(tx => inner(other, api)) // błąd: inner w db.transaction wywołuje api.post: cała baza

fn inner(other: Db, api: Http)
  _a = api.post("/", "")
  _b = other.transaction(o => o.save("docs", key: "b", value: 1))

// Przed transakcją i po niej wolno, a jej wynik można wysłać.
fn outside(db: Db, api: Http, mail: Mailer)
  answers = ["a", "b"].map(x => api.get("/" + x))
  saved = db.transaction(tx =>
    tx.save("docs", key: "n", value: len(answers))
    return len(answers)
  ) as Int or return
  _a = api.post("/", to_string(saved))

fn library(db: Db, api: Http)
  rate = bank.rate("EUR", api)
  _a = db.transaction(tx => tx.save("docs", key: "rate", value: rate))
  _b = db.transaction(tx => tx.save("docs", key: "rate", value: bank.rate("EUR", api))) // błąd: bank.rate w db.transaction wywołuje api.get: cała baza

fn asleep(db: Db, clock: Clock)
  clock.sleep(10)
  _a = db.transaction(tx =>
    clock.sleep(10) // błąd: clock.sleep w db.transaction: cała baza czekałaby razem z programem; poczekaj przed transakcją albo po niej
    tx.save("docs", key: "day", value: to_string(clock.today()))
  )
  _b = db.transaction(tx => rest(clock)) // błąd: rest w db.transaction wywołuje clock.sleep: cała baza czekałaby razem z programem

fn rest(clock: Clock)
  clock.sleep(20)
  clock.sleep(ms: 20)
  clock.sleep() // błąd: Clock.sleep bierze 1 argument, a dostaje 0
  clock.sleep(1, 2) // błąd: Clock.sleep bierze 1 argument, a dostaje 2
  clock.sleep("20") // błąd: Clock.sleep bierze Int, a dostaje String
  clock.sleep(1.5) // błąd: Clock.sleep bierze Int, a dostaje Float
  slept = clock.sleep(1) // błąd: Clock.sleep nie ma wyniku, więc nie ma czego przypisać do slept
  clock.sleep(seconds: 1) // błąd: Clock.sleep nie ma parametru seconds; parametry: ms
"#,
    ),
    ("bank/sowa.toml", "[project]\nname = \"bank\"\n"),
    ("bank/src/bank.sowa", "fn rate(code: String, api: Http) -> Int\n"),
    (
        "bank/impl/bank.impl.sowa",
        r#"fn rate(code: String, api: Http) -> Int
  match api.get("/" + code)
    HttpResponse r => return len(r.body)
    HttpError => return 0
"#,
    ),
];
