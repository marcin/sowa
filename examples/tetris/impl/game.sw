fn columns() -> Int
  return 10

fn rows() -> Int
  return 20

fn shapes() -> List<Shape>
  return [I, O, T, S, Z, J, L]

// Klocek bez obrotu. Obraca się cały kwadrat.
fn drawing(shape: Shape) -> List<String>
  match shape
    I => return ["....", "####", "....", "...."]
    O => return ["##", "##"]
    T => return [".#.", "###", "..."]
    S => return [".##", "##.", "..."]
    Z => return ["##.", ".##", "..."]
    J => return ["#..", "###", "..."]
    L => return ["..#", "###", "..."]

// ---------- plansza ----------

fn empty_row() -> List<Cell>
  return [Empty, Empty, Empty, Empty, Empty, Empty, Empty, Empty, Empty, Empty]

fn empty_board() -> Board
  var out = []
  while len(out) < columns() * rows()
    out = out + empty_row()
  return out

fn on_board(spot: Spot) -> Bool
  return spot.x >= 0 && spot.x < columns() && spot.y >= 0 && spot.y < rows()

fn clear_lines(board: Board) -> Cleared
  var kept = []
  var count = 0
  var y = 0
  while y < rows()
    row = board_row(board, y)
    if contains(row, Empty)
      kept = kept + row
    else
      count = count + 1
    y = y + 1
  var top = []
  while len(top) < count * columns()
    top = top + empty_row()
  return Cleared(board: top + kept, count: count)

fn board_row(board: Board, y: Int) -> List<Cell>
  var out = []
  var x = 0
  while x < columns()
    out = out + [at(board, y * columns() + x)]
    x = x + 1
  return out

// ---------- klocek ----------

fn start(shape: Shape) -> Piece
  x = (columns() - len(drawing(shape))) / 2
  return Piece(shape: shape, turn: 0, x: x, y: 0)

fn spots(piece: Piece) -> List<Spot>
  drawn = drawing(piece.shape)
  size = len(drawn)
  var out = []
  var y = 0
  while y < size
    var x = 0
    while x < size
      from = before_turns(Spot(x: x, y: y), piece.turn, size)
      if at(chars(at(drawn, from.y)), from.x) == "#"
        out = out + [Spot(x: piece.x + x, y: piece.y + y)]
      x = x + 1
    y = y + 1
  return out

// Skąd po obrotach w prawo wzięła się kratka kwadratu o boku size.
fn before_turns(spot: Spot, turns: Int, size: Int) -> Spot
  var out = spot
  var left = turns
  while left > 0
    out = Spot(x: out.y, y: size - 1 - out.x)
    left = left - 1
  return out

fn fits(board: Board, piece: Piece) -> Bool
  for spot in spots(piece)
    if not on_board(spot)
      return false
    if at(board, spot.y * columns() + spot.x) != Empty
      return false
  return true

fn moved(board: Board, piece: Piece, by: Int) -> Piece
  to = piece with x: piece.x + by
  if fits(board, to)
    return to
  return piece

// Przy ścianie i obok innych klocków obrót może się nie mieścić, więc klocek odsuwa się wtedy o kratkę
// albo dwie.
fn turned(board: Board, piece: Piece) -> Piece
  to = piece with turn: (piece.turn + 1) % 4
  for by in [0, -1, 1, -2, 2]
    tried = to with x: to.x + by
    if fits(board, tried)
      return tried
  return piece

fn landed(board: Board, piece: Piece) -> Piece
  var out = piece
  while fits(board, out with y: out.y + 1)
    out = out with y: out.y + 1
  return out

// ---------- gra ----------

fn new_game(first: Shape, next: Shape) -> Game
  return Game(
    board: empty_board(),
    piece: start(first),
    next: next,
    score: 0,
    lines: 0,
    waiting: 0,
    holding: 0,
    over: false
  )

fn step(game: Game, pressed: List<String>, held: List<String>, drawn: Shape) -> Game
  if game.over
    if contains(pressed, "enter")
      return new_game(game.next, drawn)
    return game
  after = steered(game, pressed, held)
  if contains(pressed, "space")
    return settled(after with piece: landed(after.board, after.piece), drawn)
  return fallen(after, held, drawn)

fn steered(game: Game, pressed: List<String>, held: List<String>) -> Game
  var piece = game.piece
  if contains(pressed, "up")
    piece = turned(game.board, piece)
  piece = moved(game.board, piece, side(pressed))
  if slides(game.holding)
    piece = moved(game.board, piece, side(held))
  var holding = 0
  if side(held) != 0
    holding = game.holding + 1
  return game with piece: piece, holding: holding

fn side(keys: List<String>) -> Int
  var out = 0
  if contains(keys, "left")
    out = out - 1
  if contains(keys, "right")
    out = out + 1
  return out

// Trzymana strzałka przesuwa klocek dopiero po chwili, a potem co 3 klatki.
fn slides(holding: Int) -> Bool
  return holding >= 12 && holding % 3 == 0

fn fallen(game: Game, held: List<String>, drawn: Shape) -> Game
  var pause = frames_per_row(level(game.lines))
  if contains(held, "down")
    pause = 2
  if game.waiting + 1 < pause
    return game with waiting: game.waiting + 1
  below = game.piece with y: game.piece.y + 1
  if fits(game.board, below)
    return game with piece: below, waiting: 0
  return settled(game, drawn)

// Klocek zostaje na planszy, a na górze pojawia się następny. Gdy nie ma na niego miejsca, gra się kończy.
fn settled(game: Game, drawn: Shape) -> Game
  var board = game.board
  for spot in spots(game.piece)
    if on_board(spot)
      board = replace_at(board, spot.y * columns() + spot.x, game.piece.shape)
  cleared = clear_lines(board)
  piece = start(game.next)
  return (game with
    board: cleared.board,
    piece: piece,
    next: drawn,
    score: game.score + points(cleared.count, level(game.lines)),
    lines: game.lines + cleared.count,
    waiting: 0,
    over: not fits(cleared.board, piece)
  )

fn points(count: Int, level: Int) -> Int
  if count < 1
    return 0
  if count > 3
    return 800 * level
  return at([100, 300, 500], count - 1) * level

fn level(lines: Int) -> Int
  return lines / 10 + 1

fn frames_per_row(level: Int) -> Int
  frames = 53 - 5 * level
  if frames < 4
    return 4
  return frames
