type Given
  desc Opcje i zwykłe słowa z argumentów, zanim wiadomo, co razem znaczą.

  delimiter: String | NoValue
  quote: String | NoValue
  tsv: Bool
  no_headers: Bool
  version: Bool
  help: Bool
  words: List<String>
  last_is_literal: Bool

fn read_request(args: List<String>) -> Request | Failure
  given = try read_options(args)
  dialect = try read_dialect(given)
  if given.help
    return ShowHelp
  if given.version
    if len(args) == 1
      return ShowVersion
    return Failed(message: "use --version on its own")
  if given.words == []
    return Failed(message: "missing command (try 'bcsv --help')")
  name = at(given.words, 0)
  if name == "headers" && given.no_headers
    return Failed(message: "'headers' cannot be used with --no-headers")
  file_at = try file_place(name)
  if len(given.words) < file_at
    return Failed(message: missing_words(name))
  if len(given.words) > file_at + 1
    return Failed(message: "unexpected argument '" + at(given.words, file_at + 1) + "' for '" + name + "'")
  command = try read_command(given.words)
  return Work(command: command, source: read_place(given, file_at), headers: not given.no_headers, dialect: dialect)

fn file_place(name: String) -> Int(α >= 1) | Failure
  if name == "count" || name == "headers"
    return 1
  if name == "select" || name == "stats"
    return 2
  if name == "filter"
    return 4
  return Failed(message: "unknown command '" + name + "' (try 'bcsv --help')")

fn missing_words(name: String) -> String
  if name == "select"
    return "'select' requires a column list (e.g. bcsv select 1,3 [FILE])"
  if name == "stats"
    return "'stats' requires COL (e.g. bcsv stats amount [FILE])"
  return "'filter' requires COL OP VAL (e.g. bcsv filter col '==' val [FILE])"

fn read_command(words: List<String>) -> Command | Failure
  name = at(words, 0)
  if name == "count"
    return Count
  if name == "headers"
    return Headers
  if name == "select"
    return Select(columns: at(words, 1))
  if name == "stats"
    return Stats(column: at(words, 1))
  return Filter(column: at(words, 1), operator: try read_operator(at(words, 2)), wanted: at(words, 3))

fn read_operator(text: String) -> Operator | Failure
  if text == "=="
    return Equal
  if text == "!="
    return NotEqual
  if text == "contains"
    return Contains
  if text == ">"
    return Greater
  if text == "<"
    return Less
  if text == ">="
    return GreaterOrEqual
  if text == "<="
    return LessOrEqual
  return Failed(message: "unknown operator '" + text + "' (expected ==, !=, contains, >, <, >=, or <=)")

// Samo `-` to stdin, a po `--` plik o takiej nazwie.
fn read_place(given: Given, file_at: Int(α >= 1)) -> Source
  if len(given.words) == file_at
    return Stdin
  path = at(given.words, file_at)
  if path == "-" && not given.last_is_literal
    return Stdin
  return InFile(path: path)

fn read_dialect(given: Given) -> Dialect | Failure
  quote = try read_mark(given.quote as String or "\"", "quote")
  if given.tsv && given.delimiter is not NoValue
    return Failed(message: "choose either --delimiter or --tsv")
  var separator = "\t"
  if not given.tsv
    separator = try read_mark(given.delimiter as String or ",", "delimiter")
  if separator == quote
    return Failed(message: "delimiter and quote must differ")
  return Dialect(separator: separator, quote: quote)

fn read_mark(text: String, name: String) -> String(len(α) == 1) | Failure
  if text == "\\t" || text == "tab"
    return "\t"
  if len(to_bytes(text)) == 1 && text != "\n" && text != "\r"
    return text as String(len(α) == 1) or return Failed(message: name)
  return Failed(message: name + " must be one byte other than CR or LF (or \\t / tab), got '" + text + "'")

