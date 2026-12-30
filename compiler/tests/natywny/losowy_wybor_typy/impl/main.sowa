type P
  name: String
  n: Int

type Shape = Dot | Circle(r: Int) | Named(name: String)

fn pick(random: Random) -> String
  var out = ""
  var i = 0
  while i < 6
    ints = random.choice([10, -20, 9007199254740991])
    floats = random.choice([1.5, -0.25, 3.0])
    bools = random.choice([true, false])
    short = random.choice(["", "a", "żółć", "piętnaście bajt"])
    long = random.choice(["szesnaście bajtów", "napis zdecydowanie dłuższy niż piętnaście bajtów"])
    p = random.choice([P(name: "Ala", n: 1), P(name: "bardzo długie imię numer dwa", n: 2)])
    s = random.choice([Dot, Circle(r: 7), Named(name: "nazwa wariantu dłuższa niż piętnaście")])
    xs = random.choice([[1], [], [2, 3, 4]])
    ws = random.choice([["jeden długi napis w liście"], ["x", "y"]])
    u = random.choice([1, "dwa i jeszcze trochę tekstu", Dot])
    out = out + to_string(ints) + " " + to_string(floats) + " " + to_string(bools) + " [" + short + "] " + long + "\n"
    out = out + to_json(p) + to_json(s) + to_json(xs) + to_json(ws) + to_json(u) + "\n"
    i = i + 1
  return out

fn main(terminal: Terminal, random: Random)
  terminal.write(pick(random))
  var all = [P(name: "element który przeżywa listę", n: 0), P(name: "drugi element, też długi", n: 1)]
  chosen = random.choice(all)
  all = []
  terminal.write(chosen.name + " " + to_string(len(all)) + "\n")
  words = ["pierwszy długi element listy", "drugi długi element listy"]
  var kept = []
  var i = 0
  while i < 200
    kept = kept + [random.choice(words)]
    i = i + 1
  terminal.write(to_string(len(kept)) + " " + to_string(len(distinct(kept))) + " " + to_string(len(words)) + "\n")
