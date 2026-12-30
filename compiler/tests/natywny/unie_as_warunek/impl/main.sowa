type Small = Int(α < 10)
type Long = String(len(α) > 15)
type Shape = Dot | Circle(r: Int) | Named(name: String)
type Id = Small | Long

type Task
  id: Id
  shape: Shape
  note: String | Int | NoValue

fn small(v: Int | String) -> String
  n = v as Small or return "nie Small"
  return "Small " + to_string(n)

fn long(v: Int | String) -> String
  s = v as Long or "za krótki albo nie tekst"
  return s

fn circle(s: Shape) -> Int
  c = s as Circle(α.r > 0) or return -1
  return c.r

fn named(t: Terminal, s: Shape) -> String
  n = s as Named(len(α.name) > 3) or
    t.write("blok\n")
    return "brak"
  return n.name

fn quiet(t: Terminal, v: Int | String)
  n = v as Small or return
  t.write("cicho " + to_string(n) + "\n")

fn load(t: Terminal, body: String)
  task = body as Task or return
  t.write(to_json(task) + "\n")
  match task.note
    String s => t.write("tekst " + s + "\n")
    Int n => t.write("liczba " + to_string(n + 1) + "\n")
    NoValue => t.write("bez\n")

fn shape(body: String) -> Int
  task = body as Task or return -100
  return circle(task.shape)

fn main(terminal: Terminal)
  for v in [3, 10, -1, "3", "tekst dłuższy niż piętnaście znaków"]
    terminal.write(small(v) + "; " + long(v) + "\n")
    quiet(terminal, v)
  for s in [Dot, Circle(r: 2), Circle(r: 0), Named(name: "ab"), Named(name: "nazwa dłuższa niż piętnaście bajtów")]
    terminal.write(to_string(circle(s)) + " " + named(terminal, s) + " " + to_string(s is Circle(α.r > 0)) + "\n")
  load(terminal, "{\"id\": 5, \"shape\": {\"$v\": \"Circle\", \"r\": 4}, \"note\": \"notatka dłuższa niż piętnaście\"}")
  load(terminal, "{\"id\": \"identyfikator-dłuższy-niż-piętnaście\", \"shape\": \"Dot\", \"note\": 41}")
  load(terminal, "{\"id\": 1, \"shape\": {\"$v\": \"Named\", \"name\": \"n\"}}")
  load(terminal, "{\"id\": 1, \"shape\": \"Dot\", \"note\": null, \"extra\": [1]}")
  load(terminal, "{\"id\": 10, \"shape\": \"Dot\", \"note\": \"zły id liczbowy\"}")
  load(terminal, "{\"id\": \"za krótki\", \"shape\": \"Dot\"}")
  load(terminal, "{\"id\": 1, \"shape\": {\"$v\": \"Square\"}}")
  load(terminal, "{\"id\": 1, \"shape\": {\"$v\": \"Circle\", \"r\": \"4\"}}")
  load(terminal, "{\"id\": 1, \"shape\": \"Dot\", \"note\": [1]}")
  load(terminal, "{\"id\": 1, \"shape\": ")
  terminal.write(to_string(shape("{\"id\": 1, \"shape\": {\"$v\": \"Circle\", \"r\": 7}}")) + " " + to_string(shape("{\"id\": 1, \"shape\": {\"$v\": \"Circle\", \"r\": -7}}")) + " " + to_string(shape("zły")) + "\n")
