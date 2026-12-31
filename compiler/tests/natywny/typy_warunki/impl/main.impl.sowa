type Age = Int(α >= 0 && α < 150)
type Name = String(n => len(trim(n)) > 0)
type Price = Money(α > 0)
type Ratio = Float(α >= 0.0 && α <= 1.0)
type Adult = Age(α >= 18)
type Even = Int(n => n % 2 == 0)
type Ids = List<Int>(xs => len(xs) > 0)
type Tag = String(α == "a" || α == "b")

type Person
  name: Name
  age: Age
  debt: Price
  score: Ratio
  ids: Ids

fn birthday(a: Age) -> Age
  return a + 1

fn adult(a: Adult) -> Int
  return a

fn halve(n: Even) -> Int
  return n / 2

fn first(xs: Ids) -> Int
  return at(xs, 0)

fn tag(t: Tag) -> Tag
  return t

fn scale(r: Ratio, x: Float) -> Ratio
  return r * x

fn main(terminal: Terminal)
  p = Person(name: "Jan", age: 17, debt: 0.01, score: 1, ids: [3])
  terminal.write(p.name + " " + to_string(birthday(p.age)) + " " + to_string(adult(birthday(p.age))) + "\n")
  terminal.write(to_string(halve(10)) + " " + to_string(first(p.ids)) + " " + tag("b") + " " + to_string(scale(p.score, 0.5)) + "\n")
  q = p with age: birthday(p.age), ids: p.ids + [4]
  terminal.write(to_string(q.age) + to_string(len(q.ids)) + "\n")
  x = 41
  y = x + 1
  terminal.write(to_string(y is Age) + to_string(y is Adult) + to_string(y is Even) + to_string(x is Even) + to_string(200 is Age) + to_string("" is Name) + to_string("c" is Tag) + to_string([] is Ids) + "\n")
  a = y as Age or 0
  b = 17 as Adult or 99
  terminal.write(to_string(a) + " " + to_string(b) + " " + to_string(adult(a)) + "\n")
  terminal.write(to_string(adult(b - 82)) + "\n")
