type R
  s: String
  xs: List<Int>

fn pair(a: String, b: String) -> String
  return "<" + a + "|" + b + ">"

fn main(terminal: Terminal)
  var s = "początkowa wartość tekstu"
  s = pair(s, s)
  terminal.write(s + "\n")
  s = s + s
  terminal.write(s + "\n")
  s = "[" + s + "]" + s
  terminal.write(s + "\n")
  var xs = [1, 2, 3]
  xs = xs + [len(xs)] + xs
  terminal.write(to_json(xs) + "\n")
  xs = xs + [sum(xs)]
  xs = [at(xs, 0)] + xs + [at(xs, len(xs) - 1)]
  terminal.write(to_json(xs) + "\n")
  xs = xs.map(x => x + at(xs, 1))
  terminal.write(to_json(xs) + "\n")
  xs = xs.filter(x => x > at(xs, 0))
  terminal.write(to_json(xs) + "\n")
  xs = sort_by(xs, x => x - len(xs))
  terminal.write(to_json(xs) + "\n")
  var r = R(s: "r", xs: [1])
  r = r with s: r.s + r.s, xs: r.xs + [len(r.s)]
  r = r with s: pair(r.s, r.s), xs: r.xs + r.xs
  r = R(s: r.s + to_json(r.xs), xs: r.xs + [len(r.s)])
  terminal.write(to_json(r) + "\n")
  var n = 5
  n = n + n * n - n / n
  terminal.write(to_string(n) + "\n")
  var w = "abc def ghi jkl mno pqr stu"
  w = w + join(split(w, " "), w)
  terminal.write(w + "\n")
  var l = ["a long long long string"]
  l = l + [join(l, "") + "x"]
  l = l + l
  terminal.write(to_json(l) + "\n")
  var m = put(empty_map(), "k", "wartość pierwsza długa")
  m = put(m, "k2", get(m, "k") as String or "")
  m = put(m, get(m, "k") as String or "", "trzecia")
  terminal.write(to_json(m) + "\n")
