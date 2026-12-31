// Środek obrazu to kolumna 160 i wiersz 84. Rzecz w odległości 160 ma na ekranie swój prawdziwy rozmiar.
fn view_width() -> Int
  return 320

fn view_height() -> Int
  return 168

fn middle_row() -> Float
  return 84.0

// Punkt tekstury liczy się w 65536 częściach, żeby w pętli dodawać liczby całkowite.
fn fine(x: Float) -> Int
  return floor(x * 65536.0)

fn wrapped(n: Int, size: Int) -> Int
  rest = n % size
  if rest < 0
    return rest + size
  return rest

fn between(n: Int, low: Int, high: Int) -> Int
  if n < low
    return low
  if n > high
    return high
  return n

// Pierwszy punkt obrazu, którego środek leży nie wcześniej niż x.
fn first_point(x: Float) -> Int
  return 0 - floor(0.5 - x)

fn smaller(a: Float, b: Float) -> Float
  if a < b
    return a
  return b

fn larger(a: Float, b: Float) -> Float
  if a > b
    return a
  return b

fn new_lens() -> Lens
  var slopes = []
  var angles = []
  var rows = []
  var wall_shades = []
  var flat_shades = []
  while len(slopes) < 320
    slope = (to_float(len(slopes)) + 0.5 - 160.0) / 160.0
    slopes = slopes + [slope]
    angles = angles + [0.0 - arc_tangent(slope)]
  while len(rows) < 168
    rows = rows + [160.0 / larger(abs(middle_row() - (to_float(len(rows)) + 0.5)), 0.25)]
  var light = 0
  while light < 16
    darkest = (15 - light) * 4
    var i = 0
    while i < 48
      wall_shades = wall_shades + [between(darkest - i / 2, 0, 31)]
      i = i + 1
    i = 0
    while i < 128
      flat_shades = flat_shades + [between(darkest - 160 / (i + 1) / 2, 0, 31)]
      i = i + 1
    light = light + 1
  var distant = []
  while len(distant) < 320
    distant = distant + [1000000.0]
  return Lens(slopes: slopes, angles: angles, rows: rows, wall_shades: wall_shades, flat_shades: flat_shades, zeros: bytes(filled(0, 320)), full: bytes(filled(168, 320)), distant: distant)

fn light_step(light: Int) -> Int
  return between(shift_right(between(light, 0, 255), 4), 0, 15)

// Wszystko, co jest stałe przez jedną klatkę. (ahead_x, ahead_y) to kierunek patrzenia, a (side_x, side_y) kierunek w prawo.
type Scene
  lens: Lens
  level: Level
  art: Art
  camera: Camera
  ahead_x: Float
  ahead_y: Float
  side_x: Float
  side_y: Float
  textures: List<Int>
  flats: List<Int>
  sky: Int

// To, co się zmienia przy rysowaniu. W kolumnie wolne są jeszcze wiersze od top do bottom, a open to liczba kolumn, w których coś jest wolne.
type Frame
  pixels: List<Int>
  top: Bytes
  bottom: Bytes
  depth: List<Float>
  open: Int
  planes: List<Plane>
  plane_top: Bytes
  plane_bottom: Bytes
  portals: List<Portal>
  portal_top: Bytes
  portal_bottom: Bytes

// Widoczna część podłóg albo sufitów o tej samej wysokości, obrazku i jasności. Jej wiersze w kolumnie x stoją w plane_top i plane_bottom pod numerem plane * 320 + x.
type Plane
  height: Float
  flat: Int
  light: Int
  above: Bool
  first: Int
  last: Int

// Przejście między sektorami, które może zasłaniać rzeczy za sobą. near to odwrotność odległości, a along miejsce na ścianie podzielone przez odległość.
type Portal
  first: Int
  last: Int
  near1: Float
  near2: Float
  along1: Float
  along2: Float
  start: Int
  texture: Int
  anchor: Float
  offset: Float
  light: Int
  depth: Float
  hides_above: Bool
  hides_below: Bool

fn filled(value: Int, count: Int) -> List<Int>
  var out = []
  while len(out) < count
    out = out + [value]
  return out

