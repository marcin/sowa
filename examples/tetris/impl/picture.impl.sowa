// Bok kratki, odstęp od brzegu i położenie prawej kolumny, w punktach.
fn cell_size() -> Int
  return 12

fn margin() -> Int
  return 12

fn panel() -> Int
  return 144

fn picture_width() -> Int
  return 228

fn picture_height() -> Int
  return 264

fn rgb(red: Int, green: Int, blue: Int) -> Int
  return red * 65536 + green * 256 + blue

fn color_of(cell: Cell) -> Int
  match cell
    Empty => return rgb(26, 29, 48)
    I => return rgb(64, 200, 232)
    O => return rgb(244, 204, 72)
    T => return rgb(172, 104, 232)
    S => return rgb(104, 208, 104)
    Z => return rgb(236, 88, 88)
    J => return rgb(88, 128, 240)
    L => return rgb(244, 152, 64)

fn picture(game: Game) -> List<Int>
  var out = []
  while len(out) < picture_width() * picture_height()
    out = out + [rgb(14, 16, 28)]
  out = draw_board(out, game)
  if not game.over
    out = draw_piece(out, game)
  out = draw_text(out, "PUNKTY", panel(), 14, rgb(130, 138, 170))
  out = draw_text(out, to_string(game.score), panel(), 26, rgb(240, 242, 250))
  out = draw_text(out, "LINIE", panel(), 50, rgb(130, 138, 170))
  out = draw_text(out, to_string(game.lines), panel(), 62, rgb(240, 242, 250))
  out = draw_text(out, "POZIOM", panel(), 86, rgb(130, 138, 170))
  out = draw_text(out, to_string(level(game.lines)), panel(), 98, rgb(240, 242, 250))
  out = draw_text(out, "NASTĘPNY", panel(), 122, rgb(130, 138, 170))
  for spot in spots(Piece(shape: game.next, turn: 0, x: 0, y: 0))
    out = draw_block(out, panel() + spot.x * cell_size(), 138 + spot.y * cell_size(), color_of(game.next))
  if game.over
    out = draw_text(out, "KONIEC GRY", panel(), 214, rgb(236, 88, 88))
    out = draw_text(out, "ENTER: NOWA", panel(), 228, rgb(240, 242, 250))
  return out

fn draw_board(pixels: List<Int>, game: Game) -> List<Int>
  var out = pixels
  var i = 0
  for cell in game.board
    x = margin() + i % 10 * cell_size()
    y = margin() + i / 10 * cell_size()
    if cell == Empty
      out = fill(out, x, y, cell_size() - 1, cell_size() - 1, color_of(Empty))
    else
      out = draw_block(out, x, y, color_of(cell))
    i = i + 1
  return out

// Spadający klocek i cień w miejscu, w którym wyląduje.
fn draw_piece(pixels: List<Int>, game: Game) -> List<Int>
  var out = pixels
  size = cell_size()
  color = color_of(game.piece.shape)
  for spot in spots(landed(game.board, game.piece))
    x = margin() + spot.x * size
    y = margin() + spot.y * size
    out = fill(out, x, y, size - 1, size - 1, scaled(color, 45))
    out = fill(out, x + 1, y + 1, size - 3, size - 3, color_of(Empty))
  for spot in spots(game.piece)
    out = draw_block(out, margin() + spot.x * size, margin() + spot.y * size, color)
  return out

// Kratka z jasnym brzegiem u góry i z lewej, a ciemnym na dole i z prawej.
fn draw_block(pixels: List<Int>, x: Int, y: Int, color: Int) -> List<Int>
  size = cell_size() - 1
  var out = fill(pixels, x, y, size, size, scaled(color, 65))
  out = fill(out, x, y, size - 2, size - 2, scaled(color, 125))
  return fill(out, x + 2, y + 2, size - 4, size - 4, color)

// Jaśniejszy albo ciemniejszy kolor: 100 procent nic nie zmienia.
fn scaled(color: Int, percent: Int) -> Int
  return rgb(
    channel(color / 65536, percent),
    channel(color / 256 % 256, percent),
    channel(color % 256, percent)
  )

fn channel(value: Int, percent: Int) -> Int
  out = value * percent / 100
  if out > 255
    return 255
  return out

fn fill(pixels: List<Int>, left: Int, top: Int, width: Int, height: Int, color: Int) -> List<Int>
  var out = pixels
  var y = top
  while y < top + height
    var x = left
    while x < left + width
      out = replace_at(out, y * picture_width() + x, color)
      x = x + 1
    y = y + 1
  return out

fn draw_text(pixels: List<Int>, text: String, left: Int, top: Int, color: Int) -> List<Int>
  var out = pixels
  var x = left
  for letter in chars(text)
    var y = top
    for row in letter_rows(letter)
      var i = 0
      for dot in chars(row)
        if dot == "#"
          out = replace_at(out, y * picture_width() + x + i, color)
        i = i + 1
      y = y + 1
    x = x + 7
  return out
