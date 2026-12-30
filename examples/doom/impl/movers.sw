fn door(level: Level, sector: Int, speed: Float, closes: Bool) -> Mover
  var open = 0.0
  var first = true
  for number in neighbours(level, sector)
    ceiling = at(level.sectors, number).ceiling
    if first || ceiling < open
      open = ceiling
    first = false
  var path = [open - 4.0]
  if closes
    path = path + [at(level.sectors, sector).floor]
  return Mover(sector: sector, moving: Ceiling, speed: speed, path: path, next: 0, wait: 240, resting: 0)

fn lift(level: Level, sector: Int) -> Mover
  path = [lowest_floor(level, sector), at(level.sectors, sector).floor]
  return Mover(sector: sector, moving: Floor, speed: 2.5, path: path, next: 0, wait: 180, resting: 0)

fn lowered(level: Level, sector: Int) -> Mover
  return Mover(sector: sector, moving: Floor, speed: 0.625, path: [lowest_floor(level, sector)], next: 0, wait: 0, resting: 0)

fn lowest_floor(level: Level, sector: Int) -> Float
  var lowest = at(level.sectors, sector).floor
  for number in neighbours(level, sector)
    floor = at(level.sectors, number).floor
    if floor < lowest
      lowest = floor
  return lowest

fn neighbours(level: Level, sector: Int) -> List<Int>
  var out = []
  for line in level.lines
    if line.back >= 0
      front = at(level.sides, line.front).sector
      back = at(level.sides, line.back).sector
      if front == sector && back != sector
        out = out + [back]
      if back == sector && front != sector
        out = out + [front]
  return out

fn height(level: Level, mover: Mover) -> Float
  sector = at(level.sectors, mover.sector)
  if mover.moving == Floor
    return sector.floor
  return sector.ceiling

fn advance(level: Level, mover: Mover) -> Level
  if mover.resting > 0
    return level
  target = at(mover.path, mover.next)
  now = height(level, mover)
  var new = target
  if target - now > mover.speed
    new = now + mover.speed
  if now - target > mover.speed
    new = now - mover.speed
  sector = at(level.sectors, mover.sector)
  if mover.moving == Floor
    return level with sectors: replace_at(level.sectors, mover.sector, sector with floor: new)
  return level with sectors: replace_at(level.sectors, mover.sector, sector with ceiling: new)

fn after(level: Level, mover: Mover) -> Mover | Arrived
  if mover.resting > 0
    return mover with resting: mover.resting - 1
  if height(level, mover) != at(mover.path, mover.next)
    return mover
  if mover.next + 1 == len(mover.path)
    return Arrived()
  return mover with next: mover.next + 1, resting: mover.wait