fn draw_view(pixels: List<Int>, lens: Lens, level: Level, art: Art, camera: Camera, sprites: List<Sprite>, tick: Int) -> List<Int>
  ahead_x = cosine(camera.angle)
  ahead_y = sine(camera.angle)
  step = tick / 8
  scene = Scene(lens: lens, level: level, art: art, camera: camera, ahead_x: ahead_x, ahead_y: ahead_y, side_x: ahead_y, side_y: 0.0 - ahead_x, textures: turned(art.texture_loops, len(art.textures), step), flats: turned(art.flat_loops, len(art.flats), step), sky: number_of(art.texture_numbers, "SKY1"))
  var frame = Frame(pixels: pixels, top: lens.zeros, bottom: lens.full, depth: lens.distant, open: 320, planes: [], plane_top: bytes([]), plane_bottom: bytes([]), portals: [], portal_top: bytes([]), portal_bottom: bytes([]))
  frame = draw_part(frame, scene, len(level.splits) - 1)
  frame = fill_gaps(frame)
  frame = frame with pixels: draw_planes(frame.pixels, scene, frame.planes, frame.plane_top, frame.plane_bottom)
  frame = draw_things(frame, scene, sprites)
  return frame.pixels

// Najpierw ta strona podziału, po której stoi gracz, potem dalsza, jeśli coś z niej widać.
fn draw_part(before: Frame, scene: Scene, part: Int) -> Frame
  if before.open == 0
    return before
  if part < 0
    return draw_room(before, scene, at(scene.level.rooms, -1 - part))
  split = at(scene.level.splits, part)
  if on_left(split, scene.camera.x, scene.camera.y)
    visible = box_visible(before, scene, split.right_box)
    frame = draw_part(before, scene, split.left)
    if visible
      return draw_part(frame, scene, split.right)
    return frame
  visible = box_visible(before, scene, split.left_box)
  frame = draw_part(before, scene, split.right)
  if visible
    return draw_part(frame, scene, split.left)
  return frame

fn draw_room(before: Frame, scene: Scene, room: Room) -> Frame
  var frame = before
  var i = room.first
  while i < room.first + room.count && frame.open > 0
    frame = draw_wall(frame, scene, at(scene.level.walls, i))
    i = i + 1
  return frame

type Ahead
  x: Float
  z: Float

// Miejsce względem gracza: x w prawo, z w przód.
fn spot(scene: Scene, x: Float, y: Float) -> Ahead
  dx = x - scene.camera.x
  dy = y - scene.camera.y
  return Ahead(x: dx * scene.side_x + dy * scene.side_y, z: dx * scene.ahead_x + dy * scene.ahead_y)

fn box_visible(frame: Frame, scene: Scene, box: Box) -> Bool
  x = scene.camera.x
  y = scene.camera.y
  if x >= box.left - 1.0 && x <= box.right + 1.0 && y >= box.bottom - 1.0 && y <= box.top + 1.0
    return true
  a = spot(scene, box.left, box.top)
  b = spot(scene, box.right, box.top)
  c = spot(scene, box.left, box.bottom)
  d = spot(scene, box.right, box.bottom)
  if a.z < 0.5 && b.z < 0.5 && c.z < 0.5 && d.z < 0.5
    return false
  if a.x + a.z < 0.0 && b.x + b.z < 0.0 && c.x + c.z < 0.0 && d.x + d.z < 0.0
    return false
  if a.z - a.x < 0.0 && b.z - b.x < 0.0 && c.z - c.x < 0.0 && d.z - d.x < 0.0
    return false
  if a.z < 1.0 || b.z < 1.0 || c.z < 1.0 || d.z < 1.0
    return true
  sa = column_of(a)
  sb = column_of(b)
  sc = column_of(c)
  sd = column_of(d)
  first = floor(smaller(smaller(sa, sb), smaller(sc, sd))) - 1
  last = 1 - floor(0.0 - larger(larger(sa, sb), larger(sc, sd)))
  return any_open(frame, between(first, 0, 320), between(last, 0, 320))

fn column_of(spot: Ahead) -> Float
  return larger(-1000.0, smaller(1000.0, 160.0 + spot.x * 160.0 / spot.z))

