fn main(data: Files, own: Files, web: Server)
  web.serve(req => handle(req, data, own))

fn handle(req: Request, data: Files, own: Files) -> Response
  match req.method, req.path
    Get, "/pictures" => return Ok(body: load_pictures(data))
    Post, "/start"   => return reply(first_step(all_levels(data, own)), data, own)
    Post, "/step" =>
      move = req.body as Move or return BadRequest(body: "To nie jest krok gry")
      return reply(step(move.state, move.key, move.ms, all_levels(data, own)), data, own)
    _, _ => return NotFound(body: "Nie ma takiego adresu")

fn reply(next: Step, data: Files, own: Files) -> Response
  fonts = load_fonts(data)
  for level in next.to_save
    match save_level(level, own)
      FileSaved => return reply(next with to_save: [], data, own)
      FileError => return InternalServerError(body: "Nie udało się zapisać planszy")
  return Ok(body: Reply(state: next.state, show: next.show.map(draw => dots(draw, fonts)), tick: next.tick))
