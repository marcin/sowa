fn bump(item: Item, by: Int) -> Item
  var it = item
  a = it.n + it.n
  it = it with n: it.n + by
  b = it.n + it.n
  it = it with n: it.n * 2, name: it.name + "!"
  c = it.n + it.n
  it = it with tags: it.tags + [it.name + to_string(a) + to_string(b) + to_string(c)]
  return it with n: it.n + len(it.tags) + len(it.name)

fn change(xs: List<Item>, i: Int, x: Item) -> List<Item>
  var ys = []
  for y in xs
    if len(ys) == i
      ys = ys + [x]
    else
      ys = ys + [y]
  return ys

fn both(xs: List<Item>, i: Int, j: Int) -> List<Item>
  var ys = xs
  x = at(ys, i)
  ys = change(ys, j, at(ys, j) with n: at(ys, i).n + 1)
  y = at(ys, i)
  ys = change(ys, i, at(ys, i) with n: at(ys, j).n + x.n + y.n)
  return ys

fn branch(item: Item, up: Bool) -> Int
  var it = item
  before = it.n
  if up
    it = it with n: it.n + 100
  after = it.n
  if after > before
    it = it with n: after + it.n
  return before + after + it.n

fn numbers(n: Int) -> List<Int>
  var xs = []
  while len(xs) < n
    xs = xs + [len(xs)]
  return xs

fn main(terminal: Terminal)
  start = Item(name: "nazwa dłuższa niż piętnaście bajtów", n: 5, tags: [])
  var it = start
  for i in numbers(3)
    it = bump(it, i)
    terminal.write(it.name + " " + to_string(it.n) + " " + join(it.tags, ";") + "\n")
  terminal.write(start.name + " " + to_string(start.n) + " " + to_string(branch(start, true)) + " " + to_string(branch(start, false)) + "\n")
  xs = [start, start with n: 7, it]
  terminal.write(join(both(xs, 0, 1).map(x => to_string(x.n)), " ") + "\n")
  terminal.write(join(both(xs, 1, 0).map(x => to_string(x.n)), " ") + "\n")
  terminal.write(join(both(xs, 1, 1).map(x => to_string(x.n)), " ") + "\n")
  terminal.write(join(both(xs, 2, 0).map(x => to_string(x.n)), " ") + "\n")
  terminal.write(join(xs.map(x => to_string(x.n)), " ") + "\n")
