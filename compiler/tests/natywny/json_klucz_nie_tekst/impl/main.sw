fn main(terminal: Terminal)
  m = put(empty_map(), 5, "a")
  terminal.write("x\n")
  terminal.write(to_json(m) + "\n")
