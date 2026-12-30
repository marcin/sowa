# Przykładowy projekt: bmd

Konwerter Markdowna na HTML. To przepisany na Sowę tryb `--html` programu [bmd](https://github.com/anomalyco/blood/tree/8e8035d/apps/bmd) z repozytorium języka Blood. Oryginał jest na licencji MIT ([LICENSE](LICENSE)).

Program wypisuje co do bajta to samo co `bmd --html`. Jak to sprawdzono i ile trwa sprawdzanie, testowanie, budowanie i działanie w obu językach, opisuje [docs/porownanie.md](docs/porownanie.md).

## Uruchomienie

Potrzebny jest Rust (cargo). Z katalogu głównego repozytorium:

```sh
cargo build --release --manifest-path compiler/Cargo.toml
compiler/target/release/sowa check examples/bmd
compiler/target/release/sowa test examples/bmd
compiler/target/release/sowa run examples/bmd < README.md
```

`sowa build examples/bmd` tworzy zwykły program `examples/bmd/.sowa/app_rs`.

### W przeglądarce

[web/index.html](web/index.html) to podgląd Markdowna na żywo. Ten sam program działa w karcie przeglądarki, skompilowany do WebAssembly. Potrzebny jest Rust z rustup i raz polecenie `rustup target add wasm32-wasip1`.

```sh
compiler/target/release/sowa build --target wasm examples/bmd
python3 -m http.server -d examples/bmd
```

Strona jest pod adresem http://localhost:8000/web/.

## Struktura

```
bmd/
  sowa.toml            tylko nazwa; jedyne uprawnienie to Terminal z main
  src/
    types.sowa         Event (kawałek dokumentu), Document, Target
    lines.sowa         miejsce w linii w kolumnach, tabulatory
    characters.sowa    rodzaje znaków, `&copy;`, etykiety odnośników
    blocks.sowa        read_document: Markdown → zdarzenia
    tables.sowa        wiersze tabel
    html_tags.sowa     rozpoznawanie wpisanego HTML-a
    links.sowa         cele odnośników, definicje, bezpieczne adresy
    emphasis.sowa      pary `*`, `_`, `~~`
    inline.sowa        to_inline: tekst akapitu → HTML
    html.sowa          to_html: cały dokument → HTML
    main.sowa          main(terminal: Terminal)
  impl/                ciała funkcji z src/
  web/index.html       podgląd w przeglądarce (WebAssembly)
  docs/
    zalozenia.md       co program robi i dlaczego tak
    porownanie.md      zgodność z oryginałem i pomiary
```

Człowiek czyta `sowa.toml`, `src/` i `docs/`. Tylko `main` dostaje `Terminal`. Reszta to funkcje z tekstu w tekst, bez dostępu do plików, sieci i zegara.

Najwięcej o bezpieczeństwie mówią trzy funkcje: `to_html` (wpisany HTML staje się tekstem), `is_safe_url` (jakie adresy trafiają na stronę) i `escape`.

## Czego nie obsługuje

- Innych trybów `bmd`: kolorowego wyjścia do terminala, `--unsafe-html`, opcji szerokości i nazwy pliku. Program czyta tylko standardowe wejście.
- Wejścia, które nie jest poprawnym UTF-8. Oba programy kończą się błędem, ale oryginał ma kod 2, a Sowa 1.
- Wypisywania w trakcie czytania. Wynik pojawia się po wczytaniu całości.
- Wejść przygotowanych po to, by program długo liczył. Samo zagnieżdżenie list, cytatów i nawiasów nie szkodzi, ale przy tysiącach definicji i odnośników, pustych linii w głębokiej liście albo ciągów odwróconych apostrofów różnej długości czas rośnie szybciej niż tekst.
- Limitu pustych komórek dopisywanych do wierszy tabeli. Oryginał przestaje je dopisywać w bardzo dużych i niepełnych tabelach, a Sowa dopisuje zawsze.