fn any_open(frame: Frame, first: Int, last: Int) -> Bool
  var x = first
  while x < last
    if at(frame.top, x) < at(frame.bottom, x)
      return true
    x = x + 1
  return false

// Ściana na ekranie: kolumny od first do last, a near i along jak w Portal, na początku i przyrost na kolumnę.
type Span
  first: Int
  last: Int
  near: Float
  near_step: Float
  along: Float
  along_step: Float

fn no_span() -> Span
  return Span(first: 0, last: 0, near: 0.0, near_step: 0.0, along: 0.0, along_step: 0.0)

// Obcina ścianę do tego, co widać: przed graczem i między lewym a prawym brzegiem obrazu. from i to to części długości ściany.
fn project(scene: Scene, wall: Wall) -> Span
  a = spot(scene, wall.x1, wall.y1)
  b = spot(scene, wall.x2, wall.y2)
  var x1 = a.x
  var z1 = a.z
  var x2 = b.x
  var z2 = b.z
  if (z1 < 1.0 && z2 < 1.0) || x1 * z2 - z1 * x2 >= -0.0001
    return no_span()
  var from = 0.0
  var to = 1.0
  if z1 < 1.0
    t = (1.0 - z1) / (z2 - z1)
    x1 = x1 + t * (x2 - x1)
    z1 = 1.0
    from = from + t * (to - from)
  else if z2 < 1.0
    t = (1.0 - z2) / (z1 - z2)
    x2 = x2 + t * (x1 - x2)
    z2 = 1.0
    to = to + t * (from - to)
  l1 = x1 + z1
  l2 = x2 + z2
  if l1 < 0.0 && l2 < 0.0
    return no_span()
  if l1 < 0.0
    t = l1 / (l1 - l2)
    x1 = x1 + t * (x2 - x1)
    z1 = z1 + t * (z2 - z1)
    from = from + t * (to - from)
  else if l2 < 0.0
    t = l2 / (l2 - l1)
    x2 = x2 + t * (x1 - x2)
    z2 = z2 + t * (z1 - z2)
    to = to + t * (from - to)
  r1 = z1 - x1
  r2 = z2 - x2
  if r1 < 0.0 && r2 < 0.0
    return no_span()
  if r1 < 0.0
    t = r1 / (r1 - r2)
    x1 = x1 + t * (x2 - x1)
    z1 = z1 + t * (z2 - z1)
    from = from + t * (to - from)
  else if r2 < 0.0
    t = r2 / (r2 - r1)
    x2 = x2 + t * (x1 - x2)
    z2 = z2 + t * (z1 - z2)
    to = to + t * (from - to)
  if z1 < 0.5 || z2 < 0.5
    return no_span()
  s1 = 160.0 + x1 * 160.0 / z1
  s2 = 160.0 + x2 * 160.0 / z2
  if s2 <= s1 || s2 <= 0.0 || s1 >= 320.0
    return no_span()
  first = between(first_point(s1), 0, 320)
  last = between(first_point(s2), 0, 320)
  if first >= last
    return no_span()
  near1 = 1.0 / z1
  near2 = 1.0 / z2
  along1 = from * wall.length * near1
  along2 = to * wall.length * near2
  width = 1.0 / (s2 - s1)
  skipped = larger(0.0, smaller(1.0, (to_float(first) + 0.5 - s1) * width))
  return Span(first: first, last: last, near: near1 + skipped * (near2 - near1), near_step: (near2 - near1) * width, along: along1 + skipped * (along2 - along1), along_step: (along2 - along1) * width)

fn draw_wall(before: Frame, scene: Scene, wall: Wall) -> Frame
  if wall.front < 0
    return before
  span = project(scene, wall)
  if span.first >= span.last || not any_open(before, span.first, span.last)
    return before
  side = at(scene.level.sides, wall.front)
  sector = at(scene.level.sectors, side.sector)
  if wall.back < 0
    return draw_columns(before, scene, wall, span, side, sector, sector, false)
  return draw_columns(before, scene, wall, span, side, sector, at(scene.level.sectors, at(scene.level.sides, wall.back).sector), true)

