type Span
  start: Int
  end: Int
  next: Int

fn inline_target(cells: List<String>, start: Int(α >= 0)) -> Destination | Missing
  url = destination(cells, skip_space(cells, start + 1)) as Span or return NoMatch
  title_start = skip_space(cells, url.next)
  if title_start > url.next
    match quoted(cells, title_start)
      Span title =>
        end = skip_space(cells, title.next)
        if cell(cells, end) != ")"
          return NoMatch
        text = plain(cells, title.start, title.end)
        return Destination(target: Target(url: plain(cells, url.start, url.end), title: Titled(text: text)), end: end + 1)
      NoMatch =>
        if cell(cells, title_start) != ")"
          return NoMatch
  if cell(cells, title_start) != ")"
    return NoMatch
  return Destination(target: Target(url: plain(cells, url.start, url.end), title: Untitled), end: title_start + 1)

fn plain(cells: List<String>, start: Int(α >= 0), end: Int) -> String
  return unescape(chars(slice(cells, start, end)))

fn skip_space(cells: List<String>, start: Int) -> Int
  var i = start
  while is_white(cell(cells, i))
    i = i + 1
  return i

fn destination(cells: List<String>, start: Int) -> Span | Missing
  if start >= len(cells)
    return NoMatch
  if at(cells, start) == "<"
    var i = start + 1
    while cell(cells, i) != ">"
      if i >= len(cells) || at(cells, i) == "<" || at(cells, i) == "\n"
        return NoMatch
      i = i + step(cells, i)
    return Span(start: start + 1, end: i, next: i + 1)
  end = bare_end(cells, start) as Int or return NoMatch
  return Span(start: start, end: end, next: end)

// Znak po `\` nie ma znaczenia specjalnego, więc przeskakuje się go razem z nim.
fn step(cells: List<String>, i: Int) -> Int(α > 0)
  if at(cells, i) == "\\" && is_punctuation(cell(cells, i + 1))
    return 2
  return 1

// Adres bez `<>` kończy się na odstępie albo nawiasie, który zamyka cały odnośnik.
fn bare_end(cells: List<String>, start: Int) -> Int | Missing
  var depth = 0
  var i = start
  while i < len(cells)
    c = at(cells, i)
    if c == "("
      if depth == 32
        return NoMatch
      depth = depth + 1
    else if c == ")"
      if depth == 0
        return i
      depth = depth - 1
    else if (c > char(0) && c <= " ") || c == char(127)
      if depth == 0
        return i
      return NoMatch
    i = i + step(cells, i)
  if depth == 0
    return i
  return NoMatch

fn quoted(cells: List<String>, start: Int) -> Span | Missing
  open = cell(cells, start)
  if open != "\"" && open != "'" && open != "("
    return NoMatch
  var close = open
  if open == "("
    close = ")"
  var i = start + 1
  while i < len(cells)
    c = at(cells, i)
    if c == close
      return Span(start: start + 1, end: i, next: i + 1)
    if c == open
      return NoMatch
    i = i + step(cells, i)
  return NoMatch

fn label_end(cells: List<String>, start: Int(α >= 0)) -> Int | Missing
  var i = start + 1
  var count = 0
  var has_text = false
  while i < len(cells) && count <= 999
    c = at(cells, i)
    if c == "["
      return NoMatch
    if c == "]"
      if has_text
        return i
      return NoMatch
    if not is_gap(c)
      has_text = true
    count = count + step(cells, i)
    i = i + step(cells, i)
  return NoMatch

fn take_definitions(text: String) -> Definitions
  if not starts_with(text, "[")
    return Definitions(found: [], text: text)
  cells = chars(text)
  var found = []
  var i = 0
  var going = true
  while going
    match definition_at(cells, i)
      FoundDefinition d =>
        found = found + [d.definition]
        i = d.end
      NoMatch =>
        going = false
  return Definitions(found: found, text: slice(cells, i, len(cells)))

type FoundDefinition
  definition: Definition
  end: Int

