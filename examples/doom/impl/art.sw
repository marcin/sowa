fn read_art(wad: Wad) -> Art | BadWad
  for name in ["PLAYPAL", "COLORMAP", "PNAMES", "TEXTURE1", "F_START", "F_END"]
    if part_index(wad, name, 0) < 0
      return BadWad(message: "w pliku WAD brakuje " + name)
  var art = Art(texels: empty_bytes(), solid: empty_bytes(), textures: [], flats: [], sprites: [], texture_numbers: empty_map(), flat_numbers: empty_map(), sprite_numbers: empty_map(), texture_loops: [], flat_loops: [], colors: read_colors(wad))
  patches = patch_parts(wad)
  for table in ["TEXTURE1", "TEXTURE2"]
    if part_index(wad, table, 0) >= 0
      art = add_textures(art, wad, at(wad.parts, part_index(wad, table, 0)).start, patches)
  art = add_flats(art, wad)
  art = add_sprites(art, wad)
  return art with texture_loops: loops(texture_series(), art.texture_numbers), flat_loops: loops(flat_series(), art.flat_numbers)

fn empty_bytes() -> Bytes
  return bytes([])

fn zeros(count: Int) -> Bytes
  if count == 0
    return empty_bytes()
  half = zeros(count / 2)
  if count % 2 == 0
    return half + half
  return half + half + bytes([0])

fn part_bytes(wad: Wad, start: Int, count: Int) -> Bytes
  var out = []
  while len(out) < count
    out = out + [at(wad.bytes, start + len(out))]
  return bytes(out)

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

fn add_textures(before: Art, wad: Wad, table: Int, patches: List<Int>) -> Art
  var art = before
  var i = 0
  while i < number32(wad.bytes, table)
    entry = table + number32(wad.bytes, table + 4 + i * 4)
    name = part_name(wad.bytes, entry)
    picture = Picture(width: number16(wad.bytes, entry + 12), height: number16(wad.bytes, entry + 14), start: len(art.texels), left: 0, top: 0)
    art = add_blank(art, picture)
    var p = 0
    while p < number16(wad.bytes, entry + 20)
      piece = entry + 22 + p * 10
      patch = at(patches, number16(wad.bytes, piece + 4))
      if patch >= 0
        art = draw_patch(art, picture, wad.bytes, patch, signed16(wad.bytes, piece), signed16(wad.bytes, piece + 2))
      p = p + 1
    if not has_key(art.texture_numbers, name)
      art = art with texture_numbers: put(art.texture_numbers, name, len(art.textures))
    art = art with textures: art.textures + [picture]
    i = i + 1
  return art

fn add_blank(art: Art, picture: Picture) -> Art
  blank = zeros(picture.width * picture.height)
  return art with texels: art.texels + blank, solid: art.solid + blank

fn draw_patch(art: Art, picture: Picture, bytes: Bytes, patch: Int, left: Int, top: Int) -> Art
  return art with texels: with_patch(art.texels, picture, bytes, patch, left, top, false), solid: with_patch(art.solid, picture, bytes, patch, left, top, true)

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
      var j = 0
      while j < count
        y = top + row + j
        if y >= 0 && y < picture.height
          spot = picture.start + (left + x) * picture.height + y
          if only_shape
            out = replace_at(out, spot, 1)
          else
            out = replace_at(out, spot, at(bytes, i + 3 + j))
        j = j + 1
      i = i + count + 4
    x = x + 1
  return out

fn add_flats(before: Art, wad: Wad) -> Art
  var art = before
  var i = part_index(wad, "F_START", 0) + 1
  while i < part_index(wad, "F_END", 0)
    part = at(wad.parts, i)
    if part.size >= 4096
      art = art with flat_numbers: put(art.flat_numbers, part.name, len(art.flats)), flats: art.flats + [len(art.texels)], texels: art.texels + part_bytes(wad, part.start, 4096)
    i = i + 1
  return art

fn add_sprites(before: Art, wad: Wad) -> Art
  var art = before
  first = part_index(wad, "S_START", 0)
  if first < 0
    return art
  var i = first + 1
  while i < part_index(wad, "S_END", first)
    part = at(wad.parts, i)
    if part.size > 8
      picture = Picture(width: number16(wad.bytes, part.start), height: number16(wad.bytes, part.start + 2), start: len(art.texels), left: signed16(wad.bytes, part.start + 4), top: signed16(wad.bytes, part.start + 6))
      art = add_sprite_blank(art, picture)
      art = draw_patch(art, picture, wad.bytes, part.start, 0, 0)
      art = art with sprite_numbers: put(art.sprite_numbers, part.name, len(art.sprites)), sprites: art.sprites + [picture]
    i = i + 1
  return art

// Podłogi nie mają miejsca w solid, więc najpierw trzeba je wyrównać do texels.
fn add_sprite_blank(art: Art, picture: Picture) -> Art
  if len(art.solid) < len(art.texels)
    return add_blank(art with solid: art.solid + zeros(len(art.texels) - len(art.solid)), picture)
  return add_blank(art, picture)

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
