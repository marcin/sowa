fn slice(text: String, from: Int, to: Int) -> String
  cells = chars(text)
  var out = ""
  var i = from
  while i < to
    out = out + at(cells, i)
    i = i + 1
  return out

fn slice_list(text: String, from: Int, to: Int) -> List<String>
  cells = chars(text)
  var out = []
  var i = from
  while i < to
    out = out + [at(cells, i)]
    i = i + 1
  return out

// Dopisywanie wycinka do niepustego tekstu; koniec to wyrażenie.
fn slice_after(first: String, text: String, from: Int) -> String
  cells = chars(text)
  var out = first
  var i = from
  while i < len(cells)
    out = out + at(cells, i)
    i = i + 1
  return out + "|"

fn slice_lines(text: String, from: Int, to: Int) -> String
  lines = split(text, ",")
  var out = ""
  var i = from
  while i < to
    out = out + at(lines, i)
    i = i + 1
  return out

fn grow(piece: String, count: Int) -> List<String>
  var plain = ""
  var marked = ""
  var numbers = ""
  var i = 0
  while i < count
    plain = plain + piece
    marked = marked + piece + "|"
    numbers = numbers + to_string(i) + ";"
    i = i + 1
  return [plain, marked, numbers]

// Dwa dopisania do tego samego tekstu nie widzą się nawzajem.
fn share(text: String) -> List<String>
  var one = text
  var two = text
  one = one + "1"
  two = two + "2"
  var both = text
  both = both + both
  return [one, two, both, text]

fn order(a: String, b: String) -> String
  var out = ""
  if a < b
    out = out + "<"
  if a <= b && a >= b
    out = out + "<=>"
  if a > b
    out = out + ">"
  if a == b
    out = out + "=="
  if a != b
    out = out + "!="
  return replace(out, "<=>==", "<=>==")

fn against(text: String) -> List<Bool>
  return [
    text >= "a" && text <= "z" && text != "abcdefghijklmno" && len(text) == 1,
    "a" <= text && "z" >= text && len(text) < 2,
    text == "abcdefghijklmno",
    len(text) > 15 && text > "abcdefghijklmno",
    text > "abcdefghijklmnop",
    "b" < text,
    text != "x"
  ]

fn kind(c: String) -> String
  if c >= "a" && c <= "z" && len(c) == 1
    return "mała"
  match c
    "" => return "pusty"
    "ż" => return "żet"
    "ab" => return "para"
    "ten napis jest długi" => return "długi"
    _ =>
      if c >= "A" && c <= "Z"
        return "wielka"
  if "0" <= c && "9" >= c
    return "cyfra"
  return "inny"

fn kinds(text: String) -> List<String>
  return chars(text).map(c => kind(c))

fn ends(text: String) -> List<Bool>
  cells = chars(text)
  if len(cells) == 0
    return [at(cells, 0) == "a"]
  return [at(cells, 0) == "(", ")" == at(cells, len(cells) - 1), at(cells, 0) == "ż"]

fn cut(text: String, separator: String) -> List<String>
  return split(text, separator)

fn glued(text: String, separator: String) -> List<String>
  parts = split(text, separator)
  var each = ""
  for part in parts
    each = each + "[" + part + "]"
  found = parts.filter(p => p > "az" && len(p) > 1)
  return [
    join(parts, separator), join(parts, "--"), join(parts, ""), to_string(len(parts)), join(parts.reverse(), separator),
    join(parts.map(p => "[" + p + "]"), ""), join(found, "+")
  ]

fn replace(text: String, old: String, new: String) -> String
  return join(split(text, old), new)

// Lista znaków, do której trafia dłuższy napis i znak spoza ASCII.
fn mixed(text: String) -> List<String>
  cells = chars(text)
  var out = cells
  out = out + [text]
  out = out + ["ą"]
  return out + cells

fn same(a: List<String>, b: List<String>) -> Bool
  return a == b

fn tidy(text: String) -> List<String>
  return [trim(text), lower(text), upper(text), drop_prefix(text, " "), remove(text, " ")]

fn has(text: String, part: String) -> List<Bool>
  return [contains(text, part), starts_with(text, part)]

fn codes(text: String) -> String
  cells = chars(text)
  return at(cells, 0) + char(63) + at(cells, 1) + char(33)

fn last_char(text: String) -> String
  cells = chars(text)
  last = at(cells, len(cells) - 1)
  return last

fn listed(text: String, x: String) -> List<Bool>
  cells = chars(text)
  return [contains(cells, x), contains(split(text, ""), x) || x == "", contains([text, "q"], x), contains(cells.map(c => c), x)]

fn numbers(xs: List<Int>, x: Int) -> List<Bool>
  return [contains(xs, x), contains(xs.map(y => y * 10), x)]

fn small_parts(text: String) -> List<String>
  var n = 0
  var m = 0
  if only_digits(text)
    n = 0 - 9007199254740991
    m = len(text) * 7
  return [remove(text, "-"), remove(text, ""), drop_prefix(text, "1"), remove(text, text), to_string(text), to_string(n), "" + to_string(m)]

// Koniec pętli zależy od wyniku, więc to nie jest zwykły wycinek.
fn endless(text: String, from: Int) -> String
  cells = chars(text)
  var out = ""
  var i = from
  while i < len(cells) + len(out) - len(out)
    out = out + at(cells, i)
    i = i + 1
  return out + char(33)

fn swapped(text: String, a: String, b: String) -> String
  return join(split(text, a), b)
