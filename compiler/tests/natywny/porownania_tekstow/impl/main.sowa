fn main(terminal: Terminal)
  for s in ["", "a", "z", "~", "aa", "zz", "`", "ż", "żółć", "{", "abcdefghijklmno", "abcdefghijklmnop", "zbyt długi tekst na jedną wartość", "aż do końca wiersza, także długi", "🙂", " "]
    terminal.write(right(s) + " " + left(s) + " " + joined(s) + " " + fields(Pair(a: s, b: "z")) + "\n")

fn right(s: String) -> String
  var out = ""
  if s < "a"
    out = out + "1"
  else
    out = out + "0"
  if s <= "a"
    out = out + "1"
  else
    out = out + "0"
  if s > "a"
    out = out + "1"
  else
    out = out + "0"
  if s >= "a"
    out = out + "1"
  else
    out = out + "0"
  if s == "a"
    out = out + "1"
  else
    out = out + "0"
  if s != "a"
    out = out + "1"
  else
    out = out + "0"
  if s < "z"
    out = out + "1"
  else
    out = out + "0"
  if s <= "z"
    out = out + "1"
  else
    out = out + "0"
  if s > "z"
    out = out + "1"
  else
    out = out + "0"
  if s >= "z"
    out = out + "1"
  else
    out = out + "0"
  if s == "z"
    out = out + "1"
  else
    out = out + "0"
  if s != "z"
    out = out + "1"
  else
    out = out + "0"
  if s < "~"
    out = out + "1"
  else
    out = out + "0"
  if s <= "~"
    out = out + "1"
  else
    out = out + "0"
  if s > "~"
    out = out + "1"
  else
    out = out + "0"
  if s >= "~"
    out = out + "1"
  else
    out = out + "0"
  if s == "~"
    out = out + "1"
  else
    out = out + "0"
  if s != "~"
    out = out + "1"
  else
    out = out + "0"
  if s == "" || s > "" || s < "\n"
    out = out + "p"
  return out

fn left(s: String) -> String
  var out = ""
  if "a" < s
    out = out + "1"
  else
    out = out + "0"
  if "a" <= s
    out = out + "1"
  else
    out = out + "0"
  if "a" > s
    out = out + "1"
  else
    out = out + "0"
  if "a" >= s
    out = out + "1"
  else
    out = out + "0"
  if "a" == s
    out = out + "1"
  else
    out = out + "0"
  if "a" != s
    out = out + "1"
  else
    out = out + "0"
  if "z" < s
    out = out + "1"
  else
    out = out + "0"
  if "z" <= s
    out = out + "1"
  else
    out = out + "0"
  if "z" > s
    out = out + "1"
  else
    out = out + "0"
  if "z" >= s
    out = out + "1"
  else
    out = out + "0"
  if "z" == s
    out = out + "1"
  else
    out = out + "0"
  if "z" != s
    out = out + "1"
  else
    out = out + "0"
  if "" != s && "ż" > s
    out = out + "n"
  return out

fn joined(s: String) -> String
  var out = ""
  for c in chars(s)
    out = c + out
  for c in chars(s)
    if c + "x" > "b"
      out = out + c
    if trim(s) + c >= "c"
      out = out + "."
  return out

fn fields(p: Pair) -> String
  if p.a < "m" && p.b > p.a
    return p.a + "<"
  if p.a >= "z"
    return p.b + p.a
  return "-"
