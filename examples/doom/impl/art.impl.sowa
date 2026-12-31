fn read_art(wad: Wad) -> Art | BadWad
  for name in ["PLAYPAL", "COLORMAP", "PNAMES", "TEXTURE1", "F_START", "F_END"]
    if part_index(wad, name, 0) < 0
      return BadWad(message: "w pliku WAD brakuje " + name)
  entries = texture_entries(wad)
  textures = texture_pictures(wad.bytes, entries)
  sprite_parts = parts_between(wad, "S_START", "S_END", 9)
  sprites = sprite_pictures(wad.bytes, sprite_parts, end_of(textures, 0))
  flat_parts = parts_between(wad, "F_START", "F_END", 4096)
  first_flat = end_of(sprites, end_of(textures, 0))
  patches = patch_parts(wad)
  // Miejsce na wszystkie obrazki powstaje raz, a potem są w nim rysowane. Podłogi są na końcu, bo nie mają solid.
  var texels = draw_textures(zeros(first_flat + len(flat_parts) * 4096), wad.bytes, entries, textures, patches, false)
  texels = draw_sprites(texels, wad.bytes, sprite_parts, sprites, false)
  texels = draw_flats(texels, wad.bytes, flat_parts, first_flat)
  solid = draw_textures(zeros(first_flat), wad.bytes, entries, textures, patches, true)
  texture_numbers = first_numbers(wad.bytes, entries)
  flat_numbers = last_numbers(flat_parts)
  return Art(texels: texels, solid: draw_sprites(solid, wad.bytes, sprite_parts, sprites, true), textures: textures, flats: flat_starts(first_flat, len(flat_parts)), sprites: sprites, texture_numbers: texture_numbers, flat_numbers: flat_numbers, sprite_numbers: last_numbers(sprite_parts), texture_loops: loops(texture_series(), texture_numbers), flat_loops: loops(flat_series(), flat_numbers), colors: read_colors(wad))

fn empty_bytes() -> Bytes
  return bytes([])

fn zeros(count: Int) -> Bytes
  if count == 0
    return empty_bytes()
  half = zeros(count / 2)
  if count % 2 == 0
    return half + half
  return half + half + bytes([0])

fn number_of(numbers: Map<String, Int>, name: String) -> Int
  return get(numbers, name) as Int or -1

fn read_colors(wad: Wad) -> List<Int>
  palette = at(wad.parts, part_index(wad, "PLAYPAL", 0)).start
  shades = at(wad.parts, part_index(wad, "COLORMAP", 0)).start
  var out = []
  var i = 0
  while i < 34 * 256
    color = palette + at(wad.bytes, shades + i) * 3
    out = out + [at(wad.bytes, color) * 65536 + at(wad.bytes, color + 1) * 256 + at(wad.bytes, color + 2)]
    i = i + 1
  return out

// Początki łat w kolejności z PNAMES. Pierwszeństwo ma ostatni kawałek o danej nazwie, a podłogi się nie liczą.
fn patch_parts(wad: Wad) -> List<Int>
  var starts = empty_map()
  var flat = false
  for part in wad.parts
    if part.name == "F_START" || part.name == "FF_START"
      flat = true
    if part.name == "F_END" || part.name == "FF_END"
      flat = false
    if not flat
      starts = put(starts, part.name, part.start)
  list = at(wad.parts, part_index(wad, "PNAMES", 0)).start
  var out = []
  var i = 0
  while i < number32(wad.bytes, list)
    out = out + [number_of(starts, part_name(wad.bytes, list + 4 + i * 8))]
    i = i + 1
  return out

// Miejsca opisów tekstur w pliku.
fn texture_entries(wad: Wad) -> List<Int>
  var out = []
  for name in ["TEXTURE1", "TEXTURE2"]
    number = part_index(wad, name, 0)
    if number >= 0
      table = at(wad.parts, number).start
      var i = 0
      while i < number32(wad.bytes, table)
        out = out + [table + number32(wad.bytes, table + 4 + i * 4)]
        i = i + 1
  return out

fn texture_pictures(bytes: Bytes, entries: List<Int>) -> List<Picture>
  var out = []
  for entry in entries
    out = out + [Picture(width: number16(bytes, entry + 12), height: number16(bytes, entry + 14), start: end_of(out, 0), left: 0, top: 0)]
  return out

fn sprite_pictures(bytes: Bytes, parts: List<Part>, first: Int) -> List<Picture>
  var out = []
  for part in parts
    out = out + [Picture(width: number16(bytes, part.start), height: number16(bytes, part.start + 2), start: end_of(out, first), left: signed16(bytes, part.start + 4), top: signed16(bytes, part.start + 6))]
  return out

// Pierwszy wolny bajt za obrazkami, które zaczynają się od first.
fn end_of(pictures: List<Picture>, first: Int) -> Int
  if len(pictures) == 0
    return first
  picture = at(pictures, len(pictures) - 1)
  return picture.start + picture.width * picture.height

// Kawałki pliku między dwoma znacznikami, bez krótszych niż smallest.
fn parts_between(wad: Wad, from: String, to: String, smallest: Int) -> List<Part>
  var out = []
  first = part_index(wad, from, 0)
  if first < 0
    return out
  last = part_index(wad, to, first)
  var i = first + 1
  while i < last
    part = at(wad.parts, i)
    if part.size >= smallest
      out = out + [part]
    i = i + 1
  return out

// Przy powtórzonej nazwie tekstury liczy się pierwsza.
fn first_numbers(bytes: Bytes, entries: List<Int>) -> Map<String, Int>
  var out = empty_map()
  var i = 0
  while i < len(entries)
    name = part_name(bytes, at(entries, i))
    if not has_key(out, name)
      out = put(out, name, i)
    i = i + 1
  return out

