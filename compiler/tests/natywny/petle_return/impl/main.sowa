fn find(xs: List<Int>, t: Int) -> Int
  var i = 0
  for x in xs
    if x == t
      return i
    i = i + 1
  return -1

fn find2(g: List<List<String>>, t: String) -> String
  var r = 0
  for row in g
    var c = 0
    for cell in row
      if cell == t
        return "w " + to_string(r) + "," + to_string(c) + " " + cell
      c = c + 1
    r = r + 1
  return "brak " + t

fn collatz(n: Int) -> Int
  var x = n
  var k = 0
  while x != 1
    if x % 2 == 0
      x = x / 2
    else
      x = 3 * x + 1
    k = k + 1
    if k > 1000
      return -1
  return k

fn deep(n: Int) -> String
  var i = 0
  while i < 10
    if i == n
      var j = 0
      while true
        if j > i
          if j > 3
            return "A" + to_string(j)
          else
            return "B" + to_string(j)
        j = j + 1
    i = i + 1
  return "C"

fn both(x: Int) -> Int
  if x > 0
    return 1
  else
    return 2

fn chain(x: Int) -> String
  if x == 0
    return "zero"
  else if x == 1
    return "jeden"
  else if x < 0
    y = -x
    return "minus " + to_string(y)
  else
    return "dużo"

fn mixed(t: Terminal, x: Int) -> Int
  var a = x * 2
  if a > 4
    t.write("duże\n")
    return a
  else
    a = a + 1
  t.write("małe\n")
  return a

fn blocks(x: Int) -> Float
  y = x * 2
  if y > 2
    return to_float(y) / 4
  return 0.5

fn flag(x: Int) -> Bool
  s = "t" + to_string(x)
  if len(s) > 2
    return true
  return s == "t1"

fn early(t: Terminal, x: Int)
  if x > 1
    return
  t.write("x=" + to_string(x) + "\n")

fn last_stmt(t: Terminal, x: Int)
  match x == 1
    b => t.write(to_string(b) + "\n")

fn main(terminal: Terminal)
  xs = [4, 8, 15, 16, 23, 42]
  terminal.write(to_string(find(xs, 15)) + to_string(find(xs, 5)) + "\n")
  g = [["a", "b"], [], ["c", "długa komórka numer jeden"]]
  terminal.write(find2(g, "c") + " " + find2(g, "długa komórka numer jeden") + " " + find2(g, "z") + "\n")
  terminal.write(to_string(collatz(27)) + " " + to_string(collatz(1)) + " " + to_string(collatz(97)) + "\n")
  terminal.write(deep(0) + deep(5) + deep(20) + "\n")
  terminal.write(to_string(both(1) + both(-1)) + chain(0) + chain(1) + chain(-5) + chain(7) + "\n")
  terminal.write(to_string(mixed(terminal, 1)) + "\n")
  terminal.write(to_string(mixed(terminal, 5)) + "\n")
  terminal.write(to_string(blocks(1)) + " " + to_string(blocks(7)) + "\n")
  terminal.write(to_string(flag(1)) + to_string(flag(2)) + to_string(flag(100)) + "\n")
  early(terminal, 0)
  early(terminal, 2)
  last_stmt(terminal, 1)
  var n = 0
  var seen = []
  while n < 100
    n = n + 1
    if n % 10 != 0
      seen = seen + [n]
    if n == 25
      terminal.write(to_json(seen) + "\n")
      return
  terminal.write("nie tu\n")
