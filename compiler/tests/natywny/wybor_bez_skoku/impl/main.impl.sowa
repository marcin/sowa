fn abs_value(n: Int) -> Int
  var x = n
  if x < 0
    x = 0 - x
  return x

fn larger(a: Int, b: Int) -> Int
  var m = a
  if b > m
    m = b
  return m

fn between(n: Int, low: Int, high: Int) -> Int
  var x = n
  if x < low
    x = low
  else if x > high
    x = high
  return x

fn steps(n: Int) -> Int
  var x = n
  var k = 0
  while x != 1
    if x % 2 == 0
      x = x / 2
    else
      x = 3 * x + 1
    k = k + 1
  return k

// Obie zmienne zmieniają się naraz, a warunek czyta obie.
fn order(a: Int, b: Int) -> String
  var x = a
  var y = b
  if x > y
    t = x
    x = y
    y = t
  return to_string(x) + ".." + to_string(y)

fn next(n: Int, up: Bool) -> Int
  var x = n
  if up
    x = x + 1
  else
    x = x * 2 - 1
  return x

fn main(terminal: Terminal)

  top = 9007199254740991
  for n in [0, 1, -1, 7, -7, top, 0 - top]
    terminal.write(to_string(abs_value(n)) + " " + to_string(larger(n, 3)) + " " + to_string(larger(3, n)) + " " + to_string(between(n, -2, 5)) + " " + order(n, 1) + "\n")
  for n in [1, 2, 3, 27, 97, 871]
    terminal.write(to_string(steps(n)) + "\n")
  // Druga gałąź wyszłaby poza zakres, ale nikt jej nie wybrał.
  terminal.write(to_string(next(top - 1, true)) + " " + to_string(next(5, false)) + "\n")
