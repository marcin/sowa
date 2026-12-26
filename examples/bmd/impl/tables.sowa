fn read_header(line: String, separator: String) -> Header | Missing
  if not contains(line, "|")
    return NoMatch
  names = split_row(line)
  if len(names) == 1 && not has_pipe(line)
    return NoMatch
  marks = split_row(separator)
  if len(marks) != len(names)
    return NoMatch
  var cells = []
  for mark in marks
    align = read_align(mark) as Align or return NoMatch
    cells = cells + [Cell(align: align, text: at(names, len(cells)))]
  return Header(cells: cells)

fn read_align(mark: String) -> Align | Missing
  dashes = drop_prefix(mark, ":")
  if remove(dashes, "-") != "" && remove(dashes, "-") != ":" || not starts_with(dashes, "-")
    return NoMatch
  if contains(dashes, ":") && not matches(dashes, "^-+:$")
    return NoMatch
  if contains(dashes, ":")
    if dashes == mark
      return AlignRight
    return AlignCenter
  if dashes == mark
    return NoAlign
  return AlignLeft

fn read_row(line: String, header: List<Cell>) -> List<Cell>(len(α) == len(header))
  texts = split_row(line)
  var cells = []
  for column in header
    if len(cells) < len(texts)
      cells = cells + [column with text: at(texts, len(cells))]
    else
      cells = cells + [column with text: ""]
  return cells

fn has_pipe(line: String) -> Bool
  cells = chars(line)
  return next_pipe(cells, 0) < len(cells)

fn split_row(line: String) -> List<String>
  cells = chars(trim_blanks(line))
  var out = []
  var start = 0
  var end = next_pipe(cells, 0)
  while end < len(cells)
    if end > 0
      out = out + [cell_text(cells, start, end)]
    start = end + 1
    end = next_pipe(cells, start)
  if start < len(cells) || len(out) == 0
    out = out + [cell_text(cells, start, len(cells))]
  return out

fn cell_text(cells: List<String>, start: Int(α >= 0), end: Int) -> String
  var first = start
  while first < end && is_white(at(cells, first))
    first = first + 1
  var last = end
  while last > first && is_white(at(cells, last - 1))
    last = last - 1
  text = slice(cells, first, last)
  if not contains(text, "|")
    return text
  // Z `\|` zostaje `|`. Dwa ukośniki znaczą `\`, więc `\\|` się nie zmienia.
  var out = []
  var escaped = false
  for c in chars(text)
    if c == "|" && escaped
      out = replace_last(out, c)
    else
      out = out + [c]
    escaped = c == "\\" && not escaped
  return join(out, "")

fn replace_last(cells: List<String>, c: String) -> List<String>
  return chars(slice(cells, 0, len(cells) - 1) + c)

// Pierwszy od start znak `|`, który dzieli wiersz, albo koniec wiersza.
fn next_pipe(cells: List<String>, start: Int(α >= 0)) -> Int(α >= 0)
  var i = start
  while i < len(cells)
    while i < len(cells) && not is_row_mark(at(cells, i))
      i = i + 1
    c = cell(cells, i)
    if c == "|"
      return i
    if c == "`"
      i = after_code(cells, i)
    else
      i = i + 2
  return len(cells)

fn is_row_mark(c: String) -> Bool
  return c == "|" || c == "\\" || c == "`"

// Numer znaku za kodem w odwróconych apostrofach albo za samymi apostrofami, gdy nic ich nie zamyka.
fn after_code(cells: List<String>, start: Int(α >= 0)) -> Int(α > start)
  size = run_length(cells, start, "`")
  var i = start + size
  while i < len(cells)
    while i < len(cells) && at(cells, i) != "`"
      i = i + 1
    other = run_length(cells, i, "`")
    if other == size
      return i + other
    i = i + other
  return start + size
