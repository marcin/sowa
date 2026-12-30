fn read_level(wad: Wad, art: Art, name: String) -> Level | BadWad
  start = part_index(wad, name, 0)
  if start < 0 || start + 10 >= len(wad.parts)
    return BadWad(message: "w pliku WAD nie ma mapy " + name)
  sectors = read_sectors(wad, start + 8, art)
  sides = read_sides(wad, start + 3, art)
  corners = read_corners(wad, start + 4)
  lines = read_lines(wad, start + 2, corners)
  walls = read_walls(wad, start + 5, corners, lines)
  return Level(sectors: sectors, sides: sides, lines: lines, walls: walls, rooms: read_rooms(wad, start + 6), splits: read_splits(wad, start + 7), things: read_things(wad, start + 1))

// Początki wpisów po size bajtów w kawałku o tym numerze.
fn entries(wad: Wad, index: Int, size: Int) -> List<Int>
  part = at(wad.parts, index)
  var out = []
  var i = 0
  while i < part.size / size
    out = out + [part.start + i * size]
    i = i + 1
  return out

fn float16(wad: Wad, start: Int) -> Float
  return to_float(signed16(wad.bytes, start))

fn read_sectors(wad: Wad, index: Int, art: Art) -> List<Sector>
  var out = []
  for i in entries(wad, index, 26)
    floor_name = part_name(wad.bytes, i + 4)
    ceiling_name = part_name(wad.bytes, i + 12)
    out = out + [Sector(floor: float16(wad, i), ceiling: float16(wad, i + 2), floor_flat: number_of(art.flat_numbers, floor_name), ceiling_flat: number_of(art.flat_numbers, ceiling_name), floor_sky: floor_name == "F_SKY1", ceiling_sky: ceiling_name == "F_SKY1", light: signed16(wad.bytes, i + 20), special: number16(wad.bytes, i + 22), tag: number16(wad.bytes, i + 24))]
  return out

fn read_sides(wad: Wad, index: Int, art: Art) -> List<Side>
  var out = []
  for i in entries(wad, index, 30)
    out = out + [Side(x: float16(wad, i), y: float16(wad, i + 2), upper: number_of(art.texture_numbers, part_name(wad.bytes, i + 4)), lower: number_of(art.texture_numbers, part_name(wad.bytes, i + 12)), middle: number_of(art.texture_numbers, part_name(wad.bytes, i + 20)), sector: number16(wad.bytes, i + 28))]
  return out

type Corner
  x: Float
  y: Float

fn read_corners(wad: Wad, index: Int) -> List<Corner>
  var out = []
  for i in entries(wad, index, 4)
    out = out + [Corner(x: float16(wad, i), y: float16(wad, i + 2))]
  return out

// Numer 65535 znaczy, że strony nie ma.
fn side_number(wad: Wad, start: Int) -> Int
  n = number16(wad.bytes, start)
  if n == 65535
    return -1
  return n

fn read_lines(wad: Wad, index: Int, corners: List<Corner>) -> List<Line>
  var out = []
  for i in entries(wad, index, 14)
    a = at(corners, number16(wad.bytes, i))
    b = at(corners, number16(wad.bytes, i + 2))
    out = out + [Line(x1: a.x, y1: a.y, x2: b.x, y2: b.y, flags: number16(wad.bytes, i + 4), special: number16(wad.bytes, i + 6), tag: number16(wad.bytes, i + 8), front: side_number(wad, i + 10), back: side_number(wad, i + 12))]
  return out

fn read_walls(wad: Wad, index: Int, corners: List<Corner>, lines: List<Line>) -> List<Wall>
  var out = []
  for i in entries(wad, index, 12)
    a = at(corners, number16(wad.bytes, i))
    b = at(corners, number16(wad.bytes, i + 2))
    number = number16(wad.bytes, i + 6)
    line = at(lines, number)
    var front = line.front
    var back = line.back
    if number16(wad.bytes, i + 8) != 0
      front = line.back
      back = line.front
    dx = b.x - a.x
    dy = b.y - a.y
    out = out + [Wall(x1: a.x, y1: a.y, x2: b.x, y2: b.y, length: sqrt(dx * dx + dy * dy), offset: to_float(number16(wad.bytes, i + 10)), line: number, front: front, back: back)]
  return out

fn read_rooms(wad: Wad, index: Int) -> List<Room>
  var out = []
  for i in entries(wad, index, 4)
    out = out + [Room(first: number16(wad.bytes, i + 2), count: number16(wad.bytes, i))]
  return out

fn read_splits(wad: Wad, index: Int) -> List<Split>
  var out = []
  for i in entries(wad, index, 28)
    out = out + [Split(x: float16(wad, i), y: float16(wad, i + 2), dx: float16(wad, i + 4), dy: float16(wad, i + 6), right_box: read_box(wad, i + 8), left_box: read_box(wad, i + 16), right: read_child(wad, i + 24), left: read_child(wad, i + 26))]
  return out

fn read_box(wad: Wad, i: Int) -> Box
  return Box(top: float16(wad, i), bottom: float16(wad, i + 2), left: float16(wad, i + 4), right: float16(wad, i + 6))

fn read_child(wad: Wad, start: Int) -> Int
  n = number16(wad.bytes, start)
  if n >= 32768
    return 32767 - n
  return n

fn read_things(wad: Wad, index: Int) -> List<Thing>
  var out = []
  for i in entries(wad, index, 10)
    out = out + [Thing(x: float16(wad, i), y: float16(wad, i + 2), angle: number16(wad.bytes, i + 4), kind: number16(wad.bytes, i + 6), flags: number16(wad.bytes, i + 8))]
  return out

fn on_left(split: Split, x: Float, y: Float) -> Bool
  return (y - split.y) * split.dx >= split.dy * (x - split.x)

fn sector_at(level: Level, x: Float, y: Float) -> Int
  var part = len(level.splits) - 1
  while part >= 0
    split = at(level.splits, part)
    if on_left(split, x, y)
      part = split.left
    else
      part = split.right
  wall = at(level.walls, at(level.rooms, -1 - part).first)
  return at(level.sides, wall.front).sector
