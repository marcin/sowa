type Id = Int | String
type Val = Int | Float | String | Bool | List<Val>
type Pos = Int(α > 0)
type Mix = Pos | NoValue

fn show(x: Id) -> String
  match x
    Int n => return "liczba " + to_string(n + 1)
    String s => return "tekst " + s

fn val(v: Val) -> String
  match v
    Int n => return "i" + to_string(n)
    Float f => return "f" + to_string(f)
    String s => return "s" + s
    Bool b => return "b" + to_string(b)
    List xs => return "[" + join(xs.map(x => val(x)), " ") + "]"

fn mix(m: Mix) -> String
  match m
    NoValue => return "nic"
    Int n => return to_string(n)

fn pass(x: Id) -> Id
  return x

fn main(terminal: Terminal)
  ids = [1, "dwa", 3, "cztery, ale to dłuższy tekst"]
  for x in ids
    terminal.write(show(x) + " " + show(pass(x)) + " " + to_json(x) + "\n")
  terminal.write(val([1, 2.5, "x", true, [2, []]]) + "\n")
  terminal.write(mix(5) + " " + mix(NoValue) + "\n")
  var v = 1
  v = v + 1
  terminal.write(show(v) + "\n")
  a = pass(7)
  b = pass("siedem")
  terminal.write(to_string(a is Int) + to_string(a is String) + to_string(b is Int) + to_string(b is not String) + to_string(a == 7) + to_string(b == "siedem") + to_string(a != b) + "\n")
  n = a as Int or 0
  s = b as String or ""
  terminal.write(to_string(n * 2) + s + "\n")
