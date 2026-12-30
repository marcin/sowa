type C = Czerwony | Zielony | Niebieski

fn roll(random: Random, n: Int) -> List<Int>
  var out = []
  var i = 0
  while i < n
    out = out + [random.int(1, 6)]
    i = i + 1
  return out

fn main(terminal: Terminal, clock: Clock, random: Random)
  terminal.write(to_string(clock.now()) + " " + to_string(clock.today()) + " " + to_string(clock.today().year) + "\n")
  terminal.write(to_json(roll(random, 20)) + "\n")
  lo = -1000000
  terminal.write(to_string(random.int(lo, 1000000)) + " " + to_string(random.int(5, 5)) + " " + to_string(random.int(-9007199254740991, 9007199254740991)) + "\n")
  words = ["alfa długi napis numer jeden", "beta", "gamma"]
  var i = 0
  while i < 10
    terminal.write(to_json(random.choice(words)) + to_json(random.choice([Czerwony, Zielony, Niebieski])) + to_json(random.choice([1, 2, 3])))
    i = i + 1
  terminal.write("\n" + to_json(words) + "\n")
