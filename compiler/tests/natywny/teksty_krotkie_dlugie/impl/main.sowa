fn p(t: Terminal, s: String)
  t.write("[" + s + "] " + to_string(len(s)) + "\n")

fn twice(s: String) -> String
  return s + s

fn main(terminal: Terminal)
  e = ""
  p(terminal, e)
  p(terminal, e + e)
  s14 = "abcdefghijklmn"
  s15 = s14 + "o"
  s16 = s15 + "p"
  s17 = s16 + "q"
  for s in [s14, s15, s16, s17]
    p(terminal, s)
    p(terminal, twice(s))
    p(terminal, upper(s))
  pl = "zażółć gęślą jaźń"
  p(terminal, pl)
  p(terminal, upper(pl))
  p(terminal, lower("ŻÓŁW ĄĘ"))
  p(terminal, "żółćżół")
  p(terminal, "żółćżółć")
  p(terminal, "日本語テキスト")
  p(terminal, "😀 emoji 🎉")
  p(terminal, "tab\there \"q\" back\\slash")
  for c in chars("aż€😀")
    p(terminal, c)
  long = twice(twice(twice(twice(pl))))
  p(terminal, long)
  terminal.write(to_string(s15 == s14 + "o") + to_string(s16 == s15) + to_string(s16 != s15) + to_string(s14 < s15) + to_string("ż" > "z") + to_string(long >= pl) + to_string("" < "a") + "\n")
