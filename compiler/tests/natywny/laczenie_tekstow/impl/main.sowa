fn numbers(n: Int) -> List<Int>
  var xs = []
  while len(xs) < n
    xs = xs + [len(xs)]
  return xs

fn main(terminal: Terminal)
  long = "separator dłuższy niż piętnaście bajtów"
  for sep in ["", ",", "ż", long]
    terminal.write("[" + join([sep].filter(x => x == "nie ma"), sep) + "]")
    terminal.write("[" + join([], sep) + "]")
    terminal.write("[" + join([""], sep) + "]")
    terminal.write("[" + join(["", ""], sep) + "]")
    terminal.write("[" + join(["ab", "", "cd"], sep) + "]")
    terminal.write("[" + join(["1234567", "7654321"], sep) + "]")
    terminal.write("[" + join(["12345678", "7654321"], sep) + "]")
    terminal.write("[" + join(["12345678", "87654321"], sep) + "]")
    terminal.write("[" + join([long, long], sep) + "]\n")
  t = join(numbers(5000).map(i => to_string(i)), ", ")
  terminal.write(to_string(len(t)) + " " + to_string(len(split(t, ", "))) + "\n")
