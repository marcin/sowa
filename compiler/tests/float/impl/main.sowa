// Każdy wiersz wejścia to `działanie liczba liczba`, a wynik to jeden wiersz.
fn main(terminal: Terminal)
  for line in split(trim(terminal.read()), "\n")
    match split(line, " ")
      [op, x, y] =>
        a = parse_float(x) as Float or 0
        b = parse_float(y) as Float or 0
        terminal.write(calc(op, a, b) + "\n")
      _ => terminal.write("?\n")

fn calc(op: String, a: Float, b: Float) -> String
  match op
    "+" => return to_string(a + b)
    "-" => return to_string(a - b)
    "*" => return to_string(a * b)
    "/" => return to_string(a / b)
    "cmp" => return to_json([a < b, a <= b, a == b, a != b, a >= b, a > b])
    "round" => return to_string(round(a, floor(b)))
    "floor" => return to_string(floor(a))
    "money" => return to_json(to_money(a, floor(b)))
    "sqrt" => return to_string(sqrt(a))
    "abs" => return to_string(abs(a))
    "neg" => return to_string(-a) + " " + to_string(0 - a)
    "text" => return to_string(a)
    "json" => return to_json([a, b])
    "sum" => return to_string(sum([a, b, a])) + " " + to_string(sum([1, a, b]))
    "int" => return to_json([floor(a) + b, a - floor(b), floor(a) * b]) + to_json([floor(a) < b, a == floor(a), floor(a) >= b])
    _ => return "?"

fn add(a: Float, b: Float) -> Float
  return a + b

fn divide(a: Float, b: Float) -> Float
  return a / b

fn negate(a: Float) -> Float
  return -a

fn show_all(xs: List<Float>) -> List<String>
  return xs.map(x => to_string(x))

fn read_all(xs: List<String>) -> List<String>
  return xs.map(x =>
    match parse_float(x)
      Float f => return to_string(f)
      NotANumber => return "NotANumber"
  )

fn rounded(x: Float, places: Int) -> Float
  return round(x, places)

fn whole(x: Float) -> Int
  return floor(x)

fn whole_money(x: Money) -> Int
  return floor(x)

fn root(x: Float) -> Float
  return sqrt(x)

fn root_int(n: Int) -> Float
  return sqrt(n)

fn distance(p: Point) -> Float
  return sqrt(p.x * p.x + p.y * p.y)

fn area(s: Shape) -> Float
  match s
    Circle c => return 3.14159 * c.radius * c.radius
    Square q => return q.side * q.side

fn mean(xs: List<Float>) -> Float
  var total = 0.0
  for x in xs
    total = total + x
  return total / len(xs)

fn sorted(xs: List<Float>) -> List<Float>
  return sort_by(xs, x => x)

fn price(x: Float) -> Money
  return to_money(x, 2)

fn ratio(a: Money, b: Money) -> Float
  return to_float(a) / to_float(b)

fn share(x: Share) -> Share
  return x

fn angle(x: Angle) -> Angle
  return x

fn cold(x: Cold) -> Bool
  return x < 0

fn half(n: Int) -> Share
  return n * 0.5

fn compare(n: Int, x: Float) -> String
  if n == x
    return "=="
  if n < x
    return "<"
  return ">"

fn nested(xs: List<List<Float>>) -> String
  return to_json(xs) + " " + to_string(at(at(xs, 0), 0) / 2)

fn nested_money(xs: List<List<Money>>) -> Money
  return at(at(xs, 0), 0) / 2

fn parse_sample(text: String) -> Sample | NotANumber
  return text as Sample or NotANumber

fn as_json(s: Sample) -> String
  return to_json(s)

fn kind(text: String) -> String
  match parse_int(text)
    Int n => return "Int " + to_string(n)
    NotANumber =>
      x = parse_float(text) as Float or return "tekst"
      return "Float " + to_string(x)

fn distances(p: Point, q: Point) -> List<Float>
  var out = [p.x - q.x]
  out = out + [p.y - q.y]
  return out.map(d => d * d)

fn or_int(text: String, n: Int) -> List<Float>
  a = parse_float(text) as Float or 1
  b = parse_float(text) as Float or n
  return [a / 2, b / 2]

fn limited(text: String, n: Int) -> List<Float>
  a = parse_float(text) as Limit or 1
  b = parse_float(text) as Float(α > 0) or n
  return [a / 2, b / 2]

fn matched(k: Int) -> String
  xs = [to_float(k), 0.5]
  match at(xs, 0)
    Float f => return "Float " + to_string(f / 2)

fn in_list(i: Int, k: Int) -> Float
  xs = [3, 0.5, -1]
  return at(xs, i) / k

fn alias(text: String) -> Float
  match parse_float(text) as Limit or NotANumber
    Limit x => return x / 2
    NotANumber => return -1

fn reassigned(text: String) -> Float
  match parse_float(text)
    Float f =>
      var g = f
      g = g / 2
      return g
    NotANumber => return 0

fn pair(xs: List<Float>) -> Float
  match xs
    [a, b] => return a / b
    _ => return 0

fn first_or(xs: List<Float>, n: Int) -> Float
  if len(xs) == 0
    return to_float(n) / 2
  x = at(xs, 0) as Float or n
  return x / 2

fn loop_sum(n: Int) -> List<Float>
  var total = 0.0
  var i = 0
  while i < n
    i = i + 1
    total = total + i
  return [total, total / 2]

fn lambda(n: Int) -> List<Float>
  half = 0.5
  return [n, 1].map(x => x * half)
