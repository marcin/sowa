fn main(terminal: Terminal)
  a = terminal.read_line()
  b = terminal.read_line()
  match a
    String s => terminal.write("1[" + s + "]\n")
    _ => terminal.write("1 brak\n")
  match b
    String s => terminal.write("2[" + s + "]\n")
    _ => terminal.write("2 brak\n")
  rest = terminal.read()
  match rest
    String s => terminal.write("reszta[" + s + "]\n")
    _ => terminal.write("reszta brak\n")
  c = terminal.read_line()
  terminal.write(to_json(c) + "\n")
