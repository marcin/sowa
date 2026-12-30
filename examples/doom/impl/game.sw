fn new_game(level: Level, art: Art) -> Game
  var game = Game(
    progress: Playing,
    level: level,
    player: Player(spot: Spot(x: 0.0, y: 0.0), speed: Spot(x: 0.0, y: 0.0), feet: 0.0, eye: 0.0, angle: 0.0),
    movers: [],
    items: [],
    scenery: [],
    solids: [],
    twins: twin_switches(art),
    health: 100,
    blue_key: false,
    secrets: 0,
    tick: 0,
    message: "ZNAJDŹ WYJŚCIE",
    message_until: 240
  )
  for thing in level.things
    if thing.kind == 1
      game = game with player: standing(level, thing)
    picture = number_of(art.sprite_numbers, picture_name(thing.kind))
    if picture >= 0 && is_placed(thing)
      spot = Spot(x: thing.x, y: thing.y)
      item = Item(spot: spot, kind: thing.kind, picture: picture, sector: sector_at(level, thing.x, thing.y))
      if is_item(thing.kind)
        game = game with items: game.items + [item]
      else
        game = game with scenery: game.scenery + [item]
      if is_solid(thing.kind)
        game = game with solids: game.solids + [spot]
  return game

fn standing(level: Level, thing: Thing) -> Player
  feet = at(level.sectors, sector_at(level, thing.x, thing.y)).floor
  angle = to_float(thing.angle) * half_turn() / 180.0
  return Player(spot: Spot(x: thing.x, y: thing.y), speed: Spot(x: 0.0, y: 0.0), feet: feet, eye: feet + 41.0, angle: angle)

// Przełącznik ma dwa obrazki o nazwach, które różnią się jedną cyfrą: SW1GRAY i SW2GRAY.
fn twin_switches(art: Art) -> Map<Int, Int>
  var twins = empty_map()
  for name in keys(art.texture_numbers)
    if starts_with(name, "SW1")
      twin = number_of(art.texture_numbers, "SW2" + drop_prefix(name, "SW1"))
      if twin >= 0
        twins = put(twins, number_of(art.texture_numbers, name), twin)
  return twins

fn step(game: Game, pressed: List<String>, held: List<String>) -> Game
  if game.progress != Playing
    return game
  var next = move_player(game with tick: game.tick + 1, held)
  if contains(pressed, "space") || contains(pressed, "e")
    next = use(next)
  next = run_movers(next)
  return look_around(settle(next))

fn move_player(before: Game, held: List<String>) -> Game
  player = before.player
  turn = pull(held, ["left"], ["right"])
  angle = turned_by(player.angle, turn * 0.04)
  var power = 0.7
  if contains(held, "shift")
    power = 1.1
  ahead = pull(held, ["up", "w"], ["down", "s"]) * power
  aside = pull(held, ["d"], ["a"]) * power
  speed = Spot(
    x: slowed(player.speed.x + cosine(angle) * ahead + sine(angle) * aside),
    y: slowed(player.speed.y + sine(angle) * ahead - cosine(angle) * aside)
  )
  if speed.x == 0.0 && speed.y == 0.0
    return before with player: (player with angle: angle, speed: speed)
  wanted = Spot(x: player.spot.x + speed.x, y: player.spot.y + speed.y)
  spot = walk(before.level, before.solids, player.spot, wanted, player.feet)
  moved = Spot(x: spot.x - player.spot.x, y: spot.y - player.spot.y)
  game = before with player: (player with angle: angle, speed: moved, spot: spot)
  return cross_lines(game, player.spot, spot)

// 1.0, gdy trzymany jest klawisz z more, -1.0, gdy z less, a 0.0, gdy żaden albo oba.
fn pull(held: List<String>, more: List<String>, less: List<String>) -> Float
  var out = 0.0
  if len(held.filter(k => contains(more, k))) > 0
    out = out + 1.0
  if len(held.filter(k => contains(less, k))) > 0
    out = out - 1.0
  return out

fn turned_by(angle: Float, turn: Float) -> Float
  out = angle + turn
  if out > half_turn()
    return out - 2.0 * half_turn()
  if out < 0.0 - half_turn()
    return out + 2.0 * half_turn()
  return out

fn slowed(speed: Float) -> Float
  if abs(speed) < 0.05
    return 0.0
  return speed * 0.9

// Linie, które działają, gdy się przez nie przejdzie: 2 otwiera drzwi na stałe, a 88 uruchamia windę.
fn cross_lines(before: Game, from: Spot, to: Spot) -> Game
  var game = before
  for line in before.level.lines
    if line.special == 2 || line.special == 88
      match crossing(line, from, to)
        NotCrossed => game = game
        Float => game = start_tagged(game, line)
  return game

fn start_tagged(before: Game, line: Line) -> Game
  var game = before
  var number = 0
  for sector in before.level.sectors
    if sector.tag == line.tag
      if line.special == 2
        game = start(game, door(game.level, number, 1.25, false), true)
      else if line.special == 23
        game = start(game, lowered(game.level, number), false)
      else
        game = start(game, lift(game.level, number), false)
    number = number + 1
  return game

// Drzwi można otworzyć ponownie, gdy się zamykają. Winda najpierw kończy jazdę.
fn start(game: Game, mover: Mover, again: Bool) -> Game
  others = game.movers.filter(m => m.sector != mover.sector)
  if len(others) < len(game.movers) && not again
    return game
  return game with movers: others + [mover]

