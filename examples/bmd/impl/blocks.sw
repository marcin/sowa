type Box
  desc
    Otwarty cytat (mark to `>`) albo element listy (mark to jego znacznik bez numeru).
    width to wcięcie, od którego linia należy do elementu.

  mark: String
  ordered: Bool
  width: Int(α >= 0)
  loose: Bool

type Leaf = NoLeaf | ParagraphLeaf | IndentedLeaf | FenceLeaf(mark: String, size: Int, indent: Int)
  | HtmlLeaf(kind: HtmlBlock) | TableLeaf(header: List<Cell>)
  desc Otwarty blok bez bloków w środku.

type State
  desc
    Co jest otwarte przed następną linią: text to tekst otwartego akapitu, a blanks to puste linie na końcu kodu.
    separated: ostatnia linia była pusta i leżała w liście. empty_item: element listy nie ma jeszcze treści.
    events i definitions to wynik bieżącej linii.

  boxes: List<Box>
  leaf: Leaf
  text: String
  blanks: List<String>
  separated: Bool
  empty_item: Bool
  events: List<Event>
  definitions: List<Definition>

type Line
  desc
    Linia za znacznikami otwartych bloków. count to liczba tych bloków, place to miejsce za znacznikami,
    a first to pierwszy znak, który nie jest odstępem. Od znaku rule_from linia może być kreską, np. `* * *`.

  cells: List<String>
  count: Int(α >= 0)
  place: Place
  first: Place
  rule_from: Int(α >= 0)

fn read_document(markdown: String) -> Document
  lines = read_lines(markdown)
  var count = len(lines)
  // Koniec ostatniej linii nie zaczyna następnej.
  if at(lines, count - 1) == ""
    count = count - 1
  var state = State(
    boxes: [], leaf: NoLeaf, text: "", blanks: [], separated: false, empty_item: false, events: [], definitions: [],
  )
  var events = []
  var definitions = []
  var i = 0
  while i < count
    state = read_line(state, chars(at(lines, i)))
    if len(state.events) > 0
      events = events + state.events
      state = state with events: []
    if len(state.definitions) > 0
      definitions = definitions + state.definitions
      state = state with definitions: []
    i = i + 1
  last = close_boxes(close_leaf(state), 0)
  return Document(events: events + last.events, definitions: definitions + last.definitions)

fn read_lines(markdown: String) -> List<String>
  text = drop_prefix(markdown, char(65279))
  if not contains(text, "\r")
    return split(text, "\n")
  unix = join(split(text, "\r\n"), "\n")
  return split(join(split(unix, "\r"), "\n"), "\n")

fn read_line(state: State, cells: List<String>) -> State
  line = match_boxes(state, cells)
  // Pierwszy znak treści albo pusty tekst, gdy linia jest pusta.
  c = cell(cells, line.first.at)
  if line.count == len(state.boxes)
    match state.leaf
      FenceLeaf fence => return continue_fence(state, line, fence)
      HtmlLeaf html =>
        if c != "" || html.kind != UntilBlankLine
          return continue_html(state, line, html.kind)
      IndentedLeaf =>
        if c == "" || indent(line) >= 4
          return continue_code(state, line)
      ParagraphLeaf =>
        if (c == "-" || c == "=" || c == "|" || c == ":") && indent(line) <= 3
          return below_paragraph(state, line, c)
      _ =>
        if c != ""
          return open_line(state, line)
  if c != ""
    return open_line(state, line)
  closed = close_boxes(close_leaf(state), line.count)
  return closed with separated: in_item(closed)

fn indent(line: Line) -> Int
  return line.first.column - line.place.column

// ---------- które otwarte bloki obejmują linię ----------

fn match_boxes(state: State, cells: List<String>) -> Line
  var place = Place(at: 0, column: 0, spare: 0)
  var count = 0
  for box in state.boxes
    if box.mark == ">"
      mark = skip_columns(cells, place, 3)
      if mark.spare > 0 || cell(cells, mark.at) != ">"
        return new_line(cells, count, place)
      place = after_mark(cells, mark, 1)
    else
      // Element, który zaczął się pustą linią, nie przyjmuje treści po następnej pustej linii.
      if state.separated && state.empty_item && count + 1 == len(state.boxes) && not is_blank_from(cells, place.at)
        return new_line(cells, count, place)
      inside = skip_columns(cells, place, box.width)
      // Pusta linia należy do elementu mimo krótszego wcięcia.
      if inside.column - place.column < box.width && inside.at < len(cells)
        return new_line(cells, count, place)
      place = inside
    count = count + 1
  return new_line(cells, count, place)

fn new_line(cells: List<String>, count: Int(α >= 0), place: Place) -> Line
  return Line(cells: cells, count: count, place: place, first: skip_blank(cells, place), rule_from: rule_start(cells))

