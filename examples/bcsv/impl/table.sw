type Line
  desc Linia pliku i to, czym się skończyła. Ostatnia może nie mieć końca.

  text: String
  break: String

fn comma() -> Dialect
  return Dialect(separator: ",", quote: "\"")

fn read_table(text: String, dialect: Dialect) -> Table
  content = drop_prefix(text, char(65279))
  if not contains(content, dialect.quote) && not contains(content, "\r")
    return Table(rows: plain_rows(content), ending: Finished)
  lines = read_lines(content)
  var rows = []
  // Wiersz, w którym otwarta komórka przeszła do następnej linii.
  var started = ""
  var inside = false
  for line in lines
    if inside
      started = started + line.text
      // Dla dalszego ciągu komórki linia znaczy tyle, co z cudzysłowem na początku.
      inside = ends_inside(dialect.quote + line.text, dialect)
      if inside
        started = started + line.break
      else
        rows = rows + [started]
    else
      if ends_inside(line.text, dialect)
        inside = true
        started = line.text + line.break
      else
        rows = rows + [line.text]
  if not inside
    return Table(rows: rows, ending: Finished)
  parts = cells(started, dialect)
  open = at(parts, len(parts) - 1)
  // Otwarta komórka sięga końca pliku, więc jej początek liczy się od końca.
  return Table(rows: rows, ending: Unclosed(
    line: max_one(line_breaks(content) - line_breaks(open) + 1),
    byte: max_one(len(to_bytes(text)) - len(to_bytes(open)) + 1)))

// Wiersze tekstu bez cudzysłowów i bez \r. Każda linia jest wtedy wierszem, więc nie trzeba do nich zaglądać.
fn plain_rows(text: String) -> List<String>
  lines = split(text, "\n")
  var count = len(lines)
  // Za końcem ostatniej linii nie ma już wiersza.
  if at(lines, count - 1) == ""
    count = count - 1
  var rows = []
  var i = 0
  while i < count
    rows = rows + [at(lines, i)]
    i = i + 1
  return rows

fn line_breaks(text: String) -> Int
  return len(read_lines(text + "x")) - 1

fn max_one(n: Int) -> Int(α >= 1)
  return n as Int(α >= 1) or 1

fn read_lines(text: String) -> List<Line>
  pieces = split(text, "\n")
  var out = []
  var left = len(pieces)
  for piece in pieces
    left = left - 1
    var break = "\n"
    if left == 0
      break = ""
    if contains(piece, "\r")
      out = out + split_returns(piece, break)
    else if left > 0 || piece != ""
      out = out + [Line(text: piece, break: break)]
  return out

// Samo \r też kończy linię, a \r\n to jeden koniec, a nie dwa.
fn split_returns(text: String, last_break: String) -> List<Line>
  pieces = split(text, "\r")
  var out = []
  var left = len(pieces)
  for piece in pieces
    left = left - 1
    if left == 1 && at(pieces, len(pieces) - 1) == ""
      return out + [Line(text: piece, break: "\r" + last_break)]
    if left == 0
      out = out + [Line(text: piece, break: last_break)]
    else
      out = out + [Line(text: piece, break: "\r")]
  return out

fn ends_inside(line: String, dialect: Dialect) -> Bool
  if not contains(line, dialect.quote)
    return false
  parts = cells(line, dialect)
  return quoted_text(at(parts, len(parts) - 1), dialect.quote) is NotClosed

fn cells(row: String, dialect: Dialect) -> List<String>
  if row == ""
    return []
  pieces = split(row, dialect.separator)
  if not contains(row, dialect.quote)
    return pieces
  var out = []
  var open = ""
  var inside = false
  for piece in pieces
    if inside
      open = open + dialect.separator + piece
      inside = quoted_text(dialect.quote + piece, dialect.quote) is NotClosed
    else
      open = piece
      inside = quoted_text(piece, dialect.quote) is NotClosed
    if not inside
      out = out + [open]
  if inside
    out = out + [open]
  return out

// Podział po cudzysłowie zostawia na miejscach nieparzystych to, co w środku,
// a na parzystych to, co na zewnątrz. Podwojony cudzysłów to pusty tekst na zewnątrz.
fn quoted_text(cell: String, quote: String(len(α) == 1)) -> String | CellError
  if not starts_with(cell, quote)
    return NotQuoted
  var text = ""
  var inside = false
  var before = false
  for piece in split(cell, quote)
    if inside
      if before
        text = text + quote
      text = text + piece
      before = true
    else if piece != ""
      return NotQuoted
    inside = not inside
  if not inside
    return NotClosed
  return text

fn cell_text(cell: String, quote: String(len(α) == 1)) -> String
  return quoted_text(cell, quote) as String or cell

fn cell_csv(cell: String, dialect: Dialect) -> String
  q = dialect.quote
  if not contains(cell, q)
    return cell
  match quoted_text(cell, q)
    CellError => return q + join(split(cell, q), q + q) + q
    String text =>
      if contains(text, q) || contains(text, dialect.separator) || contains(text, "\n") || contains(text, "\r")
        return cell
      return text
