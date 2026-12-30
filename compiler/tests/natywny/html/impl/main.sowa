type Item
  name: String
  n: Int
  price: Money
  done: Bool

fn row(i: Item) -> Html
  return html"<li class='{i.done}'>{i.name}: {i.n} x {i.price}</li>"

fn page(title: String, items: List<Item>) -> Html
  rows = items.map(i => row(i))
  return html"<h1>{title}</h1><ul>{rows}</ul>"

fn main(terminal: Terminal)
  items = [Item(name: "<b> & \"c\" 'd'", n: 2, price: 3.5, done: true), Item(name: "zażółć gęślą jaźń długa", n: -1, price: 0, done: false)]
  p = page("Lista & więcej", items)
  terminal.write(to_string(p) + "\n")
  x = 2.5
  d = parse_date("2026-02-03") as Date or return
  a = html"<p>{x} {d} {true} {[1, 2]} {len(items)}</p>"
  terminal.write(to_string(a) + "\n")
  var acc = html""
  for i in [1, 2, 3]
    acc = html"{acc}<i>{i}</i>"
  terminal.write(to_string(acc) + "\n")
  terminal.write(to_string(a == a) + to_string(a != acc) + "\n")
