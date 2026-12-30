type Word
  w: String
  n: Int
  first: Int

fn clean(s: String) -> String
  var out = lower(s)
  for p in [".", ",", "!", "?", ";", ":", "\"", "(", ")", "—"]
    out = remove(out, p)
  return out

fn words(line: String) -> List<String>
  return split(clean(line), " ").filter(w => w != "")

fn caesar(s: String, shift: Int) -> String
  alphabet = chars("aąbcćdeęfghijklłmnńoópqrsśtuvwxyzźż")
  var idx = empty_map()
  var i = 0
  for c in alphabet
    idx = put(idx, c, i)
    i = i + 1
  var out = ""
  for c in chars(s)
    match get(idx, c)
      Int k => out = out + at(alphabet, (k + shift + len(alphabet)) % len(alphabet))
      NoKey => out = out + c
  return out

fn rle(s: String) -> String
  var out = ""
  var prev = ""
  var n = 0
  for c in chars(s)
    if c == prev
      n = n + 1
    else
      if n > 0
        out = out + to_string(n) + prev
      prev = c
      n = 1
  if n > 0
    out = out + to_string(n) + prev
  return out

fn wrap(ws: List<String>, width: Int) -> List<String>
  var lines = []
  var cur = ""
  for w in ws
    if cur == ""
      cur = w
    else if len(cur) + 1 + len(w) <= width
      cur = cur + " " + w
    else
      lines = lines + [cur]
      cur = w
  if cur != ""
    lines = lines + [cur]
  return lines

fn palindrome(w: String) -> Bool
  return join(chars(w).reverse(), "") == w

fn main(terminal: Terminal)
  text = terminal.read()
  match text
    String body =>
      var all = []
      var counts = empty_map()
      for line in split(body, "\n")
        for w in words(line)
          prev = get(counts, w) as Word or Word(w: w, n: 0, first: len(all))
          counts = put(counts, w, prev with n: prev.n + 1)
          all = all + [w]
      top = sort_by(sort_by(values(counts), w => w.first), w => -w.n)
      var i = 0
      for w in top
        if i < 8
          terminal.write(pad_left(w.w, 14, " ") + " " + to_string(w.n) + " " + to_string(w.first) + "\n")
        i = i + 1
      terminal.write("słów " + to_string(len(all)) + ", różnych " + to_string(len(distinct(all))) + ", znaków " + to_string(len(body)) + ", bajtów " + to_string(len(to_bytes(body))) + "\n")
      for l in wrap(all, 30)
        terminal.write("|" + pad_left(l, 30, ".") + "|\n")
      enc = caesar(join(all, " "), 3)
      terminal.write(enc + "\n")
      terminal.write(to_string(caesar(enc, -3) == join(all, " ")) + "\n")
      terminal.write(rle(remove(clean(body), "\n")) + "\n")
      terminal.write(join(distinct(all).filter(w => len(w) > 2 && palindrome(w)), ",") + "\n")
    _ => terminal.write("brak wejścia\n")
