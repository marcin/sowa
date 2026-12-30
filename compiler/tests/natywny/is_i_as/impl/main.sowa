type Small = Int(α < 10)
type Shape = Dot | Circle(r: Int)
type P
  x: Int

fn kind(v: Int | String | P | Shape | List<Int> | Bool) -> String
  var out = ""
  if v is Int
    out = out + "int "
  if v is Small
    out = out + "small "
  if v is String
    out = out + "str "
  if v is P
    out = out + "p "
  if v is Shape
    out = out + "shape "
  if v is Circle
    out = out + "circle "
  if v is Dot
    out = out + "dot "
  if v is List<Int>
    out = out + "lista "
  if v is not Bool
    out = out + "niebool"
  return out

fn or_value(v: Int | String) -> Int
  n = v as Int or -1
  return n

fn or_return(v: Int | String) -> String
  n = v as Int or return "nie int"
  return "int " + to_string(n)

fn or_bare(t: Terminal, v: Int | String)
  n = v as Int or return
  t.write("bare " + to_string(n) + "\n")

fn or_block(t: Terminal, v: Int | String) -> String
  n = v as Int or
    s = v as String
    t.write("blok " + s + "\n")
    return s + "?"
  return to_string(n * 2)

fn or_float(v: Int | Float | String) -> Float
  return v as Float or 0

fn main(terminal: Terminal)
  for v in [3, 30, "s", P(x: 1), Dot, Circle(r: 2), [1], true, []]
    terminal.write(kind(v) + "\n")
  for v in [5, "pięć i jeszcze trochę tekstu"]
    terminal.write(to_string(or_value(v)) + " " + or_return(v) + " " + or_block(terminal, v) + "\n")
    or_bare(terminal, v)
  terminal.write(to_string(or_float(2)) + " " + to_string(or_float(2.5)) + " " + to_string(or_float("x")) + "\n")
  xs = ["1", "x", "22"]
  var total = 0
  for s in xs
    n = parse_int(s) as Int or
      terminal.write("zła: " + s + "\n")
      return
    total = total + n
  terminal.write(to_string(total) + "\n")