fn picture_now(numbers: List<Int>, number: Int) -> Int
  if number < 0
    return -1
  return at(numbers, number)

fn texture_height(scene: Scene, texture: Int) -> Float
  if texture < 0
    return 0.0
  return to_float(at(scene.art.textures, texture).height)

fn draw_columns(before: Frame, scene: Scene, wall: Wall, span: Span, side: Side, front: Sector, back: Sector, portal: Bool) -> Frame
  var frame = before
  eye = scene.camera.eye
  flags = at(scene.level.lines, wall.line).flags
  pegged_top = bit_and(flags, 8) != 0
  pegged_bottom = bit_and(flags, 16) != 0
  var light = front.light
  if wall.y1 == wall.y2
    light = light - 16
  else if wall.x1 == wall.x2
    light = light + 16
  shades = light_step(light) * 48
  upper = picture_now(scene.textures, side.upper)
  lower = picture_now(scene.textures, side.lower)
  middle = picture_now(scene.textures, side.middle)
  offset = wall.offset + side.x
  closed = portal && (back.ceiling <= front.floor || back.floor >= front.ceiling || back.ceiling <= back.floor)
  // Między dwoma sektorami pod niebem nie widać różnicy wysokości nieba.
  open_sky = portal && front.ceiling_sky && back.ceiling_sky
  var ceiling = front.ceiling
  if open_sky
    ceiling = back.ceiling
  has_upper = portal && not open_sky && back.ceiling < front.ceiling
  has_lower = portal && back.floor > front.floor
  draws_upper = upper >= 0 || closed
  draws_lower = lower >= 0 || closed
  var middle_anchor = front.ceiling
  var lower_anchor = back.floor
  if pegged_bottom
    middle_anchor = front.floor + texture_height(scene, middle)
    lower_anchor = ceiling
  var upper_anchor = back.ceiling + texture_height(scene, upper)
  if pegged_top
    upper_anchor = front.ceiling
  hides_above = portal && not open_sky && back.ceiling != front.ceiling
  hides_below = portal && back.floor != front.floor
  barred = portal && not closed && middle >= 0
  recorded = portal && not closed && (hides_above || hides_below || barred)
  start = len(frame.portal_top)
  if recorded
    frame = frame with portal_top: frame.portal_top + scene.lens.zeros, portal_bottom: frame.portal_bottom + scene.lens.zeros
  var ceiling_plane = -1
  var ceiling_first = 320
  var ceiling_last = 0
  var floor_plane = -1
  var floor_first = 320
  var floor_last = 0
  var near = span.near
  var along = span.along
  var near_last = near
  var along_last = along
  var x = span.first
  while x < span.last
    near_last = larger(near, 0.000001)
    along_last = along
    top = at(frame.top, x)
    bottom = at(frame.bottom, x)
    if top < bottom
      scale = 160.0 * near_last
      y_floor = between(first_point(middle_row() - (front.floor - eye) * scale), top, bottom)
      y_ceiling = between(first_point(middle_row() - (ceiling - eye) * scale), top, y_floor)
      if y_ceiling > top
        if front.ceiling_sky
          frame = frame with pixels: draw_sky(frame.pixels, scene, x, top, y_ceiling)
        else
          y_end = between(y_ceiling, 0, 84)
          if ceiling - eye > 0.01 && y_end > top
            if ceiling_plane < 0
              ceiling_plane = find_plane(frame, ceiling, picture_now(scene.flats, front.ceiling_flat), front.light, true, x, span.last)
              if ceiling_plane == len(frame.planes)
                frame = add_plane(frame, scene.lens, ceiling, picture_now(scene.flats, front.ceiling_flat), front.light, true)
            frame = frame with plane_top: replace_at(frame.plane_top, ceiling_plane * 320 + x, top), plane_bottom: replace_at(frame.plane_bottom, ceiling_plane * 320 + x, y_end)
            if x < ceiling_first
              ceiling_first = x
            ceiling_last = x
      if bottom > y_floor
        if front.floor_sky
          frame = frame with pixels: draw_sky(frame.pixels, scene, x, y_floor, bottom)
        else
          y_start = between(y_floor, 84, 168)
          if eye - front.floor > 0.01 && bottom > y_start
            if floor_plane < 0
              floor_plane = find_plane(frame, front.floor, picture_now(scene.flats, front.floor_flat), front.light, false, x, span.last)
              if floor_plane == len(frame.planes)
                frame = add_plane(frame, scene.lens, front.floor, picture_now(scene.flats, front.floor_flat), front.light, false)
            frame = frame with plane_top: replace_at(frame.plane_top, floor_plane * 320 + x, y_start), plane_bottom: replace_at(frame.plane_bottom, floor_plane * 320 + x, bottom)
            if x < floor_first
              floor_first = x
            floor_last = x
      far = 1.0 / near_last
      u = along * far + offset
      shade = at(scene.lens.wall_shades, shades + between(floor(scale * 16.0), 0, 47)) * 256
      if not portal
        frame = frame with pixels: draw_column(frame.pixels, scene, x, y_ceiling, y_floor, middle, u, middle_anchor + side.y, far, shade)
        frame = close_column(frame, x, far)
      else
        var new_top = y_ceiling
        var new_bottom = y_floor
        if has_upper && (draws_upper || front.ceiling_sky)
          y_upper = between(first_point(middle_row() - (back.ceiling - eye) * scale), new_top, new_bottom)
          if draws_upper
            frame = frame with pixels: draw_column(frame.pixels, scene, x, new_top, y_upper, upper, u, upper_anchor + side.y, far, shade)
          else
            frame = frame with pixels: draw_sky(frame.pixels, scene, x, new_top, y_upper)
          new_top = y_upper
        if has_lower && draws_lower
          y_lower = between(first_point(middle_row() - (back.floor - eye) * scale), new_top, new_bottom)
          frame = frame with pixels: draw_column(frame.pixels, scene, x, y_lower, new_bottom, lower, u, lower_anchor + side.y, far, shade)
          new_bottom = y_lower
        if new_top >= new_bottom || closed
          frame = close_column(frame, x, far)
        else
          frame = frame with top: replace_at(frame.top, x, new_top), bottom: replace_at(frame.bottom, x, new_bottom)
    if recorded
      frame = frame with portal_top: replace_at(frame.portal_top, start + x, at(frame.top, x)), portal_bottom: replace_at(frame.portal_bottom, start + x, at(frame.bottom, x))
    near = near + span.near_step
    along = along + span.along_step
    x = x + 1
  if ceiling_plane >= 0
    frame = widen_plane(frame, ceiling_plane, ceiling_first, ceiling_last)
  if floor_plane >= 0
    frame = widen_plane(frame, floor_plane, floor_first, floor_last)
  if not recorded
    return frame
  var anchor = smaller(front.ceiling, back.ceiling)
  if pegged_bottom
    anchor = larger(front.floor, back.floor) + texture_height(scene, middle)
  var bars = -1
  if barred
    bars = middle
  near_first = larger(span.near, 0.000001)
  depth = 1.0 / (0.5 * (near_first + near_last))
  return frame with portals: frame.portals + [Portal(first: span.first, last: span.last, near1: near_first, near2: near_last, along1: span.along, along2: along_last, start: start, texture: bars, anchor: anchor + side.y, offset: offset, light: light, depth: depth, hides_above: hides_above, hides_below: hides_below)]

