# Przykładowy projekt: kwota

Najmniejszy program, który używa biblioteki. Pyta o kwotę i walutę i wypisuje ją cyframi i słownie:

```
$ compiler/target/release/sowa run examples/kwota
Kwota: 123.45
Waluta (PLN, EUR, USD): pln
Do zapłaty: 123.45 zł (słownie: sto dwadzieścia trzy złote 45/100)
```

- [sowa.toml](sowa.toml): `[libraries]` wskazuje katalog biblioteki [slownie](../slownie/).
- [src/main.sowa](src/main.sowa): specyfikacja.
- [impl/main.impl.sowa](impl/main.impl.sowa): kod. `slownie.amount_in(total, currency)` to wywołanie funkcji z biblioteki, a `slownie.Currency` i `slownie.UnknownCurrency` to jej typy.
- [tests/main.test.sowa](tests/main.test.sowa): testy całego programu: co odpowie na dobrą i złą kwotę i na nieznaną walutę.

Sprawdzenie:

```sh
compiler/target/release/sowa check examples/kwota
compiler/target/release/sowa test examples/kwota
```
