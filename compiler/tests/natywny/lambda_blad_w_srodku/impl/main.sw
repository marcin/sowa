fn main(terminal: Terminal)
  pre = "złapana wartość o sporej długości"
  xs = [5, 4, 3, 2, 1, 0, -1]
  ys = xs.map(x => pre + to_string(x))
  terminal.write(to_string(len(ys)) + "\n")
  zs = ys.map(y => [y, pre])
  terminal.write(to_string(len(zs)) + "\n")
  q = xs.map(x => pre + to_string(100 / x))
  terminal.write(to_json(q) + "\n")
