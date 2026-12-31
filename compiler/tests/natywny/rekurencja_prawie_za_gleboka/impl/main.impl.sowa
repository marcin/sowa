fn down(n: Int, s: String) -> Int
  if n == 0
    return 0
  t = s + "!"
  x = down(n - 1, s)
  return x + len(t)

fn main(terminal: Terminal)
  terminal.write(to_string(down(9000, "tekst w ramce dość długi")) + "\n")
