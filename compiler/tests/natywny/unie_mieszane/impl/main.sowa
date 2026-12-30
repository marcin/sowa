type P
  name: String
  n: Int

type Shape = Dot | Circle(r: Int, label: String) | Rect(w: Int, h: Int)
type Any = Int | String | List<Int> | P | Shape | Bool

fn show(a: Any) -> String
  match a
    Int n => return "int " + to_string(n)
    String s => return "tekst " + s
    List xs => return "lista " + to_string(len(xs)) + " " + to_json(xs)
    P p => return "p " + p.name + " " + to_string(p.n)
    Dot => return "kropka"
    Circle c => return "koło " + to_string(c.r) + " " + c.label
    Rect r => return "prostokąt " + to_string(r.w * r.h)
    Bool b => return "bool " + to_string(b)

fn bigger(s: Shape) -> Shape
  match s
    Dot => return Circle(r: 1, label: "z kropki, dość długa etykieta")
    Circle c => return c with r: c.r * 2, label: c.label + "!"
    Rect r => return r with h: r.h + 1

fn main(terminal: Terminal)
  label = "etykieta dłuższa niż piętnaście bajtów"
  xs = [1, 2, 3]
  values = [5, -9007199254740991, "", "krótki", "tekst dłuższy niż piętnaście bajtów", xs, [], P(name: label, n: 2), Dot, Circle(r: 3, label: label), Rect(w: 2, h: 5), true, false]
  for v in values
    terminal.write(show(v) + " | " + to_json(v) + "\n")
  var line = ""
  for a in values
    for b in values
      if a == b
        line = line + "1"
      if a != b
        line = line + "0"
    line = line + "\n"
  terminal.write(line)
  c = Circle(r: 3, label: label)
  d = c with r: 4
  e = bigger(c)
  terminal.write(show(c) + "; " + show(d) + "; " + show(e) + "; " + show(c) + "\n")
  terminal.write(to_string(c == d) + to_string(c == (d with r: 3)) + to_string(bigger(d) == bigger(d)) + to_string(bigger(Dot) == Dot) + "\n")
  var s = Dot
  var i = 0
  while i < 30
    s = bigger(s)
    i = i + 1
    if i % 10 == 0
      terminal.write(show(s) + "\n")
  var r = Rect(w: 3, h: 0)
  for k in xs + xs
    if k > 0
      r = bigger(r)
  terminal.write(show(r) + " " + show(xs) + "\n")