fn read_options(args: List<String>) -> Given | Failure
  var given = Given(delimiter: NoValue, quote: NoValue, tsv: false, no_headers: false, version: false,
    help: false, words: [], last_is_literal: false)
  var waiting = ""
  var literal = false
  for arg in args
    if waiting != ""
      given = try set_mark(given, waiting, arg)
      waiting = ""
    else if literal || len(arg) <= 1 || not starts_with(arg, "-") || is_filter_value(given.words, arg)
      given = given with words: given.words + [arg], last_is_literal: literal
    else if arg == "--"
      literal = true
    else if arg == "--delimiter" || arg == "--quote"
      waiting = drop_prefix(arg, "--")
    else if starts_with(arg, "--")
      given = try read_long(given, arg)
    else
      // Kilka krótkich opcji może stać razem, a znak po -d i -q może być przyklejony: -d;
      var mark = ""
      var glued = ""
      for letter in chars(drop_prefix(arg, "-"))
        if mark != ""
          glued = glued + letter
        else if letter == "d"
          mark = "delimiter"
        else if letter == "q"
          mark = "quote"
        else if letter == "V"
          given = given with version: true
        else if letter == "h"
          given = given with help: true
        else
          return usage_error("unexpected argument '-" + letter + "' found")
      if glued == ""
        waiting = mark
      else
        given = try set_mark(given, mark, glued)
  if waiting != ""
    return usage_error("a value is required for '--" + waiting + " <CHAR>' but none was supplied")
  return given

// W filter trzecie słowo to wartość, więc -7 nie jest tam opcją.
fn is_filter_value(words: List<String>, arg: String) -> Bool
  if len(words) != 3
    return false
  if at(words, 0) != "filter"
    return false
  return arg == "-h" || arg == "-d" || matches(arg, "^-[0-9.]")

fn read_long(given: Given, arg: String) -> Given | Failure
  if arg == "--tsv"
    return given with tsv: true
  if arg == "--no-headers"
    return given with no_headers: true
  if arg == "--version"
    return given with version: true
  if arg == "--help"
    return given with help: true
  name = at(split(arg, "="), 0)
  value = drop_prefix(arg, name + "=")
  if name == "--delimiter" || name == "--quote"
    return set_mark(given, drop_prefix(name, "--"), value)
  if name == "--tsv" || name == "--no-headers" || name == "--version" || name == "--help"
    return usage_error("unexpected value '" + value + "' for '" + name + "' found; no more were expected")
  return usage_error("unexpected argument '" + name_shown(arg, name) + "' found")

fn name_shown(arg: String, name: String) -> String
  if name == "--"
    return arg
  return name

fn set_mark(given: Given, name: String, value: String) -> Given | Failure
  if name == "quote" && given.quote is NoValue
    return given with quote: value
  if name == "delimiter" && given.delimiter is NoValue
    return given with delimiter: value
  return usage_error("the argument '--" + name + " <CHAR>' cannot be used multiple times")

fn usage_error(message: String) -> Failure
  return Failed(message: "error: " + message + "\n\nUsage: bcsv [OPTIONS]\n\nFor more information, try '--help'.\n")

fn help_text() -> String
  return join([
    "bcsv 0.1.3 - RFC 4180 CSV/TSV count, select, filter and stats",
    "",
    "Usage: bcsv [OPTIONS] COMMAND [ARGS] [FILE]",
    "",
    "Commands:",
    "  count                      data rows and first-row columns, separated by a tab",
    "  stats COL                  count, sum, min, max, mean and population stddev of finite numbers",
    "  headers                    numbered decoded header names (\\t, \\n, \\r and \\\\ escaped)",
    "  select COLS                1-based indices or names (1,3 or a,\"b,c\"; double \" inside quotes)",
    "  filter COL OP VAL          OP is ==, !=, contains, >, <, >=, or <=",
    "",
    "Options:",
    "  -d, --delimiter <CHAR>     field delimiter (default ,)",
    "      --tsv                  tab delimiter",
    "  -q, --quote <CHAR>         quote byte (default \"); double it to escape",
    "      --no-headers           the first row is data, not names",
    "  -V, --version              the version",
    "  -h, --help                 Print help",
    "",
    "Read stdin with - or omit FILE. Use -- before a literal --value or FILE.",
    "FILE is a path inside the current directory.",
    "COL is a 1-based index or one decoded header name; quote select items containing , \" or newline.",
    "CSV output keeps the input dialect.",
    "exit: 0 ok, 2 usage, parse or I/O error",
    "",
  ], "\n")
