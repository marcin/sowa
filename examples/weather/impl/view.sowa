fn show(place: Place, forecast: Forecast) -> String
  now = forecast.current
  title = bold(place.name + ", " + place.country_code)
  time = weekday(day_of(now.time)) + " " + day_and_month(day_of(now.time)) + ", " + hour_and_minute(now.time)
  lines = (
    ["", "  " + title + "   " + gray(time), ""]
    + now_lines(now) + [""]
    + hours_lines(forecast.hourly) + [""]
    + days_lines(forecast.daily) + [""]
    + ["  " + gray("Dane: Open-Meteo.com (CC BY 4.0)"), ""]
  )
  return join(lines, "\n") + "\n"

// ---- teraz ----

fn now_lines(now: Current) -> List<String>
  sky = sky_from_code(now.weather_code)
  left = draw(picture(sky, now.is_day == 0))
  temperature = degrees(now.temperature_2m)
  blank = pad_left("", 4 * len(temperature), " ")
  middle = [blank] + big(temperature).map(row => paint(row, temperature_color(now.temperature_2m))) + [blank]
  right = [
    bold(sky_name(sky)),
    gray("odczuwalna  ") + degrees(now.apparent_temperature),
    gray("wiatr       ") + wind_arrow(now.wind_direction_10m) + " " + whole(now.wind_speed_10m) + " km/h",
    gray("wilgotność  ") + whole(now.relative_humidity_2m) + "%",
    gray("ciśnienie   ") + whole(now.pressure_msl) + " hPa",
  ]
  var lines = []
  var i = 0
  while i < 5
    lines = lines + ["  " + at(left, i) + "   " + at(middle, i) + "  " + at(right, i)]
    i = i + 1
  return lines

// Strzałka pokazuje, dokąd wieje, a kierunek w danych to strona, z której wieje.
fn wind_arrow(direction: Float) -> String
  example wind_arrow(0) == "↓"
  example wind_arrow(234) == "↗"
  example wind_arrow(350) == "↓"

  return at(["↓", "↙", "←", "↖", "↑", "↗", "→", "↘"], nearest(direction / 45) % 8)

fn big(text: String) -> List<String>(len(α) == 3)
  example big("-12°") == [
    "    ▀█  ▀▀█ ██  ",
    "▀▀   █  █▀▀     ",
    "    ▀▀▀ ▀▀▀     ",
  ]

  var rows = ["", "", ""]
  for sign in chars(text)
    shape = big_sign(sign)
    rows = [at(rows, 0) + at(shape, 0) + " ", at(rows, 1) + at(shape, 1) + " ", at(rows, 2) + at(shape, 2) + " "]
  return rows

fn big_sign(sign: String) -> List<String(len(α) == 3)>(len(α) == 3)
  match sign
    "0" => return ["█▀█", "█ █", "▀▀▀"]
    "1" => return ["▀█ ", " █ ", "▀▀▀"]
    "2" => return ["▀▀█", "█▀▀", "▀▀▀"]
    "3" => return ["▀▀█", " ▀█", "▀▀▀"]
    "4" => return ["█ █", "▀▀█", "  ▀"]
    "5" => return ["█▀▀", "▀▀█", "▀▀▀"]
    "6" => return ["█▀▀", "█▀█", "▀▀▀"]
    "7" => return ["▀▀█", "  █", "  ▀"]
    "8" => return ["█▀█", "█▀█", "▀▀▀"]
    "9" => return ["█▀█", "▀▀█", "▀▀▀"]
    "-" => return ["   ", "▀▀ ", "   "]
    _ => return ["██ ", "   ", "   "]

// ---- rysunek ----

// Jeden znak to dwa piksele, górny i dolny.
fn draw(picture: Picture) -> List<String>(len(α) == 5)
  var rows = []
  var y = 0
  while y < 10
    top = chars(at(picture, y))
    bottom = chars(at(picture, y + 1))
    var row = ""
    var x = 0
    while x < 13
      row = row + two_pixels(at(top, x), at(bottom, x))
      x = x + 1
    rows = rows + [row]
    y = y + 2
  return rows

