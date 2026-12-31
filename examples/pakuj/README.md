# Przykładowy projekt: pakuj

Najmniejszy program, który używa biblioteki z kodem w Ruście. Czyta tekst i wypisuje jego rozmiar w bajtach przed spakowaniem i po nim:

```
$ printf 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa' | compiler/target/release/sowa run examples/pakuj
40 → 24
```

- [sowa.toml](sowa.toml): `gzip = { rust = "../gzip" }` wskazuje bibliotekę [gzip](../gzip/). Słowo `rust` zamiast `path` mówi, że jej kodu kompilator nie sprawdza.
- [src/main.sowa](src/main.sowa): specyfikacja.
- [impl/main.impl.sowa](impl/main.impl.sowa): kod. Przedrostek `rust.` w `rust.gzip.pack(data)` przypomina w każdym wywołaniu, że to kod w Ruście.
- [tests/main.test.sowa](tests/main.test.sowa): testy całego programu.

Sprawdzenie:

```sh
compiler/target/release/sowa check examples/pakuj
compiler/target/release/sowa test examples/pakuj
```
