fn loud(t: Terminal, s: String, v: Bool) -> Bool
  t.write(s)
  return v

fn main(terminal: Terminal)
  for a in [true, false]
    for b in [true, false]
      x = loud(terminal, "a", a) && loud(terminal, "b", b)
      y = loud(terminal, "c", a) || loud(terminal, "d", b)
      z = not a == b
      w = a != b && not loud(terminal, "e", a)
      terminal.write(" " + to_string(x) + " " + to_string(y) + " " + to_string(z) + " " + to_string(w) + "\n")
