type Node
  desc
    Kawałek akapitu i numer tego, który stoi przed nim, albo -1.
    Odnośnik wskazuje na kawałek sprzed swojego `[`, więc opis znika z akapitu bez kopiowania reszty.

  piece: Piece
  before: Int

type Bracket
  desc
    Otwarty `[` albo `![`. node to numer jego kawałka, a had_link mówi, czy stał przed nim odnośnik.
    outer to numer nawiasu dookoła niego albo -1.

  image: Bool
  start: Int(α >= 0)
  node: Int
  outer: Int
  had_link: Bool

type Step
  desc
    Kawałek jako HTML i bez znaczników oraz numer znaku za nim. link: to adres `<...>`.
    unclosed to otwarcie, np. `<!--`, którego zamknięcia nie ma do końca tekstu, albo pusty tekst.

  html: String
  alt: String
  end: Int
  link: Bool
  unclosed: String

fn to_inline(text: String, definitions: List<Definition>) -> Inline
  cells = chars(text)
  var nodes = []
  var brackets = []
  // Numer ostatniego otwartego nawiasu albo -1.
  var open = -1
  var has_link = false
  // Otwarcia, których zamknięcia nie ma dalej w tekście, więc następne takie same już go nie szukają.
  var unclosed = []
  // Gotowy tekst za ostatnim kawałkiem.
  var html = ""
  var alt = ""
  // Znaki od from do i nie trafiły jeszcze do gotowego tekstu.
  var from = 0
  var i = plain_end(cells, 0)
  while i < len(cells)
    c = at(cells, i)
    if (c == "!" && cell(cells, i + 1) != "[") || (c == "]" && open < 0)
      i = plain_end(cells, i + 1)
    else
      text_before = slice(cells, from, text_end(cells, from, i))
      html = html + text_before
      alt = alt + text_before
      if c == "[" || c == "!"
        image = c == "!"
        nodes = add_node(nodes, Markup(html: html, alt: alt))
        if image
          html = "!["
          i = i + 1
        else
          html = "["
        node = len(nodes)
        nodes = add_node(nodes, Plain(text: html))
        outer = open
        open = len(brackets)
        brackets = brackets + [Bracket(image: image, start: i, node: node, outer: outer, had_link: has_link)]
        has_link = false
        html = ""
        alt = ""
        i = i + 1
      else if c == "]"
        bracket = at(brackets, open)
        open = bracket.outer
        nodes = add_node(nodes, Markup(html: html, alt: alt))
        // Odnośnik nie może leżeć w odnośniku, ale może leżeć w opisie obrazu.
        match target_after(cells, bracket, i, has_link, definitions)
          Destination d =>
            var pieces = pieces_after(nodes, bracket.node)
            // Opis odrzuconego odnośnika trafia na stronę bez zmian, razem z adresami `<...>`.
            if is_safe_url(d.target.url)
              pieces = without_links(pieces)
            inside = join_pieces(pieces)
            before = at(nodes, bracket.node).before
            nodes = nodes + [Node(piece: link_piece(inside, d.target, bracket.image), before: before)]
            has_link = bracket.had_link || not bracket.image
            html = ""
            alt = ""
            i = d.end
          NoMatch =>
            has_link = has_link || bracket.had_link
            html = "]"
            alt = "]"
            i = i + 1
      else if c == "*" || c == "_" || c == "~"
        run = read_run(cells, i)
        i = i + run.size
        if run.opens || run.closes
          nodes = add_node(add_node(nodes, Markup(html: html, alt: alt)), run)
          html = ""
          alt = ""
        else
          mark = slice(cells, i - run.size, i)
          html = html + mark
          alt = alt + mark
      else
        step = read_step(cells, i, unclosed)
        i = step.end
        if step.unclosed != ""
          unclosed = unclosed + [step.unclosed]
        if step.link && open >= 0
          nodes = add_node(add_node(nodes, Markup(html: html, alt: alt)), AutoLink(html: step.html, alt: step.alt))
          html = ""
          alt = ""
        else
          html = html + step.html
          alt = alt + step.alt
      from = i
      i = plain_end(cells, i)
  last = slice(cells, from, len(cells))
  if len(nodes) == 0
    return Inline(html: html + last, alt: alt + last)
  return join_pieces(pieces_after(add_node(nodes, Markup(html: html + last, alt: alt + last)), -1))

