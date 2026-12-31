# Przykładowy projekt: bcsv

Program z wiersza poleceń do plików CSV i TSV. To przepisane na Sowę pięć poleceń programu [bcsv](https://github.com/anomalyco/blood/tree/5e39bf1/apps/bcsv) z repozytorium języka Blood. Oryginał jest na licencji MIT ([LICENSE](LICENSE)).

Wynik, komunikaty błędów i kody wyjścia są takie same jak w oryginale. Jak to sprawdzono, co działa inaczej i ile trwa, opisuje [docs/porownanie.md](docs/porownanie.md).

| Polecenie | Co wypisuje |
|---|---|
| `count` | liczbę wierszy danych i liczbę kolumn |
| `headers` | ponumerowane nazwy kolumn |
| `select 3,nazwa` | wybrane kolumny |
| `filter kwota '>' 100` | nagłówek i wiersze, które spełniają warunek |
| `stats kwota` | liczbę wartości, sumę, minimum, maksimum, średnią i odchylenie standardowe |

## Uruchomienie

Potrzebny jest Rust (cargo). Z katalogu głównego repozytorium:

```sh
cargo build --release --manifest-path compiler/Cargo.toml
compiler/target/release/sowa check examples/bcsv
compiler/target/release/sowa test examples/bcsv
printf 'miasto,kwota\nKraków,120\nŁódź,80\n' | compiler/target/release/sowa run examples/bcsv -- filter kwota '>' 100
```

`sowa build examples/bcsv` tworzy zwykły program `examples/bcsv/.sowa/app_rs`. Pliki czyta z katalogu, w którym go uruchomiono.

## Struktura

```
bcsv/
  sowa.toml            nazwa i dostęp do plików w bieżącym katalogu
  src/
    main.sowa          main(terminal: Terminal, files: Files)
    options.sowa       read_request: argumenty → polecenie, plik i opcje
    table.sowa         read_table i read_next: tekst → wiersze i komórki
    columns.sowa       kolumna po numerze albo po nazwie
    numbers.sowa       odczyt, porównanie i zapis liczb
    commands.sowa      answer i read_and_answer: polecenie i CSV → tekst wyniku
  impl/                ciała funkcji z src/
  tests/               testy całego programu, czytania po kawałku i trudnych tabel
  docs/
    zalozenia.md       co program robi i dlaczego tak, z testami
    porownanie.md      zgodność z oryginałem, pomiary i braki
```

Człowiek czyta `sowa.toml`, `src/` i `docs/`. Terminal i pliki dostają tylko `main` i `read_and_answer`. Reszta to funkcje z tekstu w tekst.

## Czego nie obsługuje

- Innych poleceń i opcji oryginału, np. indeksu, `to-json`, `--strict` i `--jobs`. Pełna lista jest w [porownanie.md](docs/porownanie.md#co-działa-inaczej).
- Plików, które nie są w UTF-8.
- Bardzo dużego wyniku. Plik może być większy niż pamięć, ale wynik `select` i `filter` musi się w niej zmieścić, bo program wypisuje go dopiero na końcu.
