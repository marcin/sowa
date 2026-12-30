fn loading_screen() -> List<Draw>
  words = [write(10, 10, 0, "Poczekaj chwile..."), write(11, 12, 0, "              ,   ")]
  return [clear_screen()] + window(5, 5, 160, 22, 6, 7, 8) + words

// ---------- tytuł ----------

fn title_picture(level_count: Int) -> List<Draw>
  pictures = [clear_screen(), Image(x: 10, y: 60, name: "title"), Image(x: 545, y: 5, name: "version")]
  words = [
    write(402, 255, 0, "Ilosc plansz: "),
    write(402, 249, 0, "   ,,"),
    write(515, 255, 0, to_string(level_count)),
  ]
  return pictures + window(390, 250, 560, 265, 6, 7, 8) + words

fn title_walk(turn: Int) -> List<Draw>
  x = turn * 40
  ride = ride_step(x + 10, "ride_a") + ride_step(x + 20, "ride_b") + ride_step(x + 30, "ride_a") + ride_step(x + 40, "ride_b")
  if turn == 2
    return ride + [write(100, 160, 6, "(C) MSt")]
  if turn == 4
    return ride + [write(100, 160, 6, "(C) MSt VertigO")]
  if turn == 6
    return ride + [write(100, 160, 6, "(C) MSt VertigO     Wisniew"), signature_accents()]
  if turn == 8
    return ride + signature()
  return ride

fn ride_step(x: Int, name: String) -> List<Draw>
  gone = [Wait(ms: 70), Fill(x: x, y: 170, width: 52, height: 32, colour: 0)]
  // Karta graficzna nie rysowała obrazka, który wystawał za ekran o więcej niż kilka punktów.
  if x >= 600
    return gone
  return [Image(x: x, y: 170, name: name)] + gone

fn signature() -> List<Draw>
  return [write(100, 160, 6, "(C) MSt VertigO     Wisniew 1995"), signature_accents()]

fn signature_accents() -> Draw
  return write(100, 154, 6, "                      ,    ")

fn title_buttons() -> List<Draw>
  frames = frame(151, 306, 626, 333, 6) + frame(150, 305, 627, 334, 6)
  return signature() + frames + button(ExitButton) + button(InfoButton) + button(StartButton) + button(EditorButton)

// Lewy i prawy brzeg przycisku, cały napis i jego początek w innym kolorze.
type ButtonLook
  x1: Int
  x2: Int
  text: String
  key: String

fn button_look(name: Button) -> ButtonLook
  match name
    ExitButton   => return ButtonLook(x1: 165, x2: 298, text: "F10-wyjscie", key: "F10")
    InfoButton   => return ButtonLook(x1: 320, x2: 390, text: "I-info", key: "I")
    StartButton  => return ButtonLook(x1: 413, x2: 496, text: "S-start", key: "S")
    EditorButton => return ButtonLook(x1: 518, x2: 611, text: "E-edytor", key: "E")

fn button(name: Button) -> List<Draw>
  look = button_look(name)
  return raised(look.x1, 308, look.x2, 330, 6, 7, 8) + button_text(look, 308)

fn pressed_button(name: Button) -> List<Draw>
  look = button_look(name)
  if name == InfoButton
    return [box(look.x1, 308, look.x2, 330, 0)] + raised(look.x1, 309, look.x2, 330, 6, 8, 7) + button_text(look, 310)
  return [box(look.x1, 308, look.x2, 308, 0)] + raised(look.x1, 309, look.x2, 331, 6, 8, 7) + button_text(look, 310)

fn button_text(look: ButtonLook, y: Int) -> List<Draw>
  x = look.x1 + 10
  return [
    Label(x: x, y: y, colour: 0, face: Slim, text: look.text),
    Label(x: x + 1, y: y, colour: 0, face: Slim, text: look.text),
    Label(x: x, y: y, colour: 1, face: Slim, text: look.key),
    Label(x: x + 1, y: y, colour: 1, face: Slim, text: look.key),
  ]

fn code_window() -> List<Draw>
  field = raised(181, 235, 258, 254, 0, 8, 7)
  return window(95, 209, 355, 265, 6, 7, 8) + field + [write(99, 219, 0, "Podaj kod planszy,lub cyfre 1-9:")]

fn end_screen() -> List<Draw>
  return [clear_screen(), Image(x: 260, y: 130, name: "end")]

// ---------- info ----------

fn info_screen() -> List<Draw>
  top = window(60, 5, 589, 19, 3, 7, 8) + window(5, 30, 634, 53, 3, 7, 8)
  bottom = window(5, 78, 634, 295, 3, 7, 8) + window(380, 308, 614, 344, 3, 7, 8)
  return [clear_screen()] + top + bottom + info_words() + address()

