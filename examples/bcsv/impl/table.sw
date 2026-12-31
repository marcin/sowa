type Line
  desc Linia pliku i to, czym się skończyła. Ostatnia może nie mieć końca.

  text: String
  break: String

fn comma() -> Dialect
  return Dialect(separator: ",", quote: "\"")

fn read_table(text: String, dialect: Dialect) -> Table
  reading = read_next(nothing_read(), text, dialect)
  return Table(rows: reading.rows, ending: reading.ending)

fn nothing_read() -> Reading
  return Reading(rows: [], ending: Finished, started: [], lines: 0, bytes: 0)

fn read_next(before: Reading, text: String, dialect: Dialect) -> Reading
  var content = text
  if before.bytes == 0
    content = drop_prefix(text, char(65279))
  bytes = before.bytes + len(to_bytes(text))
  var inside = before.started != []
  if not inside && not contains(content, "\r")
    plain = plain_rows(content)
    if not contains(content, dialect.quote) || open_lines(plain, dialect) == 0
      return Reading(rows: plain, ending: Finished, started: [], lines: before.lines + len(plain), bytes: bytes)
  lines = read_lines(content)
  var rows = []
  // Wiersz, w którym otwarta komórka przeszła do następnej linii.
  var started = ""
  for line in lines
    if inside
      started = started + line.text
      // Dla dalszego ciągu komórki linia znaczy tyle, co z cudzysłowem na początku.
      inside = ends_inside(dialect.quote + line.text, dialect)
      if inside
        started = started + line.break
      else
        rows = rows + [started]
        started = ""
    else
      if ends_inside(line.text, dialect)
        inside = true
        started = line.text + line.break
      else
        rows = rows + [line.text]
  var earlier = before.started
  if earlier != [] && rows != []
    rows = replace_at(rows, 0, join(earlier, "") + at(rows, 0))
    earlier = []
  now = Reading(rows: rows, ending: Finished, started: [], lines: before.lines + len(lines), bytes: bytes)
  if not inside
    return now
  return now with ending: open_ending(before, now, earlier != [], started, dialect), started: earlier + [started]

// Gdzie zaczęła się otwarta komórka. Sięga końca tej części, więc jej początek liczy się od końca.
fn open_ending(before: Reading, now: Reading, continued: Bool, started: String, dialect: Dialect) -> Ending
  var row = started
  if continued
    row = dialect.quote + started
  parts = cells(row, dialect)
  if continued && len(parts) == 1
    return before.ending
  open = at(parts, len(parts) - 1)
  return Unclosed(
    line: max_one(now.lines - len(read_lines(open)) + 1),
    byte: max_one(now.bytes - len(to_bytes(open)) + 1))

// Ile linii kończy się w środku komórki. Zwykle żadna, a wtedy każda linia jest wierszem.
fn open_lines(lines: List<String>, dialect: Dialect) -> Int
  var count = 0
  for line in lines
    if ends_inside(line, dialect)
      count = count + 1
  return count

// Linie tekstu bez \r.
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

// Czy linia kończy się w środku komórki. Podział po cudzysłowie daje kawałki na zewnątrz i w środku komórek.
// Cudzysłów otwiera komórkę na początku linii i zaraz za separatorem. Pusty kawałek między cudzysłowami za komórką
// to podwojony cudzysłów, więc komórka trwa dalej.
fn ends_inside(line: String, dialect: Dialect) -> Bool
  if not contains(line, dialect.quote)
    return false
  opening = dialect.separator + dialect.quote
  var inside = false
  var was_inside = true
  for piece in split(line, dialect.quote)
    if inside
      inside = false
      was_inside = true
    else
      inside = (piece == "" && was_inside) || contains(piece + dialect.quote, opening)
      was_inside = false
  return was_inside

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
