# Biblioteki

Biblioteka to kod w Sowie, którego używa kilka aplikacji. Ten opis mówi, jak ją zrobić, jak jej użyć i co człowiek przy tym zatwierdza. Na razie działa najprostsza wersja: biblioteka leży w katalogu obok aplikacji i ma typy oraz czyste funkcje. Reszta jest w [planie](#plan).

Przykład: biblioteka [slownie](../examples/slownie/) zapisuje kwotę słownie, a program [kwota](../examples/kwota/) jej używa.

## Jak użyć

Aplikacja wymienia bibliotekę w `sowa.toml`:

```toml
[libraries]
slownie = { path = "../slownie" }
```

i używa jej funkcji i typów z nazwą biblioteki:

```
fn symbol(currency: slownie.Currency) -> String
  match currency
    slownie.Pln => return "zł"
    slownie.Eur => return "€"
    slownie.Usd => return "$"

fn summary(total: Money(α >= 0 && α <= 999999999), currency: slownie.Currency) -> String
  return "Do zapłaty: " + to_string(total) + " " + symbol(currency) + " (słownie: " + slownie.amount_in(total, currency) + ")"
```

Nie ma `import`. Skąd jest funkcja albo typ, widać w miejscu użycia. `path` liczy się od katalogu z `sowa.toml` aplikacji.

### Gdy nazwa jest zajęta

Aplikacja może mieć katalog `src/sales/` i chcieć użyć biblioteki `sales`. Nadaje jej wtedy w `sowa.toml` inną nazwę, a w `name` podaje prawdziwą:

```toml
[libraries]
sales_lib = { path = "../sales", name = "sales" }
```

`sales.total(x)` to funkcja z katalogu, a `sales_lib.total(x)` z biblioteki. Tak samo rozróżnia się dwie biblioteki o tej samej nazwie. Gdy nazwa jest zajęta, komunikat `sowa check` podaje gotową linię do wpisania.

- **Tylko przy konflikcie.** Gdy nazwa jest wolna, inna to błąd. Dzięki temu biblioteka prawie wszędzie nazywa się tak samo.
- Jedna biblioteka może mieć w aplikacji tylko jedną nazwę.
- `sowa review` pokazuje obie nazwy: `nowa biblioteka ../sales (sales jako sales_lib)`.
- Katalogi wewnątrz biblioteki nie kolidują z katalogami aplikacji.

### Typy

- Nazwę biblioteki pisze się przed typem, rekordem i wariantem: `slownie.Currency`, `slownie.Eur`, `lib.Item(name: "a")`. Działa to w sygnaturach, polach, `match`, `is`, `as` i w przykładach.
- Błąd z biblioteki obsługuje się w `match` (`slownie.UnknownCurrency => …`) albo podaje dalej przez `try`. Funkcja musi go wtedy mieć w wyniku: `-> Order | slownie.CurrencyError`.
- Do własnego typu można wpisać cały typ z biblioteki (`type Problem = slownie.CurrencyError | BadId`), ale nie jego pojedynczy wariant.
- **W `to_string` i w JSON-ie nie ma nazwy biblioteki:** `slownie.Eur` to `"Eur"`. Dlatego w jednym polu nie mogą spotkać się `Eur` z aplikacji i `slownie.Eur`: z JSON-a nie dałoby się odczytać, który to. Komunikaty testów podają pełną nazwę.

## Jak zrobić

Biblioteka to zwykły projekt Sowy bez funkcji `main` i bez `[resources]`:

```
slownie/
  sowa.toml               # [project] name = "slownie"
  src/slownie.sowa        # publiczne typy i funkcje: sygnatury, desc, example
  impl/slownie.impl.sowa  # ciała, funkcje pomocnicze i wewnętrzne typy
```

- **Publiczny jest jeden plik: `src/<nazwa>.sowa`.** Kto chce wiedzieć, co biblioteka umie, czyta tylko jego. Funkcje i typy z innych plików w `src/`, także z [katalogów](zalozenia.md#katalogi-w-src), i z `impl/` są wewnętrzne i aplikacja ich nie użyje.
- **Nazwa** z `[project]` musi być taka sama jak w `[libraries]` aplikacji, chyba że [jest tam zajęta](#gdy-nazwa-jest-zajęta). Składa się z małych liter a-z, cyfr i `_`, bo stoi w kodzie przed kropką.
- **`sowa check` i `sowa test`** działają w katalogu biblioteki jak w każdym projekcie. `sowa run` i `sowa build` kończą się błędem, bo nie ma programu do uruchomienia.

## Co sprawdza kompilator

- `sowa check`, `test`, `run` i `build` w aplikacji najpierw sprawdzają każdą bibliotekę. Błąd w niej ma ścieżkę od aplikacji: `../slownie/impl/slownie.impl.sowa:12`.
- Warunki w sygnaturze biblioteki obowiązują na granicy: `slownie.amount(-1)` przerywa program tak samo jak własna funkcja.
- Tak samo warunki w typach: pole typu `Int(α >= 0)` w rekordzie biblioteki obowiązuje też, gdy rekord tworzy aplikacja.
- Funkcja albo typ, który jest wewnętrzny albo nieznany, to błąd kompilacji. Przy nieznanym komunikat podaje, co jest publiczne.
- Publiczna specyfikacja nie może używać typu wewnętrznego, bo aplikacja nie mogłaby go nazwać.
- `match` musi obsłużyć wszystkie warianty typu z biblioteki. Gdy biblioteka doda wariant, `sowa check` pokaże w aplikacji każdy `match` bez `_`, w którym go brakuje.
- Zmienna, parametr ani parametr lambdy nie może nazywać się jak biblioteka, a w samej bibliotece także jak wariant.
- Funkcja aplikacji nie może zasłonić funkcji wbudowanej, której używa biblioteka. Inaczej aplikacja po cichu zmieniłaby jej działanie. Poza tym nazwy z aplikacji i z biblioteki nie kolidują.
- Przykłady biblioteki uruchamia `sowa test` w jej katalogu, a nie w aplikacji. Testy mutacyjne aplikacji też pomijają jej kod.

## Uprawnienia

Biblioteka nie ma zasobów, więc sama nie dostanie sieci, bazy ani zegara. Dziś nie może też wziąć uprawnienia w parametrze. Wszystkie jej funkcje są czyste: mogą źle policzyć, ale niczego nie wyślą ani nie zapiszą.

## Zatwierdzanie

`[libraries]` stoi w `sowa.toml`, czyli pod CODEOWNERS. Nowa albo zmieniona biblioteka jest w `sowa review` na górze listy, przy uprawnieniach:

```
  [1] uprawnienie     slownie    sowa.toml:7       nowa biblioteka ../slownie
```

Biblioteka ma własną specyfikację i zatwierdza się ją osobno: `sowa review --base main` w jej katalogu.

**Ograniczenie:** `sowa review` i `sowa check --ci` w aplikacji nie patrzą na zmiany w plikach biblioteki. Zmiana w `../slownie/src/` nie unieważnia zatwierdzenia aplikacji. Dlatego `src/` i `sowa.toml` biblioteki powinny mieć właściciela w CODEOWNERS, a CI powinno uruchamiać `sowa check --ci` i `sowa test` także w jej katalogu.

## Czego jeszcze nie ma

`sowa check` zgłasza błąd, gdy biblioteka:

- bierze uprawnienie w parametrze,
- używa innej biblioteki.

Biblioteka nie działa też z `--bun`, a odnośniki `{slownie.amount}` i `{slownie.Currency}` w dokumentacji nie są rozpoznawane.

## Plan

W tej kolejności. Nic z tej listy jeszcze nie działa.

1. **Uprawnienia w parametrach:** najpierw `Http` i `Clock`. Aplikacja przekazuje swój zasób, więc widać, dokąd biblioteka się łączy. `Db` dopiero wtedy, gdy da się je zawęzić do wybranych tabel.
2. **Biblioteki z gita:** `{ git = "...", version = "1.2.0", hash = "..." }`. Źródła trafiają do `libs/` w repozytorium aplikacji, więc budowanie nie potrzebuje sieci, a zmiana w bibliotece jest w diffie.
3. **`sowa update`:** przed zmianą wersji uruchamia publiczne przykłady starej wersji na nowym kodzie i pokazuje różnicę w specyfikacji. Osobna kategoria w `sowa review` pokaże zmiany, które psują aplikację, np. ostrzejszy warunek parametru.
4. **Biblioteki używające bibliotek:** aplikacja wymienia wszystkie, także pośrednie, każdą w jednej wersji.

Nie ma w planie publicznego rejestru pakietów. Powody i inne odrzucone warianty są w [przemyslenia.md](przemyslenia.md#biblioteki-2026-12-27).
