# Przykładowy projekt: doom

Chodzenie po mapie z Dooma w prawdziwym oknie: ściany z teksturami, drzwi, windy, przełączniki, niebieski klucz, sekrety i wyjście. Potworów i broni nie ma. Działa na razie tylko na macOS.

![Okno gry: brama z niebieskimi krzyżami, trawa i mury, a na dole pasek z życiem, liczbą rzeczy, sekretami, kluczem i czasem](screenshot.png)

Rysowanie jest przepisane z [blooddoom](https://github.com/ilyasakin/blooddoom/tree/812402b08b3be67482c71e480f7e98488e7f8d77), silnika Dooma w języku Blood. Oba programy rysują te same klatki co do punktu, więc da się uczciwie porównać ich szybkość: [docs/comparison.md](docs/comparison.md).

Przykład pokazuje:

- program, w którym liczy się szybkość: każda klatka to 53 760 punktów policzonych od nowa ([impl/view.impl.sowa](impl/view.impl.sowa)),
- czytanie pliku binarnego: mapa, tekstury i obrazki są w pliku WAD, wbudowanym w program ([impl/wad.impl.sowa](impl/wad.impl.sowa), [impl/art.impl.sowa](impl/art.impl.sowa)),
- grę jako czystą funkcję `step`: stan i klawisze na wejściu, nowy stan na wyjściu. Dzięki temu test przechodzi całą mapę od startu do wyjścia, bez okna ([tests/main.test.sowa](tests/main.test.sowa)),
- zasady gry w dokumencie ([docs/rules.md](docs/rules.md)).

## Uruchomienie

Potrzebny jest Rust (cargo). Z katalogu głównego repozytorium:

```sh
cargo build --release --manifest-path compiler/Cargo.toml
compiler/target/release/sowa build examples/doom
examples/doom/.sowa/app_rs
```

`sowa run examples/doom` też działa, ale program bez kompilacji rysuje dużo wolniej.

Strzałki albo W i S chodzą, strzałki w bok obracają, A i D idą w bok, Shift biegnie, a spacja albo E otwiera drzwi. Esc zamyka okno.

Sprawdzenie:

```sh
compiler/target/release/sowa check examples/doom
compiler/target/release/sowa test examples/doom
```

## Dane

`impl/data/e1m1.wad` to jedna mapa z [Freedoom](https://freedoom.github.io) 0.13.0, wolnego zestawu danych do Dooma, razem z teksturami, których używa. Wycina ją [data/extract.py](data/extract.py):

```sh
python3 -I examples/doom/data/extract.py freedoom1.wad E1M1 e1m1.wad
```

Licencje silnika i danych są w [LICENSE](LICENSE).

## Czego nie ma

- Potworów, broni i strzelania.
- Dźwięku. Sowa nie ma jeszcze takiego uprawnienia.
- Innych map i zapisu gry.
