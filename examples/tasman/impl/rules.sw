fn new_board(items: List<Item>) -> Board
  squares = items.map(item => Square(item: item, falling: false, fuse: false, rolling: Resting))
  return Board(squares: squares, stone_pause: 100, coins: 0, crushed: false, show: [])

fn items_of(board: Board) -> List<Item>
  return board.squares.map(square => square.item)

fn physics(board: Board) -> Board
  var b = board
  var i = 99
  while i >= 0
    item = item_at(b, i)
    if item == Nitro || item == Coin || item == Stone
      if item == Nitro && square_at(b, i).fuse
        b = explode(b, i)
      else if item_at(b, i + 10) == Empty
        b = fall(b, i, item)
      else
        b = land(b, i, item)
      if b.stone_pause < 0 && item_at(b, i) == Stone
        b = roll(b, i)
    i = i - 1
  return b

// ---------- pola ----------

fn on_board(i: Int) -> Bool
  return i >= 0 && i < 100

// Poza planszą jest trawa: nic na nią nie spada i nic się od niej nie odbija.
fn square_at(board: Board, i: Int) -> Square
  if on_board(i)
    return at(board.squares, i)
  return Square(item: Grass, falling: false, fuse: false, rolling: Resting)

fn item_at(board: Board, i: Int) -> Item
  return square_at(board, i).item

fn with_square(board: Board, i: Int, square: Square) -> Board
  if on_board(i)
    return board with squares: replace_at(board.squares, i, square)
  return board

fn with_item(board: Board, i: Int, item: Item) -> Board
  return with_square(board, i, square_at(board, i) with item: item)

fn with_fuse(board: Board, i: Int, fuse: Bool) -> Board
  return with_square(board, i, square_at(board, i) with fuse: fuse)

fn with_falling(board: Board, i: Int, falling: Bool) -> Board
  return with_square(board, i, square_at(board, i) with falling: falling)

fn with_rolling(board: Board, i: Int, rolling: Rolling) -> Board
  return with_square(board, i, square_at(board, i) with rolling: rolling)

fn first_column(i: Int) -> Bool
  return i % 10 == 0

fn last_column(i: Int) -> Bool
  return i % 10 == 9

// ---------- rysowanie ----------

fn square_x(i: Int) -> Int
  return 100 + i % 10 * 50

fn square_y(i: Int) -> Int
  return 10 + i / 10 * 30

fn image_name(item: Item) -> String
  match item
    Grass  => return "grass_c"
    Empty  => return ""
    Nitro  => return "nitro"
    Coin   => return "coin"
    Stone  => return "stone"
    Fence  => return "fence"
    Wall   => return "wall"
    Tasman => return "tasman"
    Exit   => return "exit"

fn draw_item(item: Item, x: Int, y: Int) -> Draw
  if item == Empty
    return Fill(x: x, y: y, width: 51, height: 31, colour: 8)
  return Image(x: x, y: y, name: image_name(item))

fn shown(board: Board, show: List<Draw>) -> Board
  return board with show: board.show + show

// Rzecz przechodzi z pola i na pole to, a pole i zostaje puste.
fn moved(board: Board, i: Int, to: Int, x: Int, y: Int, item: Item) -> Board
  b = with_item(with_item(board, to, item), i, Empty)
  return shown(b, [draw_item(item, x, y), draw_item(Empty, square_x(i), square_y(i))])

// ---------- wybuch ----------

fn explode(board: Board, i: Int) -> Board
  var b = with_item(with_fuse(board, i, false), i, Empty)
  var show = [blast(square_x(i), square_y(i))]
  if not last_column(i)
    b = blow(b, i + 1)
    show = show + blast_if_gone(b, i + 1)
  if not first_column(i)
    b = blow(b, i - 1)
    show = show + blast_if_gone(b, i - 1)
  if i < 90
    b = blow(b, i + 10)
    show = show + blast_if_gone(b, i + 10)
  if i > 9
    b = blow(b, i - 10)
    show = show + blast_if_gone(b, i - 10)
  return shown(b, show)

// Mur zostaje, sąsiednia nitrogliceryna wybuchnie później, a cała reszta znika.
fn blow(board: Board, i: Int) -> Board
  match item_at(board, i)
    Wall  => return board
    Nitro => return with_fuse(board, i, true)
    _ => return with_item(board, i, Empty)

fn blast_if_gone(board: Board, i: Int) -> List<Draw>
  if item_at(board, i) == Empty
    return [blast(square_x(i), square_y(i))]
  return []

fn blast(x: Int, y: Int) -> Draw
  return Image(x: x, y: y, name: "blast")

// ---------- spadanie i zsuwanie ----------

fn fall(board: Board, i: Int, item: Item) -> Board
  under = item_at(board, i + 20)
  var b = moved(board, i, i + 10, square_x(i), square_y(i) + 30, item)
  b = with_falling(with_falling(b, i, false), i + 10, true)
  if under == Nitro
    b = with_fuse(b, i + 20, true)
  if under == Stone || under == Fence || under == Wall || (item == Nitro && under == Coin)
    b = with_fuse(b, i + 10, true)
  return b

fn land(board: Board, i: Int, item: Item) -> Board
  under = item_at(board, i + 10)
  var b = board
  if square_at(b, i).falling && under == Tasman
    b = b with crushed: true
  b = with_falling(b, i, false)
  if under == Grass || under == Tasman
    return b
  if item_at(b, i + 1) == Empty && item_at(b, i + 11) == Empty && not last_column(i)
    return moved(b, i, i + 1, square_x(i) + 50, square_y(i), item)
  if item_at(b, i - 1) == Empty && item_at(b, i + 9) == Empty && not first_column(i)
    return moved(b, i, i - 1, square_x(i) - 50, square_y(i), item)
  return b

