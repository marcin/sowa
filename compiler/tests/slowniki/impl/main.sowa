fn main(terminal: Terminal)
  text = terminal.read()
  counts = count(split(text, " "))
  for word in keys(counts)
    terminal.write(word + "=" + to_string(get(counts, word) as Int or 0) + "\n")
  terminal.write(to_json(counts) + "\n")
  terminal.write(join(kinds(), " ") + "\n")
  terminal.write(to_json(nested(12)) + "\n")
  terminal.write(to_json(shop(10)) + "\n")
  if contains(text, "błąd")
    terminal.write(bad(len(counts)) + "\n")

fn count(words: List<String>) -> Map<String, Int>
  var counts = empty_map()
  for word in words
    counts = put(counts, word, (get(counts, word) as Int or 0) + 1)
  return counts

fn order(step: Int) -> List<String>
  var m = put(put(put(empty_map(), "a", 1), "b", 2), "c", 3)
  if step == 1
    m = put(m, "a", 9)
  if step >= 2
    m = drop_key(m, "a")
    m = drop_key(m, "brak")
  if step == 3
    m = put(m, "a", 7)
  counts = m
  return keys(m).map(k => k + "=" + to_string(get(counts, k)))

fn same(a: Map<Int, Int>, b: Map<Int, Int>) -> Bool
  return a == b

fn steps(pairs: List<Pair>) -> Map<Int, Int>
  var m = empty_map()
  for p in pairs
    m = put(m, p.key, p.value)
  return m

fn reversed(m: Map<Int, Int>) -> Map<Int, Int>
  var out = empty_map()
  var i = len(m) - 1
  ks = keys(m)
  while i >= 0
    k = at(ks, i)
    out = put(out, k, get(m, k))
    i = i - 1
  return out

fn yes(b: Bool) -> String
  if b
    return "ok"
  return "nie"

fn kinds() -> List<String>
  texts = count(["ą", "ż", "", "dłuższy tekst niż szesnaście bajtów", "ą", "a", "b"])
  var numbers = empty_map()
  var i = 0 - 24
  while i < 25
    numbers = put(numbers, i * 1000003, i)
    i = i + 1
  bools = put(put(put(empty_map(), true, 1), false, 2), true, 3)
  dates = days(365)
  noon = moment("2026-12-31", "12:00:00")
  times = put(empty_map(), noon.time, "ok")
  var colors = empty_map()
  for c in [Red, Green, Blue, Red, Red]
    colors = put(colors, c, (get(colors, c) as Int or 2) + 1)
  sizes = [len(texts), len(numbers), len(bools)].map(n => to_string(n))
  last = yes(has_key(dates, noon.date))
  other = has_key(times, moment("2026-12-31", "12:00:01").time)
  return sizes + [yes(has_key(numbers, 1)), to_string(len(dates)), get(times, noon.time), to_string(get(colors, Red)), last, to_string(len(colors)), yes(other), yes(has_key(numbers, 0 - 1000003))]

fn moment(date: String, time: String) -> Moment
  return ("{\"date\":\"" + date + "\",\"time\":\"" + date + "T" + time + "\"}") as Moment

