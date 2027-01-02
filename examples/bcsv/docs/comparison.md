# Porównanie z Bloodem

`bcsv` to jeden z programów w repozytorium języka [Blood](https://github.com/anomalyco/blood). Porównanie dotyczy wersji Blood 0.0.26, commit `5e39bf1`, i pięciu poleceń: `count`, `headers`, `select`, `filter` i `stats`.

W skrócie:

- **Wynik jest ten sam** w 62 500 losowych wywołań, razem z komunikatami błędów i kodem wyjścia. Różnice zostały przy skrajnych liczbach w `stats` i w opcjach, których kopia nie ma.
- **Kopia ma 1111 linii**: 225 w `src/` do przeczytania i 886 w `impl/`.
- **Na pliku 40 KB oba programy działają ok. 2 ms.** Tyle samo trwa `headers` na każdym pliku, bo oba czytają tylko jego początek.
- **Na pliku 560 MB bez cudzysłowów szybsza jest Sowa** w `select`, `stats` i obu `filter`, 1,1–2,3 raza. `count` i `headers` trwają tyle samo. Dotyczy to `sowa build` (przez Rust, domyślnie). Na pliku 56 MB Sowa wygrywa oba `filter` i `select`, a `count` i `stats` są o 2 ms wolniejsze.
- **Z cudzysłowami na pliku 532 MB Sowa wygrywa `select`, `stats` i oba `filter`**, 1,1–1,7 raza, a Blood `count`, 1,5 raza. Na pliku 67 MB Sowa wygrywa oba `filter`, Blood jest o 7–9% szybszy w `select` i `stats`, a w `count` 2 razy.
- **Sowa płaci za to procesorem.** Dzieli pracę między rdzenie i razem zużywa ich 3–6 razy więcej niż oryginał, a przy cudzysłowach 8–14 razy. Na jednym rdzeniu Blood jest szybszy wszędzie: 2–4 razy, a przy cudzysłowach 6–10 razy.
- **Pamięć nie rośnie z plikiem.** `count` potrzebuje ok. 10 MB, a `stats` 27–56 MB, także na pliku 560 MB. `select` i `filter` potrzebują 27–77 MB, bo wypisują wynik po każdym kawałku. Oryginałowi wystarczają 3 MB.
- **`sowa build --native` buduje w 0,01 s zamiast 0,7 s, ale program jest dużo wolniejszy**: 3–10 razy, a przy cudzysłowach 8–20 razy, bo używa jednego rdzenia.

## Zgodność bajt w bajt

Porównano stdout, stderr i kod wyjścia programu po `sowa build` z oryginałem. Gdy wywołanie kończy się błędem, w pierwszym wierszu tabeli bez stdout, bo każdy program mógł już wypisać inną część wyniku.

| Wejście | Różnice |
|---|---|
| 62 500 losowych wywołań (3000 po ostatniej zmianie), co trzecie na pliku z tysiącami wierszy, każde także z plikiem czytanym po jednej linii i po `--native` | 0 |
| 40 wywołań na pięciu plikach od 0,6 do 1,5 mln wierszy, w tym dwóch ze złym UTF-8 | 4, wszystkie przy złym UTF-8 |
| 40 000 losowych wywołań na małych plikach, z trudnymi argumentami, zanim kopia zaczęła czytać kawałkami | 0 |
| 9000 losowych wywołań `stats` i `filter` na trudnych liczbach | 232, opisane niżej |

W losowych plikach są cudzysłowy, także źle postawione i niezamknięte, separatory i końce linii w komórkach, `\r\n`, samo `\r`, puste i brakujące komórki, BOM, polskie litery, emoji i pliki bez końcowego `\n`. W trudnych argumentach są nieistniejące kolumny i pliki, złe opcje i zły operator. Ok. 19 500 z 40 000 wywołań kończy się kodem 0, a reszta błędem. Tekst `--help` nie był porównywany, bo kopia ma własny.

## Co działa inaczej

Liczby:

- W 218 z 9000 wywołań wynik `stats` to ta sama liczba zapisana inaczej. Od ok. 10¹⁵ ostatnia cyfra bywa inna (`999999999999997.3` zamiast `999999999999997.2`, obie dają ten sam `Float`), a `-0.0` kopia wypisuje jako `0.0`.
- W 14 z 9000 kopia przerywa `stats` z `liczba poza zakresem` i kodem 1. Zdarza się to przy liczbach takich jak `1e300`, bo ich kwadrat nie mieści się we `Float`, a Sowa nie ma nieskończoności. Oryginał liczy dalej.
- W `filter` liczby całkowite od 2⁶⁴ oryginał porównuje w przybliżeniu, a kopia dokładnie. W losowych wywołaniach takich nie było.

Pliki i opcje:

- Plik musi być w UTF-8. Oryginał przyjmuje dowolne bajty, a kopia kończy się błędem `not UTF-8 text`. Wyjątkiem jest `headers`, które nie czyta dużego pliku do końca, więc błędu dalej w pliku nie zauważy.
- Plik spoza bieżącego katalogu i katalog zamiast pliku dają `cannot read this file`, bo {FileError} nie mówi dlaczego.
- Przy niezamkniętym cudzysłowie oba programy mogą wypisać początek wyniku, ale niekoniecznie tyle samo, bo mają inne kawałki. Na małym pliku oryginał nie wypisuje nic, a kopia wypisuje wiersze sprzed błędu.
- Nie ma podpowiedzi `tip: a similar argument exists` przy literówce w opcji.
- Nie ma poleceń `index`, `slice`, `to-tsv`, `to-json` i `dump` ani opcji `--strict`, `--comment`, `--max-field-bytes`, `--jobs`, `--bom`, `--keep-bom`, `--help-all` i `-o`.
- Nie ma limitów oryginału: 16 MiB na komórkę i 65 536 komórek w wierszu.

## Liczba linii

| | Sowa | Blood |
|---|---|---|
| do przeczytania przez człowieka | 225 (`src/`) | – |
| kod | 886 (`impl/`) | – |
| razem, bez pustych linii i komentarzy | 940 | 7934 |

To nie jest porównanie języków. W 7934 liniach Blooda są też funkcje, których kopia nie ma, wątki i ręcznie pisany SIMD. Pominięte są tylko testy oraz pliki `index.blood` i `json.blood`.

## Szybkość programu

Apple M3 Ultra (28 rdzeni), 2026-12-31, mediana z 15 pomiarów na przemian (`--native` osobno, z 3). Oryginał zbudowany przez `blood build --release`, jeden wątek (tak działa domyślnie). Oba pliki mają 1,5 mln wierszy i 4 kolumny. Wynik wszystkich trzech programów jest identyczny.

Plik bez cudzysłowów, 56 MB:

| Polecenie | `sowa build` (Rust, domyślnie) | `sowa build --native` | Blood |
|---|---|---|---|
| `count` | 9 ms | 28 ms | **7,4 ms** |
| `headers` | 2,0 ms | 2,2 ms | 1,9 ms |
| `select 3,1` | **22,7 ms** | 140 ms | 24,6 ms |
| `filter amount > 500` | **23 ms** | 216 ms | 34 ms |
| `filter city == Kraków` | **18 ms** | 95 ms | 23 ms |
| `stats amount` | 26 ms | 133 ms | **24 ms** |
| pamięć (w `headers` 3 MB) | 9–48 MB | 24–36 MB | **3 MB** |

Plik z dwiema kolumnami w cudzysłowach, 67 MB:

| Polecenie | `sowa build` (Rust, domyślnie) | `sowa build --native` | Blood |
|---|---|---|---|
| `count` | 20 ms | 154 ms | **10 ms** |
| `headers` | 1,9 ms | 2,3 ms | 1,8 ms |
| `select 3,1` | 44 ms | 657 ms | **41 ms** |
| `filter amount > 500` | **46 ms** | 927 ms | 69 ms |
| `filter city == Kraków` | **34 ms** | 549 ms | 38 ms |
| `stats amount` | 36 ms | 436 ms | **33 ms** |
| pamięć (w `headers` 3 MB) | 11–53 MB | 20–29 MB | **3 MB** |

Większe pliki, po `sowa build` (mediana z 5): 560 MB i 15 mln wierszy bez cudzysłowów, 532 MB i 12 mln wierszy z cudzysłowami:

| Polecenie | Sowa, bez cudzysłowów | Blood, bez cudzysłowów | Sowa, z cudzysłowami | Blood, z cudzysłowami |
|---|---|---|---|---|
| `count` | 62 ms | 62 ms | 108 ms | **72 ms** |
| `headers` | 2,0 ms | 1,9 ms | 2,0 ms | 1,8 ms |
| `select 3,1` | **151 ms** | 234 ms | **296 ms** | 313 ms |
| `filter amount > 500` | **145 ms** | 328 ms | **312 ms** | 534 ms |
| `filter city == Kraków` | **119 ms** | 216 ms | **221 ms** | 287 ms |
| `stats amount` | **197 ms** | 224 ms | **236 ms** | 255 ms |
| pamięć przy `count` i `stats` | 9–56 MB | **3 MB** | 11–51 MB | **3 MB** |
| pamięć przy `select` i `filter` | 53–77 MB | **3 MB** | 54–63 MB | **3 MB** |

Tyle samo pracy na jednym rdzeniu (`SOWA_THREADS=1`) i łączny czas procesora wszystkich rdzeni, pliki 56 i 67 MB:

| Polecenie | Sowa, jeden rdzeń | procesor: Sowa, wiele rdzeni | procesor: Blood |
|---|---|---|---|
| `count`, bez cudzysłowów | 15 ms | 22 ms | **7 ms** |
| `select 3,1`, bez cudzysłowów | 101 ms | 138 ms | **24 ms** |
| `filter amount > 500`, bez cudzysłowów | 93 ms | 130 ms | **33 ms** |
| `stats amount`, bez cudzysłowów | 62 ms | 82 ms | **23 ms** |
| `count`, z cudzysłowami | 96 ms | 121 ms | **9 ms** |
| `filter amount > 500`, z cudzysłowami | 465 ms | 584 ms | **67 ms** |
| `stats amount`, z cudzysłowami | 200 ms | 256 ms | **32 ms** |

Program po `sowa build` ma 1017 KB, po `sowa build --native` 1298 KB, a oryginał 1695 KB, ale oryginał umie więcej. Z tego samego powodu nie ma tu porównania czasów budowania z Bloodem. Sama Sowa sprawdza ten projekt i uruchamia jego testy w ok. 0,01 s. Od zera `sowa build` trwa 0,7 s, a `sowa build --native` 0,01 s.

## Skąd wynik

- **Oba programy czytają plik kawałkami.** Kopia robi to przez `files.chunks()` i `terminal.chunks()`, po kilka MB naraz. Wcześniej wczytywała cały plik: `headers` na 560 MB trwało 67 ms i zajmowało 683 MB. Kawałek zamieniony na tekst nie jest kopiowany.
- **Oba wypisują wynik od razu.** Pierwszy wiersz z `select 1` na 560 MB jest po 2,4 ms. Gdy kopia zbierała cały wynik w pamięci, był po 141 ms, a program zajmował do 344 MB.
- **Oryginał szuka znaków blokami (SIMD) i nie tworzy listy wierszy.** Kopia dzieli kawałek funkcją `split`, więc każda linia trafia najpierw na listę.
- **Kopia używa wielu rdzeni.** Kompilator [sam dzieli pętle](../../../docs/compilation.md#pętle-na-wielu-rdzeniach), bo funkcje w `impl/`, które liczą, nie mają uprawnień. W kodzie przykładu nic o tym nie ma. Na mniejszym komputerze przewaga maleje. Na pliku 56 MB bez cudzysłowów `select`, oba `filter` i `stats` trwają przy 8 wątkach 25, 24, 16 i 25 ms, a przy 4 wątkach 37, 36, 20 i 30 ms, czyli poza `filter city` dłużej niż w oryginale. Z cudzysłowami Blood wygrywa już przy 8 wątkach: `filter amount` trwa w Sowie 79 ms na 67 MB i 593 ms na 532 MB, a `stats` na 532 MB 334 ms.
- **Oryginał też umie użyć wielu rdzeni, ale trzeba o to poprosić.** Opcja `--jobs` działa w `count`, `stats` i `index`, a tabele wyżej są bez niej. Z `--jobs 4` oryginał jest 2–5 razy szybszy od Sowy na wszystkich rdzeniach (2 stycznia 2027, Blood 0.0.30):

  | Polecenie | Plik | Sowa | Blood, `--jobs 4` |
  |---|---|---|---|
  | `count` | 56 MB | 7,6 ms | **3,4 ms** |
  | `count` | 560 MB | 51 ms | **18 ms** |
  | `count` | 532 MB, z cudzysłowami | 105 ms | **22 ms** |
  | `stats` | 56 MB | 21 ms | **6,9 ms** |
  | `stats` | 560 MB | 160 ms | **52 ms** |
  | `stats` | 532 MB, z cudzysłowami | 247 ms | **69 ms** |

- **Cudzysłowy kosztują najwięcej.** Wiersz z cudzysłowem kopia przegląda dwa razy: raz, żeby sprawdzić, czy się kończy, a drugi raz w poleceniu, które potrzebuje komórek. Pierwsze przejście dzieli linię tylko po cudzysłowach i nie robi listy komórek. `count` nie robi drugiego, więc zyskał najwięcej: na jednym rdzeniu 96 ms zamiast 272.

W `impl/` dużo dały trzy krótkie drogi dla częstych przypadków:

- {read_number} najpierw próbuje `parse_float`, a wyrażenia regularnego używa tylko przy nietypowym zapisie. `filter amount > 500` przyspieszył z 1101 do 352 ms.
- {read_next} sprawdza na początku, czy w kawałku jest cudzysłów albo `\r`. Gdy ich nie ma, każda linia jest wierszem i wystarcza `split`. Gdy są tylko cudzysłowy, sprawdza osobną pętlą, czy któraś komórka przechodzi do następnej linii. Zwykle żadna, więc znowu wystarcza `split`.
- {one_cell} w wierszu bez cudzysłowów kończy na szukanej komórce i nie robi listy pozostałych. Na jednym rdzeniu `stats` przyspieszył z 88 do 62 ms, razem z szybszym czytaniem krótkich liczb w runtime. W wierszu z cudzysłowami robi to samo {quoted_cell}. `filter` dzieli więc na wszystkie komórki tylko te wiersze, które wypisuje.

Resztę dały kompilator i runtime, bez zmiany kodu przykładu.

## Czego zabrakło w Sowie

- **Wycinka tekstu i miejsca znaku.** Nie ma `slice` ani `find`, więc wszystko robi `split` po znaku. Dla CSV to działa, ale numer bajtu w komunikacie o cudzysłowie trzeba liczyć od końca.

Przy pisaniu tej kopii wyszedł też błąd: `parse_money` przy za dużej kwocie przerywał program zamiast zwrócić `NotANumber`. Jest już naprawiony ([#40](https://github.com/sowalang/sowa/pull/40)). Kopia nadal porównuje długie liczby jako cyfry.

## Testy

`sowa test` uruchamia 48 przykładów z `src/`, 26 bloków z [design.md](design.md) i 19 testów z `tests/`. Kawałek pliku ma w nich zawsze jedną linię, więc granice kawałków są sprawdzane często. Testy mutacyjne (`sowa test --mutate`) wykrywają 349 z 363 zmian w kodzie. Pozostałe 14:

- 13 nie zmienia wyniku programu, np. `<` na `<=` przy szukaniu najmniejszej liczby. Sześć z nich wyłącza krótką drogę dla prostych danych, więc program jest tylko wolniejszy,
- `>=` na `>` w sumie w `stats` ma znaczenie tylko dla dwóch liczb o tej samej wartości bezwzględnej, a wtedy nic nie ginie.

## Jak powtórzyć

Po `sowa build examples/bcsv`, z oryginalnym `bcsv` w `$BCSV`, w katalogu z plikami `.csv`:

```sh
for f in *.csv; do
  for c in count headers "select 1" "stats 1" "filter 1 > 5"; do
    cmp <($BCSV ${=c} $f 2>&1) <($SOWA_BCSV ${=c} $f 2>&1) || echo "różnica: $c $f"
  done
done
```

`$SOWA_BCSV` to pełna ścieżka do `examples/bcsv/.sowa/app_rs`, a `${=c}` dzieli tekst na słowa w zsh.
