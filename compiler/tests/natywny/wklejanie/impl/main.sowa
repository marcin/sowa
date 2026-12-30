fn inc(n: Int) -> Int
  return n + 1

// Zmienia własny parametr; zmienna wołającego ma zostać bez zmian.
fn drain(n: Int, step: Int) -> Int
  var left = n
  var k = 0
  while left > 0
    left = left - step
    k = k + 1
  return k

fn half(f: Float) -> Float
  return f / 2.0

fn mixed(a: Int, f: Float, s: String, b: Int) -> String
  return s + to_string(a) + ":" + to_string(f) + ":" + to_string(b)

fn moved(p: Point, by: Int) -> Point
  return p with x: p.x + by, name: p.name + "'"

fn shape(n: Int) -> Shape
  if n % 3 == 0
    return Dot
  if n % 3 == 1
    return Circle(radius: n)
  return Named(name: "kształt o długiej nazwie nr " + to_string(n))

fn size(s: Shape) -> Int
  match s
    Dot => return 0
    Circle c => return c.radius
    Named n => return len(n.name)

fn even(n: Int) -> Bool
  if n == 0
    return true
  return odd(n - 1)

fn odd(n: Int) -> Bool
  if n == 0
    return false
  return even(n - 1)

fn fib(n: Int) -> Int
  if n < 2
    return n
  return fib(n - 1) + fib(n - 2)

fn ends(s: String) -> String
  return "<" + s + ">"

fn pick(xs: List<String>, i: Int) -> String
  return at(xs, i)

fn main(terminal: Terminal)
  var n = 5
  var total = 0
  while n < 9
    total = total + inc(inc(n)) * inc(n)
    terminal.write(to_string(drain(n, 2)) + " " + to_string(drain(inc(n), n)) + " " + to_string(n) + "\n")
    n = inc(n)
  terminal.write(to_string(total) + "\n")
  terminal.write(to_string(half(half(7.0)) + half(1.0)) + " " + mixed(n, half(3.0), ends(ends("ą")), inc(n)) + "\n")
  start = Point(x: 1, y: half(5.0), name: "punkt o nazwie dłuższej niż 15 bajtów")
  var p = start
  for i in [1, 2, 3]
    p = moved(moved(p, i), inc(i))
  terminal.write(to_string(p.x) + " " + to_string(p.y) + " " + p.name + " / " + start.name + "\n")
  for i in [0, 1, 2, 3, 4, 5]
    terminal.write(to_string(size(shape(i))) + " " + to_string(even(i)) + " " + to_string(odd(i)) + " " + to_string(fib(i * 3)) + "\n")
  names = ["a", ends("tekst dłuższy niż piętnaście bajtów"), ends("")]
  terminal.write(pick(names, 1) + pick(names, 2) + ends(pick(names, 0)) + pick(names, 1) + "\n")
