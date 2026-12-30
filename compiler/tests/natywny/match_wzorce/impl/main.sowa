type Shape = Dot | Circle(r: Int) | Sq(a: Int)
type P
  name: String
type Small = Int(α < 10)

fn cmd(args: List<String>) -> String
  match args
    [] => return "pusto"
    ["help"] => return "pomoc"
    ["add", x] => return "add " + x
    ["add", x, y] => return "add2 " + x + " " + y
    [_, "x"] => return "coś x"
    [a, b] => return "para " + a + b
    [a, _, c] => return "trójka " + a + c
    _ => return "inne " + to_string(len(args))

fn nested(v: List<List<String>>) -> String
  match v
    [] => return "0"
    [[]] => return "[[]]"
    [[a], []] => return "a=" + a
    [_, [b, c]] => return "bc=" + b + c
    [x] => return "jeden " + join(x, ",")
    other => return "other " + to_string(len(other))

fn two(a: Shape, b: Int | String) -> String
  match a, b
    Dot, "zero" => return "D0"
    Dot, Int n => return "Di" + to_string(n)
    Circle c, String s => return "C" + to_string(c.r) + s
    Circle, _ => return "C_"
    s, Int n => return "S" + to_string(n) + to_json(s)
    _, _ => return "__"

fn ty(v: Int | Float | String | P | Bool | List<Int>) -> String
  match v
    Small n => return "small " + to_string(n)
    Int n => return "int " + to_string(n)
    Float f => return "float " + to_string(f)
    "a" => return "litera a"
    "długi wzorzec tekstowy ponad 15 bajtów" => return "długi"
    String => return "string"
    P p => return "p " + p.name
    List l => return "lista " + to_string(len(l))
    x => return "reszta " + to_string(x)

fn widen(v: Int | String) -> Float
  match v
    Float f => return f / 2
    String => return -1.0
    _ => return 0.5

fn main(terminal: Terminal)
  for a in [[], ["help"], ["add", "1"], ["add", "1", "2"], ["y", "x"], ["b", "c"], ["p", "q", "r"], ["1", "2", "3", "4"], ["add"]]
    terminal.write(cmd(a) + "\n")
  for v in [[], [[]], [["q"], []], [[], ["b", "c"]], [["x", "y"]], [["1"], ["2"]]]
    terminal.write(nested(v) + "\n")
  for s in [Dot, Circle(r: 7), Sq(a: 1)]
    for v in ["zero", "s", 0]
      terminal.write(two(s, v) + " ")
    terminal.write("\n")
  for v in [3, 33, 1.5, "a", "długi wzorzec tekstowy ponad 15 bajtów", "b", P(name: "n"), [1, 2], true]
    terminal.write(ty(v) + "\n")
  terminal.write(to_string(widen(5)) + " " + to_string(widen("")) + "\n")
