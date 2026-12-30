type S = A(v: Int, s: String) | B(v: Int, other: List<Int>)

fn get_v(x: S) -> Int
  return x.v

fn main(terminal: Terminal)
  xs = [A(v: 1, s: "długi tekst w wariancie A!"), B(v: 2, other: [3])]
  for x in xs
    terminal.write(to_string(x.v) + " " + to_string(get_v(x)) + "\n")
    y = x with v: x.v * 10
    terminal.write(to_json(y) + to_json(x) + "\n")
  a = at(xs, 0)
  terminal.write(a.s + "\n")
  terminal.write(a.other + "\n")
