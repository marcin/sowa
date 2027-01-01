# Biblioteki

Biblioteka to kod w Sowie, którego używa kilka aplikacji. Ten opis mówi, jak ją zrobić, jak jej użyć i co człowiek przy tym zatwierdza. Na razie działa najprostsza wersja: biblioteka leży w katalogu obok aplikacji i ma typy oraz funkcje. Reszta jest w [planie](#plan).

Przykład: biblioteka [slownie](../examples/slownie/) zapisuje kwotę słownie, a program [kwota](../examples/kwota/) jej używa. Biblioteka [postgres](../examples/postgres/) łączy się z bazą PostgreSQL, a używa jej program [tasks](../examples/tasks/). Gdy czegoś nie ma w Sowie, biblioteka może użyć [kodu w Ruście](#kod-w-ruście), ale to jest niebezpieczne.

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

`sales.total(x)` to funkcja z katalogu, a `sales_lib.total(x)` z biblioteki. Tak samo rozróżnia się dwie biblioteki o tej samej nazwie. Biblioteka [w Ruście](#kod-w-ruście) nie koliduje z katalogiem, bo stoi za `rust.`. Gdy nazwa jest zajęta, komunikat `sowa check` podaje gotową linię do wpisania.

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

Biblioteka to zwykły projekt Sowy bez funkcji `main` i bez `[resources]` (może mieć `[resources.test]`):

```
slownie/
  sowa.toml               # [project] name = "slownie"
  src/slownie.sowa        # publiczne typy i funkcje: sygnatury, desc, example
  impl/slownie.impl.sowa  # ciała, funkcje pomocnicze i wewnętrzne typy
```

- **Publiczny jest jeden plik: `src/<nazwa>.sowa`.** Kto chce wiedzieć, co biblioteka umie, czyta tylko jego. Funkcje i typy z innych plików w `src/`, także z [katalogów](zalozenia.md#katalogi-w-src), i z `impl/` są wewnętrzne i aplikacja ich nie użyje.
- **Nazwa** z `[project]` musi być taka sama jak w `[libraries]` aplikacji, chyba że [jest tam zajęta](#gdy-nazwa-jest-zajęta). Składa się z małych liter a-z, cyfr i `_`, bo stoi w kodzie przed kropką.
- **`sowa check` i `sowa test`** działają w katalogu biblioteki jak w każdym projekcie. `sowa run` i `sowa build` kończą się błędem, bo nie ma programu do uruchomienia.

## Kod w Ruście

Biblioteka w Sowie może być cienką nakładką na bibliotekę z Rusta. Zamiast `impl/` ma wtedy `rust/`, czyli zwykły pakiet Cargo:

```
gzip/
  sowa.toml            # [project] name = "gzip"
  src/gzip.sowa        # specyfikacja, taka sama jak w każdej bibliotece
  rust/Cargo.toml      # użyte pakiety
  rust/Cargo.lock      # ich wersje i sumy kontrolne; bez tego pliku sowa check nie przechodzi
  rust/src/lib.rs      # pub fn o tych samych nazwach co w specyfikacji
```

Aplikacja pisze `rust` zamiast `path`:

```toml
[libraries]
gzip = { rust = "../gzip" }
```

W kodzie przed nazwą takiej biblioteki stoi `rust.`: `rust.gzip.pack(data)`. Widać więc od razu, które wywołanie prowadzi do kodu niesprawdzonego przez kompilator. Przykład: biblioteka [gzip](../examples/gzip/) i program [pakuj](../examples/pakuj/).

### Przedrostek `rust.`

- **Jest obowiązkowy** przed funkcją, typem i wariantem, także w `src/`: `rust.gzip.pack(data)`, `-> String | rust.gzip.UnpackError`, `rust.gzip.NotGzip => …`. `gzip.pack(data)` to błąd z podpowiedzią. Błędem jest też `rust.` przed biblioteką w Sowie.
- **W samej bibliotece go nie ma:** używa ona swoich nazw bez przedrostka.
- **`rust` jest wtedy zajęte:** w programie z biblioteką w Ruście tak nie może nazywać się zmienna, parametr, katalog w `src/` ani inna biblioteka. W pozostałych programach `rust` to zwykła nazwa.
- **`gzip` zostaje wolne:** zmienna, parametr albo katalog mogą się tak nazywać, bo w kodzie stoi `rust.gzip`.

### To jest niebezpieczne

Kodu w Ruście kompilator nie sprawdza. Taka biblioteka i każdy pakiet, którego używa, może czytać pliki, łączyć się z siecią i zepsuć pamięć programu, choć jej specyfikacja wygląda na czyste funkcje. Dlatego:

- `sowa check`, `test`, `run` i `build` ostrzegają o tym za każdym razem i radzą napisać bibliotekę w Sowie:

  ```
  uwaga: sowa.toml:7: biblioteka gzip jest w Ruście, więc jest niebezpieczna: może czytać pliki i łączyć się z siecią, a kompilator tego nie sprawdza
      bezpieczniej napisać ją w Sowie: zamiast rust/ zrób impl/gzip.impl.sowa, a src/gzip.sowa zostaje bez zmian (docs/biblioteki.md)
  ```

- `rust = "…"` stoi w `sowa.toml`, czyli pod CODEOWNERS. `path` przy takiej bibliotece to błąd.
- `sowa check` i `sowa review` nie kompilują ani nie uruchamiają kodu w Ruście. Robią to `test`, `run` i `build`, więc nową bibliotekę trzeba przejrzeć przed nimi. Dotyczy to też `build.rs`, który działa już w czasie kompilacji.
- Zmiana w `rust/` stoi w `sowa review` biblioteki na górze, przy uprawnieniach, i unieważnia zatwierdzenie w `sowa check --ci`. `rust/` powinno mieć właściciela w CODEOWNERS.

### Jak przejść na Sowę

Specyfikacja biblioteki się nie zmienia:

1. Usuń `rust/` i napisz `impl/<nazwa>.impl.sowa`.
2. Uruchom `sowa test`. Te same przykłady sprawdzą nowy kod.
3. W aplikacji zamień w `sowa.toml` `rust` na `path` i usuń `rust.` z kodu. `sowa check` wskaże każde miejsce, które zostało.

### Typy

| W Sowie | Parametr w Ruście | Wynik w Ruście |
|---|---|---|
| `Int` | `i64` | `i64` |
| `Float` | `f64` | `f64` |
| `Bool` | `bool` | `bool` |
| `String` | `&str` | `String` |
| `Bytes` | `&[u8]` | `Vec<u8>` |
| `T \| NotGzip \| TooBig` | – | `Result<T, &'static str>` albo `Result<T, String>` |

Błąd to nazwa wariantu bez pól: `Err("TooBig")`. Zwykły typ z warunkiem, np. `Int(α >= 0)`, to nadal `i64`.

- Warunki z typów obowiązują: parametry i wynik są sprawdzane przy każdym wywołaniu. Przykłady, `property` i warunki wyniku `sowa test` sprawdza tak jak w Sowie.
- Funkcja o innych typach niż w specyfikacji to błąd kompilacji, a komunikat podaje, jak ma wyglądać.
- Panika w Ruście kończy program z komunikatem i linią z `rust/`.
- **Funkcja ma być czysta:** dla tych samych danych ma dawać ten sam wynik. Kompilator tego nie sprawdzi, a korzysta z tego przy testach.

### Czego potrzebuje

Na komputerze musi być Rust (`cargo` i `rustc`, albo ścieżka do cargo w `SOWA_CARGO`). Za pierwszym razem cargo pobiera pakiety z crates.io w wersjach z `Cargo.lock`. Wynik zostaje w `.sowa/rust/`, więc następne uruchomienie nie czeka.

## Co sprawdza kompilator

- `sowa check`, `test`, `run` i `build` w aplikacji najpierw sprawdzają każdą bibliotekę. Błąd w niej ma ścieżkę od aplikacji: `../slownie/impl/slownie.impl.sowa:12`.
- Warunki w sygnaturze biblioteki obowiązują na granicy: `slownie.amount(-1)` przerywa program tak samo jak własna funkcja.
- Tak samo warunki w typach: pole typu `Int(α >= 0)` w rekordzie biblioteki obowiązuje też, gdy rekord tworzy aplikacja.
- Funkcja albo typ, który jest wewnętrzny albo nieznany, to błąd kompilacji. Przy nieznanym komunikat podaje, co jest publiczne.
- Publiczna specyfikacja nie może używać typu wewnętrznego, bo aplikacja nie mogłaby go nazwać.
- `match` musi obsłużyć wszystkie warianty typu z biblioteki. Gdy biblioteka doda wariant, `sowa check` pokaże w aplikacji każdy `match` bez `_`, w którym go brakuje.
- Zmienna, parametr ani parametr lambdy nie może nazywać się jak biblioteka w Sowie, a w samej bibliotece także jak wariant.
- Funkcja aplikacji nie może zasłonić funkcji wbudowanej, której używa biblioteka. Inaczej aplikacja po cichu zmieniłaby jej działanie. Poza tym nazwy z aplikacji i z biblioteki nie kolidują.
- Przykłady biblioteki uruchamia `sowa test` w jej katalogu, a nie w aplikacji. Testy mutacyjne aplikacji też pomijają jej kod.

## Uprawnienia

Biblioteka nie ma zasobów, więc sama nie dostanie sieci ani zegara. Może je wziąć w parametrze, a wtedy aplikacja przekazuje swój zasób:

```
rows = postgres.query("select id, name from people", [], db)
```

- **Dokąd biblioteka się łączy, mówi `sowa.toml` aplikacji.** Funkcja biblioteki bez uprawnienia w sygnaturze jest czysta: może źle policzyć, ale niczego nie wyśle ani nie zapisze.
- **Dozwolone są `Http`, `Tcp` i `Clock`.** `Db` daje dostęp do wszystkich tabel, więc czeka na zawężenie.
- **`only = ["postgres"]`** przy zasobie pozwala wołać jego metody tylko tej bibliotece.
- **W testach biblioteki** uprawnienia pochodzą z jej `[resources.test]`, tak jak [w aplikacji](zalozenia.md#zasoby-w-testach-resourcestest).

Wyjątkiem jest [kod w Ruście](#kod-w-ruście), za który nikt nie ręczy.

## Zatwierdzanie

`[libraries]` stoi w `sowa.toml`, czyli pod CODEOWNERS. Nowa albo zmieniona biblioteka jest w `sowa review` na górze listy, przy uprawnieniach:

```
  [1] uprawnienie     slownie    sowa.toml:7       nowa biblioteka ../slownie
```

Biblioteka ma własną specyfikację i zatwierdza się ją osobno: `sowa review --base main` w jej katalogu.

**Ograniczenie:** `sowa review` i `sowa check --ci` w aplikacji nie patrzą na zmiany w plikach biblioteki. Zmiana w `../slownie/src/` nie unieważnia zatwierdzenia aplikacji. Dlatego `src/` i `sowa.toml` biblioteki powinny mieć właściciela w CODEOWNERS, a CI powinno uruchamiać `sowa check --ci` i `sowa test` także w jej katalogu.

## Czego jeszcze nie ma

`sowa check` zgłasza błąd, gdy biblioteka:

- bierze w parametrze uprawnienie inne niż `Http`, `Tcp` i `Clock`,
- używa innej biblioteki.

Biblioteka w Ruście nie ma list, rekordów, `Money` ani błędów z polami, a jej funkcje muszą być w Ruście wszystkie. Nie działa też z `--target wasm`, a `sowa build --native` i `sowa run --native` kompilują wtedy przez rustc.

Biblioteka nie działa z `--bun`, a odnośniki `{slownie.amount}` i `{slownie.Currency}` w dokumentacji nie są rozpoznawane.

## Plan

W tej kolejności. Nic z tej listy jeszcze nie działa.

1. **Pozostałe uprawnienia w parametrach:** `Db` dopiero wtedy, gdy da się je zawęzić do wybranych tabel.
2. **Biblioteki z gita:** `{ git = "...", version = "1.2.0", hash = "..." }`. Źródła trafiają do `libs/` w repozytorium aplikacji, więc budowanie nie potrzebuje sieci, a zmiana w bibliotece jest w diffie.
3. **`sowa update`:** przed zmianą wersji uruchamia publiczne przykłady starej wersji na nowym kodzie i pokazuje różnicę w specyfikacji. Osobna kategoria w `sowa review` pokaże zmiany, które psują aplikację, np. ostrzejszy warunek parametru.
4. **Biblioteki używające bibliotek:** aplikacja wymienia wszystkie, także pośrednie, każdą w jednej wersji.
5. **Listy i rekordy w bibliotekach w Ruście.**

Nie ma w planie publicznego rejestru pakietów. Powody i inne odrzucone warianty są w [przemyslenia.md](przemyslenia.md#biblioteki-2026-12-27).
