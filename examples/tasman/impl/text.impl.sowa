fn load_fonts(data: Files) -> Fonts
  return Fonts(
    small: read_font("male.txt", data),
    slim: read_font("przyciski.txt", data),
    upright: read_font("pionowe.txt", data),
  )

// Format pliku opisuje docs/format-plikow.md#czcionki.
fn read_font(name: String, data: Files) -> Map<String, List<String>>
  var font = empty_map()
  var sign = ""
  var rows = []
  for line in split(data.read(name) as String or "", "\n")
    if starts_with(line, "znak ")
      sign = char(parse_int(at(split(line, " "), 1)) as Int or 32)
      rows = []
    else if line != ""
      rows = rows + [join(split(join(split(line, "."), "0"), "#"), "1")]
      font = put(font, sign, rows)
  return font

fn dots(draw: Draw, fonts: Fonts) -> Draw
  match draw
    Label l =>
      match l.face
        Small   => return Dots(x: l.x, y: l.y, colour: l.colour, rows: text_rows(l.text, fonts.small))
        Slim    => return Dots(x: l.x, y: l.y, colour: l.colour, rows: text_rows(l.text, fonts.slim))
        Upright => return Dots(x: l.x, y: l.y, colour: l.colour, rows: turned_left(text_rows(l.text, fonts.upright)))
    _ => return draw

// Znaku, którego nie ma w pliku, nie widać.
fn text_rows(text: String, font: Map<String, List<String>>) -> List<String>
  var rows = []
  for sign in chars(text)
    rows = beside(rows, get(font, sign) as List<String> or [])
  return rows

fn beside(left: List<String>, right: List<String>) -> List<String>
  if len(left) == 0
    return right
  var rows = left
  var i = 0
  while i < len(left) && i < len(right)
    rows = replace_at(rows, i, at(left, i) + at(right, i))
    i = i + 1
  return rows

// Obrót o ćwierć koła w lewo: ostatnia kolumna staje się pierwszym wierszem.
fn turned_left(rows: List<String>) -> List<String>
  var turned = []
  for row in rows
    signs = chars(row)
    var i = 0
    while i < len(signs)
      sign = at(signs, len(signs) - 1 - i)
      if i < len(turned)
        turned = replace_at(turned, i, at(turned, i) + sign)
      else
        turned = turned + [sign]
      i = i + 1
  return turned
