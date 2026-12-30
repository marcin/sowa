fn find_columns(list: String, names: List<String>, headers: Bool) -> List<Int(α >= 0)> | Failure
  items = try read_list(list)
  if items == []
    return Failed(message: "empty column name in selector ''")
  var out = []
  for item in items
    if starts_with(item, "\"")
      out = out + [try find_name(cell_text(item, "\""), names, headers)]
    else
      out = out + [try find_item(item, on_one_line(list), names, headers)]
  return out

// Lista to jeden wiersz CSV, ale bez pobłażania dla źle postawionych cudzysłowów.
fn read_list(list: String) -> List<String> | Failure
  rows = read_table(list, comma()).rows
  var row = list
  if rows != []
    row = at(rows, 0)
  items = cells(row, comma())
  shown = " column selector '" + on_one_line(list) + "'"
  for item in items
    if contains(item, "\"")
      kind = quoted_text(item, "\"")
      if kind is NotClosed
        return Failed(message: "unclosed quote in" + shown)
      if kind is NotQuoted && starts_with(item, "\"")
        return Failed(message: "text after closing quote in" + shown)
      if kind is NotQuoted
        return Failed(message: "unescaped quote in" + shown + " (wrap in '\"' and double inner '\"')")
  if row != list
    return Failed(message: "unquoted line break in" + shown + " (wrap multiline names in '\"')")
  return items

fn find_column(selector: String, names: List<String>, headers: Bool) -> Int(α >= 0 && α < len(names)) | Failure
  return find_item(selector, selector, names, headers)

// Nazwa z dokładnie takimi spacjami jest ważniejsza niż ta bez nich.
fn find_item(item: String, shown: String, names: List<String>, headers: Bool) -> Int(α >= 0 && α < len(names)) | Failure
  token = trim_spaces(item)
  if headers && token != item
    match find_name(item, names, headers)
      Int i => return i
      Failed => return find_trimmed(token, shown, names, headers)
  return find_trimmed(token, shown, names, headers)

fn find_trimmed(token: String, shown: String, names: List<String>, headers: Bool) -> Int(α >= 0 && α < len(names)) | Failure
  if token == ""
    return Failed(message: "empty column name in selector '" + shown + "'")
  return find_token(token, names, headers)

fn find_token(token: String, names: List<String>, headers: Bool) -> Int(α >= 0 && α < len(names)) | Failure
  if not only_digits(token)
    return find_name(token, names, headers)
  digits = drop_zeros(token)
  if digits == ""
    return Failed(message: "column indices are 1-based (got 0)")
  if len(digits) > 20 || (len(digits) == 20 && digits > "18446744073709551615")
    return Failed(message: "column index '" + token + "' is too large")
  // Numer, który nie mieści się w Int, tym bardziej nie mieści się w tabeli.
  index = (parse_int(digits) as Int or 0) - 1
  return index as Int(α >= 0 && α < len(names)) or
    return Failed(message: "column index " + digits + " out of range " + range_text(len(names)))

fn range_text(count: Int) -> String
  if count == 0
    return "(0 columns)"
  return "(1..=" + to_string(count) + ")"

fn find_name(name: String, names: List<String>, headers: Bool) -> Int(α >= 0 && α < len(names)) | Failure
  if not headers
    return Failed(message: "cannot reference column '" + on_one_line(name) + "' by name with --no-headers")
  var i = 0
  for other in names
    if other == name
      return i
    i = i + 1
  return Failed(message: "no column named '" + on_one_line(name) + "'")

// Tylko spacje: tabulator zostaje, bo może należeć do nazwy.
fn trim_spaces(text: String) -> String
  var out = ""
  var spaces = ""
  for letter in chars(text)
    if letter == " "
      spaces = spaces + letter
    else
      if out != ""
        out = out + spaces
      out = out + letter
      spaces = ""
  return out

fn on_one_line(text: String) -> String
  var out = text
  for pair in [["\\", "\\\\"], ["\t", "\\t"], ["\n", "\\n"], ["\r", "\\r"]]
    out = join(split(out, at(pair, 0)), at(pair, 1))
  return out
