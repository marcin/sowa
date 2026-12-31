// Projekt, który źle używa threads.map. Linia z błędem kończy się komentarzem `// błąd: fragment`.
// Korzystają z niego watki.rs i kompilator_w_sowie.rs.
#![allow(dead_code)]

pub const BAD: &[(&str, &str)] = &[
    ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\napi = { type = \"Http\", url = \"https://example.com\" }\n"),
    ("src/main.sowa", "fn main(terminal: Terminal, api: Http, clock: Clock, threads: Threads)\n"),
    (
        "impl/main.impl.sowa",
        r#"fn main(terminal: Terminal, api: Http, clock: Clock, threads: Threads)
  xs = [1, 2, 3]
  good = threads.map(xs, x => ask(x, api))
  terminal.write(join(good, " "))
  total = sum(threads.map(threads.map(xs, x => x + 1), x => x * 2))
  a = threads.map(xs) // błąd: Threads.map bierze listę i lambdę: threads.map(lista, x => …)
  b = threads.map(xs, total) // błąd: Threads.map bierze listę i lambdę
  c = threads.map(total, x => x) // błąd: Threads.map bierze List, a dostaje Int
  d = threads.map(xs, x => log(x, terminal)) // błąd: z uprawnień może używać tylko Http, a nie terminal (Terminal); zrób to po threads.map
  e = threads.map(xs, x => now(x, api, clock)) // błąd: a nie clock (Clock)
  f = threads.map(xs, x => len(threads.map(xs, y => y + x))) // błąd: a nie threads (Threads)
  g = threads.map(xs, x => x + "a") // błąd: + nie działa na Int i String
  h = threads.filter(xs, x => x > 1) // błąd: threads (Threads) nie ma metody filter; dostępne: map

fn ask(x: Int, api: Http) -> String
  match api.get("/" + to_string(x))
    HttpResponse r => return r.body
    HttpError => return ""

fn log(x: Int, terminal: Terminal) -> Int
  terminal.write("x")
  return x

fn now(x: Int, api: Http, clock: Clock) -> Int
  return x
"#,
    ),
];
