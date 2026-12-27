# Przykładowy projekt: kwota

Najmniejszy program, który używa biblioteki. Pyta o kwotę i wypisuje ją cyframi i słownie:

```
$ compiler/target/release/sowa run examples/kwota
Kwota: 123.45
Do zapłaty: 123.45 zł (słownie: sto dwadzieścia trzy złote 45/100)
```

- [sowa.toml](sowa.toml): `[libraries]` wskazuje katalog biblioteki [slownie](../slownie/).
- [src/main.sowa](src/main.sowa): specyfikacja.
- [impl/main.sowa](impl/main.sowa): kod. `slownie.amount(total)` to wywołanie funkcji z biblioteki.

Sprawdzenie:

```sh
compiler/target/release/sowa check examples/kwota
compiler/target/release/sowa test examples/kwota
```
