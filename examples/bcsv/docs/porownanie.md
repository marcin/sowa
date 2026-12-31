# Porównanie z Bloodem

`bcsv` to jeden z programów w repozytorium języka [Blood](https://github.com/anomalyco/blood). Porównanie dotyczy wersji Blood 0.0.26, commit `5e39bf1`, i pięciu poleceń: `count`, `headers`, `select`, `filter` i `stats`.

W skrócie:

- **Wynik jest ten sam** w 46 000 losowych wywołań, razem z komunikatami błędów i kodem wyjścia. Różnice zostały przy skrajnych liczbach w `stats` i w opcjach, których kopia nie ma.
- **Kopia ma 917 linii**: 189 w `src/` do przeczytania i 728 w `impl/`.
- **Na pliku 35–45 KB oba programy działają ok. 3 ms.**
- **Na dużym pliku bez cudzysłowów zwykle szybsza jest Sowa, a z cudzysłowami Blood.** Po `sowa build` (przez Rust, domyślnie) kopia wygrywa bez cudzysłowów w `select`, w obu poleceniach `filter` (1,5–1,7 raza) i minimalnie w `stats`, a z cudzysłowami w `filter amount`. W `count` i w reszcie poleceń przy cudzysłowach szybszy jest oryginał, od 1,1 do 2,4 raza. `headers` ma większą różnicę (4–10 razy), bo oryginał czyta tylko początek pliku.
- **Sowa płaci za to procesorem i pamięcią.** Dzieli pracę między rdzenie i razem zużywa ich 4–6 razy więcej niż oryginał, a przy cudzysłowach 12–34 razy. Na jednym rdzeniu Blood jest szybszy wszędzie: 2–4 razy, a przy cudzysłowach 10–24 razy (w `headers` jeszcze więcej). Potrzebuje 3 MB pamięci, a kopia 1,3–2,4 raza tyle, ile waży plik.
- **`sowa build --native` buduje w 0,01 s zamiast 0,7 s, ale program jest dużo wolniejszy**: 3–13 razy, a przy cudzysłowach 22–24 razy, bo używa jednego rdzenia.

## Zgodność bajt w bajt

Porównano stdout, stderr i kod wyjścia programu po `sowa build` z oryginałem.

| Wejście | Różnice |
|---|---|
| 40 000 losowych wywołań: małe pliki i różne argumenty | 0 |
| 6000 losowych wywołań, także z pętlą pociętą na najmniejsze kawałki i po `--native` | 0 |
| 9000 losowych wywołań `stats` i `filter` na trudnych liczbach | 232, opisane niżej |
| 18 wywołań na trzech plikach po 1,5 mln wierszy (54–67 MB) | 0 |

W losowych plikach są cudzysłowy, także źle postawione i niezamknięte, separatory i końce linii w komórkach, `\r\n`, samo `\r`, puste i brakujące komórki, BOM, polskie litery, emoji i pliki bez końcowego `\n`. W argumentach są nieistniejące kolumny i pliki, złe opcje i zły operator. Ok. 19 500 z 40 000 wywołań kończy się kodem 0, a reszta błędem. Tekst `--help` nie był porównywany, bo kopia ma własny.

## Co działa inaczej

Liczby:

- W 218 z 9000 wywołań wynik `stats` to ta sama liczba zapisana inaczej. Od ok. 10¹⁵ ostatnia cyfra bywa inna (`999999999999997.3` zamiast `999999999999997.2`, obie dają ten sam `Float`), a `-0.0` kopia wypisuje jako `0.0`.
- W 14 z 9000 kopia przerywa `stats` z `liczba poza zakresem` i kodem 1. Zdarza się to przy liczbach takich jak `1e300`, bo ich kwadrat nie mieści się we `Float`, a Sowa nie ma nieskończoności. Oryginał liczy dalej.
- W `filter` liczby całkowite od 2⁶⁴ oryginał porównuje w przybliżeniu, a kopia dokładnie. W losowych wywołaniach takich nie było.

Pliki i opcje:

- Plik musi być w UTF-8. Oryginał przyjmuje dowolne bajty, a kopia kończy się błędem `not UTF-8 text`.
- Plik spoza bieżącego katalogu i katalog zamiast pliku dają `cannot read this file`, bo {FileError} nie mówi dlaczego.
- Przy niezamkniętym cudzysłowie w dużym pliku oryginał zdąży wypisać początek wyniku. Kopia nie wypisuje nic.
- Nie ma podpowiedzi `tip: a similar argument exists` przy literówce w opcji.
- Nie ma poleceń `index`, `slice`, `to-tsv`, `to-json` i `dump` ani opcji `--strict`, `--comment`, `--max-field-bytes`, `--jobs`, `--bom`, `--keep-bom`, `--help-all` i `-o`.
- Nie ma limitów oryginału: 16 MiB na komórkę i 65 536 komórek w wierszu.

## Liczba linii

| | Sowa | Blood |
|---|---|---|
| do przeczytania przez człowieka | 189 (`src/`) | – |
| kod | 728 (`impl/`) | – |
| razem, bez pustych linii i komentarzy | 782 | 7934 |

To nie jest porównanie języków. W 7934 liniach Blooda są też funkcje, których kopia nie ma, praca na strumieniu, wątki i ręcznie pisany SIMD. Pominięte są tylko testy oraz pliki `index.blood` i `json.blood`.

## Szybkość programu

Apple M3 Ultra (28 rdzeni), 2026-12-31, mediana z 21 pomiarów na przemian (`--native` osobno, z 3). Oryginał zbudowany przez `blood build --release`, jeden wątek (tak działa domyślnie). Oba pliki mają 1,5 mln wierszy i 4 kolumny. Wynik wszystkich trzech programów jest identyczny.

Plik bez cudzysłowów, 56 MB:

| Polecenie | `sowa build` (Rust, domyślnie) | `sowa build --native` | Blood |
|---|---|---|---|
| `count` | 9,5 ms | 31 ms | **8,4 ms** |
| `headers` | 9,3 ms | 32 ms | **2,5 ms** |
| `select 3,1` | **19 ms** | 158 ms | 27 ms |
| `filter amount > 500` | **21,5 ms** | 275 ms | 36 ms |
| `filter city == Kraków` | **16 ms** | 138 ms | 24 ms |
| `stats amount` | **23,5 ms** | 170 ms | 25 ms |
| pamięć | 71–132 MB | 122–151 MB | **3 MB** |

Plik z dwiema kolumnami w cudzysłowach, 67 MB:

| Polecenie | `sowa build` (Rust, domyślnie) | `sowa build --native` | Blood |
|---|---|---|---|
| `count` | 29 ms | 644 ms | **12 ms** |
| `headers` | 29 ms | 638 ms | **2,9 ms** |
| `select 3,1` | 50 ms | 1177 ms | **45 ms** |
| `filter amount > 500` | **60 ms** | 1456 ms | 76 ms |
| `filter city == Kraków` | 51 ms | 1239 ms | **41 ms** |
| `stats amount` | 53,5 ms | 1158 ms | **37 ms** |
| pamięć | 91–158 MB | 254–262 MB | **3 MB** |

Tyle samo pracy na jednym rdzeniu (`SOWA_THREADS=1`) i łączny czas procesora wszystkich rdzeni:

| Polecenie | Sowa, jeden rdzeń | procesor: Sowa, wiele rdzeni | procesor: Blood |
|---|---|---|---|
| `count`, bez cudzysłowów | 19 ms | 27 ms | **7 ms** |
| `select 3,1`, bez cudzysłowów | 112 ms | 147 ms | **26 ms** |
| `filter amount > 500`, bez cudzysłowów | 144 ms | 186 ms | **34 ms** |
| `stats amount`, bez cudzysłowów | 94 ms | 123 ms | **24 ms** |
| `count`, z cudzysłowami | 298 ms | 335 ms | **10 ms** |
| `filter amount > 500`, z cudzysłowami | 740 ms | 830 ms | **69 ms** |
| `stats amount`, z cudzysłowami | 576 ms | 631 ms | **34 ms** |

Program po `sowa build` ma 1000 KB, po `sowa build --native` 1282 KB, a oryginał 1695 KB, ale oryginał umie więcej. Z tego samego powodu nie ma tu porównania czasów budowania z Bloodem. Sama Sowa sprawdza ten projekt i uruchamia jego testy w ok. 0,01 s. Od zera `sowa build` trwa 0,7 s, a `sowa build --native` 0,01 s.

## Skąd wynik

- **Oryginał czyta strumień i szuka znaków blokami (SIMD).** Kopia wczytuje cały plik i dzieli go funkcją `split`. `headers` w oryginale kończy po pierwszym wierszu, a kopia i tak dzieli cały plik.
- **Kopia używa wielu rdzeni.** Kompilator [sam dzieli pętle](../../../docs/kompilacja.md#pętle-na-wielu-rdzeniach), bo funkcje w `impl/` nie mają uprawnień. W kodzie przykładu nic o tym nie ma. Na mniejszym komputerze przewaga maleje. Na pliku bez cudzysłowów `select`, oba `filter` i `stats` trwają przy 8 wątkach 25, 30, 19 i 27 ms, a przy 4 wątkach 37, 46, 27 i 36 ms, czyli dłużej niż w oryginale. `filter amount` na pliku z cudzysłowami już przy 8 wątkach trwa 110 ms. Oryginał ma opcję `--jobs`, ale domyślnie używa jednego rdzenia i tak był mierzony.
- **Cudzysłowy kosztują najwięcej.** Wiersz z cudzysłowem kopia dzieli na komórki dwa razy: raz, żeby sprawdzić, czy się kończy, a drugi raz w poleceniu, które potrzebuje komórek.
- **`src/` jest napisane dla czytelnika.** Funkcje z tekstu w tekst łatwo przeczytać i sprawdzić przykładem, ale trzeba trzymać w pamięci cały plik i cały wynik.

W `impl/` dużo dały dwie krótkie drogi dla częstych przypadków:

- {read_number} najpierw próbuje `parse_float`, a wyrażenia regularnego używa tylko przy nietypowym zapisie. `filter amount > 500` przyspieszył z 1101 do 352 ms.
- {read_table} sprawdza na początku, czy w pliku jest cudzysłów albo `\r`. Gdy ich nie ma, każda linia jest wierszem i wystarcza `split`. Razem ze zmianami w runtime `count` przyspieszył z 17 do 9,5 ms.

Resztę dały kompilator i runtime, bez zmiany kodu przykładu.

## Czego zabrakło w Sowie

- **Wycinka tekstu i miejsca znaku.** Nie ma `slice` ani `find`, więc wszystko robi `split` po znaku. Dla CSV to działa, ale numer bajtu w komunikacie o cudzysłowie trzeba liczyć od końca pliku.
- **Czytania stdin i pliku tym samym kodem kawałek po kawałku**, z końcami linii `\r` i bez wymagania UTF-8.

Przy pisaniu tej kopii wyszedł też błąd: `parse_money` przy za dużej kwocie przerywał program zamiast zwrócić `NotANumber`. Jest już naprawiony ([#40](https://github.com/marcin/sowa/pull/40)). Kopia nadal porównuje długie liczby jako cyfry.

## Testy

`sowa test` uruchamia 46 przykładów z `src/`, 24 bloki z [zalozenia.md](zalozenia.md) i 9 testów z `tests/`. Testy mutacyjne (`sowa test --mutate`) wykrywają 297 z 306 zmian w kodzie. Pozostałe 9:

- 8 nie zmienia wyniku programu, np. `<` na `<=` przy szukaniu najmniejszej liczby,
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
