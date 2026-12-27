fn find_place(name: String, geocoding: Http) -> Place | WeatherError
  body = try get_body("/v1/search?count=1&language=pl&name=" + url_encode(name), geocoding)
  places = body as Places or return StrangeAnswer(status: 200)
  match places.results
    [place] => return place
    _ => return UnknownPlace

fn find_forecast(place: Place, forecasts: Http) -> Forecast | WeatherError
  path = join([
    "/v1/forecast?latitude=" + to_string(place.latitude),
    "longitude=" + to_string(place.longitude),
    "timezone=auto",
    "current=temperature_2m,apparent_temperature,relative_humidity_2m,pressure_msl,wind_speed_10m,wind_direction_10m,weather_code,is_day",
    "forecast_hours=24",
    "hourly=temperature_2m,precipitation_probability",
    "forecast_days=7",
    "daily=weather_code,temperature_2m_min,temperature_2m_max,precipitation_sum",
  ], "&")
  body = try get_body(path, forecasts)
  return body as Forecast or StrangeAnswer(status: 200)

fn get_body(path: String, server: Http) -> String | WeatherError
  match server.get(path)
    HttpResponse response =>
      if response.status != 200
        return StrangeAnswer(status: response.status)
      return response.body
    HttpError => return NoAnswer

// Każdy bajt jako % i dwie cyfry szesnastkowe, więc żaden znak z nazwy nie zmieni adresu.
fn url_encode(text: String) -> String(matches(α, "^(%[0-9a-f]{2})*$"))
  example url_encode("Łódź") == "%c5%81%c3%b3%64%c5%ba"
  example url_encode("a&b") == "%61%26%62"

  var out = ""
  var i = 0
  for digit in chars(to_hex(to_bytes(text)))
    if i % 2 == 0
      out = out + "%"
    out = out + digit
    i = i + 1
  return out
