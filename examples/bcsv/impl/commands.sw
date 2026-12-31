// Co polecenie wie po przeczytanej części pliku.
type Progress
  reading: Reading
  // Czy był już pierwszy wiersz. To z niego są nazwy kolumn.
  began: Bool
  // Czy wynik jest gotowy, choć plik jeszcze się nie skończył.
  done: Bool
  width: Int
  columns: List<Int(α >= 0)>
  rows: Int
  numbers: Numbers
  // Wynik z tej części pliku. Wcześniejszy jest już wypisany.
  output: String

// Statystyki liczb, które już były.
type Numbers
  count: Int
  first: Float
  low: Float
  high: Float
  // Suma Neumaiera: lost zbiera cyfry, które giną przy dodawaniu dużej liczby do małej.
  total: Float
  lost: Float
  // Wariancja Welforda, liczona od pierwszej wartości, żeby duże i bliskie sobie liczby nie traciły cyfr.
  middle: Float
  squares: Float

fn answer(command: Command, text: String, headers: Bool, dialect: Dialect) -> String | Failure
  work = Work(command: command, source: Stdin, headers: headers, dialect: dialect)
  progress = try add_text(at_start(), text, work)
  return progress.output + try finish(progress, work)

fn read_and_answer(work: Work, terminal: Terminal, files: Files) -> Answer | Failure | ReadError | FileError
  var progress = at_start()
  match work.source
    Stdin =>
      for chunk in terminal.chunks()
        progress = try add_chunk(progress, chunk, work)
        terminal.write(progress.output)
        if progress.done
          return Answered
    InFile f =>
      for chunk in try files.chunks(f.path)
        progress = try add_chunk(progress, chunk, work)
        terminal.write(progress.output)
        if progress.done
          return Answered
  terminal.write(try finish(progress, work))
  return Answered

fn at_start() -> Progress
  return Progress(reading: nothing_read(), began: false, done: false, width: 0, columns: [], rows: 0,
    numbers: no_numbers(), output: "")

fn add_chunk(before: Progress, chunk: Bytes, work: Work) -> Progress | Failure | ReadError
  return add_text(before, to_text(chunk) as String or return NotUtf8, work)

fn add_text(before: Progress, text: String, work: Work) -> Progress | Failure
  reading = read_next(before.reading, text, work.dialect)
  rows = reading.rows
  // Bez wierszy, bo trzymałyby w pamięci cały ten tekst, gdy program czyta już następny.
  var now = before with reading: (reading with rows: []), rows: before.rows + len(rows), output: ""
  if rows == [] || before.done
    return now
  has_header = work.headers && not before.began
  if not before.began
    now = try begin(now, first_cells(rows, work.dialect), work)
  table = Table(rows: rows, ending: Finished)
  // Cudzysłowów zwykle nie ma, a jedno szukanie w całym tekście jest tańsze niż osobne w każdym wierszu.
  // Komórkę otwartą wcześniej też zamyka dopiero cudzysłów w tym tekście.
  quoted = contains(text, work.dialect.quote)
  match work.command
    Count => return now
    Headers => return now
    Select => return now with output: select_columns(table, now.columns, work.dialect)
    Filter f =>
      return now with output: filter_rows(table, at(now.columns, 0), f, has_header, quoted, work.dialect)
    Stats =>
      numbers = column_numbers(table, at(now.columns, 0), has_header, quoted, work.dialect)
      return now with numbers: add_numbers(now.numbers, numbers)

// Pierwszy wiersz. Zła kolumna to błąd od razu, zanim program przeczyta resztę pliku.
fn begin(progress: Progress, names: List<String>, work: Work) -> Progress | Failure
  now = progress with began: true, width: len(names)
  match work.command
    Count => return now
    Headers => return now with done: true, output: header_lines(names)
    Select s => return now with columns: try find_columns(s.columns, names, work.headers)
    Filter f => return now with columns: [try find_column(f.column, names, work.headers)]
    Stats s => return now with columns: [try find_column(s.column, names, work.headers)]

// To, co wiadomo dopiero po całym pliku.
fn finish(progress: Progress, work: Work) -> String | Failure
  if progress.done
    return ""
  try check_ending(progress.reading.ending)
  var now = progress
  if not now.began
    now = try begin(now, [], work)
  match work.command
    Count =>
      var count = now.rows
      if work.headers && count > 0
        count = count - 1
      return to_string(count) + "\t" + to_string(now.width) + "\n"
    Stats => return "count,sum,min,max,mean,stddev\n" + numbers_line(now.numbers) + "\n"
    _ => return ""

fn check_ending(ending: Ending) -> Finished | Failure
  match ending
    Finished => return Finished
    Unclosed u =>
      return Failed(message: "unclosed quote at line " + to_string(u.line) + ", byte " + to_string(u.byte))

fn first_cells(rows: List<String>, dialect: Dialect) -> List<String>
  return cells(at(rows, 0), dialect).map(c => cell_text(c, dialect.quote))

fn header_lines(names: List<String>) -> String
  var out = ""
  var number = 0
  for name in names
    number = number + 1
    out = out + to_string(number) + "\t" + on_one_line(name) + "\n"
  return out

