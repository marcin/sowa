desc
  Lekser: z tekstu pliku robi tokeny, także `Indent` i `Dedent` z wcięć. Zasady:

  - w nawiasach nowa linia nic nie znaczy, chyba że linia kończy się `=>`: wtedy pod spodem jest blok lambdy
    z wcięciem, który kończy się linią o mniejszym wcięciu (np. `)`),
  - linia zaczynająca się od `|`, `->`, `==`, `!=` albo `&&` jest ciągiem poprzedniej,
  - `desc`, `doc`, `why` i `test` na początku linii to tekst dosłowny do końca linii (samo `desc` bierze linie
    z większym wcięciem),
  - html"..." w jednej linii kończy się na `"` poza `{}`, a html" na końcu linii kończy się linią, która po wcięciu
    zaczyna się od `"`.

type Open = Bottom | OpenBlock(indent: Int, first: Bool, lambda: Bool, under: Open) | OpenBracket(mark: String, under: Open)
  desc Otwarte bloki i nawiasy, od ostatniego. first: blok, od którego zaczyna się lambda albo plik.

type Lexer
  cells: List<String>
  file: String
  tests: Bool
  first_id: Int
  pos: Int
  line: Int
  fresh: Bool
  tokens: List<Token>
  open: Open

type TextAt
  text: String
  pos: Int

fn lex(source: String, file: String, first_line: Int, first_id: Int, tests: Bool) -> Source | Diag
  cells = chars(source)
  bottom = OpenBlock(indent: 0, first: true, lambda: false, under: Bottom)
  var s = Lexer(cells: cells, file: file, tests: tests, first_id: first_id, pos: 0, line: first_line, fresh: true, tokens: [], open: bottom)
  while s.pos < len(cells)
    if s.fresh
      s = try start_line(s)
    else
      s = try step(s)
  return finish(s)

fn finish(s: Lexer) -> Source | Diag
  var open = s.open
  var depth = 0
  while open is not Bottom
    match open
      OpenBlock b =>
        if not b.first
          depth = depth + 1
        open = b.under
      OpenBracket b => return lex_error(s, "niezamknięty nawias `" + b.mark + "`")
      Bottom => return Source(tokens: s.tokens, file: s.file)
  var done = s
  if len(s.tokens) > 0 && not ends_with(s, Newline)
    done = push(done, Newline, "")
  while depth > 0
    done = push(done, Dedent, "")
    depth = depth - 1
  done = push(done, End, "")
  return Source(tokens: done.tokens, file: done.file)

fn step(s: Lexer) -> Lexer | Diag
  c = cell(s.cells, s.pos)
  if c == " " || c == "\r"
    return s with pos: s.pos + 1
  if c == "\n"
    return s with pos: s.pos + 1, line: s.line + 1, fresh: true
  if c == "\t"
    return lex_error(s, "tabulator: Sowa używa spacji")
  if c == "/" && cell(s.cells, s.pos + 1) == "/"
    return s with pos: line_end(s.cells, s.pos)
  if is_letter(c) || c == "_"
    return word(s)
  if is_digit(c)
    return number(s)
  if c == "\""
    text = try quoted(s, s.pos + 1)
    return add(s, Quoted, text.text, text.pos)
  return mark(s, c)

// Początek linii: wcięcie, nowe i zamknięte bloki, opis. Pustą linię i sam komentarz pomija.
fn start_line(s: Lexer) -> Lexer | Diag
  cells = s.cells
  start = skip_spaces(cells, s.pos)
  indent = start - s.pos
  c = cell(cells, start)
  if c == "\t"
    return lex_error(s, "tabulator: Sowa używa spacji")
  if c == "" || c == "\n" || c == "\r" || (c == "/" && cell(cells, start + 1) == "/")
    end = line_end(cells, start)
    if end == len(cells)
      return s with pos: end
    return s with pos: end + 1, line: s.line + 1
  begun = s with pos: start, fresh: false
  if begun.open is OpenBracket
    if not ends_with_mark(begun, "=>")
      return begun
    block = OpenBlock(indent: indent, first: true, lambda: true, under: begun.open)
    return note(push((begun with open: block), Indent, ""), indent)
  if len(begun.tokens) > 0 && continues(cells, start)
    return begun
  placed = try indent_to(end_line(begun), indent)
  if placed.open is OpenBracket
    return placed
  return note(placed, indent)

fn continues(cells: List<String>, pos: Int) -> Bool
  c = cell(cells, pos)
  next = cell(cells, pos + 1)
  return c == "|" || (c == "-" && next == ">") || ((c == "=" || c == "!") && next == "=") || (c == "&" && next == "&")

