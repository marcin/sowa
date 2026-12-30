fn main(terminal: Terminal)
  var bs = [to_bytes("a"), to_bytes("długi ciąg bajtów ponad limit"), bytes([])]
  bs = bs + [bytes([0, 255])]
  terminal.write(join(bs.map(b => to_hex(b)), " ") + "\n")
  terminal.write(join(bs.reverse().map(x => to_hex(x)), " ") + "\n")
  terminal.write(join(sort_by(bs, b => len(b)).map(x => to_hex(x)), " ") + "\n")
  terminal.write(to_string(len(distinct(bs + bs))) + "\n")
  var grid = []
  for r in [0, 1, 2, 3]
    var row = []
    for c in [0, 1, 2, 3]
      row = row + [r * 4 + c]
    grid = grid + [row]
  terminal.write(to_json(grid) + "\n")
  terminal.write(to_json(grid.map(row => sum(row))) + "\n")
  terminal.write(to_json(grid.reverse().map(row => row.reverse())) + "\n")
  terminal.write(to_json(grid.map(row => row.map(x => x + at(at(grid, 0), 1)))) + "\n")
  old = grid
  grid = grid.map(row => row + [sum(row)])
  grid = grid + [at(grid, 0)]
  terminal.write(to_json(old) + "\n" + to_json(grid) + "\n")
  terminal.write(to_json(sort_by(grid, row => -sum(row))) + "\n")
  terminal.write(to_string(at(at(grid, 2), 4)) + "\n")
  deep = [[["a"], []], [], [["b", "c długie długie długie"]]]
  terminal.write(to_json(deep) + "\n")
  for a in deep
    for b in a
      terminal.write("(" + join(b, "+") + ")")
    terminal.write(";")
  terminal.write("\n")
