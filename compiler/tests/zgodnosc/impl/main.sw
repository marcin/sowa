fn main(terminal: Terminal, db: Db, clock: Clock, http: Http)
  input = trim(terminal.read())
  n = parse_int(input) as Int or 0
  terminal.write(texts(input, n) + "\n")
  terminal.write(join(nested(n).map(x => to_string(x)), ",") + "\n")
  terminal.write(to_json(walk(insert(insert(insert(Leaf, n), 1), 50))) + "\n")
  terminal.write(to_json(change(sample(), input)) + "\n")
  terminal.write(to_json(store("k", n, db)) + to_string(rollback(2, db)) + to_string(len(when(clock))) + "\n")
  match ask(input, http)
    Answer a => terminal.write(a.text + "\n")
    Fault => terminal.write("brak\n")
  if n > 100
    terminal.exit(3)
  terminal.write(to_string(ints(n, n - 5)) + "\n")
  terminal.write("koniec\n")

// Prywatna: zamówienie do wydruku.
fn sample() -> Order
  return Order(note: "", total: 12.50, code: "AB-1", items: [Item(name: "a", price: 12.5, count: 1, color: Green)])

fn ints(a: Int, b: Int) -> Int
  q = a / b
  return q * b + a % b - a + q + (b - b) * 2 + a - a + (a - a) + a / b - a / b + a * 0 + (a + b) - b - a + (a - q) * (b % 1) + a * (1 - 1) + a / b * 0 + a % 1 + (if_one(b) * a)

fn if_one(b: Int) -> Int
  if b == 1
    return 1
  return 0

fn money(a: Money, b: Money) -> Money
  return round(a / b, 2) + a * b - a - b - 0 * a - 24 - (0 - 0) + 3

fn compare(a: Money, b: Int) -> String
  if a > b
    return to_string(a) + ">" + to_string(b)
  else if a == b
    return to_string(a) + "=" + to_string(b)
  else
    return to_string(a) + "<" + to_string(b)

fn logic(a: Int, b: Int) -> Bool
  return (a < b || a > b) && (a == b) == false && (a != b || 1 / (a - b) == 0)

fn texts(name: String, n: Int) -> String
  same = name == name && contains(name, "l")
  start = name + "/" + to_string(n) + "/" + lower(name) + "/" + upper(name) + "/" + pad_left(name, 4, "0")
  return start + "/" + join(split("x y", " "), "-") + "/" + to_string(same)

fn nested(n: Int) -> List<Int>
  var out = []
  var i = 0
  while i < n
    var s = 0
    var j = 0
    while j <= i
      s = s + j
      j = j + 1
    out = out + [s]
    i = i + 1
  return out

fn shadows(n: Int) -> List<Int>
  var out = [n]
  for x in [1, 2]
    y = x + n
    if x == 1
      z = y
      out = out + [z]
    else
      z = y * 2
      out = out + [z]
  y = out
  var s = 0
  for x in y
    s = s + x
  return out + [s - 4]

fn captured(xs: List<Int>, k: Int) -> List<List<Int>>
  var add = k
  a = xs.map(x => x + add)
  add = add - 1
  b = xs.filter(x => x > add).map(x =>
    var y = x
    while y < add * 3
      y = y + 1
    return y + add - add
  )
  return [a, b.map(y => y - 1)]

fn twice(xs: List<Int>) -> List<Int>
  ys = xs + xs
  zs = ys + [9]
  return zs + ys.filter(y => false) + xs

fn colors(c: Color, n: Int) -> String
  match c, to_string(n)
    Red, "1" => return "red one"
    _, "1" => return "one"
    Blue, k => return "blue " + k
    _ => return "other"

fn parts(xs: List<String>) -> String
  match xs
    [] => return "empty"
    [a] => return a + "!"
    ["a", b] => return "a then " + b
    [a, b] =>
      glue = ":"
      return a + glue + b
    _ => return "many " + to_string(len(xs))

fn area(s: Shape) -> Int
  match s
    Dot => return 0
    Circle c => return 3 * c.radius * c.radius
    Box b => return b.size * b.size
    Many m =>
      var sum = 0
      for i in m.items
        sum = sum + i
      return sum

fn insert(t: Tree, x: Int) -> Tree
  match t
    Leaf => return Node(left: Leaf, value: x, right: Leaf)
    Node n =>
      if x < n.value
        return n with left: insert(n.left, x)
      return n with right: insert(n.right, x)

