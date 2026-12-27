fn sky_from_code(code: Int) -> Sky
  if code == 0
    return Clear
  if code <= 2
    return FewClouds
  if code == 3
    return Overcast
  if code <= 48
    return Fog
  if code <= 57
    return Drizzle
  if code <= 67
    return Rain
  if code <= 77
    return Snow
  if code <= 82
    return Rain
  if code <= 86
    return Snow
  return Storm

fn sky_name(sky: Sky) -> String
  match sky
    Clear => return "bezchmurnie"
    FewClouds => return "trochę chmur"
    Overcast => return "pochmurno"
    Fog => return "mgła"
    Drizzle => return "mżawka"
    Rain => return "deszcz"
    Snow => return "śnieg"
    Storm => return "burza"

fn picture(sky: Sky, night: Bool) -> Picture
  match sky
    Clear =>
      if night
        return moon()
      return sun()
    FewClouds =>
      if night
        return moon_and_cloud()
      return sun_and_cloud()
    Overcast => return cloud_and([
      "             ",
      "             ",
      "             ",
      "             ",
    ])
    Fog => return fog()
    Drizzle => return cloud_and([
      "  b   b   b  ",
      "             ",
      "    b   b    ",
      "             ",
    ])
    Rain => return cloud_and([
      "  b   b   b  ",
      " b   b   b   ",
      "    b   b    ",
      "   b   b     ",
    ])
    Snow => return cloud_and([
      "  s   s   s  ",
      "             ",
      "    s   s    ",
      "  s   s   s  ",
    ])
    Storm => return cloud_and([
      "  b   yy  b  ",
      " b   yy  b   ",
      "     yyy     ",
      "      y      ",
    ])

fn sun() -> Picture
  return [
    "      y      ",
    "  y       y  ",
    "    yyyyy    ",
    "   yyyyyyy   ",
    "y  yyyyyyy  y",
    "   yyyyyyy   ",
    "    yyyyy    ",
    "  y       y  ",
    "      y      ",
    "             ",
  ]

fn moon() -> Picture
  return [
    "     mmm     ",
    "   mmmm      ",
    "  mmmm       ",
    "  mmm        ",
    "  mmm        ",
    "  mmmm     m ",
    "   mmmmmmmmm ",
    "    mmmmmmm  ",
    "      mmm    ",
    "             ",
  ]

fn sun_and_cloud() -> Picture
  return [
    "     y       ",
    " y       y   ",
    "    yyy      ",
    "   yywwww    ",
    "y  ywwwwwww  ",
    " wwwwwwwwwww ",
    "wwwwwwwwwwwww",
    " ggggggggggg ",
    "             ",
    "             ",
  ]

fn moon_and_cloud() -> Picture
  return [
    "    mmm      ",
    "  mmmm       ",
    " mmmm        ",
    " mmm  www    ",
    " mmmwwwwwww  ",
    " mmwwwwwwwwww",
    "  wwwwwwwwwww",
    "   ggggggggg ",
    "             ",
    "             ",
  ]

fn fog() -> Picture
  return [
    "             ",
    "  gggggggg   ",
    "             ",
    "gggggggggg   ",
    "             ",
    "   gggggggggg",
    "             ",
    " gggggggggg  ",
    "             ",
    "             ",
  ]

fn cloud_and(below: List<String>) -> Picture
  return [
    "     wwww    ",
    "   wwwwwwww  ",
    " wwwwwwwwwwww",
    "wwwwwwwwwwwww",
    "wwwwwwwwwwwww",
    " ggggggggggg ",
  ] + below
