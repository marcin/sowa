fn numbered_items() -> List<Item>
  return [Grass, Empty, Nitro, Coin, Stone, Fence, Wall, Tasman, Exit]

fn read_levels(file: Bytes) -> List<Level>
  var levels = []
  var start = 0
  while start + 122 <= len(file)
    levels = levels + [read_level(file, start)]
    start = start + 122
  return levels

fn read_level(file: Bytes, start: Int) -> Level
  var items = []
  while len(items) < 100
    items = items + [at(numbered_items(), at(file, start + len(items)))]
  var code = ""
  var i = 0
  while i < at(file, start + 112)
    code = code + char(at(file, start + 113 + i))
    i = i + 1
  return Level(items: items, slowdown: at(file, start + 110) + 256 * at(file, start + 111), code: code)

fn level_bytes(level: Level, number: Int) -> Bytes
  var out = bytes([])
  for item in level.items
    out = out + bytes([item_number(item)])
  while len(out) < 110
    out = out + bytes([99])
  out = out + bytes([level.slowdown % 256, level.slowdown / 256, len(level.code)]) + to_bytes(level.code)
  while len(out) < 120
    out = out + bytes([0])
  return out + bytes([number % 256, number / 256])

fn item_number(item: Item) -> Int
  var number = 0
  while at(numbered_items(), number) != item
    number = number + 1
  return number

fn all_levels(data: Files, own: Files) -> List<Level>
  return read_levels(read_file("TASMAN.ETP", data)) + read_levels(read_file("tasman.etp", own))

fn read_file(name: String, files: Files) -> Bytes
  return files.read_bytes(name) as Bytes or bytes([])

fn save_level(level: Level, own: Files) -> FileSaved | FileError
  saved = read_file("tasman.etp", own)
  return own.write_bytes("tasman.etp", saved + level_bytes(level, 33 + len(saved) / 122))

fn level_items(rows: List<String>) -> List<Item>
  var items = []
  while len(items) < 100
    items = items + [Grass]
  var row = 0
  for text in rows
    var column = 0
    for sign in chars(text)
      items = replace_at(items, row * 10 + column, item_of(sign))
      column = column + 1
    row = row + 1
  return items

fn drawing(items: List<Item>, width: Int, height: Int) -> List<String>
  var rows = []
  while len(rows) < height
    var text = ""
    while len(text) < width
      text = text + sign_of(at(items, len(rows) * 10 + len(text)))
    rows = rows + [text]
  return rows

fn item_of(sign: String) -> Item
  match sign
    " " => return Empty
    "n" => return Nitro
    "$" => return Coin
    "o" => return Stone
    "|" => return Fence
    "#" => return Wall
    "T" => return Tasman
    "E" => return Exit
    _ => return Grass

fn sign_of(item: Item) -> String
  match item
    Grass  => return "."
    Empty  => return " "
    Nitro  => return "n"
    Coin   => return "$"
    Stone  => return "o"
    Fence  => return "|"
    Wall   => return "#"
    Tasman => return "T"
    Exit   => return "E"
