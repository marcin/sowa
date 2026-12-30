fn new_game(items: List<Item>, slowdown: Int, points: Int, shown_second: Int) -> Game
  var exit = 0
  var i = 0
  for item in items
    if item == Exit
      exit = i
    i = i + 1
  return Game(
    board: new_board(items),
    exit: exit,
    all_coins: len(items.filter(item => item == Coin)),
    slowdown: slowdown,
    points: points,
    waiting: 0,
    clock: 0,
    shown_second: shown_second,
    seconds_to_penalty: 3,
  )

// Oryginał nie miał stałego tempa: pętla kręciła się tak szybko, jak umiał komputer.
// 5 obiegów na milisekundę to mniej więcej komputer z 1995 roku.
fn turns_in(ms: Int) -> Int
  return ms * 5

fn play(game: Game, direction: Direction, ms: Int) -> Played
  var g = game with board: game.board with show: []
  var left = turns_in(ms)
  if left < 1
    left = 1
  while left > 0
    left = left - 1
    points = g.points
    g = physics_turn(clock_turn(g))
    if left == 0
      g = tasman_turn(g, direction)
    if g.board.crushed
      return finished(g, Dead)
    if at(g.board.squares, g.exit).item == Tasman
      if g.board.coins == g.all_coins
        return finished(g, Won)
      g = without_tasman(g)
    if g.points != points
      g = showing(g, points_field(g.points))
  return finished(g, Going)

// Pokaz trwa i zegar w tym czasie idzie, ale rzeczy na planszy stoją.
fn finished(game: Game, outcome: Outcome) -> Played
  show = game.board.show
  clock = game.clock + turns_in(duration(show))
  g = game with clock: clock, board: game.board with show: []
  return Played(game: g, outcome: outcome, show: show)

fn showing(game: Game, show: List<Draw>) -> Game
  return game with board: game.board with show: game.board.show + show

fn clock_turn(game: Game) -> Game
  g = game with clock: game.clock + 1
  second = g.clock / turns_in(1000)
  if second == g.shown_second
    return g
  seen = showing(g, time_field(second)) with shown_second: second
  if seen.seconds_to_penalty > 1
    return seen with seconds_to_penalty: seen.seconds_to_penalty - 1
  return seen with seconds_to_penalty: 3, points: seen.points - 5

fn physics_turn(game: Game) -> Game
  g = game with waiting: game.waiting - 1, board: game.board with stone_pause: game.board.stone_pause - 1
  if g.waiting >= 0
    return g
  return g with waiting: g.slowdown, board: physics(g.board)

fn tasman_turn(game: Game, direction: Direction) -> Game
  board = walk(game.board, direction)
  return game with board: board, points: game.points + 10 * (board.coins - game.board.coins)

// Wyjście bez wszystkich monet zabija Tasmana, ale gra trwa: trzeba nacisnąć ESC.
fn without_tasman(game: Game) -> Game
  i = game.exit
  square = at(game.board.squares, i) with item: Exit
  board = game.board with squares: replace_at(game.board.squares, i, square)
  return showing(game with board: board, [Image(x: square_x(i), y: square_y(i), name: "blast")])

fn next_tick(game: Game) -> Int(α >= 10 && α <= 100)
  ms = game.waiting / 5 + 1
  if ms < 10
    return 10
  if ms > 100
    return 100
  return ms
