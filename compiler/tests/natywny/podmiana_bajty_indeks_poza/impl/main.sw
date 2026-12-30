fn main(terminal: Terminal)
  b = to_bytes("abc")
  terminal.write(to_hex(replace_at(b, 2, len(b))) + "\n")
  terminal.write(to_hex(replace_at(b, len(b), 300)) + "\n")
