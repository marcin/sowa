fn show(t: Terminal, xs: List<Int>)
  t.write(to_string(len(xs)) + ":" + join(xs.map(x => to_string(x)), ",") + "\n")

fn main(terminal: Terminal)
  var xs = []
  show(terminal, xs)
  for i in [5, 3, 9, 1, 7, 3, 5]
    xs = xs + [i]
  show(terminal, xs)
  show(terminal, xs + [100])
  show(terminal, [100] + xs)
  show(terminal, xs + xs)
  show(terminal, xs + [1, 2])
  show(terminal, [] + xs + [])
  show(terminal, xs.reverse())
  show(terminal, xs.map(x => x * x))
  show(terminal, xs.filter(x => x > 3))
  show(terminal, xs.filter(x => x > 100))
  show(terminal, distinct(xs))
  show(terminal, sort_by(xs, x => x))
  show(terminal, sort_by(xs, x => -x))
  show(terminal, sort_by(xs, x => x % 3))
  terminal.write(to_string(sum(xs)) + " " + to_string(sum(xs.filter(x => x > 100))) + " " + to_string(at(xs, 0) + at(xs, len(xs) - 1)) + "\n")
  terminal.write(to_string(xs == xs) + to_string(xs == xs.reverse()) + to_string(xs != []) + to_string(contains(to_json(xs), "9")) + "\n")
  ys = xs
  xs = xs + [42]
  show(terminal, xs)
  show(terminal, ys)
  var zs = ys
  zs = zs + [1]
  zs = zs + [2]
  show(terminal, ys)
  show(terminal, zs)
  xs = xs + xs
  show(terminal, xs)
  xs = xs + [len(xs)]
  show(terminal, xs)
  xs = [len(xs)] + xs
  show(terminal, xs)
  var big = []
  var i = 0
  while i < 1000
    big = big + [i]
    i = i + 1
  terminal.write(to_string(sum(big)) + " " + to_string(len(big.filter(x => x % 7 == 0))) + "\n")
