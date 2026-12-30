type S = A | B(v: String) | C(n: Int)

fn run(t: Terminal, xs: List<S>) -> String
  var acc = ""
  var n = 0
  for x in xs
    match x
      A => acc = acc + "a"
      B b =>
        acc = acc + b.v
        t.write(acc + "\n")
      C c =>
        if c.n < 0
          return "stop " + acc
        n = n + c.n
  match n
    Int k => acc = acc + " " + to_string(k)
  match xs
    [] => return "puste"
    [first, _] => t.write("dwa " + to_json(first) + "\n")
    _ => t.write("wiele\n")
  return acc

fn pair(t: Terminal, a: String, b: String)
  match a, b
    "x", y => t.write("x+" + y + "\n")
    y, "x" => t.write(y + "+x\n")
    _, _ => t.write("nic\n")

fn main(terminal: Terminal)
  terminal.write(run(terminal, [A, B(v: "bardzo długi tekst wariantu"), C(n: 2), A]) + "\n")
  terminal.write(run(terminal, [A, B(v: "b")]) + "\n")
  terminal.write(run(terminal, [C(n: 1), C(n: -1), A]) + "\n")
  terminal.write(run(terminal, []) + "\n")
  pair(terminal, "x", "x")
  pair(terminal, "q", "x")
  pair(terminal, "q", "q")
  match join(["to", "tymczasowy tekst dłuższy"], " ")
    "to tymczasowy tekst dłuższy" => terminal.write("temp ok\n")
    s => terminal.write("temp " + s + "\n")
