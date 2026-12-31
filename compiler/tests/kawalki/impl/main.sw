fn main(terminal: Terminal, files: Files)
  match terminal.args()
    ["copy", path] => report(copy(path, terminal, files), terminal)
    ["list", path] => report(list(path, terminal, files), terminal)
    ["kept", path] => report(copy_kept(path, terminal, files), terminal)
    ["sizes", path] => report(sizes(path, terminal, files), terminal)
    ["first", path] => report(first(path, terminal, files), terminal)
    ["change", path] => report(change(path, terminal, files), terminal)
    ["pairs", path] => report(pairs(path, terminal, files), terminal)
    ["input"] =>
      for chunk in terminal.chunks()
        terminal.write_bytes(chunk)
      terminal.write("|" + to_string(len(terminal.chunks())) + terminal.read())
    ["input_list"] =>
      for chunk in input_chunks(terminal)
        terminal.write_bytes(chunk)
    ["rest"] =>
      terminal.write(terminal.read_line() + "|")
      for chunk in terminal.chunks()
        terminal.write_bytes(chunk)
      terminal.write("|" + terminal.read_line())
    ["input_first"] =>
      terminal.write(to_string(first_size(terminal)) + "|" + terminal.read())
    ["input_sizes"] => terminal.write(to_string(terminal.chunks().map(b => len(b))) + "\n")
    _ => terminal.exit(2)

fn report(r: Bool | FileError, terminal: Terminal)
  match r
    NoFile => terminal.write("NoFile")
    FileRefused => terminal.write("FileRefused")
    Bool => terminal.write("")

fn input_chunks(terminal: Terminal) -> List<Bytes>
  return terminal.chunks()

fn first_size(terminal: Terminal) -> Int
  for chunk in terminal.chunks()
    return len(chunk)
  return 0

fn file_chunks(text: String, files: Files) -> List<Bytes> | FileError
  try files.write("x", text)
  return files.chunks("x")

fn copy(path: String, terminal: Terminal, files: Files) -> Bool | FileError
  for chunk in try files.chunks(path)
    terminal.write_bytes(chunk)
  return true

fn list(path: String, terminal: Terminal, files: Files) -> Bool | FileError
  all = try files.chunks(path)
  for chunk in all
    terminal.write_bytes(chunk)
  return true

// Kawałki zostają po pętli, więc jej pamięci nie można użyć na następny.
fn kept(path: String, files: Files) -> List<Bytes> | FileError
  var all = []
  for chunk in try files.chunks(path)
    all = all + [chunk]
  return all

fn copy_kept(path: String, terminal: Terminal, files: Files) -> Bool | FileError
  for chunk in try kept(path, files)
    terminal.write_bytes(chunk)
  return true

fn sizes(path: String, terminal: Terminal, files: Files) -> Bool | FileError
  for chunk in try files.chunks(path)
    terminal.write(to_string(len(chunk)) + "\n")
  return true

fn first(path: String, terminal: Terminal, files: Files) -> Bool | FileError
  for chunk in try files.chunks(path)
    terminal.write(to_string(len(chunk)))
    return true
  return false

// Pętla widzi plik taki, jaki był na jej początku.
fn change(path: String, terminal: Terminal, files: Files) -> Bool | FileError
  for chunk in try files.chunks(path)
    try files.append(path, "dopisane\n")
    terminal.write_bytes(chunk)
  return true

fn pairs(path: String, terminal: Terminal, files: Files) -> Bool | FileError
  for a in try files.chunks(path)
    for b in try files.chunks(path)
      terminal.write_bytes(b)
    terminal.write_bytes(a)
  return true
