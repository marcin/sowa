# Przykładowy projekt: skates

Zadanie [„Łyżwy”](https://szkopul.edu.pl/problemset/problem/kadKFW3YScAMW8o20u0BctQh/site/?key=statement) z II etapu XVI Olimpiady Informatycznej, rozwiązane w całości w Sowie. Do klubu zapisują się i wypisują ludzie o różnych rozmiarach stóp. Po każdej zmianie trzeba powiedzieć, czy wszyscy mogą naraz dostać pasujące łyżwy.

| | Sowa | Rozwiązanie organizatorów w C++ |
|---|---|---|
| Oficjalne testy | przechodzą wszystkie 16 | |
| Najdłuższy test | 123 ms | 144 ms |
| Pamięć | 72 MB | 14 MB |

**Program nie mieści się w limicie pamięci z zadania, czyli w 32 MB.** Przed liczeniem wczytuje całe wejście ze wszystkimi zmianami, a jest ich do 500 000.

Czas to mediana z 21 uruchomień na Apple M3 Ultra, razem ze startem programu. Rozwiązanie w C++ skompilował `clang++ -O2`. Czyta ono dane przez `scanf`, a to duża część jego czasu, więc ta tabelka nie mówi, że samo liczenie jest w Sowie szybsze.

Program nie rozdaje łyżew po każdej zmianie. Sprawdza jedną liczbę w korzeniu drzewa, a dlaczego to wystarczy, mówi [method.md](docs/method.md).

- [src/main.sowa](src/main.sowa): specyfikacja programu.
- [src/club.sowa](src/club.sowa): klub, zmiany i pytanie, czy łyżew starczy.
- [src/input.sowa](src/input.sowa): czytanie danych.
- [impl/](impl/): kod.
- [tests/](tests/): dalsze testy. [club.test.sowa](tests/club.test.sowa) porównuje odpowiedzi z prawdziwym rozdawaniem łyżew w małych klubach.

## Uruchomienie

Plik w [sample/](sample/) powstał dla tego przykładu i nie pochodzi z zadania.

```
$ sowa run --release examples/oi/skates < examples/oi/skates/sample/winter.in
TAK
TAK
TAK
TAK
TAK
TAK
NIE
TAK
```

Oficjalne testy to [oi16-etap2-lyz.zip](https://www.oi.edu.pl/media/attachment/20110704/oi16-etap2-lyz.zip) ze [strony olimpiady](https://www.oi.edu.pl/l/16oi_ksiazeczka/). Treści zadania ani testów nie ma w repozytorium. Jeden test sprawdzisz tak:

```sh
sowa run --release examples/oi/skates < lyz10b.in | diff -w - lyz10b.out
```
