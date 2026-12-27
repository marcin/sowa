# Przykładowy projekt: weather-from-files

Raport temperatur po stacjach z pliku z wierszami `stacja;temperatura`. Pokazuje argumenty programu, plik czytany wiersz po wierszu, słownik i `Float`.

```
$ compiler/target/release/sowa run examples/weather-from-files -- data/odczyty.txt
pominięty wiersz 5: Gdańsk;brak danych
Gdańsk: od 8 do 8, średnio 8
Kraków: od 12.5 do 14.1, średnio 13.3
Suwałki: od -3.5 do 1, średnio -1.3
```

Ścieżka liczy się od katalogu projektu, bo tylko do niego daje dostęp zasób `files` w `sowa.toml`. Wiersz o błędzie idzie na stderr, więc raport można zapisać przez `> raport.txt`.

Specyfikacja jest w `src/`, a założenia w [docs/zalozenia.md](docs/zalozenia.md). Sprawdzenie:

```sh
compiler/target/release/sowa check examples/weather-from-files
compiler/target/release/sowa test examples/weather-from-files
```
