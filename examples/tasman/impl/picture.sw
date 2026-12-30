fn decode_mst(text: String, count: Int(α >= 0)) -> List<String>
  var pixels = []
  var colour = "0"
  var digits_left = 0
  var number = ""
  for c in chars(text)
    if digits_left > 0
      number = number + c
      digits_left = digits_left - 1
      if digits_left == 0
        repeats = parse_int(number) as Int or 0
        pixels = add_pixels(pixels, colour, min_of(repeats, count - len(pixels)))
    else if contains("0123456789abcdef", c)
      colour = c
      pixels = add_pixels(pixels, colour, min_of(1, count - len(pixels)))
    else
      digits_left = repeat_digits(c)
      number = ""
  return add_pixels(pixels, colour, count - len(pixels))

// Litera mówi, ile cyfr ma liczba powtórzeń koloru, która stoi po niej.
fn repeat_digits(letter: String) -> Int
  match letter
    "p" => return 1
    "r" => return 2
    "s" => return 3
    "t" => return 4
    "u" => return 5
    "w" => return 6
    "x" => return 7
    "y" => return 8
    _ => return 0

fn add_pixels(pixels: List<String>, colour: String, count: Int) -> List<String>
  var out = pixels
  var left = count
  while left > 0
    out = out + [colour]
    left = left - 1
  return out

fn min_of(a: Int, b: Int) -> Int
  if a < b
    return a
  return b

fn cut(sheet: List<String>, sheet_width: Int(α > 0), x: Int, y: Int, width: Int, height: Int) -> Picture
  var pixels = []
  var row = y
  while row < y + height
    var column = x
    while column < x + width
      i = row * sheet_width + column
      if i < len(sheet)
        pixels = pixels + [at(sheet, i)]
      else
        pixels = pixels + ["0"]
      column = column + 1
    row = row + 1
  return Picture(width: width, height: height, pixels: join(pixels, ""))

fn load_pictures(data: Files) -> Map<String, Picture>
  tiles = decode_mst(drop_prefix(read_text("TAS.MST", data), "MSt VertigO 561 112 "), 561 * 112)
  var pictures = empty_map()
  pictures = put(pictures, "grass_a", cut(tiles, 561, 51, 0, 52, 31))
  pictures = put(pictures, "grass_b", cut(tiles, 561, 0, 0, 51, 31))
  pictures = put(pictures, "grass_c", cut(tiles, 561, 102, 0, 51, 31))
  pictures = put(pictures, "nitro", cut(tiles, 561, 153, 0, 51, 31))
  pictures = put(pictures, "coin", cut(tiles, 561, 204, 0, 51, 31))
  pictures = put(pictures, "stone", cut(tiles, 561, 255, 0, 51, 31))
  pictures = put(pictures, "fence", cut(tiles, 561, 306, 0, 51, 31))
  pictures = put(pictures, "wall", cut(tiles, 561, 357, 0, 51, 31))
  pictures = put(pictures, "tasman", cut(tiles, 561, 408, 0, 51, 31))
  pictures = put(pictures, "exit", cut(tiles, 561, 459, 0, 51, 31))
  pictures = put(pictures, "blast", cut(tiles, 561, 510, 0, 51, 31))
  pictures = put(pictures, "step_a", cut(tiles, 561, 0, 31, 51, 31))
  pictures = put(pictures, "step_b", cut(tiles, 561, 51, 31, 51, 31))
  pictures = put(pictures, "ride_a", cut(tiles, 561, 102, 31, 51, 31))
  pictures = put(pictures, "ride_b", cut(tiles, 561, 90, 62, 51, 31))
  pictures = put(pictures, "title", cut(tiles, 561, 153, 31, 367, 83))
  pictures = put(pictures, "version", cut(tiles, 561, 0, 62, 91, 52))
  for line in split(read_text("TASMAN.MST", data), "MSt VertigO ")
    if starts_with(line, "51 31 ") && not has_key(pictures, "face")
      pictures = put(pictures, "face", whole(drop_prefix(line, "51 31 "), 51, 31))
    else if starts_with(line, "51 31 ")
      pictures = put(pictures, "jaw", whole(drop_prefix(line, "51 31 "), 51, 31))
    else if starts_with(line, "90 50 ")
      pictures = put(pictures, "end", whole(drop_prefix(line, "90 50 "), 90, 50))
  return pictures

fn whole(text: String, width: Int, height: Int) -> Picture
  first_line = at(split(text, "\n"), 0)
  return Picture(width: width, height: height, pixels: join(decode_mst(first_line, width * height), ""))

fn read_text(name: String, data: Files) -> String
  return data.read(name) as String or ""