fn indent_to(s: Lexer, indent: Int) -> Lexer | Diag
  match s.open
    OpenBlock b =>
      if indent > b.indent
        inner = OpenBlock(indent: indent, first: false, lambda: b.lambda, under: s.open)
        return push((s with open: inner), Indent, "")
      return leave_to(s, indent)
    _ => return s

fn leave_to(s: Lexer, indent: Int) -> Lexer | Diag
  match s.open
    OpenBlock b =>
      if indent == b.indent
        return s
      if indent > b.indent || (b.first && not b.lambda)
        return lex_error(s, "niespójne wcięcie")
      left = push((s with open: b.under), Dedent, "")
      // Po bloku lambdy reszta linii należy do nawiasu, np. `)`.
      if b.first
        return left
      return leave_to(left, indent)
    _ => return s

fn note(s: Lexer, indent: Int) -> Lexer
  line = s.line
  c = cell(s.cells, s.pos)
  if c == "d" || c == "w" || (c == "t" && s.tests && indent == 0)
    for word in ["desc", "doc", "why", "test"]
      after = s.pos + len(word)
      if stands_at(s.cells, s.pos, word) && contains(["", " ", "\n"], cell(s.cells, after))
        end = line_end(s.cells, after)
        text = trimmed(s.cells, after, end)
        if text == "" && word == "desc"
          return long_note((s with pos: end), indent)
        return push_note((s with pos: end), word, text, 1, line)
  return s

// `desc` w kilku liniach: bierze linie z większym wcięciem. s.pos stoi na końcu linii.
fn long_note(s: Lexer, indent: Int) -> Lexer
  cells = s.cells
  var lines = []
  var count = 0
  var pos = s.pos
  while pos < len(cells)
    start = skip_spaces(cells, pos + 1)
    end = line_end(cells, start)
    text = trimmed(cells, start, end)
    if text != "" && start - pos - 1 > indent
      count = count + 1
    else if text != "" || not goes_on(cells, end, indent)
      return push_long_note(s, lines, count, pos)
    lines = lines + [text]
    pos = end
  return push_long_note(s, lines, count, pos)

fn push_long_note(s: Lexer, lines: List<String>, count: Int, pos: Int) -> Lexer
  text = chars(join(lines, "\n"))
  var written = 1
  if count > 1
    written = count
  first_line = s.line
  moved = s with pos: pos, line: first_line + len(lines)
  return push_note(moved, "desc", trimmed(text, 0, len(text)), written, first_line)

fn push_note(s: Lexer, word: String, text: String, lines: Int, first_line: Int) -> Lexer
  token = Token(kind: Note(word: word, lines: lines), text: text, line: first_line, end: s.line, id: s.first_id + s.pos)
  return s with tokens: s.tokens + [token]

// Czy po pustej linii, która kończy się w miejscu end, opis ma jeszcze tekst.
fn goes_on(cells: List<String>, end: Int, indent: Int) -> Bool
  var pos = end
  while pos < len(cells)
    start = skip_spaces(cells, pos + 1)
    if start >= len(cells)
      return false
    if cell(cells, start) != "\n"
      return start - pos - 1 > indent
    pos = start
  return false

fn word(s: Lexer) -> Lexer | Diag
  var pos = s.pos
  var text = ""
  var c = cell(s.cells, pos)
  while c != "" && (c == "_" || is_letter_or_digit(c))
    text = text + c
    pos = pos + 1
    c = cell(s.cells, pos)
  if text == "html" && c == "\""
    return markup(s, pos + 1)
  return add(s, Word, text, pos)

fn number(s: Lexer) -> Lexer | Diag
  cells = s.cells
  var end = skip_digits(cells, s.pos)
  whole = text_between(cells, s.pos, end)
  next = cell(cells, end + 1)
  fraction = cell(cells, end) == "."
  if fraction && (next == "" || not (next == "_" || is_letter_or_digit(next)))
    return lex_error(s, "po kropce musi być cyfra: " + whole + ".0")
  decimal = fraction && is_digit(next)
  if decimal
    end = skip_digits(cells, end + 1)
  after = cell(cells, end)
  if after == "_" || (after != "" && is_letter(after))
    return lex_error(s, "liczbę pisze się dziesiętnie, np. 255 albo 0.001; nie ma zapisu 0x, 1e3 ani 1_000")
  if decimal
    text = text_between(cells, s.pos, end)
    return add(s, Decimal, text, end)
  value = parse_int(whole) as Int or return lex_error(s, "za duża liczba (największy Int to 9007199254740991)")
  return add(s, Whole(value: value), to_string(value), end)

