fn num(s: String) -> Int | NotANumber
  return parse_int(s)

fn three(a: String, b: Int, c: List<String>) -> String
  return a + to_string(b) + to_json(c)

fn go(s: String) -> String | NotANumber
  keep = s + " — tekst dłuższy niż piętnaście"
  var xs = [keep, keep]
  r = three(keep + "?", try num(s), xs + [keep])
  xs = xs + [try to_string_num(s)]
  return r + join(xs, ";")

fn to_string_num(s: String) -> String | NotANumber
  n = try num(s)
  if n > 10
    return NotANumber
  return to_string(n)

fn main(terminal: Terminal)
  for s in ["5", "x", "50", "7"]
    match go(s)
      String r => terminal.write(r + "\n")
      NotANumber => terminal.write("nie: " + s + "\n")