fn definition_at(cells: List<String>, start: Int) -> FoundDefinition | Missing
  if cell(cells, start) != "["
    return NoMatch
  close = label_end(cells, start) as Int or return NoMatch
  if cell(cells, close + 1) != ":"
    return NoMatch
  url = destination(cells, skip_gap(cells, close + 2)) as Span or return NoMatch
  if url.next == skip_gap(cells, close + 2)
    return NoMatch
  label = normal_label(slice(cells, start + 1, close))
  address = plain(cells, url.start, url.end)
  title_start = skip_gap(cells, url.next)
  if title_start > url.next
    match quoted(cells, title_start)
      Span title =>
        if ends_line(cells, title.next)
          text = plain(cells, title.start, title.end)
          return FoundDefinition(
            definition: Definition(label: label, target: Target(url: address, title: Titled(text: text))),
            end: next_line(cells, title.next),
          )
      NoMatch =>
        if not ends_line(cells, url.next)
          return NoMatch
  if not ends_line(cells, url.next)
    return NoMatch
  return FoundDefinition(
    definition: Definition(label: label, target: Target(url: address, title: Untitled)),
    end: next_line(cells, url.next),
  )

fn ends_line(cells: List<String>, start: Int) -> Bool
  c = cell(cells, skip_blanks(cells, start))
  return c == "" || c == "\n"

fn next_line(cells: List<String>, start: Int) -> Int
  end = skip_blanks(cells, start)
  if end < len(cells)
    return end + 1
  return end

fn skip_blanks(cells: List<String>, start: Int) -> Int
  var i = start
  while cell(cells, i) == " " || cell(cells, i) == "\t"
    i = i + 1
  return i

fn find_target(definitions: List<Definition>, label: String) -> Target | Missing
  if len(definitions) == 0
    return NoMatch
  wanted = normal_label(label)
  for d in definitions
    if d.label == wanted
      return d.target
  return NoMatch

fn angle_url(inner: String) -> String | Missing
  if contains(["http://", "https://", "mailto:"], lower(inner))
    return NoMatch
  cells = chars(inner)
  if is_uri(cells)
    return inner
  if is_email(inner)
    return "mailto:" + inner
  return NoMatch

fn is_uri(cells: List<String>) -> Bool
  if not is_letter(cell(cells, 0))
    return false
  var i = 1
  while is_scheme_char(cell(cells, i))
    i = i + 1
  if i < 2 || i > 32 || cell(cells, i) != ":" || len(cells) < 3
    return false
  while i < len(cells)
    c = at(cells, i)
    if (c > char(0) && c <= " ") || c == char(127) || c == "<"
      return false
    i = i + 1
  return true

fn is_scheme_char(c: String) -> Bool
  return is_alnum(c) || c == "+" || c == "." || c == "-"

fn is_email(text: String) -> Bool
  parts = split(text, "@")
  if len(parts) != 2 || at(parts, 0) == ""
    return false
  for c in chars(at(parts, 0))
    if not is_alnum(c) && not contains(".!#$%&'*+/=?^_`{|}~-", c)
      return false
  for name in split(at(parts, 1), ".")
    if not is_host_name(chars(name))
      return false
  return true

fn is_host_name(cells: List<String>) -> Bool
  count = len(cells)
  if count == 0 || count > 63 || not is_alnum(at(cells, 0)) || not is_alnum(at(cells, count - 1))
    return false
  return len(cells.filter(c => not is_alnum(c) && c != "-")) == 0

fn is_safe_url(url: String) -> Bool
  // Przeglądarka pomija znaki sterujące w schemacie, więc tu też nie mogą go ukryć.
  var scheme = []
  for c in chars(url)
    if c == ":"
      return contains(["http", "https", "mailto"], lower(join(scheme, "")))
    if len(scheme) == 0
      if is_letter(c)
        scheme = scheme + [c]
      else if c > " " && c != char(127)
        return true
    else if is_scheme_char(c)
      scheme = scheme + [c]
    else if c >= " " && c != char(127)
      return true
  return true