fn mark(s: Lexer, c: String) -> Lexer | Diag
  after = s.pos + 1
  double = c + cell(s.cells, after)
  if contains(["==", "!=", "<=", ">=", "=>", "->", "&&", "||"], double)
    return add(s, Mark, double, after + 1)
  if c == "(" || c == "[" || c == "{"
    opened = OpenBracket(mark: c, under: s.open)
    return add((s with open: opened), Mark, c, after)
  if c == ")" || c == "]" || c == "}"
    closed = try close(s, c)
    return add(closed, Mark, c, after)
  if contains([",", ".", ":", "=", "+", "-", "*", "/", "%", "<", ">", "|"], c)
    return add(s, Mark, c, after)
  return lex_error(s, "nieznany znak `" + c + "`" + sign_hint(c))

fn sign_hint(c: String) -> String
  match c
    "&" => return "; bity liczy bit_and(a, b), a warunki łączy `&&`"
    "^" => return "; xor bitowy to bit_xor(a, b)"
    "~" => return "; negację bitów robi bit_xor(x, maska)"
    "!" => return "; przeczenie to `not`"
    _ => return ""

fn close(s: Lexer, c: String) -> Lexer | Diag
  inner = close_line(s)
  match inner.open
    OpenBracket b =>
      if contains(["()", "[]", "{}"], b.mark + c)
        return inner with open: b.under
      return lex_error(inner, "niepasujący nawias `" + c + "`")
    _ => return lex_error(inner, "niepasujący nawias `" + c + "`")

// Nawias zamknięty w linii bloku lambdy zamyka też ten blok.
fn close_line(s: Lexer) -> Lexer
  match s.open
    OpenBlock b =>
      if b.lambda
        return close_lambda(end_line(s))
      return s
    _ => return s

fn close_lambda(s: Lexer) -> Lexer
  match s.open
    OpenBlock b =>
      left = push((s with open: b.under), Dedent, "")
      if b.first
        return left
      return close_lambda(left)
    _ => return s

fn quoted(s: Lexer, start: Int) -> TextAt | Diag
  cells = s.cells
  var pos = start
  var text = ""
  while pos < len(cells) && at(cells, pos) != "\n"
    c = at(cells, pos)
    if c == "\""
      return TextAt(text: text, pos: pos + 1)
    if c == "\\"
      text = text + escaped(cell(cells, pos + 1))
      pos = pos + 2
    else
      text = text + c
      pos = pos + 1
  return lex_error(s, "niezamknięty tekst")

fn escaped(c: String) -> String
  match c
    "n" => return "\n"
    "t" => return "\t"
    "r" => return "\r"
    _ => return c

// html"...": start to miejsce po cudzysłowie.
fn markup(s: Lexer, start: Int) -> Lexer | Diag
  cells = s.cells
  id = s.first_id + s.pos + 1
  end = line_end(cells, start)
  if trimmed(cells, start, end) == ""
    return long_markup(s, end, id)
  last = try markup_end(s, start)
  pieces = try split_markup(s, cells_between(cells, start, last), s.line, id)
  return add(s, Markup(pieces: pieces), "", last + 1)

fn markup_end(s: Lexer, start: Int) -> Int | Diag
  cells = s.cells
  var depth = 0
  var pos = start
  while pos < len(cells) && at(cells, pos) != "\n"
    c = at(cells, pos)
    if c == "\"" && depth == 0
      return pos
    if c == "{"
      depth = depth + 1
    else if c == "}" && depth > 0
      depth = depth - 1
    else if c == "\""
      // Tekst w wyrażeniu może mieć klamry.
      pos = skip_quoted(cells, pos + 1)
      if cell(cells, pos) == "\n"
        return lex_error(s, "niezamknięty tekst")
    pos = pos + 1
  return lex_error(s, "niezamknięty literał html\"")

fn skip_quoted(cells: List<String>, start: Int) -> Int
  var pos = start
  while pos < len(cells) && cell(cells, pos) != "\"" && cell(cells, pos) != "\n"
    pos = pos + 1
  return pos

// Kilka linii, aż do tej, która po wcięciu zaczyna się od `"`. Wspólne wcięcie i odstępy na końcach linii znikają.
fn long_markup(s: Lexer, first_end: Int, id: Int) -> Lexer | Diag
  cells = s.cells
  var lines = []
  var pos = first_end
  var line = s.line
  var margin = -1
  while pos < len(cells)
    line = line + 1
    start = pos + 1
    text = skip_white(cells, start)
    if cell(cells, text) == "\""
      pieces = try split_markup(s, without_margin(cells, lines, margin), s.line + 1, id)
      token = Token(kind: Markup(pieces: pieces), text: "", line: s.line, end: line, id: s.first_id + s.pos)
      return s with tokens: s.tokens + [token], pos: text + 1, line: line
    pos = line_end(cells, start)
    lines = lines + [start]
    size = byte_size(cells, start, text)
    if text < pos && (margin < 0 || size < margin)
      margin = size
  return lex_error(s, "niezamknięty literał html\"")

