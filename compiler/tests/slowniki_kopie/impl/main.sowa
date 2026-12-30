fn main(terminal: Terminal)
  for x in with_fields() + with_inner() + with_loop(3) + with_calls() + lists(7) + inner(7) + fields() + mixed()
    terminal.write(x + "\n")

// Pola rekordu: with, put, drop_key i dalsze odczyty tego samego pola.
fn start() -> State
  return State(counts: put(put(empty_map(), "a", 1), "b", 2), names: ["p", "q"], total: 5, note: "n")

fn loose() -> Loose
  return Loose(counts: put(empty_map(), "m", 1), extra: [1, 2], inner: start())

fn show_state(s: State) -> String
  return to_json(s)

fn bump(m: Map<String, Int>, k: String) -> Map<String, Int>
  return put(m, k, (get(m, k) as Int or 0) + 1)

fn grow(xs: List<String>, x: String) -> List<String>
  return xs + [x]

fn same_names(a: List<String>, b: List<String>) -> Bool
  return a == b

fn as_int(b: Bool) -> Int
  if b
    return 1
  return 0

fn size(s: State) -> Int
  return len(s.names) * 100 + len(s.counts) * 10 + s.total

fn with_fields() -> List<String>
  var s = start()
  copy = s
  s = s with counts: bump(s.counts, "a"), names: grow(s.names, "r")
  var out = [show_state(s), show_state(copy)]
  s = s with counts: put(s.counts, "a", (get(s.counts, "a") as Int or 0) + 10), total: len(s.counts) + s.total
  out = out + [show_state(s)]
  s = s with total: len(s.names) + len(grow(s.names, "z")), names: grow(s.names, "y")
  out = out + [show_state(s)]
  s = s with names: s.names.filter(x => x != "p"), total: len(s.names.filter(x => len(s.names) > 1 && x == "q"))
  out = out + [show_state(s)]
  // To samo pole po obu stronach porównania i jako dwa argumenty.
  s = s with total: as_int(s.names == grow(s.names, "k")), names: ["k"]
  out = out + [show_state(s)]
  s = s with total: as_int(same_names(s.names, grow(s.names, "k"))), names: s.names + s.names
  out = out + [show_state(s)]
  s = s with total: as_int(s == (s with names: grow(s.names, "u"))), names: grow(s.names, "v")
  return out + [show_state(s), show_state(copy)]

fn with_inner() -> List<String>
  var x = loose()
  copy = x
  x = x with counts: put(x.counts, "n", 2.5), extra: 7
  var out = [to_json(x), to_json(copy)]
  x = x with inner: (x.inner with counts: bump(x.inner.counts, "zz")), counts: drop_key(x.counts, "m")
  out = out + [to_json(x)]
  x = x with inner: (x.inner with names: x.inner.names + ["w"], total: size(x.inner)), extra: [len(x.inner.names)]
  out = out + [to_json(x)]
  x = x with extra: get(x.inner.counts, "zz") as Int or 0, counts: put(x.counts, to_string(len(x.counts)), 1)
  x = x with counts: put(x.counts, at(keys(drop_key(x.counts, "1")), 0), 9), extra: len(x.counts)
  return out + [to_json(x), to_json(copy)]

fn with_loop(n: Int) -> List<String>
  var s = start()
  var log = []
  var i = 0
  while i < n
    // W pętli z odczytem po zmianie i z odczytem przed zmianą.
    old = s
    s = s with counts: put(s.counts, to_string(i), i), names: s.names + [to_string(len(s.counts))]
    if i == 1
      s = s with names: old.names, total: size(old)
    if len(s.names) > 2 && len(grow(s.names, "x")) > 3
      s = s with note: s.note + "!", counts: drop_key(s.counts, "a")
    log = log + [show_state(s), show_state(old)]
    i = i + 1
  states = [s, s with counts: empty_map()]
  more = states.map(t => t with counts: put(t.counts, "λ", 1), names: t.names + s.names)
  return log + more.map(t => show_state(t)) + states.map(t => show_state(t))

fn pick(s: State, k: String) -> State
  found = get(s.counts, k) as Int or return s with counts: put(s.counts, k, 0), total: 0 - 1
  return s with counts: put(s.counts, k, found + 1), total: found

fn first(s: State) -> State
  kept = s.counts
  t = s with counts: put(s.counts, "new", len(kept))
  if len(t.counts) == len(kept)
    return s
  return t with counts: put(kept, "kept", 1), names: s.names + t.names

fn with_calls() -> List<String>
  s = start()
  p = pick(s, "a")
  q = pick(p, "none")
  f = first(q)
  return [show_state(p), show_state(q), show_state(f), show_state(pick(pick(first(s), "a"), "a")), show_state(s)]

// Lista i słownik w słowniku: get, a potem put z tym samym kluczem.
fn lists(n: Int) -> List<String>
  var m = empty_map()
  var out = []
  var i = 0
  while i < n
    k = i % 3
    before = m
    old = get(m, k) as List<Int> or []
    m = put(m, k, old + [i])
    // Kopia słownika i stara wartość zostają bez zmian.
    out = out + [show_lists(before) + " " + to_json(old) + " " + show_lists(m)]
    m = put(m, k, (get(m, k) as List<Int> or []) + [i * 10])
    m = put(m, k, (get(m, k) as List<Int> or []) + (get(m, k) as List<Int> or []))
    out = out + [show_lists(m)]
    i = i + 1
  return out

