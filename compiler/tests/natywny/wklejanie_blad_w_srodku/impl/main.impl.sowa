fn part(n: Int, by: Int) -> Int
  return n / by

// Błąd z part() ma zwolnić tekst zrobiony wcześniej tutaj i u wołającego.
fn join3(a: String, b: String, n: Int) -> String
  t = a + b
  return t + to_string(part(100, n)) + t

fn main(terminal: Terminal)
  var i = 3
  var all = "początek dłuższy niż piętnaście bajtów "
  while true
    all = all + join3("lewa strona, też długa ", to_string(i), i)
    terminal.write(all + "\n")
    i = i - 1
