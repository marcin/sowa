fn answer(command: Command, text: String, headers: Bool, dialect: Dialect) -> String | Failure
  table = read_table(text, dialect)
  first = first_cells(table, dialect)
  // Kolejność błędów jest taka, jak w czytaniu od początku: najpierw nagłówek, potem reszta pliku.
  if table.rows == []
    try check_ending(table)
  match command
    Count =>
      try check_ending(table)
      var count = len(table.rows)
      if headers && count > 0
        count = count - 1
      return to_string(count) + "\t" + to_string(len(first)) + "\n"
    Headers => return header_lines(first)
    Select s =>
      columns = try find_columns(s.columns, first, headers)
      try check_ending(table)
      return select_columns(table, columns, dialect)
    Filter f =>
      column = try find_column(f.column, first, headers)
      try check_ending(table)
      return filter_rows(table, column, f, headers, dialect)
    Stats s =>
      column = try find_column(s.column, first, headers)
      try check_ending(table)
      return "count,sum,min,max,mean,stddev\n" + stats_line(column_numbers(table, column, headers, dialect)) + "\n"

fn check_ending(table: Table) -> Finished | Failure
  match table.ending
    Finished => return Finished
    Unclosed u =>
      return Failed(message: "unclosed quote at line " + to_string(u.line) + ", byte " + to_string(u.byte))

fn first_cells(table: Table, dialect: Dialect) -> List<String>
  if table.rows == []
    return []
  return cells(at(table.rows, 0), dialect).map(c => cell_text(c, dialect.quote))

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

fn filter_rows(table: Table, column: Int(α >= 0), test: Filter, headers: Bool, dialect: Dialect) -> String
  var out = ""
  var is_header = headers
  for row in table.rows
    parts = cells(row, dialect)
    if is_header || passes(cell_text(cell_at(parts, column), dialect.quote), test.operator, test.wanted)
      out = out + row_csv(row, parts, dialect) + "\n"
    is_header = false
  return out

fn row_csv(row: String, parts: List<String>, dialect: Dialect) -> String
  if not contains(row, dialect.quote)
    return row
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

fn column_numbers(table: Table, column: Int(α >= 0), headers: Bool, dialect: Dialect) -> List<Float>
  var out = []
  var is_header = headers
  for row in table.rows
    if not is_header
      match read_number(cell_text(cell_at(cells(row, dialect), column), dialect.quote))
        Float x => out = out + [x]
        NotANumber => out = out
    is_header = false
  return out

fn stats_line(numbers: List<Float>) -> String
  if numbers == []
    return "0,0,,,,"
  first = at(numbers, 0)
  var low = first
  var high = first
  // Suma Neumaiera: lost zbiera cyfry, które giną przy dodawaniu dużej liczby do małej.
  var total = 0.0
  var lost = 0.0
  // Wariancja Welforda, liczona od pierwszej wartości, żeby duże i bliskie sobie liczby nie traciły cyfr.
  var middle = 0.0
  var squares = 0.0
  var count = 0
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
  mean = total / count + lost / count
  results = [total + lost, low, high, mean, sqrt(squares / count)]
  return to_string(count) + "," + join(results.map(x => number_text(x)), ",")