fn info_words() -> List<Draw>
  return [
    write(10, 8, 0, "          TASMAN wersja 1.9 (c) MSt VertigO    kwiecien-czerwiec 1995"),
    write(10, 33, 0, "Program: Marcin Stefaniak (program napisany w Turbo Pascalu 7.0)"),
    write(10, 43, 0, "Grafika: Marcin Stefaniak, Magdalena Stefaniak"),
    write(10, 83, 0, "Wskazowki:"),
    write(10, 93, 0, "- kierujesz Tasmanem, ktory musi zebrac wszystkie pieniadze i wyjsc wyjsciem"),
    write(10, 103, 0, "  ewakuacyjnym"),
    write(10, 113, 0, "- Tasman ginie gdy : upadnie mu na glowe jeden z przedmiotow"),
    write(10, 123, 0, "                     zostanie porazony nitrogliceryna"),
    write(10, 133, 0, "                     rozgniecie go toczacy sie kamien"),
    write(10, 143, 0, "                     sprobuje wyjsc z etapu bez calego szmalu"),
    write(10, 153, 0, "- nitrogliceryna wybucha pod wplywem upadku na twarda powierzchnie, lub gdy"),
    write(10, 163, 0, "  cos upadnie, lub wpadnie, na nia"),
    write(10, 173, 0, "- wyjscie ewakuacyjne jest tylko jedno, nitrogliceryna nie niszczy go"),
    write(10, 188, 0, "Reszty dowiesz sie grajac..."),
    write(10, 213, 0, "Opcja EDYTOR sluzy do tworzenia nowych plansz."),
    write(10, 223, 0, "Najpierw tworzysz plansze, a nastepnie (gdy nacisniesz Ctrt+Z) testujesz ja"),
    write(10, 233, 0, "(grasz na niej).Jesli \"przejdziesz\" utworzona przez siebie plansze, zostanie"),
    write(10, 243, 0, "ona dolaczona do plansz na ktorych mozna grac. Jezeli ukonczenie jej nie"),
    write(10, 253, 0, "bedzie mozliwe nacisnij F10-wtedy powrocisz do edytora i bedziesz mogl naniesc"),
    write(10, 263, 0, "poprawki i znowu sprobowac przetestowac."),
    write(10, 273, 0, "Jesli znajdujesz sie w EDYTORZE to nacisniencie F10(wyjscie) spowoduje"),
    write(10, 283, 0, "porzucenie tworzenia plansz bez zapisu tego co zrobiles."),
  ]

fn address() -> List<Draw>
  return [
    write(160, 313, 0, "                              adres: Marcin Stefaniak"),
    write(160, 323, 0, "                                     ul.Kosciuszki 48"),
    write(160, 333, 0, "                                      08-112 Wisniew"),
  ]

// ---------- plansza ----------

// Od pierwszej planszy oryginał rysował wszystko 10 punktów niżej.
fn lowered(show: List<Draw>) -> List<Draw>
  return moved_down(show, 10)

fn plate(x1: Int, y1: Int, x2: Int, y2: Int) -> List<Draw>
  return raised(x1, y1, x2, y2, 7, 15, 8)

fn board_screen(view: BoardView, seed: Int) -> Drawn
  code = [write(23, 10, 0, "Kod:"), write(9, 23, 0, view.code)]
  fields = plate(0, 90, 70, 125) + plate(0, 130, 70, 165) + [write(1, 100, 4, " Punkty:"), write(1, 140, 4, " Czas:")]
  exit_key = plate(0, 320, 80, 334) + [write(10, 324, 8, "F10-exit"), write(10, 324, 4, "F10")]
  again_key = plate(500, 320, 590, 334) + [write(510, 324, 8, "ESC-start"), write(510, 324, 4, "ESC")]
  number = write_bold(349, 304, 8, to_string(view.number))
  side = lowered(window(5, 5, 67, 35, 6, 7, 8) + code + fields)
  bottom = lowered(exit_key + again_key)
  var show = side + points_field(view.points) + bottom + slowdown_field(view.slowdown)
  show = show + lowered(plate(85, -10, 619, 315) + number)
  var next_seed = seed
  var i = 0
  for item in view.items
    if item == Grass
      next_seed = next_grass(next_seed)
      show = show + [Image(x: square_x(i), y: square_y(i), name: grass_name(next_seed))]
    else
      show = show + [draw_item(item, square_x(i), square_y(i))]
    i = i + 1
  return Drawn(show: show, seed: next_seed)

