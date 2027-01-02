# Szybkość

Pomiary Sowy na tle Blooda, Rusta i innych języków. Jak od razu pisać szybkie programy, mówi [optimizing-programs.md](optimizing-programs.md).

## Sowa i Blood

[Blood](https://github.com/anomalyco/blood) to nowy język kompilowany do kodu maszynowego, z naciskiem na szybkie budowanie. Trzy programy z jego repozytorium i silnik Dooma napisany w Bloodzie mają kopie w Sowie, więc da się porównać oba języki na tej samej pracy. **Sowa szybciej sprawdza, testuje i buduje, a jej serwer obsługuje więcej zapytań. Obraz w grze rysuje trochę szybciej i w tej samej pamięci. Na dużych plikach zwykle szybsza jest Sowa, tym wyraźniej, im większy plik**. Blood szybciej liczy wiersze w CSV z cudzysłowami, a na plikach do kilkudziesięciu MB wygrywa jeszcze kilka innych pomiarów. Sowa dzieli tam pracę między wiele rdzeni, a Blood domyślnie używa jednego i zużywa dużo mniej procesora, a przy CSV także pamięci. Z `--jobs 4` jego program do CSV liczy wiersze i statystyki [2–5 razy szybciej niż Sowa](../examples/bcsv/docs/comparison.md#skąd-wynik).

Gotowy program Sowa buduje na dwa sposoby: `sowa build` tłumaczy go na Rusta (domyślnie), a `sowa build --native` sam tworzy kod maszynowy, na razie tylko na macOS na Apple Silicon.

| | Sowa, `sowa build` (Rust, domyślnie) | Sowa, `sowa build --native` | Blood |
|---|---|---|---|
| **Praca nad kodem, po małej zmianie** | | | |
| testy konwertera Markdowna (`sowa test`, bez budowania) | **0,02 s** | **0,02 s** | 0,55 s |
| gotowy program: konwerter Markdowna | 0,45 s | **0,03 s** | 0,77 s |
| gotowy program: serwer zadań | 0,19 s | **0,007 s** | 1,3 s |
| **Serwer z bazą SQLite, zapytania na sekundę** | | | |
| lista 3 zadań w JSON-ie | **160 400** | 138 000 | 86 100 |
| lista 1000 zadań w JSON-ie | **6 330** | 2 770 | 3 150 |
| dodanie zadania | **75 300** | 73 600 | 18 700 |
| dodanie zadania, gdy oba tak samo zapisują na dysk | **75 300** | 73 600 | 48 100 |
| **Gra: mapa z Dooma, 320×168 punktów** | | | |
| narysowanie jednej klatki | **0,108 ms** | 0,195 ms | 0,115 ms |
| start | **4,6 ms** | 7,2 ms | 5,1 ms |
| pamięć | 8 MB | 8–9 MB | 8 MB |
| **Pliki** | | | |
| Markdown na HTML, 10 KB | 1,7 ms | 1,8 ms | 1,6 ms |
| Markdown na HTML, 1,9 MB | **6,2 ms** | 38 ms | 7,1 ms |
| Markdown na HTML, 30 MB | **47 ms** | 602 ms | 103 ms |
| nazwy kolumn z CSV, 560 MB | 2,0 ms | 2,2 ms | 1,9 ms |
| filtr po liczbie w CSV, 56 MB | **23 ms** | 216 ms | 34 ms |
| filtr po liczbie w CSV, 560 MB | **145 ms** | 2110 ms | 328 ms |
| filtr po liczbie w CSV z cudzysłowami, 532 MB | **312 ms** | 7380 ms | 534 ms |
| statystyki z CSV, 56 MB | 26 ms | 133 ms | **24 ms** |
| statystyki z CSV, 560 MB | **197 ms** | 1308 ms | 224 ms |
| statystyki z CSV z cudzysłowami, 532 MB | **236 ms** | 3560 ms | 255 ms |
| liczba wierszy CSV, 56 MB | 9 ms | 28 ms | **7,4 ms** |
| liczba wierszy CSV, 560 MB | 62 ms | 232 ms | 62 ms |
| liczba wierszy CSV z cudzysłowami, 532 MB | 108 ms | 1220 ms | **72 ms** |
| czas procesora przy statystykach, 56 MB, wszystkie rdzenie razem | 82 ms | 132 ms | **23 ms** |
| pamięć przy statystykach, 56 MB | 27 MB | 26 MB | **3 MB** |
| pamięć przy filtrze po liczbie, 560 MB | 70 MB | 42 MB | **3 MB** |

Długie pętle program po `sowa build` sam dzieli między rdzenie ([jak to działa](compilation.md#pętle-na-wielu-rdzeniach)). Pomiar był na komputerze z 28 rdzeniami. Na tym samym komputerze z 8 wątkami Markdown 1,9 MB trwa 7,1 ms, 30 MB 60 ms, a filtr i statystyki na 56 MB 24 i 25 ms. Z 4 wątkami jest to 8,4, 90, 36 i 30 ms, więc poza plikiem 30 MB Blood dorównuje albo wygrywa. W CSV z cudzysłowami Blood wygrywa już przy 8 wątkach: filtr na 532 MB trwa wtedy w Sowie 593 ms, a statystyki 334 ms. `--native` buduje najszybciej, ale pętli nie dzieli, więc na długich tekstach i listach program jest dużo wolniejszy.

Pełne porównania mówią też, co kopie robią inaczej niż oryginały, skąd biorą się różnice i jak powtórzyć pomiar:

- [bmd](../examples/bmd/docs/comparison.md): Markdown na HTML. Wynik identyczny bajt w bajt. Na plikach ok. 2 MB czasy są podobne: Sowa jest szybsza o 13% na pliku po angielsku i o 7% na pliku po polsku. Na 30 MB Sowa jest szybsza 2,2 raza. Wobec `--native` Blood jest szybszy 5–7 razy.
- [bcsv](../examples/bcsv/docs/comparison.md): pliki CSV. Oba programy czytają plik kawałkami i od razu wypisują wynik, więc plik i wynik mogą być większe niż pamięć. Na małych plikach, przy nazwach kolumn i przy liczbie wierszy na 560 MB czasy są podobne. Bez cudzysłowów na 560 MB Sowa wygrywa całą resztę, a na 56 MB filtry i wybór kolumn. Gdy w pliku są cudzysłowy, Sowa wygrywa filtry, a na 532 MB także wybór kolumn i statystyki. Liczbę wierszy Blood podaje wtedy 1,5–2 razy szybciej.
- [todobackend](../examples/todobackend/docs/comparison.md): serwer z SQLite, REST API i HTMX. Blood lepiej opisuje błędy w JSON-ie, jego baza zajmuje mniej miejsca i jest szybszy, gdy zadań jest ponad 180 tys., a od `--native` już przy 1000.
- [doom](https://github.com/sowalang/doom/blob/main/docs/porownanie.md): chodzenie po mapie z Dooma w oknie. Klatki identyczne co do punktu. Po `sowa build` gra rysuje je o 6% szybciej niż Blood, startuje o 10% szybciej i zajmuje tyle samo pamięci. Po `--native` rysuje 1,7 raza wolniej niż Blood. Przy 60 klatkach na sekundę obie wersje mają duży zapas.
- [compilation.md](compilation.md#pętla-zmiana--test): sześć małych programów i czas od zmiany do wyniku testu, także na tle Rusta.

Pomiary są z 30 grudnia 2026 (gra i pliki CSV z 31 grudnia), z Apple M3 Ultra i Blooda 0.0.26. Wszystko o konwerterze Markdowna jest z 2 stycznia 2027, z Sowy 0.3.4 i Blooda 0.0.30. Na Bloodzie 0.0.30 filtr po liczbie i statystyki na 560 MB oraz liczba wierszy z cudzysłowami trwają tyle samo co na 0.0.26.

## Serwer obok innych frameworków

Odpowiedzi na sekundę. Każdy serwer ma 4 rdzenie i odpowiada pustą treścią:

| Serwer | `GET /`, 64 poł. | `GET /`, 512 poł. | `POST /user`, 64 poł. | `POST /user`, 512 poł. |
|---|---|---|---|---|
| Elysia 1.4 (Bun 1.5) | 590 tys. | 690 tys. | 580 tys. | 690 tys. |
| Hyper, 4 procesy po jednym wątku | 570 tys. | 610 tys. | 570 tys. | 630 tys. |
| **Sowa, 4 procesy** | **560 tys.** | **630 tys.** | **550 tys.** | **620 tys.** |
| Axum, 4 procesy po jednym wątku | 520 tys. | 580 tys. | 520 tys. | 570 tys. |
| Fastify 5.12 (Node 24) | 270 tys. | 320 tys. | 270 tys. | 290 tys. |
| Hyper 1.13 (Rust) | 260 tys. | 360 tys. | 270 tys. | 370 tys. |
| Axum 0.8 (Rust) | 240 tys. | 310 tys. | 230 tys. | 320 tys. |
| **Sowa, jeden proces** | **160 tys.** | **190 tys.** | **150 tys.** | **190 tys.** |

- **Sowa odpowiada mniej więcej tak szybko jak Hyper i Axum podzielone na tyle samo procesów**, a wolniej niż Elysia. Cztery procesy ustawia [`processes = 4`](design.md#kilka-procesów-serwera) w `sowa.toml`.
- **Zwykły Axum i Hyper wypadają tu gorzej, niż powinny.** To jeden proces z kilkoma wątkami, a ten układ jest tu ok. 2 razy wolniejszy od tego samego programu podzielonego na procesy. Najpewniej dlatego, że w maszynie wirtualnej na Macu budzenie wątków jest drogie. W rankingu [web-frameworks](https://github.com/the-benchmarker/web-frameworks), mierzonym na zwykłym Linuksie, Axum jest prawie 3 razy szybszy od Fastify, a tutaj są podobnie szybkie. Nie wynika więc z tej tabeli, że Sowa jest od nich szybsza, ani które miejsce miałaby w rankingu.
- **Programy innych frameworków są z tego rankingu**, z ich ustawieniami. Tylko wiersze „4 procesy po jednym wątku” to nasza zmiana: ten sam program uruchomiony cztery razy na jednym porcie.
- **Pomiar jest z 2 stycznia 2027**, w układzie jak w rankingu: Linux w Dockerze na Apple M3 Ultra, serwer na 4 rdzeniach, a klient `zrk` na 12 innych. W tabeli jest środkowy wynik z 3 prób po 2 sekundy. Ten sam serwer daje w kolejnych próbach wyniki różne najwyżej o 15%.
- **To tylko koszt samego serwera.** Program, który pyta bazę, zależy głównie od bazy ([pomiar z SQLite](#sowa-i-blood)).

## Sowa i inne języki

Dwa programy z publicznych benchmarków, napisane w Sowie tak, żeby robiły to samo co ich odpowiedniki. **Na jednym wątku Sowa jest trochę wolniejsza od Rusta: o 4% przy liczeniu π, a przy podobnych wpisach o 9% na dużych danych i o 40% na małych.** Podobne wpisy znajduje 2–3 razy szybciej niż Swift, ponad 3 razy szybciej niż Bun i ok. 7–11 razy szybciej niż Node.

**Liczenie π ze wzoru Leibniza**, z benchmarku [speed-comparison](https://github.com/niklas-heer/speed-comparison). Jedna pętla na liczbach `Float`, czas całego programu od startu do końca:

| Język | 1 mld kroków |
|---|---:|
| C | 257 ms |
| Java | 637 ms |
| Rust | 736 ms |
| **Sowa** | **762 ms** |
| Node | 953 ms |
| Bun | 1064 ms |
| Python | 30 s |
| Ruby | 46 s |

**Pięć najbardziej podobnych wpisów dla każdego wpisu**, z benchmarku [related_post_gen](https://github.com/zupat/related_post_gen). Listy, słownik i pętle w pętli, samo liczenie bez czytania i zapisu JSON-a, na jednym wątku:

| Język | 5 tys. | 20 tys. | 60 tys. |
|---|---:|---:|---:|
| Rust | 8,7 ms | 110 ms | 952 ms |
| C | 9,0 ms | 114 ms | 982 ms |
| **Sowa** | **12,2 ms** | **127 ms** | **1038 ms** |
| Swift | 23,7 ms | 372 ms | 2918 ms |
| Bun | 40,0 ms | 545 ms | 5050 ms |
| Node | 82,0 ms | 873 ms | 11 s |
| Python | 617 ms | 9570 ms | – |
| Ruby | 1495 ms | 24 s | – |

Te same dane na wszystkich rdzeniach. Program w Sowie jest ten sam, a w Ruście to osobna wersja, `rust_con`:

| Język | 5 tys. | 20 tys. | 60 tys. |
|---|---:|---:|---:|
| Rust | 2,3 ms | 8,0 ms | 48,3 ms |
| **Sowa** | **4,2 ms** | **15,8 ms** | **76,9 ms** |

- **C liczy π szybciej, bo ma w ustawieniach benchmarku `-fassociative-math`.** Kompilator może wtedy zmienić kolejność dodawania i liczyć kilka wyrazów naraz. Rust i Sowa dodają dokładnie w tej kolejności, co w kodzie.
- **Na wszystkich rdzeniach Rust jest 1,6–2 razy szybszy.** Sowa przygotowuje dane na jednym wątku, a pętlę dzieli tylko na 20 szybkich rdzeni z 28.
- **Swift nie ma wyniku w pierwszej tabeli**, bo jego program liczy π inaczej niż pozostałe.
- **Programy w innych językach są z tych benchmarków, bez zmian i z ich ustawieniami.** Wynik Sowy w drugim programie jest taki sam jak wynik Rusta, bajt w bajt. Dane generujemy sami, według tego samego opisu.
- **Pomiar jest z 2 stycznia 2027**, z Apple M3 Ultra (28 rdzeni), po `sowa build`. W tabelach są mediany: z 3 prób dla π, a dla wpisów z 5 (Sowa, C, Rust) albo 3 (Swift, Node, Bun). Python, Ruby i największe dane w Swifcie, Node i Bunie to jedna próba. Trzy pełne pomiary po kolei różniły się zwykle o mniej niż 5%, a najwięcej, o 11–17%, w C przy π, w Rubym i Pythonie oraz w Ruście przy 2 ms.
- **Wersje:** Rust 1.100.0, clang 17, Java 24.0.2, Swift 6.2.4, Node 22.23.5, Bun 1.4.3, Python 3.15.2, Ruby 3.4.7.

Programy są w [examples/benchmarks](../examples/benchmarks/), a pomiar powtarza `tools/benchmarks/run.sh`. Pobiera programy w innych językach i pomija te języki, których nie ma na komputerze.

## Sowa i Rust pisany ręcznie

Program w Sowie kompiluje się do Rusta. Kompilator zna typy w kompilacji. Wartość czytaną ostatni raz przenosi zamiast ją klonować, więc `map` i `with` zmieniają listę i rekord w miejscu, jak w Koka, Lean i Roc.

[examples/ttfx_decrypt](../examples/ttfx_decrypt/) robi dokładnie tę samą pracę co ttfx, czyli Rust pisany ręcznie. Wejście to 60 wierszy tekstu, a wynik 1664 klatki, razem 44 MB wyjścia (macOS, Apple Silicon, mediana z 5 uruchomień):

| Program | Czas | RAM |
|---|---|---|
| ttfx (Rust pisany ręcznie) | 59 ms | 28 MB |
| Sowa → Rust | 53 ms | 14 MB |

Na wejściu 4 razy większym Sowa → Rust jest ok. 12% wolniejsza od ttfx. Szczegóły, zgodność bajt w bajt i sposób powtórzenia pomiaru są w [comparison.md](../examples/ttfx_decrypt/docs/comparison.md).

[examples/ttfx_decrypt_fast](../examples/ttfx_decrypt_fast/) daje to samo wyjście, ale w każdej klatce przelicza tylko wiersze w trakcie sceny, a tekst składa tylko ze zmienionych wierszy. W Ruście liczy 60 wierszy w 41 ms zamiast 55 ms (ttfx), a 180 wierszy w 130 ms zamiast 213 ms, czyli ok. 1,3–1,6 raza szybciej. Szczegóły są w [comparison.md](../examples/ttfx_decrypt_fast/docs/comparison.md).

Porównanie z Bloodem jest [wyżej](#sowa-i-blood).

## Czy zmiana w kompilatorze nie spowalnia programów

CI sprawdza to w każdym PR, który zmienia kompilator. U siebie uruchamia się to samo:

```
tools/speed/run.sh
```

Skrypt buduje dwa kompilatory: z miejsca, w którym gałąź odeszła od `main`, i z bieżącego katalogu. Oba kompilują te same programy, w wersji sprzed zmiany. Porównywana jest liczba instrukcji procesora na jednym wątku. Czas tego samego programu waha się o 3–19%, a liczba instrukcji zwykle o mniej niż 0,5%.

| Co jest mierzone | W raporcie | PR nie przechodzi |
|---|---|---|
| programy `ciezki_*` z [compiler/tests/natywny](../compiler/tests/natywny/), `bmd`, `bcsv stats`, `bcsv filter` i `ttfx_decrypt` | od 1% | powyżej 3% |
| `sowa check` i `sowa test` na kompilatorze w Sowie | od 2% | powyżej 5% |
| czas `bmd` i `bcsv stats` na wszystkich rdzeniach | powyżej 1,5 raza | powyżej 1,5 raza |

- **Program z przykładów działa na danych w dwóch wielkościach.** Gdy na dwa razy większych liczba instrukcji rośnie wyraźnie szybciej niż wcześniej, raport o tym mówi. Tak widać nową pętlę w pętli albo kopiowanie listy.
- **Czas ma wykryć tylko pętlę, która przestała się dzielić między rdzenie**, bo liczba instrukcji tego nie pokazuje.
- **Komentarz w PR jest tylko wtedy, gdy coś się zmieniło**, także na lepsze.
- **`--native` jest mierzone tylko na macOS na Apple Silicon**, więc CI go nie sprawdza. Po zmianie w `compiler/src/native/` uruchom skrypt u siebie.
- **Nowy program do pomiaru** to katalog `ciezki_…` w `compiler/tests/natywny`. Liczy się od następnego PR, bo kod programów jest sprzed zmiany.
- **Kilka małych spowolnień może się złożyć w duże.** Z dłuższym okresem porównuje `tools/speed/run.sh --base COMMIT`.

Dlaczego tak: [rationale-2027.md](rationale-2027.md#czy-zmiana-w-kompilatorze-nie-spowalnia-programów-2027-01-01).
