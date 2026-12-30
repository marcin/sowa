fn read_run(cells: List<String>, start: Int(α >= 0)) -> Run
  mark = at(cells, start)
  size = run_length(cells, start, mark)
  var before = ""
  if start > 0
    before = at(cells, start - 1)
  after = cell(cells, start + size)
  // Ciąg otwiera, gdy przylega do tekstu z prawej, a zamyka, gdy przylega z lewej.
  touches_right = not is_space(after) && (not is_symbol(after) || is_space(before) || is_symbol(before))
  touches_left = not is_space(before) && (not is_symbol(before) || is_space(after) || is_symbol(after))
  if mark != "_"
    return Run(mark: mark, size: size, opens: touches_right, closes: touches_left)
  // `_` w środku słowa, np. w snake_case, niczego nie wyróżnia.
  return Run(
    mark: mark,
    size: size,
    opens: touches_right && (not touches_left || is_symbol(before)),
    closes: touches_left && (not touches_right || is_symbol(after)),
  )

type Opener
  desc
    Ciąg, który czeka na zamknięcie. piece to numer jego kawałka, a left to liczba znaków jeszcze bez pary.
    below to numer ciągu, który leży pod nim na stosie, albo -1.

  run: Run
  piece: Int
  left: Int
  below: Int

type Pair
  desc Otwarcie i zamknięcie wyróżnienia: numery kawałków i liczba znaków zużytych z każdej strony.

  opener: Int
  closer: Int
  size: Int

type Searched
  desc Ciąg tego rodzaju nie znalazł pary na stosie od numeru top w dół.

  kind: Int
  top: Int

fn join_pieces(pieces: List<Piece>) -> Inline
  return with_tags(pieces, find_pairs(pieces))

// Stos to lista, do której się tylko dopisuje: zdjęcie ciągu to przejście do tego, który leży pod nim.
fn find_pairs(pieces: List<Piece>) -> List<Pair>
  var pairs = []
  var openers = []
  var top = -1
  var searched = []
  var number = 0
  for piece in pieces
    match piece
      Run run =>
        kind = closer_kind(run)
        floor = searched_top(searched, kind)
        var left = run.size
        var found = find_opener(openers, top, floor, run, left)
        while found >= 0
          opener = at(openers, found)
          size = pair_size(run.mark, left, opener.left)
          pairs = pairs + [Pair(opener: opener.piece, closer: number, size: size)]
          left = left - size
          top = opener.below
          if opener.left > size
            top = len(openers)
            openers = openers + [opener with left: opener.left - size]
          found = find_opener(openers, top, floor, run, left)
        if run.closes && pair_size(run.mark, left, left) > 0 && top > floor
          searched = searched.filter(s => s.kind != kind) + [Searched(kind: kind, top: top)]
        if run.opens && left > 0
          below = top
          top = len(openers)
          openers = openers + [Opener(run: run, piece: number, left: left, below: below)]
      _ => number = number
    number = number + 1
  return pairs

// Numer najbliższego ciągu, z którym run tworzy parę, albo -1. Od numeru floor w dół pary na pewno nie ma.
fn find_opener(openers: List<Opener>, top: Int, floor: Int, run: Run, left: Int) -> Int
  if not run.closes || pair_size(run.mark, left, left) == 0
    return -1
  var i = top
  while i > floor
    opener = at(openers, i)
    if opener.run.mark == run.mark && pair_size(run.mark, left, opener.left) > 0 && fits(opener.run, run)
      return i
    i = opener.below
  return -1

// Reguła trójki z CommonMark: dzięki niej `*a**b*` to jedno wyróżnienie. Skreśleń nie dotyczy.
fn fits(opener: Run, closer: Run) -> Bool
  if opener.mark == "~" || (not opener.closes && not closer.opens)
    return true
  return (opener.size + closer.size) % 3 != 0 || (opener.size % 3 == 0 && closer.size % 3 == 0)

// Dwa ciągi tego samego rodzaju pasują do tych samych otwarć (zob. fits), więc drugi nie szuka tam, gdzie pierwszy.
fn closer_kind(run: Run) -> Int
  if run.mark == "~"
    return 12
  var kind = run.size % 3
  if run.opens
    kind = kind + 3
  if run.mark == "_"
    kind = kind + 6
  return kind

fn searched_top(searched: List<Searched>, kind: Int) -> Int
  for s in searched
    if s.kind == kind
      return s.top
  return -1

// Ile znaków z każdej strony zużywa para: dwa, jeden albo zero, gdy pary nie ma.
fn pair_size(mark: String, a: Int, b: Int) -> Int(α >= 0)
  if a >= 2 && b >= 2
    return 2
  if a >= 1 && b >= 1 && mark != "~"
    return 1
  return 0

type Waiting
  desc Wyróżnienie, którego zamknięcie jest już zapisane, a otwarcie jeszcze nie. below jak w Opener.

  pair: Pair
  below: Int

// Zapis idzie od końca, bo wyróżnienie zamknięte najdalej otwiera się najwcześniej.
fn with_tags(pieces: List<Piece>, pairs: List<Pair>) -> Inline
  var html = []
  var alt = []
  var waiting = []
  var top = -1
  var last = len(pairs) - 1
  var i = len(pieces) - 1
  while i >= 0
    match at(pieces, i)
      Plain p =>
        text = escape(p.text)
        html = html + [text]
        alt = alt + [text]
      Markup m =>
        html = html + [m.html]
        alt = alt + [m.alt]
      AutoLink a =>
        html = html + [a.html]
        alt = alt + [a.alt]
      Run run =>
        var left = run.size
        while top >= 0 && at(waiting, top).pair.opener == i
          size = at(waiting, top).pair.size
          html = html + ["<" + tag_name(run.mark, size) + ">"]
          left = left - size
          top = at(waiting, top).below
        var closing = []
        while last >= 0 && at(pairs, last).closer == i
          pair = at(pairs, last)
          closing = closing + ["</" + tag_name(run.mark, pair.size) + ">"]
          left = left - pair.size
          below = top
          top = len(waiting)
          waiting = waiting + [Waiting(pair: pair, below: below)]
          last = last - 1
        text = join(split(pad_left("", left, " "), " "), run.mark)
        html = html + [text] + closing
        alt = alt + [text]
    i = i - 1
  return Inline(html: join(html.reverse(), ""), alt: join(alt.reverse(), ""))

fn tag_name(mark: String, size: Int) -> String
  if mark == "~"
    return "del"
  if size == 2
    return "strong"
  return "em"

fn escape(text: String) -> String
  var out = text
  if contains(out, "&")
    out = join(split(out, "&"), "&amp;")
  if contains(out, "<")
    out = join(split(out, "<"), "&lt;")
  if contains(out, ">")
    out = join(split(out, ">"), "&gt;")
  if contains(out, "\"")
    out = join(split(out, "\""), "&quot;")
  if contains(out, "'")
    out = join(split(out, "'"), "&#39;")
  if contains(out, char(0))
    return join(split(out, char(0)), char(65533))
  return out
