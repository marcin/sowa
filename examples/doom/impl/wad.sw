fn read_wad(bytes: Bytes) -> Wad | BadWad
  if len(bytes) < 12 || at(bytes, 1) != 87 || at(bytes, 2) != 65 || at(bytes, 3) != 68
    return BadWad(message: "to nie jest plik WAD")
  count = number32(bytes, 4)
  list = number32(bytes, 8)
  if list + count * 16 > len(bytes)
    return BadWad(message: "spis w pliku WAD jest ucięty")
  var parts = []
  var i = 0
  while i < count
    entry = list + i * 16
    part = Part(name: part_name(bytes, entry + 8), start: number32(bytes, entry), size: number32(bytes, entry + 4))
    if part.start + part.size > len(bytes)
      return BadWad(message: "kawałek " + part.name + " jest ucięty")
    parts = parts + [part]
    i = i + 1
  return Wad(bytes: bytes, parts: parts)

fn part_index(wad: Wad, name: String, first: Int) -> Int
  var i = first
  while i < len(wad.parts)
    if at(wad.parts, i).name == name
      return i
    i = i + 1
  return -1

fn part_name(bytes: Bytes, start: Int) -> String
  var letters = []
  var i = start
  while i < start + 8 && at(bytes, i) != 0
    byte = at(bytes, i)
    if byte >= 97 && byte <= 122
      letters = letters + [byte - 32]
    else
      letters = letters + [byte]
    i = i + 1
  return to_text(bytes(letters)) as String or ""

fn number16(bytes: Bytes, start: Int) -> Int
  return at(bytes, start) + at(bytes, start + 1) * 256

fn signed16(bytes: Bytes, start: Int) -> Int
  n = number16(bytes, start)
  if n >= 32768
    return n - 65536
  return n

fn number32(bytes: Bytes, start: Int) -> Int
  return number16(bytes, start) + number16(bytes, start + 2) * 65536
