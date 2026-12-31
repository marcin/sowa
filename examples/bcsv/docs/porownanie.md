# Porównanie z Bloodem

`bcsv` to jeden z programów w repozytorium języka [Blood](https://github.com/anomalyco/blood). Porównanie dotyczy wersji Blood 0.0.26, commit `5e39bf1`, i pięciu poleceń: `count`, `headers`, `select`, `filter` i `stats`.

W skrócie:

- **Wynik jest ten sam** w 41 500 losowych wywołań, razem z komunikatami błędów i kodem wyjścia. Różnice zostały przy skrajnych liczbach w `stats` i w opcjach, których kopia nie ma.
- **Kopia ma 1055 linii**: 221 w `src/` do przeczytania i 834 w `impl/`.
- **Na pliku 40 KB oba programy działają ok. 2 ms.** Tyle samo trwa `headers` na każdym pliku, bo oba czytają tylko jego początek.
- **Na pliku 560 MB bez cudzysłowów szybsza jest Sowa** we wszystkich poleceniach poza `headers`: w `count` minimalnie, w reszcie 1,2–1,8 raza. Dotyczy to `sowa build` (przez Rust, domyślnie). Na pliku 56 MB wygrywa `select` i oba `filter`, a `count` i `stats` są o 3 ms wolniejsze.
- **Z cudzysłowami zwykle szybszy jest Blood**: 1,2–1,7 raza, a w `count` ok. 3 razy. Sowa wygrywa tylko `filter amount`.
- **Sowa płaci za to procesorem.** Dzieli pracę między rdzenie i razem zużywa ich 4–6 razy więcej niż oryginał, a przy cudzysłowach 12–36 razy. Na jednym rdzeniu Blood jest szybszy wszędzie: 2,5–4 razy, a przy cudzysłowach 10–26 razy.
- **Pamięć nie rośnie z plikiem.** `count` i `stats` potrzebują 50–130 MB także na pliku 560 MB. W `select` i `filter` dochodzi wynik, trzymany w pamięci do końca. Oryginałowi wystarczają 3 MB.
- **`sowa build --native` buduje w 0,01 s zamiast 0,7 s, ale program jest dużo wolniejszy**: 3–10 razy, a przy cudzysłowach 18–22 razy, bo używa jednego rdzenia.

## Zgodność bajt w bajt

Porównano stdout, stderr i kod wyjścia programu po `sowa build` z oryginałem. Gdy wywołanie kończy się błędem, w pierwszym wierszu tabeli bez stdout, bo oryginał mógł już wypisać część wyniku.

| Wejście | Różnice |
|---|---|
| 41 500 losowych wywołań, co trzecie na pliku z tysiącami wierszy, każde także z plikiem czytanym po jednej linii i po `--native` | 0 |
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
- Przy niezamkniętym cudzysłowie w dużym pliku oryginał zdąży wypisać początek wyniku. Kopia nie wypisuje nic.
- Nie ma podpowiedzi `tip: a similar argument exists` przy literówce w opcji.
- Nie ma poleceń `index`, `slice`, `to-tsv`, `to-json` i `dump` ani opcji `--strict`, `--comment`, `--max-field-bytes`, `--jobs`, `--bom`, `--keep-bom`, `--help-all` i `-o`.
- Nie ma limitów oryginału: 16 MiB na komórkę i 65 536 komórek w wierszu.

## Liczba linii

| | Sowa | Blood |
|---|---|---|
| do przeczytania przez człowieka | 221 (`src/`) | – |
| kod | 834 (`impl/`) | – |
| razem, bez pustych linii i komentarzy | 897 | 7934 |

To nie jest porównanie języków. W 7934 liniach Blooda są też funkcje, których kopia nie ma, wątki i ręcznie pisany SIMD. Pominięte są tylko testy oraz pliki `index.blood` i `json.blood`.

## Szybkość programu

Apple M3 Ultra (28 rdzeni), 2026-12-31, mediana z 21 pomiarów na przemian (`--native` osobno, z 3). Oryginał zbudowany przez `blood build --release`, jeden wątek (tak działa domyślnie). Oba pliki mają 1,5 mln wierszy i 4 kolumny. Wynik wszystkich trzech programów jest identyczny.

Plik bez cudzysłowów, 56 MB:

| Polecenie | `sowa build` (Rust, domyślnie) | `sowa build --native` | Blood |
|---|---|---|---|
| `count` | 11 ms | 30 ms | **7,5 ms** |
| `headers` | 1,8 ms | 2,2 ms | 1,7 ms |
| `select 3,1` | **23,7 ms** | 149 ms | 24,9 ms |
| `filter amount > 500` | **27 ms** | 259 ms | 35 ms |
| `filter city == Kraków` | **21 ms** | 131 ms | 23,5 ms |
| `stats amount` | 27 ms | 158 ms | **24 ms** |
| pamięć (w `headers` 3 MB) | 48–108 MB | 68–106 MB | **3 MB** |

Plik z dwiema kolumnami w cudzysłowach, 67 MB:

| Polecenie | `sowa build` (Rust, domyślnie) | `sowa build --native` | Blood |
|---|---|---|---|
| `count` | 31 ms | 571 ms | **10,5 ms** |
| `headers` | 2,1 ms | 2,9 ms | **1,8 ms** |
| `select 3,1` | 53 ms | 1074 ms | **41 ms** |
| `filter amount > 500` | **61 ms** | 1342 ms | 69 ms |
| `filter city == Kraków` | 55 ms | 1143 ms | **38 ms** |
| `stats amount` | 57 ms | 1069 ms | **34 ms** |
| pamięć (w `headers` 3 MB) | 60–113 MB | 83–133 MB | **3 MB** |

Większe pliki, po `sowa build` (mediana z 5): 560 MB i 15 mln wierszy bez cudzysłowów, 536 MB i 12 mln wierszy z cudzysłowami:

| Polecenie | Sowa, bez cudzysłowów | Blood, bez cudzysłowów | Sowa, z cudzysłowami | Blood, z cudzysłowami |
|---|---|---|---|---|
| `count` | **59 ms** | 62 ms | 201 ms | **72 ms** |
| `headers` | 1,9 ms | 1,9 ms | 2,2 ms | **1,9 ms** |
| `select 3,1` | **157 ms** | 230 ms | 376 ms | **313 ms** |
| `filter amount > 500` | **184 ms** | 328 ms | **440 ms** | 535 ms |
| `filter city == Kraków` | **127 ms** | 216 ms | 380 ms | **288 ms** |
| `stats amount` | **190 ms** | 224 ms | 395 ms | **254 ms** |
| pamięć przy `count` i `stats` | 58–105 MB | **3 MB** | 56–129 MB | **3 MB** |
| pamięć przy `select` i `filter` | 199–393 MB | **3 MB** | 178–366 MB | **3 MB** |

Tyle samo pracy na jednym rdzeniu (`SOWA_THREADS=1`) i łączny czas procesora wszystkich rdzeni, pliki 56 i 67 MB:

| Polecenie | Sowa, jeden rdzeń | procesor: Sowa, wiele rdzeni | procesor: Blood |
|---|---|---|---|
| `count`, bez cudzysłowów | 19 ms | 31 ms | **7 ms** |
| `select 3,1`, bez cudzysłowów | 107 ms | 152 ms | **24 ms** |
| `filter amount > 500`, bez cudzysłowów | 135 ms | 190 ms | **34 ms** |
| `stats amount`, bez cudzysłowów | 88 ms | 123 ms | **23 ms** |
| `count`, z cudzysłowami | 270 ms | 323 ms | **9 ms** |
| `filter amount > 500`, z cudzysłowami | 682 ms | 819 ms | **68 ms** |
| `stats amount`, z cudzysłowami | 519 ms | 632 ms | **32 ms** |

Program po `sowa build` ma 1000 KB, po `sowa build --native` 1298 KB, a oryginał 1695 KB, ale oryginał umie więcej. Z tego samego powodu nie ma tu porównania czasów budowania z Bloodem. Sama Sowa sprawdza ten projekt i uruchamia jego testy w ok. 0,01 s. Od zera `sowa build` trwa 0,7 s, a `sowa build --native` 0,01 s.

## Skąd wynik

- **Oba programy czytają plik kawałkami.** Kopia robi to przez `files.chunks()` i `terminal.chunks()`, po kilka MB naraz. Wcześniej wczytywała cały plik: `headers` na 560 MB trwało 67 ms i zajmowało 683 MB. Na pliku ok. 60 MB czytanie całości było o 2–5 ms szybsze, bo mniej razy dzieliło pracę między rdzenie, a na dużym szybsze są kawałki.
- **Oryginał szuka znaków blokami (SIMD) i nie tworzy listy wierszy.** Kopia dzieli kawałek funkcją `split`, więc każda linia trafia najpierw na listę.
- **Kopia używa wielu rdzeni.** Kompilator [sam dzieli pętle](../../../docs/kompilacja.md#pętle-na-wielu-rdzeniach), bo funkcje w `impl/`, które liczą, nie mają uprawnień. W kodzie przykładu nic o tym nie ma. Na mniejszym komputerze przewaga maleje. Na pliku 56 MB bez cudzysłowów `select`, oba `filter` i `stats` trwają przy 8 wątkach 28, 33, 23 i 30 ms, a przy 4 wątkach 39, 48, 29 i 37 ms, czyli dłużej niż w oryginale. `filter amount` na pliku z cudzysłowami już przy 8 wątkach trwa 112 ms. Oryginał ma opcję `--jobs`, ale domyślnie używa jednego rdzenia i tak był mierzony.
- **Cudzysłowy kosztują najwięcej.** Wiersz z cudzysłowem kopia dzieli na komórki dwa razy: raz, żeby sprawdzić, czy się kończy, a drugi raz w poleceniu, które potrzebuje komórek.

W `impl/` dużo dały dwie krótkie drogi dla częstych przypadków:

- {read_number} najpierw próbuje `parse_float`, a wyrażenia regularnego używa tylko przy nietypowym zapisie. `filter amount > 500` przyspieszył z 1101 do 352 ms.
- {read_next} sprawdza na początku, czy w kawałku jest cudzysłów albo `\r`. Gdy ich nie ma, każda linia jest wierszem i wystarcza `split`. Gdy są tylko cudzysłowy, sprawdza osobną pętlą, czy któraś komórka przechodzi do następnej linii. Zwykle żadna, więc znowu wystarcza `split`.

Resztę dały kompilator i runtime, bez zmiany kodu przykładu.

## Czego zabrakło w Sowie

- **Wycinka tekstu i miejsca znaku.** Nie ma `slice` ani `find`, więc wszystko robi `split` po znaku. Dla CSV to działa, ale numer bajtu w komunikacie o cudzysłowie trzeba liczyć od końca.
- **Wypisywania na bieżąco bez zmiany obietnicy.** Oryginał wypisuje wynik od razu, więc przy błędzie na końcu pliku część już poszła. Kopia obiecuje, że przy błędzie nie wypisze nic, więc wynik `select` i `filter` trzyma w pamięci.

Przy pisaniu tej kopii wyszedł też błąd: `parse_money` przy za dużej kwocie przerywał program zamiast zwrócić `NotANumber`. Jest już naprawiony ([#40](https://github.com/marcin/sowa/pull/40)). Kopia nadal porównuje długie liczby jako cyfry.

## Testy

`sowa test` uruchamia 48 przykładów z `src/`, 25 bloków z [zalozenia.md](zalozenia.md) i 16 testów z `tests/`. Kawałek pliku ma w nich zawsze jedną linię, więc granice kawałków są sprawdzane często. Testy mutacyjne (`sowa test --mutate`) wykrywają 332 z 344 zmian w kodzie. Pozostałe 12:

- 11 nie zmienia wyniku programu, np. `<` na `<=` przy szukaniu najmniejszej liczby. Cztery z nich wyłączają krótką drogę dla prostych plików, więc program jest tylko wolniejszy,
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
