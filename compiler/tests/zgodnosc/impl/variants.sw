fn eval_sum(e: Sum, x: Int) -> Int
  match e
    Const c => return c.value
    Var => return x
    Plus p => return eval_sum(p.left, x) + eval_sum(p.right, x)
    Minus m => return 0 - eval_sum(m.inner, x)
    Total t =>
      var sum = 0
      for part in t.parts
        sum = sum + eval_sum(part, x)
      return sum

fn show_sum(e: Sum) -> String
  if e is Const
    return to_string((e as Const).value)
  match e
    Plus p => return "(" + show_sum(p.left) + " + " + show_sum(p.right) + ")"
    Minus m => return "-" + show_sum(m.inner)
    Total t => return join(t.parts.map(p => show_sum(p)), " + ")
    _ => return "x"

fn swap_sides(e: Sum) -> Sum
  match e
    Plus p => return Plus(left: swap_sides(p.right), right: swap_sides(p.left))
    Minus m => return m with inner: swap_sides(m.inner)
    Total t => return t with parts: t.parts.map(p => swap_sides(p))
    other => return other

fn grow_sum(n: Int) -> Sum
  var out = Const(value: 1)
  var tree = Plus(left: out, right: Var)
  var i = 1
  while i < n
    tree = tree with left: tree
    i = i + 1
  return tree

fn mark_of(text: String, n: Int) -> Symbol
  if n > 0
    first = Count(count: n)
    if text == ""
      return first
    return Pair(first: first, note: text)
  if len(text) > 0
    return Text(text: text)
  return Start

fn describe(m: Symbol) -> String
  match m
    Pair p =>
      inner = p.first
      return p.note + "<" + describe(inner) + ">"
    Text t => return t.text
    Count c => return to_string(c.count)
    Start => return "start"

fn only_text(m: Symbol) -> String
  t = m as Text or return ""
  return t.text

fn move(s: Shift, by: Int) -> Shift
  match s
    Point p => return p with x: p.x + by
    Segment g => return Segment(from: moved(g.from, by), to: moved(g.to, by))
    Still => return s

fn moved(p: Point, by: Int) -> Point
  return p with x: p.x + by

fn first_x(s: Shift) -> Int | Still
  match s
    Segment g => return g.from.x
    Point p => return p.x
    other => return other

fn kinds_of(m: Mixed) -> String
  match m
    Int n => return "int " + to_string(n)
    String t => return "text " + t
    Point p => return "point " + to_string(p.x)
    Nothing => return "nothing"
    xs => return "list " + to_string(len(xs as List<Int>))

fn mixed_all(n: Int) -> List<Mixed>
  var out = []
  out = out + [n]
  out = out + [to_string(n)]
  out = out + [[n, n + 1]]
  out = out + [Point(x: n, y: 0), Nothing]
  return out

fn ints_of(xs: List<Mixed>) -> List<Int>
  return xs.filter(x => x is Int).map(x => x as Int)

fn sizes(n: Int) -> Size | NoSize
  if n >= 100
    return NoSize
  if n == 0
    return NoSize
  return n

fn doubled(n: Int) -> Int | NoSize
  size = try sizes(n)
  return size * 2

fn tags(names: List<String>) -> List<Tag>
  return names.map(n => Tag(name: n, mark: mark_of(n, 0), size: sizes(len(n))))

fn renamed(t: Tag, name: String) -> Tag(α.name == name && α.mark == t.mark)
  if name == ""
    return t with mark: Text(text: "x"), name: name
  return t with name: name

fn marks(ms: List<Symbol>) -> List<String>
  var out = []
  for m in ms
    if m is Start
      out = out + ["start"]
    else if m is Text
      out = out + ["text"]
    else if m is Pair && (m as Pair).first == Start
      out = out + ["start"]
  return out

fn equal(a: Symbol, b: Symbol) -> List<Bool>
  return [a == b, a != b, a == Start, b == Text(text: "b")]

fn strict(m: Mixed) -> Int
  return m as Int

fn narrow(m: Mixed) -> Int
  return m as Int(α < 100) or -1

fn read_point(text: String) -> Point | Start
  return text as Point or Start

fn mark_json(m: Symbol) -> String
  return to_json([m, Start]) + to_json(Tag(name: "a", mark: m, size: 5))

fn names(c: Chain) -> List<String>
  var out = [c.name]
  var here = c.next
  while here != End
    at = here as Chain
    out = out + [at.name]
    here = at.next
  return out

fn link(names: List<String>) -> Chain
  first = Chain(name: at(names, 0), next: End)
  if len(names) == 1
    return first
  return first with next: link(names.filter(n => n != at(names, 0)))

fn last_name(c: Chain) -> String
  match c.next
    End => return c.name
    Chain next => return last_name(next)

fn both(a: Sum, b: Sum) -> String
  match a, b
    Const x, Const y => return "consts " + to_string(x.value + y.value)
    Const x, _ =>
      if x.value == 0
        return "zero"
    _, Const y => return "right " + to_string(y.value)
    _, _ => return "other"
  return "other"
