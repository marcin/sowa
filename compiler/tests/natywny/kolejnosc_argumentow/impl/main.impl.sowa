type R
  a: String
  b: Int
  c: List<String>

fn say(t: Terminal, s: String) -> String
  t.write(s + " ")
  return s + " długi ogon tekstu"

fn num(t: Terminal, n: Int) -> Int
  t.write("n" + to_string(n) + " ")
  return n

fn f(a: String, b: Int, c: String) -> String
  return a + to_string(b) + c

fn main(terminal: Terminal)
  r = R(c: [say(terminal, "c1"), say(terminal, "c2")], b: num(terminal, 1), a: say(terminal, "a"))
  terminal.write("\n" + to_json(r) + "\n")
  s = f(c: say(terminal, "C"), b: num(terminal, 2), a: say(terminal, "A"))
  terminal.write("\n" + s + "\n")
  w = r with c: [say(terminal, "w1")], b: num(terminal, 3)
  terminal.write("\n" + to_json(w) + "\n")
  l = [say(terminal, "l1"), say(terminal, "l2"), say(terminal, "l3")]
  terminal.write("\n" + join(l, ",") + "\n")
  j = say(terminal, "x") + say(terminal, "y") + say(terminal, "z")
  terminal.write("\n" + j + "\n")
  k = num(terminal, 10) - num(terminal, 3) * num(terminal, 2) + num(terminal, 1) / num(terminal, 1)
  terminal.write("\n" + to_string(k) + "\n")
  p = put(put(empty_map(), say(terminal, "k1"), num(terminal, 4)), say(terminal, "k2"), num(terminal, 5))
  terminal.write("\n" + to_json(p) + "\n")
  h = html"<a>{say(terminal, "h1")}{num(terminal, 6)}</a>"
  terminal.write("\n" + to_string(h) + "\n")
