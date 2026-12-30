fn three(a: String, b: List<Int>, c: Int, d: String) -> String
  return a + to_json(b) + to_string(c) + d

fn boom(n: Int) -> Int
  return 10 / n

fn say(t: Terminal, s: String) -> String
  t.write("(" + s + ")")
  return s + " — długi tekst do zwolnienia"

fn main(terminal: Terminal)
  xs = [1, 2, 3]
  s = "wartość początkowa dość długa"
  terminal.write(three(s + "!", xs + [4], boom(2), s) + "\n")
  terminal.write(three(say(terminal, "a"), xs + [5], boom(len(xs) - 3), say(terminal, "d")) + "\n")
