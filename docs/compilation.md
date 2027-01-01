# Kompilacja

Jak dziś Sowa zamienia się w działający program, ile to trwa i jakie są inne drogi. Wszystkie pomiary zrobiono na macOS (Apple Silicon) na przykładach [fakturownia_web](../examples/fakturownia_web/) i [ttfx_decrypt](../examples/ttfx_decrypt/).

## Cztery drogi dziś

```
.sowa ─ lexer → parser → check ─┬─ vm.rs         → domknięcia w pamięci, od razu działa
                                ├─ codegen_rs.rs → .sowa/app_rs.d/ → rustc (LLVM) → .sowa/app_rs
                                ├─ native/       → kod maszynowy: w pamięci (run) albo .sowa/app (--native)
                                └─ codegen.rs    → .sowa/app.js   → Bun (--bun)
```

| | bez rustc (w pracy) | Rust (wydanie) | własny kompilator (nowość) | JS dla Buna (Deprecated) |
|---|---|---|---|---|
| polecenie | `sowa test`, `run` | `sowa build`, `test --release`, `run --release` | `run --native`, `build --native` | to samo z `--bun` |
| kompilacja | w pamięci, milisekundy | generowanie Rusta i rustc: po zmianie 0,2–0,4 s, od zera 0,3–1,0 s | milisekundy: hello 3 ms, bmd 24 ms | tylko generowanie JS, ok. 10 ms |
| program | średni: ciężkie obliczenia do ok. 10 razy wolniej niż po rustc | szybki: 50 ms, 14 MB (ręcznie pisany ttfx: 56 ms, 28 MB) | szybki: w pomiarach niżej zwykle od 0,7 do 1,9 czasu programu po rustc, na długiej liście w serwerze do 4,7, a na dużych plikach, gdzie program po rustc dzieli pętle między rdzenie, 4–23 | wolny: ttfx_decrypt 2,48 s, 406 MB |
| do czego | pętla „zmiana → wynik”, testy mutacyjne | wydanie, pomiary, długie testy | szybki program bez czekania na rustc; tylko macOS na Apple Silicon | przestarzały, bez nowych funkcji języka |

Wszystkie drogi dają to samo: te same wyniki testów i te same komunikaty, a obie drogi przez Rusta także te same wylosowane przypadki. Bun losuje `property` inaczej, warunków wyniku na losowych danych nie sprawdza i nie zna `--cases`. W ttfx_decrypt wyjście z każdej drogi jest identyczne z ttfx bajt w bajt.

Znany wyjątek to rekurencja bez końca. Bez rustc, także z `--native`, kończy się błędem programu „zbyt głęboka rekurencja”, a po rustc przepełnieniem stosu: na macOS z tym samym komunikatem, a na Linuksie i w programach z `Server`, `Files` albo `ExecutableFiles` z komunikatem systemu. Przepada wtedy tekst, który program wypisał, a który czekał jeszcze w buforze. Gdy taką rekurencję wywołają losowe dane, `sowa test --release` nie poda, dla której funkcji i jakich danych, a `sowa test` poda. Oba programy mają 512 MB stosu, więc rekurencja, która mieści się w `sowa run`, mieści się też w gotowym programie (sprawdzone na 100 000 poziomów).

