# Porównanie z Bloodem

[blooddoom](https://github.com/ilyasakin/blooddoom/tree/812402b08b3be67482c71e480f7e98488e7f8d77) to silnik Dooma napisany w języku [Blood](https://github.com/anomalyco/blood). Rysowanie w tym przykładzie jest z niego przepisane, więc oba programy wykonują tę samą pracę.

W skrócie:

- **Gotowa gra (`sowa build`) jest trochę szybsza od Blooda.** Klatkę rysuje w 0,108 ms, a Blood w 0,115 ms, startuje w 4,6 ms wobec 5,1 ms i zajmuje tyle samo pamięci, ok. 8 MB.
- **`sowa build --native` rysuje klatkę 1,7 raza wolniej od gotowego programu w Bloodzie**, ale ponad 3 razy szybciej niż Blood zbudowany do pracy nad kodem (`--dev`).
- **Po zmianie w kodzie najszybciej gotowy program daje `sowa build --native`**: 0,03 s. Blood i `sowa build` potrzebują 0,4–0,5 s, ale program w Bloodzie jest dużo większy.
- **W grze różnicy nie widać.** Przy 60 klatkach na sekundę na klatkę jest 16,7 ms.

## Co porównano

Kamera przechodzi stałą trasę po mapie E1M1 z Freedoom: 1458 klatek po 320×168 punktów, ze ścianami, podłogami, niebem i rzeczami. Oba programy czytają ten sam plik WAD i tę samą trasę.

W Bloodzie powstał do tego mały program [data/benchmark.blood](../data/benchmark.blood), który woła `render_frame_full` z `blooddoom`. Z tej funkcji usunięto jeden wiersz, rysowanie paska stanu, bo Sowa rysuje własny pasek poza pomiarem.

**Obraz jest identyczny.** Suma kolorów każdej z 1458 klatek jest w obu programach taka sama. Co setną sumę z Blooda sprawdza test w [tests/main.test.sowa](../tests/main.test.sowa).

## Szybkość programu

Apple M3 Ultra, 2026-12-31, Blood 0.0.26. Programy działały na przemian, po 15 razy z jednym i z pięcioma przejściami trasy; z różnicy median wychodzi czas klatki. Start to mediana z 25 uruchomień, w których program tylko wczytuje mapę i tekstury. Na komputerze działały w tym czasie też inne programy. Każdy z mierzonych rysuje na jednym rdzeniu.

| | `sowa build` (Rust, domyślnie) | `sowa build --native` | Blood (`--release`) |
|---|---|---|---|
| jedna klatka | **0,108 ms** | 0,195 ms | 0,115 ms |
| cykle procesora na klatkę | **406 tys.** | 734 tys. | 432 tys. |
| start: wczytanie mapy i tekstur | **4,6 ms** | 7,2 ms | 5,1 ms |
| pamięć (najmniej–najwięcej z 30 prób) | 7,9–8,5 MB | 8,2–8,8 MB | 8,4–8,5 MB |
| plik programu | 2,7 MB | 3,1 MB | **0,4 MB** |

Blood zbudowany z `--dev` rysuje klatkę w ok. 0,67 ms (jeden pomiar).

Pamięć to „peak memory footprint” z `/usr/bin/time -l`. Plik programu w Sowie zawiera mapę (1,6 MB) i obsługę okna, a program w Bloodzie czyta mapę z dysku i okna nie ma. Pomiar w Sowie też okna nie otwiera; prawdziwa gra dolicza do startu i pamięci to, co bierze macOS.

**Jedna rzecz działa na korzyść Sowy.** Blood w każdej klatce szuka, w której części mapy stoi każda rzecz, żeby wiedzieć, jak ją oświetlić. Sowa zapisuje to przy rzeczy (`Sprite.sector`) i nie szuka od nowa.

### Skąd ta zmiana

Dzień wcześniej ta sama gra w Sowie rysowała klatkę w 0,144 ms, startowała w 25 ms i zajmowała 70–86 MB. Pomogły:

- kompilator, który sprawdza zakres liczników raz przed pętlą, a przepisanie kawałka listy zamienia na jedno kopiowanie ([jak to działa](../../../docs/kompilacja.md#pętle-po-listach)),
- rosnące listy, które biorą miejsce zwolnione wcześniej przez program, zamiast prosić system o nowe; to stąd brały się dziesiątki megabajtów,
- okno, które ładuje się dopiero przy pierwszym obrazie,
- w samej grze: granice kolumn w `Bytes`, czyli po jednym bajcie zamiast ośmiu, i miejsce na wszystkie tekstury przygotowane raz.

W prawdziwym oknie gra z nagranym przejściem mapy szła w ok. 60 klatkach na sekundę, zajmowała ok. 6% jednego rdzenia i 34 MB pamięci. Różnica wobec tabeli to okno macOS.

## Budowanie

Mediana czasu całego polecenia. „Po zmianie” znaczy: zmieniona ta sama liczba w funkcji od jasności (7 prób). „Od zera” znaczy: usunięty katalog `.sowa` i cache Blooda (4 próby).

| | Sowa, po zmianie | Blood, po zmianie | Sowa, od zera | Blood, od zera |
|---|---|---|---|---|
| `sowa check`, `blood check` | **0,02 s** | 0,05 s | **0,02 s** | 0,47 s |
| `sowa build --native`, `blood build --dev` | **0,03 s** | 0,24 s | **0,03 s** | 0,79 s |
| `sowa build`, `blood build --release` | 0,48 s | **0,41 s** | 1,14 s | **0,91 s** |

**Te czasy nie są porównaniem jeden do jednego.** Gra w Sowie ma ok. 1900 wierszy kodu, a `blooddoom` ok. 13 700 bez testów, bo ma też potwory, broń, zapis gry i mapę z góry. To działa na korzyść Sowy.

`sowa test` trwa 2,4 s, bo testy rysują klatki trasy i przechodzą całą mapę bez kompilacji programu. Testów Blooda nie zmierzono: sprawdzają inny zakres.

## Jak powtórzyć

Sowa, z katalogu głównego repozytorium:

```sh
compiler/target/release/sowa build examples/doom
time examples/doom/.sowa/app_rs tour 1
time examples/doom/.sowa/app_rs tour 5
time examples/doom/.sowa/app_rs start   # nieznany argument: tylko wczytanie i komunikat
```

Blood: w `blooddoom` trzeba podmienić `cli/src/main.blood` na [data/benchmark.blood](../data/benchmark.blood) i usunąć wywołanie `draw_status_bar` z `render_frame_full` w `core/src/renderer.blood`. Potem:

```sh
blood build blooddoom.cli.main --release -o pomiar
time ./pomiar examples/doom/impl/data/e1m1.wad examples/doom/impl/data/route.txt 1
time ./pomiar examples/doom/impl/data/e1m1.wad examples/doom/impl/data/route.txt 5
time ./pomiar examples/doom/impl/data/e1m1.wad examples/doom/impl/data/route.txt 0
```

Sumy klatek wypisują `app_rs sums 1` i `pomiar … 1 sums`.
