type R
  name: String
  items: List<String>
  n: Int

fn inc(r: R) -> R
  return r with n: r.n + 1

fn add(r: R, s: String) -> R
  return r with items: r.items + [s]

fn show(t: Terminal, r: R)
  t.write(r.name + " " + to_string(r.n) + " [" + join(r.items, ",") + "]\n")

fn main(terminal: Terminal)
  var r = R(name: "nazwa rekordu dłuższa", items: [], n: 0)
  var history = []
  var i = 0
  while i < 20
    if i % 3 == 0
      history = history + [r]
    r = inc(r)
    r = add(r, to_string(i))
    r = r with name: r.name + "."
    i = i + 1
  show(terminal, r)
  for h in history
    show(terminal, h)
  a = r
  b = a with n: 100
  c = a with name: "c", items: a.items.reverse()
  show(terminal, a)
  show(terminal, b)
  show(terminal, c)
  show(terminal, r with n: r.n + len(r.items), items: [r.name])
  show(terminal, r)
