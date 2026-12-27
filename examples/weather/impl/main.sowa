fn main(terminal: Terminal, geocoding: Http, forecasts: Http)
  var name = join(terminal.args(), " ")
  if name == ""
    name = "Kraków"
  match weather(name, geocoding, forecasts)
    String view => terminal.write(view)
    UnknownPlace => fail("Open-Meteo nie zna miejsca: " + name, terminal)
    NoAnswer => fail("Open-Meteo nie odpowiada", terminal)
    StrangeAnswer answer => fail("nieoczekiwana odpowiedź Open-Meteo, status " + to_string(answer.status), terminal)

fn fail(message: String, terminal: Terminal)
  terminal.write_error(message + "\n")
  terminal.exit(1)

fn weather(name: String, geocoding: Http, forecasts: Http) -> String | WeatherError
  place = try find_place(name, geocoding)
  forecast = try find_forecast(place, forecasts)
  return show(place, forecast)
