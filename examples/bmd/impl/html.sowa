fn to_html(markdown: String) -> String
  document = read_document(markdown)
  events = document.events
  definitions = document.definitions
  tags = paragraph_tags(events)
  var paragraphs = len(tags)
  // Dotychczasowe nagłówki: identyfikator bez numeru, numer albo 0 i cały identyfikator.
  var bases = []
  var numbers = []
  var used = []
  var previous = Rule
  var out = ""
  var i = 0
  while i < len(events)
    event = at(events, i)
    match event
      Heading h =>
        base = slug(h.text)
        var id = base
        var number = 0
        // Powtórzone base jest też w used, więc zwykle wystarcza jedno szukanie.
        if base != "" && contains(used, base)
          number = free_number(base, last_number(base, bases, numbers) + 1, used)
          id = numbered(base, number)
        bases = bases + [base]
        numbers = numbers + [number]
        used = used + [id]
        out = out + heading_html(h, id, definitions)
      Paragraph p =>
        paragraphs = paragraphs - 1
        last = i + 1 >= len(events) || at(events, i + 1) == ItemEnd
        out = out + paragraph_html(p.text, at(tags, paragraphs), last, definitions)
      _ =>
        out = out + event_html(event, previous, definitions)
    previous = event
    i = i + 1
  return out

type Level
  desc Dokument, lista albo cytat. in_tags: akapity dostają tu <p>. outer to numer poziomu, w którym ten leży.

  in_tags: Bool
  outer: Int

// Czy akapit dostaje <p>, od ostatniego akapitu do pierwszego. W zwartej liście nie dostaje,
// a czy lista jest zwarta, wiadomo dopiero na jej końcu.
fn paragraph_tags(events: List<Event>) -> List<Bool>
  var levels = [Level(in_tags: true, outer: 0)]
  var level = 0
  var out = []
  var i = len(events)
  while i > 0
    i = i - 1
    match at(events, i)
      Paragraph => out = out + [at(levels, level).in_tags]
      ListEnd list =>
        levels = levels + [Level(in_tags: list.loose, outer: level)]
        level = len(levels) - 1
      QuoteEnd =>
        levels = levels + [Level(in_tags: true, outer: level)]
        level = len(levels) - 1
      ListStart => level = at(levels, level).outer
      QuoteStart => level = at(levels, level).outer
      _ => level = level
  return out

fn heading_html(heading: Heading, id: String, definitions: List<Definition>) -> String
  name = "h" + to_string(heading.level)
  html = to_inline(heading.text, definitions).html + "</" + name + ">\n"
  if id == ""
    return "<" + name + ">" + html
  return "<" + name + " id=\"" + id + "\">" + html

fn paragraph_html(text: String, in_tags: Bool, last: Bool, definitions: List<Definition>) -> String
  html = to_inline(text, definitions).html
  if in_tags
    return "<p>" + html + "</p>\n"
  if last
    return html
  return html + "\n"

fn event_html(event: Event, previous: Event, definitions: List<Definition>) -> String
  match event
    QuoteStart => return "<blockquote>\n"
    QuoteEnd => return "</blockquote>\n"
    ListStart list => return list_start(list)
    ListEnd list =>
      if list.ordered
        return "</ol>\n"
      return "</ul>\n"
    ItemStart => return "<li>"
    ItemEnd => return "</li>\n"
    TaskBox task =>
      if task.done
        return "<input type=\"checkbox\" disabled checked> "
      return "<input type=\"checkbox\" disabled> "
    Rule => return "<hr>\n"
    CodeStart code => return "<pre><code" + language(code.info) + ">"
    CodeLine line => return text_line(line.text, previous is CodeStart)
    CodeEnd => return "</code></pre>\n"
    HtmlStart => return "<p>"
    HtmlLine line => return text_line(line.text, previous == HtmlStart)
    HtmlEnd => return "</p>\n"
    TableStart table =>
      return "<table>\n<thead>\n" + row_html(table.header, "th", definitions) + "</thead>\n"
    TableRow row =>
      html = row_html(row.cells, "td", definitions)
      if previous is TableStart
        return "<tbody>\n" + html
      return html
    TableEnd =>
      if previous is TableStart
        return "</table>\n"
      return "</tbody>\n</table>\n"
    _ => return ""

fn list_start(list: ListStart) -> String
  if not list.ordered
    return "<ul>\n"
  if list.number == 1
    return "<ol>\n"
  return "<ol start=\"" + to_string(list.number) + "\">\n"

fn text_line(line: String, first: Bool) -> String
  if first
    return escape(line)
  return "\n" + escape(line)

fn language(info: String) -> String
  word = first_word(unescape(chars(info)))
  if word == ""
    return ""
  return " class=\"language-" + escape(word) + "\""

fn first_word(text: String) -> String
  var out = []
  for c in chars(text)
    if not is_white(c)
      out = out + [c]
    else if len(out) > 0
      return join(out, "")
  return join(out, "")

fn row_html(cells: List<Cell>, tag: String, definitions: List<Definition>) -> String
  var out = "<tr>\n"
  for c in cells
    out = out + "<" + tag + align_html(c.align) + ">" + to_inline(c.text, definitions).html + "</" + tag + ">\n"
  return out + "</tr>\n"

fn align_html(align: Align) -> String
  match align
    NoAlign => return ""
    AlignLeft => return " style=\"text-align: left\""
    AlignRight => return " style=\"text-align: right\""
    AlignCenter => return " style=\"text-align: center\""

fn heading_id(text: String, bases: List<String>, used: List<String>) -> String
  base = slug(text)
  count = len(bases.filter(b => b == base))
  if base == "" || (count == 0 && not contains(used, base))
    return base
  return numbered(base, free_number(base, max_int(count, 1), used))

fn numbered(base: String, number: Int) -> String
  return base + "-" + to_string(number)

fn free_number(base: String, start: Int, used: List<String>) -> Int
  var number = start
  while contains(used, numbered(base, number))
    number = number + 1
  return number

// Numer ostatniego nagłówka z tym base albo 0. Mniejsze numery są już zajęte.
fn last_number(base: String, bases: List<String>, numbers: List<Int>) -> Int
  var i = len(bases) - 1
  while i >= 0
    if at(bases, i) == base
      return at(numbers, i)
    i = i - 1
  return 0

fn max_int(a: Int, b: Int) -> Int
  if a > b
    return a
  return b

fn slug(text: String) -> String
  var out = []
  var dash = false
  for c in chars(text)
    if is_alnum(c) || c == "_"
      if dash
        out = out + ["-"]
      out = out + [lower(c)]
      dash = false
    else if (is_gap(c) || c == "-") && len(out) > 0
      dash = true
  return join(out, "")