fn select_columns(table: Table, columns: List<Int(α >= 0)>, dialect: Dialect) -> String
  var out = ""
  for row in table.rows
    parts = cells(row, dialect)
    var separator = ""
    for column in columns
      out = out + separator + cell_csv(cell_at(parts, column), dialect)
      separator = dialect.separator
    // Pusta linia znaczyłaby wiersz bez komórek, a tu jest jedna pusta.
    if len(columns) == 1 && cell_text(cell_at(parts, at(columns, 0)), dialect.quote) == ""
      out = out + dialect.quote + dialect.quote
    out = out + "\n"
  return out

fn cell_at(parts: List<String>, column: Int(α >= 0)) -> String
  if column < len(parts)
    return at(parts, column)
  return ""

// Treść jednej komórki wiersza. Wystarczy dojść do niej, a reszty nie trzeba dzielić.
fn one_cell(row: String, column: Int(α >= 0), quoted: Bool, dialect: Dialect) -> String
  if quoted && contains(row, dialect.quote)
    return cell_text(quoted_cell(row, column, dialect), dialect.quote)
  return plain_cell(row, column, dialect)

fn quoted_cell(row: String, column: Int(α >= 0), dialect: Dialect) -> String
  var i = 0
  var cell = ""
  var inside = false
  for piece in split(row, dialect.separator)
    if inside
      if i == column
        cell = cell + dialect.separator + piece
      inside = quoted_text(dialect.quote + piece, dialect.quote) is NotClosed
    else
      if i == column
        cell = piece
      inside = quoted_text(piece, dialect.quote) is NotClosed
    if not inside
      if i == column
        return cell
      i = i + 1
  return cell

fn plain_cell(row: String, column: Int(α >= 0), dialect: Dialect) -> String
  var i = 0
  for piece in split(row, dialect.separator)
    if i == column
      return piece
    i = i + 1
  return ""

fn filter_rows(table: Table, column: Int(α >= 0), test: Filter, headers: Bool, quoted: Bool, dialect: Dialect) -> String
  var out = ""
  var is_header = headers
  for row in table.rows
    if is_header || passes(one_cell(row, column, quoted, dialect), test.operator, test.wanted)
      if quoted && contains(row, dialect.quote)
        out = out + row_csv(cells(row, dialect), dialect) + "\n"
      else
        out = out + row + "\n"
    is_header = false
  return out

fn row_csv(parts: List<String>, dialect: Dialect) -> String
  text = join(parts.map(c => cell_csv(c, dialect)), dialect.separator)
  if text == ""
    return dialect.quote + dialect.quote
  return text

fn passes(text: String, operator: Operator, wanted: String) -> Bool
  match operator
    Equal => return text == wanted
    NotEqual => return text != wanted
    Contains => return contains(text, wanted)
    Greater => return order(text, wanted) == After
    Less => return order(text, wanted) == Before
    GreaterOrEqual =>
      place = order(text, wanted)
      return place == After || place == Same
    LessOrEqual =>
      place = order(text, wanted)
      return place == Before || place == Same

fn order(text: String, wanted: String) -> Order | NotANumber
  if read_number(wanted) is not NotANumber
    return number_order(text, wanted)
  if text < wanted
    return Before
  if text > wanted
    return After
  return Same

fn column_numbers(table: Table, column: Int(α >= 0), headers: Bool, quoted: Bool, dialect: Dialect) -> List<Float>
  var out = []
  var is_header = headers
  for row in table.rows
    if not is_header
      match read_number(one_cell(row, column, quoted, dialect))
        Float x => out = out + [x]
        NotANumber => out = out
    is_header = false
  return out

fn stats_line(numbers: List<Float>) -> String
  return numbers_line(add_numbers(no_numbers(), numbers))

fn no_numbers() -> Numbers
  return Numbers(count: 0, first: 0.0, low: 0.0, high: 0.0, total: 0.0, lost: 0.0, middle: 0.0, squares: 0.0)

fn add_numbers(before: Numbers, numbers: List<Float>) -> Numbers
  if numbers == []
    return before
  var first = before.first
  var low = before.low
  var high = before.high
  if before.count == 0
    first = at(numbers, 0)
    low = first
    high = first
  var count = before.count
  var total = before.total
  var lost = before.lost
  var middle = before.middle
  var squares = before.squares
  for x in numbers
    count = count + 1
    if x < low
      low = x
    if x > high
      high = x
    sum = total + x
    if abs(total) >= abs(x)
      lost = lost + ((total - sum) + x)
    else
      lost = lost + ((x - sum) + total)
    total = sum
    step = (x - first) - middle
    middle = middle + step / count
    squares = squares + step * ((x - first) - middle)
  return Numbers(count: count, first: first, low: low, high: high, total: total, lost: lost, middle: middle,
    squares: squares)

fn numbers_line(n: Numbers) -> String
  if n.count == 0
    return "0,0,,,,"
  mean = n.total / n.count + n.lost / n.count
  results = [n.total + n.lost, n.low, n.high, mean, sqrt(n.squares / n.count)]
  return to_string(n.count) + "," + join(results.map(x => number_text(x)), ",")
