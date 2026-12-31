type Chain = End | Link(v: Int, next: Chain)
type Named = Stop | Item(name: String, items: List<Int>, rest: Named)

fn numbers(n: Int) -> Chain
  var c = End
  var i = 0
  while i < n
    c = Link(v: i, next: c)
    i = i + 1
  return c

fn named(n: Int) -> Named
  var c = Stop
  var i = 0
  while i < n
    c = Item(name: "ogniwo o nazwie dłuższej niż piętnaście " + to_string(i), items: [i], rest: c)
    i = i + 1
  return c

fn total(c: Chain) -> Int
  var cur = c
  var s = 0
  while cur is Link
    l = cur as Link or return -1
    s = s + l.v
    cur = l.next
  return s

fn length(c: Named) -> Int
  var cur = c
  var s = 0
  while cur is Item
    l = cur as Item or return -1
    s = s + len(l.items)
    cur = l.rest
  return s

fn round(n: Int) -> Int
  a = numbers(n)
  b = Link(v: 1, next: a)
  c = Link(v: 2, next: a)
  return total(a) + total(b) - total(c)

fn main(terminal: Terminal)
  terminal.write(to_string(total(numbers(500000))) + "\n")
  terminal.write(to_string(length(named(200000))) + "\n")
  var i = 0
  var check = 0
  while i < 5
    check = check + round(300000)
    i = i + 1
  terminal.write(to_string(check) + "\n")
  var keep = numbers(100000)
  keep = numbers(3)
  terminal.write(to_json(keep) + " " + to_string(total(keep)) + "\n")
  last = numbers(400000)
  terminal.write("koniec " + to_string(last is Link) + "\n")
