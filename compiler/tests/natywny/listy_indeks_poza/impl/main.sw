fn pick(xs: List<Int>, i: Int) -> Int
  return at(xs, i)

fn main(terminal: Terminal)
  xs = [1, 2, 3]
  terminal.write(to_string(pick(xs, 2)) + "\n")
  terminal.write(to_string(pick(xs, -1)) + "\n")