fn two_pixels(top: String, bottom: String) -> String
  if top == " " && bottom == " "
    return " "
  if top == bottom
    return paint("█", pixel_color(top))
  if bottom == " "
    return paint("▀", pixel_color(top))
  if top == " "
    return paint("▄", pixel_color(bottom))
  return char(27) + "[48;5;" + to_string(pixel_color(bottom)) + "m" + paint("▀", pixel_color(top))

fn pixel_color(pixel: String) -> Color
  match pixel
    "y" => return 214
    "m" => return 179
    "w" => return 248
    "g" => return 244
    "b" => return 32
    _ => return 68

// ---- 24 godziny ----

fn hours_lines(hourly: Hourly) -> List<String>
  chances = hourly.precipitation_probability
  most = highest(chances)
  chart = (
    ["  " + bold("Najbliższe 24 godziny") + "   " + gray(rain_chance(most)), ""]
    + bars(hourly.temperature_2m)
    + [hour_labels(hourly.time)]
  )
  if most == 0
    return chart
  return chart + [rain_row(chances)]

fn rain_chance(most: Percent) -> String
  example rain_chance(0) == "bez opadów"
  example rain_chance(85) == "szansa opadów do 85%"

  if most == 0
    return "bez opadów"
  return "szansa opadów do " + whole(most) + "%"

fn bars(temperatures: List<Float>(len(α) > 0)) -> List<String>
  example plain(at(bars([-1, 5, 10]), 0)) == "    10°       ██"
  example plain(at(bars([-1, 5, 10]), 2)) == "           ▄▄ ██"
  example plain(at(bars([-1, 5, 10]), 5)) == "    -1° ▄▄ ██ ██"

  range = scale(temperatures)
  var rows = []
  var top = 11
  while top > 0
    var row = gray(pad_left(axis_label(top, temperatures), 7, " "))
    for t in temperatures
      row = row + " " + paint(bar_part(position(t, range, 12), top), temperature_color(t))
    rows = rows + [row]
    top = top - 2
  return rows

fn axis_label(top: Int, temperatures: List<Float>(len(α) > 0)) -> String
  if top == 11
    return degrees(highest(temperatures))
  if top == 1
    return degrees(lowest(temperatures))
  return ""

// Wiersz mieści dwa poziomy słupka: top i top - 1.
fn bar_part(level: Int, top: Int) -> String
  if level >= top
    return "██"
  if level == top - 1
    return "▄▄"
  return "  "

fn hour_labels(times: List<Moment>) -> String
  var row = pad_left("", 7, " ")
  var i = 0
  for time in times
    if i % 3 == 0
      row = row + " " + at(split(hour_and_minute(time), ":"), 0)
    else
      row = row + "   "
    i = i + 1
  return gray(row)

fn rain_row(chances: List<Percent>) -> String
  var row = gray(pad_left("opady", 7, " "))
  for chance in chances
    block = at([" ", "▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"], floor((chance * 8 + 99) / 100))
    row = row + " " + paint(block + block, rain_color())
  return row

// ---- siedem dni ----

fn days_lines(daily: Daily) -> List<String>
  week = scale(daily.temperature_2m_min + daily.temperature_2m_max)
  var lines = ["  " + bold("Siedem dni"), ""]
  var i = 0
  for day in daily.time
    var name = weekday(day)
    if i == 0
      name = "dziś"
    lines = lines + [
      "  " + pad_right(name, 6) + " " + day_and_month(day)
      + "  " + pad_right(sky_name(sky_from_code(at(daily.weather_code, i))), 12)
      + " " + range_bar(at(daily.temperature_2m_min, i), at(daily.temperature_2m_max, i), week)
      + rain_sum(at(daily.precipitation_sum, i))
    ]
    i = i + 1
  return lines

// Pasek na wspólnej skali tygodnia, z temperaturami na końcach. Zawsze 40 znaków szerokości.
fn range_bar(low: Float, high: Float, week: Scale) -> String
  example plain(range_bar(0, 29, Scale(low: 0, width: 29))) == "  0° " + pad_left("", 30, "▄") + " 29° "
  example plain(range_bar(3, 4, Scale(low: 0, width: 29))) == "     3° ▄▄ 4°                           "
  example contains(range_bar(0, 29, Scale(low: 0, width: 29)), paint("▄", temperature_color(29)) + " 29°")

  start = position(low, week, 30)
  end = position(high, week, 30)
  var bar = ""
  var i = start
  while i <= end
    bar = bar + paint("▄", temperature_color(week.low + week.width * i / 29))
    i = i + 1
  return pad_left(degrees(low), start + 4, " ") + " " + bar + " " + pad_right(degrees(high), 33 - end)

