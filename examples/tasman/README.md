# Przykładowy projekt: tasman

Gra logiczna z 1995 roku, napisana wtedy w Turbo Pascalu 7 na DOS-a, a tu przepisana na Sowę. Tasman zbiera monety na planszy 10×10, ucieka przed spadającymi kamieniami, uważa na nitroglicerynę i szuka wyjścia. Gra działa w oknie na macOS i w przeglądarce.

![Dwa ekrany gry: tytuł ułożony z desek i plansza 1 z Tasmanem, monetami, kamieniami i murem](screenshot.png)

Grafika jest taka sama co do punktu. Obrazki i plansze to oryginalne pliki gry, litery są przepisane do własnego formatu ([docs/file-formats.md](docs/file-formats.md#czcionki)), a `sowa test` porównuje skróty 13 ekranów ze skrótami klatek oryginału z emulatora DOSBox-X ([docs/screens.md](docs/screens.md#porównanie-z-oryginałem)). Dźwięk to ta sama fala, którą Turbo Pascal wysyłał do głośnika w komputerze ([docs/screens.md](docs/screens.md#dźwięk)).

Przykład pokazuje:

- całą grę jako jedną funkcję: stan i klawisz na wejściu, nowy stan i polecenia dla ekranu na wyjściu ([src/game.sowa](src/game.sowa)),
- reguły, których przykłady to małe plansze narysowane znakami ([src/rules.sowa](src/rules.sowa), [tests/rules.test.sowa](tests/rules.test.sowa)),
- czytanie starych formatów plików: spakowanych obrazków, czcionek kreskowych i plansz ([docs/file-formats.md](docs/file-formats.md)),
- pliki gry wbudowane w program i osobny katalog, do którego gra może pisać, włączone w [sowa.toml](sowa.toml),
- pokaz w oknie bez zegara, liczony klatkami ([src/playback.sowa](src/playback.sowa)),
- dźwięk policzony zwykłą funkcją, próbka po próbce ([src/sound.sowa](src/sound.sowa)).

## Uruchomienie

Potrzebny jest Rust (cargo). Z katalogu głównego repozytorium:

```sh
cargo build --release --manifest-path compiler/Cargo.toml
compiler/target/release/sowa run examples/tasman
```

Otworzy się okno z grą. `sowa build examples/tasman` tworzy zwykły program `examples/tasman/.sowa/app_rs`, z grafiką w środku. Uruchamia się go w katalogu, w którym jest podkatalog `boards`.

Ta sama gra w przeglądarce ([szczegóły](../../README.md#gra-w-oknie-i-na-stronie)). `strona` to [mały serwer w Sowie](../../README.md#serwer-strony-w-sowie), trzy krótkie pliki:

```sh
compiler/target/release/sowa build --target wasm examples/tasman
mkdir -p strona/impl/public
cp examples/tasman/.sowa/{index.html,sowa.js,app.wasm} strona/impl/public/
compiler/target/release/sowa run strona
```

Adres: http://localhost:7777. Plansza z edytora zostaje w pamięci przeglądarki.

Sprawdzenie:

```sh
compiler/target/release/sowa check examples/tasman
compiler/target/release/sowa test examples/tasman
```

## Klawisze

| Gdzie | Klawisz | Co robi |
|---|---|---|
| tytuł | `S`, `I`, `E`, `Tab` | gra, informacje, edytor, koniec |
| okno z kodem | `1`–`9` albo 7 liter | wybór planszy |
| plansza | strzałki | ruch i pchanie |
| plansza | `Esc` | od nowa |
| plansza | `Tab` | tytuł |
| plansza | `Option+Tab` i trzy cyfry | inne spowolnienie |
| edytor | strzałki, `1`–`9`, spacja | kursor, wybór rzeczy, postawienie |
| edytor | `Option+Z` | próba i zapis planszy |

`Tab` zastępuje `F10` z oryginału, bo okno w Sowie nie podaje klawiszy funkcyjnych. `Control` działa tak jak `Option`.

## Struktura

Człowiek czyta `sowa.toml`, `src/`, `tests/` i `docs/`.

```
tasman/
  sowa.toml            pliki gry i katalog na własne plansze
  src/
    main.sowa          okno, głośnik i pliki
    playback.sowa      klatki, klawisze i pauzy
    game.sowa          kolejność ekranów i klawisze
    play.sowa          zegar, tempo, punkty, śmierć i wyjście
    rules.sowa         co spada, toczy się i wybucha
    level.sowa         plansze i ich plik
    screens.sowa       wygląd ekranów
    draw.sowa          polecenia dla ekranu
    text.sowa          napisy zamienione na punkty
    picture.sowa       obrazki z plików gry
    canvas.sowa        ekran w pamięci i obraz dla okna
    sound.sowa         głośnik z komputera PC
  impl/                kod tych funkcji
    data/              oryginalne pliki gry i trzy kroje pisma
  tests/               ekrany, przypadki brzegowe reguł, zapis planszy
  docs/                reguły, ekrany i formaty plików
  boards/              własne plansze gracza
```

## Czym różni się od oryginału

- **Tempo jest stałe.** Oryginał działał tak szybko, jak umiał komputer ([docs/rules.md](docs/rules.md#tempo)).
- **Własne plansze są w osobnym pliku**, `boards/tasman.etp`. Oryginał dopisywał je do pliku gry.
- **Klawisze nie mają przypadkowych zamienników.** W oryginale np. duże `D` działało jak `F10`, bo gra nie odróżniała klawiszy specjalnych od liter.
- **Przytrzymana strzałka nie zbiera się na zapas**, więc Tasman staje od razu po puszczeniu strzałki.
- **Dźwięk nie zależy od obudowy.** Słychać samą falę prostokątną, bez brzmienia małego głośnika z 1995 roku.
