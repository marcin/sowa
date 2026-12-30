fn small(x: Int) -> Int
  return x as Small or -1

fn far(x: Int) -> Int
  return x as Far or -1

fn main(terminal: Terminal)
  for x in [0, 3, 9, 10, 94906265, 94906266, 94906267, -9, -10, 4503599627370495]
    terminal.write(to_string(small(x)) + " " + to_string(far(x)) + "\n")
  terminal.write(to_string(Span(b: -4).b) + "\n")
  terminal.write(to_string(Span(b: 0 - 4000000).b) + "\n")
