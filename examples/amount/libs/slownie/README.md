# slownie

Biblioteka w języku [Sowa](https://github.com/sowalang/sowa): zapisuje liczby i kwoty słownie po polsku, np. na fakturze.

**Wersje 0.x są próbne.** Funkcje i typy mogą się zmienić w każdej wersji.

```sh
sowa add https://github.com/sowalang/slownie
```

```
slownie.amount(123.45)                  // sto dwadzieścia trzy złote 45/100
slownie.amount_in(5, slownie.Usd)       // pięć dolarów 00/100
slownie.number(1234)                    // tysiąc dwieście trzydzieści cztery
```

Wszystko, co biblioteka udostępnia, stoi w [src/slownie.sowa](src/slownie.sowa). Kod jest w [impl/](impl/).

- Liczby i kwoty od 0 do 999 999 999. Inną odrzuca kompilator albo `as`.
- Waluty: złoty, euro i dolar. `currency` zamienia kod, np. `"EUR"`, na walutę.
- Biblioteka ma same czyste funkcje. Nie czyta plików i nie łączy się z siecią.

Całą bibliotekę w użyciu pokazuje program [amount](https://github.com/sowalang/sowa/tree/main/examples/amount).

## Zmiany w bibliotece

```sh
sowa check
sowa test
sowa review --base main
```

Wynik tych poleceń wklej do opisu PR. Resztę opisu, czyli co ma przejrzeć człowiek, tłumaczy [Opis PR w Sowie](https://github.com/sowalang/sowa/blob/main/docs/pull-requests.md).

Wersja to tag `vX.Y.Z`. Wydanego tagu się nie przesuwa: programy mają w `sowa.toml` hash plików i odrzucą inną treść. Poprawka to zawsze nowa wersja.

## Licencja

[MIT](LICENSE)
