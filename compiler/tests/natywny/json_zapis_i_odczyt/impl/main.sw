type Color = Red | Green
type Shape = Dot | Circle(r: Int) | Named(name: String, c: Color)
type Age = Int(α >= 0)
type P
  name: String
  age: Age
  score: Float
  price: Money
  ok: Bool
  tags: List<String>
  shapes: List<Shape>
  meta: Map<String, Int>
  note: String | NoValue
  born: Date
  nick: String | NoField

type Wi
  v: Int
type Wl
  v: List<Int>
type Ws
  v: String
type Wm
  v: Map<String, Int>
type Wf
  v: Float
type Wk
  v: Money
type Wc
  v: List<Color>
type Wsh
  v: List<Shape>

fn show(t: Terminal, s: String)
  match s as P or P(name: "-", age: 0, score: 0, price: 0, ok: false, tags: [], shapes: [], meta: empty_map(), note: NoValue, born: parse_date("2000-01-01") as Date, nick: NoField)
    P p => t.write("OK " + p.name + " " + to_string(p.age) + " " + to_string(p.score) + " " + to_string(p.price) + " " + to_string(len(p.shapes)) + " " + to_json(p) + "\n")

fn main(terminal: Terminal)
  d = parse_date("2000-02-29") as Date or return
  p = P(name: "Ąę \"q\" \\ \n \t koniec", age: 3, score: 1, price: 2.5, ok: false, tags: [], shapes: [Dot, Circle(r: 2), Named(name: "n", c: Red)], meta: put(empty_map(), "z", 1), note: NoValue, born: d, nick: NoField)
  s = to_json(p)
  terminal.write(s + "\n")
  show(terminal, s)
  q = p with note: "jest notatka dłuższa niż 15", nick: "n", score: 0.125
  show(terminal, to_json(q))
  show(terminal, "{}")
  show(terminal, "nie json")
  show(terminal, "")
  show(terminal, remove(s, "\"ok\":false,"))
  for j in ["1", "-7", "1.5", "true", "null", "\"tekst \\u0105 \\ud83d\\ude00\"", "[1,2,3]", "[1,\"a\"]", "{\"a\":1}", " [ ] ", "01", "1e3", "9007199254740992", "[1,2,]", "\"niedomknięty"]
    w = "{\"v\":" + j + "}"
    terminal.write(j + " ->")
    a = w as Wi or Wi(v: -999)
    terminal.write(" " + to_string(a.v))
    b = w as Wl or Wl(v: [-999])
    terminal.write(" " + to_json(b.v))
    c = w as Ws or Ws(v: "?")
    terminal.write(" " + c.v)
    m = w as Wm or Wm(v: empty_map())
    terminal.write(" " + to_json(m.v))
    f = w as Wf or Wf(v: -1)
    terminal.write(" " + to_string(f.v))
    k = w as Wk or Wk(v: -1)
    terminal.write(" " + to_string(k.v) + "\n")
  c1 = "{\"v\":[\"Red\",\"Green\"]}" as Wc or Wc(v: [])
  terminal.write(to_json(c1) + "\n")
  c2 = "{\"v\":[{\"Circle\":{\"r\":4}},\"Dot\"]}" as Wsh or Wsh(v: [])
  terminal.write(to_json(c2) + "\n")
  c3 = "{\"v\":[{\"kind\":\"Circle\",\"r\":4}]}" as Wsh or Wsh(v: [Dot])
  terminal.write(to_json(c3) + "\n")
  terminal.write(to_json([1.0, 2.5, -0.0]) + to_json([true]) + to_json("zwykły") + to_json(5) + to_json(NoValue) + "\n")
