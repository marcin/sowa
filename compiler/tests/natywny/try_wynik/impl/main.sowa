type Fail = NotANumber | NoValue

fn num(s: String) -> Int | NotANumber
  return parse_int(s)

fn add(a: String, b: String) -> Int | NotANumber
  x = try num(a)
  y = try num(b)
  return x + y

fn all(xs: List<String>) -> List<Int> | NotANumber
  var out = []
  for x in xs
    out = out + [try num(x)]
  return out

fn date(s: String) -> String | NotADate
  d = try parse_date(s)
  return to_string(d.year + 1)

fn twice(s: String) -> Int | NotANumber
  return try add(s, try_str(s))

fn try_str(s: String) -> String
  return s + "0"

fn show(x: Int | NotANumber) -> String
  match x
    Int n => return to_string(n)
    NotANumber => return "NaN"

fn pos(n: Int) -> Int | HttpError
  if n > 0
    return n
  return HttpError

fn use_pos(n: Int) -> String | HttpError
  a = try pos(n)
  b = try pos(a - 1)
  return to_string(a + b)

fn main(terminal: Terminal)
  terminal.write(show(add("1", "2")) + " " + show(add("x", "2")) + " " + show(add("2", "długi tekst który nie jest liczbą")) + "\n")
  terminal.write(to_json(all(["1", "2", "3"])) + to_json(all(["1", "a", "3"])) + "\n")
  terminal.write(to_json(date("2000-01-01")) + to_json(date("x")) + "\n")
  terminal.write(show(twice("4")) + show(twice("")) + "\n")
  terminal.write(to_json(use_pos(5)) + to_json(use_pos(1)) + to_json(use_pos(0)) + "\n")
