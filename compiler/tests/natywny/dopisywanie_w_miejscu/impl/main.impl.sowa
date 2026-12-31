fn many(a: String, n: Int) -> String
  var x = a
  x = x + "1" + a + "2" + a + "3" + a + "4" + a + "5" + a + "6" + a + "7" + a + "8" + a + "9" + a + "." + to_string(n)
  return x

fn itself(a: String) -> String
  var x = a
  x = x + x
  x = x + "-" + x + "-" + x
  return x

fn kept(a: String) -> List<String>
  var x = a
  var all = []
  for i in numbers(4)
    all = all + [x]
    x = x + "+" + to_string(i)
  return all + [x]

fn cleared(a: String) -> String
  var x = a
  var out = ""
  for i in numbers(3)
    x = x + a + to_string(i)
    out = out + x + "|"
    x = ""
  return out + x

fn numbers(n: Int) -> List<Int>
  var xs = []
  while len(xs) < n
    xs = xs + [len(xs)]
  return xs

fn main(terminal: Terminal)
  long = "tekst dłuższy niż piętnaście bajtów"
  for a in ["", "ab", "dokładnie 15 b", "dokładnie 15 ba", long]
    terminal.write(many(a, len(a)) + "\n" + itself(a) + "\n")
    terminal.write(join(kept(a), " ") + "\n" + cleared(a) + "\n" + a + "\n")
  var x = ""
  for i in numbers(20000)
    x = x + to_string(i % 10) + "ż"
  terminal.write(to_string(len(x)) + " " + to_string(len(split(x, "9ż0ż"))) + "\n")
