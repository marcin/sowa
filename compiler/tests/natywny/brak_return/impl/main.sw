fn f(n: Int) -> String
  s = "tekst dłuższy niż piętnaście bajtów " + to_string(n)
  if n == 0
    return s

fn main(terminal: Terminal)
  terminal.write(f(0) + "\n")
  terminal.write(f(1) + "\n")