Bez rustc program działa na runtime wkompilowanym w `sowa`. Przy rustc ten sam runtime jest gotową biblioteką, także wbudowaną w `sowa`, w trzech odmianach: `unwind` dla programów z `Server`, `abort` dla pozostałych i `mini` dla programów na macOS bez `Server`, `Files` i `ExecutableFiles`, które nie zawierają biblioteki standardowej Rusta. Każda funkcja Sowy to osobny plik Rusta, a rustc (`-O -C incremental`) pamięta wynik dla każdego pliku i po zmianie kompiluje tylko to, co się zmieniło. Gdy `rustc` ma inną wersję niż ta, którą zbudowano `sowa`, pierwsze budowanie w projekcie trwa ok. 3 s dłużej, bo kompiluje runtime. Program nie zawiera nazw funkcji; do profilowania zostawia je `SOWA_SYMBOLS=1`. Szczegóły są w [compiler/README.md](../compiler/README.md). Szybkość programu zależy od kodu, który generuje Sowa: typy Rusta, przenoszenie ostatniego odczytu i zmiana w miejscu. Opis jest w [comparison.md z ttfx_decrypt](../examples/ttfx_decrypt/docs/comparison.md#skąd-wynik).

## Pętla „zmiana → test”

Dziś (Apple M3 Ultra, 2026-12-27, całe polecenie `sowa`, mediana):

| Polecenie | fakturownia_web | invoices | ttfx_decrypt | ttfx_decrypt_fast |
|---|---|---|---|---|
| `sowa test` | **0,010 s** | **0,007 s** | **0,004 s** | **0,004 s** |
| `sowa test --release` | 0,47 s | 0,31 s | 0,30 s | 0,31 s |
| `sowa build` | 0,25 s | 0,23 s | 0,19 s | 0,35 s |
| `sowa test --mutate`, wszystkie mutanty | 0,06 s | 0,04 s | 2,1 s | 2,1 s |

W ttfx_decrypt i ttfx_decrypt_fast mutacje trwają 2 s, bo kilka mutantów wpada w pętlę bez końca i czeka na limit czasu.

**Porównanie z Rustem i Blood.** Ten sam wygenerowany program w trzech językach: N razy rekord, trzy funkcje i test. Po zmianie jednej funkcji mierzony jest czas całego polecenia (mediana z 7 dla N = 100 i z 5 dla N = 1000; rustc 1.100, [Blood](https://github.com/anomalyco/blood) 0.0.23, każdy w domyślnym trybie do pracy, z własnym cache):

| Polecenie | N = 100, od zera | N = 100, po zmianie | N = 1000, od zera | N = 1000, po zmianie |
|---|---|---|---|---|
| `sowa test` | 0,01 s | **0,01 s** | 0,06 s | **0,06 s** |
| `blood test` | 1,31 s | 0,33 s | 3,18 s | 0,59 s |
| `cargo test --lib` | 0,48 s | 0,35 s | 1,53 s | 0,92 s |
| `sowa check` | 0,01 s | 0,02 s | 0,04 s | 0,05 s |
| `blood check` | 0,12 s | 0,08 s | 0,35 s | 0,22 s |
| `cargo check` | 0,08 s | 0,06 s | 0,37 s | 0,18 s |

Porównanie dotyczy czasu do wyniku, a nie szybkości programu: Rust i Blood dają tu kod maszynowy, a `sowa test` nie. Testy były krótkie. Przy długich obliczeniach przewaga maleje, a potem lepsze jest `--release`. To też prosty kod: bez generyków, makr i bibliotek, na których rustc traci najwięcej czasu.

Sowa nie ma cache między uruchomieniami: za każdym razem czyta i sprawdza cały projekt. Projekt z 91 tys. linii (200 kopii `compiler/tests/zgodnosc`, 19 600 testów) daje wynik w 0,8 s, z czego samo sprawdzenie to ok. 0,3 s.

**Ile kosztuje brak rustc** (sześć małych programów, każdy obciąża jedną rzecz; czas działania, bez kompilacji przez rustc; mediana z 15, a dla `sowa run` z 3 uruchomień):

| Program | `sowa run` | `sowa build` | Blood `--release` |
|---|---|---|---|
| liczby: pętle na `Int` | 676 ms | **66 ms** | 69 ms |
| rekurencja: dużo krótkich wywołań | 184 ms | 23 ms | **19 ms** |
| rekordy: lista rekordów, `map`, `filter`, sortowanie | 82 ms | **16 ms** | 39 ms |
| słowa: podział tekstu 1,9 MB i liczenie | 160 ms | **30 ms** | 35 ms |
| csv: składanie i czytanie tekstu | 164 ms | **45 ms** | 51 ms |
| wyrażenia: rekurencyjna unia | 77 ms | **8 ms** | 12 ms |

Rekurencja jest wolniejsza niż w Bloodzie, bo każde wywołanie może zwrócić błąd programu, a każde działanie sprawdza zakres `Int`. Programy napisano tylko do tego pomiaru, w obu językach tak samo, i nie ma ich w repozytorium. W wyrażeniach Sowa zajmuje więcej pamięci (6,5 wobec 4,8 MB), w pozostałych tyle samo albo mniej.

## Własny kompilator: `--native`

`sowa run --native` i `sowa build --native` same tworzą kod maszynowy, bez rustc i bez linkera. Gotowy runtime leży w `sowa` jako szablon programu, a kompilator dopisuje do niego kod i dane oraz podpisuje całość. Rust jest potrzebny tylko do zbudowania samego `sowa`.

To nowość, więc jest opcjonalna. Działa na razie tylko na macOS na Apple Silicon, a gdzie indziej kończy się komunikatem. Programu, którego generator jeszcze nie umie skompilować, nie odrzuca: wypisuje uwagę z powodem i robi to samo co bez `--native`. Wszystkie programy z `examples/` umie.

Czas całego polecenia (Apple M3 Ultra, mediana):

| Polecenie | fakturownia_web | invoices | todobackend | bmd |
|---|---|---|---|---|
| `sowa build --native` (2026-12-30) | **0,010 s** | **0,008 s** | **0,006 s** | **0,024 s** |
| `sowa build`, po zmianie | 0,25 s | 0,23 s | 0,20 s | 0,42 s |

Nowy plik programu macOS sprawdza przy pierwszym uruchomieniu, co trwa ok. 0,5 s, także po rustc i w Bloodzie. `sowa run --native` kompiluje w pamięci i nie tworzy pliku, więc tego nie ma. Plik jest większy: najmniejszy program ma 532 KB, a bmd 995 KB zamiast 666 KB.

Sześć małych programów, każdy obciąża jedną rzecz (Apple M3 Ultra, 2026-12-30, mediana z 9). Czas `sowa run --native` obejmuje kompilację, pozostałe kolumny tylko działanie gotowego programu:

| Program | `sowa run --native` | `sowa build --native` | `sowa build` | Blood `--release` |
|---|---|---|---|---|
| liczby: pętle na `Int` | 63 ms | 61 ms | **60 ms** | 65 ms |
| rekurencja: dużo krótkich wywołań | 15,9 ms | **14,4 ms** | 20,1 ms | 16,5 ms |
| rekordy: lista rekordów, `map`, `filter`, sortowanie | 18,7 ms | 16,0 ms | **13,5 ms** | 31,3 ms |
| słowa: podział tekstu 1,9 MB i liczenie | 30,7 ms | 28,0 ms | **27,1 ms** | 31,9 ms |
| csv: składanie i czytanie tekstu | 48,3 ms | **39,3 ms** | 39,5 ms | 42,2 ms |
| wyrażenia: rekurencyjna unia | 9,4 ms | 7,2 ms | **5,8 ms** | 8,9 ms |

W wierszu „liczby” podane są najkrótsze czasy, bo mediany z tego przebiegu zaburzyło obciążenie komputera. Programy napisano tylko do tego pomiaru, w obu językach tak samo, i nie ma ich w repozytorium. W słowach i wyrażeniach Sowa zajmuje więcej pamięci (26 wobec 22 MB i 7 wobec 5 MB), w pozostałych tyle samo albo mniej.

Większe programy z `examples/`, które dużo pracują na tekście, są po rustc szybsze:

| Program | `sowa build --native` | `sowa build` |
|---|---|---|
| ttfx_decrypt, 60 wierszy | 65 ms | **38 ms** |
| ttfx_decrypt_fast, 60 wierszy | 41 ms | **29 ms** |
| bmd, 1,9 MB Markdownu | 36 ms | **7,1 ms** |
| bcsv, `stats` na 56 MB | 133 ms | **26 ms** |

W bmd i bcsv program po rustc [dzieli pętle między rdzenie](#pętle-na-wielu-rdzeniach), a po `--native` nie. Na jednym rdzeniu (`SOWA_THREADS=1`) byłoby to 18 i 62 ms.

Największa różnica jest w serwerze todobackend, gdy lista ma 1000 zadań: odhaczenie jednego trwa po `--native` 3–5 razy dłużej niż po rustc. Przy kilku zadaniach oba programy są podobnie szybkie. Porównania z Bloodem: [bmd](../examples/bmd/docs/comparison.md), [bcsv](../examples/bcsv/docs/comparison.md), [todobackend](../examples/todobackend/docs/comparison.md).

## Kompilator w Sowie

[compiler-sowa](../compiler-sowa/docs/compiler.md) to drugi kompilator, napisany w Sowie. Umie `check` i `build`, na razie tylko na macOS na Apple Silicon. Buduje sam siebie, a programy z niego są takie same co do bajtu jak po `sowa build --native`, więc działają tak samo szybko. Wolniejsza jest tylko kompilacja.

Czas całego polecenia (Apple M3 Ultra, 2026-12-30, najkrótszy z 9, a dla `compiler-sowa` z 3 uruchomień):

| Projekt | wiersze `.sowa` | `check`, w Sowie | `check`, w Ruście | `build`, w Sowie | `build --native`, w Ruście |
|---|---|---|---|---|---|
| hello | 30 | 0,003 s | 0,002 s | 0,008 s | **0,003 s** |
| todobackend | 291 | 0,004 s | 0,003 s | 0,025 s | **0,006 s** |
| invoices | 472 | 0,006 s | 0,005 s | 0,030 s | **0,008 s** |
| bmd | 4474 | 0,013 s | 0,010 s | 0,114 s | **0,024 s** |
| compiler-sowa | 24 304 | **0,138 s** | 0,169 s | 1,02 s | **0,33 s** |

Przy budowaniu samego siebie kompilator w Sowie zajmuje 400 MB pamięci, a w Ruście 80 MB.

`check` w Sowie nie sprawdza dowodów (`proof`), a w Ruście sprawdza. Z tych projektów żaden ich nie ma. Przy literałach szuka `Float` i `Money` tylko tam, gdzie mogą wystąpić, dlatego na dużym projekcie jest szybszy.

## Pętle na wielu rdzeniach

Program z `sowa build` i `run --release` sam dzieli długie pętle między rdzenie. Nie trzeba nic pisać i nic się nie zmienia w wyniku: ani tekst, ani kolejność, ani komunikat błędu.

Może to robić, bo funkcja bez uprawnień niczego nie zmienia poza swoimi zmiennymi. Obroty pętli wiąże więc tylko to, co przechodzi w zmiennych z jednego do drugiego. Pętlę, która tylko dopisuje do listy, tekstu albo sumy, wystarczy pociąć na kawałki i skleić wyniki. Gdy zmienna zależy od poprzedniego obrotu, kawałek zgaduje jej wartość, a program potem sprawdza, czy zgadł. Zły kawałek i kawałek z błędem liczy jeszcze raz po kolei.

- Pętla zaczyna na jednym rdzeniu. Program mierzy pierwsze obroty i dzieli resztę dopiero wtedy, gdy się to opłaca. Liczba wątków zależy od ilości pracy: najwyżej tyle, ile jest rdzeni, i nie więcej niż 20.
- Pętla, która używa uprawnienia, zostaje na jednym rdzeniu. Zapytania `Http` można wysyłać po kilka naraz przez [`threads.map`](design.md#wątki). Program z `Server` sam nie dzieli żadnej: rdzenie są tam dla wielu zapytań, a nie dla jednego. Liczą na nich tylko zlecenia z `threads.map`.
- Drugie przyspieszenie działa także na jednym rdzeniu i w programie z `Server`. Gdy funkcja buduje listę, a program raz po niej przechodzi, kompilator łączy obie pętle i listy nie ma w pamięci.
- **Kawałki tekstu to pozycje.** `split` nie kopiuje tekstu ani nie liczy właścicieli każdego kawałka, więc wątki czytają jedną listę i nic do niej nie zapisują.
- **Szukanie znaku w dużym tekście** (`contains` z jednym znakiem, od 2 MB) dzieli się między 6 wątków. Najpierw jeden wątek sprawdza początek, bo znak często jest blisko.
- **Zwolniona pamięć nie przeszkadza innym wątkom.** Procesor przekazuje pamięć między rdzeniami po 128 bajtów. Gdy jeden wątek zapisuje tuż obok danych, które czytają inne, wszystkie zwalniają. Ostatnio zwolnione bloki leżą zwykle obok świeżych danych, więc na czas pętli zostają u wątku programu, a pozostałe dostają dalsze. Wcześniej ten sam program na tym samym pliku działał 26 albo 52 ms, zależnie od długości swojej ścieżki.
- **Duży plik czytany kawałkami.** Pętla po [`files.chunks()`](design.md#terminal-i-pliki) sama się nie dzieli, bo używa uprawnienia, ale dzielą się pętle w funkcjach, które dostają kawałek. Sam odczyt dużego kawałka też robi kilka wątków. Kawałki rosną (64 KB, 2 MB, potem po 4 MB), więc krótki plik i program, który kończy po pierwszym wierszu, nie czekają. `to_text` na dużym kawałku nie kopiuje go, tylko sprawdza, czy to poprawne UTF-8.
- `sowa run`, `sowa test` i `--native` nie dzielą pętli.

Ceną jest praca procesora i pamięć. Na M3 Ultra (28 rdzeni) `stats` na pliku 56 MB trwa 26 ms, a na jednym rdzeniu 62 ms, ale wszystkie rdzenie razem pracują 82 ms. Kto płaci za czas procesora albo uruchamia wiele programów naraz, może ustawić `SOWA_THREADS=1`.

Budowanie od zera też trwa dłużej, bo podzielona pętla to więcej kodu: bmd 0,96 s zamiast 0,80 s, bcsv 0,65 s zamiast 0,47 s. Po zmianie jednej funkcji różnica jest mała (bmd 0,42 zamiast 0,39 s).

Pomiary są z 30 i 31 grudnia 2026. Działanie jest opisane w [compiler/README.md](../compiler/README.md#pętle-równoległe), a to, jak pisać pętle, które się dzielą, w [optimizing-programs.md](optimizing-programs.md#pętle-które-dzielą-się-między-rdzenie).

## Pętle po listach

Program z `sowa build` i `run --release` przyspiesza kilka rzeczy, które powtarzają się w długich pętlach, np. przy rysowaniu obrazu. Kodu nie trzeba do tego zmieniać, a wynik i komunikaty błędów są te same.

- **Lista czytana albo podmieniana w pętli.** Gdy pętla `while` używa listy tylko przez `at`, `len` i `xs = replace_at(xs, i, x)`, program sprawdza raz przed pętlą, że lista jest jego, i potem sięga prosto do elementów.
- **Liczniki.** W pętli `while i < koniec`, która w każdym obrocie dodaje do liczników stałą liczbę, program sprawdza raz przed pętlą, że żaden nie wyjdzie poza zakres `Int`. Gdy może wyjść, działa zwykła pętla, która zgłosi błąd we właściwym obrocie.
- **Przepisany albo wypełniony kawałek listy.** Pętla, która tylko robi `out = replace_at(out, i, at(source, j))` albo `out = replace_at(out, i, 0)` i zwiększa liczniki o 1, staje się jednym kopiowaniem. Przy złym numerze nic się nie kopiuje i działa zwykła pętla.
- **Pole rekordu w zmiennej.** `colors = scene.art.colors` nie kopiuje listy ani nie liczy jej właścicieli, gdy nikt jej w tym czasie nie zmienia.
- **Działania na `Float`.** W działaniu złożonym z `+`, `-` i `*` program sprawdza raz, na końcu, czy wynik mieści się w zakresie.

Program oszczędza też pamięć. `xs + xs` rośnie w miejscu, gdy nikt inny tej listy nie trzyma, a rosnąca lista bierze większe miejsce z tego, co program już zwolnił, zamiast prosić system o nowe. Wcześniej gra niżej zajmowała przez to 41–92 MB, choć danych ma ok. 5 MB.

`sowa run`, `sowa test` i `--native` tego nie robią. Ile to daje w całym programie, widać w [grze niżej](#okno-doom).

Jednej rzeczy trzeba pilnować samemu: lista zmienia się w miejscu tylko wtedy, gdy nikt inny jej nie trzyma ([przykład](optimizing-programs.md#listy-i-rekordy)). W grze niżej zmiana w jednej funkcji skróciła start z 51 do 25 ms.

## Okno: gra Tetris

[examples/tetris](../examples/tetris/) to 376 wierszy kodu w `impl/`, a obraz ma 228×264 punkty. Pomiary z 30 grudnia 2026, Apple M3 Ultra.

| Co | Czas |
|---|---|
| `sowa check` | 3,9 ms |
| `sowa build --native` | 6,7 ms |
| `sowa build` (przez rustc) | 0,52 s |

Kompilacja zaczyna się bez katalogu `.sowa`; dwa pierwsze wiersze to mediana z 20 uruchomień, a trzeci z 3.

Jedna klatka, czyli ruch gry i złożenie całego obrazu od nowa, zajmuje procesorowi 0,13 ms w programie z `sowa build` i 0,17 ms z `--native` (6000 klatek bez okna, mediana z 5 uruchomień). Przy 60 klatkach na sekundę na klatkę jest 16,7 ms. W prawdziwym oknie klatka kosztuje ok. 2,5 ms pracy procesora, bo większość to macOS: przeliczenie kolorów na kolory monitora i wysłanie obrazu na ekran.

## Okno: Doom

[doom](https://github.com/sowalang/doom) to ok. 1900 wierszy kodu w `impl/`. Klatka to widok 320×168 punktów z teksturami, policzony od nowa. Pomiary z 31 grudnia 2026, Apple M3 Ultra.

| | `sowa build` | `sowa build --native` |
|---|---|---|
| gotowy program po zmianie jednej funkcji | 0,48 s | 0,03 s |
| gotowy program od zera | 1,14 s | 0,03 s |
| jedna klatka | 0,108 ms | 0,195 ms |
| start: wczytanie mapy i tekstur | 4,6 ms | 7,2 ms |
| pamięć | 8 MB | 8–9 MB |

Ten sam obraz program w Bloodzie rysuje w 0,115 ms, startuje w 5,1 ms i zajmuje 8 MB. Całe porównanie jest w [comparison.md](https://github.com/sowalang/doom/blob/main/docs/comparison.md).

## Starsze pomiary

Tabela podaje czas od wpisania polecenia do wyniku, po zmianie w kodzie. Pomiar objął całe polecenie `sowa` (kompilator zbudowany z `--release`), z medianą z 3 uruchomień.

| Polecenie | fakturownia_web | ttfx_decrypt |
|---|---|---|
| `sowa check` | 0,01 s | 0,00 s |
| `sowa test --bun` | 0,08 s | 0,02 s |
| `sowa test`, rustc 1.98 (dawniej, wszystko razem) | 6,4 s | 3,3 s |
| `sowa test`, nocny rustc, LLVM z `codegen-units=16` | 4,8 s | 2,4 s |
| `sowa test`, nocny rustc, Cranelift | 1,35 s | 0,88 s |
| `sowa test`, nocny rustc, Cranelift z `codegen-units=16` | 1,25 s | 0,80 s |
| `sowa test` bez zmian w kodzie (kompilacja pominięta) | 0,04 s | 0,01 s |

Potem runtime stał się w testach osobną biblioteką, a program testów kompilował się bez optymalizacji. Ten pomiar zrobiono na stabilnym rustc 1.100 (Apple M3 Ultra, 2026-12-26, mediana z 3), więc tych liczb nie należy porównywać z tabelą wyżej:

| Polecenie | fakturownia_web | invoices | ttfx_decrypt | ttfx_decrypt_fast |
|---|---|---|---|---|
| `sowa test`, wszystko razem przez rustc | 5,10 s | 2,89 s | 3,00 s | 3,21 s |
| `sowa test`, osobny runtime, bez optymalizacji | 0,67 s | 0,50 s | 0,40 s | 0,44 s |

Wydanie idzie przez Rusta, bo daje najszybszy program na dużych tekstach i działa na każdym systemie. Przy długich testach Rust wygrywał z Bunem także w pętli. Przy 10 000 przypadków na property w fakturownia_web Bun potrzebował 3,48 s, a Rust 1,97 s bez kompilacji. Ten pomiar zrobiono jeszcze przed typami w kompilacji, gdy każda wartość w Ruście była dynamicznym `V`, a nowego nie było.

## Dlaczego plik na funkcję

Warianty `sowa build` na [examples/bmd](../examples/bmd/), zmierzone przy pisaniu tej zmiany (2026-12-26, obciążony komputer, więc liczą się różnice, a nie same czasy):

| Wariant | Wynik |
|---|---|
| wszystko w jednym pliku, z gotowym runtime | 0,87–0,95 s po zmianie |
| plik na każdy plik Sowy | 0,57–0,78 s po zmianie, 1,5–1,8 s od zera |
| **plik na funkcję** (wybrany) | 0,44–0,53 s po zmianie, 1,1–1,4 s od zera |
| plik na funkcję, `-C lto=off` | 0,06 s szybciej, ale program wykonuje 4–5% więcej instrukcji |
| pełne LTO | 8% mniej instrukcji, ale każda zmiana kompiluje cały program |
| `-C opt-level=s` | program o 33 KB mniejszy, 6,7% więcej instrukcji |

## Ustawienia rustc i Cranelift

Pomiar sprzed osobnego runtime: program i runtime w jednym pliku. Ten sam wygenerowany kod skompilowano sam rustc (nocny 1.101, 2026-09-26) z różnymi ustawieniami. Czas kompilacji to mediana z 3 uruchomień, a czas programu to mediana z 11 uruchomień. Wyjście ttfx_decrypt było identyczne z ttfx we wszystkich 18 przypadkach i przy każdym ustawieniu. Testy fakturownia_web przechodziły 33 z 33.

| Ustawienie | Kompilacja ttfx_decrypt | Kompilacja fakturownia_web (testy) | ttfx_decrypt, 60 wierszy | ttfx_decrypt, 180 wierszy | Testy fakturownia_web | Plik ttfx_decrypt |
|---|---|---|---|---|---|---|
| LLVM `-O`, `codegen-units=1` (dawniej w `build` i `run --release`) | 2,28 s | 5,63 s | 51 ms | 223 ms | 25 ms | 740 KB |
| LLVM `-O`, `codegen-units=16` | 1,97 s | 4,64 s | 52 ms | 228 ms | – | 800 KB |
| LLVM `-C opt-level=1` | 1,69 s | 3,81 s | 60 ms | 271 ms | – | 842 KB |
| LLVM `-C opt-level=0` | 0,51 s | 0,84 s | 455 ms | 2,45 s | 43 ms | 1664 KB |
| Cranelift `-C opt-level=0` | 0,46 s | 0,74 s | 511 ms | 2,70 s | 45 ms | 1883 KB |
| **Cranelift `-O`** | **0,66 s** | **1,01 s** | **254 ms** | **1,29 s** | **36 ms** | 1636 KB |

Punkty odniesienia: ttfx liczy 60 wierszy w 56 ms, a 180 wierszy w 218 ms. Sowa → Bun liczy 60 wierszy w 2,48 s.

Wnioski:

- **Cranelift z `-O`** kompiluje 3,5–5,5 razy szybciej niż LLVM z `-O`. Program jest ok. 5 razy wolniejszy niż z LLVM, ale nadal ok. 10 razy szybszy niż w Bunie. Pętla w fakturownia_web spada z 6,4 s do 1,3 s.
- **Bez optymalizacji Cranelift nie pomaga.** LLVM `-O0` kompiluje prawie tak samo szybko jak Cranelift `-O0`. Przy `-O0` czas zajmuje front rustc, czyli sprawdzanie typów i borrow checker, a nie generowanie kodu. Ten front zostaje przy każdym ustawieniu, więc przy jednym pliku pętla nie zejdzie poniżej ok. 0,5–0,8 s. Osobny runtime obniża tę granicę, bo front sprawdza wtedy tylko wygenerowany kod.
- **`codegen-units=1`** wydłużał kompilację o 15–20%, a przyspieszał program o 1–2%. Dziś go nie ma: osobny plik na funkcję z pamięcią podręczną rustc skraca budowanie po zmianie wielokrotnie, a program nie zwolnił, bo krótkie funkcje rustc i tak wkleja między plikami.
- **Jedna ogromna funkcja kosztuje więcej niż wszystkie ustawienia.** W [examples/bmd](../examples/bmd/) `match` z 2125 nazwami znaków zajmował 5,5 z 12,7 s budowania. Dlatego długi `match` z napisu na napis (od 16 gałęzi `"a" => return "b"`) generator zamienia na tablicę. Czas spadł do 6,0 s, a później, po podziale na pliki, do 0,42 s po zmianie.
- **Wada Cranelift:** działa tylko z nocnym rustc i komponentem `rustc-codegen-cranelift-preview`. Stabilny Rust z Homebrew go nie ma.

## Inne możliwe cele

Tych dróg, poza WebAssembly i własnym asemblerem, nie mierzono. Oceny pochodzą z opisów samych projektów.

| Cel | Program | Kompilacja | Nakład | Co daje Sowie |
|---|---|---|---|---|
| **C** (tcc w pracy, clang na wydanie) | jak Rust (clang też używa LLVM) | tcc: dziesiątki ms | drugi generator i runtime w C; pamięć i granice tablic sprawdza sam generator | jedna droga do pracy i do wydania; tak kompilują Koka i Lean, z tym samym modelem pamięci co Sowa (liczenie referencji i zmiana w miejscu) |
| **WebAssembly** (wasmtime, przeglądarka, Bun) | ok. 2 razy wolniej niż natywnie na jednym wątku ([pomiar](#webassembly)) | jak Rust | mały: obecny Rust z `--target wasm32-wasip1` | **zrobione** jako `sowa build --target wasm`, dla programów bez bazy i sieci; dalej: piaskownica dla [kodu użytkowników](rationale.md#kod-użytkowników) |
| **QBE** | ok. 70% szybkości LLVM | bardzo szybka | średni | mały backend bez zależności; nie ma Windowsa |
| **LLVM IR bezpośrednio** | jak teraz | oszczędza tylko front rustc (ok. 0,5 s) | największy | w praktyce nic ponad Rusta |
| **Zig** (kod Zig albo `zig cc`) | jak C | średnia | jak C | łatwa kompilacja pod inne systemy |
| **Go** | ok. 1,5–2 razy wolniej | bardzo szybka | średni | ma garbage collector, więc ginie zmiana w miejscu, na której stoi szybkość backendu Rust |
| **własny asembler** | w pomiarach wyżej zwykle od 0,7 do 1,9 czasu po rustc, najgorzej 4,7 | natychmiastowa | duży, osobno dla każdego procesora | **zrobione** jako `--native` dla macOS na Apple Silicon |
| `bun build --compile` | jak Bun | szybka | zero | jeden plik do rozprowadzenia, ale to nadal Bun, a nie kod natywny |

### WebAssembly

`sowa build --target wasm` daje program dla przeglądarki, Node i Buna ([użycie](../compiler/README.md#webassembly)). Wygenerowany kod jest taki sam jak przy `sowa build`, tylko bez podziału pętli między wątki. W runtime wystarczyło kilkanaście poprawek, głównie tam, gdzie zakładał adresy 64-bitowe.

[examples/bmd](../examples/bmd/) na 10 MB Markdowna (Apple Silicon, 2026-12-30, całe polecenie, mediana z 9), wyjście identyczne bajt w bajt:

| | 10 MB | puste wejście |
|---|---|---|
| `sowa build`, pętle na wielu rdzeniach | 98 ms | 5 ms |
| `sowa build`, jeden wątek (`SOWA_THREADS=1`) | 163 ms | 5 ms |
| WebAssembly, Bun 1.4.3 | 282 ms | 19 ms |
| WebAssembly, Node 22 | 344 ms | 31 ms |

Po odjęciu startu WebAssembly jest 1,7–2 razy wolniejsze niż jeden wątek zwykłego programu. `app.wasm` ma 0,35 MB (hello) i 0,96 MB (bmd), a bmd po spakowaniu gzipem 0,30 MB. Z tego 0,10 MB w hello i 0,17 MB w bmd zajmują funkcje, które [woła JavaScript](browser.md#wołanie-funkcji-z-javascriptu).

Gry w Chrome 159 na tym samym komputerze: [tasman](https://github.com/sowalang/tasman1) z obrazem 1280×960 trzyma 60 klatek na sekundę (średnio 16,7 ms na klatkę, 99% poniżej 21 ms, najdłuższa 32 ms w 1529 klatkach).

## Propozycje do decyzji

Poniższe zmiany dotyczą kompilatora, a nie języka:

1. **`sowa test` bez `codegen-units=1`.** Zrobione. `build` też go już nie używa.
2. **Cranelift w `sowa test`.** Nieaktualne: `sowa test` działa bez rustc. Powód jest w [rationale.md](rationale.md).
3. **Pomiar WebAssembly.** Zrobione, razem z `sowa build --target wasm`. Wynik jest [wyżej](#webassembly).
4. **Backend C na później.** Mniej potrzebny, odkąd w pracy nie ma rustc. Zostaje jako droga do szybszego wydania (clang zamiast rustc).
5. **Usunięcie `--bun`.** Backend jest przestarzały (Deprecated): nie dostaje nowych funkcji, a program, który ich używa, z `--bun` się nie kompiluje. Jego zaletą była szybka pętla testów. Teraz `sowa test` jest szybszy i nie potrzebuje Buna.

## Jak powtórzyć

Nocny rustc z Cranelift da się zainstalować w osobnym katalogu, bez zmian w systemie:

```sh
D=/tmp/rust-nightly
curl -sSfL -o /tmp/rustup-init https://static.rust-lang.org/rustup/dist/aarch64-apple-darwin/rustup-init
chmod +x /tmp/rustup-init
RUSTUP_HOME=$D/home CARGO_HOME=$D/cargo /tmp/rustup-init -y --no-modify-path \
  --profile minimal --default-toolchain nightly -c rustc-codegen-cranelift-preview

# nakładka, przez którą sowa woła rustc z Cranelift
printf '#!/bin/sh\nRUSTUP_HOME=%s/home exec %s/cargo/bin/rustc "$@" -Zcodegen-backend=cranelift\n' $D $D > $D/rustc-cl
chmod +x $D/rustc-cl

rm -f examples/fakturownia_web/.sowa/test_rs
time SOWA_RUSTC=$D/rustc-cl compiler/target/release/sowa test --release examples/fakturownia_web
```

Przy kilku flagach `-C` rustc bierze ostatnią. Nakładka może więc nadpisać ustawienia Sowy, np. dopisać `-C codegen-units=16`.
