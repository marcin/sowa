# Biblioteki

Biblioteka to kod w Sowie, którego używa kilka aplikacji. Ten opis mówi, jak ją zrobić, jak jej użyć i co człowiek przy tym zatwierdza. Biblioteka ma typy i funkcje. Pobiera się ją z gita albo leży w katalogu obok aplikacji. Reszta jest w [planie](#plan).

Przykłady: program [transfer](../examples/transfer/) sprawdza numer rachunku biblioteką [iban](https://github.com/sowalang/iban), a [amount](../examples/amount/) zapisuje kwotę słownie biblioteką [slownie](https://github.com/sowalang/slownie). Program [tasks](../examples/tasks/) łączy się z bazą PostgreSQL przez bibliotekę [postgres](https://github.com/sowalang/postgres). Gdy czegoś nie ma w Sowie, biblioteka może użyć [kodu w Ruście](#kod-w-ruście), ale to jest niebezpieczne.

## Jak użyć

### Z gita

```sh
sowa add https://github.com/sowalang/iban          # najnowsza wersja
sowa add https://github.com/sowalang/iban 0.1.0    # wybrana wersja, także przy zmianie na inną
```

Polecenie dopisuje w `sowa.toml` linię:

```toml
[libraries]
iban = { git = "https://github.com/sowalang/iban", version = "0.1.0", hash = "sha384-d9b53504…" }
```

`version` to tag `v0.1.0` w repozytorium biblioteki, a `hash` pilnuje, że to dokładnie te pliki. `sowa add` i `sowa review` wypisują link do tego kodu na GitHubie: `https://github.com/sowalang/iban/tree/refs/tags/v0.1.0`.

Do commita aplikacji trafia tylko ta linia. Źródła leżą poza gitem, w `.sowa/libs/iban-0.1.0/`. Gdy ich tam nie ma, np. w świeżym klonie, pierwsze `sowa check`, `test`, `run` albo `build` pobiera je po tagu. Dalej sieć nie jest potrzebna, a pliki za każdym razem są porównywane z hashem.

W kodzie używa się funkcji i typów z nazwą biblioteki:

```
match iban.read(text)
  iban.Iban n => terminal.write(iban.grouped(n) + "\n")
  iban.IbanError => terminal.write_error("zły numer rachunku\n")
```

- Plików w `.sowa/libs/` nie zmienia się ręcznie: `sowa check` zgłosi wtedy błąd. Poprawka należy do repozytorium biblioteki i jej nowej wersji. Po usunięciu katalogu źródła pobiorą się od nowa.
- `sowa add` nie nadpisze plików, które ktoś zmienił.
- `sowa add` ostrzega przed wersją wydaną [mniej niż tydzień temu](#świeża-wersja).
- Starszy wpis ma też pole `commit`. Działa dalej, ale pole nic nie znaczy i znika, gdy `sowa add` albo `sowa update` zmieni ten wpis.
- Gdy nazwa biblioteki jest w aplikacji [zajęta](#gdy-nazwa-jest-zajęta), `sowa add` sam nadaje inną.
- Gdy biblioteka [używa innych](#biblioteka-która-używa-innej), `sowa add` dopisuje też te, których aplikacja nie ma.
- Repozytorium prywatne działa, gdy git umie się do niego zalogować. Adres z hasłem albo tokenem to błąd, bo trafiłby do `sowa.toml`.

### Nowsze wersje

```sh
sowa update
```

podnosi każdą bibliotekę z gita do najnowszej wersji, która według numeru jest zgodna z dzisiejszą, czyli ma tę samą pierwszą liczbę. Zmienia tylko wpisy w `sowa.toml` i wypisuje, co zrobiło:

```
shop 0.3.0 → 0.3.2 z https://github.com/firma/shop
  na GitHubie: https://github.com/firma/shop/compare/refs/tags/v0.3.0...refs/tags/v0.3.2
  co się zmieniło: sowa review --base HEAD .sowa/libs/shop-0.3.2
nowsza, ale niezgodna: money 1.0.0 (jest 0.1.2); program może wymagać zmian: sowa add https://github.com/firma/money 1.0.0
czy program działa z nowymi wersjami: sowa test
```

- **Nie uruchamia niczego z bibliotek.** Nową wersję najpierw się czyta: `sowa review` pokazuje, co zmieniło się w znaczeniu, a link prowadzi do różnicy w kodzie. Dopiero potem uruchom `sowa test`.
- **Biblioteki, które się blokują, podnosi razem.** Gdy nowe `money` nie działa z dzisiejszym `shop`, `sowa update` bierze do tej samej zmiany najnowszy zgodny `shop`. Tak samo robi `sowa add`, a w wyniku podaje powód: `także shop 0.3.0 → 0.3.2 z …, bo używa money`.
- **Wersję niezgodną tylko wypisuje,** jeśli program sam woła tę bibliotekę. Zmienia ją wtedy `sowa add` z podanym adresem i numerem. Bibliotekę, której program nie woła, `sowa update` podnosi też do niezgodnej wersji, gdy potrzebuje jej nowa wersja innej, np. nowy `shop`.
- **W 0.x numer nie ostrzega** przed zmianą, która psuje program. Pokaże ją `sowa check`, a stare wersje wracają po cofnięciu zmian w `sowa.toml`.
- **Gdy nowa wersja ma błędy albo nie pasuje do innej biblioteki, także w jej najnowszej zgodnej wersji,** zostaje dotychczasowa, a `sowa update` podaje powód. Pozostałe i tak się zmieniają. Nie pasuje też wtedy, gdy inna biblioteka podaje jej wartość, która nigdy nie spełnia warunku w typie.
- **Gdy nowa wersja używa biblioteki, której aplikacja nie ma,** `sowa update` ją dopisuje, tak jak `sowa add`.
- **Gdy nie da się pobrać listy wersji choć jednej biblioteki,** nie zmienia się nic.
- Jedną bibliotekę zmienia `sowa add ADRES`. Bierze najnowszą wersję, także niezgodną.
- [Gałęzi](#niewydany-kod-z-gałęzi) `sowa update` nie zmienia.
- W bibliotece wpis mówi, jaka wersja wystarcza, więc podnoś go tylko wtedy, gdy potrzebujesz czegoś z nowszej. Aplikacja, która używa twojej biblioteki, musi podnieść tamtą razem z nią.

### Niewydany kod z gałęzi

Gdy poprawka jest już w repozytorium biblioteki, ale jeszcze nie ma jej w żadnym wydaniu, w czasie pracy można brać kod prosto z gałęzi:

```sh
sowa add https://github.com/sowalang/iban --branch main
```

```toml
[libraries]
iban = { git = "https://github.com/sowalang/iban", branch = "main" }
```

Nowy commit w bibliotece nie zmienia tej linii. Żeby go pobrać, uruchom to samo polecenie jeszcze raz. Samo `sowa check` o nowe commity nie pyta, bo pytanie przez sieć trwa dłużej niż całe sprawdzenie.

**Takiego programu nie da się zbudować.** `sowa check`, `test` i `run` działają z ostrzeżeniem:

```
uwaga: sowa.toml:6: [libraries] iban: kod z gałęzi main (commit 2ebddc7), tylko na czas pracy; sowa build wymaga wydanej wersji
```

a `sowa build` i `sowa check --ci` kończą się błędem. Z samej nazwy gałęzi nie wiadomo, który kod trafiłby do programu: jutro z tego samego `sowa.toml` wyszedłby inny. Do najnowszego wydania wraca `sowa add https://github.com/sowalang/iban`.

- Każdy może mieć na dysku inny commit: świeży klon pobiera najnowszy. Który to, mówi ostrzeżenie.
- Źródła leżą w `.sowa/libs/iban-main/`, razem z plikiem `.branch`, w którym są adres, commit i hash. Gdy ktoś zmieni źródła, `sowa check` i `sowa add` zgłoszą błąd i niczego nie nadpiszą.
- Gałąź może wpisać tylko aplikacja. Biblioteka używa [wydanych wersji](#biblioteka-która-używa-innej), bo inaczej jej niewydany kod trafiłby do cudzych programów.
- Gałąź wystarcza każdej bibliotece, która potrzebuje dowolnej wersji. Czy jej kod do nich pasuje, powie sprawdzanie typów.

### Z katalogu obok

Tak używa się bibliotek z tego samego repozytorium. Aplikacja wymienia bibliotekę w `sowa.toml`:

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

fn summary(total: Money(value >= 0 && value <= 999999999), currency: slownie.Currency) -> String
  return "Do zapłaty: " + to_string(total) + " " + symbol(currency) + " (słownie: " + slownie.amount_in(total, currency) + ")"
```

Nie ma `import`. Skąd jest funkcja albo typ, widać w miejscu użycia. `path` liczy się od katalogu z `sowa.toml` aplikacji.

### Gdy nazwa jest zajęta

Aplikacja może mieć katalog `src/sales/` i chcieć użyć biblioteki `sales`. Nadaje jej wtedy w `sowa.toml` inną nazwę, a w `name` podaje prawdziwą:

```toml
[libraries]
sales_lib = { path = "../sales", name = "sales" }
```

`sales.orders.total(x)` to funkcja z katalogu, a `sales_lib.total(x)` z biblioteki. Tak samo rozróżnia się dwie biblioteki o tej samej nazwie. Biblioteka [w Ruście](#kod-w-ruście) nie koliduje z katalogiem, bo stoi za `rust.`. Gdy nazwa jest zajęta, komunikat `sowa check` podaje gotową linię do wpisania.

- **Tylko przy konflikcie.** Gdy nazwa jest wolna, inna to błąd. Dzięki temu biblioteka prawie wszędzie nazywa się tak samo.
- Jedna biblioteka może mieć w aplikacji tylko jedną nazwę.
- `sowa review` pokazuje obie nazwy: `nowa biblioteka ../sales (sales jako sales_lib)`.
- Katalogi wewnątrz biblioteki nie kolidują z katalogami aplikacji.

### Typy

- Nazwę biblioteki pisze się przed typem, rekordem i wariantem: `slownie.Currency`, `slownie.Eur`, `lib.Item(name: "a")`. Działa to w sygnaturach, polach, `match`, `is`, `as` i w przykładach.
- Błąd z biblioteki obsługuje się w `match` (`slownie.UnknownCurrency => …`) albo podaje dalej przez `try`. Funkcja musi go wtedy mieć w wyniku: `-> Order | slownie.CurrencyError`.
- Do własnego typu można wpisać cały typ z biblioteki (`type Problem = slownie.CurrencyError | BadId`), ale nie jego pojedynczy wariant.
- **W `to_string` i w JSON-ie nie ma nazwy biblioteki:** `slownie.Eur` to `"Eur"`. Dlatego w jednym polu nie mogą spotkać się `Eur` z aplikacji i `slownie.Eur`: z JSON-a nie dałoby się odczytać, który to. Komunikaty testów podają pełną nazwę.

### Biblioteka, która używa innej

Biblioteka wpisuje inną bibliotekę w swoim `[libraries]`, tak samo jak aplikacja, i robi to tym samym `sowa add`. Przykład: `shop` liczy ceny biblioteką `money`. Po `sowa add https://github.com/firma/shop` aplikacja ma w `sowa.toml` obie:

```
shop 0.3.0 z https://github.com/firma/shop
…
także money 0.1.2 z https://github.com/firma/money, bo używa jej shop
```

- **Aplikacja wymienia wszystkie biblioteki, także te, których sama nie woła.** Każda ma w `sowa.toml` swoją linię z wersją i hashem, więc nic nie dochodzi po cichu. Gdy którejś brakuje, `sowa check` zgłasza błąd i podaje, co dopisać.
- **Każda biblioteka jest w jednej wersji, a wybiera ją aplikacja.** Wpis w `shop` mówi, jakiej wersji `money` potrzebuje co najmniej. Pasuje ta sama albo nowsza z tą samą pierwszą liczbą: do 0.1.2 pasuje 0.1.5 i 0.2.0, a nie 1.0.0. Czy `shop` naprawdę działa z nowszą, mówi `sowa check`, bo sprawdza typy obu razem. Za starą podnosi `sowa add`, a wszystkie naraz [`sowa update`](#nowsze-wersje). Oba podnoszą też biblioteki, które z nową wersją przestałyby działać.
- **Gdy dwie biblioteki potrzebują wersji, które do siebie nie pasują,** `sowa check` i `sowa add` podają obie:

  ```
  błąd: sowa.toml:7: [libraries] money: shop używa money 0.3.1, a store używa 1.0.0, i te wersje do siebie nie pasują; aplikacja ma jedną wersję biblioteki, więc zmień wersję shop albo store
  ```

- **Typ jest wszędzie ten sam.** `money.Price` z wyniku funkcji `shop` można od razu podać funkcji z `money`, a błąd `money.Empty` obsłużyć w `match`. Żeby użyć w kodzie nazwy `money`, aplikacja nie dopisuje niczego więcej.
- **Nazwa należy do projektu.** Aplikacja, w której `money` jest [zajęte](#gdy-nazwa-jest-zajęta), może mieć `money_lib`, a w kodzie `shop` zostaje `money`.
- **Uprawnienie przechodzi przez parametry:** aplikacja daje je `shop`, a `shop` podaje je dalej. Zasób z `only` musi wymienić obie biblioteki.

Błędem jest też:

- biblioteka, która używa samej siebie, także przez inną (`shop → money → shop`),
- biblioteka z gita, która używa biblioteki z katalogu obok: ten katalog jest tylko u jej autora,
- biblioteka [w Ruście](#kod-w-ruście), która używa innej.

`sowa check` i `sowa test` w `.sowa/libs/shop-0.3.0/` biorą inne biblioteki w wersjach z aplikacji, czyli sprawdzają to, co naprawdę działa razem.

## Jak zrobić

Biblioteka to zwykły projekt Sowy bez funkcji `main` i bez `[resources]` (może mieć `[resources.test]`):

```
slownie/
  sowa.toml               # [project] name = "slownie"
  src/slownie.sowa        # publiczne typy i funkcje: sygnatury, desc, example
  impl/slownie.impl.sowa  # ciała, funkcje pomocnicze i wewnętrzne typy
```

- **Publiczny jest jeden plik: `src/<nazwa>.sowa`.** Kto chce wiedzieć, co biblioteka umie, czyta tylko jego. Funkcje i typy z innych plików w `src/`, także z [katalogów](design.md#katalogi-w-src), i z `impl/` są wewnętrzne i aplikacja ich nie użyje.
- **Duża biblioteka też może mieć katalogi.** Typ z katalogu dostaje w publicznym pliku [krótką nazwę](design.md#krótka-nazwa-typu), jedną linią na typ:

  ```
  // src/soweb.sowa
  type Form = forms.input.Form
  type Line = forms.input.Line     // wariant też potrzebuje swojej linii

  fn read_form(form: Form, body: String) -> …
  ```

  Aplikacja widzi `soweb.Form` i `soweb.Line`, a katalogów nie widzi, także w komunikatach. Przeniesienie typu do innego pliku nie jest więc zmianą dla aplikacji. Gdy publiczna funkcja albo pole używa typu bez takiej linii, `sowa check` podaje gotową linię do wklejenia. Publiczne funkcje zostają w `src/<nazwa>.sowa`, a ich kod w `impl/` może wołać funkcje z katalogów.
- **Nazwa** z `[project]` musi być taka sama jak w `[libraries]` aplikacji, chyba że [jest tam zajęta](#gdy-nazwa-jest-zajęta). Składa się z małych liter a-z, cyfr i `_`, bo stoi w kodzie przed kropką.
- **`sowa check` i `sowa test`** działają w katalogu biblioteki jak w każdym projekcie. `sowa run` i `sowa build` kończą się błędem, bo nie ma programu do uruchomienia.

### Jak wydać

1. Biblioteka ma własne repozytorium, a `sowa.toml` leży w jego głównym katalogu. Repozytorium nazywa się tak jak biblioteka, bez `lib-` i `sowa-`: `sowalang/iban`, a w kodzie `iban.read(…)`. Przedrostek `so` ma tylko biblioteka, która jest osobnym produktem i można ją opisać niezależnie, np. framework do stron WWW (`soweb`) albo system operacyjny (`soos`), a `postgres` czy `crypto` już nie. Nazwa jest po angielsku, gdy rzecz jest znana wszędzie (`iban`, `gzip`), a lokalna, gdy istnieje tylko w jednym kraju albo języku (`slownie`).
2. Klient usługi nazywa się tak jak usługa, pełną nazwą: `postgres`, `redis`, `s3`. Nie skraca się jej (`pg`) ani nie dopisuje `client`. Dopisek ma biblioteka, która sama jest serwerem: `postgres_server`. Opis klienta zaczyna się od słowa „Klient”, np. „Klient bazy PostgreSQL”.
3. Zmiana wchodzi przez PR z wynikiem `sowa check`, `sowa test` i `sowa review --base main` w opisie ([jak go napisać](pull-requests.md)). README biblioteki [linkuje do tych zasad](pull-requests.md#link-w-każdej-bibliotece), bo agent, który w niej pracuje, nie widzi repozytorium Sowy.
4. Wersja to tag, np. `v0.0.1`, zawsze trzy liczby. Nowa biblioteka [zaczyna od 0.0.1](#od-001-do-100), a następny numer podaje `sowa review` ([niżej](#numer-wersji)). Tag dostaje commit na `main`, już po scaleniu PR. Tagu z gałęzi, którą GitHub scalił jednym nowym commitem, następne liczenie nie zobaczy.
5. Wydanej wersji się nie zmienia, poprawka to nowa wersja. Na GitHubie pilnują tego [niezmienne wydania](https://docs.github.com/en/code-security/concepts/supply-chain-security/immutable-releases): tagu takiego wydania nie da się przesunąć. Włącza się je w ustawieniach repozytorium przed pierwszym wydaniem.

### Od 0.0.1 do 1.0.0

- **Nowa biblioteka zaczyna od 0.0.1.** Wersja 0.x jest próbna: funkcje i typy mogą się jeszcze zmienić. README mówi o tym na początku.
- **Każde wydanie zwiększa numer o 0.0.1:** po 0.0.1 jest 0.0.2, a po 0.0.9 jest 0.1.0. Tak samo po poprawce i po nowej funkcji, także od 1.0.0. Środkowa liczba nic więc nie znaczy, po prostu rośnie co dziesiąte wydanie.
- **Pierwsza liczba nie rośnie sama.** Po 0.9.9 jest 0.10.0, a po 1.9.9 jest 1.10.0.
- **Zmiany, która może zepsuć aplikacje, AI samo nie wydaje.** Mówi o niej `sowa review`. AI najpierw próbuje zrobić to samo bez psucia, np. dodaje nową funkcję obok starej. Gdy się nie da, opisuje zmianę w PR i czeka na decyzję, bo w 0.x numer nie ostrzeże aplikacji i `sowa update` je do takiej wersji podniesie. Gdy człowiek się zgodzi, opis wydania mówi, co trzeba zmienić w programie.
- **O 1.0.0 decyduje człowiek.** Agent wydaje 1.0.0 tylko na jego wyraźną prośbę. Tak samo 2.0.0 i każdą następną zmianę pierwszej liczby. Gdy uważa, że już czas, pisze to w opisie PR. Same przechodzące testy nie wystarczą, bo 1.0.0 znaczy, że biblioteka sprawdziła się w prawdziwych programach, a jej funkcje się nie zmienią.
- **Od 1.0.0** zmiana, która może zepsuć aplikacje, wymaga nowej pierwszej liczby, np. 2.0.0 po 1.0.1.

Za wysokiego numeru nie da się cofnąć bez śladu. `sowa add` bierze najwyższą wersję, więc wydanie trzeba by usunąć, a GitHub nie pozwala użyć drugi raz numeru usuniętego niezmiennego wydania.

### Numer wersji

Numeru nie trzeba zgadywać. W repozytorium biblioteki `sowa review` mówi na końcu, jaki ma być następny:

```
$ sowa review --base main
Specyfikacja (src/, docs/, tests/, sowa.toml): 2 zmiany

  [1] psuje aplikacje  read     src/iban.sowa:8    parametr text: String  →  String(len(value) <= 50)
                                                   ostrzejszy warunek
  [2] zwykłe           country  src/iban.sowa:18   nowa funkcja
…
Wersja: 2.0.0 (ostatnia to 1.0.1), bo może zepsuć aplikacje: read
  o tym wydaniu decyduje człowiek: AI samo nie wydaje zmiany, która może zepsuć aplikacje
```

| Po 0.0.1 | Po 1.0.1 | Kiedy | Przykłady |
|---|---|---|---|
| 0.0.2, za zgodą człowieka | 2.0.0 | aplikacja może się nie skompilować albo dostać coś, czego dotąd nie było | usunięta funkcja, typ, wariant albo pole; nowy, usunięty albo przestawiony parametr; ostrzejszy warunek parametru; luźniejszy warunek wyniku; nowy błąd w wyniku; nowe pole rekordu; zapisane [dane w bazie](approval.md#dane-w-bazie), które nie pasują do nowego typu i których nic nie zamienia; zmieniony `example` albo [taki, który już nie przechodzi](#przykłady-ze-starej-wersji); inna nazwa biblioteki; niezgodna wersja [biblioteki, której używa](#biblioteka-która-używa-innej) |
| 0.0.2 | 1.0.2 | biblioteka daje więcej, a stare użycia działają | nowa funkcja albo typ, luźniejszy warunek parametru, ostrzejszy warunek wyniku |
| 0.0.2 | 1.0.2 | obietnica jest ta sama | poprawka w `impl/`, opis, nowy przykład, nowe testy |

- **Liczy się tylko to, co widzi aplikacja**, czyli `src/<nazwa>.sowa`. Zmiana w innych plikach `src/`, w `impl/` i w `tests/` nie psuje aplikacji. Wyjątkiem są dane, które biblioteka zapisała w bazie aplikacji: liczą się także wtedy, gdy ich typ jest w `impl/`.
- **Przy typie ważne jest, gdzie stoi.** Ostrzejszy warunek psuje aplikację, gdy podaje ona ten typ w parametrze, a luźniejszy, gdy dostaje go w wyniku. Typu, którego nie ma w żadnej funkcji, aplikacja może używać na oba sposoby, więc psuje ją każda z tych zmian.
- **Numer liczy się od ostatniego wydania**, a nie od gałęzi z `--base`. Wychodzi dobry także wtedy, gdy na `main` są już zmiany, których nikt nie wydał. Przed samym wydaniem uruchom `sowa review --base v1.0.1` na `main`.
- **Gdy Sowa nie umie porównać dwóch warunków**, liczy to jako zmianę, która psuje aplikacje.
- **Raport tylko podaje numer.** Nową pierwszą liczbę wydaje się dopiero [na prośbę człowieka](#od-001-do-100), a 1.0.0 po 0.x raport nigdy nie proponuje.
- **Ta sama obietnica nie znaczy, że wyniki są te same.** Poprawka błędu też zmienia wynik i pokazuje to część „Wyniki”. Jeśli aplikacje mogły na starym wyniku polegać, napisz to w opisie wydania.
- W CI `actions/checkout` domyślnie nie pobiera tagów. Bez `fetch-depth: 0` raport nie ma linii z wersją.

Te same zmiany mają w raporcie kategorię „psuje aplikacje”. Widać ją też po `sowa add`, gdy aplikacja sprawdza nową wersję przez `sowa review --base HEAD .sowa/libs/iban-0.2.0`.

### Przykłady ze starej wersji

Przykład w `src/<nazwa>.sowa` to obietnica: aplikacja mogła na nim polegać. Dlatego `sowa review` w bibliotece uruchamia przykłady z poprzedniej wersji na nowym kodzie i pokazuje te, które nie przechodzą:

```
  [1] psuje aplikacje  grouped  src/iban.sowa:16   już nie przechodzi: example grouped("PL61109010140000071219812874") == "PL61 1090 1014 0000 0712 1981 2874"
                                                   lewa strona:  "PL611 09010 14000 00712 19812 874"
                                                   prawa strona: "PL61 1090 1014 0000 0712 1981 2874"
```

- **Przykład zmieniony albo usunięty razem z kodem** też się liczy. Raport pokazuje go jako „usunięty test”, a pod nim pisze, że nowa wersja go nie spełnia. Gdy tej uwagi nie ma, nowa wersja nadal go spełnia albo nie dało się tego sprawdzić.
- **Przykład przeniesiony do `tests/`** nadal jest obietnicą.
- **Przykład, który nie skończy się w 5 sekund**, nie przechodzi.
- Raport pomija przykład, który nie pasuje do nowych typów albo parametrów, bo te zmiany są już na liście. Pomija też biblioteki z [kodem w Ruście](#kod-w-ruście).

## Skąd pewność, że nikt nie podmienił biblioteki

Hash w `sowa.toml` to SHA-384 z nazw i treści wszystkich plików biblioteki. Nie ma w nim tylko plików i katalogów o nazwach od kropki, a `sowa check` nie pozwala bibliotece czytać kodu spoza policzonych plików.

| Co się stało | Co to pokaże |
|---|---|
| ktoś zmienił plik w `.sowa/libs/` | `sowa check`, `test`, `run` i `build`: hash się nie zgadza |
| ktoś zmienił pliki w `.sowa/libs/` i wpisał w `sowa.toml` ich hash | `sowa check --ci` pobiera wersję jeszcze raz po tagu i porównuje hash, a `sowa review` pisze „ale z inną treścią niż dotąd” |
| autor albo włamywacz przesunął tag | świeży klon i `sowa check --ci`: pod tagiem są inne pliki, niż mówi hash. Kto ma już źródła w `.sowa/libs/`, pracuje dalej na starych |
| ktoś wpisał [gałąź](#niewydany-kod-z-gałęzi) zamiast wersji | `sowa build` i `sowa check --ci` kończą się błędem, a `sowa review` pisze „niewydany kod” |
| ktoś podmienił dane po drodze | połączenie jest tylko przez `https://`, a od drugiego pobrania pilnuje też hash |
| biblioteka chce coś uruchomić przy instalacji | nie może: `sowa add` i `sowa update` tylko zapisują pliki, nie ma skryptów instalacyjnych |
| biblioteka chce wysłać dane albo czytać pliki | nie ma do tego [uprawnień](#uprawnienia). Łączy się tylko tam, dokąd prowadzi zasób, który dała jej aplikacja |

**Hash mówi, że to te same pliki, a nie, że są dobre.** Nie ochroni przed złym kodem, który był w bibliotece już przy pierwszym `sowa add` albo przyszedł z nową wersją. Dlatego nową wersję się czyta: `sowa review --base HEAD .sowa/libs/iban-0.2.0` pokazuje, co zmieniło się w znaczeniu, np. luźniejszy warunek, nową funkcję albo inny wynik dla tych samych danych. Zły kod w bibliotece w Sowie może podać zły wynik, liczyć bez końca albo przerwać program. Wysłać coś może tylko przez zasób od aplikacji i tylko pod adres z jej `sowa.toml`.

### Świeża wersja

Gdy ktoś przejmie konto autora i wyda złą wersję, zwykle szybko wychodzi to na jaw. W [zestawieniu dziesięciu ataków](https://nesbitt.io/2026/03/04/package-managers-need-to-cool-down.html) osiem wykryto przed upływem tygodnia. Dlatego `sowa add` i `sowa update` ostrzegają przed wersją młodszą niż 7 dni:

```
uwaga: wydane niedawno: iban 0.1.1 (2 dni temu); złośliwą wersję wykrywa się zwykle w ciągu tygodnia, więc jeśli możesz, poczekaj
```

To ostrzeżenie, a nie blokada, bo świeża wersja może być pilną poprawką. Obejmuje też biblioteki, które te polecenia dopisują przy okazji. Liczy się późniejsza z dwóch dat: commita i tagu z opisem. Obie ustawia autor, więc kto przejął jego konto, może je cofnąć. Brak ostrzeżenia nie znaczy, że wersja jest sprawdzona.

### Hash bez Sowy

Hash da się sprawdzić bez Sowy, w katalogu biblioteki bez plików od kropki:

```sh
find . -type f | sed 's|^\./||' | LC_ALL=C sort | xargs shasum -a 384 | shasum -a 384
```

Nazwa algorytmu stoi w hashu (`sha384-…`), więc kiedyś da się go wymienić. Dlaczego SHA-384, a nie sam commit z gita ani podpis, mówi [rationale.md](rationale.md#biblioteki-z-gita-2027-01-01).

## Gdzie jest skompilowana biblioteka

Nigdzie na stałe. W repozytorium i w wydaniu są tylko źródła, bo tylko je da się przeczytać i porównać z hashem. Kompilator kompiluje bibliotekę razem z aplikacją, a wynik leży w `.sowa/` aplikacji, poza gitem. Ten katalog można zawsze usunąć.

Gotowej wersji trzeba by ufać, że powstała z tych źródeł, i mieć osobną dla każdego systemu i każdej wersji kompilatora. Zysk byłby mały: `sowa check` programu `transfer` razem z biblioteką `iban` trwa mniej niż 0,01 s. Inaczej jest przy [kodzie w Ruście](#kod-w-ruście), który kompiluje się długo. Jego wynik zostaje w `.sowa/rust/`, też tylko na tym komputerze.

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

W kodzie przed nazwą takiej biblioteki stoi `rust.`: `rust.gzip.pack(data)`. Widać więc od razu, które wywołanie prowadzi do kodu niesprawdzonego przez kompilator. Przykład: biblioteka [gzip](../examples/gzip/) i program [pack](../examples/pack/).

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
      bezpieczniej napisać ją w Sowie: zamiast rust/ zrób impl/gzip.impl.sowa, a src/gzip.sowa zostaje bez zmian (docs/libraries.md)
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

Błąd to nazwa wariantu bez pól: `Err("TooBig")`. Zwykły typ z warunkiem, np. `Int(value >= 0)`, to nadal `i64`.

- Warunki z typów obowiązują: parametry i wynik są sprawdzane przy każdym wywołaniu. Przykłady, `property` i warunki wyniku `sowa test` sprawdza tak jak w Sowie.
- Funkcja o innych typach niż w specyfikacji to błąd kompilacji, a komunikat podaje, jak ma wyglądać.
- Panika w Ruście kończy program z komunikatem i linią z `rust/`.
- **Funkcja ma być czysta:** dla tych samych danych ma dawać ten sam wynik. Kompilator tego nie sprawdzi, a korzysta z tego przy testach.

### Czego potrzebuje

Na komputerze musi być Rust (`cargo` i `rustc`, albo ścieżka do cargo w `SOWA_CARGO`). Za pierwszym razem cargo pobiera pakiety z crates.io w wersjach z `Cargo.lock`. Wynik zostaje w `.sowa/rust/`, więc następne uruchomienie nie czeka.

## Co sprawdza kompilator

- `sowa check`, `test`, `run` i `build` w aplikacji najpierw sprawdzają każdą bibliotekę. Błąd w niej ma ścieżkę od aplikacji: `../slownie/impl/slownie.impl.sowa:12`.
- Warunki w sygnaturze biblioteki obowiązują na granicy: `slownie.amount(-1)` przerywa program tak samo jak własna funkcja.
- Tak samo warunki w typach: pole typu `Int(value >= 0)` w rekordzie biblioteki obowiązuje też, gdy rekord tworzy aplikacja.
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
- **W testach biblioteki** uprawnienia pochodzą z jej `[resources.test]`, tak jak [w aplikacji](design.md#zasoby-w-testach-resourcestest). Jej atrapa stoi w jej [`tests/`](design.md#funkcje-tylko-do-testów) i aplikacja jej nie widzi.

Wyjątkiem jest [kod w Ruście](#kod-w-ruście), za który nikt nie ręczy.

## Zatwierdzanie

`[libraries]` stoi w `sowa.toml`, czyli pod CODEOWNERS. Nowa albo zmieniona biblioteka jest w `sowa review` na górze listy, przy uprawnieniach:

```
  [1] uprawnienie     slownie    sowa.toml:7       nowa biblioteka ../slownie
```

Gdy biblioteka doszła tylko dlatego, że używa jej inna, raport mówi która: `nowa biblioteka https://github.com/firma/money 0.1.2, używa jej shop`.

Przy bibliotece z gita widać adres i wersję, a pod spodem polecenie, które pokazuje różnicę w niej samej, i link do tej różnicy na GitHubie:

```
zmieniona biblioteka: https://github.com/sowalang/iban 0.1.0  →  https://github.com/sowalang/iban 0.2.0
    co się w niej zmieniło: sowa review --base REF .sowa/libs/iban-0.2.0
    https://github.com/sowalang/iban/compare/refs/tags/v0.1.0...refs/tags/v0.2.0
```

Każda zmiana w jej plikach zmienia hash w `sowa.toml`, więc unieważnia zatwierdzenie aplikacji. `sowa check --ci` potrzebuje sieci, bo pobiera biblioteki z gita jeszcze raz.

Biblioteka z katalogu obok ma własną specyfikację i zatwierdza się ją osobno: `sowa review --base main` w jej katalogu.

**Ograniczenie bibliotek z katalogu obok:** `sowa review` i `sowa check --ci` w aplikacji nie patrzą na zmiany w plikach biblioteki. Zmiana w `../slownie/src/` nie unieważnia zatwierdzenia aplikacji. Dlatego `src/` i `sowa.toml` biblioteki powinny mieć właściciela w CODEOWNERS, a CI powinno uruchamiać `sowa check --ci` i `sowa test` także w jej katalogu.

## Czego jeszcze nie ma

`sowa check` zgłasza błąd, gdy biblioteka bierze w parametrze uprawnienie inne niż `Http`, `Tcp` i `Clock`.

Biblioteka w Ruście nie może być z gita: jej `Cargo.toml` pobiera dalsze pakiety, a tych `sowa review` nie pokaże. Nie ma też list, rekordów, `Money` ani błędów z polami, a jej funkcje muszą być w Ruście wszystkie. Nie działa też z `--target wasm` i `--target js`, a `sowa build --native` i `sowa run --native` kompilują wtedy przez rustc.

Odnośniki `{slownie.amount}` i `{slownie.Currency}` w dokumentacji nie są rozpoznawane.

## Plan

W tej kolejności. Nic z tej listy jeszcze nie działa.

1. **Pozostałe uprawnienia w parametrach:** `Db` dopiero wtedy, gdy da się je zawęzić do wybranych tabel.
2. **Podpis autora biblioteki** algorytmem ML-DSA, gdy będą go powszechnie znały `ssh-keygen` i GitHub.
3. **Strona z listą bibliotek:** wyszukiwanie i specyfikacje. Nie rozdaje nazw i nie trzyma plików.
4. **Listy i rekordy w bibliotekach w Ruście,** a potem takie biblioteki z gita, zatwierdzane osobno.

Nie ma w planie publicznego rejestru pakietów. Powody i inne odrzucone warianty są w rationale.md: [biblioteki](rationale.md#biblioteki-2026-12-27) i [biblioteki z gita](rationale.md#biblioteki-z-gita-2027-01-01).
