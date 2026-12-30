fn first_step(levels: List<Level>) -> Step
  empty = level_items([])
  draft = Draft(items: empty, cursor: 0, brush: Grass, slowdown: 1, code: "")
  state = State(
    mode: Title, seed: 0, start_points: 0, number: 0, testing: false, draft: draft, game: new_game(empty, 1, 0, 0),
  )
  return after(loading_screen() + [Wait(ms: 700)], intro(state, levels))

fn step(state: State, key: String, ms: Int, levels: List<Level>) -> Step
  match state.mode
    Intro i         => return intro_step(state, i.turn, key, levels)
    Title           => return title_step(state, key)
    Info            => return info_step(state, key, levels)
    CodeEntry e     => return code_step(state, e.typed, key, levels)
    Playing         => return play_step(state, key, ms, levels)
    PaceEntry e     => return pace_step(state, e.typed, key)
    Editing         => return editor_step(state, key, levels)
    SlowdownEntry e => return slowdown_step(state, e.typed, key)
    NameEntry e     => return name_step(state, e.typed, key, levels)
    SaveQuestion    => return save_step(state, key, levels)
    TheEnd =>
      if key == ""
        return waiting(state, [])
      return first_step(levels)

fn waiting(state: State, show: List<Draw>) -> Step
  return Step(state: state, show: show, tick: -1, to_save: [])

fn after(show: List<Draw>, next: Step) -> Step
  return next with show: show + next.show

// Wielka litera albo kropka, bo tylko z nich składają się kody plansz. Inny klawisz daje pusty tekst.
fn code_letter(key: String) -> String
  if len(key) != 1
    return ""
  if contains("abcdefghijklmnopqrstuvwxyz", key)
    return char(at(to_bytes(key), 0) - 32)
  if contains("ABCDEFGHIJKLMNOPQRSTUVWXYZ.", key)
    return key
  return ""

// ---------- tytuł ----------

fn intro(state: State, levels: List<Level>) -> Step
  empty = Draft(items: level_items([]), cursor: 0, brush: Grass, slowdown: 1, code: "")
  fresh = state with mode: Intro(turn: 0), start_points: 0, testing: false, draft: empty
  return Step(state: fresh, show: title_picture(len(levels)) + [Wait(ms: 100)], tick: 0, to_save: [])

fn intro_step(state: State, turn: Int, key: String, levels: List<Level>) -> Step
  if key != "" || turn == 15
    title = state with mode: Title
    return after(title_walk(turn) + title_buttons(), step(title, key, 0, levels))
  next = state with mode: Intro(turn: turn + 1)
  return Step(state: next, show: title_walk(turn), tick: 0, to_save: [])

fn title_step(state: State, key: String) -> Step
  match key
    "F10" =>
      return waiting(state with mode: TheEnd, pressed_button(ExitButton) + [Wait(ms: 200)] + end_screen() + [Wait(ms: 500)])
    _ =>
      match code_letter(key)
        "I" => return waiting(state with mode: Info, pressed_button(InfoButton) + [Wait(ms: 200)] + info_screen())
        "S" => return waiting(state with mode: CodeEntry(typed: ""), pressed_button(StartButton) + code_window())
        "E" => return after(pressed_button(EditorButton) + [Wait(ms: 200)], open_editor(state, 0))
        _ => return waiting(state, [])

fn info_step(state: State, key: String, levels: List<Level>) -> Step
  if key == ""
    return waiting(state, [])
  title = title_picture(len(levels)) + title_buttons()
  released = title + pressed_button(InfoButton) + [Wait(ms: 500)] + button(InfoButton)
  return after(released, title_step(state with mode: Title, key))