fn close_column(frame: Frame, x: Int, far: Float) -> Frame
  return frame with top: replace_at(frame.top, x, 168), bottom: replace_at(frame.bottom, x, 0), depth: replace_at(frame.depth, x, smaller(far, at(frame.depth, x))), open: frame.open - 1

// Kolumna ściany od wiersza from do to. anchor to wysokość, na której zaczyna się tekstura.
fn draw_column(before: List<Int>, scene: Scene, x: Int, from: Int, to: Int, texture: Int, u: Float, anchor: Float, far: Float, shade: Int) -> List<Int>
  if from >= to || texture < 0
    return before
  picture = at(scene.art.textures, texture)
  texels = scene.art.texels
  colors = scene.art.colors
  size = picture.height * 65536
  column = picture.start + wrapped(floor(u), picture.width) * picture.height
  row_height = far * 0.00625
  step = fine(row_height) % size
  var v = wrapped(fine(anchor - (scene.camera.eye + (middle_row() - (to_float(from) + 0.5)) * row_height)), size)
  var pixels = before
  var spot = from * 320 + x
  end = to * 320 + x
  // Wysokość to zwykle potęga dwójki. Wtedy resztę z dzielenia przez nią daje bit_and.
  if bit_and(size, size - 1) == 0
    while spot < end
      pixels = replace_at(pixels, spot, at(colors, shade + at(texels, column + shift_right(bit_and(v, size - 1), 16))))
      spot = spot + 320
      v = v + step
    return pixels
  while spot < end
    pixels = replace_at(pixels, spot, at(colors, shade + at(texels, column + v / 65536)))
    spot = spot + 320
    v = v + step
    if v >= size
      v = v - size
  return pixels

