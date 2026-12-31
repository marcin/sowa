fn text_of(b: Bytes) -> String
  match to_text(b)
    String s => return s
    NotText => return "nie tekst"

fn ends_with(text: String, end: String) -> Bool
  parts = split(text, end)
  return at(parts, len(parts) - 1) == ""

fn doubled(line: String, times: Int) -> Bytes
  var b = to_bytes(line)
  var i = 0
  while i < times
    b = b + b
    i = i + 1
  return b

fn check(terminal: Terminal, name: String, ok: Bool)
  if not ok
    terminal.write("źle: " + name + "\n")

// Tekst z dużych bajtów leży w tej samej pamięci. Zmiana jednego nie może być widoczna w drugim, a pamięć nie
// może zniknąć ani dostać nowej treści, dopóki czyta ją choć jeden wycinek.
fn main(terminal: Terminal)
  var kept = []
  var i = 0
  while i < 60
    line = "wiersz-" + to_string(i % 10) + " zażółć gęślą jaźń\n"
    var b = doubled(line, 10 + i % 9)
    size = len(b)
    a = text_of(b)
    same = text_of(b)
    longer = a + "koniec"
    check(terminal, "dopisanie", ends_with(longer, line + "koniec") && ends_with(a, line) && a == same)
    old = at(b, 0)
    b = replace_at(b, 0, 65)
    check(terminal, "zmiana bajtu", starts_with(a, "wiersz") && starts_with(text_of(b), "Aiersz") && old == 119)
    b = b + bytes([255])
    check(terminal, "zły tekst", text_of(b) == "nie tekst" && len(b) == size + 1 && len(to_bytes(a)) == size)
    b = replace_at(b, size, 66)
    last = text_of(b)
    check(terminal, "po zmianie", ends_with(last, "\nB") && starts_with(last, "Aiersz"))
    b = b + to_bytes("dalej")
    check(terminal, "dopisane bajty", ends_with(last, "\nB") && ends_with(text_of(b), "Bdalej"))
    if i % 7 == 3
      kept = kept + [at(split(a, "\n"), 5)] + [at(split(last, "\n"), 0)]
    i = i + 1
  for x in kept
    terminal.write(x + "\n")
