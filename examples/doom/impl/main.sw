fn main(window: Window, terminal: Terminal, data: Files)
  match load(data)
    BadWad bad => terminal.write_error(bad.message + "\n")
    Loaded loaded =>
      match terminal.args()
        [] => play(loaded, window)
        ["tour", count] => run_tour(loaded, at_least_one(count), terminal)
        ["sums", every] => write_sums(loaded, at_least_one(every), terminal)
        ["replay"] => replay(loaded, terminal)
        _ => terminal.write_error("argumenty: nic, tour LICZBA, sums LICZBA albo replay\n")

fn at_least_one(text: String) -> Int
  count = parse_int(text) as Int or 1
  if count < 1
    return 1
  return count

type Loaded
  level: Level
  art: Art
  route: String
  walkthrough: String

fn load(data: Files) -> Loaded | BadWad
  bytes = data.read_bytes("e1m1.wad") as Bytes or return BadWad(message: "brak pliku e1m1.wad")
  route = data.read("route.txt") as String or return BadWad(message: "brak pliku route.txt")
  walkthrough = data.read("walkthrough.txt") as String or return BadWad(message: "brak pliku walkthrough.txt")
  wad = try read_wad(bytes)
  art = try read_art(wad)
  level = try read_level(wad, art, "E1M1")
  return Loaded(level: level, art: art, route: route, walkthrough: walkthrough)

fn play(loaded: Loaded, window: Window)
  window.set_title("Doom w Sowie")
  lens = new_lens()
  var pixels = black_rows(screen_height())
  var game = new_game(loaded.level, loaded.art)
  var pressed = []
  while window.is_open() && not contains(pressed, "escape")
    pixels = draw_game(pixels, lens, loaded.art, game)
    window.show(pixels, screen_width())
    pressed = window.pressed()
    game = step(game, pressed, window.held())
    if game.progress != Playing && contains(pressed, "enter")
      game = new_game(loaded.level, loaded.art)

// Na końcu wypisuje sumę ostatniej klatki, żeby było widać, że rysowanie się odbyło.
fn run_tour(loaded: Loaded, repeats: Int, terminal: Terminal)
  tour = read_tour(loaded.route, loaded.level, loaded.art)
  lens = new_lens()
  var pixels = black_rows(view_height())
  var i = 0
  while i < len(tour.cameras) * repeats
    pixels = draw_frame(tour, loaded.art, lens, pixels, i % len(tour.cameras))
    i = i + 1
  terminal.write(to_string(checksum(pixels)) + "\n")

fn write_sums(loaded: Loaded, every: Int, terminal: Terminal)
  tour = read_tour(loaded.route, loaded.level, loaded.art)
  lens = new_lens()
  var pixels = black_rows(view_height())
  var i = 0
  while i < len(tour.cameras)
    pixels = draw_frame(tour, loaded.art, lens, pixels, i)
    terminal.write(to_string(i) + " " + to_string(checksum(pixels)) + "\n")
    i = i + every

// Nagranie to wiersze "klawisze liczba_klatek", np. "left+up 12". Klawisz jest naciśnięty w pierwszej klatce, a potem trzymany.
fn replay(loaded: Loaded, terminal: Terminal)
  var game = new_game(loaded.level, loaded.art)
  for row in split(loaded.walkthrough, "\n")
    words = split(row, " ")
    if len(words) == 2
      keys = split(at(words, 0), "+")
      count = parse_int(at(words, 1)) as Int or 0
      var i = 0
      while i < count
        if i == 0
          game = step(game, keys, keys)
        else
          game = step(game, [], keys)
        i = i + 1
  terminal.write(result_text(game) + "\n")

fn result_text(game: Game) -> String
  match game.progress
    Playing => return "gra trwa, czas " + time_text(game.tick)
    Won => return "wyjście, czas " + time_text(game.tick) + ", życie " + to_string(game.health) + ", zostało rzeczy: " + to_string(len(game.items))
    Lost => return "koniec życia, czas " + time_text(game.tick)
