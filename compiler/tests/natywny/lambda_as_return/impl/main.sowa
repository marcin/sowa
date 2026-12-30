fn parse_all(xs: List<String>) -> List<Int>
  return xs.map(x =>
    n = parse_int(x) as Int or return -1
    return n * 2
  )

fn main(terminal: Terminal)
  terminal.write(to_json(parse_all(["1", "dwa to nie jest liczba", "3"])) + "\n")
  ys = ["4", "", "6"].filter(x =>
    n = parse_int(x) as Int or return false
    return n > 4
  )
  terminal.write(to_json(ys) + "\n")
