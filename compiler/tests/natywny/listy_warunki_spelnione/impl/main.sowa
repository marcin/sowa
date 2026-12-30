type Pos = Int(α > 0)
type NonEmpty = List<Int>(len(α) > 0)
type Positives = List<Pos>
type Few = List<String(len(α) > 0)>(xs => len(xs) <= 3)
type Grid = List<NonEmpty>(len(α) > 0)

type Order
  items: List<Int(α > 0)>(len(α) > 0)
  tags: Few

fn head(xs: NonEmpty) -> Int
  return at(xs, 0)

fn total(xs: Positives) -> Int
  return sum(xs)

fn inline(xs: List<Int(α > 0)>(len(α) > 0)) -> Int
  return sum(xs) + len(xs)

fn under(n: Int, xs: List<Int(α < n)>(len(α) == n)) -> List<Int(α < n)>(len(α) == n)
  if n == 0
    return []
  return xs.reverse()

fn corner(g: Grid) -> Int
  return at(at(g, 0), 0)

fn words(w: Few) -> String
  return join(w, "+")

fn grow(xs: NonEmpty) -> NonEmpty
  return xs + xs

fn main(terminal: Terminal)
  terminal.write(to_string(head([7, -1])) + " " + to_string(total([1, 2, 3])) + " " + to_string(total([])) + "\n")
  terminal.write(to_string(inline([4, 5])) + " " + to_json(under(3, [0, 1, 2])) + " " + to_json(under(0, [])) + "\n")
  terminal.write(to_string(corner([[9], [1, 2]])) + " " + words(["a", "długi napis dłuższy niż piętnaście"]) + " [" + words([]) + "]\n")
  o = Order(items: [1, 2], tags: ["x", "y", "z"])
  p = o with items: o.items + [3]
  terminal.write(to_json(o) + to_json(p) + "\n")
  var xs = [1]
  var i = 0
  while i < 8
    xs = grow(xs)
    i = i + 1
  terminal.write(to_string(len(xs)) + " " + to_string(total(xs)) + "\n")
