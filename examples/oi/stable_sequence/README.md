# Przykładowy projekt: stable_sequence

Zadanie [„Stabilny ciąg”](https://oij.edu.pl/oij16/etap3/zadania/sta/stazad.pdf) z finału XVI Olimpiady Informatycznej Juniorów, rozwiązane w całości w Sowie. Z ciągu liczb trzeba usunąć jak najmniej, żeby każde dwie sąsiednie miały wspólny dzielnik większy od 1.

| | |
|---|---|
| Oficjalne testy | przechodzą wszystkie 75 |
| Najdłuższy test | 11 ms, a na jednym rdzeniu 37 ms |
| Limit czasu w zadaniu | 0,5–1 s dla C++, 2–30 s dla Pythona |
| Pamięć | 12 MB, a limit to 512 MB |

Czas to mediana z 21 uruchomień na Apple M3 Ultra, razem ze startem programu. To inny komputer niż sprawdzarka olimpiady, więc z limitem można go porównać tylko z grubsza.

Program rozkłada każdą liczbę na czynniki pierwsze i pamięta, gdzie ostatnio wystąpił każdy z nich. Jak z tego powstaje najdłuższy ciąg, mówi [method.md](docs/method.md). Rozkład na kilku rdzeniach włącza sam kompilator, w kodzie nic o tym nie ma.

- [src/main.sowa](src/main.sowa): specyfikacja programu.
- [src/sequence.sowa](src/sequence.sowa): ciąg stabilny i szukanie najdłuższego. `property` wymaga, żeby każdy wynik był stabilny.
- [src/input.sowa](src/input.sowa): czytanie danych.
- [impl/](impl/): kod.
- [tests/](tests/): dalsze testy. [sequence.test.sowa](tests/sequence.test.sowa) porównuje długość wyniku z wolnym rozwiązaniem, które sprawdza każdą parę liczb.

## Uruchomienie

Plik w [sample/](sample/) powstał dla tego przykładu i nie pochodzi z zadania.

```
$ sowa run --release examples/oi/stable_sequence < examples/oi/stable_sequence/sample/fifteen.in
9
1 4 5 6 9 11 12 14 15
```

Oficjalne testy to [sta.zip](https://oij.edu.pl/oij16/etap3/zadania/sta/sta.zip) ze [strony olimpiady](https://oij.edu.pl/zbior_zadan/etap3/). Treści zadania ani testów nie ma w repozytorium. Najdłuższych ciągów bywa kilka, więc drugi wiersz wyniku może się różnić od pliku `.out`. Sprawdzaliśmy więc, czy długość jest taka sama, a wypisany ciąg stabilny.
