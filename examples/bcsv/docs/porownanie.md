# Porównanie z Bloodem

`bcsv` to jeden z programów w repozytorium języka [Blood](https://github.com/anomalyco/blood). Porównanie dotyczy wersji Blood 0.0.26, commit `5e39bf1`, i pięciu poleceń: `count`, `headers`, `select`, `filter` i `stats`.

W skrócie:

- **Wynik jest ten sam** w 40 000 losowych wywołań, razem z komunikatami błędów i kodem wyjścia. Różnice zostały przy skrajnych liczbach w `stats` i w opcjach, których kopia nie ma.
- **Kopia ma 901 linii**: 189 w `src/` do przeczytania i 712 w `impl/`.
- **Na pliku 35–45 KB oba programy działają ok. 3 ms.**
- **Na dużym pliku Blood jest dużo szybszy**: 5–15 razy, gdy w pliku nie ma cudzysłowów, i 16–50 razy, gdy są w każdym wierszu. `headers` ma jeszcze większą różnicę, bo oryginał czyta tylko początek pliku. Zużywa 3 MB pamięci, a kopia ok. 6 razy tyle, ile waży plik.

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

Apple M3 Ultra, 2026-12-29, najkrótszy z 7 pomiarów, bo komputer był zajęty też czym innym. Oryginał zbudowany przez `blood build --release`, jeden wątek (tak działa domyślnie). Oba pliki mają 1,5 mln wierszy i 4 kolumny. W drugim dwie kolumny są w cudzysłowach.

| Polecenie | Sowa, bez cudzysłowów, 54 MB | Blood | Sowa, z cudzysłowami, 67 MB | Blood |
|---|---|---|---|---|
| `count` | 109 ms | **7 ms** | 541 ms | **11 ms** |
| `headers` | 103 ms | **2 ms** | 536 ms | **3 ms** |
| `select 3,1` | 207 ms | **25 ms** | 962 ms | **46 ms** |
| `filter amount > 500` | 349 ms | **35 ms** | 1088 ms | **67 ms** |
| `filter city == Kraków` | 185 ms | **35 ms** | 924 ms | **41 ms** |
| `stats amount` | 250 ms | **31 ms** | 1006 ms | **37 ms** |
| pamięć | 285–328 MB | **3 MB** | 319–341 MB | **3 MB** |

Program ma 768 KB, a oryginał 1695 KB, ale oryginał umie więcej. Z tego samego powodu nie ma tu porównania czasów budowania. Sama Sowa sprawdza ten projekt i uruchamia jego testy w ok. 0,01 s, a buduje od zera w 0,55 s.

## Skąd wynik

- **Oryginał czyta strumień i szuka znaków blokami (SIMD).** Kopia wczytuje cały plik i dzieli go funkcją `split`. `headers` w oryginale kończy po pierwszym wierszu, a kopia i tak dzieli cały plik.
- **Cudzysłowy kosztują najwięcej.** Wiersz z cudzysłowem kopia dzieli na komórki dwa razy: raz, żeby sprawdzić, czy się kończy, a drugi raz w poleceniu, które potrzebuje komórek.
- **`src/` jest napisane dla czytelnika.** Funkcje z tekstu w tekst łatwo przeczytać i sprawdzić przykładem, ale trzeba trzymać w pamięci cały plik i cały wynik.

Jedna zmiana w `impl/` dużo dała: {read_number} najpierw próbuje `parse_float`, a wyrażenia regularnego używa tylko przy nietypowym zapisie. `filter amount > 500` przyspieszył z 1101 do 352 ms.

## Czego zabrakło w Sowie

- **Wycinka tekstu i miejsca znaku.** Nie ma `slice` ani `find`, więc wszystko robi `split` po znaku. Dla CSV to działa, ale numer bajtu w komunikacie o cudzysłowie trzeba liczyć od końca pliku.
- **Czytania stdin i pliku tym samym kodem kawałek po kawałku**, z końcami linii `\r` i bez wymagania UTF-8.
- **`parse_money` przerywa program przy za dużej kwocie**, choć w sygnaturze ma `NotANumber`. To błąd w Sowie. Kopia go omija, bo długie liczby porównuje jako cyfry. Najmniejszy przykład kończy się z `kwota poza zakresem` zamiast wypisać `za dużo`:

```
fn main(terminal: Terminal)
  if parse_money("4177812114578843656") is NotANumber
    terminal.write("za dużo\n")
```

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
