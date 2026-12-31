fn box(x1: Int, y1: Int, x2: Int, y2: Int, colour: Colour) -> Draw
  return Fill(x: x1, y: y1, width: x2 - x1 + 1, height: y2 - y1 + 1, colour: colour)

fn frame(x1: Int, y1: Int, x2: Int, y2: Int, colour: Colour) -> List<Draw>
  return [
    box(x1, y1, x2, y1, colour),
    box(x1, y2, x2, y2, colour),
    box(x1, y1, x1, y2, colour),
    box(x2, y1, x2, y2, colour),
  ]

fn raised(x1: Int, y1: Int, x2: Int, y2: Int, colour: Colour, light: Colour, dark: Colour) -> List<Draw>
  return [
    box(x1, y1, x2, y2, colour),
    box(x1, y1, x2 - 1, y1, light),
    box(x1, y1 + 1, x2 - 2, y1 + 1, light),
    box(x1, y1, x1, y2 + 1, light),
    box(x1 + 1, y1, x1 + 1, y2, light),
    box(x1 + 2, y1, x1 + 2, y2 - 1, light),
    box(x1 + 3, y1, x1 + 3, y2 - 2, light),
    box(x1 + 2, y2, x2, y2, dark),
    box(x1 + 4, y2 - 1, x2, y2 - 1, dark),
    box(x2, y1, x2, y2, dark),
    box(x2 - 1, y1 + 1, x2 - 1, y2, dark),
    box(x2 - 2, y1 + 1, x2 - 2, y2, dark),
    box(x2 - 3, y1 + 2, x2 - 3, y2, dark),
    box(x1, y2 + 1, x2 + 1, y2 + 1, dark),
    box(x2 + 1, y1, x2 + 1, y2 + 1, dark),
  ]

fn panel(x1: Int, y1: Int, x2: Int, y2: Int, colour: Colour, light: Colour, dark: Colour) -> List<Draw>
  return [
    box(x1 - 2, y1 - 2, x2 + 2, y1 - 2, light),
    box(x1 - 2, y1 - 1, x2 + 1, y1 - 1, light),
    box(x1 - 2, y1, x1 - 2, y2 + 2, light),
    box(x1 - 1, y1, x1 - 1, y2 + 1, light),
    box(x2 + 2, y1 - 1, x2 + 2, y2 + 2, dark),
    box(x2 + 1, y1, x2 + 1, y2 + 2, dark),
    box(x1, y2 + 1, x2, y2 + 1, dark),
    box(x1 - 1, y2 + 2, x2 + 2, y2 + 2, dark),
    box(x1, y1, x2, y2, colour),
  ]

fn window(x1: Int, y1: Int, x2: Int, y2: Int, colour: Colour, light: Colour, dark: Colour) -> List<Draw>
  brown = frame(x1 - 4, y1 - 4, x2 + 4, y2 + 4, 6)
  outer = frame(x1 - 5, y1 - 5, x2 + 5, y2 + 5, 0)
  inner = frame(x1 - 3, y1 - 3, x2 + 3, y2 + 3, 0)
  return panel(x1, y1, x2, y2, colour, light, dark) + brown + outer + inner

fn write(x: Int, y: Int, colour: Colour, text: String) -> Draw
  return Label(x: x, y: y, colour: colour, face: Small, text: text)

fn write_bold(x: Int, y: Int, colour: Colour, text: String) -> List<Draw>
  return [write(x, y, colour, text), write(x + 1, y, colour, text)]

fn clear_screen() -> Draw
  return Fill(x: 0, y: 0, width: 640, height: 350, colour: 0)

fn moved_down(show: List<Draw>, by: Int) -> List<Draw>
  return show.map(draw => lower(draw, by))

fn lower(draw: Draw, by: Int) -> Draw
  match draw
    Fill f  => return f with y: f.y + by
    Image i => return i with y: i.y + by
    Label l => return l with y: l.y + by
    Dots d  => return d with y: d.y + by
    Wait w  => return w
    Sound s => return s

fn duration(show: List<Draw>) -> Int(α >= 0)
  var total = 0
  for draw in show
    match draw
      Wait w  => total = total + w.ms
      Sound s => total = total + s.ms
      _ => total = total
  return total
