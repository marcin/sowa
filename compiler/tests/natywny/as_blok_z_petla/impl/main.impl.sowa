fn find(t: Terminal, xs: List<String>) -> Int
  var sum = 0
  for x in xs
    n = parse_int(x) as Int or
      for y in xs
        if y == x
          t.write("stop na " + y + "\n")
          return sum
      return -1
    sum = sum + n
  return sum * 100

fn main(terminal: Terminal)
  terminal.write(to_string(find(terminal, ["1", "2", "3"])) + "\n")
  terminal.write(to_string(find(terminal, ["1", "2", "trzy i pół, długi tekst", "4"])) + "\n")