fn code_step(state: State, typed: String, key: String, levels: List<Level>) -> Step
  if typed == "" && len(key) == 1 && contains("123456789", key)
    letter = char(at(to_bytes(key), 0) + 16)
    return start_code(state, letter + letter + letter + letter + letter + letter + letter, levels)
  code = typed + code_letter(key)
  if code == typed
    return waiting(state, [])
  show = [write(192, 242, 3, code)]
  if len(code) < 7
    return waiting(state with mode: CodeEntry(typed: code), show)
  return after(show + [Wait(ms: 300)], start_code(state, code, levels))

fn start_code(state: State, code: String, levels: List<Level>) -> Step
  var number = 1
  for level in levels
    if level.code == code
      return start_level(state with number: number, start_points: 0, level)
    number = number + 1
  return waiting(state with mode: CodeEntry(typed: ""), code_window())

// ---------- plansza ----------

fn start_level(state: State, level: Level) -> Step
  points = state.start_points
  game = new_game(level.items, level.slowdown, points, state.game.shown_second)
  view = BoardView(items: level.items, code: level.code, number: state.number, points: points, slowdown: level.slowdown)
  drawn = board_screen(view, state.seed)
  var show = [clear_screen()]
  if state.testing
    show = show + test_sign()
  show = show + drawn.show
  var hz = 1000
  while hz >= 0
    show = show + [Sound(from_hz: hz, to_hz: hz, ms: 50)]
    hz = hz - 100
  return playing(state with seed: drawn.seed, game: game, show)

fn playing(state: State, show: List<Draw>) -> Step
  now = state with mode: Playing
  return Step(state: now, show: show, tick: next_tick(state.game), to_save: [])

fn play_step(state: State, key: String, ms: Int, levels: List<Level>) -> Step
  if key == "Alt+F10"
    return waiting(state with mode: PaceEntry(typed: ""), [])
  played = play(state.game, direction_of(key), ms)
  now = state with game: played.game
  match played.outcome
    Going =>
      if key == "F10"
        return after(played.show + death_faces(), leave_level(now, levels))
      if key == "Escape"
        return playing(now with game: played.game with board: played.game.board with crushed: true, played.show)
      return playing(now, played.show)
    Dead =>
      fall_sound = [Sound(from_hz: 1000, to_hz: 0, ms: 1000), Wait(ms: 100)]
      return after(played.show + fall_sound + death_faces(), try_again(now, levels))
    Won =>
      if state.testing
        return waiting(now with mode: SaveQuestion, played.show + save_question())
      next = now with number: state.number + 1, start_points: played.game.points
      if next.number > len(levels)
        return after(played.show + notice("Nie ma wiecej palnsz (sprobuj stworzyc kilka)...", 4500), intro(next, levels))
      return after(played.show, start_level(next, at(levels, next.number - 1)))

fn direction_of(key: String) -> Direction
  match key
    "ArrowRight" => return ToRight
    "ArrowLeft"  => return ToLeft
    "ArrowUp"    => return Up
    "ArrowDown"  => return Down
    _ => return Standing

fn leave_level(state: State, levels: List<Level>) -> Step
  if state.testing
    return open_editor(state, 10)
  return intro(state, levels)

fn try_again(state: State, levels: List<Level>) -> Step
  if state.testing
    return test_draft(state with start_points: state.game.points)
  return start_level(state, at(levels, state.number - 1))

// Alt+F10 i trzy znaki zmieniają spowolnienie. Gdy to nie liczba, spowolnienie wynosi 0.
fn pace_step(state: State, typed: String, key: String) -> Step
  if len(key) != 1
    return waiting(state, [])
  text = typed + key
  if len(text) < 3
    return waiting(state with mode: PaceEntry(typed: text), [])
  slowdown = parse_int(trim(text)) as Int or 0
  return playing(state with game: state.game with slowdown: slowdown, slowdown_field(slowdown))

// ---------- edytor ----------

fn open_editor(state: State, palette_y: Int) -> Step
  draft = state.draft with brush: Grass
  return waiting(state with mode: Editing, testing: false, draft: draft, editor_screen(draft.items, palette_y))

