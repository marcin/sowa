fn main(terminal: Terminal)
  var n = 0
  var total = 0
  var keep = []
  for line in terminal.lines()
    n = n + 1
    v = parse_int(line) as Int or
      keep = keep + [line]
      return
    total = total + v
    terminal.write(to_string(n) + ": " + to_string(v) + " " + to_string(total) + "\n")
  terminal.write("koniec " + to_string(n) + " " + to_string(total) + "\n")
