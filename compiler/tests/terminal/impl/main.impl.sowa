fn main(terminal: Terminal, silent: Terminal, numbers: Terminal, mixed: Terminal)
  args = terminal.args()
  if len(args) == 0
    terminal.write("bez argumentów\n")
    return
  match at(args, 0)
    "args" => terminal.write(to_json(args) + "\n")
    "copy" =>
      var n = 0
      for line in terminal.lines()
        n = n + 1
        terminal.write(to_string(n) + ":" + line + "|\n")
      terminal.write("koniec\n")
    "all" => terminal.write(to_json(terminal.lines()) + "\n")
    "text" => terminal.write(to_json(terminal.read()) + "\n")
    "hex" => terminal.write(to_hex(terminal.read_bytes()) + "\n")
    "echo" => terminal.write_bytes(terminal.read_bytes())
    "ask" =>
      terminal.write("Imię? ")
      name = terminal.read_line()
      terminal.write("Miasto? ")
      terminal.write(name + " z " + terminal.read_line() + "\n")
    "head" => terminal.write(to_json(head(terminal)) + "\n")
    "used" => terminal.write(to_json(used_up(terminal)) + "\n")
    "sum" => terminal.write(show_total(total(terminal)) + "\n")
    "shared" => terminal.write(to_json(numbers.lines()) + to_json(mixed.read()) + to_json(silent.args()) + "\n")
    "mix" => mix(terminal)
    "many" => many(terminal)
    "endless" => endless(terminal)
    "busy" => busy(terminal)
    "exit" =>
      terminal.write("przed")
      terminal.exit(parse_int(at(args, 1)) as Int or 0)
      terminal.write("po")
    "crash" =>
      terminal.write("przed")
      terminal.write(to_string(1 / len(terminal.read())))
    other => terminal.write("nie znam: " + other + "\n")

fn args(terminal: Terminal) -> List<String>
  return terminal.args()

fn all_lines(terminal: Terminal) -> List<String>
  return terminal.lines()

fn line_by_line(terminal: Terminal) -> List<String>
  var out = []
  for line in terminal.lines()
    out = out + [line]
  return out

fn text(terminal: Terminal) -> String
  return terminal.read()

fn raw(terminal: Terminal) -> Bytes
  return terminal.read_bytes()

fn first(terminal: Terminal) -> First
  for line in terminal.lines()
    return line
  return NoLine

// read_line zabiera tylko jeden wiersz: resztę oddają read_line, lines, a po nich nic nie zostaje.
fn head(terminal: Terminal) -> List<String>
  first = terminal.read_line()
  second = terminal.read_line()
  return [first, second] + terminal.lines() + [terminal.read_line()]

fn head_and_rest(terminal: Terminal) -> List<String>
  first = terminal.read_line()
  return [first, terminal.read(), terminal.read_line()]

fn total(terminal: Terminal) -> Int | NotANumber
  var sum = 0
  for line in terminal.lines()
    sum = sum + try number(line)
  return sum

fn number(line: String) -> Int | NotANumber
  return parse_int(line)

fn show_total(t: Int | NotANumber) -> String
  match t
    NotANumber => return "to nie liczba"
    n => return to_string(n as Int or 0)

// Pętla po wierszach zabiera całe wejście, tak jak lista: w środku i po return nic już nie zostaje.
fn used_up(terminal: Terminal) -> List<String>
  var out = []
  for line in terminal.lines()
    out = out + [line]
    if len(out) == 2
      return out + [to_string(len(terminal.lines())), terminal.read()]
  return out + [terminal.read(), to_string(len(terminal.lines())), to_text(terminal.read_bytes()) as String or "?"]

// Tekst, bajty i wyjście błędów na przemian: kolejność ma zostać taka jak w programie.
fn mix(terminal: Terminal)
  terminal.write("a")
  terminal.write_bytes(bytes([255, 0, 10]))
  terminal.write("b")
  terminal.write_error("błąd 1\n")
  terminal.write_bytes(to_bytes("ż"))
  terminal.write_bytes(bytes([]))
  terminal.write("c\n")
  terminal.write_error("błąd 2")
  terminal.write_error("")
  terminal.write("d")

// Ponad 64 KB w małych kawałkach: bufor jest opróżniany po drodze.
fn many(terminal: Terminal)
  var i = 0
  while i < 20000
    terminal.write(to_string(i) + ",")
    if i % 7 == 0
      terminal.write_bytes(bytes([i % 256, 10]))
    i = i + 1

fn endless(terminal: Terminal)
  while true
    terminal.write("w kółko\n")

// Trzy wiersze trzema drogami, a potem praca bez końca i bez wypisywania.
fn busy(terminal: Terminal)
  terminal.write("raz\n")
  terminal.write("dwa " + to_string(len(terminal.args())) + "\n")
  terminal.write_bytes(to_bytes("trzy\n"))
  while true
    terminal.write("")
