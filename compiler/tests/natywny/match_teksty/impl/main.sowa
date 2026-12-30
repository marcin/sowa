fn code(s: String) -> Int
  match s
    "" => return 0
    "a" => return 1
    "b" => return 2
    "ą" => return 3
    "ab" => return 4
    "abc" => return 5
    "dokładnie 15 b" => return 6
    "dokładnie 15 ba" => return 7
    "dokładnie 15 bab" => return 8
    "tekst dłuższy niż piętnaście bajtów" => return 9
    _ => return len(s) + 100

fn main(terminal: Terminal)
  for s in ["", "a", "b", "ą", "ab", "abc", "abd", "ac", " ", "a ", "dokładnie 15 b", "dokładnie 15 c", "dokładnie 15 ba", "dokładnie 15 bb", "dokładnie 15 bab", "dokładnie 15 bac", "tekst dłuższy niż piętnaście bajtów", "tekst dłuższy niż piętnaście bajtóW"]
    terminal.write(s + "=" + to_string(code(s)) + " ")
  // Te same teksty złożone w trakcie: długie leżą gdzie indziej niż w programie.
  for s in ["", "a", "dokładnie 15 b", "dokładnie 15 ba", "tekst dłuższy niż piętnaście bajtó"]
    terminal.write(to_string(code(s + "b")) + " " + to_string(code(s + "w")) + " ")
  for c in chars("abą ż")
    terminal.write(c + to_string(code(c)) + " ")
  terminal.write("\n")
