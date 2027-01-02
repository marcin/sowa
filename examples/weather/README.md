# Przykładowy projekt: weather

Pogoda w terminalu dla podanego miejsca: teraz, na najbliższe 24 godziny i na siedem dni. Dane są z [Open-Meteo](https://open-meteo.com/), które nie wymaga klucza ani konta.

![Pogoda w Krakowie: rysunek słońca za chmurą, 18°, wykres temperatury na 24 godziny i paski temperatur na siedem dni](assets/screenshot.png)

Przykład pokazuje:

- zapytania HTTP do dwóch serwerów. Program łączy się tylko z adresami z [sowa.toml](sowa.toml),
- JSON zamieniany na typy z warunkami ([src/types.sowa](src/types.sowa)). Odpowiedź, która ich nie spełnia, kończy się komunikatem, a nie dziwnym widokiem,
- testy bez sieci. Za serwery odpowiadają atrapy ([tests/open_meteo_fake.test.sowa](tests/open_meteo_fake.test.sowa)),
- cały widok jako przykład w dokumentacji ([docs/view.md](docs/view.md)). Test nie przejdzie, gdy zmieni się w nim choć jeden znak.

## Uruchomienie

```sh
compiler/target/release/sowa run examples/weather                   # Kraków
compiler/target/release/sowa run examples/weather -- Nowy Sącz
compiler/target/release/sowa run examples/weather -- Sopot, PL      # sam „Sopot” to miejscowość w Rumunii
compiler/target/release/sowa run --fake geocoding --fake forecasts examples/weather   # bez sieci, jak na obrazku
```

`sowa build examples/weather` tworzy zwykły program `examples/weather/.sowa/app_rs`, który można skopiować do katalogu z `PATH`, np. pod nazwą `pogoda`.

Sprawdzenie, bez sieci:

```sh
compiler/target/release/sowa check examples/weather
compiler/target/release/sowa test examples/weather
```

## Struktura

Człowiek czyta `sowa.toml`, `src/`, `docs/` i jeden plik z `tests/`: atrapy.

```
weather/
  sowa.toml                 dwa adresy, z którymi program może się łączyć
  src/                      specyfikacja
    types.sowa              miejsce, prognoza i błędy
    open_meteo.sowa         pytania o miejsce i o prognozę
    sky.sowa                rodzaj pogody: nazwa i rysunek
    calendar.sowa           dzień tygodnia i zapis dat
    view.sowa               widok w terminalu
    main.sowa               argumenty i komunikaty o błędach
  impl/                     kod, w plikach o tych samych nazwach, z .impl.sowa
  tests/
    main.test.sowa             testy całego programu na atrapach
    open_meteo_fake.test.sowa  atrapy obu serwerów
  docs/
    design.md               skąd są dane, daty, kody pogody, atrapy
    view.md                 co jest na ekranie, z całym widokiem jako przykładem
```

## Czego nie obsługuje

- Widok ma do 80 znaków szerokości. W węższym oknie wiersze się łamią.
- Kolory są zawsze, także gdy wyjście idzie do pliku.
- Gdy kilka miejsc ma tę samą nazwę, program bierze to, które Open-Meteo podaje jako pierwsze.
