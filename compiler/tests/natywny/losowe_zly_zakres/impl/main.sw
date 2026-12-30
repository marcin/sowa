fn main(terminal: Terminal, random: Random)
  terminal.write("x\n")
  terminal.write(to_string(random.int(5, 4)) + "\n")
