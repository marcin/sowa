fn copy(xs: List<String>, start: String, from: Int, end: Int) -> String
  var out = start
  var i = from
  while i < end
    out = out + at(xs, i)
    i = i + 1
  return out + "|" + to_string(i)

// Druga pętla dopisuje do tekstu, którego kopię trzyma inna zmienna.
fn copy_twice(xs: List<String>, end: Int) -> String
  var out = ""
  var i = 0
  while i < end
    out = out + at(xs, i)
    i = i + 1
  first = out
  i = 0
  while i < len(xs)
    out = out + at(xs, i)
    i = i + 1
  return first + "/" + out

fn numbers(n: Int) -> List<Int>
  var xs = []
  while len(xs) < n
    xs = xs + [len(xs)]
  return xs

fn main(terminal: Terminal)
  short = ["a", "", "bc", "ż", "🦉"]
  long = [1, 2, 3].map(i => "element dłuższy niż piętnaście bajtów nr " + to_string(i) + ";")
  many = numbers(300).map(i => to_string(i) + ",")
  terminal.write(copy(short, "", 0, 5) + "\n")
  terminal.write(copy(short, "", 3, 3) + "\n")
  terminal.write(copy(short, "x", 4, 2) + "\n")
  terminal.write(copy(short, "początek dłuższy niż piętnaście bajtów ", 1, 4) + "\n")
  terminal.write(copy(long, "", 0, 3) + "\n")
  terminal.write(copy(long, "", 1, 2) + "\n")
  terminal.write(copy([], "pusto", 0, 0) + "\n")
  terminal.write(copy_twice(short, 2) + "\n")
  terminal.write(copy_twice(long, 1) + "\n")
  t = copy(many, "", 0, 300)
  terminal.write(to_string(len(t)) + " " + join(split(t, "299"), "#") + "\n")
