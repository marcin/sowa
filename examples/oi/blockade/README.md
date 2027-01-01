# Przykładowy projekt: blockade

Zadanie [„Blokada”](https://szkopul.edu.pl/problemset/problem/JkT6CwdepjCQnJ9c6CwxHolZ/site/?key=statement) z II etapu XV Olimpiady Informatycznej, rozwiązane w całości w Sowie. Mieszkańcy każdego miasta chcą odwiedzić wszystkie pozostałe. Dla każdego miasta trzeba podać, ile tych spotkań przepadnie, gdy się je zablokuje.

| | Sowa | Rozwiązanie organizatorów w C++ |
|---|---|---|
| Oficjalne testy | przechodzą wszystkie 16 | |
| Najdłuższy test | 40 ms | 98 ms |
| Pamięć | 81 MB | 20 MB |

**Program nie mieści się w limicie pamięci z zadania, czyli w 32 MB.** Wczytuje całe wejście naraz, bo tak jest najprościej.

Czas to mediana z 21 uruchomień na Apple M3 Ultra, razem ze startem programu. Rozwiązanie w C++ skompilował `clang++ -O2`. Czyta ono dane przez `scanf`, a to duża część jego czasu, więc ta tabelka nie mówi, że samo liczenie jest w Sowie szybsze.

Program przechodzi kraj raz, bez rekurencji, i z tego jednego przejścia wie, na jakie części rozpada się on bez każdego z miast. Jak to działa, mówi [method.md](docs/method.md).

- [src/main.sowa](src/main.sowa): specyfikacja programu.
- [src/country.sowa](src/country.sowa): kraj i liczenie spotkań.
- [src/input.sowa](src/input.sowa): czytanie danych.
- [impl/](impl/): kod.
- [tests/](tests/): dalsze testy. [country.test.sowa](tests/country.test.sowa) porównuje wynik z wolnym rozwiązaniem, które dla każdego zablokowanego miasta sprawdza od nowa, dokąd da się dojechać.

## Uruchomienie

Plik w [sample/](sample/) powstał dla tego przykładu i nie pochodzi z zadania. Opisuje dwa trójkąty miast połączone mostem i dwa miasta na uboczu.

```
$ sowa run --release examples/oi/blockade < examples/oi/blockade/sample/two_bridges.in
16
16
40
46
48
16
42
16
16
```

Oficjalne testy to [oi15-etap2-blo.zip](https://www.oi.edu.pl/media/attachment/20110704/oi15-etap2-blo.zip) ze [strony olimpiady](https://www.oi.edu.pl/l/15oi_ksiazeczka/). Treści zadania ani testów nie ma w repozytorium. Jeden test sprawdzisz tak:

```sh
sowa run --release examples/oi/blockade < blo10.in | diff -w - blo10.out
```
