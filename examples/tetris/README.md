# Przykładowy projekt: tetris

Tetris w prawdziwym oknie: kolorowe klocki, punkty, poziomy, podgląd następnego klocka i cień w miejscu, w którym klocek wyląduje. Działa na macOS i w przeglądarce.

![Okno gry: plansza z ułożonymi klockami, spadający klocek z cieniem na dole, a obok punkty, linie, poziom i następny klocek](screenshot.png)

Przykład pokazuje:

- uprawnienie `Window`: obraz to zwykła lista kolorów, a klawisze to teksty ([impl/main.impl.sowa](impl/main.impl.sowa), cała pętla gry ma 8 wierszy),
- grę jako czystą funkcję `step`: stan, klawisze i wylosowany klocek na wejściu, nowy stan na wyjściu. Dzięki temu całą grę sprawdzają zwykłe przykłady, bez okna ([src/game.sowa](src/game.sowa)),
- rysowanie przez `replace_at`: obraz ma 60 tys. punktów i powstaje od nowa w każdej klatce ([impl/picture.impl.sowa](impl/picture.impl.sowa)),
- litery zapisane w kodzie jako rysunki z kropek ([impl/font.impl.sowa](impl/font.impl.sowa)),
- zasady gry w dokumencie, którego przykłady są testami ([docs/rules.md](docs/rules.md)).

## Uruchomienie

Potrzebny jest Rust (cargo). Z katalogu głównego repozytorium:

```sh
cargo build --release --manifest-path compiler/Cargo.toml
compiler/target/release/sowa run examples/tetris
```

Strzałki przesuwają i obracają klocek, spacja go upuszcza, Enter zaczyna nową grę po końcu, a Esc zamyka okno.

`sowa build examples/tetris` tworzy zwykły program `examples/tetris/.sowa/app_rs`, a z `--native` program `examples/tetris/.sowa/app`, bez rustc i w ok. 7 ms. Ile trwa jedna klatka, opisuje [docs/kompilacja.md](../../docs/kompilacja.md#okno-gra-tetris).

Ta sama gra w przeglądarce ([szczegóły](../../docs/przegladarka.md#gra-w-oknie-i-na-stronie)). `strona` to [mały serwer w Sowie](../../docs/przegladarka.md#serwer-strony-w-sowie), trzy krótkie pliki:

```sh
compiler/target/release/sowa build --target wasm examples/tetris
mkdir -p strona/impl/public
cp examples/tetris/.sowa/{index.html,sowa.js,app.wasm} strona/impl/public/
compiler/target/release/sowa run strona
```

Adres: http://localhost:7777.

Sprawdzenie:

```sh
compiler/target/release/sowa check examples/tetris
compiler/target/release/sowa test examples/tetris
```

W testach okna nie ma, więc działają też na Linuksie.

## Czego nie ma

- Dźwięku. Sowa nie ma jeszcze takiego uprawnienia.
- Tabeli wyników. Punkty znikają po zamknięciu okna.
- Odkładania klocka na później.
- Oficjalnych zasad obracania. Klocek, który nie mieści się po obrocie, odsuwa się tylko w bok.