// Niebo jest nieskończenie daleko: zależy tylko od kierunku, a nie od miejsca.
fn draw_sky(before: List<Int>, scene: Scene, x: Int, from: Int, to: Int) -> List<Int>
  if scene.sky < 0
    return before
  picture = at(scene.art.textures, scene.sky)
  column = picture.start + wrapped(floor((scene.camera.angle + at(scene.lens.angles, x)) * (512.0 / half_turn())), picture.width) * picture.height
  var pixels = before
  var y = from
  while y < to
    pixels = replace_at(pixels, y * 320 + x, at(scene.art.colors, at(scene.art.texels, column + between(y + 16, 0, picture.height - 1))))
    y = y + 1
  return pixels

// Numer płaszczyzny, do której można dopisać kolumny od first do last, albo numer następnej, jeszcze nieistniejącej.
fn find_plane(frame: Frame, height: Float, flat: Int, light: Int, above: Bool, first: Int, last: Int) -> Int
  var i = 0
  while i < len(frame.planes)
    plane = at(frame.planes, i)
    if plane.height == height && plane.flat == flat && plane.light == light && plane.above == above
      if not plane_taken(frame, i, plane, first, last)
        return i
    i = i + 1
  return i

fn plane_taken(frame: Frame, number: Int, plane: Plane, first: Int, last: Int) -> Bool
  var x = first
  if plane.first > x
    x = plane.first
  while x < last && x <= plane.last
    if at(frame.plane_top, number * 320 + x) < at(frame.plane_bottom, number * 320 + x)
      return true
    x = x + 1
  return false

fn add_plane(frame: Frame, lens: Lens, height: Float, flat: Int, light: Int, above: Bool) -> Frame
  return frame with planes: frame.planes + [Plane(height: height, flat: flat, light: light, above: above, first: 320, last: -1)], plane_top: frame.plane_top + lens.full, plane_bottom: frame.plane_bottom + lens.zeros

fn widen_plane(frame: Frame, number: Int, first: Int, last: Int) -> Frame
  var plane = at(frame.planes, number)
  if first < plane.first
    plane = plane with first: first
  if last > plane.last
    plane = plane with last: last
  return frame with planes: replace_at(frame.planes, number, plane)

fn fill_gaps(before: Frame) -> Frame
  var frame = before
  var x = 0
  while x < 320 && frame.open > 0
    var y = at(frame.top, x)
    while y < at(frame.bottom, x)
      frame = frame with pixels: replace_at(frame.pixels, y * 320 + x, 921106)
      y = y + 1
    x = x + 1
  return frame

