fn first_long(t: Terminal) -> String
  var seen = []
  for l in t.lines()
    if len(l) > 15
      return "długi: " + l + " po " + to_string(len(seen))
    seen = seen + [l]
  return "nie ma: " + join(seen, "+")

fn main(terminal: Terminal)
  terminal.write(first_long(terminal) + "\n")
  terminal.write(first_long(terminal) + "\n")
