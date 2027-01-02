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
  main.sowa             # program: łączy katalogi
  types.sowa            # typy wspólne: Price, Quantity, Percent i krótka nazwa Product
  catalog/product.sowa  # produkty
  stock/level.sowa      # stan magazynu
  sales/line.sowa       # pozycja zamówienia i jej wartość
  sales/discount.sowa   # rabat za ilość
impl/                   # te same ścieżki, w środku kod
tests/                  # te same ścieżki, w środku dalsze testy
  main.test.sowa        # testy całego programu: co klient wpisał i co zobaczył
  sales/discount.test.sowa  # rabat na granicach progów
```

## Jak odwołać się do rzeczy z katalogu

Nazwa to ścieżka do pliku z kropkami: `find` z `src/catalog/product.sowa` to `catalog.product.find(code)`. Nie ma `import`.

- **Typ o nazwie pliku jej nie powtarza:** `Line` z `src/sales/line.sowa` to `sales.Line`. Zapis `sales.line.Line` też działa.
- **W tym samym pliku:** bez przedrostka. Do pliku obok pisze się całą nazwę: [impl/sales/line.impl.sowa](impl/sales/line.impl.sowa) woła `sales.discount.percent(…)`.
- **Z plików wprost w `src/`:** wszędzie bez przedrostka. `Quantity` z [src/types.sowa](src/types.sowa) to `Quantity` w każdym katalogu.
- **Krótka nazwa typu:** po linii `type Product = catalog.Product` w [src/types.sowa](src/types.sowa) wystarczy `Product`, także w `Product(code: …, name: …, price: …)`.
- **Te same nazwy w dwóch plikach nie przeszkadzają:** `catalog.product.describe` to opis produktu, a `sales.line.describe` pozycja na paragonie.

W opisach jest tak samo: [docs/sales.md](docs/sales.md) odwołuje się do `{sales.discount.percent}`.

Wszystkie reguły: [docs/design.md](../../docs/design.md#katalogi-w-src).

Sprawdzenie:

```sh
compiler/target/release/sowa check examples/shop
compiler/target/release/sowa test examples/shop
```
