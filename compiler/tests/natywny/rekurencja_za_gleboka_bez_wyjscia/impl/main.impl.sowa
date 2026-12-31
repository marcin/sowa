fn r(n: Int, s: String) -> Int
  t = s + to_string(n % 10)
  x = r(n + 1, s)
  return x + len(t) + len(s)

fn main(terminal: Terminal)
  terminal.write_error("start na stderr\n")
  terminal.write(to_string(r(0, "długi tekst trzymany w każdej ramce")) + "\n")
