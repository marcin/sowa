fn half_width() -> Float
  return 16.0

fn contact(level: Level, from: Spot, to: Spot, feet: Float) -> Contact
  sector = at(level.sectors, sector_at(level, to.x, to.y))
  var floor = sector.floor
  var ceiling = sector.ceiling
  var blocking = -1
  var number = 0
  for line in level.lines
    if touches(line, to)
      var free = false
      if line.back >= 0
        front = at(level.sectors, at(level.sides, line.front).sector)
        back = at(level.sectors, at(level.sides, line.back).sector)
        bottom = higher(front.floor, back.floor)
        top = lower_of(front.ceiling, back.ceiling)
        free = bit_and(line.flags, 1) == 0 && top - higher(bottom, feet) >= 56.0 && bottom - feet <= 24.0
        floor = higher(floor, bottom)
        ceiling = lower_of(ceiling, top)
      if not free && not (touches(line, from) && distance(line, to) >= distance(line, from))
        blocking = number
    number = number + 1
  return Contact(floor: floor, ceiling: ceiling, line: blocking)

fn higher(a: Float, b: Float) -> Float
  if a > b
    return a
  return b

fn lower_of(a: Float, b: Float) -> Float
  if a < b
    return a
  return b

// Dodatnie po lewej stronie linii, ujemne po prawej, a wielkość to odległość razy długość linii.
fn side_of(line: Line, spot: Spot) -> Float
  return (line.x2 - line.x1) * (spot.y - line.y1) - (line.y2 - line.y1) * (spot.x - line.x1)

fn distance(line: Line, spot: Spot) -> Float
  return abs(side_of(line, spot))

fn is_in_front(line: Line, spot: Spot) -> Bool
  return side_of(line, spot) < 0.0

fn touches(line: Line, spot: Spot) -> Bool
  size = half_width()
  if spot.x + size <= line.x1 && spot.x + size <= line.x2 || spot.x - size >= line.x1 && spot.x - size >= line.x2
    return false
  if spot.y + size <= line.y1 && spot.y + size <= line.y2 || spot.y - size >= line.y1 && spot.y - size >= line.y2
    return false
  return distance(line, spot) < size * (abs(line.x2 - line.x1) + abs(line.y2 - line.y1))

fn walk(level: Level, solids: List<Spot>, from: Spot, to: Spot, feet: Float) -> Spot
  first = contact(level, from, to, feet)
  if first.line < 0 && not is_occupied(solids, from, to)
    return to
  var tries = [Spot(x: to.x, y: from.y), Spot(x: from.x, y: to.y)]
  if first.line >= 0
    tries = [along(at(level.lines, first.line), from, to)] + tries
  for spot in tries
    if contact(level, from, spot, feet).line < 0 && not is_occupied(solids, from, spot)
      return spot
  return from

// Część ruchu równoległa do linii.
fn along(line: Line, from: Spot, to: Spot) -> Spot
  dx = line.x2 - line.x1
  dy = line.y2 - line.y1
  part = ((to.x - from.x) * dx + (to.y - from.y) * dy) / (dx * dx + dy * dy)
  return Spot(x: from.x + dx * part, y: from.y + dy * part)

// Rzeczy też są kwadratami o boku 32. Od takiej, której gracz już dotyka, może się odsunąć.
fn is_occupied(solids: List<Spot>, from: Spot, to: Spot) -> Bool
  for solid in solids
    after = higher(abs(solid.x - to.x), abs(solid.y - to.y))
    if after < 2.0 * half_width() && after < higher(abs(solid.x - from.x), abs(solid.y - from.y))
      return true
  return false

fn crossing(line: Line, from: Spot, to: Spot) -> Float | NotCrossed
  dx = to.x - from.x
  dy = to.y - from.y
  line_dx = line.x2 - line.x1
  line_dy = line.y2 - line.y1
  turn = dx * line_dy - dy * line_dx
  if turn == 0.0
    return NotCrossed()
  way = ((line.x1 - from.x) * line_dy - (line.y1 - from.y) * line_dx) / turn
  place = ((line.x1 - from.x) * dy - (line.y1 - from.y) * dx) / turn
  if way < 0.0 || way > 1.0 || place < 0.0 || place > 1.0
    return NotCrossed()
  return way