fn after_mark(cells: List<String>, mark: Place, size: Int(α >= 0)) -> Place
  return skip_columns(cells, Place(at: mark.at + size, column: mark.column + size, spare: 0), 1)

fn in_item(state: State) -> Bool
  if len(state.boxes) == 0
    return false
  return at(state.boxes, len(state.boxes) - 1).mark != ">"

// ---------- zamykanie ----------

fn emit(state: State, event: Event) -> State
  return state with events: state.events + [event], empty_item: false

fn take_boxes(boxes: List<Box>, count: Int) -> List<Box>
  var out = []
  for box in boxes
    if len(out) < count
      out = out + [box]
  return out

fn close_boxes(state: State, count: Int) -> State
  boxes = state.boxes
  if len(boxes) == count
    return state
  var next = state
  var depth = len(boxes)
  while depth > count
    depth = depth - 1
    box = at(boxes, depth)
    if box.mark == ">"
      next = emit(next, QuoteEnd)
      next = next with separated: false
    else
      next = emit(next, ItemEnd)
      next = emit(next, ListEnd(ordered: box.ordered, loose: box.loose))
  return next with boxes: take_boxes(boxes, count)

fn close_leaf(state: State) -> State
  leaf = state.leaf
  closed = state with leaf: NoLeaf, text: "", blanks: []
  match leaf
    NoLeaf => return closed
    ParagraphLeaf => return finish_paragraph(closed, state.text)
    HtmlLeaf => return emit(closed, HtmlEnd)
    TableLeaf => return emit(closed, TableEnd)
    _ => return emit(closed, CodeEnd)

fn finish_paragraph(state: State, paragraph: String) -> State
  taken = take_definitions(paragraph)
  next = state with definitions: state.definitions + taken.found
  text = trim_end(taken.text)
  if text == ""
    return next
  if next.empty_item && in_item(next)
    match read_task(text)
      Task task => return emit(emit(next, TaskBox(done: task.done)), Paragraph(text: task.text))
      NoMatch => return emit(next, Paragraph(text: text))
  return emit(next, Paragraph(text: text))

type Task
  done: Bool
  text: String

fn read_task(text: String) -> Task | Missing
  if not starts_with(text, "[")
    return NoMatch
  cells = chars(text)
  mark = cell(cells, 1)
  gap = cell(cells, 3)
  if cell(cells, 2) != "]" || (gap != " " && gap != "\t") || (mark != " " && lower(mark) != "x")
    return NoMatch
  return Task(done: mark != " ", text: slice(cells, 4, len(cells)))

// Akapit może zaczynać się od końca strony, więc obcina się tylko jego koniec.
fn trim_end(text: String) -> String
  cells = chars(text)
  var end = len(cells)
  while end > 0 && is_white(at(cells, end - 1))
    end = end - 1
  return slice(cells, 0, end)

// ---------- kod i HTML: treść bez zmian ----------

fn continue_fence(state: State, line: Line, fence: FenceLeaf) -> State
  cells = line.cells
  size = run_length(cells, line.first.at, fence.mark)
  if indent(line) <= 3 && size >= fence.size && is_blank_from(cells, line.first.at + size)
    return close_leaf(state)
  return emit(state, CodeLine(text: rest(cells, skip_columns(cells, line.place, fence.indent))))

fn continue_html(state: State, line: Line, kind: HtmlBlock) -> State
  text = rest(line.cells, line.place)
  next = emit(state, HtmlLine(text: text))
  if html_block_ends(kind, text)
    return close_leaf(next)
  return next

fn continue_code(state: State, line: Line) -> State
  text = rest(line.cells, skip_columns(line.cells, line.place, 4))
  if line.first.at >= len(line.cells)
    return state with blanks: state.blanks + [text], separated: true
  // Puste linie należą do kodu dopiero wtedy, gdy kod po nich wraca.
  blanks = state.blanks
  var next = state with blanks: [], separated: false
  for blank in blanks
    next = emit(next, CodeLine(text: blank))
  return emit(next, CodeLine(text: text))

// ---------- linia pod akapitem: tabela albo nagłówek ----------

fn below_paragraph(state: State, line: Line, mark: String) -> State
  if mark == "=" || contains(state.text, "\n")
    return underline(state, line, mark)
  match read_header(state.text, slice(line.cells, line.first.at, len(line.cells)))
    Header h => return emit(state with leaf: TableLeaf(header: h.cells), TableStart(header: h.cells))
    NoMatch => return underline(state, line, mark)

