# Porównanie z Bloodem

`bcsv` to jeden z programów w repozytorium języka [Blood](https://github.com/anomalyco/blood). Porównanie dotyczy wersji Blood 0.0.26, commit `5e39bf1`, i pięciu poleceń: `count`, `headers`, `select`, `filter` i `stats`.

W skrócie:

- **Wynik jest ten sam** w 40 000 losowych wywołań, razem z komunikatami błędów i kodem wyjścia. Różnice zostały przy skrajnych liczbach w `stats` i w opcjach, których kopia nie ma.
- **Kopia ma 901 linii**: 189 w `src/` do przeczytania i 712 w `impl/`.
- **Na pliku 35–45 KB oba programy działają ok. 3 ms.**
- **Na dużym pliku raz szybsza jest Sowa, raz Blood.** Po `sowa build` (przez Rust, domyślnie) kopia wygrywa w obu poleceniach `filter` i minimalnie w `select` na pliku bez cudzysłowów oraz w `filter amount` na pliku z cudzysłowami. W `stats`, `count` i w reszcie poleceń przy cudzysłowach szybszy jest oryginał, zwykle od 1,2 do 2,7 raza. `headers` ma większą różnicę (6–11 razy), bo oryginał czyta tylko początek pliku.
- **Sowa płaci za to procesorem i pamięcią.** Dzieli pracę między rdzenie i razem zużywa ich 7–15 razy więcej niż oryginał, a przy cudzysłowach 12–35 razy. Na jednym rdzeniu Blood jest szybszy wszędzie, 4,5–27 razy, a w `headers` jeszcze więcej. Potrzebuje 3 MB pamięci, a kopia 2–3 razy tyle, ile waży plik.
- **`sowa build --native` buduje w 0,01 s zamiast 0,65 s, ale program jest dużo wolniejszy**: 4–10 razy, a przy cudzysłowach ok. 20 razy, bo używa jednego rdzenia.

## Zgodność bajt w bajt

Porównano stdout, stderr i kod wyjścia programu po `sowa build` z oryginałem.

| Wejście | Różnice |
|---|---|
| 40 000 losowych wywołań: małe pliki i różne argumenty | 0 |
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
| kod | 712 (`impl/`) | – |
| razem, bez pustych linii i komentarzy | 769 | 7934 |

To nie jest porównanie języków. W 7934 liniach Blooda są też funkcje, których kopia nie ma, praca na strumieniu, wątki i ręcznie pisany SIMD. Pominięte są tylko testy oraz pliki `index.blood` i `json.blood`.

## Szybkość programu

Apple M3 Ultra (28 rdzeni), 2026-12-30, mediana z 15 pomiarów (`--native` z 7), programy na przemian. Oryginał zbudowany przez `blood build --release`, jeden wątek (tak działa domyślnie). Oba pliki mają 1,5 mln wierszy i 4 kolumny. Wynik wszystkich trzech programów jest identyczny.

Plik bez cudzysłowów, 56 MB:

| Polecenie | `sowa build` (Rust, domyślnie) | `sowa build --native` | Blood |
|---|---|---|---|
| `count` | 17 ms | 65 ms | **9 ms** |
| `headers` | 17 ms | 65 ms | **3 ms** |
| `select 3,1` | **24,5 ms** | 183 ms | 25,4 ms |
| `filter amount > 500` | **27 ms** | 286 ms | 35 ms |
| `filter city == Kraków` | **21 ms** | 163 ms | 24 ms |
| `stats amount` | 29 ms | 193 ms | **25 ms** |
| pamięć | 120–177 MB | 247–259 MB | **3 MB** |

Plik z dwiema kolumnami w cudzysłowach, 67 MB:

| Polecenie | `sowa build` (Rust, domyślnie) | `sowa build --native` | Blood |
|---|---|---|---|
| `count` | 31 ms | 601 ms | **12 ms** |
| `headers` | 31 ms | 598 ms | **3 ms** |
| `select 3,1` | 51 ms | 1091 ms | **42 ms** |
| `filter amount > 500` | **60 ms** | 1364 ms | 69 ms |
| `filter city == Kraków` | 52 ms | 1175 ms | **39 ms** |
| `stats amount` | 53 ms | 1105 ms | **34 ms** |
| pamięć | 130–184 MB | 262–274 MB | **3 MB** |

Tyle samo pracy na jednym rdzeniu (`SOWA_THREADS=1`) i łączny czas procesora wszystkich rdzeni:

| Polecenie | Sowa, jeden rdzeń | procesor: Sowa, wiele rdzeni | procesor: Blood |
|---|---|---|---|
| `count`, bez cudzysłowów | 44 ms | 120 ms | **8 ms** |
| `select 3,1`, bez cudzysłowów | 134 ms | 230 ms | **26 ms** |
| `filter amount > 500`, bez cudzysłowów | 167 ms | 265 ms | **36 ms** |
| `stats amount`, bez cudzysłowów | 123 ms | 216 ms | **26 ms** |
| `count`, z cudzysłowami | 313 ms | 421 ms | **12 ms** |
| `filter amount > 500`, z cudzysłowami | 704 ms | 859 ms | **70 ms** |
| `stats amount`, z cudzysłowami | 541 ms | 661 ms | **34 ms** |

Program po `sowa build` ma 950 KB, po `sowa build --native` 1232 KB, a oryginał 1695 KB, ale oryginał umie więcej. Z tego samego powodu nie ma tu porównania czasów budowania z Bloodem. Sama Sowa sprawdza ten projekt i uruchamia jego testy w ok. 0,01 s. Od zera `sowa build` trwa 0,65 s, a `sowa build --native` 0,01 s.

## Skąd wynik

- **Oryginał czyta strumień i szuka znaków blokami (SIMD).** Kopia wczytuje cały plik i dzieli go funkcją `split`. `headers` w oryginale kończy po pierwszym wierszu, a kopia i tak dzieli cały plik.
- **Kopia używa wielu rdzeni.** Kompilator [sam dzieli pętle](../../../docs/kompilacja.md#pętle-na-wielu-rdzeniach), bo funkcje w `impl/` nie mają uprawnień. W kodzie przykładu nic o tym nie ma. Na komputerze z kilkoma rdzeniami kopia byłaby wolniejsza od oryginału także w `filter`. Oryginał ma opcję `--jobs`, ale domyślnie używa jednego rdzenia i tak był mierzony.
- **Cudzysłowy kosztują najwięcej.** Wiersz z cudzysłowem kopia dzieli na komórki dwa razy: raz, żeby sprawdzić, czy się kończy, a drugi raz w poleceniu, które potrzebuje komórek.
- **`src/` jest napisane dla czytelnika.** Funkcje z tekstu w tekst łatwo przeczytać i sprawdzić przykładem, ale trzeba trzymać w pamięci cały plik i cały wynik.

Jedna zmiana w `impl/` dużo dała: {read_number} najpierw próbuje `parse_float`, a wyrażenia regularnego używa tylko przy nietypowym zapisie. `filter amount > 500` przyspieszył z 1101 do 352 ms. Resztę, z 348 do 27 ms, dały kompilator i runtime, bez zmiany kodu przykładu.

## Czego zabrakło w Sowie

- **Wycinka tekstu i miejsca znaku.** Nie ma `slice` ani `find`, więc wszystko robi `split` po znaku. Dla CSV to działa, ale numer bajtu w komunikacie o cudzysłowie trzeba liczyć od końca pliku.
- **Czytania stdin i pliku tym samym kodem kawałek po kawałku**, z końcami linii `\r` i bez wymagania UTF-8.

Przy pisaniu tej kopii wyszedł też błąd: `parse_money` przy za dużej kwocie przerywał program zamiast zwrócić `NotANumber`. Jest już naprawiony ([#40](https://github.com/marcin/sowa/pull/40)). Kopia nadal porównuje długie liczby jako cyfry.

## Testy

`sowa test` uruchamia 46 przykładów z `src/` i 24 bloki z [zalozenia.md](zalozenia.md). Testy mutacyjne (`sowa test --mutate`) wykrywają 284 z 294 zmian w kodzie. Pozostałe 10:

- 8 nie zmienia wyniku programu, np. `<` na `<=` przy szukaniu najmniejszej liczby,
- `>=` na `>` w sumie w `stats` ma znaczenie tylko dla dwóch liczb o tej samej wartości bezwzględnej, a wtedy nic nie ginie,
- kod wyjścia 2 zamiast 3 sprawdza tylko porównanie z oryginałem, bo `exit` w teście jest błędem.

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
