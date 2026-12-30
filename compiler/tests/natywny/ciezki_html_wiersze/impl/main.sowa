type Item
  name: String
  n: Int

fn li(i: Item) -> Html
  return html"<li>{i.name} & {i.n}</li>"

fn main(terminal: Terminal)
  var total = 0
  var keep = ""
  for line in terminal.lines()
    var r = 0
    while r < 189108
      items = split(line, " ").map(w => Item(name: w + "<" + to_string(r) + ">", n: len(w)))
      page = html"<ul>{items.map(i => li(i))}</ul>"
      s = to_string(page)
      total = total + len(s)
      if r % 100 == 0
        keep = s
      r = r + 1
  terminal.write(to_string(total) + " " + to_string(len(keep)) + "\n")
