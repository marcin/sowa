# Przykładowy projekt: tasman

Gra logiczna z 1995 roku, napisana wtedy w Turbo Pascalu 7 na DOS-a, a tu przepisana na Sowę. Tasman zbiera monety na planszy 10×10, ucieka przed spadającymi kamieniami, uważa na nitroglicerynę i szuka wyjścia. Gra działa w przeglądarce.

![Dwa ekrany gry: tytuł ułożony z desek i plansza 1 z Tasmanem, monetami, kamieniami i murem](widok.png)

Grafika jest taka sama co do punktu. Obrazki, plansze i czcionki to oryginalne pliki gry, a `sowa test` porównuje skróty 13 ekranów ze skrótami klatek oryginału z emulatora DOSBox-X ([docs/ekrany.md](docs/ekrany.md#porównanie-z-oryginałem)).

Przykład pokazuje:

- całą grę jako jedną funkcję: stan i klawisz na wejściu, nowy stan i polecenia dla ekranu na wyjściu ([src/game.sowa](src/game.sowa)),
- reguły, których przykłady to małe plansze narysowane znakami ([src/rules.sowa](src/rules.sowa), [tests/rules.sowa](tests/rules.sowa)),
- czytanie starych formatów plików: spakowanych obrazków, czcionek kreskowych i plansz ([docs/format-plikow.md](docs/format-plikow.md)),
- pliki gry wbudowane w program i osobny katalog, do którego gra może pisać, włączone w [sowa.toml](sowa.toml),
- stronę, która nie zna reguł: maluje punkty, gra dźwięki i wysyła klawisze ([impl/public/index.html](impl/public/index.html)).

## Uruchomienie

Potrzebny jest Rust (cargo). Z katalogu głównego repozytorium:

```sh
cargo build --release --manifest-path compiler/Cargo.toml
compiler/target/release/sowa run examples/tasman
```

Gra jest pod adresem http://127.0.0.1:3000. `sowa build examples/tasman` tworzy zwykły program `examples/tasman/.sowa/app_rs`, z grafiką i stroną w środku. Uruchamia się go w katalogu, w którym jest podkatalog `plansze`.

Sprawdzenie:

```sh
compiler/target/release/sowa check examples/tasman
compiler/target/release/sowa test examples/tasman
```

## Klawisze

| Gdzie | Klawisz | Co robi |
|---|---|---|
| tytuł | `S`, `I`, `E`, `F10` | gra, informacje, edytor, koniec |
| okno z kodem | `1`–`9` albo 7 liter | wybór planszy |
| plansza | strzałki | ruch i pchanie |
| plansza | `Esc` | od nowa |
| plansza | `F10` | tytuł |
| plansza | `Alt+F10` i trzy cyfry | inne spowolnienie |
| edytor | strzałki, `1`–`9`, spacja | kursor, wybór rzeczy, postawienie |
| edytor | `Alt+Z` | próba i zapis planszy |

`End` działa tak jak `F10`, a `Ctrl` tak jak `Alt`, bo przeglądarka albo system często zajmują te klawisze.

## Struktura

Człowiek czyta `sowa.toml`, `src/`, `tests/` i `docs/`.

```
tasman/
  sowa.toml            pliki gry, katalog na własne plansze, adres serwera
  src/
    api.sowa           odpowiedzi serwera
    game.sowa          kolejność ekranów i klawisze
    play.sowa          zegar, tempo, punkty, śmierć i wyjście
    rules.sowa         co spada, toczy się i wybucha
    level.sowa         plansze i ich plik
    screens.sowa       wygląd ekranów
    draw.sowa          polecenia dla ekranu
    text.sowa          napisy zamienione na punkty
    picture.sowa       obrazki z plików gry
    canvas.sowa        ekran w pamięci, do porównania z oryginałem
  impl/                kod tych funkcji
    dane/              oryginalne pliki gry i czcionki
    public/index.html  strona
  tests/               ekrany, przypadki brzegowe reguł, zapis planszy
  docs/                reguły, ekrany i formaty plików
  plansze/             własne plansze gracza
```

## Czym różni się od oryginału

- **Tempo jest stałe.** Oryginał działał tak szybko, jak umiał komputer ([docs/reguly.md](docs/reguly.md#tempo)).
- **Własne plansze są w osobnym pliku**, `plansze/tasman.etp`. Oryginał dopisywał je do pliku gry.
- **Klawisze nie mają przypadkowych zamienników.** W oryginale np. duże `D` działało jak `F10`, bo gra nie odróżniała klawiszy specjalnych od liter.
- **Przytrzymany klawisz nie zbiera się na zapas**, więc Tasman staje od razu po puszczeniu strzałki.
- **Po ekranie końcowym** dowolny klawisz zaczyna od początku, bo nie ma już DOS-a, do którego można wyjść.
