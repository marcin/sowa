fn new_playback(first: Step) -> Playback
  return Playback(
    current: first, shown: 0, ms: 0, frame: 0, keys: [], arrow: "", arrow_ms: 0, played: 0, to_paint: [], to_play: [],
    to_save: [],
  )

fn next_frame(playback: Playback, pressed: List<String>, held: List<String>, levels: List<Level>) -> Playback
  frame = playback.frame + 1
  // Klatka trwa 50/3 ms, więc trzy kolejne mają razem równo 50 ms.
  passed = frame * 50 / 3 - playback.frame * 50 / 3
  ready = with_keys(playback, pressed, held, passed)
  started = ready with frame: frame, ms: playback.ms + passed, to_paint: [], to_play: [], to_save: []
  return advanced(started, levels)

// ---------- pokaz ----------

fn advanced(start: Playback, levels: List<Level>) -> Playback
  var now = start
  while true
    show = now.current.show
    if now.shown < len(show)
      draw = at(show, now.shown)
      if now.shown >= now.played
        series = sounds_from(show, now.shown)
        now = now with played: now.shown + len(series), to_play: now.to_play + series
      pause = duration([draw])
      if pause > now.ms
        return now
      now = now with shown: now.shown + 1, ms: now.ms - pause, to_paint: now.to_paint + [draw]
    else
      key = first_key(now.keys)
      tick = now.current.tick
      if now.current.state.mode == TheEnd || key == "" && (tick < 0 || now.ms < tick)
        return now
      next = step(now.current.state, key, now.ms, levels)
      now = now with current: next, shown: 0, ms: 0, played: 0, keys: without_first(now.keys), to_save: now.to_save + next.to_save
  return now

// Tony jeden po drugim idą do głośnika razem, więc nie ma między nimi przerw.
fn sounds_from(show: List<Draw>, first: Int) -> List<Draw>
  var series = []
  var i = first
  while i < len(show)
    match at(show, i)
      Sound s => series = series + [s]
      _ => return series
    i = i + 1
  return series

fn is_over(playback: Playback) -> Bool
  return playback.current.state.mode == TheEnd && is_shown(playback) && len(playback.keys) > 0

fn is_shown(playback: Playback) -> Bool
  return playback.shown == len(playback.current.show)

// ---------- klawisze ----------

// Klawiatura w DOS-ie pamiętała 15 klawiszy, a przytrzymany powtarzała po pół sekundy, co 92 ms.
// Tutaj powtarza się tylko strzałka i tylko po pokazie, więc Tasman staje od razu po jej puszczeniu.
fn with_keys(playback: Playback, pressed: List<String>, held: List<String>, passed: Int) -> Playback
  var keys = playback.keys
  var arrow = playback.arrow
  var arrow_ms = playback.arrow_ms + passed
  for name in pressed
    key = game_key(name, held)
    if key != "" && len(keys) < 15
      keys = keys + [key]
    if contains(["left", "right", "up", "down"], name)
      arrow = name
      arrow_ms = 0
  if not contains(held, arrow)
    arrow = ""
  else
    if arrow_ms >= 500 && len(keys) == 0 && is_shown(playback)
      arrow_ms = 500 - 92
      keys = [game_key(arrow, held)]
  return playback with keys: keys, arrow: arrow, arrow_ms: arrow_ms

fn first_key(keys: List<String>) -> String
  if len(keys) == 0
    return ""
  return at(keys, 0)

fn without_first(keys: List<String>) -> List<String>
  var rest = []
  var i = 1
  while i < len(keys)
    rest = rest + [at(keys, i)]
    i = i + 1
  return rest

fn game_key(name: String, held: List<String>) -> String
  alt = contains(held, "option") || contains(held, "control")
  match name
    "left"  => return "ArrowLeft"
    "right" => return "ArrowRight"
    "up"    => return "ArrowUp"
    "down"  => return "ArrowDown"
    "space" => return " "
    "escape" => return "Escape"
    "tab" =>
      if alt
        return "Alt+F10"
      return "F10"
    "z" =>
      if alt
        return "Alt+z"
      return "z"
    "shift" => return ""
    "control" => return ""
    "option" => return ""
    _ => return name
