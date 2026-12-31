type Item
  name: String
  tags: List<String>
  n: Int
  price: Money

type Box
  items: List<Item>
  title: String

fn mk(i: Int) -> Item
  return Item(name: "przedmiot numer " + to_string(i), tags: ["tag-" + to_string(i % 7), "wspólny długi tag dla wszystkich"], n: i, price: to_money(i, 2))

fn main(terminal: Terminal)
  var check = 0
  var round_ = 0
  while round_ < 53171
    var box = Box(items: [], title: "pudło " + to_string(round_))
    var i = 0
    while i < 100
      box = box with items: box.items + [mk(i)]
      i = i + 1
    old = box
    box = box with items: box.items.map(x => x with n: x.n + 1, name: x.name + "!", tags: x.tags + ["nowy"])
    box = box with items: box.items.filter(x => x.n % 2 == 0), title: box.title + " po zmianie"
    check = check + len(box.items) + len(old.items) + len(box.title) + sum(box.items.map(x => x.n))
    round_ = round_ + 1
  terminal.write(to_string(check) + "\n")
