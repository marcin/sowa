fn main(terminal: Terminal, files: Files)
  for line in terminal.lines()
    terminal.write(step(split(line, "|"), files) + "\n")

fn steps(script: List<String>, files: Files) -> List<String>
  return script.map(x => step(split(x, "|"), files))

fn fresh(t: String, files: Files) -> String
  before = step(["list", ""], files)
  return join([before, saved(files.write("x", t)), step(["list", ""], files), read("x", files)], " ")

fn step(words: List<String>, files: Files) -> String
  match words
    ["read", p] => return read(p, files)
    ["read_bytes", p] => return raw(p, files)
    ["lines", p] => return shown(files.lines(p))
    ["list", p] => return shown(files.list(p))
    ["write", p, t] => return saved(files.write(p, text(t)))
    ["append", p, t] => return saved(files.append(p, text(t)))
    ["write_bytes", p, t] => return saved(files.write_bytes(p, bytes(numbers(t))))
    ["remove", p] => return saved(files.remove(p))
    ["copy", a, b] => return saved(copy(a, b, files))
    ["each", p, c] => return done(each(p, split(c, ","), files))
    ["all", p, c] => return done(all(p, split(c, ","), files))
    ["pairs", p] =>
      match pairs(p, files)
        FileError => return "błąd"
        Int n => return to_string(n)
    ["tree", p] =>
      match tree(p, files)
        FileError => return "błąd"
        xs => return join(xs, " ")
    _ => return "nieznane polecenie"

fn text(t: String) -> String
  return join(split(t, "~"), "\n")

fn numbers(t: String) -> List<Int>
  return split(t, ",").map(x => parse_int(x) as Int or 0)

fn read(p: String, files: Files) -> String
  match files.read(p)
    String t => return to_json(t)
    NotText => return "NotText"
    NoFile => return "NoFile"
    FileRefused => return "FileRefused"

fn raw(p: String, files: Files) -> String
  match files.read_bytes(p)
    Bytes b => return "bajty " + to_hex(b)
    NoFile => return "NoFile"
    FileRefused => return "FileRefused"

fn shown(r: List<String> | FileError) -> String
  match r
    NoFile => return "NoFile"
    FileRefused => return "FileRefused"
    xs => return to_json(xs)

fn saved(r: FileSaved | FileError) -> String
  match r
    FileSaved => return "FileSaved"
    NoFile => return "NoFile"
    FileRefused => return "FileRefused"

fn done(r: String | FileError) -> String
  match r
    NoFile => return "NoFile"
    FileRefused => return "FileRefused"
    String t => return t

fn copy(from: String, to: String, files: Files) -> FileSaved | FileError
  b = try files.read_bytes(from)
  return files.write_bytes(to, b)

// each czyta plik po wierszu, all najpierw cały. Polecenie c w każdym obrocie może zmieniać ten sam plik.
fn each(p: String, c: List<String>, files: Files) -> String | FileError
  var out = "od"
  for line in try files.lines(p)
    if line == "stop"
      return out + " stop"
    out = out + " " + line + "=" + step(c, files)
  return out + " do"

fn all(p: String, c: List<String>, files: Files) -> String | FileError
  xs = try files.lines(p)
  var out = "od"
  for line in xs
    if line == "stop"
      return out + " stop"
    out = out + " " + line + "=" + step(c, files)
  return out + " do"

// Dwie pętle naraz po jednym pliku, a w środku dopisywanie do niego.
fn pairs(p: String, files: Files) -> Int | FileError
  var n = 0
  for a in try files.lines(p)
    for b in try files.lines(p)
      try files.append(p, "x")
      n = n + len(a) + len(b)
  return n

// Wszystkie pliki w katalogu i w jego podkatalogach.
fn tree(dir: String, files: Files) -> List<String> | FileError
  var out = []
  for name in try files.list(dir)
    if matches(name, "/$")
      out = out + try tree(dir + name, files)
    else
      out = out + [dir + name]
  return out
