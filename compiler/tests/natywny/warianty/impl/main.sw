type Shape = Dot | Circle(radius: Int) | Rect(w: Int, h: Int) | Label(text: String, at: List<Int>) | Group(items: List<Shape>)

type Dir = North | East | South | West

fn area(s: Shape) -> Int
  match s
    Dot => return 0
    Circle c => return 3 * c.radius * c.radius
    Rect r => return r.w * r.h
    Label => return -1
    Group g => return sum(g.items.map(x => area(x)))

fn name(s: Shape) -> String
  match s
    Dot => return "kropka"
    Circle c => return "koło " + to_string(c.radius)
    Rect r => return "prostokąt " + to_string(r.w) + "x" + to_string(r.h)
    Label l => return "napis " + l.text + to_json(l.at)
    Group g => return "grupa(" + join(g.items.map(x => name(x)), ", ") + ")"

fn turn(d: Dir) -> Dir
  match d
    North => return East
    East => return South
    South => return West
    West => return North

fn main(terminal: Terminal)
  shapes = [Dot, Circle(radius: 2), Rect(h: 3, w: 4), Label(text: "długi napis ponad piętnaście", at: [1, 2]), Group(items: [Dot, Circle(radius: 1), Group(items: [Rect(w: 2, h: 2)])])]
  for s in shapes
    terminal.write(name(s) + " -> " + to_string(area(s)) + "\n")
  terminal.write(to_json(shapes) + "\n")
  var d = North
  for i in [1, 2, 3, 4, 5, 6]
    d = turn(d)
    terminal.write(to_string(i) + to_json(d) + ";")
  terminal.write("\n")
  terminal.write(to_string(d == South) + to_string(d != North) + to_string(at(shapes, 1) == Circle(radius: 2)) + to_string(at(shapes, 0) == Dot) + "\n")
  terminal.write(to_string(d is South) + to_string(d is not Dir) + to_string(at(shapes, 2) is Rect) + to_string(at(shapes, 2) is Shape) + "\n")
  for s in sort_by(shapes, x => area(x))
    terminal.write(name(s) + "|")
  terminal.write("\n")
  terminal.write(to_string(len(distinct(shapes + shapes))) + "\n")
  c = at(shapes, 1) as Circle
  c2 = c with radius: c.radius + 1
  terminal.write(name(c2) + " " + name(c) + " " + to_string(c2.radius) + "\n")
