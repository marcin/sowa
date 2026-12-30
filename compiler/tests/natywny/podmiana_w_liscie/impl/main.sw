type Point
  x: Int
  y: Int
  name: String

type Image
  width: Int
  pixels: List<Int>

type Shape = Dot | Circle(r: Int) | Text(t: String)

fn numbers(n: Int) -> List<Int>
  var xs = []
  while len(xs) < n
    xs = xs + [len(xs)]
  return xs

fn changed(xs: List<Int>, i: Int, x: Int) -> List<Int>
  return replace_at(xs, i, x)

fn turned(xs: List<Int>) -> List<Int>
  var out = xs
  var i = 0
  while i * 2 < len(xs) - 1
    last = len(xs) - 1 - i
    out = replace_at(out, i, at(xs, last))
    out = replace_at(out, last, at(xs, i))
    i = i + 1
  return out

fn moved(p: Point, by: Int) -> Point
  return p with x: p.x + by

fn painted(image: Image, x: Int, y: Int, color: Int) -> Image
  return image with pixels: replace_at(image.pixels, y * image.width + x, color)

fn put_row(rows: List<List<Int>>, x: Int, y: Int, v: Int) -> List<List<Int>>
  return replace_at(rows, y, replace_at(at(rows, y), x, v))

fn shape(s: Shape) -> String
  match s
    Dot => return "kropka"
    Circle c => return "koło " + to_string(c.r)
    Text t => return "napis " + t.t

fn numbers_and_owners(terminal: Terminal)
  var xs = numbers(6)
  old = xs
  xs = replace_at(xs, 0, 100)
  xs = replace_at(xs, 5, at(xs, 5) + at(xs, 0))
  xs = replace_at(xs, 2, -7)
  terminal.write(to_json(old) + " " + to_json(xs) + "\n")
  terminal.write(to_json(changed(xs, 1, 9)) + " " + to_json(xs) + "\n")
  terminal.write(to_json(turned(xs)) + " " + to_json(turned(numbers(5))) + " " + to_json(turned([1])) + "\n")
  terminal.write(to_json(replace_at([1, 2, 3], 1, 20)) + "\n")
  all = [xs, xs, old]
  terminal.write(to_json(replace_at(all, 1, replace_at(at(all, 1), 0, 0))) + " " + to_json(all) + "\n")

fn kinds(terminal: Terminal)
  long = "tekst dłuższy niż piętnaście bajtów"
  var names = ["a", long, "c"]
  before = names
  names = replace_at(names, 0, long + "!")
  names = replace_at(names, 1, "b")
  names = replace_at(names, 2, at(names, 0))
  terminal.write(join(before, ",") + "\n" + join(names, ",") + "\n")
  var words = split("x y z", " ")
  words = replace_at(words, 1, at(words, 2) + at(words, 0))
  terminal.write(join(words, " ") + "\n")
  var fs = [1.5, 2.5, 3.5]
  fs = replace_at(fs, 1, at(fs, 0) * 3.0)
  terminal.write(to_json(fs) + "\n")
  var bs = [true, true, false]
  bs = replace_at(bs, 0, not at(bs, 0))
  bs = replace_at(bs, 2, 1 < 2)
  terminal.write(to_json(bs) + "\n")
  var ps = [Point(x: 1, y: 2, name: "p"), Point(x: 3, y: 4, name: long)]
  first = at(ps, 0)
  ps = replace_at(ps, 0, moved(at(ps, 1), 10))
  ps = replace_at(ps, 1, first with y: 40)
  terminal.write(to_json(ps) + " " + to_json(first) + "\n")
  var shapes = [Dot, Circle(r: 2), Text(t: long)]
  shapes = replace_at(shapes, 0, Text(t: "nowy"))
  shapes = replace_at(shapes, 2, Dot)
  shapes = replace_at(shapes, 1, Circle(r: 3))
  terminal.write(join(shapes.map(s => shape(s)), ", ") + "\n")
  var maybe = ["1", "x", "3"].map(t => parse_int(t))
  maybe = replace_at(maybe, 1, 2)
  maybe = replace_at(maybe, 0, parse_int("y"))
  terminal.write(join(maybe.map(m => to_string(m as Int or -1)), " ") + "\n")

fn bytes_and_fields(terminal: Terminal)
  var b = to_bytes("abc")
  same = b
  b = replace_at(b, 0, 255)
  b = replace_at(b, 2, 0)
  b = replace_at(b, 1, at(b, 0) - 1)
  terminal.write(to_hex(same) + " " + to_hex(b) + "\n")
  var image = Image(width: 3, pixels: numbers(6))
  empty = image
  image = painted(image, 2, 1, 50)
  image = painted(image, 0, 0, 10)
  image = image with pixels: replace_at(image.pixels, 1, len(image.pixels))
  terminal.write(to_json(empty) + " " + to_json(image) + "\n")
  var rows = [numbers(3), numbers(3), numbers(2)]
  rows = put_row(rows, 1, 0, 7)
  rows = put_row(rows, 0, 2, 8)
  terminal.write(to_json(rows) + "\n")
  var words = empty_map()
  words = put(words, "a", [1, 2])
  words = put(words, "a", replace_at(get(words, "a") as List<Int> or [0], 0, 5))
  terminal.write(to_json(words) + "\n")

// Sito: 20 tysięcy razy cała lista byłaby za wolna.
fn primes(n: Int) -> Int
  var composite = numbers(n).map(i => i < 2)
  var i = 2
  while i * i < n
    if not at(composite, i)
      var k = i * i
      while k < n
        composite = replace_at(composite, k, true)
        k = k + i
    i = i + 1
  return len(composite.filter(c => not c))

fn main(terminal: Terminal)
  numbers_and_owners(terminal)
  kinds(terminal)
  bytes_and_fields(terminal)
  terminal.write(to_string(primes(200000)) + "\n")
