fn html_block_start(cells: List<String>, start: Int(α >= 0), in_paragraph: Bool) -> HtmlBlock | Missing
  next = cell(cells, start + 1)
  if next == "!"
    if stands_at(cells, start + 2, "--")
      return UntilComment
    if stands_at(cells, start + 2, "[CDATA[")
      return UntilCdata
    if is_letter(cell(cells, start + 2))
      return UntilBracket
    return NoMatch
  if next == "?"
    return UntilInstruction
  closing = next == "/"
  name_start = after_slash(start, closing)
  if not is_letter(cell(cells, name_start))
    return NoMatch
  end = name_end(cells, name_start)
  name = lower(slice(cells, name_start, end))
  closed = end == len(cells) || is_gap(at(cells, end)) || at(cells, end) == ">"
  if not closing && is_verbatim(name)
    if closed
      return UntilEndTag
    return NoMatch
  if (closed || stands_at(cells, end, "/>")) && is_block_name(name)
    return UntilBlankLine
  if in_paragraph
    return NoMatch
  after = tag_end(cells, end, closing) as Int or return NoMatch
  if is_blank_from(cells, after)
    return UntilBlankLine
  return NoMatch

fn html_block_ends(kind: HtmlBlock, line: String) -> Bool
  match kind
    UntilEndTag => return has_end_tag(chars(line))
    UntilComment => return contains(line, "-->")
    UntilInstruction => return contains(line, "?>")
    UntilBracket => return contains(line, ">")
    UntilCdata => return contains(line, "]]>")
    UntilBlankLine => return false

fn html_tag_end(cells: List<String>, start: Int(α >= 0)) -> Int(α > start) | Missing
  next = cell(cells, start + 1)
  if next == "!"
    if stands_at(cells, start + 2, "-->")
      return start + 5
    if stands_at(cells, start + 2, "--->")
      return start + 6
    if stands_at(cells, start + 2, "--")
      return end_of(cells, start + 4, "-->")
    if stands_at(cells, start + 2, "[CDATA[")
      return end_of(cells, start + 9, "]]>")
    if is_letter(cell(cells, start + 2))
      return end_of(cells, start + 3, ">")
    return NoMatch
  if next == "?"
    return end_of(cells, start + 2, "?>")
  closing = next == "/"
  name_start = after_slash(start, closing)
  if not is_letter(cell(cells, name_start))
    return NoMatch
  return tag_end(cells, name_end(cells, name_start), closing)

fn after_slash(start: Int, closing: Bool) -> Int
  if closing
    return start + 2
  return start + 1

fn name_end(cells: List<String>, start: Int) -> Int
  var i = start
  while is_alnum(cell(cells, i)) || cell(cells, i) == "-"
    i = i + 1
  return i

// Numer znaku za `>`, licząc od końca nazwy znacznika.
fn tag_end(cells: List<String>, after_name: Int, closing: Bool) -> Int | Missing
  var i = after_name
  while true
    next = skip_gap(cells, i)
    if cell(cells, next) == ">"
      return next + 1
    if closing
      return NoMatch
    if stands_at(cells, next, "/>")
      return next + 2
    if next == i
      return NoMatch
    i = attribute_end(cells, next) as Int or return NoMatch
  return NoMatch

fn attribute_end(cells: List<String>, start: Int) -> Int | Missing
  first = cell(cells, start)
  if not is_letter(first) && first != "_" && first != ":"
    return NoMatch
  var i = start + 1
  while is_alnum(cell(cells, i)) || (cell(cells, i) != "" && contains("_.:-", cell(cells, i)))
    i = i + 1
  equals = skip_gap(cells, i)
  if cell(cells, equals) != "="
    return i
  value = skip_gap(cells, equals + 1)
  quote = cell(cells, value)
  if quote == "\"" || quote == "'"
    return end_of(cells, value + 1, quote)
  i = value
  while i < len(cells) && not contains(" \t\r\n>\"'=<`", at(cells, i))
    i = i + 1
  if i == value
    return NoMatch
  return i

// Numer znaku za najbliższym wystąpieniem mark.
fn end_of(cells: List<String>, start: Int, mark: String) -> Int | Missing
  var i = start
  while i < len(cells)
    if stands_at(cells, i, mark)
      return i + len(mark)
    i = i + 1
  return NoMatch

fn has_end_tag(cells: List<String>) -> Bool
  var i = 0
  while i < len(cells)
    if at(cells, i) == "<" && cell(cells, i + 1) == "/"
      end = name_end(cells, i + 2)
      if cell(cells, end) == ">" && is_verbatim(lower(slice(cells, i + 2, end)))
        return true
    i = i + 1
  return false

fn is_verbatim(name: String) -> Bool
  return contains(["pre", "script", "style", "textarea"], name)

fn is_block_name(name: String) -> Bool
  return contains(split(block_names(), " "), name)

fn block_names() -> String
  return ("address article aside base basefont blockquote body caption center col colgroup dd details dialog dir div dl"
    + " dt fieldset figcaption figure footer form frame frameset h1 h2 h3 h4 h5 h6 head header hr html iframe legend li"
    + " link main menu menuitem nav noframes ol optgroup option p param search section summary table tbody td tfoot th"
    + " thead title tr track ul")
