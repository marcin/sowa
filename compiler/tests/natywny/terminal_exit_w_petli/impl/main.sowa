fn walk(t: Terminal, n: Int) -> Int
  var xs = []
  var i = 0
  while i < 100
    xs = xs + ["element listy numer " + to_string(i)]
    if i == n
      t.write_error(at(xs, i) + "\n")
      t.exit(len(xs))
    i = i + 1
  return 0

fn main(terminal: Terminal)
  terminal.write("a")
  terminal.write("b\n")
  x = walk(terminal, 7)
  terminal.write(to_string(x) + "\n")