fn walk(t: Tree) -> List<Int>
  match t
    Leaf => return []
    Node n => return walk(n.left) + [n.value] + walk(n.right)

fn fault(n: Int) -> Small | Fault
  if n <= 0
    return TooSmall
  if n == 13
    return n
  return n as Small or return TooBig(limit: 9)

fn chain(n: Int) -> Int | Fault
  x = try fault(n)
  return x * 2

fn chain_all(xs: List<Int>) -> List<Int> | Fault
  var out = []
  for x in xs
    out = out + [try chain(x)]
  return out

fn fallback(text: String) -> Int
  return parse_int(text) as Int or -1

fn code(text: String) -> Code | Fault
  c = text as Code or return NoCode
  return c

fn make(items: List<Item>, note: String) -> Order | Fault
  some = items as List<Item>(len(α) > 0) or return NoCode
  return Order(code: "AB-7", items: some, total: sum(some.map(i => i.price * i.count)), note: note)

fn change(o: Order, note: String) -> Order(α.note == note && α.code == o.code)
  return o with note: note

fn sorted(items: List<Item>) -> List<String>
  return sort_by(items, i => i.price).map(i => i.name)

fn unique(xs: List<Int>) -> List<Int>
  return distinct(xs)

fn pick(xs: List<Int>, i: Int) -> Int
  return at(xs, i)

fn grid(w: Int, h: Int) -> List<List<Int>>
  return nested_range(h).map(y => nested_range(w).map(x => y * 10 + x))

fn nested_range(n: Int) -> List<Int>
  var out = []
  while len(out) < n
    out = out + [len(out)]
  return out

fn json(o: Answer) -> String
  return to_json(o)

fn parse(text: String) -> Answer | Fault
  return text as Answer or return NoCode

fn page(name: String, xs: List<Int>) -> Html
  rows = xs.map(x => html"<li>{x}</li>")
  return html"<h1 title={name}>{name}</h1><ul>{rows}</ul>"

fn only_positive(n: Int(α > 0)) -> Int(α > 1)
  return n + 1

fn wrong_result(n: Int) -> Int(α > 10)
  return n

fn even(n: Int) -> Bool
  if n == 0
    return true
  return odd(n - 1)

fn odd(n: Int) -> Bool
  if n == 0
    return false
  return even(n - 1)

fn store(k: String, v: Int, db: Db) -> List<Int>
  db.save("t", key: k, value: v)
  db.save("t", key: k + "2", value: v + 1)
  return db.all<Int>("t")

fn rollback(d: Int, db: Db) -> Int
  db.save("t", key: "a", value: 1)
  match db.transaction(tx =>
    tx.save("t", key: "a", value: 2)
    part = 10 / d
    return part
  )
    Int n => return n
    DbError => return db.get<Int>("t", key: "a") as Int or 0

fn when(clock: Clock) -> String
  d = clock.today()
  return to_string(d) + " " + to_string(d.year)

fn ask(path: String, http: Http) -> Answer | Fault
  match http.post(path, "x")
    HttpResponse r =>
      if r.status != 200
        return TooBig(limit: r.status)
      return r.body as Answer or return NoCode
    HttpError => return NoCode

// Kolejność liczenia i ponowne użycie zmiennych, które kod mógłby przenieść zamiast skopiować.
fn order_of(xs: List<Int>) -> List<Int>
  var out = xs
  out = out + [len(out)] + [len(out)]
  copy = out
  out = out + copy + [len(out)]
  f = out.map(x => x + len(out))
  return [len(f), len(copy)] + f + copy.reverse()

fn early(xs: List<Int>, stop: Int) -> String
  var seen = ""
  for x in xs
    for y in xs
      if x * y == stop
        return seen + "=" + to_string(x) + "," + to_string(y)
      seen = seen + to_string(x * y) + ";"
  return seen

fn lambda_exit(xs: List<Int>) -> List<Int> | Fault
  ys = xs.map(x =>
    if x > 5
      return 0
    return x
  )
  small = ys.filter(y => y > 0) as List<Small> or return NoCode
  return small.map(s => s + 1)

fn swap(o: Order) -> List<Order>
  first = o with note: o.note + "1"
  second = first with note: first.note + "2", total: first.total + 1
  return [second, first, o]

fn ratio(x: Ratio) -> Int
  return 10 / x

