fn reading(text: String) -> Reading
  return parse_float(text) as Float or NoReading

fn halves(n: Int) -> Reading
  if n == 0
    return NoReading
  if n % 2 == 0
    return n
  return to_float(n) / 2

fn show_reading(r: Reading) -> String
  match r
    Float x => return to_string(x)
    NoReading => return "none"

fn rated(x: Float) -> Rated
  if x > 0
    return x as Rate
  return x as Rate or Unrated

fn loose(n: Int) -> Loose
  if n == 1
    return 1
  if n == 2
    return 2.5
  return NoLoose

fn loose_kind(x: Loose) -> String
  match x
    Int n => return "int " + to_string(n)
    Float f => return "float " + to_string(f)
    NoLoose => return "none"

fn payload_of(text: String, n: Int) -> Payload
  if n == 0
    return to_bytes(text)
  if n == 1
    return text
  return NoPayload

fn payload_text(p: Payload) -> String
  match p
    Bytes b => return to_string(len(b)) + " bytes " + (to_text(b) as String or "?")
    String s => return "text " + s
    NoPayload => return "nothing"

fn gauge(name: String, x: Int) -> Gauge
  if x == 0
    return Gauge(name: name, last: NoReading, raw: NoPayload, rate: Unrated)
  return Gauge(name: name, last: x, raw: to_bytes(name), rate: 1 / to_float(x))

fn rate_of(g: Gauge) -> Float
  if g.rate is Unrated
    return 1
  return g.rate as Float

fn lookup(marks: Map<String, Symbol>, key: String) -> Symbol | NoKey
  return get(marks, key)

fn spotted(marks: Map<String, Symbol>, key: String) -> String
  match get(marks, key)
    Text t => return "text " + t.text
    NoKey => return "no key"
    _ => return "other"

fn readings(names: List<String>, r: Reading) -> Map<String, Reading>
  var out = empty_map()
  for name in names
    out = put(out, name, r)
  return out

fn sum_readings(rs: List<Reading>) -> Float
  var out = 0.0
  for r in rs
    if r is Float
      out = out + (r as Float)
  return out

fn half_of(rs: List<Reading>, xs: List<Float>) -> List<Float>
  return [(at(rs, 0) as Float or 0) / 2, at(xs, 0) / 2]

fn joined(a: Sum, b: Sum) -> Sum
  match a, b
    Const x, Const y => return Const(value: x.value + y.value)
    Const x, _ =>
      if x.value == 0
        return b
    _, Const y =>
      if y.value == 0
        return a
    _, Total t => return Total(parts: [a] + t.parts)
    _, _ => return Plus(left: a, right: b)
  return Plus(left: a, right: b)

fn pairs(a: Reading, b: Payload, n: Int) -> String
  match a, b
    Float x, String s => return "both " + to_string(x) + " " + s
    Float x, Bytes c => return "reading " + to_string(x) + " bytes " + to_string(len(c))
    NoReading, String s => return "only " + s
    _, _ => return "nothing " + to_string(n)

fn chain_pair(a: Link, b: Link) -> String
  match a, b
    End, End => return "empty"
    Chain x, End => return "left " + join(names(x), "")
    End, Chain y => return "right " + join(names(y), "")
    Chain x, Chain y => return x.name + " then " + join(names(y), "")

fn steps_of(e: Sum) -> Int
  match e
    Plus p => return 1 + steps_of(p.left) + steps_of(p.right)
    Minus m => return 1 + steps_of(m.inner)
    Total t => return sum([1] + t.parts.map(x => steps_of(x)))
    _ => return 1

fn next_after(xs: List<Int>, start: Int) -> Int(α > start) | NoNext
  if start == 100
    return at(xs, 0)
  for x in xs
    if x > start
      return x
  return NoNext

fn next_twice(xs: List<Int>, start: Int) -> Int
  first = next_after(xs, start) as Int or return -1
  match next_after(xs, first)
    Int n => return n
    NoNext => return first

fn cut_name(text: String, most: Int) -> NoNext | String(len(α) <= most)
  if text == ""
    return NoNext
  return text

fn within(low: Int, x: Int(α > low) | NoNext) -> Int
  return x as Int or low

fn shifted(p: Point, by: Int) -> Point(α.x == p.x + by) | Still
  if by == 0
    return Still
  if by == 7
    return p
  return p with x: p.x + by

fn two_ways(n: Int, low: Int, high: Int) -> Int(α < low) | Int(α > high) | Still
  if n == 0
    return Still
  return n
