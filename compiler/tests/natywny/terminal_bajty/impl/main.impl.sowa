fn main(terminal: Terminal)
  b = terminal.read_bytes()
  match b
    Bytes x =>
      terminal.write(to_hex(x) + " " + to_string(len(x)) + "\n")
      terminal.write_bytes(x)
      terminal.write_bytes(bytes([0, 255, 10]) + x)
    _ => terminal.write("brak\n")
  terminal.write("koniec\n")
