type Tone
  desc Ton o podanej liczbie taktów na okres; until to takt, w którym się kończy. Zero to cisza.

  divisor: Int
  until: Int

fn samples(sounds: List<Draw>) -> List<Int>
  tones = tones_of(sounds)
  // 44100 próbek na sekundę to 441 na 10 ms.
  count = duration(sounds.filter(d => is_sound(d))) * 441 / 10
  var out = []
  var tone = 0
  var high = false
  var flip = 0
  var start = 0
  while len(out) < count
    stop = (len(out) + 1) * 1193181 / 44100
    var from = start
    var up = 0
    while flip < stop
      if high
        up = up + flip - from
      from = flip
      // Nowy ton zaczyna się dopiero tutaj, bo układ kończył najpierw poprzednie pół okresu.
      while tone + 1 < len(tones) && at(tones, tone).until <= flip
        tone = tone + 1
      divisor = at(tones, tone).divisor
      high = not high && divisor > 0
      flip = flip + half(divisor, high)
    if high
      up = up + stop - from
    // Próbka to średnie wychylenie, więc zmiana w środku próbki też jest słyszalna.
    out = out + [16000 * up / (stop - start) - 8000]
    start = stop
  return out

fn is_sound(draw: Draw) -> Bool
  match draw
    Sound => return true
    _ => return false

// Przy nieparzystej liczbie taktów membrana jest wychylona o takt dłużej.
fn half(divisor: Int, high: Bool) -> Int
  if divisor == 0
    return 1
  if high
    return (divisor + 1) / 2
  return divisor / 2

// Ton zmienia się co 1 Hz. Sound poniżej 19 Hz nic nie robił, więc dalej brzmiał poprzedni ton.
fn tones_of(sounds: List<Draw>) -> List<Tone>
  var tones = []
  var divisor = 0
  var before = 0
  for draw in sounds
    match draw
      Sound s =>
        steps = abs(s.to_hz - s.from_hz) + 1
        var step = 0
        while step < steps
          var hz = s.from_hz + step
          if s.to_hz < s.from_hz
            hz = s.from_hz - step
          if hz > 18
            divisor = 1193181 / hz
          step = step + 1
          tones = tones + [Tone(divisor: divisor, until: (before * steps + s.ms * step) * 1193181 / (1000 * steps))]
        before = before + s.ms
      _ => before = before
  return tones