fn rain_sum(millimeters: Float) -> String
  example plain(rain_sum(6)) == "  6,0 mm"
  example plain(rain_sum(12.63)) == " 12,6 mm"
  example rain_sum(0.04) == ""

  tenths = nearest(millimeters * 10)
  if tenths == 0
    return ""
  number = to_string(tenths / 10) + "," + to_string(tenths % 10)
  return paint(pad_left(number, 5, " ") + " mm", rain_color())

// ---- skala ----

type Scale
  desc Zakres temperatur na wykresie. Ma co najmniej jeden stopień, żeby nie dzielić przez zero.

  low: Float
  width: Float(α >= 1)

fn scale(values: List<Float>(len(α) > 0)) -> Scale
  example scale([4, -1, 3]) == Scale(low: -1, width: 5)
  example scale([2, 2]) == Scale(low: 2, width: 1)

  return Scale(low: lowest(values), width: (highest(values) - lowest(values)) as Float(α >= 1) or 1)

fn position(value: Float, scale: Scale, steps: Int(α > 1)) -> Int(α >= 0 && α < steps)
  desc Miejsce wartości na skali podzielonej na kroki, od 0.

  example position(4, Scale(low: -1, width: 11), 12) == 5
  example position(-9, Scale(low: -1, width: 11), 12) == 0
  example position(11, Scale(low: -1, width: 11), 12) == 11

  step = nearest((value - scale.low) / scale.width * (steps - 1))
  if step < 0
    return 0
  if step >= steps
    return steps - 1
  return step

fn lowest(values: List<Float>(len(α) > 0)) -> Float
  example lowest([4, -1, 3]) == -1

  return at(sort_by(values, v => v), 0)

fn highest(values: List<Float>(len(α) > 0)) -> Float
  example highest([4, -1, 3]) == 4

  return at(sort_by(values, v => v).reverse(), 0)

// ---- liczby i tekst ----

fn nearest(x: Float) -> Int
  example nearest(-0.4) == 0
  example nearest(2.5) == 3

  return floor(x + 0.5)

fn whole(x: Float) -> String
  return to_string(nearest(x))

fn degrees(t: Float) -> String
  example degrees(-0.4) == "0°"

  return whole(t) + "°"

fn pad_right(text: String, width: Int) -> String
  example pad_right("wt.", 6) == "wt.   "
  example pad_right("niedz.", 3) == "niedz."

  return text + pad_left("", width - len(text), " ")

// ---- kolory ----

type Color = Int(α >= 0 && α <= 255)
  desc Numer z palety 256 kolorów terminala.

fn paint(text: String, color: Color) -> String
  return char(27) + "[38;5;" + to_string(color) + "m" + text + char(27) + "[0m"

fn bold(text: String) -> String
  return char(27) + "[1m" + text + char(27) + "[0m"

fn gray(text: String) -> String
  return paint(text, 244)

fn rain_color() -> Color
  return 32

fn temperature_color(t: Float) -> Color
  desc Od fioletu przy mrozie, przez błękit i zieleń, do czerwieni przy upale. Nowy kolor co 3 stopnie.

  example temperature_color(-40) == 98
  example temperature_color(0) == 36
  example temperature_color(36) == 160

  colors = [98, 63, 69, 33, 32, 38, 37, 36, 35, 71, 70, 106, 142, 178, 172, 208, 202, 196, 160]
  step = floor((t + 21) / 3)
  if step < 0
    return at(colors, 0)
  if step >= len(colors)
    return at(colors, len(colors) - 1)
  return at(colors, step)

fn plain(text: String) -> String
  parts = split(text, char(27))
  var out = at(parts, 0)
  var i = 1
  while i < len(parts)
    code = at(split(at(parts, i), "m"), 0) + "m"
    out = out + (drop_prefix(at(parts, i), code) as String or "")
    i = i + 1
  return out
