fn main(terminal: Terminal)
  var x = 1
  while true
    terminal.write(to_string(x) + "\n")
    x = x * 1000