fn span(lo: Int, hi: Int(α > lo), mid: Int(α >= lo && α <= hi)) -> Int(α > 0)
  return hi - lo + 0 * mid

fn after(cells: List<String>, start: Int(α >= 0)) -> Int(α > start)
  return start + 1

// Indeks z wyniku o warunku zależnym od parametru.
fn walk_cells(text: String) -> List<String>
  cells = chars(text)
  var out = []
  var i = 0
  while i < len(cells)
    out = out + [at(cells, i)]
    i = after(cells, i)
  return out

// Zmienna w lambdzie nie rusza tej na zewnątrz, z której wzięła wartość.
fn outside(xs: List<Int>) -> String
  var last = "a"
  last = last + ""
  ys = xs.map(x =>
    var own = last
    own = own + "b"
    return x + len(own) - 1
  )
  return last + to_string(len(ys) * 2)

fn depth(n: Int(α >= 0)) -> Int
  if n == 0
    return 0
  return 1 + depth(n - 1)

// Pole wariantu i rekordu odczytane przez wiązanie z match.
fn payload(answers: List<Answer>) -> Int
  var sum = 0
  for answer in answers
    match found(answer)
      Answer a => sum = sum + a.id
      Circle c => sum = sum + c.radius
      _ => sum = 0
    match shape(answer.id)
      Circle c => sum = sum + c.radius
      _ => sum = 0
  return sum

fn found(answer: Answer) -> Answer | Shape
  if answer.id > 2
    return answer
  return Circle(radius: 1)

fn shape(n: Int) -> Shape
  return Circle(radius: n - 2)

// Długi match z napisu na napis: po rustc to tablica. Wynik ustala kolejność gałęzi.
fn numeral(word: String) -> String | Fault
  match word
    "powtórka" => return to_string(len(word))
    "powtórka" => return "druga"
    "zero" => return "0"
    "jeden" => return "1"
    "dwa" => return "2"
    "trzy" => return "3"
    "cztery" => return "4"
    "pięć" => return "5"
    "sto" => return to_string(10 * 10)
    "sześć" => return "6"
    "siedem" => return "7"
    "osiem" => return "8"
    "dziewięć" => return "9"
    "dziesięć" => return "10"
    "jedenaście" => return "11"
    "dwanaście" => return "12"
    "trzynaście" => return "13"
    "czternaście" => return "14"
    "piętnaście" => return "15"
    "szesnaście" => return "16"
    "cudzysłów \" i {x}" => return "\\ {y}"
    _ => return TooSmall
    "zero" => return "za późno"

// Porównanie rekordów i list wprost w warunku.
fn same_item(a: Item, b: Item) -> String
  if a == b && [a] == [b]
    return "te same"
  return "różne"

// Pusta lista jako argument, który funkcja tylko czyta.
fn glue(name: String) -> String
  first = trim(name)
  second = name + ""
  return count_words(first, []) + "," + count_words(second, ["x", "y"])

fn count_words(name: String, words: List<String>) -> String
  return name + ":" + to_string(len(words))

// Pole rekordu czytane i zaraz potem oddane dalej w tym samym wyrażeniu.
fn reuse(item: Item, order: Order) -> List<String>
  a = item with count: 1
  b = item with count: 2
  c = order with note: "c"
  d = item with count: 4
  e = item with count: 5
  word = "y"
  return [
    a.name + mark(a.name, ""),
    count_words(word, at([[b.name]], 0)),
    at(c.items, last_index(c.items)).name,
    yes(d.name == mark(d.name, "")),
    yes(contains(e.name, mark(e.name, "")))
  ]

fn mark(text: String, sep: String) -> String
  if sep == ""
    return text
  return text + sep + text

fn last_index(items: List<Item>) -> Int
  var rest = items
  rest = rest + items.filter(i => i.count > 100)
  return len(rest) - 1

fn yes(ok: Bool) -> String
  if ok
    return "tak"
  return "nie"

fn half(n: Int) -> Int | Fault
  if n < 1
    return TooSmall
  return n / 2

// Oba parametry są złe, więc komunikat dotyczy pierwszego.
fn gap(n: Int) -> Int | Fault
  return width(n, try half(n))

fn width(low: Small, high: Big) -> Int
  return high - low

