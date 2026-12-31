type P
  a: String
  b: List<String>
  c: Int

fn main(terminal: Terminal)
  var acc = []
  for i in [3, 2, 1, 0]
    p = P(a: "pole numer " + to_string(i), b: ["x długie długie długie", to_string(i)], c: 12 / i)
    acc = acc + [p]
    terminal.write(to_json(p) + "\n")
