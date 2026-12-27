fn ordered(text: String) -> List<String>
  return sort_by(split(text, ","), x => x)

// Pętla idzie po znakach sprzed zmiany napisu.
fn spelled(text: String) -> String
  var rest = text
  var out = ""
  for c in chars(rest)
    rest = rest + c
    out = out + c + "."
  return out + "|" + rest

fn every_second(text: String) -> String
  cells = chars(text)
  var out = ""
  var i = 0
  while i < len(cells)
    out = out + at(cells, i)
    i = i + 2
  return out

fn padded(text: String, width: Int, fill: String) -> String
  return pad_left(text, width, fill)

// Koniec wycinka to pole rekordu, potem suma.
fn copied(cells: List<String>, span: Span) -> String
  var out = ""
  var i = span.from
  while i < span.to
    out = out + at(cells, i)
    i = i + 1
  out = out + "|"
  i = span.from
  while i < span.to + 1
    out = out + at(cells, i)
    i = i + 1
  return out

fn copied_each(text: String, starts: List<Int>) -> List<String>
  cells = chars(text)
  return starts.map(from => pair(cells, from, from + 2))

fn pair(cells: List<String>, from: Int, to: Int) -> String
  var out = ""
  var i = from
  while i < to
    out = out + at(cells, i)
    i = i + 1
  return out

fn signs(text: String) -> List<String>
  cells = chars(text)
  var out = []
  var i = 0
  while i < len(cells)
    out = out + [sign_name(cells, i)]
    i = i + 1
  return out

fn sign_name(cells: List<String>, i: Int) -> String
  match at(cells, i)
    "+" => return "plus"
    "*" => return "gwiazdka"
    "(" => return "nawias"
    ")" => return "nawias"
    _ =>
      if at(cells, i) >= "a" && at(cells, i) <= "z"
        return "litera"
  return "inny"

// Miejsca znaku zapytania.
fn coded(text: String) -> List<Int>
  cells = chars(text)
  var out = []
  var i = 0
  while i < len(cells)
    if at(cells, i) == char(63)
      out = out + [i]
    i = i + 1
  return out

fn held(marks: List<Mark>, sign: String) -> List<Bool>
  return [
    contains(marks, Mark(sign: sign, place: 1)),
    contains(marks, Mark(sign: sign, place: 7)),
    len(marks.filter(m => m.sign == sign)) > 0
  ]

fn picked(words: List<String>, least: Int) -> List<String>
  long = words.filter(w => len(w) >= least)
  return long + [join(long, "")]

fn numbered(text: String) -> List<Int>
  plain = parse_int(text) as Int or 5
  positive = parse_int(text) as Int(α > 0) or 1
  long = parse_int(text) as Int(len(to_string(α)) > 14) or 0
  return [plain, positive, if_long(long), number_or(text)]

fn if_long(n: Int) -> Int
  if n > 0
    return 1
  return 0

fn number_or(text: String) -> Int
  match parse_int(text)
    Int n => return n
    _ => return 0 - 1

// Warunek z błędem (dzielenie przez zero) to warunek niespełniony. Zamiennik może mieć inny typ.
fn typed(text: String, xs: List<Int>, n: Int) -> List<String>
  long = trim(text) as String(len(α) > 2) or "krótki"
  many = xs as List<Int>(len(α) > 1) or []
  small = n as Int(10 / α > 1) or "zero"
  return [long, to_string(len(many)), to_string(small), fits(n), trim(text)]

fn fits(n: Int) -> String
  found = n as Int(10 / α > 1) or return "nie"
  return "tak"

fn first_fit(text: String, limit: Int) -> Int
  return parse_int(text) as Int(α < limit) or -1

// Dopisywanie do ostatnio czytanej zmiennej i pola nie zmienia wcześniejszych kopii.
type Pile
  text: String
  size: Int

fn grown(text: String, count: Int(α >= 0 && α <= 50)) -> List<String>
  dot = text + "."
  var pile = Pile(text: "", size: 0)
  while pile.size < count
    if pile.size > 0
      pile = pile with text: pile.text + ","
    pile = pile with text: pile.text + text, size: pile.size + 1
  before = pile
  var more = before.text
  kept = more
  more = more + ";" + text
  pile = pile with text: pile.text + "!"
  return [dot, kept, more, pile.text]

