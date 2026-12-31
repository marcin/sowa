fn step(glyph: Glyph, frame: Frame) -> Glyph
  if glyph.ticks > 1
    return glyph with frames: [], text: frame.text
  return glyph with ticks: glyph.ticks + frame.duration, text: frame.text

fn both(a: Glyph, b: Glyph) -> Glyph
  return Glyph(frames: b.frames, ticks: a.ticks, text: b.text)

fn run(glyphs: List<Glyph>) -> List<Glyph>
  return glyphs.map(g =>
    f = at(g.frames, 0)
    if g.ticks > 5
      return g
    return step(g, f)
  )

fn show(g: Glyph) -> String
  return g.text + " " + to_string(g.ticks) + " " + to_string(len(g.frames))

fn main(terminal: Terminal)
  long = "bardzo długi tekst klatki, który nie mieści się w wartości "
  var gs = [1, 2, 3, 9].map(i => Glyph(frames: [Frame(text: long + to_string(i), duration: i), Frame(text: "k", duration: 1)], ticks: i, text: "start"))
  old = gs
  gs = run(gs)
  for g in gs
    terminal.write(show(g) + "\n")
  var one = at(old, 0)
  one = step(one, at(one.frames, 0))
  terminal.write(show(one) + "\n")
  one = both(one, one)
  terminal.write(show(one) + "\n")
  one = step(one, at(one.frames, 0))
  terminal.write(show(one) + "\n")
  one = both(at(old, 1), one)
  terminal.write(show(one) + "\n")
  for g in old
    terminal.write(show(g) + "\n")
