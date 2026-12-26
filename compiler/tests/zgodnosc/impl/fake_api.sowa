fn fake_api(req: HttpRequest) -> HttpResponse
  if req.path == "/ok"
    return HttpResponse(status: 200, body: to_json(Answer(id: 7, text: req.path)))
  if req.path == "/bad"
    return HttpResponse(status: 200, body: "{}")
  return HttpResponse(status: 404, body: "")
