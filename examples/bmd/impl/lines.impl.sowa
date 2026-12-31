fn cell(cells: List<String>, i: Int(α >= 0)) -> String
  if i < len(cells)
    return at(cells, i)
  return ""

fn slice(cells: List<String>, start: Int(α >= 0), end: Int) -> String
  var out = ""
  var i = start
  while i < end
    out = out + at(cells, i)
    i = i + 1
  return out

fn skip_columns(cells: List<String>, place: Place, most: Int(α >= 0)) -> Place(α.column <= place.column + most)
  var at_char = place.at
  var spare = place.spare
  var left = most
  var going = true
  while going && left > 0
    if spare > 0
      spare = spare - 1
      left = left - 1
    else
      c = cell(cells, at_char)
      if c == " "
        at_char = at_char + 1
        left = left - 1
      else if c == "\t"
        at_char = at_char + 1
        spare = 4 - (place.column + most - left) % 4
      else
        going = false
  return Place(at: at_char, column: place.column + most - left, spare: spare)

fn skip_blank(cells: List<String>, place: Place) -> Place(α.spare == 0)
  var at_char = place.at
  var column = place.column + place.spare
  var c = cell(cells, at_char)
  while c == " " || c == "\t"
    if c == " "
      column = column + 1
    else
      column = column + 4 - column % 4
    at_char = at_char + 1
    c = cell(cells, at_char)
  return Place(at: at_char, column: column, spare: 0)

fn rest(cells: List<String>, place: Place) -> String
  text = slice(cells, place.at, len(cells))
  if place.spare == 0
    return text
  return pad_left("", place.spare, " ") + text

fn is_blank_from(cells: List<String>, start: Int(α >= 0)) -> Bool
  var i = start
  while i < len(cells)
    c = at(cells, i)
    if c != " " && c != "\t"
      return false
    i = i + 1
  return true

fn run_length(cells: List<String>, start: Int(α >= 0), mark: String) -> Int(α >= 0)
  var i = start
  while i < len(cells) && at(cells, i) == mark
    i = i + 1
  return i - start

fn trim_blanks(text: String) -> String
  cells = chars(text)
  var start = 0
  while is_blank(cell(cells, start))
    start = start + 1
  var end = len(cells)
  while end > start && is_blank(at(cells, end - 1))
    end = end - 1
  return slice(cells, start, end)

fn is_blank(c: String) -> Bool
  return c == " " || c == "\t"

fn trim_white(text: String) -> String
  cells = chars(text)
  var start = 0
  while is_white(cell(cells, start))
    start = start + 1
  var end = len(cells)
  while end > start && is_white(at(cells, end - 1))
    end = end - 1
  return slice(cells, start, end)
