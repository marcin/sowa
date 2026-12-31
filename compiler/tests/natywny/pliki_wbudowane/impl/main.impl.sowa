fn show(t: Terminal, files: Files, p: String)
  match files.read(p)
    String s => t.write(p + ": [" + s + "]\n")
    NotText => t.write(p + ": nie tekst\n")
    NoFile => t.write(p + ": brak\n")
    FileRefused => t.write(p + ": odmowa\n")

fn raw(files: Files, p: String) -> String | FileError
  return to_hex(try files.read_bytes(p))

fn names(files: Files, p: String) -> String | FileError
  return "[" + join(try files.list(p), " ") + "]"

fn count(files: Files, p: String) -> Int | FileError
  var n = 0
  for line in try files.lines(p)
    n = n + len(line)
  return n

fn result(t: Terminal, what: String, r: FileSaved | FileError)
  match r
    FileSaved => t.write(what + ": zapisany\n")
    NoFile => t.write(what + ": brak\n")
    FileRefused => t.write(what + ": odmowa\n")

fn main(terminal: Terminal, templates: Files)
  for p in ["hello.txt", "pages/../hello.txt", "empty", "raw.bin", ".hidden", "none", "pages", "", "../main.sowa", "/etc/hosts", "hello.txt/x", "pages/index.html"]
    show(terminal, templates, p)
  for p in ["raw.bin", "hello.txt", "none", "pages"]
    terminal.write(to_json(raw(templates, p)) + "\n")
  for p in ["", "pages", "none", "hello.txt", ".."]
    terminal.write(to_json(names(templates, p)) + "\n")
  for p in ["hello.txt", "empty", "none", "pages"]
    terminal.write(to_json(count(templates, p)) + "\n")
  result(terminal, "write", templates.write("hello.txt", "x"))
  result(terminal, "write nowy", templates.write("new.txt", "x"))
  result(terminal, "write_bytes", templates.write_bytes("raw.bin", bytes([1])))
  result(terminal, "append", templates.append("hello.txt", "x"))
  result(terminal, "remove", templates.remove("hello.txt"))
  result(terminal, "remove brak", templates.remove("none"))
  terminal.write(to_json(names(templates, "")) + "\n")
  show(terminal, templates, "hello.txt")
