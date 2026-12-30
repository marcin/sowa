fn show(t: Terminal, files: Files, p: String)
  match files.read(p)
    String s => t.write(p + ": [" + s + "]\n")
    NoFile => t.write(p + ": brak\n")
    NotText => t.write(p + ": nie tekst\n")
    FileRefused => t.write(p + ": odmowa\n")

fn save(t: Terminal, files: Files, p: String, s: String)
  match files.write(p, s)
    FileSaved => t.write("ok " + p + "\n")
    FileRefused => t.write("nie " + p + "\n")
    NoFile => t.write("brak " + p + "\n")

fn count(t: Terminal, files: Files, p: String) -> Int | FileError
  var n = 0
  for l in try files.lines(p)
    n = n + 1
    t.write(to_string(n) + ">" + l + "\n")
  return n

fn upto(files: Files, p: String, stop: String) -> String | FileError
  var acc = ""
  for l in try files.lines(p)
    if l == stop
      return acc
    acc = acc + l + ","
  return acc + "eof"

fn append(files: Files, p: String, s: String) -> String | FileError
  try files.append(p, s)
  return "dopisane"

fn main(terminal: Terminal, files: Files)
  show(terminal, files, "a.txt")
  save(terminal, files, "a.txt", "pierwsza linia\nzażółć gęślą jaźń i jeszcze trochę\n")
  show(terminal, files, "a.txt")
  terminal.write(to_json(append(files, "a.txt", "trzecia\n")) + "\n")
  terminal.write(to_json(append(files, "nowy.txt", "n")) + "\n")
  show(terminal, files, "a.txt")
  show(terminal, files, "nowy.txt")
  match count(terminal, files, "a.txt")
    Int n => terminal.write("razem " + to_string(n) + "\n")
    _ => terminal.write("błąd\n")
  match count(terminal, files, "nie-ma.txt")
    Int n => terminal.write("razem " + to_string(n) + "\n")
    NoFile => terminal.write("nie ma pliku\n")
    _ => terminal.write("błąd\n")
  terminal.write(to_json(upto(files, "a.txt", "trzecia")) + "\n")
  terminal.write(to_json(upto(files, "a.txt", "nie ma takiej")) + "\n")
  match files.write_bytes("b.bin", bytes([0, 1, 254, 255]))
    FileSaved => terminal.write("ok b\n")
    _ => terminal.write("nie b\n")
  show(terminal, files, "b.bin")
  match files.read_bytes("b.bin")
    Bytes b => terminal.write(to_hex(b) + "\n")
    _ => terminal.write("?\n")
  match files.read_bytes("nie-ma.txt")
    Bytes b => terminal.write(to_hex(b) + "\n")
    NoFile => terminal.write("brak bin\n")
    _ => terminal.write("?\n")
  match files.list("")
    List l => terminal.write(join(l, " ") + "\n")
    _ => terminal.write("?\n")
  match files.remove("nowy.txt")
    FileSaved => terminal.write("usunięty\n")
    NoFile => terminal.write("brak\n")
    FileRefused => terminal.write("odmowa\n")
  match files.remove("nowy.txt")
    FileSaved => terminal.write("usunięty\n")
    NoFile => terminal.write("brak\n")
    FileRefused => terminal.write("odmowa\n")
  show(terminal, files, "../poza.txt")
  show(terminal, files, "/etc/hosts")
  save(terminal, files, "../poza.txt", "x")
  save(terminal, files, "sub/dir/c.txt", "w podkatalogu")
  show(terminal, files, "sub/dir/c.txt")
  match files.list("sub/dir")
    List l => terminal.write(join(l, " ") + "\n")
    NoFile => terminal.write("brak kat\n")
    _ => terminal.write("?\n")
