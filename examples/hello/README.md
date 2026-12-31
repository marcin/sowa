# Przykładowy projekt: hello

Najprostszy program w Sowie, ten sam co na [sowalang.org](https://sowalang.org/#przyklad): pyta o imię i wypisuje powitanie.

```
$ compiler/target/release/sowa run examples/hello
Jak się nazywasz? Marta
Witaj, Marta!
```

- [src/main.sowa](src/main.sowa): specyfikacja. Funkcja `greet` dostaje imię w parametrze, a `example` podaje, jaki tekst ma zwrócić.
- [docs/powitanie.md](docs/powitanie.md): opis. Wskazuje go wiersz `doc powitanie.md#treść` w specyfikacji, a `{greet}` w opisie wskazuje funkcję. `sowa check` sprawdza oba odnośniki, a przykład z opisu uruchamia `sowa test`.
- [impl/main.impl.sowa](impl/main.impl.sowa): kod. Człowiek nie musi go czytać, bo zgodność z `example` sprawdza `sowa test`.
- [tests/main.test.sowa](tests/main.test.sowa): dalsze testy. `run_main(input: "Marta\n")` uruchamia cały program i sprawdza, co wypisał.
- [sowa.toml](sowa.toml): program ma dostęp tylko do terminala.

Sprawdzenie:

```sh
compiler/target/release/sowa check examples/hello
compiler/target/release/sowa test examples/hello
```
