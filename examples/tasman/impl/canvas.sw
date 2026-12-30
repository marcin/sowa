fn black_canvas() -> Canvas
  var pixels = bytes([0])
  while len(pixels) < 640 * 350
    pixels = pixels + bytes([0])
  return Canvas(pixels: pixels)

fn painted(canvas: Canvas, show: List<Draw>, pictures: Map<String, Picture>, fonts: Fonts) -> Canvas
  var pixels = canvas.pixels
  for draw in show
    match dots(draw, fonts)
      Fill f =>
        var row = 0
        while row < f.height
          var column = 0
          while column < f.width
            pixels = dot(pixels, f.x + column, f.y + row, f.colour)
            column = column + 1
          row = row + 1
      Image i =>
        picture = get(pictures, i.name) as Picture or Picture(width: 0, height: 0, pixels: "")
        colours = to_bytes(picture.pixels)
        var n = 0
        while n < len(colours)
          pixels = dot(pixels, i.x + n % picture.width, i.y + n / picture.width, digit(at(colours, n)))
          n = n + 1
      Dots d =>
        var y = d.y
        for row in d.rows
          points = to_bytes(row)
          var column = 0
          while column < len(points)
            // 49 to znak „1”.
            if at(points, column) == 49
              pixels = dot(pixels, d.x + column, y, d.colour)
            column = column + 1
          y = y + 1
      _ => pixels = pixels
  return Canvas(pixels: pixels)

fn dot(pixels: Bytes, x: Int, y: Int, colour: Int) -> Bytes
  if x < 0 || x >= 640 || y < 0 || y >= 350
    return pixels
  return replace_at(pixels, y * 640 + x, colour)

// Wartość cyfry szesnastkowej podanej jako kod znaku: 48 to „0”, a 97 to „a”.
fn digit(code: Int) -> Int
  if code >= 97
    return code - 87
  return code - 48

fn checksum(canvas: Canvas) -> Int
  var sum = 0
  var i = 0
  while i < len(canvas.pixels)
    sum = (sum * 257 + at(canvas.pixels, i)) % 1000000007
    i = i + 1
  return sum

fn screen_after(keys: List<String>, data: Files, own: Files) -> Canvas
  levels = all_levels(data, own)
  pictures = load_pictures(data)
  fonts = load_fonts(data)
  var now = first_step(levels)
  var canvas = painted(black_canvas(), now.show, pictures, fonts)
  for key in keys
    if key == ""
      now = step(now.state, key, 100, levels)
    else
      now = step(now.state, key, 0, levels)
    canvas = painted(canvas, now.show, pictures, fonts)
  return canvas

fn window_picture(canvas: Canvas) -> List<Int>
  var picture = []
  var y = 0
  while y < 960
    // Ten sam wiersz ekranu zajmuje 2 albo 3 wiersze obrazu, więc wystarczy policzyć go raz.
    row = y * 350 / 960
    line = window_line(canvas.pixels, row)
    while y < 960 && y * 350 / 960 == row
      picture = picture + line
      y = y + 1
  return picture

fn window_line(pixels: Bytes, row: Int) -> List<Int>
  colours = palette()
  var line = []
  var i = row * 640
  while i < (row + 1) * 640
    colour = at(colours, at(pixels, i))
    line = line + [colour, colour]
    i = i + 1
  return line

// Kolory karty EGA w kolejności numerów, zapisane jako czerwony * 65536 + zielony * 256 + niebieski.
fn palette() -> List<Int>
  dark = [0, 170, 43520, 43690, 11141120, 11141290, 11162880, 11184810]
  light = [5592405, 5592575, 5635925, 5636095, 16733525, 16733695, 16777045, 16777215]
  return dark + light
