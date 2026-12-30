fn main(terminal: Terminal)
  items = [Size(w: 4), Point(x: -7, y: 3), 2.50 as Money, to_bytes("ab")]
  terminal.write(mixed(items) + "\n")
  terminal.write(picked(put(empty_map() as Map<String, List<Item>>, "a", [1]), items) + "\n")

fn mixed(items: List<Item>) -> String
  a = [at(items, 1), 0]
  b = [0, at(items, 0), "tekst dłuższy niż piętnaście bajtów"]
  c = [at(items, 2), at(items, 1), 5]
  return to_json(a) + to_json(b) + to_json(c)

fn picked(found: Map<String, List<Item>>, items: List<Item>) -> String
  x = get(found, "b") as List<Item> or [at(items, 1), 0, at(items, 0)]
  y = get(found, "a") as List<Item> or [at(items, 1), 0]
  return to_json(x) + to_json(y)