// Spacja działa na najbliższą linię przed graczem, najwyżej 64 od niego.
fn use(game: Game) -> Game
  from = game.player.spot
  to = Spot(x: from.x + 64.0 * cosine(game.player.angle), y: from.y + 64.0 * sine(game.player.angle))
  var nearest = -1
  var nearest_way = 2.0
  var number = 0
  for line in game.level.lines
    if line.special != 0 || not is_open(game.level, line)
      match crossing(line, from, to)
        NotCrossed => nearest = nearest
        Float way =>
          if way < nearest_way
            nearest = number
            nearest_way = way
    number = number + 1
  if nearest < 0 || not is_in_front(at(game.level.lines, nearest), from)
    return game
  return press(game, nearest)

fn is_open(level: Level, line: Line) -> Bool
  if line.back < 0
    return false
  front = at(level.sectors, at(level.sides, line.front).sector)
  back = at(level.sectors, at(level.sides, line.back).sector)
  return front.ceiling > back.floor && back.ceiling > front.floor && back.ceiling > back.floor

// Numery działań z pliku WAD: 1, 26 i 117 to drzwi, 62 winda, 23 opuszczana podłoga, a 11 wyjście.
fn press(game: Game, number: Int) -> Game
  line = at(game.level.lines, number)
  if line.special == 26 && not game.blue_key
    return say(game, "POTRZEBNY NIEBIESKI KLUCZ")
  if line.special == 1 || line.special == 26
    return open_door(game, line, 1.25)
  if line.special == 117
    return open_door(game, line, 5.0)
  if line.special == 62 || line.special == 23
    return start_tagged(switched(game, line), line)
  if line.special == 11
    return switched(game, line) with progress: Won
  return game

fn open_door(game: Game, line: Line, speed: Float) -> Game
  return start(game, door(game.level, at(game.level.sides, line.back).sector, speed, true), true)

fn switched(game: Game, line: Line) -> Game
  side = at(game.level.sides, line.front)
  new = side with upper: twin(game, side.upper), lower: twin(game, side.lower), middle: twin(game, side.middle)
  return game with level: (game.level with sides: replace_at(game.level.sides, line.front, new))

fn twin(game: Game, texture: Int) -> Int
  return get(game.twins, texture) as Int or texture

fn say(game: Game, message: String) -> Game
  return game with message: message, message_until: game.tick + 150

fn run_movers(before: Game) -> Game
  var game = before with movers: []
  for mover in before.movers
    level = advance(game.level, mover)
    if mover.moving == Ceiling && height(level, mover) < height(game.level, mover) && is_squeezed(level, game.player)
      game = game with movers: game.movers + [mover with next: 0]
    else
      game = game with level: level
      match after(level, mover)
        Mover m => game = game with movers: game.movers + [m]
        Arrived => game = game
  return game

fn is_squeezed(level: Level, player: Player) -> Bool
  return contact(level, player.spot, player.spot, player.feet).ceiling - player.feet < 56.0

// Stopy są zawsze na podłodze, a oczy doganiają je płynnie, więc schody i spadanie nie szarpią obrazem.
fn settle(game: Game) -> Game
  player = game.player
  feet = contact(game.level, player.spot, player.spot, player.feet).floor
  eye = player.eye + (feet + 41.0 - player.eye) * 0.2
  return game with player: (player with feet: feet, eye: eye)

// Zbieranie rzeczy, sekrety i podłoga, która odbiera życie.
fn look_around(before: Game) -> Game
  var game = before
  for item in before.items
    if is_near(before, item)
      game = take(game, item)
  if len(game.items) > 0
    game = game with items: game.items.filter(i => not is_near(before, i))
  number = sector_at(game.level, game.player.spot.x, game.player.spot.y)
  sector = at(game.level.sectors, number)
  if sector.special == 9
    found = game.level with sectors: replace_at(game.level.sectors, number, sector with special: 0)
    game = say((game with level: found, secrets: game.secrets + 1), "SEKRET!")
  if sector.special == 7 && game.tick % 55 == 0
    game = game with health: game.health - 5
  if game.health <= 0
    return game with progress: Lost
  return game

fn is_near(game: Game, item: Item) -> Bool
  spot = game.player.spot
  if abs(item.spot.x - spot.x) >= 36.0 || abs(item.spot.y - spot.y) >= 36.0
    return false
  return abs(at(game.level.sectors, item.sector).floor - game.player.feet) <= 56.0

// Klucz, mała i duża apteczka, kula życia i premia do zdrowia. Reszta liczy się tylko jako zebrana.
fn take(game: Game, item: Item) -> Game
  if item.kind == 5
    return say((game with blue_key: true), "MASZ NIEBIESKI KLUCZ")
  if item.kind == 2011
    return healed(game, 10, 100)
  if item.kind == 2012
    return healed(game, 25, 100)
  if item.kind == 2013
    return say(healed(game, 100, 200), "KULA ŻYCIA!")
  if item.kind == 2014
    return healed(game, 1, 200)
  return game

fn healed(game: Game, points: Int, most: Int) -> Game
  if game.health >= most
    return game
  if game.health + points > most
    return game with health: most
  return game with health: game.health + points

fn camera(game: Game) -> Camera
  player = game.player
  return Camera(x: player.spot.x, y: player.spot.y, eye: player.eye, angle: player.angle)

fn sprites(game: Game) -> List<Sprite>
  var out = []
  for item in game.scenery
    out = out + [sprite(game, item)]
  for item in game.items
    out = out + [sprite(game, item)]
  return out

fn sprite(game: Game, item: Item) -> Sprite
  return Sprite(x: item.spot.x, y: item.spot.y, floor: at(game.level.sectors, item.sector).floor, sector: item.sector, picture: item.picture)
