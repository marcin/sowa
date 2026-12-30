fn load_fonts(data: Files) -> Fonts
  return Fonts(
    signs: read_font("FONT8.BIN", data),
    letters: read_font("EGAVGA.BGI", data),
    button: read_font("LITT.CHR", data),
    upright: read_font("LCOM.CHR", data),
  )

fn read_font(name: String, data: Files) -> Bytes
  return data.read_bytes(name) as Bytes or bytes([])

fn dots(draw: Draw, fonts: Fonts) -> Draw
  match draw
    Label l =>
      match l.face
        Small   => return Dots(x: l.x, y: l.y, colour: l.colour, rows: small_rows(l.text, fonts))
        Slim    => return Dots(x: l.x, y: l.y, colour: l.colour, rows: button_rows(l.text, fonts.button))
        Upright => return Dots(x: l.x, y: l.y, colour: l.colour, rows: upright_rows(l.text, fonts.upright))
    _ => return draw

fn small_rows(text: String, fonts: Fonts) -> List<String>
  codes = to_bytes(text)
  var rows = []
  var row = 0
  while row < 8
    var parts = []
    var i = 0
    while i < len(codes)
      parts = parts + [eight_dots(small_byte(at(codes, i), row, fonts))]
      i = i + 1
    rows = rows + [join(parts, "")]
    row = row + 1
  return rows

// Sterownik ma tylko litery, od A w bajcie 4991. Zero rysuje jak O, a resztę znaków daje karta graficzna.
fn small_byte(code: Int, row: Int, fonts: Fonts) -> Int
  if (code >= 65 && code <= 90) || (code >= 97 && code <= 122)
    return at(fonts.letters, 4991 + (code - 65) * 8 + row)
  if code == 48
    return small_byte(79, row, fonts)
  return at(fonts.signs, code * 8 + row)

// Osiem punktów z jednego bajtu; najstarszy bit jest z lewej.
fn eight_dots(byte: Int) -> String
  var out = ""
  var bit = 128
  while bit > 0
    if bit_and(byte, bit) > 0
      out = out + "1"
    else
      out = out + "0"
    bit = bit / 2
  return out

// ---------- czcionki kreskowe ----------

// Mask to prostokąt punktów w jednej liście, wiersz po wierszu.
type Mask
  width: Int
  height: Int
  points: List<String>

fn empty_mask(width: Int, height: Int) -> Mask
  var points = []
  while len(points) < width * height
    points = points + ["0"]
  return Mask(width: width, height: height, points: points)

fn mask_rows(mask: Mask) -> List<String>
  var rows = []
  var row = 0
  while row < mask.height
    var parts = []
    var column = 0
    while column < mask.width
      parts = parts + [at(mask.points, row * mask.width + column)]
      column = column + 1
    rows = rows + [join(parts, "")]
    row = row + 1
  return rows

fn mark(mask: Mask, x: Int, y: Int) -> Mask
  if x < 0 || y < 0 || x >= mask.width || y >= mask.height
    return mask
  return mask with points: replace_at(mask.points, y * mask.width + x, "1")

// Napis na przycisku: kreski z pliku powiększone 5/3 raza, linia bazowa 15 punktów pod górą napisu.
fn button_rows(text: String, font: Bytes) -> List<String>
  var mask = empty_mask(text_width(text, font, 5, 3) + 2, 20)
  var left = 0
  for stroke_set in glyphs(text, font)
    for s in stroke_set.strokes
      mask = line(mask, left + s.x1 * 5 / 3, 15 - s.y1 * 5 / 3, left + s.x2 * 5 / 3, 15 - s.y2 * 5 / 3)
    left = left + stroke_set.width * 5 / 3
  return mask_rows(mask)

// Napis z dołu do góry: powiększony 4/3 raza, linia bazowa 46 punktów od lewej.
fn upright_rows(text: String, font: Bytes) -> List<String>
  length = text_width(text, font, 4, 3)
  var mask = empty_mask(56, length + 2)
  var bottom = length + 1
  for stroke_set in glyphs(text, font)
    for s in stroke_set.strokes
      mask = line(mask, 46 - s.y1 * 4 / 3, bottom - s.x1 * 4 / 3, 46 - s.y2 * 4 / 3, bottom - s.x2 * 4 / 3)
    bottom = bottom - stroke_set.width * 4 / 3
  return mask_rows(mask)

fn text_width(text: String, font: Bytes, times: Int, by: Int(α > 0)) -> Int
  var total = 0
  for glyph in glyphs(text, font)
    total = total + glyph.width * times / by
  return total

type Stroke
  x1: Int
  y1: Int
  x2: Int
  y2: Int

type Glyph
  width: Int
  strokes: List<Stroke>

fn glyphs(text: String, font: Bytes) -> List<Glyph>
  codes = to_bytes(text)
  var out = []
  var i = 0
  while i < len(codes)
    out = out + [read_glyph(font, at(codes, i))]
    i = i + 1
  return out

// Układ pliku CHR opisuje docs/format-plikow.md#czcionki.
fn read_glyph(font: Bytes, code: Int) -> Glyph
  count = word(font, 129)
  number = code - at(font, 132)
  var i = 128 + word(font, 133) + word(font, 144 + 2 * number)
  var strokes = []
  var x = 0
  var y = 0
  while at(font, i) >= 128 || at(font, i + 1) >= 128
    next_x = signed(at(font, i))
    next_y = signed(at(font, i + 1))
    if at(font, i + 1) >= 128
      strokes = strokes + [Stroke(x1: x, y1: y, x2: next_x, y2: next_y)]
    x = next_x
    y = next_y
    i = i + 2
  return Glyph(width: at(font, 144 + 2 * count + number), strokes: strokes)

fn word(font: Bytes, i: Int) -> Int
  return at(font, i) + 256 * at(font, i + 1)

// Siedem młodszych bitów to liczba od -64 do 63.
fn signed(byte: Int) -> Int
  low = byte % 128
  if low > 63
    return low - 128
  return low

// Kreska algorytmem Bresenhama, zawsze z góry na dół, tak jak w bibliotece graph.
fn line(mask: Mask, x1: Int, y1: Int, x2: Int, y2: Int) -> Mask
  if y2 < y1
    return line(mask, x2, y2, x1, y1)
  dx = abs(x2 - x1)
  dy = y2 - y1
  side = if_left(x2 < x1)
  var out = mask
  var x = x1
  var y = y1
  if dx >= dy
    var error = 2 * dy - dx
    while x != x2 + side
      out = mark(out, x, y)
      if error >= 0
        y = y + 1
        error = error - 2 * dx
      error = error + 2 * dy
      x = x + side
  else
    var error = 2 * dx - dy
    while y <= y2
      out = mark(out, x, y)
      if error >= 0
        x = x + side
        error = error - 2 * dy
      error = error + 2 * dx
      y = y + 1
  return out

fn if_left(left: Bool) -> Int
  if left
    return -1
  return 1
