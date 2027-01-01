# Przykładowa biblioteka: in_words

Zapisuje liczby i kwoty słownie po polsku, np. na fakturze. Używa jej program [amount](../amount/). Jak działają biblioteki, opisuje [docs/biblioteki.md](../../docs/biblioteki.md).

- [src/in_words.sowa](src/in_words.sowa): specyfikacja i zarazem wszystko, co biblioteka udostępnia: funkcje `number`, `amount`, `amount_in` i `currency` oraz typy `Currency` i `CurrencyError`.
- [impl/in_words.impl.sowa](impl/in_words.impl.sowa): kod i funkcje pomocnicze, których aplikacja nie zawoła.
- [sowa.toml](sowa.toml): sama nazwa. Biblioteka nie ma zasobów.

Sprawdzenie:

```sh
compiler/target/release/sowa check examples/in_words
compiler/target/release/sowa test examples/in_words
```