fn editor_step(state: State, key: String, levels: List<Level>) -> Step
  draft = state.draft
  match key
    "" => return waiting(state, [])
    "F10" => return intro(state, levels)
    "Alt+z" =>
      if not has_item(draft, Tasman) || not has_item(draft, Exit)
        return after(missing_screen(), open_editor(state, 10))
      return waiting(state with mode: SlowdownEntry(typed: ""), cursor_squares(draft) + slowdown_window())
    _ =>
      moved_draft = draft with cursor: moved_cursor(draft.cursor, key), brush: brush_of(key, draft.brush)
      return edited(state, moved_draft, key == " ")

fn has_item(draft: Draft, wanted: Item) -> Bool
  return len(draft.items.filter(item => item == wanted)) > 0

fn edited(state: State, draft: Draft, put_down: Bool) -> Step
  if not put_down
    return waiting(state with draft: draft, cursor_squares(draft))
  filled = draft with items: replace_at(draft.items, draft.cursor, draft.brush)
  return waiting(state with draft: filled, cursor_squares(draft) + editor_square(filled.items, draft.cursor))

// Rysuje kursor i sąsiednie pola, bo mógł na nich stać przed chwilą.
fn cursor_squares(draft: Draft) -> List<Draw>
  i = draft.cursor
  before = editor_square(draft.items, i - 10) + editor_square(draft.items, i - 1)
  after_it = editor_square(draft.items, i + 1) + editor_square(draft.items, i + 10)
  return before + editor_cursor(draft.brush, i) + after_it

fn moved_cursor(i: Int, key: String) -> Int
  match direction_of(key)
    ToRight =>
      if i % 10 < 9
        return i + 1
    ToLeft =>
      if i % 10 > 0
        return i - 1
    Up =>
      if i >= 10
        return i - 10
    Down =>
      if i < 90
        return i + 10
    Standing => return i
  return i

fn brush_of(key: String, brush: Item) -> Item
  match key
    "1" => return Empty
    "2" => return Nitro
    "3" => return Coin
    "4" => return Stone
    "5" => return Fence
    "6" => return Wall
    "7" => return Tasman
    "8" => return Exit
    "9" => return Grass
    _ => return brush

fn slowdown_step(state: State, typed: String, key: String) -> Step
  if len(key) != 1
    return waiting(state, [])
  text = typed + key
  show = slowdown_typed(text)
  if len(text) < 3
    return waiting(state with mode: SlowdownEntry(typed: text), show)
  slowdown = parse_int(trim(text)) as Int or 0
  if slowdown < 1
    return waiting(state with mode: SlowdownEntry(typed: ""), show + slowdown_window())
  draft = state.draft with slowdown: slowdown
  return waiting(state with mode: NameEntry(typed: ""), draft: draft, show + name_window())

fn name_step(state: State, typed: String, key: String, levels: List<Level>) -> Step
  code = typed + code_letter(key)
  if code == typed
    return waiting(state, [])
  show = moved_down([write(290, 120, 0, code)], 10)
  if len(code) < 7
    return waiting(state with mode: NameEntry(typed: code), show)
  if len(levels.filter(level => level.code == code)) > 0
    return waiting(state with mode: NameEntry(typed: ""), show + name_window())
  return after(show, test_draft(state with draft: state.draft with code: code))

fn draft_level(draft: Draft) -> Level
  return Level(items: draft.items, slowdown: draft.slowdown, code: draft.code)

fn test_draft(state: State) -> Step
  return start_level(state with testing: true, draft_level(state.draft))

fn save_step(state: State, key: String, levels: List<Level>) -> Step
  match code_letter(key)
    "T" =>
      level = draft_level(state.draft)
      next = after(notice("Etap zostal zapisany na dysk ...", 2000), intro(state, levels + [level]))
      return next with to_save: [level]
    "N" => return open_editor(state, 10)
    _ => return waiting(state, [])