fn days(n: Int) -> Map<Date, Int>
  var out = empty_map()
  var month = 1
  for size in [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    var day = 1
    while day <= size && len(out) < n
      text = "2026-" + pad_left(to_string(month), 2, "0") + "-" + pad_left(to_string(day), 2, "0")
      out = put(out, moment(text, "00:00:00").date, len(out))
      day = day + 1
    month = month + 1
  return out

// Generator liczb: kolejne kroki zależą tylko od ziarna, więc nieudany przypadek da się powtórzyć.
fn random_steps(seed: Int, size: Int, count: Int) -> List<Step>
  var x = seed * 7919 + 17
  var out = []
  while len(out) < count
    x = (x * 69069 + 1) % 4294967296
    out = out + [Step(kind: x / 65536 % 4, key: x / 262144 % size, value: x / 1048576)]
  return out

fn agrees(seed: Int(α >= 0 && α < 1000000), size: Int(α >= 1 && α <= 60)) -> Bool
  var m = empty_map()
  var model = []
  var before = empty_map()
  var expected = []
  for step in random_steps(seed, size, 150)
    // Kopia sprzed co ósmego kroku nie może się zmienić razem ze słownikiem.
    if step.value % 8 == 0
      if keys(before).map(k => Pair(key: k, value: get(before, k))) != expected
        return false
      before = m
      expected = model
    if step.kind == 0
      m = drop_key(m, step.key)
      model = model.filter(p => p.key != step.key)
    else
      m = put(m, step.key, step.value)
      model = replaced(model, step)
    if len(m) != len(model) || has_key(m, step.key) != (step.kind != 0)
      return false
  if keys(m) != model.map(p => p.key) || values(m) != model.map(p => p.value)
    return false
  return m == reversed(m) && reversed(reversed(m)) == m && steps(model) == m

fn replaced(model: List<Pair>, step: Step) -> List<Pair>
  if len(model.filter(p => p.key == step.key)) == 0
    return model + [Pair(key: step.key, value: step.value)]
  return model.map(p => p with value: if_key(p, step))

fn if_key(p: Pair, step: Step) -> Int
  if p.key == step.key
    return step.value
  return p.value

fn shop(n: Int) -> Shop
  var shop = Shop(name: "sklep \"u Ali\"", stock: empty_map(), prices: empty_map())
  var i = 0
  while i < n
    name = "item-" + to_string(i)
    shop = shop with stock: put(shop.stock, name, i), prices: put(shop.prices, name, i * 1.5)
    i = i + 1
  return shop

fn json_back(x: Shop) -> Bool
  y = to_json(x) as Shop
  return y == x && keys(y.stock) == keys(x.stock) && to_json(y) == to_json(x)

fn nested_back(x: Nested) -> Bool
  y = to_json(x) as Nested
  return y == x && to_json(y) == to_json(x)

fn nested(n: Int) -> Nested
  var out = Nested(groups: empty_map(), maps: [], deep: empty_map())
  var i = 0
  while i < n
    var name = "odd"
    if i % 2 == 0
      name = "even"
    out = out with groups: put(out.groups, name, (get(out.groups, name) as List<Int> or []) + [i])
    out = out with maps: out.maps + [put(empty_map(), to_string(i), i % 2 == 0)]
    inner = get(out.deep, "a") as Map<String, Int> or empty_map()
    out = out with deep: put(out.deep, "a", put(inner, to_string(i), i))
    i = i + 1
  return out

fn copies(n: Int(α >= 0 && α < 50)) -> List<Int>
  var m = empty_map()
  var i = 0
  while i < n
    m = put(m, i, i)
    i = i + 1
  more = put(m, 0 - 1, 0)
  less = drop_key(m, 0)
  return [len(m), len(more), len(less), len(put(m, 0, 5))]

fn value(x: Value) -> String
  match x
    Int n => return "liczba " + to_string(n)
    String t => return "tekst " + t
    Labels m => return "słownik " + to_json(m)

fn words(n: Int) -> Map<Word, Count>
  var m = empty_map()
  var i = 0
  while i < n
    m = put(m, "w" + to_string(i), i)
    i = i + 1
  return m

fn group(xs: List<Int>) -> Map<Color, List<Int>>
  return group_by(xs, x => color(x))

fn color(x: Int) -> Color
  if x % 3 == 0
    return Red
  if x % 3 == 1 || x % 3 == 0 - 2
    return Green
  return Blue

fn money(m: Map<String, Money>) -> Money
  return sum(values(m))

fn total(m: Map<Int, Money>) -> Money
  return sum(values(m))

fn bad(n: Int) -> String
  if n == 0
    return to_json(get(count(["a"]), "b"))
  if n == 1
    return to_string(get(drop_key(group([1]), Green), Green))
  if n == 2
    return to_json(group([1]))
  if n == 3
    return to_string(len(refined(count([""]))))
  if n == 4
    return to_string(len(refined(put(count(["a", "b"]), "b", 0 - 1))))
  return to_json(deep(put(empty_map(), "x", put(empty_map(), "y", 0 - 1))))

fn refined(m: Map<Word, Count>) -> Map<Word, Count>
  return m

fn deep(m: Map<String, Map<String, Count>>) -> Map<String, Map<String, Count>>
  return m

fn shown() -> Map<String, Color>
  var m = empty_map()
  for c in [Red, Blue]
    m = put(m, "b \"c\"" + to_string(len(m)), c)
  return m
