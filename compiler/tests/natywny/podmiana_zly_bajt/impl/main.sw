fn main(terminal: Terminal)
  b = to_bytes("abc")
  terminal.write(to_hex(replace_at(b, 2, len(b))) + "\n")
  terminal.write(to_hex(replace_at(b, 1, at(b, 0) + 159)) + "\n")
