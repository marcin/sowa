fn main(terminal: Terminal)
  args = terminal.args()
  terminal.write(to_string(len(args)) + " " + to_json(args) + "\n")
  match args
    ["add", a, b] =>
      x = parse_int(a) as Int or return
      y = parse_int(b) as Int or return
      terminal.write(to_string(x + y) + "\n")
      terminal.write_error("błąd na stderr: " + a + "\n")
      terminal.exit(3)
      terminal.write("po exit\n")
    _ => terminal.write("?\n")
