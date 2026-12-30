fn main(term: Terminal, files: Files)
  for name in term.args()
    term.write(run(files, name, true) + "\n" + run(files, name, false) + "\n")

fn run(files: Files, name: String, lazy: Bool) -> String
  out = [
    to_json(lens(files, name, lazy)),
    to_json(nested(files, name, lazy)),
    to_json(in_lambda(files, name, lazy)),
    to_json(two(files, name, lazy)),
    to_json(first_long(files, name, lazy)),
    to_json(stop(files, name, lazy)),
    to_json(typed(files, name, lazy)),
    to_json(mixed_vars(files, name, lazy)),
    to_json(changed(files, name, lazy)),
    to_json(inner_return(files, name, lazy)),
    to_json(matched(files, name, lazy))
  ]
  return join(out, " ; ")

fn lens(files: Files, name: String, lazy: Bool) -> List<Int> | FileError
  var out = []
  if lazy
    for line in try files.lines(name)
      out = out + [len(line)]
  else
    xs = try files.lines(name)
    for line in xs
      out = out + [len(line)]
  return out

// Ten sam plik czytany w środku siebie.
fn nested(files: Files, name: String, lazy: Bool) -> Int | FileError
  var n = 0
  if lazy
    for a in try files.lines(name)
      for b in try files.lines(name)
        if a == b
          n = n + 1
  else
    xs = try files.lines(name)
    for a in xs
      ys = try files.lines(name)
      for b in ys
        if a == b
          n = n + 1
  return n

fn in_lambda(files: Files, name: String, lazy: Bool) -> List<String>
  return ["1", "2"].map(k =>
    var out = k
    if lazy
      for line in files.lines(name) as List<String> or ["brak"]
        if line == "stop"
          return out + "!"
        out = out + line
    else
      xs = files.lines(name) as List<String> or ["brak"]
      for line in xs
        if line == "stop"
          return out + "!"
        out = out + line
    return out
  )

fn two(files: Files, name: String, lazy: Bool) -> List<String> | FileError
  var out = []
  if lazy
    for a in try files.lines(name)
      out = out + ["<" + a]
    for a in try files.lines(name)
      out = out + [a + ">"]
  else
    xs = try files.lines(name)
    for a in xs
      out = out + ["<" + a]
    ys = try files.lines(name)
    for a in ys
      out = out + [a + ">"]
  return out

fn first_long(files: Files, name: String, lazy: Bool) -> Found | FileError
  if lazy
    for line in try files.lines(name)
      if len(line) > 2
        return line
  else
    xs = try files.lines(name)
    for line in xs
      if len(line) > 2
        return line
  return Nothing

fn stop(files: Files, name: String, lazy: Bool) -> Int | Stop | FileError
  var n = 0
  if lazy
    for line in try files.lines(name)
      n = n + try check(line, n)
  else
    xs = try files.lines(name)
    for line in xs
      n = n + try check(line, n)
  return n

fn check(line: String, at: Int) -> Int | Stop
  if line == "stop"
    return Stop(at: at)
  return len(line)

fn typed(files: Files, name: String, lazy: Bool) -> List<Line> | FileError
  var out = []
  if lazy
    for line in try files.lines(name)
      out = out + [line as Line or "zly"]
  else
    xs = try files.lines(name)
    for line in xs
      out = out + [line as Line or "zly"]
  return out

fn mixed_vars(files: Files, name: String, lazy: Bool) -> String | FileError
  var last = ""
  var seen = empty_map()
  if lazy
    for line in try files.lines(name)
      seen = put(seen, line, (get(seen, line) as Int or 0) + 1)
      last = line
  else
    xs = try files.lines(name)
    for line in xs
      seen = put(seen, line, (get(seen, line) as Int or 0) + 1)
      last = line
  return last + to_json(seen)

// Plik zmienia się w trakcie pętli po nim.
fn changed(files: Files, name: String, lazy: Bool) -> List<String> | FileError
  text = files.read(name) as String or return NoFile
  try files.write("kopia.txt", text)
  var out = []
  if lazy
    for line in try files.lines("kopia.txt")
      out = out + [line]
      try files.append("kopia.txt", "dopisane\n")
      if len(out) == 2
        try files.write("kopia.txt", "nowe\n")
      if len(out) == 3
        try files.remove("kopia.txt")
  else
    xs = try files.lines("kopia.txt")
    for line in xs
      out = out + [line]
      try files.append("kopia.txt", "dopisane\n")
      if len(out) == 2
        try files.write("kopia.txt", "nowe\n")
      if len(out) == 3
        try files.remove("kopia.txt")
  rest = files.read("kopia.txt") as String or "nie ma"
  return out + [rest]

fn inner_return(files: Files, name: String, lazy: Bool) -> String | FileError
  for k in ["x", "y"]
    if lazy
      for line in try files.lines(name)
        for c in chars(line)
          if c == "b"
            return k + line
    else
      xs = try files.lines(name)
      for line in xs
        for c in chars(line)
          if c == "b"
            return k + line
  return "brak"

fn matched(files: Files, name: String, lazy: Bool) -> Int | FileError
  var n = 0
  if lazy
    for line in try files.lines(name)
      match line
        "a" => n = n + 1
        "stop" => return n
        x => n = n + len(x) * 10
  else
    xs = try files.lines(name)
    for line in xs
      match line
        "a" => n = n + 1
        "stop" => return n
        x => n = n + len(x) * 10
  return n
