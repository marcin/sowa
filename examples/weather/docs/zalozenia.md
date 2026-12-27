# Założenia

## Uruchomienie

Argumenty to nazwa miejsca, więc `Nowy Sącz` nie potrzebuje cudzysłowu. Bez argumentów program pokazuje pogodę w Krakowie.

Widok idzie na stdout. Błąd idzie na stderr, a program kończy się kodem 1:

| Co się stało | Komunikat |
|---|---|
| Open-Meteo nie zna nazwy | `Open-Meteo nie zna miejsca: Nibylandia` |
| nie ma sieci albo serwer nie działa | `Open-Meteo nie odpowiada` |
| przyszedł inny status albo inna treść | `nieoczekiwana odpowiedź Open-Meteo, status 400` |

## Dane

Dane są z [Open-Meteo](https://open-meteo.com/), które nie wymaga klucza ani konta. Program zadaje dwa pytania: o współrzędne miejsca ({find_place}) i o prognozę dla nich ({find_forecast}).

Z Open-Meteo można korzystać za darmo w celach niekomercyjnych, do 10 000 zapytań dziennie ([warunki](https://open-meteo.com/en/terms)). Dane są na licencji CC BY 4.0, która wymaga podania źródła ([licencja](https://open-meteo.com/en/licence)). Dlatego widok kończy się wierszem o źródle.

Open-Meteo dopasowuje nazwy luźno: „Hel” to dla niego Helsinki, a „Sopot” miejscowość w Rumunii. Dlatego nagłówek podaje kod kraju, a kraj można dopisać po przecinku: `Sopot, PL`. Kontynent nie ma kodu kraju, więc nazwa „Europa” kończy się komunikatem o nieoczekiwanej odpowiedzi:

```sowa
find_place("Europa", geocoding) == StrangeAnswer(status: 200)
```

## Daty

Dzień i godzina to teksty ze wzorcem ({Day} i {Moment}), a nie `Date` i `DateTime`. Program tylko wypisuje je w innej kolejności, a Sowa nie umie jeszcze odczytać z `Date` dnia, miesiąca ani dnia tygodnia. Nie ma też literału daty, którego potrzebuje atrapa.

Dzień tygodnia liczy {weekday}. Przykłady z lat przestępnych i z przełomu wieków:

```sowa
weekday("2000-02-29") == "wt."
weekday("2000-03-01") == "śr."
weekday("2024-12-31") == "wt."
weekday("2100-02-28") == "niedz."
weekday("2100-03-01") == "pon."
```

## Kody pogody

Open-Meteo podaje pogodę [kodem WMO](https://open-meteo.com/en/docs). Program dzieli kody na osiem rodzajów ({Sky}). Marznąca mżawka i marznący deszcz są wśród zwykłych.

| Kody | Rodzaj |
|---|---|
| 0 | bezchmurnie |
| 1, 2 | trochę chmur |
| 3 | pochmurno |
| 45, 48 | mgła |
| 51-57 | mżawka |
| 61-67 i 80-82 | deszcz |
| 71-77 i 85, 86 | śnieg |
| 95-99 | burza |

```sowa
[0, 1, 2, 3].map(code => sky_from_code(code)) == [Clear, FewClouds, FewClouds, Overcast]
[45, 48, 51, 57].map(code => sky_from_code(code)) == [Fog, Fog, Drizzle, Drizzle]
[61, 67, 80, 82].map(code => sky_from_code(code)) == [Rain, Rain, Rain, Rain]
[71, 77, 85, 86].map(code => sky_from_code(code)) == [Snow, Snow, Snow, Snow]
[95, 99].map(code => sky_from_code(code)) == [Storm, Storm]
```

## Atrapy

Testy nie łączą się z siecią. Zamiast serwerów odpowiadają funkcje {geocoding_fake} i {forecasts_fake}. Zakładają o Open-Meteo cztery rzeczy, sprawdzone na prawdziwym serwerze 27 grudnia 2026:

- dla nieznanej nazwy odpowiada statusem 200 i JSON-em bez pola `results`,
- dla kontynentu podaje miejsce bez pola `country_code`,
- dla błędnych współrzędnych odpowiada statusem 400,
- czas podaje bez sekund i bez strefy: `2026-04-18T14:15`.
