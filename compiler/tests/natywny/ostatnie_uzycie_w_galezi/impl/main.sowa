type R
  name: String
  list: List<String>

fn use(s: String) -> String
  return s + "."

fn pick(t: Terminal, n: Int) -> String
  a = "tekst A numer " + to_string(n) + " dość długi"
  b = ["element " + to_string(n)]
  r = R(name: a + "?", list: b + [a])
  if n == 0
    return use(a)
  else if n == 1
    t.write(join(b, ",") + "\n")
  else if n == 2
    x = r
    return x.name
  else if n == 3
    return join(r.list, "+")
  match n == 4
    b4 =>
      if b4
        t.write(r.name + "\n")
      else
        t.write("_\n")
  return "koniec " + a

fn pick2(t: Terminal, n: Int) -> List<String>
  a = "tekst A numer " + to_string(n) + " dość długi"
  var out = []
  if n % 2 == 0
    out = out + [a]
  if n > 2
    t.write(use(a) + "\n")
  return out

fn main(terminal: Terminal)
  for n in [0, 1, 2, 3, 4, 5]
    terminal.write("=" + pick(terminal, n) + "\n")
    terminal.write(to_json(pick2(terminal, n)) + "\n")
  var carried = "niesiona w pętli wartość"
  var other = []
  for i in [1, 2, 3, 4, 5, 6]
    if i % 2 == 0
      other = other + [carried]
      carried = "nowa " + to_string(i) + " wartość w pętli dość długa"
    else if i == 3
      terminal.write(carried + "\n")
    else
      tmp = carried
      carried = tmp + "!"
  terminal.write(carried + " " + to_json(other) + "\n")
  var k = 0
  var buf = ["start start start start"]
  while k < 5
    moved = buf
    buf = moved + [at(moved, k)]
    if k == 3
      buf = []
      buf = buf + moved + [at(moved, 0)]
    k = k + 1
  terminal.write(to_json(buf) + "\n")