// ---------- toczenie kamieni ----------

fn roll(board: Board, i: Int) -> Board
  match square_at(board, i).rolling
    Resting => return board
    RollingRight =>
      ahead = item_at(board, i + 1)
      if ahead == Empty && not last_column(i)
        return rolled(board, i, i + 1, 50, RollingRight, item_at(board, i + 2) == Tasman)
      if stops_stone(ahead) || (ahead == Nitro && not last_column(i) && item_at(board, i - 1) == Empty)
        return bounced(board, i, i - 1, -50, RollingLeft, i + 1)
      return board
    RollingLeft =>
      ahead = item_at(board, i - 1)
      if ahead == Empty && not first_column(i)
        return rolled(board, i, i - 1, -50, RollingLeft, item_at(board, i - 2) == Tasman)
      if stops_stone(ahead) || (ahead == Nitro && not first_column(i) && item_at(board, i + 1) == Empty)
        return bounced(board, i, i + 1, 50, RollingRight, i - 1)
      return board

fn stops_stone(item: Item) -> Bool
  return item == Stone || item == Coin || item == Wall

fn rolled(board: Board, i: Int, to: Int, by: Int, rolling: Rolling, hits: Bool) -> Board
  x = square_x(i)
  y = square_y(i)
  b = with_item(with_item(board, i, Empty), to, Stone)
  turned = with_rolling(with_rolling(b, i, Resting), to, rolling)
  halfway = draw_item(Stone, x + by / 2, y)
  seen = shown(turned, [halfway, draw_item(Empty, x + by, y), draw_item(Empty, x, y), draw_item(Stone, x + by, y)])
  return seen with stone_pause: 100, crushed: seen.crushed || hits

// Kamień odbija się na pole za sobą, nawet zajęte, a uderzona nitrogliceryna wybuchnie.
fn bounced(board: Board, i: Int, to: Int, by: Int, rolling: Rolling, hit: Int) -> Board
  b = rolled(board, i, to, by, rolling, false)
  if item_at(b, hit) == Nitro
    return with_fuse(b, hit, true)
  return b

// ---------- Tasman ----------

fn walk(board: Board, direction: Direction) -> Board
  var i = 0
  while i < 100
    if item_at(board, i) == Tasman
      return walk_from(board, i, direction)
    i = i + 1
  return board

fn walk_from(board: Board, i: Int, direction: Direction) -> Board
  match direction
    Standing => return board
    ToRight =>
      if last_column(i)
        return board
      return step_or_push(board, i, 1)
    ToLeft =>
      if first_column(i)
        return board
      return step_or_push(board, i, -1)
    Up =>
      if i < 10 || is_heavy(item_at(board, i - 10))
        return board
      return step_to(board, i, i - 10)
    Down =>
      if i >= 90 || is_heavy(item_at(board, i + 10))
        return board
      return step_to(board, i, i + 10)

fn is_heavy(item: Item) -> Bool
  return item == Stone || item == Nitro

fn step_or_push(board: Board, i: Int, side: Int) -> Board
  pushed = item_at(board, i + side)
  if not is_heavy(pushed)
    return step_to(board, i, i + side)
  column = i % 10 + 2 * side
  if item_at(board, i + 2 * side) != Empty || column < 0 || column > 9
    return board
  var b = with_item(board, i + 2 * side, pushed)
  if item_at(board, i + 3 * side) == Empty
    b = with_rolling(b, i + 2 * side, rolling_to(side))
  // Tylko pchając w lewo, Tasman puszcza kamień, który miał za plecami.
  if side == -1 && item_at(board, i + 1) == Stone
    b = with_rolling(b, i + 1, RollingRight)
  x = square_x(i)
  y = square_y(i)
  var first_wait = 50
  if side == 1
    first_wait = 5
  gone = [draw_item(Empty, x + 50 * side, y), draw_item(pushed, x + 100 * side, y)]
  return stride(b, i, i + side, first_wait, gone)

fn rolling_to(side: Int) -> Rolling
  if side == 1
    return RollingRight
  return RollingLeft

fn step_to(board: Board, i: Int, to: Int) -> Board
  match item_at(board, to)
    Fence => return board
    Wall  => return board
    Coin  => return stride(board with coins: board.coins + 1, i, to, 50, [])
    _ => return stride(board, i, to, 50, [])

// Tasman idzie w trzech klatkach: na starym polu, w połowie drogi i na nowym polu.
fn stride(board: Board, i: Int, to: Int, first_wait: Int, pushing: List<Draw>) -> Board
  x = square_x(i)
  y = square_y(i)
  to_x = square_x(to)
  to_y = square_y(to)
  start = [draw_item(Empty, x, y), Image(x: x, y: y, name: "step_a"), Wait(ms: first_wait)]
  rest = [
    draw_item(Empty, x, y),
    Image(x: (x + to_x) / 2, y: (y + to_y) / 2, name: "step_b"),
    Wait(ms: 50),
    draw_item(Empty, x, y),
    Image(x: to_x, y: to_y, name: "step_a"),
    Wait(ms: 50),
    Image(x: to_x, y: to_y, name: "tasman"),
  ]
  return shown(with_item(with_item(board, i, Empty), to, Tasman), start + pushing + rest)
