fn parse_reading(line: String) -> Reading | ReadingError
  match split(line, ";")
    [name, value] =>
      station = name as Station or return BadLine
      temperature = parse_float(value) as Float or return BadLine
      return Reading(station: station, temperature: temperature)
    _ => return BadLine

fn add_reading(stats: Map<Station, Stats>, reading: Reading) -> Map<Station, Stats>
  t = reading.temperature
  match get(stats, reading.station)
    NoKey => return put(stats, reading.station, Stats(low: t, high: t, total: t, count: 1))
    Stats s =>
      var low = s.low
      if t < low
        low = t
      var high = s.high
      if t > high
        high = t
      return put(stats, reading.station, Stats(low: low, high: high, total: s.total + t, count: s.count + 1))

fn average(stats: Stats) -> Float
  return stats.total / stats.count

fn report(stats: Map<Station, Stats>) -> String
  var out = ""
  for name in sort_by(keys(stats), n => n)
    s = get(stats, name) as Stats or return out
    out = out + name + ": od " + degrees(s.low) + " do " + degrees(s.high) + ", średnio " + degrees(average(s)) + "\n"
  return out

fn degrees(x: Float) -> String
  return to_string(round(x, 1))

fn read_stats(path: String, files: Files, terminal: Terminal) -> Map<Station, Stats> | FileError
  var stats = empty_map()
  var number = 0
  for line in try files.lines(path)
    number = number + 1
    match parse_reading(line)
      Reading r => stats = add_reading(stats, r)
      BadLine => terminal.write_error("pominięty wiersz " + to_string(number) + ": " + line + "\n")
  return stats
