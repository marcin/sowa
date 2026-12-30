type Point
  x: Int
  y: Int

type Shape
  name: String
  at: Point
  pts: List<Point>
  w: Float
  price: Money
  on: Bool
  raw: Bytes
  born: Date
  meta: Map<String, Int>

type Scene
  main: Shape
  other: Shape
  depth: Int

fn show(s: Shape) -> String
  return s.name + " (" + to_string(s.at.x) + "," + to_string(s.at.y) + ") " + to_string(len(s.pts)) + " " + to_string(s.w) + " " + to_string(s.price) + " " + to_string(s.on) + " " + to_hex(s.raw) + " " + to_string(s.born) + " " + to_json(s.meta)

fn make(name: String, x: Int) -> Shape
  d = parse_date("2020-05-06") as Date or parse_date("2000-01-01") as Date
  return Shape(name: name, at: Point(x: x, y: -x), pts: [Point(x: 1, y: 2), Point(x: x, y: x)], w: x, price: 10.10, on: x > 0, raw: to_bytes(name), born: d, meta: put(empty_map(), name, x))

fn move(p: Point, dx: Int) -> Point
  return p with x: p.x + dx

fn main(terminal: Terminal)
  a = make("kwadrat o bardzo długiej nazwie", 3)
  s = Scene(main: a, other: make("k", -1), depth: 1)
  terminal.write(show(s.main) + "\n")
  terminal.write(show(s.other) + "\n")
  terminal.write(show(a) + "\n")
  terminal.write(to_string(s.main.at.x + s.main.at.y + s.other.at.x) + " " + s.main.name + " " + to_string(s.depth) + "\n")
  t = s with depth: 2, main: s.other
  terminal.write(show(t.main) + " " + to_string(t.depth) + " " + to_string(s.depth) + "\n")
  u = s with other: s.main with name: s.main.name + "!", at: move(s.main.at, 10)
  terminal.write(show(u.other) + "\n")
  terminal.write(show(u.main) + "\n")
  var v = make("v", 5)
  v = v with at: move(v.at, 1)
  v = v with at: move(v.at, 1), pts: v.pts + [v.at]
  v = v with name: v.name + v.name, raw: v.raw + v.raw
  terminal.write(show(v) + "\n")
  w = v
  v = v with w: v.w / 2, price: v.price + 1, on: not v.on
  terminal.write(show(v) + "\n" + show(w) + "\n")
  terminal.write(to_string(v == w) + to_string(s == s) + to_string(u != s) + to_string(Point(x: 1, y: 2) == Point(y: 2, x: 1)) + "\n")
  terminal.write(make("tmp", 7).name + to_string(make("tmp", 7).at.y) + "\n")
  n = a.name
  p = a.at
  q = a.pts
  terminal.write(n + to_string(p.x) + to_string(len(q)) + "\n")
  terminal.write(to_json(t.main.meta) + "\n")