// Pierwszy od start znak, na którym trzeba się zatrzymać, albo koniec tekstu.
fn plain_end(cells: List<String>, start: Int(α >= 0)) -> Int
  var i = start
  while i < len(cells) && is_plain(at(cells, i))
    i = i + 1
  return i

// Znak, który niczego nie zaczyna ani nie kończy, a w HTML-u wygląda tak samo.
fn is_plain(c: String) -> Bool
  match c
    "[" => return false
    "]" => return false
    "!" => return false
    "*" => return false
    "_" => return false
    "~" => return false
    "`" => return false
    "<" => return false
    ">" => return false
    "&" => return false
    "\"" => return false
    "'" => return false
    "\\" => return false
    "\n" => return false
    _ => return c != char(0)

fn add_node(nodes: List<Node>, piece: Piece) -> List<Node>
  before = len(nodes) - 1
  return nodes + [Node(piece: piece, before: before)]

// Kawałki akapitu od ostatniego wstecz aż do numeru stop, już bez niego, w kolejności czytania.
fn pieces_after(nodes: List<Node>, stop: Int) -> List<Piece>
  var pieces = []
  var i = len(nodes) - 1
  while i > stop
    node = at(nodes, i)
    pieces = pieces + [node.piece]
    i = node.before
  return pieces.reverse()

// Adres `<...>` w opisie odnośnika jest zwykłym tekstem.
fn without_links(pieces: List<Piece>) -> List<Piece>
  var out = []
  for piece in pieces
    match piece
      AutoLink a => out = out + [Markup(html: a.alt, alt: a.alt)]
      _ => out = out + [piece]
  return out

fn target_after(
  cells: List<String>,
  bracket: Bracket,
  close: Int(α >= 0),
  has_link: Bool,
  definitions: List<Definition>,
) -> Destination | Missing
  if has_link && not bracket.image
    return NoMatch
  next = cell(cells, close + 1)
  if next == "("
    match inline_target(cells, close + 1)
      Destination d => return d
      NoMatch => return named_target(cells, bracket.start, close, close + 1, definitions)
  if next == "["
    match label_end(cells, close + 1)
      Int end => return named_target(cells, close + 1, end, end + 1, definitions)
      NoMatch =>
        if cell(cells, close + 2) == "]"
          return named_target(cells, bracket.start, close, close + 3, definitions)
  return named_target(cells, bracket.start, close, close + 1, definitions)

fn named_target(
  cells: List<String>,
  start: Int(α >= 0),
  close: Int,
  end: Int,
  definitions: List<Definition>,
) -> Destination | Missing
  if len(definitions) == 0 || label_end(cells, start) != close
    return NoMatch
  target = find_target(definitions, slice(cells, start + 1, close)) as Target or return NoMatch
  return Destination(target: target, end: end)

fn link_piece(inside: Inline, target: Target, image: Bool) -> Markup
  if not is_safe_url(target.url)
    if image
      return Markup(html: inside.alt, alt: inside.alt)
    return Markup(html: inside.html, alt: inside.alt)
  var title = ""
  match target.title
    Titled t =>
      title = " title=\"" + escape(t.text) + "\""
    Untitled =>
      title = ""
  url = escape(target.url)
  if image
    return Markup(html: "<img src=\"" + url + "\" alt=\"" + inside.alt + "\"" + title + ">", alt: inside.alt)
  return Markup(html: "<a href=\"" + url + "\"" + title + ">" + inside.html + "</a>", alt: inside.alt)

// Odstępy przed końcem linii znikają.
fn text_end(cells: List<String>, from: Int(α >= 0), i: Int(α >= 0)) -> Int(α >= 0)
  var end = i
  if at(cells, i) == "\n"
    while end > from && is_edge(at(cells, end - 1))
      end = end - 1
  return end

fn is_edge(c: String) -> Bool
  return is_white(c) || c == char(11)

