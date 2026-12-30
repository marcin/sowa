type P
  n: String
  s: Int

fn apply(xs: List<Int>, k: Int) -> List<Int>
  return xs.map(x => x * k)

fn main(terminal: Terminal)
  xs = [1, 2, 3, 4, 5]
  k = 10
  pre = "prefiks dłuższy niż piętnaście: "
  limit = 2.5
  terminal.write(to_json(xs.map(x => x + k)) + "\n")
  terminal.write(to_json(xs.map(x => pre + to_string(x))) + "\n")
  terminal.write(to_json(xs.filter(x => to_float(x) > limit)) + "\n")
  terminal.write(to_json(apply(xs, 3)) + "\n")
  terminal.write(to_json(xs.map(x => xs.map(y => x * y + k))) + "\n")
  terminal.write(to_json(xs.map(x => sum(xs.filter(y => y < x).map(z => z * x + len(pre))))) + "\n")
  terminal.write(to_json(xs.map(x =>
    y = x * 2
    if y > 4
      return pre + to_string(y)
    return "mało"
  )) + "\n")
  terminal.write(to_json(xs.filter(x =>
    var t = 0
    var i = 0
    while i < x
      i = i + 1
      t = t + i
    return t % 2 == 1
  )) + "\n")
  ps = [P(n: "b", s: 2), P(n: "a", s: 2), P(n: "c", s: 1)]
  w = 100
  terminal.write(to_json(sort_by(ps, p => p.s * w + len(pre))) + "\n")
  terminal.write(to_json(sort_by(sort_by(ps, p => p.n), p => p.s)) + "\n")
  terminal.write(to_json(sort_by(ps, p => pre + p.n)) + "\n")
  terminal.write(to_json(group_by(ps, p => pre + to_string(p.s))) + "\n")
  terminal.write(to_json(ps.map(p => p with s: p.s + k, n: p.n + pre)) + "\n")
  terminal.write(to_json(ps.map(p => p.n)) + to_json(ps) + "\n")
  var total = 0
  for x in xs
    k2 = x * total
    ys = xs.map(y => y + k2 + total)
    total = total + sum(ys) % 100
  terminal.write(to_string(total) + "\n")
  var acc = [1]
  acc = acc.map(x => x + sum(acc))
  acc = acc + acc.map(x => x + len(acc))
  terminal.write(to_json(acc) + "\n")
  terminal.write(to_json([P(n: "z", s: 1)].map(p => P(n: p.n + p.n, s: p.s + total))) + "\n")
  none = []
  terminal.write(to_json(none.map(x => x + k)) + to_json(none.filter(x => x > k)) + "\n")
  terminal.write(to_json(xs.map(x => [pre, to_string(x)]).filter(p => at(p, 1) != "3").map(p => join(p, "")).reverse()) + "\n")