// Zły licznik i brak pierwszego słowa: najpierw powstają obie wartości, więc komunikat dotyczy słowa.
fn tune(item: Item, words: List<String>) -> Item
  if item.color == Blue
    return item with count: len(words) - 1, name: at(words, 0)
  return Item(name: "c", price: 1, count: 1, color: Red) with count: len(words) - 1, name: at(words, 0)

type Level
  count: Int
  below: Int

type Closed
  count: Int
  times: Int

// Typ elementów levels i closed widać dopiero z późniejszych przypisań.
fn nesting(text: String) -> List<Int>
  var out = []
  var levels = []
  var closed = []
  var top = -1
  for c in chars(text)
    if c == ")"
      level = at(levels, top)
      top = level.below
      closed = closed.filter(x => x.count != level.count) + [Closed(count: level.count, times: 1)]
      out = out + [level.count]
    if c == "("
      var next = Level(count: 1, below: top)
      if top >= 0
        next = at(levels, top) with below: top
        next = next with count: next.count + 1
      top = len(levels)
      levels = levels + [next]
  return out + closed.filter(x => x.times > 1).map(x => x.count)

type Journal
  lines: List<String>
  text: String
  sizes: List<Int(α >= 1)>
  total: Int

// Zapis nie jest dalej czytany, więc jego listy i tekst rosną w miejscu.
fn write_line(journal: Journal, line: String) -> Journal
  return journal with lines: journal.lines + [line], text: journal.text + line, sizes: journal.sizes + [len(line)], total: journal.total + len(line)

// Dalej czytany zapis zostaje bez zmian, a pole czytane dwa razy ma w obu miejscach tę samą wartość.
fn journal(words: List<String>) -> String
  var full = Journal(lines: [], text: "", sizes: [], total: 0)
  for word in words
    full = write_line(full, word)
  longer = full with lines: full.lines + ["koniec"], text: full.text + "."
  twice = longer with lines: longer.lines + longer.lines, text: join(longer.lines, "-") + longer.text
  var last = twice
  last = last with sizes: last.sizes + [len(last.sizes) - 1]
  return join(full.lines + [full.text] + twice.lines + [twice.text, to_string(len(last.sizes)), to_string(last.total)], " ")

// sort_by na liście używanej dalej i na świeżej, z kluczem Int, String i Money oraz z równymi kluczami.
fn ranked(items: List<Item>) -> List<String>
  counted = sort_by(items, i => i.count)
  named = sort_by(items, i => i.name)
  priced = sort_by(counted.reverse(), i => i.price)
  return [initials(items), initials(counted), initials(named), initials(sort_by(items, i => i.price)), initials(sort_by(priced, i => 0 - i.price))]

fn initials(items: List<Item>) -> String
  return join(items.map(i => i.name), "")

// Klucz to cały napis albo jego znak; znaku może nie być, wtedy błąd dotyczy pierwszego takiego słowa.
fn arranged(words: List<String>, letter: Int) -> List<String>
  return sort_by(words, w => w) + words + sort_by(words, w => at(chars(w), letter))

fn by_rest(xs: List<Int>) -> List<Int>
  return sort_by(xs, x => x).reverse() + xs + sort_by(xs, x => x % 3)

// Wartości Bool nie da się uporządkować.
fn compared(xs: List<Int>) -> List<Int>
  return sort_by(xs, x => x > 2)

fn clip(text: String, limit: Int(α >= 0)) -> String(len(α) <= limit && len(α) <= len(text))
  if text == "dwa razy"
    return text + text
  var out = ""
  for c in chars(text)
    if len(out) < limit
      out = out + c
  return out

fn longer(text: String, than: String(len(α) <= len(text))) -> String(len(α) > len(than))
  return text

fn upto(item: Item, n: Int) -> Item(α.count <= item.count / n)
  return item

// Drugi przykład przepełnia liczbę w samym warunku.
fn tight(n: Int) -> Int(α > n && α * 2000 > n)
  return n + 1

fn relay(text: String, n: Int) -> String
  cut = clip(text, n)
  return cut + ":" + to_string(len(longer(text, cut)))

// Warunek wyniku czyta parametry, których funkcja nie zmienia.
fn shorter(text: String) -> String(len(α) <= len(text))
  if text == ""
    return "a"
  return at(chars(text), 0)

fn chosen(item: Item, words: List<String>) -> String(len(α) <= item.count && contains(words, α))
  if len(words) > 5
    return at(words, 5)
  return item.name