fn underline(state: State, line: Line, mark: String) -> State
  size = run_length(line.cells, line.first.at, mark)
  if (mark != "=" && mark != "-") || not is_blank_from(line.cells, line.first.at + size)
    return open_line(state, line)
  taken = take_definitions(state.text)
  next = state with leaf: NoLeaf, text: "", definitions: state.definitions + taken.found
  text = trim_end(taken.text)
  if text != "" && mark == "="
    return emit(next, Heading(level: 1, text: text))
  if text != ""
    return emit(next, Heading(level: 2, text: text))
  // Nad kreską były same definicje, więc nie ma czego podkreślić.
  if mark == "-" && size >= 3
    return emit(next, Rule)
  return next with leaf: ParagraphLeaf, text: rest(line.cells, line.first)

// ---------- nowe bloki ----------

type Marker
  mark: String
  ordered: Bool
  number: Int
  size: Int(α > 0)

type Fence
  mark: String
  size: Int(α >= 3)
  info: String

type Opening = OpenText | OpenIndented | OpenQuote | OpenRule | OpenItem(marker: Marker) | OpenFence(fence: Fence)
  | OpenHeading(level: Int, text: String) | OpenHtml(kind: HtmlBlock)

type Position = AtBlock | InParagraph | InLazyParagraph
  desc Czy linia może być dalszym ciągiem akapitu: zwykłym albo leniwym, czyli bez `>` lub wcięcia listy.

fn open_line(state: State, line: Line) -> State
  full = line.count == len(state.boxes)
  opening = read_opening(line, position(state, full))
  if opening == OpenText
    text = rest(line.cells, line.first)
    match state.leaf
      ParagraphLeaf => return state with text: state.text + "\n" + text
      TableLeaf table =>
        if full && has_pipe(text)
          return emit(state, TableRow(cells: read_row(text, table.header)))
      _ => return open_blocks(state, line, opening)
  return open_blocks(state, line, opening)

fn position(state: State, full: Bool) -> Position
  if state.leaf is not ParagraphLeaf
    return AtBlock
  if full
    return InParagraph
  return InLazyParagraph

fn open_blocks(state: State, line: Line, opening: Opening) -> State
  // Następny element listy, która jest już otwarta.
  var peer = false
  match opening
    OpenItem o =>
      peer = line.count < len(state.boxes) && at(state.boxes, line.count).mark == o.marker.mark
    _ => peer = false
  var next = close_leaf(state)
  if peer
    next = close_boxes(next, line.count + 1)
  else
    next = close_boxes(next, line.count)
  if next.separated && in_item(next)
    next = loosen(next)
  if peer
    next = emit(next, ItemEnd)
  // Jedna linia może otworzyć kilka bloków, np. `> - # Tytuł`.
  var here = line
  var what = opening
  while true
    var place = here.place
    match what
      OpenQuote =>
        next = next with boxes: next.boxes + [Box(mark: ">", ordered: false, width: 0, loose: false)]
        next = emit(next, QuoteStart)
        place = after_mark(here.cells, here.first, 1)
      OpenItem o =>
        inside = item_place(here.cells, here.first, o.marker)
        next = open_item(next, o.marker, inside.width + indent(here), peer)
        place = inside.place
      _ => return open_leaf(next, here, what) with separated: false
    peer = false
    here = here with place: place, first: skip_blank(here.cells, place)
    if here.first.at >= len(here.cells)
      return next with separated: false
    what = read_opening(here, AtBlock)
  return next

fn loosen(state: State) -> State
  last = len(state.boxes) - 1
  box = at(state.boxes, last)
  if box.loose
    return state
  return state with boxes: take_boxes(state.boxes, last) + [box with loose: true]

fn open_item(state: State, marker: Marker, width: Int, peer: Bool) -> State
  var next = state
  if peer
    last = len(next.boxes) - 1
    box = at(next.boxes, last)
    if box.width != width
      next = next with boxes: take_boxes(next.boxes, last) + [box with width: width]
  else
    next = next with boxes: next.boxes + [Box(mark: marker.mark, ordered: marker.ordered, width: width, loose: false)]
    next = emit(next, ListStart(ordered: marker.ordered, number: marker.number))
  return emit(next, ItemStart) with empty_item: true

type Inside
  width: Int(α > 0)
  place: Place

// Treść elementu zaczyna się 1-4 kolumny za znacznikiem. Dalej jest to już kod wcięty o 4 kolumny.
fn item_place(cells: List<String>, start: Place, marker: Marker) -> Inside
  after = Place(at: start.at + marker.size, column: start.column + marker.size, spare: 0)
  body = skip_columns(cells, after, 5)
  gap = body.column - after.column
  if gap == 0 || gap > 4 || body.at >= len(cells)
    return Inside(width: marker.size + 1, place: skip_columns(cells, after, 1))
  return Inside(width: marker.size + gap, place: body)