// Iloczyn w całości nie zmieściłby się w Int, więc starsza połowa liczby jest mnożona osobno.
fn next_grass(seed: Int) -> Int
  high = seed / 65536 * 134775813 % 65536
  return (high * 65536 + seed % 65536 * 134775813 + 1) % 4294967296

fn grass_name(seed: Int) -> String
  kind = seed / 65536 * 3 / 65536
  if kind == 0
    return "grass_a"
  if kind == 1
    return "grass_b"
  return "grass_c"

fn points_field(points: Int) -> List<Draw>
  return lowered([box(20, 110, 65, 117, 7)] + write_bold(20, 110, 8, to_string(points)))

fn time_field(seconds: Int) -> List<Draw>
  return lowered([box(20, 150, 65, 162, 7)] + write_bold(20, 150, 8, to_string(seconds)))

fn slowdown_field(slowdown: Int) -> List<Draw>
  words = [write(110, 324, 8, "Spowolnienie:"), write(230, 324, 8, to_string(slowdown))]
  return lowered(plate(100, 320, 260, 334) + words)

fn test_sign() -> List<Draw>
  return lowered(plate(0, 170, 70, 270) + [
    Label(x: 19, y: 172, colour: 8, face: Upright, text: "Test"),
    Label(x: 20, y: 172, colour: 8, face: Upright, text: "Test"),
    Label(x: 20, y: 173, colour: 8, face: Upright, text: "Test"),
    Label(x: 19, y: 173, colour: 0, face: Upright, text: "Test"),
  ])

fn death_faces() -> List<Draw>
  face = Image(x: 285, y: 130, name: "face")
  jaw = Image(x: 285, y: 130, name: "jaw")
  return [clear_screen(), face, Wait(ms: 1000), jaw, Wait(ms: 1000)]

// ---------- edytor ----------

fn editor_screen(items: List<Item>, palette_y: Int) -> List<Draw>
  var palette = panel(2, 2, 72, 300, 7, 15, 8)
  var y = 5
  var number = 1
  for item in [Empty, Nitro, Coin, Stone, Fence, Wall, Tasman, Exit, Grass]
    palette = palette + [write(3, y, 6, to_string(number)), draw_item(item, 15, y)]
    y = y + 32
    number = number + 1
  grey = "F10-wyjscie    Alt+Z-zachowaj plansze  "
  red = "F10            Alt+Z                   "
  keys = plate(0, 320, 318, 334) + [write(10, 324, 8, grey), write(10, 324, 4, red)]
  var squares = []
  var i = 0
  while i < 100
    squares = squares + editor_square(items, i)
    i = i + 1
  return [clear_screen()] + moved_down(palette, palette_y) + lowered(plate(85, -10, 619, 315)) + squares + lowered(keys)

fn editor_square(items: List<Item>, i: Int) -> List<Draw>
  if i < 0 || i >= len(items)
    return []
  return [draw_item(at(items, i), square_x(i), square_y(i))]

fn editor_cursor(brush: Item, i: Int) -> List<Draw>
  x = square_x(i)
  y = square_y(i)
  return [draw_item(brush, x, y)] + frame(x, y, x + 49, y + 29, 6) + frame(x + 1, y + 1, x + 48, y + 28, 0)

fn missing_screen() -> List<Draw>
  words = write(10, 10, 0, "Nie ma \"tasmana\" lub \"drogi ewakuacyjnej\" !!!")
  return [clear_screen()] + lowered(window(3, 3, 395, 25, 3, 15, 8) + [words]) + [Wait(ms: 2000)]

fn slowdown_window() -> List<Draw>
  return lowered(window(200, 100, 450, 130, 3, 15, 8) + [write(220, 110, 0, "Podaj opoznienie (3 znaki):")])

fn slowdown_typed(typed: String) -> List<Draw>
  return lowered([box(300, 120, 320, 130, 3), write(300, 120, 0, typed)])

fn name_window() -> List<Draw>
  return lowered(window(200, 100, 450, 130, 6, 7, 8) + [write(205, 110, 0, "Nadaj kod planszy (7 znakow):")])

fn save_question() -> List<Draw>
  question = write(12, 12, 0, "Czy dolaczyc utworzony etap do istniejacych ?  (T-tak,N-nie)")
  return [clear_screen()] + lowered(window(5, 5, 500, 25, 6, 7, 8) + [question])

fn notice(text: String, ms: Int) -> List<Draw>
  return [clear_screen()] + lowered([write(0, 0, 7, text)]) + [Wait(ms: ms)]