// Przy powtórzonej nazwie kawałka liczy się ostatni.
fn last_numbers(parts: List<Part>) -> Map<String, Int>
  var out = empty_map()
  var i = 0
  while i < len(parts)
    out = put(out, at(parts, i).name, i)
    i = i + 1
  return out

fn flat_starts(first: Int, count: Int) -> List<Int>
  var out = []
  while len(out) < count
    out = out + [first + len(out) * 4096]
  return out

fn draw_textures(before: Bytes, bytes: Bytes, entries: List<Int>, textures: List<Picture>, patches: List<Int>, only_shape: Bool) -> Bytes
  var out = before
  var i = 0
  while i < len(entries)
    entry = at(entries, i)
    var p = 0
    while p < number16(bytes, entry + 20)
      piece = entry + 22 + p * 10
      patch = at(patches, number16(bytes, piece + 4))
      if patch >= 0
        out = with_patch(out, at(textures, i), bytes, patch, signed16(bytes, piece), signed16(bytes, piece + 2), only_shape)
      p = p + 1
    i = i + 1
  return out

fn draw_sprites(before: Bytes, bytes: Bytes, parts: List<Part>, sprites: List<Picture>, only_shape: Bool) -> Bytes
  var out = before
  var i = 0
  while i < len(parts)
    out = with_patch(out, at(sprites, i), bytes, at(parts, i).start, 0, 0, only_shape)
    i = i + 1
  return out

fn draw_flats(before: Bytes, bytes: Bytes, parts: List<Part>, first: Int) -> Bytes
  var out = before
  var i = 0
  while i < len(parts)
    out = with_copy(out, first + i * 4096, first + i * 4096 + 4096, bytes, at(parts, i).start)
    i = i + 1
  return out

// Łata to kolumny, a kolumna to kawałki: miejsce od góry, długość, zapas, punkty, zapas.
// Przy only_shape zamiast koloru zapisuje 1.
fn with_patch(before: Bytes, picture: Picture, bytes: Bytes, patch: Int, left: Int, top: Int, only_shape: Bool) -> Bytes
  var out = before
  width = number16(bytes, patch)
  var x = 0
  while x < width
    var i = patch + number32(bytes, patch + 8 + x * 4)
    var row = -1
    while left + x >= 0 && left + x < picture.width && at(bytes, i) != 255
      // W wysokich obrazkach miejsce mniejsze od poprzedniego liczy się od niego.
      if at(bytes, i) <= row
        row = row + at(bytes, i)
      else
        row = at(bytes, i)
      count = at(bytes, i + 1)
      // Kawałek może wystawać poza obrazek, więc rysowana jest tylko część od from do to.
      from = clipped(top + row, picture.height)
      to = clipped(top + row + count, picture.height)
      spot = picture.start + (left + x) * picture.height
      if only_shape
        out = with_ones(out, spot + from, spot + to)
      else
        out = with_copy(out, spot + from, spot + to, bytes, i + 3 + from - top - row)
      i = i + count + 4
    x = x + 1
  return out

fn clipped(y: Int, height: Int) -> Int
  if y < 0
    return 0
  if y > height
    return height
  return y

fn with_ones(before: Bytes, from: Int, to: Int) -> Bytes
  var out = before
  var i = from
  while i < to
    out = replace_at(out, i, 1)
    i = i + 1
  return out

fn with_copy(before: Bytes, from: Int, to: Int, source: Bytes, source_from: Int) -> Bytes
  var out = before
  var i = from
  var j = source_from
  while i < to
    out = replace_at(out, i, at(source, j))
    i = i + 1
    j = j + 1
  return out

fn texture_series() -> List<String>
  return ["SLADRIP1 SLADRIP2 SLADRIP3", "BFALL1 BFALL2 BFALL3 BFALL4", "SFALL1 SFALL2 SFALL3 SFALL4", "BLODGR1 BLODGR2 BLODGR3 BLODGR4", "BLODRIP1 BLODRIP2 BLODRIP3 BLODRIP4", "FIREBLU1 FIREBLU2", "FIRELAV3 FIRELAVA", "FIREMAG1 FIREMAG2 FIREMAG3", "FIREWALA FIREWALB FIREWALL", "GSTFONT1 GSTFONT2 GSTFONT3", "ROCKRED1 ROCKRED2 ROCKRED3", "WFALL1 WFALL2 WFALL3 WFALL4", "DBRAIN1 DBRAIN2 DBRAIN3 DBRAIN4"]

fn flat_series() -> List<String>
  return ["NUKAGE1 NUKAGE2 NUKAGE3", "FWATER1 FWATER2 FWATER3 FWATER4", "LAVA1 LAVA2 LAVA3 LAVA4", "BLOOD1 BLOOD2 BLOOD3", "SWATER1 SWATER2 SWATER3 SWATER4", "SLIME01 SLIME02 SLIME03 SLIME04", "SLIME05 SLIME06 SLIME07 SLIME08", "SLIME09 SLIME10 SLIME11 SLIME12", "RROCK05 RROCK06 RROCK07 RROCK08"]

fn loops(series: List<String>, numbers: Map<String, Int>) -> List<List<Int>>
  var out = []
  for names in series
    var loop = []
    for name in split(names, " ")
      if has_key(numbers, name)
        loop = loop + [number_of(numbers, name)]
    if len(loop) > 1
      out = out + [loop]
  return out

fn turned(loops: List<List<Int>>, count: Int, step: Int) -> List<Int>
  var out = []
  while len(out) < count
    out = out + [len(out)]
  for loop in loops
    var i = 0
    while i < len(loop)
      out = replace_at(out, at(loop, i), at(loop, (i + step) % len(loop)))
      i = i + 1
  return out
