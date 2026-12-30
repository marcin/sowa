# Porównanie z Bloodem

[blooddoom](https://github.com/ilyasakin/blooddoom/tree/812402b08b3be67482c71e480f7e98488e7f8d77) to silnik Dooma napisany w języku [Blood](https://github.com/anomalyco/blood). Rysowanie w tym przykładzie jest z niego przepisane, więc oba programy wykonują tę samą pracę.

W skrócie:

- **Klatkę szybciej rysuje Blood**: 0,115 ms, a Sowa 0,144 ms po `sowa build` i 0,220 ms po `sowa build --native`.
- **Blood szybciej startuje i zużywa dużo mniej pamięci.**
- **Po zmianie w kodzie najszybciej gotowy program daje `sowa build --native`**: 0,04 s. Blood i `sowa build` potrzebują ok. 0,5 s, ale program w Bloodzie jest dużo większy.
- **W grze różnicy nie widać.** Przy 60 klatkach na sekundę na klatkę jest 16,7 ms.

## Co porównano

Kamera przechodzi stałą trasę po mapie E1M1 z Freedoom: 1458 klatek po 320×168 punktów, ze ścianami, podłogami, niebem i rzeczami. Oba programy czytają ten sam plik WAD i tę samą trasę.

W Bloodzie powstał do tego mały program [dane/pomiar.blood](../dane/pomiar.blood), który woła `render_frame_full` z `blooddoom`. Z tej funkcji usunięto jeden wiersz, rysowanie paska stanu, bo Sowa rysuje własny pasek poza pomiarem.

**Obraz jest identyczny.** Suma kolorów każdej z 1458 klatek jest w obu programach taka sama. Co setną sumę z Blooda sprawdza test w [tests/main.sowa](../tests/main.sowa).

## Szybkość programu

Apple M3 Ultra, 2026-12-30, Blood 0.0.26. Programy działały na przemian, po 9 razy z jednym i z pięcioma przejściami trasy; z różnicy median wychodzi czas klatki, a reszta to start. Na komputerze działały w tym czasie też inne programy. Każdy z mierzonych rysuje na jednym rdzeniu.

| | `sowa build` (Rust, domyślnie) | `sowa build --native` | Blood |
|---|---|---|---|
| jedna klatka | 0,144 ms | 0,220 ms | **0,115 ms** |
| start: wczytanie mapy i tekstur | 25 ms | 16 ms | **5 ms** |
| największe zużycie pamięci (3 próby) | 70–86 MB | 48–88 MB | **8–9 MB** |
| plik programu | 2,7 MB | 3,0 MB | **0,4 MB** |

Pamięć to „peak memory footprint” z `/usr/bin/time -l`. Plik programu w Sowie zawiera mapę (1,6 MB) i obsługę okna, a program w Bloodzie czyta mapę z dysku i okna nie ma.

W prawdziwym oknie gra z nagranym przejściem mapy szła w ok. 60 klatkach na sekundę i zajmowała ok. 6% jednego rdzenia.

## Budowanie

Mediana czasu całego polecenia. „Po zmianie” znaczy: zmieniona ta sama liczba w funkcji od jasności (9 prób). „Od zera” znaczy: usunięty katalog `.sowa` i cache Blooda (5 prób).

| | Sowa, po zmianie | Blood, po zmianie | Sowa, od zera | Blood, od zera |
|---|---|---|---|---|
| `sowa check`, `blood check` | **0,02 s** | 0,06 s | **0,02 s** | 0,50 s |
| `sowa build --native`, `blood build --dev` | **0,04 s** | 0,27 s | **0,03 s** | 0,82 s |
| `sowa build`, `blood build --release` | 0,49 s | **0,45 s** | 1,19 s | **0,97 s** |

**Te czasy nie są porównaniem jeden do jednego.** Gra w Sowie ma ok. 1800 wierszy kodu, a `blooddoom` ok. 13 700 bez testów, bo ma też potwory, broń, zapis gry i mapę z góry. To działa na korzyść Sowy.

`sowa test` trwa 3,5 s, bo testy rysują klatki trasy i przechodzą całą mapę bez kompilacji programu. Testów Blooda nie zmierzono: sprawdzają inny zakres.

## Jak powtórzyć

Sowa, z katalogu głównego repozytorium:

```sh
compiler/target/release/sowa build examples/doom
time examples/doom/.sowa/app_rs tour 1
time examples/doom/.sowa/app_rs tour 5
```

Blood: w `blooddoom` trzeba podmienić `cli/src/main.blood` na [dane/pomiar.blood](../dane/pomiar.blood) i usunąć wywołanie `draw_status_bar` z `render_frame_full` w `core/src/renderer.blood`. Potem:

```sh
blood build blooddoom.cli.main --release -o pomiar
time ./pomiar examples/doom/impl/data/e1m1.wad examples/doom/impl/data/route.txt 1
time ./pomiar examples/doom/impl/data/e1m1.wad examples/doom/impl/data/route.txt 5
```

Sumy klatek wypisują `app_rs sums 1` i `pomiar … 1 sums`.
