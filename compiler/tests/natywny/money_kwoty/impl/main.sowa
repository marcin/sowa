type Line
  net: Money
  qty: Int

fn p(t: Terminal, x: Money)
  t.write(to_string(x) + "\n")

fn vat(net: Money) -> Money
  return net * 0.23

fn total(lines: List<Line>) -> Money
  var s = 0
  for l in lines
    s = s + l.net * l.qty
  return s

fn main(terminal: Terminal)
  p(terminal, vat(100))
  p(terminal, vat(0.01))
  p(terminal, round(vat(123.45), 2))
  p(terminal, total([Line(net: 12.50, qty: 3), Line(net: 0.10, qty: 3), Line(net: 0.2, qty: 1)]))
  p(terminal, to_money(2.0 / 3, 2))
  p(terminal, to_money(5, 2))
  a = to_money(10, 2)
  p(terminal, a / 3)
  p(terminal, round(a / 3, 2))
  p(terminal, -a)
  p(terminal, abs(0 - a))
  p(terminal, parse_money("1234.50") as Money or to_money(0, 2))
  p(terminal, parse_money("-0.05") as Money or to_money(0, 2))
  p(terminal, parse_money("abc") as Money or to_money(-1, 2))
  p(terminal, sum([to_money(1, 2), to_money(2, 2)]))
  p(terminal, round(a * 1.005, 2))
  p(terminal, round(-a * 1.0005, 2))
  terminal.write(to_string(a > 9.99) + to_string(a == 10) + to_string(a != 10.00) + to_string(a < 10) + to_string(a <= 10.0) + "\n")
  terminal.write(to_string(floor(a / 3)) + " " + to_string(to_float(a) / 4) + "\n")
  terminal.write(to_json([Line(net: 12.50, qty: 1), Line(net: 0.001, qty: 2)]) + "\n")
  var big = to_money(1000000000, 2)
  for i in [1, 2, 3, 4, 5]
    big = big * i
  p(terminal, big)
  p(terminal, big + 0.0000001)
