fn copy(xs: List<String>, from: Int, end: Int) -> String
  var out = "wynik: "
  var i = from
  while i < end
    out = out + at(xs, i)
    i = i + 1
  return out

fn main(terminal: Terminal)
  long = [1, 2, 3].map(i => "element dłuższy niż piętnaście bajtów nr " + to_string(i) + ";")
  terminal.write(copy(long, 0, 3) + "\n")
  terminal.write(copy(long, 0 - 1, 2) + "\n")
