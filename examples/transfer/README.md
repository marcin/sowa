# Przykładowy projekt: transfer

Program z biblioteką z gita. Pyta o numer rachunku i kwotę i wypisuje podsumowanie przelewu:

```
$ compiler/target/release/sowa run examples/transfer
Rachunek: 61 1090 1014 0000 0712 1981 2874
Kwota: 123.45
Przelew 123.45 zł na rachunek PL61 1090 1014 0000 0712 1981 2874
```

- [sowa.toml](sowa.toml): `[libraries]` podaje adres, wersję i hash biblioteki [iban](https://github.com/sowalang/iban). Linię dopisało `sowa add https://github.com/sowalang/iban`.
- [libs/iban/](libs/iban/): źródła biblioteki. Nie zmienia się ich ręcznie, bo `sowa check` porównuje je z hashem.
- [src/main.sowa](src/main.sowa): specyfikacja.
- [impl/main.impl.sowa](impl/main.impl.sowa): kod. `iban.read(...)` to funkcja z biblioteki, a `iban.Iban` i `iban.WrongChecksum` to jej typy.
- [tests/main.test.sowa](tests/main.test.sowa): testy całego programu.

Sprawdzenie:

```sh
compiler/target/release/sowa check examples/transfer
compiler/target/release/sowa test examples/transfer
```

Jak działają biblioteki, opisuje [docs/biblioteki.md](../../docs/biblioteki.md).
