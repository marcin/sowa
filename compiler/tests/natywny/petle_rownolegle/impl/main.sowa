// Pętle, które `sowa build` dzieli między wątki albo łączy w jedną. Wynik ma być taki jak z jednego wątku.

type Row
  name: String
  size: Int

type Reader
  quoted: Bool
  depth: Int
  held: List<String>

type Mark
  kind: String
  line: Int

fn sample(n: Int) -> String
  var out = ""
  var i = 0
  while i < n
    k = (i * 7919 + 13) % 11
    if k == 0
      out = out + "# Tytuł " + to_string(i % 17) + " i coś jeszcze\n"
    else if k == 1
      out = out + "# plain title " + to_string(i % 5) + "\n"
    else if k == 2
      out = out + "\"otwarty, " + to_string(i) + "\n"
    else if k == 3
      out = out + "zamknięty\", koniec " + to_string(i) + "\n"
    else if k == 4
      out = out + "\n"
    else if k == 5
      out = out + "(((" + to_string(i) + "\n"
    else if k == 6
      out = out + ")))" + to_string(i) + "\n"
    else if k == 7
      out = out + "```\n"
    else
      out = out + "a" + to_string(i) + ",b,,żółć " + to_string(i * i) + ",\"c, d\"," + to_string(i % 100) + "." + to_string(i % 7) + "\n"
    i = i + 1
  return out

// Każdy obrót niezależny od innych; listę buduje jedna funkcja, a zużywa druga.
fn rows(text: String) -> List<Row>
  var out = []
  for line in split(text, "\n")
    if not starts_with(line, "#") && line != ""
      out = out + [Row(name: trim(line), size: wide_cells(line))]
  return out

fn show_rows(text: String) -> String
  var out = ""
  var count = 0
  for row in rows(text)
    out = out + row.name + ":" + to_string(row.size) + ";"
    count = count + 1
  return out + to_string(count)

fn wide_cells(row: String) -> Int
  if row == ""
    return 0
  var count = 0
  for cell in split(row, ",")
    if cell != ""
      count = count + 1
  return count

fn empty_cells(row: String, separator: String) -> Int
  var count = 0
  for cell in split(row, separator)
    if cell == ""
      count = count + 1
  return count

fn count_cells(text: String) -> String
  var out = []
  for line in split(text, "\n")
    out = out + [to_string(wide_cells(line)) + empty_cells_text(line)]
  return join(out, " ")

fn empty_cells_text(line: String) -> String
  return "/" + to_string(empty_cells(line, ",")) + "/" + to_string(empty_cells(line, ",,")) + "/" + to_string(empty_cells(line, "ó"))

// Stan zależy od wszystkich wcześniejszych linii, ale zwykle szybko przestaje.
fn read(reader: Reader, line: String) -> Reader
  var quoted = reader.quoted
  var depth = reader.depth
  var held = reader.held
  for c in chars(line)
    if c == "\""
      quoted = not quoted
    else if c == "("
      depth = min_int(depth + 1, 5)
    else if c == ")"
      depth = max_int(depth - 1, 0)
  if quoted
    held = held + [line]
  else
    held = []
  return Reader(quoted: quoted, depth: depth, held: held)

fn min_int(a: Int, b: Int) -> Int
  if a < b
    return a
  return b

fn max_int(a: Int, b: Int) -> Int
  if a > b
    return a
  return b

fn read_all(text: String) -> String
  lines = split(text, "\n")
  var reader = Reader(quoted: false, depth: 0, held: [])
  var marks = []
  var i = 0
  while i < len(lines)
    reader = read(reader, at(lines, i))
    if len(reader.held) > 0
      marks = marks + [Mark(kind: "q" + to_string(len(reader.held)), line: i)]
    if reader.depth > 0
      marks = marks + [Mark(kind: "d" + to_string(reader.depth), line: i)]
    i = i + 1
  return join(marks.map(m => m.kind + "@" + to_string(m.line)), " ")

// Liczba, od której zależą wszystkie następne obroty, więc żaden kawałek nie zgadnie początku.
fn mixed(text: String) -> String
  var hash = 7
  var out = []
  for line in split(text, "\n")
    hash = (hash * 31 + len(line)) % 1000003
    out = out + [to_string(hash)]
  return join(out, " ")

// Numer nagłówka zależy od wcześniejszych z tą samą nazwą.
fn last_number(name: String, names: List<String>, numbers: List<Int>) -> Int
  var i = len(names) - 1
  while i >= 0
    if at(names, i) == name
      return at(numbers, i)
    i = i - 1
  return 0

fn first_place(name: String, names: List<String>) -> Int
  var i = 0
  while i < len(names)
    if at(names, i) == name
      return i
    i = i + 1
  return -1

fn slug(title: String) -> String
  var out = ""
  for c in chars(lower(title))
    if c == " "
      out = out + "-"
    else if c != "#"
      out = out + c
  return out

fn titles(text: String) -> String
  var out = ""
  var names = []
  var numbers = []
  var code = false
  for line in split(text, "\n")
    if starts_with(line, "```")
      code = not code
    else if starts_with(line, "#")
      name = slug(line)
      number = last_number(name, names, numbers) + 1
      place = first_place(name, names)
      names = names + [name]
      numbers = numbers + [number]
      out = out + name + "-" + to_string(number) + "<" + to_string(place) + ">"
      if code
        out = out + "!"
      out = out + "\n"
    else if code
      out = out + "| " + line + "\n"
  return out

fn deep(n: Int) -> Int
  if n == 0
    return 0
  return 1 + deep(n - 1)

fn depths(count: Int) -> String
  var out = []
  var i = 0
  while i < count
    out = out + [to_string(deep(i % 300))]
    i = i + 1
  return join(out, " ")

// Wyjście ze środka pętli.
fn find_line(text: String, wanted: String) -> Int
  var i = 0
  for line in split(text, "\n")
    if contains(line, wanted)
      return i
    i = i + 1
  return -1

fn numbers(text: String) -> List<Float>
  var out = []
  for line in split(text, "\n")
    cells = split(line, ",")
    match parse_float(at(cells, len(cells) - 1))
      NotANumber => out = out + [0.0]
      Float x => out = out + [x]
  return out

fn total(xs: List<Float>) -> Float
  var sum = 0.0
  for x in xs
    sum = sum + x
  return sum

fn digest(text: String) -> String
  bytes = to_bytes(text)
  var hash = 7
  var i = 0
  while i < len(bytes)
    hash = (hash * 131 + at(bytes, i)) % 1000000007
    i = i + 1
  return to_string(len(text)) + " " + to_string(hash)

fn main(terminal: Terminal)
  for n in [0, 1, 3, 40, 3000]
    text = sample(n)
    terminal.write(to_string(n) + ": " + digest(text) + "\n")
    terminal.write("  wiersze " + digest(show_rows(text)) + "\n")
    terminal.write("  komórki " + digest(count_cells(text)) + "\n")
    terminal.write("  stan " + digest(read_all(text)) + "\n")
    terminal.write("  suma " + digest(mixed(text)) + "\n")
    terminal.write("  tytuły " + digest(titles(text)) + "\n")
    terminal.write("  głębokość " + digest(depths(n)) + "\n")
    terminal.write("  miejsce " + to_string(find_line(text, "koniec 2")) + " " + to_string(find_line(text, "brak")) + "\n")
    terminal.write("  liczby " + to_string(total(numbers(text))) + "\n")
  terminal.write(show_rows(sample(12)) + "\n" + count_cells(sample(12)) + "\n" + read_all(sample(24)) + "\n" + titles(sample(30)))