fn draw_planes(before: List<Int>, scene: Scene, planes: List<Plane>, tops: Bytes, bottoms: Bytes) -> List<Int>
  var pixels = before
  var starts = filled(0, 168)
  var number = 0
  while number < len(planes)
    plane = at(planes, number)
    if plane.flat >= 0
      var top = 168
      var bottom = 0
      var x = plane.first
      while x <= plane.last + 1
        var new_top = 168
        var new_bottom = 0
        if x <= plane.last
          new_top = at(tops, number * 320 + x)
          new_bottom = at(bottoms, number * 320 + x)
        // Wiersze, które się tu kończą, można już narysować. Pozostałym zapisuje się początek.
        while top < new_top && top < bottom
          pixels = draw_row(pixels, scene, plane, top, at(starts, top), x)
          top = top + 1
        while bottom > new_bottom && bottom > top
          bottom = bottom - 1
          pixels = draw_row(pixels, scene, plane, bottom, at(starts, bottom), x)
        var y = new_top
        while y < top && y < new_bottom
          starts = replace_at(starts, y, x)
          y = y + 1
        var z = new_bottom
        while z > bottom && z > y
          z = z - 1
          starts = replace_at(starts, z, x)
        top = new_top
        bottom = new_bottom
        x = x + 1
    number = number + 1
  return pixels

// Wiersz podłogi albo sufitu. Cały jest w tej samej odległości, więc ma jedną jasność i stały krok po obrazku 64 na 64.
fn draw_row(before: List<Int>, scene: Scene, plane: Plane, y: Int, from: Int, to: Int) -> List<Int>
  texels = scene.art.texels
  colors = scene.art.colors
  flat = at(scene.art.flats, plane.flat)
  far = abs(plane.height - scene.camera.eye) * at(scene.lens.rows, y)
  shade = at(scene.lens.flat_shades, light_step(plane.light) * 128 + between(floor(far * 0.0625), 0, 127)) * 256
  slope = at(scene.lens.slopes, from)
  size = 64 * 65536
  var u = wrapped(fine(scene.camera.x + far * (scene.ahead_x + scene.side_x * slope)), size)
  var v = wrapped(fine(0.0 - (scene.camera.y + far * (scene.ahead_y + scene.side_y * slope))), size)
  u_step = wrapped(fine(far * (scene.side_x * 0.00625)), size)
  v_step = wrapped(fine((0.0 - far) * (scene.side_y * 0.00625)), size)
  var pixels = before
  var spot = y * 320 + from
  end = y * 320 + to
  while spot < end
    pixels = replace_at(pixels, spot, at(colors, shade + at(texels, flat + bit_and(shift_right(v, 10), 4032) + bit_and(shift_right(u, 16), 63))))
    u = u + u_step
    v = v + v_step
    spot = spot + 1
  return pixels

// Widoczna rzecz i jej miejsce względem gracza.
type Seen
  sprite: Sprite
  x: Float
  z: Float

fn draw_things(before: Frame, scene: Scene, sprites: List<Sprite>) -> Frame
  var seen = []
  for sprite in sprites
    place = spot(scene, sprite.x, sprite.y)
    if place.z >= 4.0 && abs(place.x) <= place.z * 1.6 + 128.0
      seen = seen + [Seen(sprite: sprite, x: place.x, z: place.z)]
  things = sort_by(seen, s => 0.0 - s.z)
  var bars = []
  var i = len(before.portals)
  while i > 0
    i = i - 1
    if at(before.portals, i).texture >= 0
      bars = bars + [at(before.portals, i)]
  sorted = sort_by(bars, b => 0.0 - b.depth)
  var frame = before
  var next = 0
  for thing in things
    while next < len(sorted) && at(sorted, next).depth > thing.z
      frame = draw_bars(frame, scene, at(sorted, next))
      next = next + 1
    frame = draw_thing(frame, scene, thing)
  while next < len(sorted)
    frame = draw_bars(frame, scene, at(sorted, next))
    next = next + 1
  return frame

