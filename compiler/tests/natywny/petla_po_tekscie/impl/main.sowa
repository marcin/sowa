fn main(terminal: Terminal)
  for t in ["", ";", "a", "a;b", ";a;;b;", "zażółć;gęślą🙂jaźń", "bardzo długi tekst;drugi bardzo długi kawałek;x"]
    terminal.write(pieces(t) + " " + letters(t) + " " + twice(t) + "\n")
  terminal.write(changed("raz;dwa;trzy;cztery i pięć i sześć") + "\n")
  terminal.write(kept("raz dwa trzy cztery;pięć sześć siedem osiem;dziewięć") + "\n")
  terminal.write(first("abc;def ghi jkl mno pqr;x") + "\n")

fn pieces(t: String) -> String
  var out = ""
  for p in split(t, ";")
    out = out + "[" + p + "]"
  return out

fn letters(t: String) -> String
  var out = ""
  for c in chars(lower(t))
    if c > "~"
      out = out + upper(c)
    else if c != " "
      out = out + c + "."
  return out

fn twice(t: String) -> String
  var n = 0
  for p in split(t, "ł")
    for c in chars(p)
      if c == ";"
        n = n + 1
  for p in split(t, "długi ")
    n = n + 100 * len(p)
  return to_string(n)

// Pętla zmienia tekst, po którym chodzi.
fn changed(t: String) -> String
  var s = t
  for p in split(s, ";")
    s = s + "|" + p
  for c in chars(s)
    if c == "z"
      s = c + s
  return s

fn kept(t: String) -> String
  var all = []
  for p in split(t + ";koniec tego długiego tekstu", ";")
    all = [p] + all
  return join(all, ",")

fn first(t: String) -> String
  for p in split(t, ";")
    for c in chars(p)
      if c == "g"
        return p + c
  return ""
