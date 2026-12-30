type Pos = Int(α > 0)

fn f(x: Pos) -> String
  return "pozycja numer " + to_string(x)

fn main(terminal: Terminal)
  xs = [3, 2, 1, 0]
  terminal.write("x\n")
  terminal.write(to_json(sort_by(xs, x => f(x))) + "\n")
