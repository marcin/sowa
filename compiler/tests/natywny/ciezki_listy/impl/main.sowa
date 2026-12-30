fn work(seed: Int) -> Int
  var xs = []
  var i = 0
  while i < 500
    xs = xs + [(i * 31 + seed) % 1009]
    i = i + 1
  a = xs.map(x => x * 2)
  b = a.filter(x => x % 3 == 0)
  c = sort_by(b, x => -x)
  d = distinct(c.reverse())
  grid = d.map(x => [x, x + 1])
  return sum(grid.map(p => at(p, 1))) + len(xs + xs)

fn main(terminal: Terminal)
  var total = 0
  var i = 0
  while i < 10448
    total = (total + work(i)) % 1000000007
    i = i + 1
  terminal.write(to_string(total) + "\n")
