type P
  a: String
  b: List<String>

fn mk(n: Int) -> P
  return P(a: "pole a numer " + to_string(n) + " długie", b: [to_string(n), "drugie pole listy długie"])

fn id(s: String) -> String
  return s

fn lst(n: Int) -> List<P>
  return [mk(n), mk(n + 1)]

fn main(terminal: Terminal)
  terminal.write(mk(1).a + "\n")
  terminal.write(join(mk(2).b, "|") + "\n")
  terminal.write(at(mk(3).b, 1) + "\n")
  terminal.write(at(lst(4), 1).a + "\n")
  terminal.write(at(at(lst(5), 0).b, 0) + "\n")
  mk(6)
  id("odrzucony wynik o długości ponad piętnaście")
  lst(7)
  terminal.write(to_string(len(lst(8))) + to_string(len(mk(9).a)) + "\n")
  terminal.write(to_string(mk(1) == mk(1)) + to_string(mk(1) != mk(2)) + to_string(mk(1).a == mk(1).a) + "\n")
  match mk(10), lst(11)
    p, [x, y] => terminal.write(p.a + x.a + y.a + "\n")
    _, _ => terminal.write("?\n")
  for p in lst(12)
    for s in p.b
      terminal.write(s + ";")
  terminal.write("\n")
  n = mk(13) with a: mk(14).a
  terminal.write(n.a + join(n.b, "") + "\n")
  terminal.write((mk(15) with b: []).a + "\n")
  var p = mk(16)
  p = mk(len(p.a))
  p = P(a: p.a + p.a, b: p.b + p.b)
  p = p with a: id(p.a), b: p.b.map(s => s + p.a)
  terminal.write(to_json(p) + "\n")