fn draw_thing(before: Frame, scene: Scene, thing: Seen) -> Frame
  picture = at(scene.art.sprites, thing.sprite.picture)
  near = 1.0 / thing.z
  scale = 160.0 * near
  left = 160.0 + thing.x * 160.0 * near - to_float(picture.left) * scale
  right = left + to_float(picture.width) * scale
  var above = to_float(picture.top)
  if picture.top == 0
    above = to_float(picture.height)
  top = middle_row() - (thing.sprite.floor + above - scene.camera.eye) * scale
  bottom = top + to_float(picture.height) * scale
  if right <= 0.0 || left >= 320.0 || bottom <= 0.0 || top >= 168.0
    return before
  first = between(first_point(left), 0, 320)
  last = between(first_point(right), 0, 320)
  // Numery przejść, które mogą zasłaniać tę rzecz.
  var hiding = []
  var i = 0
  while i < len(before.portals)
    portal = at(before.portals, i)
    if portal.last > first && portal.first < last && (portal.near1 > near || portal.near2 > near) && (portal.hides_above || portal.hides_below)
      hiding = hiding + [i]
    i = i + 1
  light = at(scene.level.sectors, thing.sprite.sector).light
  point = thing.z * 0.00625
  shade = at(scene.lens.wall_shades, light_step(light) * 48 + between(floor(scale * 16.0), 0, 47)) * 256
  var frame = before
  var x = first
  while x < last
    if thing.z < at(frame.depth, x)
      var from = 0
      var to = 168
      for number in hiding
        portal = at(frame.portals, number)
        if x >= portal.first && x < portal.last && near_at(portal, x) > near
          if portal.hides_above
            from = between(at(frame.portal_top, portal.start + x), from, 168)
          if portal.hides_below
            to = between(at(frame.portal_bottom, portal.start + x), 0, to)
      if from < to
        y = between(first_point(top), from, to)
        end = between(first_point(bottom), from, to)
        column = between(floor((to_float(x) + 0.5 - left) * point), 0, picture.width - 1)
        frame = frame with pixels: draw_cutout(frame.pixels, scene, picture, column, x, y, end, fine((to_float(y) + 0.5 - top) * point), fine(point), shade)
    x = x + 1
  return frame

// Odwrotność odległości do przejścia w kolumnie x.
fn near_at(portal: Portal, x: Int) -> Float
  if portal.last - portal.first < 2
    return portal.near1
  part = to_float(x - portal.first) / (to_float(portal.last - portal.first) - 1.0)
  return portal.near1 + part * (portal.near2 - portal.near1)

// Krata albo inna przezroczysta tekstura w przejściu.
fn draw_bars(before: Frame, scene: Scene, portal: Portal) -> Frame
  picture = at(scene.art.textures, portal.texture)
  var part = 0.0
  if portal.last - portal.first > 1
    part = 1.0 / to_float(portal.last - portal.first - 1)
  shades = light_step(portal.light) * 48
  var frame = before
  var x = portal.first
  while x < portal.last
    from = at(frame.portal_top, portal.start + x)
    to = at(frame.portal_bottom, portal.start + x)
    t = to_float(x - portal.first) * part
    near = portal.near1 + t * (portal.near2 - portal.near1)
    far = 1.0 / near
    if from < to && far < at(frame.depth, x)
      scale = 160.0 * near
      u = (portal.along1 + t * (portal.along2 - portal.along1)) * far + portal.offset
      point = far * 0.00625
      shade = at(scene.lens.wall_shades, shades + between(floor(scale * 16.0), 0, 47)) * 256
      y = between(first_point(middle_row() - (portal.anchor - scene.camera.eye) * scale), from, to)
      end = between(first_point(middle_row() - (portal.anchor - to_float(picture.height) - scene.camera.eye) * scale), from, to)
      v = fine(portal.anchor - (scene.camera.eye + (middle_row() - (to_float(y) + 0.5)) * point))
      frame = frame with pixels: draw_cutout(frame.pixels, scene, picture, wrapped(floor(u), picture.width), x, y, end, v, fine(point), shade)
    x = x + 1
  return frame

// Kolumna obrazka z dziurami, od wiersza from do to.
fn draw_cutout(before: List<Int>, scene: Scene, picture: Picture, column: Int, x: Int, from: Int, to: Int, first: Int, step: Int, shade: Int) -> List<Int>
  texels = scene.art.texels
  solid = scene.art.solid
  colors = scene.art.colors
  start = picture.start + column * picture.height
  size = picture.height * 65536
  var pixels = before
  var v = first
  var spot = from * 320 + x
  end = to * 320 + x
  while spot < end
    if v >= 0 && v < size
      texel = start + shift_right(v, 16)
      if at(solid, texel) == 1
        pixels = replace_at(pixels, spot, at(colors, shade + at(texels, texel)))
    v = v + step
    spot = spot + 320
  return pixels