fn without_margin(cells: List<String>, lines: List<Int>, margin: Int) -> List<String>
  var kept = []
  for start in lines
    var from = start
    var left = margin
    end = line_end(cells, start)
    while left > 0 && from < end
      left = left - byte_size(cells, from, from + 1)
      from = from + 1
    kept = kept + cells_between(cells, from, trimmed_end(cells, from, end)) + ["\n"]
  if len(lines) == 0
    return ["\n"]
  return kept

fn byte_size(cells: List<String>, from: Int, to: Int) -> Int
  return len(to_bytes(text_between(cells, from, to)))

// Dzieli treść html"..." na tekst i wyrażenia w `{}`.
fn split_markup(s: Lexer, cells: List<String>, first_line: Int, id: Int) -> List<Piece> | Diag
  var pieces = []
  var text = ""
  var line = first_line
  var pos = 0
  while pos < len(cells)
    c = cell(cells, pos)
    if c == "{"
      end = code_end(cells, pos + 1)
      if end == len(cells)
        return Diag(file: s.file, line: line, message: "niezamknięte `{` w literale html\"")
      if text != ""
        pieces = pieces + [Plain(text: text)]
        text = ""
      pieces = pieces + [Code(text: trimmed(cells, pos + 1, end), line: line, id: id + pos)]
      pos = end + 1
    else
      if c == "\n"
        line = line + 1
      text = text + c
      pos = pos + 1
  if text != ""
    pieces = pieces + [Plain(text: text)]
  return pieces

fn code_end(cells: List<String>, start: Int) -> Int
  var depth = 1
  var pos = start
  while pos < len(cells)
    c = cell(cells, pos)
    if c == "\""
      pos = pos + 1
      while pos < len(cells) && cell(cells, pos) != "\""
        pos = pos + 1
    else if c == "{"
      depth = depth + 1
    else if c == "}"
      depth = depth - 1
      if depth == 0
        return pos
    if pos < len(cells)
      pos = pos + 1
  return pos

fn push(s: Lexer, kind: TokenKind, text: String) -> Lexer
  token = Token(kind: kind, text: text, line: s.line, end: s.line, id: s.first_id + s.pos)
  return s with tokens: s.tokens + [token]

fn add(s: Lexer, kind: TokenKind, text: String, after: Int) -> Lexer
  return push(s, kind, text) with pos: after

fn end_line(s: Lexer) -> Lexer
  if len(s.tokens) == 0 || ends_with(s, Newline) || ends_with(s, Indent)
    return s
  return push(s, Newline, "")

fn ends_with(s: Lexer, kind: TokenKind) -> Bool
  return len(s.tokens) > 0 && at(s.tokens, len(s.tokens) - 1).kind == kind

fn ends_with_mark(s: Lexer, mark: String) -> Bool
  return ends_with(s, Mark) && at(s.tokens, len(s.tokens) - 1).text == mark

fn lex_error(s: Lexer, message: String) -> Diag
  return Diag(file: s.file, line: s.line, message: message)

fn cell(cells: List<String>, pos: Int) -> String
  if pos < len(cells)
    return at(cells, pos)
  return ""

fn stands_at(cells: List<String>, start: Int, text: String) -> Bool
  var pos = start
  for c in chars(text)
    if cell(cells, pos) != c
      return false
    pos = pos + 1
  return true

fn skip_spaces(cells: List<String>, start: Int) -> Int
  var pos = start
  while cell(cells, pos) == " "
    pos = pos + 1
  return pos

// Odstępy w obrębie linii.
fn skip_white(cells: List<String>, start: Int) -> Int
  var pos = start
  while pos < len(cells) && cell(cells, pos) != "\n" && is_white(cell(cells, pos))
    pos = pos + 1
  return pos

fn skip_digits(cells: List<String>, start: Int) -> Int
  var pos = start
  while pos < len(cells) && is_digit(at(cells, pos))
    pos = pos + 1
  return pos

fn line_end(cells: List<String>, start: Int) -> Int
  var pos = start
  while pos < len(cells) && at(cells, pos) != "\n"
    pos = pos + 1
  return pos

fn trimmed(cells: List<String>, from: Int, to: Int) -> String
  var start = from
  while start < to && is_white(at(cells, start))
    start = start + 1
  return text_between(cells, start, trimmed_end(cells, start, to))

fn trimmed_end(cells: List<String>, from: Int, to: Int) -> Int
  var end = to
  while end > from && is_white(at(cells, end - 1))
    end = end - 1
  return end

fn text_between(cells: List<String>, from: Int, to: Int) -> String
  return join(cells_between(cells, from, to), "")

fn cells_between(cells: List<String>, from: Int, to: Int) -> List<String>
  var part = []
  var pos = from
  while pos < to
    part = part + [at(cells, pos)]
    pos = pos + 1
  return part