// Przeskakiwanie znaków: warunek z samego znaku, z funkcji, z literałem po obu stronach.
fn skipped(text: String, start: Int) -> List<Int>
  cells = chars(text)
  var a = start
  while a < len(cells) && is_letter(at(cells, a))
    a = a + 1
  var b = start
  while b < len(cells) && not contains(" \n", at(cells, b))
    b = b + 1
  var c = start
  while c < len(cells) && contains("żółw", at(cells, c))
    c = c + 1
  var d = start
  while d < len(cells) && at(cells, d) > "z"
    d = d + 1
  var e = start
  while e < len(cells) && "," != at(cells, e)
    e = e + 1
  var f = start
  while f < len(cells) && len(at(cells, f)) == 1
    f = f + 1
  return [a, b, c, d, e, f]

fn is_letter(c: String) -> Bool
  return c >= "a" && c <= "z"

fn skipped_words(words: List<String>, start: Int) -> List<Int>
  var a = start
  while a < len(words) && len(at(words, a)) < 4
    a = a + 1
  var b = start
  while b < len(words) && at(words, b) != "x"
    b = b + 1
  return [a, b]

fn skipped_parts(text: String) -> List<Int>
  parts = split(text, ",")
  var a = 0
  while a < len(parts) && at(parts, a) != ""
    a = a + 1
  var b = 0
  while b < len(parts) && len(at(parts, b)) < 2
    b = b + 1
  return [a, b]

// Warunek zależy też od innych zmiennych.
fn skipped_until(text: String, stop: String, most: Int) -> Int
  cells = chars(text)
  var i = 0
  while i < len(cells) && at(cells, i) != stop && i < most
    i = i + 1
  return i

// Dzielenie przez zero w warunku to błąd.
fn broken_skip(text: String) -> Int
  cells = chars(text)
  var i = 0
  while i < len(cells) && 9 / number_or(at(cells, i)) > 0
    i = i + 1
  return i

fn one_sign(text: String) -> List<Bool>
  return [contains(text, "|"), contains(text, "\t"), contains(text, "\n"), contains(text, "~")]

// Wycinek doklejony do pustego i do niepustego napisu.
fn pasted(text: String, from: Int, to: Int) -> List<String>
  cells = chars(text)
  var plain = ""
  var i = from
  while i < to
    plain = plain + at(cells, i)
    i = i + 1
  var marked = "= "
  var j = from
  while j < to
    marked = marked + at(cells, j)
    j = j + 1
  var twice = plain
  var k = from
  while k < to
    twice = twice + at(cells, k)
    k = k + 1
  return [plain, marked, twice]

fn wrong_skips(most: Int) -> Int
  var wrong = 0
  var length = 1
  while length <= most
    if contains(pad_left("", length, "a"), ",")
      wrong = wrong + 1
    var place = 0
    while place < length
      text = pad_left("", place, "a") + "," + pad_left("", length - place - 1, "a")
      cells = chars(text)
      var start = 0
      while start <= place
        if comma_from(cells, start) != place || letters_end(cells, start) != place
          wrong = wrong + 1
        start = start + 1
      if comma_from(cells, start) != length || letters_end(cells, start) != length || not contains(text, ",")
        wrong = wrong + 1
      if len(chars(join(split(text, ","), "ż"))) != length
        wrong = wrong + 1
      place = place + 1
    length = length + 1
  return wrong

fn comma_from(cells: List<String>, start: Int) -> Int
  var i = start
  while i < len(cells) && at(cells, i) != ","
    i = i + 1
  return i

fn letters_end(cells: List<String>, start: Int) -> Int
  var i = start
  while i < len(cells) && is_low_letter(at(cells, i))
    i = i + 1
  return i

fn is_low_letter(c: String) -> Bool
  return c >= "a" && c <= "z"

fn null_marks(text: String) -> List<Bool>
  marked = join(split(text, " "), char(0))
  return [contains(text, char(0)), contains(marked, char(0)), join(split(marked, char(0)), " ") == text]
