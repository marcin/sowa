# Przykładowy projekt: tetris

Tetris w prawdziwym oknie: kolorowe klocki, punkty, poziomy, podgląd następnego klocka i cień w miejscu, w którym klocek wyląduje. Działa na macOS, Linuksie, w przeglądarce, na iPhonie i na Androidzie. Gra się klawiszami, a palcem albo myszą przyciskami pod planszą. Słychać lądowanie klocka, usuwane wiersze i koniec gry.

![Okno gry: plansza z ułożonymi klockami, spadający klocek z cieniem na dole, a obok punkty, linie, poziom i następny klocek, a pod planszą pięć przycisków](assets/screenshot.png)

Przykład pokazuje:

- uprawnienie `Window`: obraz to zwykła lista kolorów, klawisze to teksty, a dotknięte miejsca to numery punktów obrazu ([impl/main.impl.sowa](impl/main.impl.sowa), cała pętla gry ma 11 wierszy),
- uprawnienie `Speaker`: dźwięk to lista próbek, a liczą go dwie funkcje bez uprawnień ([impl/sound.impl.sowa](impl/sound.impl.sowa)),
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

Na Linuksie okno potrzebuje biblioteki libX11, a na Waylandzie także XWayland. Dźwięk idzie przez libasound, a bez niej gra jest cicha. Zwykle wszystko to jest już w systemie.

Strzałki przesuwają i obracają klocek, spacja go upuszcza, Enter zaczyna nową grę po końcu, a Esc zamyka okno.

`sowa build examples/tetris` tworzy zwykły program `examples/tetris/.sowa/app_rs`, a z `--native` (tylko macOS na Apple Silicon) program `examples/tetris/.sowa/app`, bez rustc i w ok. 7 ms. Ile trwa jedna klatka, opisuje [docs/compilation.md](../../docs/compilation.md#okno-gra-tetris).

Ta sama gra w przeglądarce ([szczegóły](../../docs/browser.md#gra-w-oknie-i-na-stronie)). `strona` to [mały serwer w Sowie](../../docs/browser.md#serwer-strony-w-sowie), trzy krótkie pliki:

```sh
compiler/target/release/sowa build --target wasm examples/tetris
mkdir -p strona/impl/public
cp examples/tetris/.sowa/{index.html,sowa.js,app.wasm} strona/impl/public/
compiler/target/release/sowa run strona
```

Adres: http://localhost:7777.

Na iPhonie (macOS na Apple Silicon z Xcode, bez rustc). Gdy symulator jest włączony:

```sh
compiler/target/release/sowa build --target ios-simulator examples/tetris
xcrun simctl install booted examples/tetris/.sowa/ios/tetris.app
xcrun simctl launch booted app.sowa.tetris
```

Na Androidzie (macOS na Apple Silicon z Javą i Android SDK, bez rustc). Gdy emulator jest włączony albo telefon podłączony:

```sh
compiler/target/release/sowa build --target android examples/tetris
adb install -r examples/tetris/.sowa/android/tetris.apk
adb shell am start -n app.sowa.tetris/android.app.NativeActivity
```

Ikona aplikacji to [assets/icon.png](assets/icon.png).

Sprawdzenie:

```sh
compiler/target/release/sowa check examples/tetris
compiler/target/release/sowa test examples/tetris
```

W testach okna nie ma, więc działają też bez ekranu, np. na serwerze.

## Czego nie ma

- Muzyki i wyciszania. Grę ścisza się w systemie.
- Tabeli wyników. Punkty znikają po zamknięciu okna.
- Odkładania klocka na później.
- Oficjalnych zasad obracania. Klocek, który nie mieści się po obrocie, odsuwa się tylko w bok.
