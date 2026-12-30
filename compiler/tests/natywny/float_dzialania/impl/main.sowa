fn p(t: Terminal, x: Float)
  t.write(to_string(x) + "\n")

fn half(x: Float) -> Float
  return x / 2

type Stats
  low: Float
  high: Float

fn main(terminal: Terminal)
  a = 0.1 + 0.2
  p(terminal, a)
  p(terminal, a * 3)
  p(terminal, a - 0.3)
  p(terminal, 7.0 / 2)
  p(terminal, half(3))
  p(terminal, -a)
  p(terminal, to_float(5) / 2)
  p(terminal, round(2.5, 0))
  p(terminal, round(-2.5, 0))
  p(terminal, round(3.14159, 2))
  p(terminal, sqrt(2))
  p(terminal, sqrt(16.0))
  p(terminal, abs(-2.5))
  p(terminal, 3.0)
  p(terminal, 100000000000000000000.0)
  p(terminal, 0.000001 * 0.000001)
  p(terminal, parse_float("-12.5e0") as Float or -1.0)
  p(terminal, parse_float("2.25") as Float or -1.0)
  p(terminal, parse_float("x") as Float or -1.0)
  terminal.write(to_string(floor(2.9)) + " " + to_string(floor(-2.1)) + " " + to_string(floor(5)) + " " + to_string(abs(-4)) + "\n")
  terminal.write(to_string(a > 0.3) + to_string(a == 0.3) + to_string(a != 0.3) + to_string(a < 1) + to_string(a >= 0) + to_string(a <= 0) + "\n")
  s = Stats(low: 1, high: 2.5)
  p(terminal, s.low / 3)
  p(terminal, s.high + s.low)
  t = s with low: 7
  p(terminal, t.low / 2)
  var acc = 0.0
  for x in [1.5, 2.5, 3]
    acc = acc + x
  p(terminal, acc)
  p(terminal, sum([1.5, 2.25]))
  var i = 0.0
  while i < 1
    i = i + 0.1
  p(terminal, i)
  terminal.write(to_json([s, t]) + "\n")
