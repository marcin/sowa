type Order
  items: List<Int(α > 0)>(len(α) > 0)
  note: String

fn main(terminal: Terminal)
  xs = [3, 2, 1]
  o = Order(items: xs, note: "notatka dłuższa niż piętnaście bajtów")
  terminal.write(to_json(o) + "\n")
  p = o with items: o.items.map(x => x - 2)
  terminal.write(to_json(p) + "\n")
