fn read_tour(text: String, level: Level, art: Art) -> Tour
  var sectors = level.sectors
  var sprites = []
  var cameras = []
  for line in split(text, "\n")
    words = split(line, " ")
    if at(words, 0) == "sector"
      number = whole(at(words, 1))
      sectors = replace_at(sectors, number, at(sectors, number) with ceiling: to_float(whole(at(words, 2))))
    if at(words, 0) == "sprite"
      picture = number_of(art.sprite_numbers, at(words, 4))
      if picture >= 0
        x = to_float(whole(at(words, 1)))
        y = to_float(whole(at(words, 2)))
        sprites = sprites + [Sprite(x: x, y: y, sector: sector_at(level, x, y), floor: to_float(whole(at(words, 3))), picture: picture)]
    if at(words, 0) == "frame"
      cameras = cameras + [Camera(x: to_float(whole(at(words, 1))), y: to_float(whole(at(words, 2))), eye: to_float(whole(at(words, 3))), angle: to_float(whole(at(words, 4))) / 1000.0)]
  return Tour(level: (level with sectors: sectors), sprites: sprites, cameras: cameras)

fn whole(text: String) -> Int
  return parse_int(text) as Int or 0

fn draw_frame(tour: Tour, art: Art, lens: Lens, pixels: List<Int>, number: Int) -> List<Int>
  return draw_view(pixels, lens, tour.level, art, at(tour.cameras, number), tour.sprites, number)

fn checksum(pixels: List<Int>) -> Int
  var sum = 0
  for pixel in pixels
    sum = (sum * 31 + pixel) % 1000000007
  return sum
