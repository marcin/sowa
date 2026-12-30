type Todo
  id: Int
  title: String

fn fake_api(request: HttpRequest) -> HttpResponse
  match request.path
    "/todos/1" => return HttpResponse(status: 200, body: "{\"id\":1,\"title\":\"kupić mleko i coś jeszcze\"}")
    "/bad" => return HttpResponse(status: 200, body: "to nie json")
    "/echo" =>
      return HttpResponse(status: 201, body: to_json(request))
    _ => return HttpResponse(status: 404, body: "brak " + request.path + " " + to_json(request.method) + request.body)

fn get_todo(path: String, http: Http) -> Todo | HttpError | NoValue
  match http.get(path)
    HttpResponse r =>
      if r.status != 200
        return NoValue
      return r.body as Todo or return NoValue
    HttpError => return HttpError

fn main(terminal: Terminal, http: Http)
  for p in ["/todos/1", "/bad", "/nie", "bez-ukosnika", "?q=1"]
    match get_todo(p, http)
      Todo t => terminal.write(to_string(t.id) + " " + t.title + "\n")
      NoValue => terminal.write("brak " + p + "\n")
      HttpError => terminal.write("błąd " + p + "\n")
  var i = 0
  while i < 5
    match http.post("/echo", "treść numer " + to_string(i) + " dłuższa niż piętnaście")
      HttpResponse r => terminal.write(to_string(r.status) + " " + r.body + "\n")
      HttpError => terminal.write("błąd\n")
    i = i + 1
  match http.get("/x")
    HttpResponse r => terminal.write(r.body + "\n")
    HttpError => terminal.write("błąd\n")
