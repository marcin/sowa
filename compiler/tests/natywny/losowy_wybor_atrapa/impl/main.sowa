fn draw(n: Int, random: Random) -> List<String>
  var out = []
  var i = 0
  while i < n
    out = out + [random.choice(["orzeł z długim dopiskiem na rewersie", "reszka"]) + " " + to_string(random.choice([1, 2, 3, 4, 5, 6])) + " " + to_string(random.int(1, 1000))]
    i = i + 1
  return out

fn main(terminal: Terminal, random: Random)
  terminal.write(join(draw(8, random), "\n") + "\n")
