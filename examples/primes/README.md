# Przykładowy projekt: primes

Liczy liczby pierwsze mniejsze od 20 000 000 w kilku wątkach naraz.

```
$ compiler/target/release/sowa run --release examples/primes
1270607
```

- [src/main.sowa](src/main.sowa): specyfikacja. Parametr `threads: Threads` mówi, że funkcja może pracować w kilku wątkach.
- [impl/main.impl.sowa](impl/main.impl.sowa): kod. `threads.map(lista, from => …)` liczy każdy przedział osobno i oddaje wyniki w kolejności listy.
- [tests/main.test.sowa](tests/main.test.sowa): dalsze testy.

`SOWA_THREADS=1` przed programem włącza liczenie po kolei. Wynik jest ten sam.
