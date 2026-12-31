# Przykładowy projekt: shop

Mały sklep w terminalu, który pokazuje, jak podzielić większy program na katalogi. Pyta o produkt i liczbę sztuk, liczy rabat i wypisuje paragon:

```
$ compiler/target/release/sowa run examples/shop
Kod produktu (kubek, koszulka, plakat): koszulka
Liczba sztuk: 10
Koszulka, 79.90 zł x 10 = 759.05 zł, zostało: 90
```

## Układ

```
src/
  main.sowa               # program: łączy katalogi
  types.sowa              # typy wspólne: Price, Quantity, Percent
  catalog/products.sowa   # produkty
  stock/levels.sowa       # stan magazynu
  sales/orders.sowa       # pozycja zamówienia i jej wartość
  sales/discounts.sowa    # rabat za ilość
impl/                     # te same ścieżki, w środku kod
tests/                    # te same ścieżki, w środku dalsze testy
  main.sowa               # testy całego programu: co klient wpisał i co zobaczył
  sales/discounts.sowa    # rabat na granicach progów
```

## Jak odwołać się do rzeczy z katalogu

Przed nazwą pisze się katalog: `catalog.find(code)`, `sales.Line`, `stock.TooFew`. Nie ma `import`.

- **Z innego katalogu i z `main.sowa`:** zawsze z katalogiem. Dlatego `catalog.describe` (opis produktu) i `sales.describe` (pozycja na paragonie) mogą nazywać się tak samo.
- **W tym samym katalogu:** bez przedrostka. [impl/sales/orders.impl.sowa](impl/sales/orders.impl.sowa) woła po prostu `discount(…)` z pliku obok.
- **Z plików wprost w `src/`:** wszędzie bez przedrostka. `Quantity` z [src/types.sowa](src/types.sowa) to `Quantity` w każdym katalogu.
- **Nazwa pliku się nie liczy:** `total` z `src/sales/orders.sowa` to `sales.total`. Plik w katalogu można podzielić bez zmian w reszcie programu.

W opisach jest tak samo: [docs/sprzedaz.md](docs/sprzedaz.md) odwołuje się do `{sales.discount}`.

Wszystkie reguły: [docs/zalozenia.md](../../docs/zalozenia.md#katalogi-w-src).

Sprawdzenie:

```sh
compiler/target/release/sowa check examples/shop
compiler/target/release/sowa test examples/shop
```
