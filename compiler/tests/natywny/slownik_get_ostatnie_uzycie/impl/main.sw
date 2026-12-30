type Box
  m: Map<String, String>
  n: Int

fn make(k: String) -> Map<String, String>
  return put(put(empty_map(), k, k + " wartość dłuższa niż piętnaście"), "x", "y")

fn take(k: String) -> String
  m = make(k)
  return get(m, k) as String or "?"

fn from_box(b: Box, k: String) -> String
  return get(b.m, k) as String or "brak"

fn main(terminal: Terminal)
  terminal.write(take("a") + "\n")
  terminal.write((get(make("q"), "q") as String or "") + "\n")
  b = Box(m: make("z"), n: 2)
  terminal.write(from_box(b, "z") + " " + from_box(b, "nie") + " " + from_box(b, "x") + "\n")
  terminal.write((get(b.m, "z") as String or "") + " " + to_string(b.n) + "\n")
  m = make("k")
  a = get(m, "k") as String or ""
  c = get(m, "k") as String or ""
  terminal.write(a + c + "\n")
  var w = make("w")
  w = put(w, "w", get(w, "w") as String or "")
  w = put(w, "w", (get(w, "w") as String or "") + "!")
  terminal.write(to_json(w) + "\n")
