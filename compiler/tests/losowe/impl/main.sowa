fn main(terminal: Terminal, db: Db)
  n = parse_int(at(terminal.args(), 0)) as Int or 0
  terminal.write(join(churn(n, [n, 2, 3]), "\n") + "\n")
  terminal.write(stored(n, db) + "\n")
  terminal.write(to_json(bad(n)) + "\n")

fn computed(n: Int) -> List<Bool>
  xs = [n, n + 1]
  var out = [xs.map(x => x + 1) == [n + 1, n + 2]]
  if [n] == [n + 1]
    return []
  out = out + [n * 2, 1].map(x => [x] == [n])
  if Row(id: n, w: 1, price: 2, m: empty_map()) == Row(id: n, w: 1.0, price: 2.0, m: empty_map())
    return at([out], 0) + [true]
  return out

fn from_literal(n: Int) -> Int
  ys = [n, n]
  return pick(ys, at([[5, 6], [7, 8]], n), n * 0)

fn pick(ys: List<Int>, xs: List<Int>, i: Int) -> Int
  return at(xs, i) + len(ys) - 2

fn converted(n: Int) -> List<Float>
  ys = [0.5]
  return added(ys, [], [n + 1], n + 0.5)

fn added(ys: List<Float>, ns: List<Int>, xs: List<Float>, x: Float) -> List<Float>
  return [at(xs, 0), x, to_float(len(ns))] + ys

fn last_field(k: String) -> List<Row>
  var a = Row(id: 1, w: 0.5, price: 3, m: put(empty_map(), k, 1.5))
  a = a with m: put(a.m, k, (get(a.m, k) as Float or 0) * 2)
  b = Row(id: 2, w: 0.5, price: 3, m: empty_map())
  return [b, b with m: put(a.m, "b", to_float(len(a.m)))]

fn churn(p: Int, t: List<Int>) -> List<String>
  var m = empty_map() as Map<String, Float>
  var m2 = m
  var r = Row(id: p, w: 0.5, price: 3, m: put(m, "a", to_float(p)))
  var r2 = r
  var rows = [r]
  var n = empty_map() as Map<String, Map<String, Money>>
  var f = 0.1
  for x in t
    k = to_string(x)
    m = put(m, k, f + x)
    if x % 3 == 0
      m2 = m
      m = drop_key(m, to_string(x - 1))
    r = r with m: put(r.m, k, (get(r.m, "a") as Float or 1.5) * 2), id: len(r.m)
    if x % 4 == 1
      r2 = r
      rows = rows + [r2 with m: drop_key(r.m, k)]
    r2 = r with m: put(r2.m, k + "'", sum(values(m)) / 7.0)
    n = put(n, to_string(x % 2), put(get(n, to_string(x % 2)) as Map<String, Money> or empty_map(), k, to_money(f, 2)))
    m2 = put(m2, "z", to_float(len(m)))
    rows = rows.map(z => z with m: put(z.m, k, z.w), w: z.w / 3)
    f = f * 1.5 + 1 / (x * x + 1)
  g = group_by(rows, z => len(z.m) % 2 == 0)
  return [to_json(m), to_json(m2), to_json(r), to_json(r2), to_json(rows), to_json(n), to_json(values(g)), to_string(f), to_string(m == m2)]

fn stored(n: Int, db: Db) -> String
  x = deep(n)
  db.save("deep", key: "a", value: x)
  db.save("deep", key: "b", value: x with p: 1, nested: drop_key(x.nested, "0"))
  y = db.get<Deep>("deep", key: "a") as Deep or bad(0)
  return to_string(x == y) + to_json(db.all<Deep>("deep")) + to_string(len(keys(y.nested)))

fn deep(n: Int) -> Deep
  var rows = [] as List<Row>
  var nested = empty_map() as Map<String, Map<String, Money>>
  for x in [0, 1, 2]
    if x < abs(n)
      rows = rows + [Row(id: x, w: x / 4.0, price: x, m: put(empty_map(), "żółw \"" + to_string(x) + "\"", 1 / (x + 1.0)))]
      nested = put(nested, to_string(x), put(empty_map(), "\n", to_money(x, 2)))
  return Deep(rows: rows, nested: nested, shapes: [Dot, Circle(r: n), Tagged(name: "ą", m: put(empty_map(), "", n))], p: 0.5)

fn edges(a: Int, x: Float) -> List<String>
  return [to_string(a < x), to_string(x == a), to_string(a <= x && not (a > x)), to_string(a - x), to_string(a + x)]

fn bad(n: Int) -> Deep
  x = deep(2)
  match to_string(n)
    "0" => return x with p: 1.5
    "1" => return x with nested: put(x.nested, "a", put(empty_map(), "b", to_money(1 / 0.0, 2)))
    "2" => return x with p: at(x.rows, 7).w
    "3" => return x with p: digest(x, empty_map(), put(put(put(empty_map(), "a", 1), "b", 2), "c", 3), to_bytes(""))
    "4" => return x with rows: [at(x.rows, 0) with id: at(bytes([1, 256]), 0)]
    _ => return x with p: sqrt(0 - n)

fn digest(x: Deep, c: Map<Color, Prob>, s: Small, b: Bytes) -> Int
  var h = len(to_json(x)) + len(b)
  for k in keys(c)
    h = h * 31 % 1000003 + len(to_string(get(c, k) as Prob or 0))
  for k in keys(s)
    h = (h * 31 + len(k) + abs(get(s, k) as Int or 0)) % 1000003
  return h
