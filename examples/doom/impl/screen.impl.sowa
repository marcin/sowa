fn screen_width() -> Int
  return view_width()

fn screen_height() -> Int
  return view_height() + 32

fn black_rows(count: Int) -> List<Int>
  var out = []
  while len(out) < screen_width() * count
    out = out + [0]
  return out

fn white() -> Int
  return 15922942

fn gray() -> Int
  return 9869462

fn draw_game(pixels: List<Int>, lens: Lens, art: Art, game: Game) -> List<Int>
  var out = draw_view(pixels, lens, game.level, art, camera(game), sprites(game), game.tick)
  out = draw_status(out, game)
  match game.progress
    Playing =>
      if game.tick < game.message_until
        return draw_text(out, game.message, 6, 6, white())
      return out
    Won => return draw_end(out, "KONIEC! CZAS " + time_text(game.tick))
    Lost => return draw_end(out, "KONIEC GRY")

fn draw_status(pixels: List<Int>, game: Game) -> List<Int>
  var out = pixels
  var i = view_height() * screen_width()
  end = screen_height() * screen_width()
  while i < end
    out = replace_at(out, i, 1973794)
    i = i + 1
  out = draw_label(out, 8, "ŻYCIE", to_string(game.health))
  out = draw_label(out, 72, "ZOSTAŁO", to_string(len(game.items)))
  out = draw_label(out, 144, "SEKRETY", to_string(game.secrets))
  out = draw_label(out, 272, "CZAS", time_text(game.tick))
  if game.blue_key
    return draw_label(out, 216, "KLUCZ", "JEST")
  return draw_label(out, 216, "KLUCZ", "BRAK")

fn draw_label(pixels: List<Int>, left: Int, name: String, value: String) -> List<Int>
  return draw_text(draw_text(pixels, name, left, 174, gray()), value, left, 187, white())

fn draw_end(pixels: List<Int>, title: String) -> List<Int>
  var out = darkened(pixels)
  out = draw_centered(out, title, 70)
  return draw_centered(out, "ENTER: NOWA GRA", 90)

// Połowa jasności każdej składowej koloru.
fn darkened(pixels: List<Int>) -> List<Int>
  var out = pixels
  var i = 0
  end = view_height() * screen_width()
  while i < end
    out = replace_at(out, i, bit_and(shift_right(at(out, i), 1), 8355711))
    i = i + 1
  return out

fn draw_centered(pixels: List<Int>, text: String, top: Int) -> List<Int>
  return draw_text(pixels, text, (screen_width() - 6 * len(text)) / 2, top, white())

fn draw_text(pixels: List<Int>, text: String, left: Int, top: Int, color: Int) -> List<Int>
  var out = pixels
  var x = left
  for letter in chars(text)
    var y = top - 2
    for row in letter_rows(letter)
      var i = 0
      for dot in chars(row)
        if dot == "#"
          out = replace_at(out, y * screen_width() + x + i, color)
        i = i + 1
      y = y + 1
    x = x + 6
  return out

fn time_text(ticks: Int) -> String
  seconds = ticks / 60
  return to_string(seconds / 60) + ":" + pad_left(to_string(seconds % 60), 2, "0")
