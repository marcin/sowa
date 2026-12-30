type Item
  name: String
  qty: Int
  price: Money
  tags: List<String>

fn line(i: Item) -> String
  return i.name + " x" + to_string(i.qty) + " @" + to_string(i.price) + " " + join(i.tags, "/")

fn dump(t: Terminal, items: List<Item>)
  for i in items
    t.write(line(i) + "\n")
  t.write("--\n")

fn bump(items: List<Item>, name: String) -> List<Item>
  var out = []
  for i in items
    if i.name == name
      out = out + [i with qty: i.qty + 1, tags: i.tags + ["bump"]]
    else
      out = out + [i]
  return out

fn value(i: Item) -> Money
  return i.price * i.qty

fn main(terminal: Terminal)
  var items = [Item(name: "kawa", qty: 1, price: 12.50, tags: ["a"]), Item(name: "herbata bardzo długa nazwa", qty: 3, price: 7, tags: [])]
  items = items + [Item(price: 1.99, tags: ["x", "y"], name: "cukier", qty: 10)]
  dump(terminal, items)
  snapshot = items
  for n in ["kawa", "cukier", "kawa", "brak"]
    items = bump(items, n)
  dump(terminal, items)
  dump(terminal, snapshot)
  dump(terminal, sort_by(items, i => i.name))
  dump(terminal, sort_by(items, i => value(i)))
  dump(terminal, items.filter(i => len(i.tags) > 1))
  dump(terminal, items.map(i => i with price: i.price * 2))
  dump(terminal, items.reverse())
  terminal.write(join(items.map(i => line(i)), ";") + "\n")
  terminal.write(to_string(sum(items.map(i => value(i)))) + "\n")
  terminal.write(join(items.map(i => i.name), ",") + "\n")
  terminal.write(to_string(at(items, 0) == at(snapshot, 0)) + to_string(at(items, 1) == at(snapshot, 1)) + to_string(items == items) + "\n")
  first = at(items, 0)
  name = first.name
  tags = first.tags
  terminal.write(name + " " + join(tags, ",") + " " + line(first) + "\n")
  items = []
  dump(terminal, items)
  dump(terminal, snapshot)
  terminal.write(to_json(snapshot) + "\n")
