// Ten plik człowiek czyta: jest w .github/CODEOWNERS i nie jest zwinięty w PR (.gitattributes).
// Każda linia to założenie o Open-Meteo. Jeśli prawdziwy serwer działa inaczej, poprawia się
// najpierw atrapę (za zgodą człowieka), a dopiero potem kod.

fn geocoding_fake(req: HttpRequest) -> HttpResponse
  if not starts_with(req.path, "/v1/search?")
    return HttpResponse(status: 404, body: "")
  // Europa, bez country_code.
  if contains(req.path, "name=%45%75%72%6f%70%61")
    return HttpResponse(status: 200, body: "{\"results\":[{\"name\":\"Europa\",\"latitude\":48.69096,\"longitude\":9.14062}]}")
  // Każda nazwa poza Krakowem.
  if not contains(req.path, "name=%4b%72%61%6b%c3%b3%77")
    return HttpResponse(status: 200, body: "{\"generationtime_ms\":0.5}")
  krakow = Place(name: "Kraków", country_code: "PL", latitude: 50.06143, longitude: 19.93658)
  return HttpResponse(status: 200, body: to_json(Places(results: [krakow])))

fn forecasts_fake(req: HttpRequest) -> HttpResponse
  if not starts_with(req.path, "/v1/forecast?")
    return HttpResponse(status: 404, body: "")
  if not starts_with(req.path, "/v1/forecast?latitude=50.06143&longitude=19.93658&")
    return HttpResponse(status: 400, body: "{\"error\":true,\"reason\":\"Latitude must be in range of -90 to 90°.\"}")
  current = Current(
    time: "2026-04-18T14:15",
    temperature_2m: 17.6,
    apparent_temperature: 16.2,
    relative_humidity_2m: 48,
    pressure_msl: 1014.3,
    wind_speed_10m: 11.9,
    wind_direction_10m: 234,
    weather_code: 2,
    is_day: 1,
  )
  hourly = Hourly(
    time: [
      "2026-04-18T14:00", "2026-04-18T15:00", "2026-04-18T16:00", "2026-04-18T17:00",
      "2026-04-18T18:00", "2026-04-18T19:00", "2026-04-18T20:00", "2026-04-18T21:00",
      "2026-04-18T22:00", "2026-04-18T23:00", "2026-04-19T00:00", "2026-04-19T01:00",
      "2026-04-19T02:00", "2026-04-19T03:00", "2026-04-19T04:00", "2026-04-19T05:00",
      "2026-04-19T06:00", "2026-04-19T07:00", "2026-04-19T08:00", "2026-04-19T09:00",
      "2026-04-19T10:00", "2026-04-19T11:00", "2026-04-19T12:00", "2026-04-19T13:00",
    ],
    temperature_2m: [
      17.6, 18.4, 18.9, 18.7, 17.5, 15.2, 13.1, 12.0, 11.3, 10.4, 9.6, 8.8,
      8.1, 7.3, 6.7, 6.2, 6.6, 8.3, 10.9, 13.2, 15.0, 16.4, 17.3, 17.9,
    ],
    precipitation_probability: [
      0, 0, 5, 20, 45, 70, 85, 75, 55, 30, 15, 5,
      0, 0, 0, 0, 0, 0, 0, 0, 5, 10, 10, 5,
    ],
  )
  daily = Daily(
    time: ["2026-04-18", "2026-04-19", "2026-04-20", "2026-04-21", "2026-04-22", "2026-04-23", "2026-04-24"],
    weather_code: [61, 2, 0, 3, 95, 45, 71],
    temperature_2m_min: [5.4, 6.2, 7.9, 10.3, 11.8, 4.1, -1.6],
    temperature_2m_max: [18.9, 19.7, 23.4, 24.8, 21.0, 12.2, 5.3],
    precipitation_sum: [4.2, 0, 0, 0.3, 12.6, 0, 2.1],
  )
  return HttpResponse(status: 200, body: to_json(Forecast(current: current, hourly: hourly, daily: daily)))