fn open_leaf(state: State, line: Line, opening: Opening) -> State
  match opening
    OpenIndented =>
      code = emit(state with leaf: IndentedLeaf, blanks: [], CodeStart(info: ""))
      return emit(code, CodeLine(text: rest(line.cells, skip_columns(line.cells, line.place, 4))))
    OpenRule => return emit(state, Rule)
    OpenHeading h => return emit(state, Heading(level: h.level, text: h.text))
    OpenFence o =>
      fence = o.fence
      leaf = FenceLeaf(mark: fence.mark, size: fence.size, indent: indent(line))
      return emit(state with leaf: leaf, CodeStart(info: fence.info))
    OpenHtml html =>
      return continue_html(emit(state with leaf: HtmlLeaf(kind: html.kind), HtmlStart), line, html.kind)
    _ => return state with leaf: ParagraphLeaf, text: rest(line.cells, line.first)

fn read_opening(line: Line, where: Position) -> Opening
  if indent(line) >= 4
    if where == AtBlock
      return OpenIndented
    return OpenText
  cells = line.cells
  start = line.first.at
  c = at(cells, start)
  if is_letter(c)
    return OpenText
  match c
    ">" => return OpenQuote
    "#" => return read_heading(cells, start)
    "`" => return read_fence(cells, start, c)
    "~" => return read_fence(cells, start, c)
    "<" =>
      match html_block_start(cells, start, where != AtBlock)
        HtmlBlock kind => return OpenHtml(kind: kind)
        NoMatch => return OpenText
    _ =>
      if start >= line.rule_from && is_rule(cells, start)
        return OpenRule
      marker = read_marker(cells, start) as Marker or return OpenText
      // Pusty element i lista od numeru innego niż 1 nie przerywają akapitu.
      if where == InParagraph && (marker.ordered && marker.number != 1 || is_blank_from(cells, start + marker.size))
        return OpenText
      return OpenItem(marker: marker)

// Pierwszy znak, za którym do końca linii są już tylko odstępy i jeden powtarzany znak `*`, `-` albo `_`.
fn rule_start(cells: List<String>) -> Int(α >= 0)
  var mark = ""
  var i = len(cells)
  while i > 0
    c = at(cells, i - 1)
    if mark == "" && (c == "*" || c == "-" || c == "_")
      mark = c
    if c != mark && c != " " && c != "\t"
      return i
    i = i - 1
  return 0

// Od start są już tylko odstępy i jeden powtarzany znak. Kreska ma ich co najmniej 3.
fn is_rule(cells: List<String>, start: Int(α >= 0)) -> Bool
  var count = 0
  var i = start
  while i < len(cells) && count < 3
    if at(cells, i) == at(cells, start)
      count = count + 1
    i = i + 1
  return count == 3

fn read_marker(cells: List<String>, start: Int(α >= 0)) -> Marker | Missing
  c = at(cells, start)
  if c == "-" || c == "*" || c == "+"
    if ends_marker(cells, start + 1)
      return Marker(mark: c, ordered: false, number: 0, size: 1)
    return NoMatch
  var end = start
  while is_digit(cell(cells, end))
    end = end + 1
  mark = cell(cells, end)
  if end == start || end - start > 9 || (mark != "." && mark != ")") || not ends_marker(cells, end + 1)
    return NoMatch
  number = parse_int(slice(cells, start, end)) as Int or return NoMatch
  return Marker(mark: mark, ordered: true, number: number, size: end + 1 - start)

fn ends_marker(cells: List<String>, i: Int(α >= 0)) -> Bool
  c = cell(cells, i)
  return c == "" || c == " " || c == "\t"

fn read_heading(cells: List<String>, start: Int(α >= 0)) -> Opening
  level = run_length(cells, start, "#")
  if level > 6 || not ends_marker(cells, start + level)
    return OpenText
  // `#` na końcu linii to ozdoba, ale tylko po odstępie.
  text = trim_blanks(slice(cells, start + level, len(cells)))
  inside = chars(text)
  var end = len(inside)
  while end > 0 && at(inside, end - 1) == "#"
    end = end - 1
  if end == 0 || at(inside, end - 1) == " " || at(inside, end - 1) == "\t"
    return OpenHeading(level: level, text: trim_blanks(slice(inside, 0, end)))
  return OpenHeading(level: level, text: text)

fn read_fence(cells: List<String>, start: Int(α >= 0), mark: String) -> Opening
  size = run_length(cells, start, mark)
  info = slice(cells, start + size, len(cells))
  if size < 3 || (mark == "`" && contains(info, "`"))
    return OpenText
  return OpenFence(fence: Fence(mark: mark, size: size, info: info))
