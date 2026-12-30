type P
  name: String
  age: Int

fn count(words: List<String>) -> Map<String, Int>
  var m = empty_map()
  for w in words
    n = get(m, w) as Int or 0
    m = put(m, w, n + 1)
  return m

fn dump(t: Terminal, m: Map<String, Int>)
  for k in keys(m)
    t.write(k + "=" + to_string(get(m, k) as Int or -1) + " ")
  t.write("| " + to_string(len(m)) + " " + to_json(values(m)) + "\n")

fn main(terminal: Terminal)
  words = split("ala ma kota a kot ma alę a długie-słowo-ponad-piętnaście długie-słowo-ponad-piętnaście", " ")
  m = count(words)
  dump(terminal, m)
  dump(terminal, drop_key(m, "ma"))
  dump(terminal, drop_key(m, "nie ma"))
  dump(terminal, m)
  dump(terminal, put(m, "ma", 100))
  dump(terminal, m)
  var x = m
  x = put(x, "nowy", 1)
  x = drop_key(x, "a")
  dump(terminal, x)
  dump(terminal, m)
  terminal.write(to_string(has_key(x, "nowy")) + to_string(has_key(m, "nowy")) + to_string(m == count(words)) + to_string(m != x) + "\n")
  var ints = empty_map()
  for i in [5, 1, 9, 3, 7, 1]
    ints = put(ints, i, to_string(i * i))
  terminal.write(join(values(ints), " ") + "\n")
  terminal.write(to_json(keys(ints)) + " " + join(values(ints), ",") + " " + (get(ints, 9) as String or "?") + (get(ints, 2) as String or "?") + "\n")
  var bools = empty_map()
  bools = put(bools, true, 1.5)
  bools = put(bools, false, 2)
  terminal.write(to_json(keys(bools)) + to_json(values(bools)) + "\n")
  var dates = empty_map()
  d1 = parse_date("2026-03-01") as Date or return
  d2 = parse_date("2025-12-31") as Date or return
  dates = put(dates, d1, "b")
  dates = put(dates, d2, "a")
  terminal.write(to_json(keys(dates)) + to_json(values(dates)) + " " + (get(dates, d2) as String or "?") + "\n")
  var people = empty_map()
  people = put(people, "j", P(name: "Jan", age: 3))
  people = put(people, "e", P(name: "Ewa", age: 5))
  for p in values(people)
    terminal.write(p.name + to_string(p.age) + ";")
  p = get(people, "j") as P or return
  people = put(people, "j", p with age: p.age + 1)
  q = get(people, "j") as P or return
  terminal.write(to_string(p.age) + to_string(q.age) + "\n")
  var lists = empty_map()
  for w in words
    k = at(chars(w), 0)
    cur = get(lists, k) as List<String> or []
    lists = put(lists, k, cur + [w])
  terminal.write(to_json(lists) + "\n")
  terminal.write(to_string(len(empty_map())) + to_json(empty_map()) + "\n")
