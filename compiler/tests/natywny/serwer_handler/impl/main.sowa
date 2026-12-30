type Note
  text: String

fn handle(request: HttpRequest, db: Db) -> HttpResponse
  match request.method, segments(request.path)
    Get, ["notes"] =>
      return HttpResponse(status: 200, body: to_json(db.all<Note>("notes")))
    Post, ["notes", id] =>
      note = request.body as Note or return HttpResponse(status: 400, body: "zła treść")
      db.save("notes", key: id, value: note)
      return HttpResponse(status: 201, body: id)
    Delete, ["notes", id] =>
      db.delete("notes", key: id)
      return HttpResponse(status: 204, body: "")
    Get, ["notes", id] =>
      n = db.get<Note>("notes", key: id) as Note or return HttpResponse(status: 404, body: "brak")
      return HttpResponse(status: 200, body: n.text)
    Put, _ => return HttpResponse(status: 405, body: request.path)
    _, p => return HttpResponse(status: 404, body: join(p, ","))

fn main(terminal: Terminal, db: Db)
  reqs = [HttpRequest(method: Post, path: "/notes/a", body: "{\"text\":\"pierwsza notatka o sporej długości\"}"), HttpRequest(method: Post, path: "/notes/b", body: "[]"), HttpRequest(method: Get, path: "/notes", body: ""), HttpRequest(method: Get, path: "/notes/a", body: ""), HttpRequest(method: Put, path: "/x/y", body: ""), HttpRequest(method: Delete, path: "/notes/a", body: ""), HttpRequest(method: Get, path: "/notes/a", body: ""), HttpRequest(method: Patch, path: "/a//b/", body: "")]
  for r in reqs
    res = handle(r, db)
    terminal.write(to_string(res.status) + " " + res.body + "\n")
    terminal.write(to_json(r.method) + " " + to_json(res) + "\n")
