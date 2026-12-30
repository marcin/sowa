fn parse_toml(source: String) -> Map<String, List<TomlEntry>> | TomlError
  var sections = [""]
  var name = ""
  var found = []
  var line = 0
  for raw in split(source, "\n")
    line = line + 1
    text = trim_line(strip_comment(raw))
    if starts_with(text, "[")
      cs = chars(text)
      if at(cs, len(cs) - 1) != "]"
        return BadToml(line: line, message: "niezamknięta nazwa sekcji")
      name = trim(join(slice(cs, 1, len(cs) - 1), ""))
      sections = sections + [name]
    else if text != ""
      key = at(split(text, "="), 0)
      if key == text
        return BadToml(line: line, message: "oczekiwano `klucz = wartość`")
      value = try entry_value(chars(drop_prefix(text, key + "=")), line)
      found = found + [Found(section: name, entry: TomlEntry(key: trim_line(key), value: value, line: line))]
  by_section = group_by(found, f => f.section)
  var out = empty_map()
  for s in sort_by(distinct(sections), s => s)
    match get(by_section, s)
      List fs => out = put(out, s, fs.map(f => f.entry))
      NoKey => out = put(out, s, [])
  return out

type Found
  section: String
  entry: TomlEntry

fn slice(cs: List<String>, start: Int, end: Int) -> List<String>
  var out = []
  var i = start
  while i < end
    out = out + [at(cs, i)]
    i = i + 1
  return out

fn strip_comment(line: String) -> String
  if not contains(line, "#")
    return line
  var out = []
  var in_text = false
  // Znak po ukośniku: `\"` nie kończy tekstu.
  var escaped = false
  for c in chars(line)
    if c == "\"" && not escaped
      in_text = not in_text
    escaped = in_text && c == "\\" && not escaped
    if c == "#" && not in_text
      return join(out, "")
    out = out + [c]
  return join(out, "")

// Wartość i miejsce zaraz za nią.
type Got
  value: TomlValue
  next: Int

fn entry_value(cs: List<String>, line: Int) -> TomlValue | TomlError
  got = try read_value(cs, 0, line)
  if skip(cs, got.next) < len(cs)
    return BadToml(line: line, message: "nadmiarowy tekst po wartości")
  return got.value

fn skip(cs: List<String>, start: Int) -> Int
  var i = start
  while char_at(cs, i) == " "
    i = i + 1
  return i

fn char_at(cs: List<String>, i: Int) -> String
  if i < len(cs)
    return at(cs, i)
  return ""

fn read_value(cs: List<String>, start: Int, line: Int) -> Got | TomlError
  i = skip(cs, start)
  match char_at(cs, i)
    "" => return BadToml(line: line, message: "brak wartości")
    "\"" => return read_text(cs, i + 1, line)
    "[" => return read_list(cs, i + 1, line)
    "{" => return read_table(cs, i + 1, line)
    _ => return read_word(cs, i, line)

fn read_text(cs: List<String>, start: Int, line: Int) -> Got | TomlError
  var out = []
  var i = start
  while i < len(cs)
    c = at(cs, i)
    if c == "\""
      return Got(value: TomlText(text: join(out, "")), next: i + 1)
    if c == "\\"
      out = out + [unescape(char_at(cs, i + 1))]
      i = i + 2
    else
      out = out + [c]
      i = i + 1
  return BadToml(line: line, message: "niezamknięty tekst")

fn unescape(c: String) -> String
  match c
    "n" => return "\n"
    "r" => return char(13)
    "t" => return "\t"
    _ => return c

fn read_list(cs: List<String>, start: Int, line: Int) -> Got | TomlError
  var out = []
  var i = skip(cs, start)
  while char_at(cs, i) != "]"
    got = try read_value(cs, i, line)
    out = out + [got.value]
    i = skip(cs, got.next)
    match char_at(cs, i)
      "," => i = skip(cs, i + 1)
      "]" => i = i
      _ => return BadToml(line: line, message: "oczekiwano `,` albo `]` w liście")
  return Got(value: TomlList(items: out), next: i + 1)

fn read_table(cs: List<String>, start: Int, line: Int) -> Got | TomlError
  var out = []
  var i = skip(cs, start)
  while char_at(cs, i) != "}"
    var name = []
    while i < len(cs) && at(cs, i) != "=" && at(cs, i) != " "
      name = name + [at(cs, i)]
      i = i + 1
    i = skip(cs, i)
    if char_at(cs, i) != "="
      return BadToml(line: line, message: "oczekiwano `=` w tabeli")
    got = try read_value(cs, i + 1, line)
    out = out + [TomlField(name: join(name, ""), value: got.value)]
    i = skip(cs, got.next)
    if char_at(cs, i) == ","
      i = skip(cs, i + 1)
  return Got(value: TomlTable(fields: out), next: i + 1)

fn read_word(cs: List<String>, start: Int, line: Int) -> Got | TomlError
  var i = start
  while i < len(cs) && not contains([",", "}", "]", " "], at(cs, i))
    i = i + 1
  word = join(slice(cs, start, i), "")
  match word
    "true" => return Got(value: TomlBool(value: true), next: i)
    "false" => return Got(value: TomlBool(value: false), next: i)
    _ =>
      match parse_int(drop_prefix(word, "+"))
        Int n => return Got(value: TomlInt(value: n), next: i)
        NotANumber => return BadToml(line: line, message: "nieznana wartość `" + word + "`")

fn section(toml: Map<String, List<TomlEntry>>, name: String) -> List<TomlEntry>
  return get(toml, name) as List<TomlEntry> or []

fn toml_field(value: TomlValue, name: String) -> TomlValue | NoKey
  match value
    TomlTable t =>
      for f in t.fields
        if f.name == name
          return f.value
      return NoKey
    _ => return NoKey

fn toml_text(value: TomlValue, name: String) -> String | NoKey
  match (try toml_field(value, name))
    TomlText t => return t.text
    _ => return NoKey