fn show_lists(m: Map<Int, List<Int>>) -> String
  var s = ""
  for k in keys(m)
    s = s + to_string(k) + "=" + to_json(get(m, k) as List<Int> or []) + ";"
  return s

fn show_inner(m: Map<Int, Labels>) -> String
  var s = ""
  for k in keys(m)
    s = s + to_string(k) + "=" + to_json(get(m, k) as Labels or empty_map()) + ";"
  return s

fn inner(n: Int) -> List<String>
  var m = empty_map()
  var out = []
  var i = 0
  while i < n
    k = i % 2
    one = get(m, k) as Labels or empty_map()
    two = put(one, "x" + to_string(i), i)
    m = put(m, k, two)
    out = out + [to_json(one) + to_json(two) + show_inner(m)]
    step = get(m, k) as Labels or empty_map()
    m = put(m, k, put(step, "x" + to_string(i), (get(step, "x" + to_string(i)) as Int or 0) + 100))
    out = out + [show_inner(m)]
    // Między odczytem a put ktoś czyta słownik albo zmienia klucz.
    third = get(m, k) as Labels or empty_map()
    size = len(m)
    m = put(m, k, put(third, "size", size))
    fourth = get(m, k) as Labels or empty_map()
    m = put(m, k + 1, put(fourth, "next", i))
    out = out + [show_inner(m)]
    i = i + 1
  return out

fn fields() -> List<String>
  var s = Shelf(books: empty_map(), inner: empty_map(), total: 0)
  var out = []
  for i in [1, 2, 3, 4, 5]
    copy = s
    k = "k" + to_string(i % 2)
    s = s with books: put(s.books, k, (get(s.books, k) as List<Int> or []) + [i]), total: s.total + i
    out = out + [to_json(s.books) + to_json(copy.books)]
    old = get(s.books, k) as List<Int> or []
    label = get(s.inner, i % 2) as Labels or empty_map()
    s = s with books: put(s.books, k, old + [len(old)]), inner: put(s.inner, i % 2, put(label, k, i))
    out = out + [to_json(s.books) + show_inner(s.inner) + to_string(s.total)]
    if i > 2
      last = get(s.books, "k1") as List<Int> or []
      s = s with books: put(s.books, "k1", last + [0 - i])
    out = out + [to_json(s.books)]
  return out

fn early(m: Map<String, List<Int>>, k: String) -> Map<String, List<Int>>
  xs = get(m, k) as List<Int> or return m
  if len(xs) > 3
    return put(empty_map(), "full", xs)
  return put(m, k, xs + [len(xs)])

fn early2(m: Map<String, List<Int>>, k: String) -> Map<String, List<Int>>
  xs = get(m, k) as List<Int> or []
  if len(xs) > 3
    return m
  return put(m, k, xs + [len(xs)])

fn early3(m: Map<String, List<Int>>, k: String) -> Map<String, List<Int>>
  xs = get(m, k) as List<Int> or []
  if len(xs) > 3
    return put(empty_map(), k, xs)
  return put(m, k, xs + [len(xs)])

fn mark(m: Map<String, Mark>, k: String) -> Map<String, Mark>
  old = get(m, k) as Mark or Fresh
  if old is Seen
    return put(m, k, Fresh)
  return put(m, k, Seen)

fn wrong(m: Map<String, Int | List<Int>>, k: String) -> Map<String, Int | List<Int>>
  return put(m, k, (get(m, k) as Int or 0) + 1)

fn mixed() -> List<String>
  var m = put(put(empty_map(), "a", [1]), "b", [2])
  var out = []
  for x in ["1", "2", "3", "4", "5"]
    kept = m
    m = early(m, "a")
    out = out + [x + to_json(m) + to_json(kept)]
    m = early2(m, "b")
    m = early3(early(m, "zz"), "b")
    out = out + [to_json(m) + to_json(kept)]
  var marks = empty_map()
  for k in ["p", "q", "p", "p"]
    marks = mark(marks, k)
    out = out + [to_json(marks)]
  var u = put(put(empty_map(), "a", 1), "b", [1, 2])
  for k in ["a", "b", "c", "b"]
    u = wrong(u, k)
    out = out + [to_json(u)]
  return out

fn moved(m: Map<String, List<Int>>, k: String) -> Map<String, List<Int>>(not has_key(m, k) || get(α, "old") == get(m, k))
  old = get(m, k) as List<Int> or []
  next = put(m, k, [7])
  return put(next, "old", old)

fn from_shelf(s: Shelf, k: String) -> Map<String, List<Int>>(not has_key(s.books, k) || get(α, "old") == get(s.books, k))
  old = get(s.books, k) as List<Int> or []
  next = put(s.books, k, old + [s.total])
  return put(next, "old", old)

fn by_text(m: Map<String, Int>, k: String) -> Map<String, Int>(get(α, k) == get(m, k))
  return put(m, "zz", len(k))

// Dwie funkcje prywatne: ich warunki zachodzą tylko dla danych, które podaje wołający.
fn by_mark(m: Map<Mark, Int>, k: Mark) -> Int(has_key(m, k) && get(m, k) != 7)
  example by_mark(put(empty_map(), Seen, 5), Seen) == 1
  return len(m)

fn by_list(m: Map<Int, List<Int>>, k: Int, xs: List<Int>) -> Int(get(m, k) == xs && contains(xs, α))
  example by_list(put(empty_map(), 1, [1, 2]), 1, [1, 2]) == 2
  return at(xs, 0) + 1

fn first_seen(xs: List<Int>) -> List<Int>
  return keys(group_by(xs, x => x % 10))
