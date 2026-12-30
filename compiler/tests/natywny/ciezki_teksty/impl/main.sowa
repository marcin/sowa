fn step(i: Int) -> Int
  var s = ""
  var k = 0
  while k < 40
    s = s + "kawałek-" + to_string(i + k) + ";"
    k = k + 1
  parts = split(s, ";")
  up = parts.map(p => upper(p) + "|" + trim("  " + p + "  "))
  return len(join(up, ",")) + len(remove(s, "-"))

fn main(terminal: Terminal)
  var total = 0
  var i = 0
  while i < 85426
    total = (total + step(i)) % 1000000007
    i = i + 1
  terminal.write(to_string(total) + "\n")