fn read_step(cells: List<String>, i: Int(α >= 0), unclosed: List<String>) -> Step
  match at(cells, i)
    "`" => return code_step(cells, i, unclosed)
    "<" => return angle_step(cells, i, unclosed)
    "&" =>
      match char_reference(cells, i)
        Reference r => return text_step(r.text, r.end)
        NoMatch => return text_step("&", i + 1)
    "\\" =>
      next = cell(cells, i + 1)
      if next == "\n"
        return line_break(i + 2)
      if is_punctuation(next)
        return text_step(next, i + 2)
      return text_step("\\", i + 1)
    "\n" =>
      if i >= 2 && at(cells, i - 1) == " " && at(cells, i - 2) == " "
        return line_break(i + 1)
      return text_step("\n", i + 1)
    _ => return text_step(at(cells, i), i + 1)

fn text_step(text: String, end: Int) -> Step
  html = escape(text)
  return Step(html: html, alt: html, end: end, link: false, unclosed: "")

fn line_break(end: Int) -> Step
  return Step(html: "<br>\n", alt: "\n", end: end, link: false, unclosed: "")

fn code_step(cells: List<String>, i: Int(α >= 0), unclosed: List<String>) -> Step
  size = run_length(cells, i, "`")
  start = i + size
  ticks = slice(cells, i, start)
  if contains(unclosed, ticks)
    return text_step(ticks, start)
  var end = start
  while end < len(cells)
    while end < len(cells) && at(cells, end) != "`"
      end = end + 1
    other = run_length(cells, end, "`")
    if other == size
      code = escape(code_text(slice(cells, start, end)))
      return Step(html: "<code>" + code + "</code>", alt: code, end: end + size, link: false, unclosed: "")
    end = end + other
  return text_step(ticks, start) with unclosed: ticks

// Jedna spacja z każdej strony pozwala zapisać kod, który zaczyna się od apostrofu.
fn code_text(raw: String) -> String
  text = join(split(raw, "\n"), " ")
  if not starts_with(text, " ") || trim(text) == ""
    return text
  cells = chars(text)
  if at(cells, len(cells) - 1) != " "
    return text
  return slice(cells, 1, len(cells) - 1)

fn angle_step(cells: List<String>, i: Int(α >= 0), unclosed: List<String>) -> Step
  match angle_link(cells, i)
    Step s => return s
    NoMatch =>
      opening = far_opening(cells, i)
      if contains(unclosed, opening)
        return text_step("<", i + 1)
      match html_tag_end(cells, i)
        Int end => return Step(html: escape(slice(cells, i, end)), alt: "", end: end, link: false, unclosed: "")
        NoMatch => return text_step("<", i + 1) with unclosed: opening

// Otwarcie, którego zamknięcie może leżeć dowolnie daleko, albo pusty tekst.
fn far_opening(cells: List<String>, i: Int(α >= 0)) -> String
  next = cell(cells, i + 1)
  if next == "?"
    return "<?"
  if next != "!"
    return ""
  if stands_at(cells, i + 2, "--")
    return "<!--"
  if stands_at(cells, i + 2, "[CDATA[")
    return "<![CDATA["
  if is_letter(cell(cells, i + 2))
    return "<!"
  return ""

fn angle_link(cells: List<String>, i: Int(α >= 0)) -> Step | Missing
  var end = i + 1
  while end < len(cells) && is_url_char(at(cells, end))
    end = end + 1
  if cell(cells, end) != ">"
    return NoMatch
  inner = slice(cells, i + 1, end)
  url = angle_url(inner) as String or return NoMatch
  // W adresie `\` jest zwykłym znakiem, ale `&amp;` już nie.
  text = escape(decode(inner))
  link = link_piece(Inline(html: text, alt: text), Target(url: decode(url), title: Untitled), false)
  return Step(html: link.html, alt: text, end: end + 1, link: true, unclosed: "")

// Znak o numerze 0 zamienia się w wyniku w U+FFFD, więc nie kończy adresu.
fn is_url_char(c: String) -> Bool
  return (c > " " && c != "<" && c != ">") || c == char(0)

fn decode(text: String) -> String
  return unescape(chars(join(split(text, "\\"), "\\\\")))
