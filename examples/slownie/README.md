# Przykładowa biblioteka: slownie

Zapisuje liczby i kwoty słownie po polsku, np. na fakturze. Używa jej program [kwota](../kwota/). Jak działają biblioteki, opisuje [docs/biblioteki.md](../../docs/biblioteki.md).

- [src/slownie.sowa](src/slownie.sowa): specyfikacja i zarazem wszystko, co biblioteka udostępnia: funkcje `number`, `amount`, `amount_in` i `currency` oraz typy `Currency` i `CurrencyError`.
- [impl/slownie.impl.sowa](impl/slownie.impl.sowa): kod i funkcje pomocnicze, których aplikacja nie zawoła.
- [sowa.toml](sowa.toml): sama nazwa. Biblioteka nie ma zasobów.

Sprawdzenie:

```sh
compiler/target/release/sowa check examples/slownie
compiler/target/release/sowa test examples/slownie
```
