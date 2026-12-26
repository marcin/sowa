// Literał rekordu i wariantu przed `as` oraz `is`.
fn pushed(p: Point, by: Int) -> Point
  return Point(x: p.x + by, y: p.y) as Point or p

fn labelled(name: String) -> String
  size = len(name) + 1 as Size or 99
  s = Pair(first: Count(count: size), note: name) as Pair or return "?"
  if Point(x: size, y: 0) is Point
    return s.note + ": " + to_string(size)
  return "?"

fn placed(seen: List<Shade>, x: Shade(contains(seen, α))) -> Int
  if x is Number
    return len(seen)
  return 0

fn chosen_shade(seen: List<Shade>, i: Int) -> Shade(contains(seen, α))
  if i < len(seen)
    return at(seen, i)
  return Number(n: i)

fn share_of(n: Int) -> Quarter | Nil
  return n

fn shared_by(n: Share) -> Int
  return n
