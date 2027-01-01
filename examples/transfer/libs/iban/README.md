# iban

Biblioteka w języku [Sowa](https://github.com/sowalang/sowa): sprawdza i zapisuje numery rachunków bankowych IBAN.

**Wersje 0.x są próbne.** Funkcje i typy mogą się zmienić w każdej wersji.

```sh
sowa add https://github.com/sowalang/iban
```

```
match iban.read("61 1090 1014 0000 0712 1981 2874")
  iban.Iban n => terminal.write(iban.grouped(n) + "\n")   // PL61 1090 1014 0000 0712 1981 2874
  iban.IbanError => terminal.write_error("zły numer rachunku\n")
```

Wszystko, co biblioteka udostępnia, stoi w [src/iban.sowa](src/iban.sowa). Reszta plików to kod ([impl/](impl/)) i testy ([tests/](tests/)).

- `read` czyta numer wpisany przez człowieka i sprawdza kraj, długość oraz sumę kontrolną. Zna 89 krajów z rejestru IBAN.
- `grouped` zapisuje numer po cztery znaki.
- Biblioteka ma same czyste funkcje. Nie czyta plików i nie łączy się z siecią, więc nikomu nie wyśle numeru.
- Poprawny numer nie musi należeć do istniejącego rachunku. Tego biblioteka nie sprawdza.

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
