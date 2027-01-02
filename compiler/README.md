# Kompilator Sowy (prototyp)

Najprostszy kompilator, który wystarcza, żeby sprawdzić, przetestować i uruchomić [examples/fakturownia_web](../examples/fakturownia_web/). Napisany w Ruście bez zależności z crates.io. W pracy (`sowa test`, `sowa run`) wykonuje program od razu, bez rustc. Na wydanie (`sowa build`) tłumaczy cały projekt na Rusta i kompiluje go rustc do jednego pliku wykonywalnego. Z `--native` program kompiluje sama Sowa, bez rustc. Bazę daje systemowy `libsqlite3`, a zapytania HTTP systemowy libcurl.

`sowa review` porównuje specyfikację z inną wersją w gicie i sortuje zmiany od najbardziej ryzykownej, a mały solver rozstrzyga, czy zmieniony warunek jest luźniejszy, i podaje kontrprzykład. `sowa check` szuka dowodu dla każdej linii `proof`, a z `--ci` pilnuje, żeby po zatwierdzeniu PR albo podpisanym zatwierdzeniu (`sowa review --approve`) specyfikacja się nie zmieniła. `sowa review` pokazuje też, które warunki wyniku kompilator udowodnił, a z `--mutate` wynik testów mutacyjnych. Warunki sprawdza runtime przy każdym `return`, także te udowodnione.

## Użycie

Gotowy program instaluje [install.sh](../install.sh): `curl -fsSL https://sowalang.org/install | sh`. Kto zmienia kompilator, buduje go sam i potrzebuje do tego [Rusta](https://rustup.rs). Trwa to ok. 30 sekund na Apple M3 Ultra, na słabszym komputerze dłużej:

```
cargo build --release --manifest-path compiler/Cargo.toml   # powstaje compiler/target/release/sowa
```

Polecenia:

```
sowa check [KATALOG]               # sprawdza projekt i szuka dowodów dla linii proof
sowa test [KATALOG]                # przykłady, property i proof (po 100 przypadków), warunki wyniku (po 10), bloki sowa z docs/
sowa test --cases 100 [KATALOG]    # warunki wyniku na 100 przypadkach; na stałe: [test] cases w sowa.toml
sowa test --watch [KATALOG]        # to samo po każdej zmianie w plikach (działa też z check i run)
sowa test --release [KATALOG]      # to samo przez rustc, na testy z ciężkimi obliczeniami
sowa ask [KATALOG]                 # pyta o wyniki, których nie sprawdza żaden test, i podaje gotowe example
sowa build [KATALOG]               # kompiluje program do KATALOG/.sowa/app_rs
sowa run [--fake ZASÓB] [KATALOG]  # sprawdza i uruchamia, bez rustc (z --release przez rustc)
sowa build --native [KATALOG]      # własnym kompilatorem do KATALOG/.sowa/app, bez rustc (macOS, Apple Silicon)
sowa run --native [KATALOG]        # uruchamia od razu kod maszynowy, bez rustc
sowa build --target wasm [KATALOG] # dla przeglądarki, Node i Buna: KATALOG/.sowa/app.wasm i sowa.js, a przy oknie także index.html
sowa build --target ios [KATALOG]  # aplikacja na iPhone'a KATALOG/.sowa/ios/NAZWA.app, bez rustc; ios-simulator: dla symulatora
sowa build --target android [KATALOG] # aplikacja na Androida KATALOG/.sowa/android/NAZWA.apk, bez rustc, ale z Android SDK i Javą
sowa build --target js [KATALOG]   # moduł JavaScriptu KATALOG/.sowa/app.js z funkcjami z src/ bez uprawnień, bez rustc; --only a,b wybiera funkcje
sowa run [KATALOG] -- raport.txt   # wszystko po -- to argumenty programu (terminal.args())
sowa add ADRES [WERSJA] [KATALOG]  # dopisuje bibliotekę z gita do sowa.toml albo zmienia jej wersję
sowa add ADRES --branch main       # niewydany kod z gałęzi, tylko na czas pracy: sowa build go nie przyjmie
sowa update [KATALOG]              # podnosi biblioteki z gita do najnowszych zgodnych wersji
sowa review --base REF [KATALOG]   # zmiany w znaczeniu specyfikacji względem REF (gałąź, tag, commit)
sowa review --confirm-docs[=OPIS]  # zapisuje w docs.lock przejrzane opisy (wszystkie albo jeden)
sowa review --approve [KATALOG]    # zatwierdza specyfikację z HEAD commitem podpisanym kluczem SSH
sowa check --ci [KATALOG]          # czy specyfikacja nie zmieniła się po zatwierdzeniu (PR albo podpis)
sowa check --approved-at REF       # to samo bez GitHuba: REF to zatwierdzony commit
sowa --lang pl check [KATALOG]     # komunikaty po polsku, działa z każdym poleceniem; na stałe: SOWA_LANG=pl
sowa --version                     # wersja kompilatora
```

**Język komunikatów.** Domyślnie `sowa` pisze po angielsku. Opcja `--lang` (`en` albo `pl`) jest ważniejsza niż `SOWA_LANG`. Program zbudowany w Sowie też czyta `SOWA_LANG` i w tym języku podaje własne błędy, np. dzielenie przez zero. Plik programu jest w obu językach ten sam. Wyniki w tej dokumentacji są po polsku.

`KATALOG` to katalog z `sowa.toml` albo dowolny katalog pod nim. `--fake ksef` bierze opis zasobu `ksef` z `[resources.test]`, czyli atrapę. `rustc` jest szukany w `SOWA_RUSTC`, potem w `PATH`, potem w `~/.cargo/bin/rustc`. `--rust` to dawna nazwa domyślnego backendu i nadal działa.

**Praca bez rustc.** `sowa test` i `sowa run` nie kompilują programu do pliku. Kompilator zamienia go w pamięci na domknięcia Rusta (`src/vm.rs`) i od razu wykonuje, na tym samym runtime, który trafia do gotowego programu. Po zmianie w kodzie wynik testów każdego z przykładów jest po ok. 0,01 s. To nie jest kod maszynowy, więc ciężkie obliczenia trwają do ok. 10 razy dłużej niż po `sowa build`. Do nich służy `--release`.

**Błąd w `sowa run`** ma od razu wszystko, czego potrzeba do poprawki: miejsce, linię kodu, parametry funkcji, w której powstał, i drogę do `main`. Serwer wypisuje to samo na stderr, odpowiada 500 i działa dalej.

```
BŁĄD impl/main.impl.sowa:5: dzielenie przez zero
    return sum / len(order.prices)
    average(order = Order(name: "B", prices: []))
    z handle, impl/main.impl.sowa:9
    z main, impl/main.impl.sowa:12
```

- Gdy argument nie spełnia warunku z typu, miejscem jest wywołanie, a gdy wynik, deklaracja funkcji.
- Wartość dłuższa niż ok. 300 znaków jest skrócona (`…`), a z długiej drogi zostaje 8 miejsc z początku i 8 z końca. Rekurencja to jeden wiersz z liczbą powtórzeń.
- `(wartość już zużyta)` znaczy, że funkcja oddała wartość dalej, np. do `map` albo do nowej listy, i już jej nie ma. Kopia na wszelki wypadek spowalniałaby każdy program.
- Pole `query` żądania ma zamiast treści `…`, bo w adresie po `?` bywają hasła i kody. Inne dane są widoczne, także treść żądania i tekst z `query` podany funkcji jako osobny parametr, więc przed wklejeniem opisu w publiczne miejsce trzeba go przejrzeć.
- W lambdzie opis podaje parametry funkcji, w której ona stoi, bez parametru samej lambdy.
- Program z `sowa build`, `--release` i `--native` podaje samą treść: `błąd programu: dzielenie przez zero`.

**`--watch`** przy `check`, `test` i `run` powtarza polecenie po każdej zmianie w `sowa.toml`, `src/`, `impl/`, `tests/` albo `docs/`, także w bibliotekach. Od zapisu pliku do wyniku mija ok. 0,04 s. Polecenie działa w osobnym procesie, więc test w pętli bez końca nie blokuje obserwowania, a `sowa run --watch` po zmianie uruchamia serwer od nowa. Zatrzymanie `sowa` (Ctrl+C, `kill`) kończy też program, więc po serwerze nie zostaje zajęty port.

**Wydanie przez rustc.** `sowa build` i `sowa run --release` kompilują `main` do `.sowa/app_rs`, a `sowa test --release` testy do `.sowa/test_rs`, zawsze z `rustc -O`. Każda funkcja Sowy to osobny plik Rusta w `.sowa/app_rs.d/`, a rustc zapamiętuje wynik dla każdego pliku (`-C incremental`), więc po zmianie jednej funkcji kompiluje od nowa tylko ją i funkcje, w które została wklejona. Runtime jest gotową biblioteką wbudowaną w `sowa`. Gdy `rustc` ma inną wersję niż ta, którą zbudowano `sowa`, runtime kompiluje się raz w `.sowa/` (ok. 4 s). Na macOS program bez zasobów `Server` i `Files` nie zawiera biblioteki standardowej Rusta: kilka funkcji systemu, których potrzebuje, daje pod tymi samymi nazwami `src/ministd.rs`. Najmniejszy program ma dzięki temu 0,17 MB zamiast 0,45 MB. Wszystko leży w `.sowa/` i po usunięciu tego katalogu budowanie zaczyna się od zera. Program nie zawiera nazw funkcji; do profilowania zostawia je `SOWA_SYMBOLS=1`. Bez zmian w kodzie kompilacja jest pomijana.

**Pętle równoległe.** Program z `sowa build` i `run --release` dzieli długie pętle między rdzenie, a kod Sowy i wynik się nie zmieniają. [Szczegóły niżej](#pętle-równoległe).

**Własny kompilator, `--native`** (`src/native/`, na razie tylko macOS na Apple Silicon). `sowa run --native` zapisuje kod maszynowy prosto w pamięci i od razu go uruchamia. `sowa build --native` tworzy plik `.sowa/app`: bierze gotowy runtime, który `sowa` ma w sobie, dokłada kod i dane programu i podpisuje całość (system wymaga podpisu, wystarcza taki bez certyfikatu). Trwa to milisekundy, bez rustc i bez linkera. Gotowy program nie potrzebuje ani `sowa`, ani rustc. Sprawdzenia są takie same jak w pozostałych trybach: każde działanie na `Int` sprawdza zakres, każdy odczyt z listy granice, każdy parametr i wynik warunek z typu, a pamięć zwalnia licznik odwołań. To nowość, więc trzeba ją włączyć. Program, który dużo pracuje na tekście, jest po rustc 2–7 razy szybszy, serwer z długą listą do 5 razy, a przy dużych plikach, gdy program po rustc dzieli pętle między rdzenie, nawet ok. 20 razy ([pomiary](../docs/compilation.md#własny-kompilator---native)).

- Gdy generator czegoś nie umie, wypisuje uwagę z powodem, a program działa tak jak bez `--native`. Dziś nie dotyczy to żadnego przykładu w repozytorium.
- Na innym systemie `--native` kończy się komunikatem. Nie łączy się z `--release` i `--panic-abort`.
- `SOWA_IR=1` wypisuje kod pośredni.

Wynik i treść błędów wszystkich trybów są takie same (miejsce, dane i drogę dodaje tylko `sowa run`), w obu drogach przez Rusta łącznie z wylosowanymi przypadkami. Pilnuje tego `cargo test`: projekt [tests/zgodnosc](tests/zgodnosc/) używa większości konstrukcji języka, także z testami, które celowo nie przechodzą, a `tests/zgodnosc.rs` porównuje wyjście bez rustc i przez rustc. Własny kompilator sprawdza 165 małych programy z [tests/natywny](tests/natywny/): `tests/natywny.rs` uruchamia każdy przez `sowa run --native` i `sowa build --native` i porównuje wyjście, komunikat błędu i kod wyjścia. To samo robią osobne projekty testowe dla `Float`, `Map`, `Bytes`, `Terminal`, `Files`, bazy, JSON-a i serwera w [tests/](tests/). Działają wszystkie zasoby: `Db`, `Clock`, `Random`, `Terminal`, `Window` i `Speaker` (macOS, Linux i przeglądarka), `Files`, `ExecutableFiles`, `Server`, `Http` i `Tcp`. Zasób powstaje dopiero, gdy test go używa.

**Terminal i Files.** `for line in terminal.lines()` i `for line in try files.lines(p)` czytają po jednym wierszu: 500 MB i 7,5 mln wierszy to ok. 1 s i mniej niż 10 MB pamięci, w `sowa run` tak samo jak przez rustc. Pętla po `chunks()` dostaje całe linie, najpierw 64 KB, potem 2 MB i dalej po 4 MB, a pamięć poprzedniego kawałka służy następnemu. `to_text` na bajtach od 64 KB nie kopiuje ich: tekst i bajty mają wspólną pamięć, a kopia powstaje dopiero przy zmianie jednego z nich. Zwykły plik czyta wtedy kilka wątków. W `sowa test` i przy `SOWA_THREADS=test` kawałek to jedna linia. Pętla zabiera całe wejście także wtedy, gdy kończy ją `return`. Wszystko, co program wypisał, jest na wyjściu przed `write_error`, przed `exit` i przed czekaniem na wejście albo na sieć. W oknie terminala każdy wiersz widać od razu. Gdy ktoś zamknie wyjście (`sowa run … | head -1`), program kończy się po cichu z kodem 141, a błąd programu daje kod 1. Katalogiem bieżącym w `sowa run` jest katalog projektu, więc ścieżki z argumentów liczą się od niego. `--fake terminal` bierze argumenty i wejście z `[resources.test]`, a wypisuje naprawdę. Napisy w `sowa.toml` znają `\n`, `\r`, `\t`, `\"` i `\\`.

**Server** to HTTP/1.1 bez crate'ów: pętla zdarzeń na jednym wątku (kqueue na macOS, epoll na Linuksie), która czyta to, co już przyszło, woła program i odpisuje. Program dostaje żądania po kolei, a wolny klient nie wstrzymuje innych. Połączenie zostaje otwarte na następne żądania. Żądania wysłane bez czekania na odpowiedź dostają odpowiedzi w tej samej kolejności, jednym zapisem. Treść żądania może przyjść z `Content-Length` albo w kawałkach (`Transfer-Encoding: chunked`), a program dostaje ją zawsze w całości. Nie ma TLS ani HTTP/2. HTTPS daje reverse proxy przed aplikacją (Caddy, nginx).

Limity serwera: 16 KB nagłówków (431), 1 MB treści (413; inny limit ustawia `max_body_mb`), 5 s bez postępu w zaczętym żądaniu albo w odbieraniu odpowiedzi i 75 s bez żądania na otwartym połączeniu. Gdy skończą się deskryptory plików, ustępuje połączenie, na którym najdłużej nic się nie działo. Żądanie, które dwa serwery mogłyby odczytać różnie (dwa `Content-Length`, `Content-Length` razem z `chunked`, wiersz zakończony samym LF, spacja przed dwukropkiem), dostaje 400, bo za reverse proxy taka różnica pozwala przemycić drugie żądanie w pierwszym. `Transfer-Encoding` inny niż `chunked` dostaje 501. Wiersze logu wychodzą, gdy przez 1 ms nie ma nic do roboty, a pod ciągłym obciążeniem co ok. 20 ms. Zabity serwer gubi te, które jeszcze czekały.

**Http** wysyła zapytania przez systemowy libcurl (`libcurl.4.dylib` na macOS, `libcurl.so.4` na Linuksie). Runtime ładuje go przez `dlopen` przy pierwszym zapytaniu, więc program bez `Http` go nie potrzebuje. Bez libcurl zapytanie kończy się `HttpError` i wpisem w logu.

`--panic-abort` (przy `test` i `run` oznacza też `--release`) kompiluje program z zasobem `Server` z `-C panic=abort`. Inne programy są tak kompilowane zawsze. Program jest wtedy ok. 2% szybszy, a plik wykonywalny ok. 10% mniejszy, bo znika kod rozwijania stosu. Błędy Sowy idą przez `Result` i działają tak samo. Inaczej zachowuje się tylko panika, czyli błąd w kompilatorze albo w runtime: proces kończy się od razu, bez sprzątania. Dla serwera opcja nie jest domyślna, bo z nią panika w obsłudze jednego żądania zatrzymałaby cały serwer. Bez niej serwer łapie panikę i odpowiada 500 tylko temu żądaniu.

**Window.** Na macOS okno to AppKit, wołany przez `objc_msgSend`. Biblioteka ładuje się (`dlopen`) dopiero przy pierwszym użyciu okna, więc programy bez `Window` nic za nią nie płacą. AppKit działa tylko w głównym wątku, a Sowa liczy na osobnym, z dużym stosem. Dlatego główny wątek czeka na zlecenia (`main_thread` w `src/runtime.rs`) i wykonuje je, a program stoi, aż dostanie wynik. `check` sprawdza, że `pixels` to lista, a `width` to `Int`; czy w liście są kolory, sprawdza dopiero `show`. Gdy okno przestaje być aktywne, trzymane klawisze znikają z `held`. Cmd+W i Cmd+Q zamykają okno. Na Linuksie okno to Xlib, też z `dlopen` (moduł `x11`): działa w wątku programu, obraz powiększa sam runtime, a niezmieniony obraz nie idzie do systemu drugi raz.

**Speaker.** Na macOS dźwięk idzie przez AudioUnit z AudioToolbox, też ładowany przez `dlopen` przy pierwszym użyciu. System sam woła funkcję `render` w swoim wątku, gdy potrzebuje próbek. Ta funkcja niczego nie przydziela, nie zwalnia i na nic nie czeka, bo pamięć w programie z `ministd.rs` jest dla jednego wątku, a spóźniony dźwięk trzeszczy. Zagrane części zwalnia dopiero następny `play`. Na Linuksie (moduł `linux_sound`) próbki pisze do ALSA osobny wątek, który rusza przy pierwszym dźwięku, a gdy nie ma co grać, pisze ciszę. Gdy nie ma `libasound.so.2` albo głośników, wątek się kończy, a program działa dalej po cichu.

## Przegląd i zatwierdzanie

`sowa review --base main` wypakowuje projekt z `main` (`git archive`) do katalogu tymczasowego, ładuje obie wersje i porównuje je symbol po symbolu: zasoby i `[review]` w `sowa.toml`, typy, sygnatury, `example`, `property`, `proof`, `desc`/`doc`/`why`, nagłówki plików i bloki `sowa` w `docs/`. Każda zmiana dostaje kategorię (uprawnienie, dane w bazie, osłabienie, usunięty test, rozszerzenie, zwykłe, a w bibliotece także „psuje aplikacje”), a lista jest posortowana od najbardziej ryzykownej. Pod listą są: funkcje, które mają każde uprawnienie („Tcp (mail) mają tylko: …”), liczba zmienionych linii w `impl/` z plikami z CODEOWNERS do przeczytania i opisy z `docs.lock` do przejrzenia. Gdy w `REF` nie ma projektu, wszystko jest nowe, a zwykłe zmiany są zliczone w jednej linii. Raport mówi tylko o tym, co się zmieniło: części bez zmian nie ma. Gdy nie zmieniło się nic, standardowe wyjście jest puste, a na stderr idzie jedno zdanie „bez zmian względem REF”. Opisy, które czekały na przejrzenie już wcześniej, wypisuje wtedy `sowa check`. W bibliotece, która ma własne repozytorium, porównanie idzie drugi raz, z ostatnim tagiem `vX.Y.Z` w historii `HEAD`. Każda zmiana ma wagę (`Level` w `src/review.rs`), a z największej wychodzi [numer następnej wersji](../docs/libraries.md#numer-wersji). Raport biblioteki uruchamia też publiczne przykłady ze starej wersji na nowym kodzie (`Kept` w `src/ask.rs`): każdy w osobnym procesie `sowa test` ze zmienną `SOWA_ASK_OLD`, najwyżej 5 s, tylko z zasobami testowymi, które niczego nie zapisują poza programem.

**Solver** (`src/solver.rs`) sprawdza, czy stary warunek wynika z nowego. Warunek zamienia na alternatywę koniunkcji porównań liniowych na liczbach całkowitych (`value.x + 2 <= value.y`, `len(value) == 10`), testów wariantu (`value.status == Paid`) i atomów, których nie rozumie (wywołania funkcji, `matches`, mnożenie dwóch zmiennych). Koniunkcję `nowy && !stary` rozwiązuje eliminacją Fouriera–Motzkina na liczbach całkowitych. Rozwiązanie to kontrprzykład („dopuszcza np. 101”, „dopuszcza np. value.status = Cancelled”). Dla `Money` szuka go najpierw w pełnych groszach, a potem w coraz mniejszych ułamkach grosza („dopuszcza np. 0.001”). Atom, którego nie rozumie, jest porównywany tylko tekstowo; gdy od niego zależy wynik, zmiana dostaje „nie udało się porównać” i trafia do osłabień.

**Dowody** (`src/prove.rs`, rachunki w `src/algebra.rs`). Kompilator przechodzi przez kod tak, jakby go wykonywał, ale na nieznanych danych zamiast na przykładowych. Liczba jest wielomianem nad nieznanymi (`price - price * pct / 100`), a rekord, wariant i lista trzymają takie liczby w polach i elementach. Obok zbiera fakty:

- warunki typów parametrów, pól i wyników wołanych funkcji,
- warunek `if` i wariant w `match` na wybranej gałęzi (druga gałąź to osobne przejście),
- warunek z `x = e as T(...) or return`,
- to, co wiadomo o każdym elemencie listy z `map` i `filter` i o długości listy po `map`, `filter`, `reverse`, `sort_by` i `distinct`,
- która z dwóch liczb wychodzi z `min` i `max` (każda to osobne przejście),
- granice obcięcia w `/` i zaokrąglenia w `round` i `floor`.

Na końcu każdej ścieżki pyta, czy z faktów wynika twierdzenie. Solver podstawia równości, dokłada iloczyny nierówności (z `a >= 0` i `b >= 0` wynika `a * b >= 0`) i szuka sprzeczności z zaprzeczeniem twierdzenia. Wchodzi do ciał wołanych funkcji. Funkcja z pętlą, z rekurencją, z uprawnieniami albo bez ciała jest dla niego nieznaną wartością z typu wyniku. Limit pracy liczy się w krokach (`WORK`, `PATHS`), a nie w czasie, więc na każdym komputerze wynik jest ten sam.

Dowody mają dwa zastosowania:

- **`proof` w `sowa check`.** Brak dowodu to błąd. `sowa build` i `sowa run` dowodów nie szukają, tak samo jak nie uruchamiają przykładów. Dowód musi mieć też wszystko, co po drodze mogłoby przerwać program: dzielnik różny od zera, warunki typów, pozycja w liście. Gdy go nie ma, `vm.rs` przez najwyżej 2 sekundy szuka danych, dla których twierdzenie nie zachodzi. Błąd pokazuje te dane albo mówi, czego kompilator nie umie.
- **Warunki wyniku w `sowa review`.** Pod liczbą zmienionych linii w `impl/` jest wiersz `warunki wyniku: 11 udowodnionych, 2 sprawdzane w runtime (format_number, save_new_invoice)`. Liczą się funkcje z warunkiem w typie wyniku, których plik w `impl/` albo w `src/` się zmienił, a w nowym projekcie wszystkie. Bez dowodu zostają m.in. warunki z `matches` (`format_number`), wynik pętli i wynik z bazy (`save_new_invoice`).

Fałszywy dowód byłby gorszy niż jego brak, więc pilnują tego dwa testy. `src/prove_random.rs` układa losowe programy i twierdzenia, a każde udowodnione liczy na losowych danych (`SOWA_ZIARNA=OD..DO cargo test --release losowe_twierdzenia` sprawdza inne programy). `tests/proof/zle` to lista fałszywych twierdzeń, z których żadne nie może mieć dowodu. Twierdzenia z `tests/proof/typy` mają złe typy, więc odrzuca je już sprawdzanie typów, to samo co dla ciał funkcji.

**Użycie zasobów** (`src/uses.rs`): część `sowa review --base REF`. Kompilator zbiera z kodu obu wersji, z bibliotekami, użycia `Http`, `Server`, `Files`, `ExecutableFiles`, `Db` i `DbRead`: wywołania metod, wywołania funkcji, które dostają zasób, i miejsca, w których zasób dostaje drugą nazwę (to błąd `sowa check`, ale raport powstaje też dla kodu z błędem). Metody w Sowie mają tylko listy i uprawnienia, więc `k.post(…)` to zasób niezależnie od nazwy `k`. To samo wywołanie przeniesione do innej funkcji nie jest zmianą. Pod spodem są funkcje z zasobem, w których wywołania są te same, ale zmienił się ich kod albo kod funkcji i typów, z których korzystają. Drogę przez inną funkcję z zasobem raport pomija, bo sprawdza ją osobno.

**Dane w bazie** (`src/stored.rs`): kategoria „dane w bazie”. Typ kolekcji nie jest nigdzie zapisany, więc kompilator bierze go z kodu: to `T` z `db.get<T>` i `db.all<T>`, także z `tx` w transakcji i z bibliotek, ale bez testów. Dla każdej kolekcji z wersji bazowej porównuje stary typ z typami, którymi czyta ją nowa wersja, według reguł z `read` w `runtime.rs`: pole spoza typu się pomija, brakować może tylko listy, `NoValue` i `NoField`, a z unii wygrywa pierwszy pasujący typ. Warunki porównuje solver. Funkcja zamienia stare wartości, gdy czyta je typem, do którego pasują, i zapisuje tę samą kolekcję, sama albo przez funkcje, które woła. Czy program ją wywołuje, wynika z grafu wywołań od `main`. Kolekcję, której nazwa nie jest wpisana wprost (`db.all<Row>(name)`), rozpoznaje po tekście wyrażenia. Zmiana reguł odczytu w `runtime.rs` wymaga takiej samej zmiany w `stored.rs`.

**Zmienione wyniki** (`src/results.rs`): część „Wyniki” w `sowa review --base REF`. Kompilator porównuje kod funkcji i typów w obu wersjach (bez komentarzy i pustych linii), a z grafu wywołań i typów bierze funkcje ze `src/`, które sięgają zmienionego miejsca. Każdą uruchamia dwa razy, w starej i w nowej wersji, w osobnych procesach (`sowa test` ze zmiennymi `SOWA_ASK` i `SOWA_ASK_PEERS`), na tych samych danych: do 1000 na funkcję, najwyżej 1,5 s na wersję. Oba procesy wczytują obie wersje projektu, żeby z tego samego ziarna wyszły te same dane. Częściej niż inne trafiają do nich liczby i teksty, które są tylko w jednej wersji kodu. Uprawnienia to zasoby z `[resources.test]`, tak jak w `sowa ask`. Raport pokazuje najprostsze dane z innym wynikiem, najwyżej dla 5 funkcji. Funkcję, którą w całości tłumaczy inna z listy, wymienia tylko z nazwy. Po 20 s nie zaczyna kolejnych funkcji i wymienia je jako „zabrakło czasu”.

**Testy mutacyjne** (`src/mutate.rs`): `sowa test --mutate` i `sowa review --base REF --mutate`. Kompilator robi w ciałach funkcji z `impl/` drobne zmiany: `+`↔`-`, `*`↔`/`, `<`↔`<=`, `>`↔`>=`, `==`↔`!=`, `&&`↔`||`, liczba `n` na `n+1`, `true`↔`false`, `!x` na `x`. Nie zmienia `main`, funkcji z `tests/` ani warunków w typach, bo warunki to specyfikacja. Każdy mutant to osobny proces `sowa test` bez rustc z `SOWA_MUTANT=K`, który kończy się na pierwszym niezdanym teście. Mutanty idą równolegle, każdy z limitem czasu 10 × czas testów bez mutacji (co najmniej 2 s) i z limitem pamięci 2 GB (`src/guard.rs`). Gdy komputer ma mniej niż 4 GB na rdzeń, limit jest mniejszy, a gdy testy bez mutacji zajmują ponad połowę limitu, wynosi dwa razy tyle, ile one. Mutantów naraz jest najwyżej tyle, ile rdzeni, razem we wszystkich poleceniach `sowa` użytkownika na tym komputerze. Mutant jest wykryty, gdy któryś test nie przechodzi (także warunek wyniku na losowych danych), program kończy się błędem albo przekracza czas lub pamięć. Wynik to `mutacje wykryte przez testy: 23 z 35` i lista tych, które przeżyły, z miejscem w kodzie (`impl/storage.impl.sowa:27  next_seq: + → -`). W review mutuje się tylko funkcje ze zmienionych plików `impl/`.

**Pytania o luki w specyfikacji** (`src/ask.rs`): `sowa ask`. Kompilator uruchamia testy mutacyjne, a dla każdego mutanta, który przeżył, szuka funkcji ze `src/` i prostych danych, dla których wynik jest inny niż bez mutacji. Gdy zmiana jest w funkcji pomocniczej z `impl/`, pyta o najbliższą funkcję ze specyfikacji, która ją wywołuje. Dane (do 300 przypadków, najwyżej 1,5 s na funkcję) powstają z typów, z literałów w istniejących przykładach i z liczb w kodzie, zawsze te same. Rekord z datą, np. fakturę, tworzy inna funkcja z `src/`. Funkcja działa tylko na zasobach z `[resources.test]`, które są w pamięci albo mają stały wynik; z plikową bazą, katalogiem na dysku albo serwerem nie jest wywoływana. Jeden przykład może wykryć kilka mutantów, więc pytań jest mniej niż mutantów. Każdy proponowany `example` jest najpierw uruchomiony przez `sowa test`: przechodzi z obecnym kodem i nie przechodzi z mutantem. Osobna reguła pyta o kwoty z ułamkiem grosza policzone z kwot co do grosza. Polecenie pokazuje najwyżej 5 pytań i niczego nie zapisuje w `src/`, `impl/` ani `docs/`.

Czego `sowa ask` nie znajdzie: luk, które widać dopiero po kilku wywołaniach (np. numer drugiej faktury), wyników typu `Html`, funkcji z parametrem `Map` i zachowania, którego nie ma ani w kodzie, ani w testach. O mutantach bez pytania mówi ostatnia linia, a ich listę daje `sowa test --mutate`.

**`docs.lock`** (`src/docslock.rs`) ma wiersz na każde powiązanie opisu z symbolem: sekcję `.md` albo cały plik, symbol, sposób powiązania (`doc`, `why` albo `{}`), 6 znaków hasha, kto i kiedy przejrzał. `sowa check` zgłasza uwagę przy każdym opisie, którego hash się zmienił albo którego jeszcze nie ma w pliku. `sowa review --confirm-docs` zapisuje bieżące hashe z adresem z `git config user.email`. Plik jest pod CODEOWNERS, więc potwierdzenie agenta i tak czeka na zgodę właściciela.

**`sowa check --ci`** (`src/ci.rs`) czyta przez `gh api` recenzje PR, bierze ostatnie zatwierdzenie osoby z CODEOWNERS (zespół `@org/nazwa` rozwija przez API, co wymaga `read:org`) i porównuje zatwierdzony commit z głową PR. Właścicieli bierze z CODEOWNERS gałęzi docelowej. Zmiana w `src/`, `docs/`, `sowa.toml`, `docs.lock`, `.github/`, CODEOWNERS albo w pliku z właścicielem to błąd. Zmiana w innych plikach `impl/` przechodzi. Błędem jest też wszystko, czego zmian git by nie pokazał: dowiązanie albo submoduł w katalogach projektu, katalog poza projektem i `.sowa/` w repozytorium. Z `.sowa/` w repozytorium nie działa też `build` ani `run --release`, bo uruchomiłyby gotowy program zamiast kodu. Bez zatwierdzenia check przechodzi z uwagą, bo wymóg zatwierdzenia egzekwuje ochrona gałęzi. Polecenie pobiera też jeszcze raz każdą bibliotekę z gita i porównuje jej hash z `sowa.toml` ([dlaczego](../docs/libraries.md#skąd-pewność-że-nikt-nie-podmienił-biblioteki)), więc potrzebuje sieci.

**Zatwierdzenie podpisem** (`src/sign.rs`) jest dla pracy bez PR albo na jednym koncie, gdzie recenzji PR nie ma albo agent mógłby ją złożyć sam. Włącza je `[review]` w `sowa.toml`:

```toml
[review]
approvers = ["@marcin", "reviewer@intum.com"]
sign      = true
```

`sowa review --approve` robi na bieżącej gałęzi pusty commit podpisany kluczem SSH z `git config user.signingkey` (`gpg.format = ssh`), z wierszem `Sowa-Approved: <katalog projektu>`. Commit powstaje przez `git commit-tree`, więc nie zabiera niczego z indeksu. Gdy pliki specyfikacji mają zmiany poza commitem, `--approve` odmawia. `sowa check --ci` szuka najnowszego ważnego commitu z `Sowa-Approved` dla tego projektu i porównuje go z katalogiem roboczym, jak `--approved-at`. Commit podpisany innym kluczem albo dla innego projektu się nie liczy. Zatwierdzenia sprawdza od pierwszego: każde następne musi podpisać osoba z `approvers` z poprzedniego, a w PR z gałęzi docelowej ([dlaczego](../docs/approval.md#kto-jest-na-liście)). Zmienna `SOWA_APPROVERS` z listą osób zastępuje listy z repozytorium. Potrzebna jest cała historia (`fetch-depth: 0`). Klucze nie pochodzą z repozytorium, bo agent mógłby dopisać swój: `@login` bierze klucze do podpisu (Signing keys) z konta na GitHubie, a adres e-mail wiersze z pliku `allowed_signers` z `SOWA_ALLOWED_SIGNERS` albo `git config gpg.ssh.allowedSignersFile`. Klucz powinien wymagać potwierdzenia przy każdym użyciu (klucz sprzętowy albo `ssh-add -c`), bo agent na tym samym komputerze może go użyć.

Workflow tego repozytorium to [.github/workflows/sowa.yml](../.github/workflows/sowa.yml). Buduje kompilator, uruchamia `cargo test`, `sowa check` i `sowa test` na każdym `examples/*/sowa.toml`, `examples/*/*/sowa.toml` i `tools/*/sowa.toml`, w PR `sowa check --ci`, a raport `sowa review` względem gałęzi docelowej wstawia jako jeden komentarz w PR, poprawiany przy każdym pushu. W komentarzu są tylko projekty, w których coś się zmieniło, a gdy takich nie ma, nie ma też komentarza. Checkout bierze głowę PR z `fetch-depth: 0`: zatwierdzony commit musi być w repozytorium, a przy podpisie porównanie idzie z katalogiem roboczym, więc nie może to być commit scalenia z `main`. Na Linuksie kompilator i programy z `Db` potrzebują `libsqlite3-dev`, a testy kompilatora także programu `sqlite3`.

Obok, w zadaniu `speed`, [tools/speed/run.sh](../tools/speed/run.sh) porównuje szybkość programów z kompilatora z `main` i z PR ([jak to działa](../docs/performance.md#czy-zmiana-w-kompilatorze-nie-spowalnia-programów)). Zadanie `macos` buduje kompilator i uruchamia `cargo test` na macOS, bo tylko tam powstaje kod maszynowy (`--native`), a runtime ma własną, małą bibliotekę standardową ([src/ministd.rs](src/ministd.rs)). Sprawdza też, czy da się zbudować aplikację na Androida. Gałąź `main` wymaga jednego sprawdzenia, `sowa`, a ono przechodzi, gdy przeszły `tests`, `macos` i `speed`. Oba komentarze w PR wstawia program w Sowie, [tools/comment](../tools/comment/).

Czasy kompilacji i działania w różnych ustawieniach, w tym z Cranelift, są w [docs/compilation.md](../docs/compilation.md).

## Nowa wersja

**Każda nowa wersja zwiększa ostatnią liczbę o 1**, także gdy psuje programy: po 0.3.0 jest 0.3.1, a potem 0.3.2. Środkową i pierwszą liczbę zmień tylko na wyraźną prośbę człowieka. Numer nie ostrzega więc przed zmianami, które psują programy. Wymienia je opis wydania, w części „What may break your program”. Biblioteki mają [własne zasady](../docs/libraries.md#od-001-do-100).

1. W PR zmień `version` w `Cargo.toml` i `Cargo.lock`. Gdy zmienia się środkowa albo pierwsza liczba, popraw też wersję w `README.md` i `README.pl.md`. CI zbuduje pliki dla macOS i Linuksa, na ARM i x86-64, i sprawdzi instalację na komputerze bez Rusta.
2. Po scaleniu oznacz commit z `main` tagiem z tą samą wersją: `git tag v0.3.1 && git push origin v0.3.1`.
3. CI zakłada szkic wydania z tymi plikami, ich SHA-256 i `install.sh`. Uzupełnij opis i opublikuj szkic. Od tej chwili instaluje się nowa wersja.

Pliki buduje [release.yml](../.github/workflows/release.yml).

## Pliki

| Plik | Co robi |
|---|---|
| `src/lexer.rs` | tokeny z wcięciami (`Indent`/`Dedent`), literały `html"..."`, linie `desc`/`doc`/`why` |
| `src/parser.rs` | drzewo składni (`src/ast.rs`) z plików `.sowa` i z bloku `sowa` w Markdownie |
| `src/project.rs`, `src/toml.rs` | `sowa.toml`, pliki z `src/` i `impl/`, nagłówki i bloki z `docs/`, CODEOWNERS |
| `src/html.rs` | w jakim miejscu strony stoi każda wartość z `html"..."` i gdzie wstawić jej nie wolno |
| `src/env.rs` | nazwy całego programu: typy, warianty, funkcje; wbudowane typy i funkcje |
| `src/check.rs` | reguły projektu (niżej) |
| `src/names.rs` | czy każda nazwa, typ i funkcja w kodzie i w testach istnieje, brakujące argumenty, `try` i warunki typów |
| `src/codegen_rs.rs` | Rust dla `sowa build` i `--release`: każda funkcja w osobnym pliku; typy znane w kompilacji jako typy Rusta (`i64`, `Str`, `Strs`, `Rc<Vec<T>>`, `struct`, `enum`), reszta jako dynamiczne `V`; błędy przez `?`, lambdy jako domknięcia |
| `src/codegen_rs/unions.rs` | warianty jako `struct`, a unie jako `enum` Rusta: tworzenie, `match`, `is`, `as`, `try` |
| `src/codegen_rs/par.rs` | które pętle można podzielić między wątki i jak zmienia się w nich każda zmienna |
| `src/fuse.rs` | dla `sowa build` i `--release`: łączy pętlę, która buduje listę, z pętlą, która raz po niej przechodzi |
| `src/vm.rs` | program w pamięci dla `sowa test` i `run`: drzewo składni zamienione na domknięcia, `Int` i `Bool` w rejestrach, zmienne w ramkach na wspólnym stosie |
| `src/watch.rs` | `--watch`: wykrywanie zmian i ponowne uruchamianie polecenia |
| `src/native/program.rs`, `func.rs` | własny kompilator: funkcje osiągalne z `main` i kolejne etapy, od drzewa do rozkazów |
| `src/native/lower.rs`, `expr.rs`, `call.rs`, `flow.rs` | drzewo składni zamienione na kod pośredni (`ir.rs`): wartości, wyrażenia, wywołania, instrukcje; tu powstają zwolnienia pamięci |
| `src/native/inline.rs`, `opt.rs`, `reuse.rs`, `choose.rs` | przyspieszanie kodu pośredniego: małe funkcje w miejscu wołania, bez powtórzonych działań i sprawdzeń, krótkie `if` bez skoku |
| `src/native/arm.rs` | kod pośredni zamieniony na rozkazy ARM64, z przydziałem rejestrów; jedyny plik, który zna procesor |
| `src/native/image.rs`, `sha.rs`, `build.rs`, `template.rs` | plik wykonywalny z gotowego programu bez kodu, z podpisem |
| `src/native/jit.rs` | kod w pamięci dla `sowa run --native` |
| `src/native/data.rs`, `help.rs` | dane programu (typy, stałe, teksty) i funkcje runtime, które woła kod maszynowy; `help.rs` jest częścią runtime |
| `src/late.rs` | które kolekcje żądanie może zapisać po wysłaniu czegoś, po `clock.sleep`, po `threads.map` albo po liczeniu skrótu hasła, więc serwer musi ich pilnować |
| `src/waits.rs` | czekanie w `db.transaction` |
| `src/returns.rs` | drogi bez `return` |
| `src/moves.rs` | analiza dla `native/`, `vm.rs` i `codegen_rs.rs`: który odczyt zmiennej jest ostatni i może przenieść wartość zamiast ją klonować oraz które pole i wartość słownika można wyjąć, bo zaraz dostaną nową |
| `src/dirs.rs` | katalogi w `src/`: reguły i zamiana `sales.orders.total(x)` na wywołanie funkcji, tak jak przy bibliotekach |
| `src/library.rs` | biblioteki z `[libraries]`, także te, których używają inne: wczytanie, reguły, zamiana `slownie.amount(x)` na wywołanie funkcji, a `slownie.Currency` na typ |
| `src/gitlib.rs`, `src/sha384.rs` | biblioteki z gita: `sowa add` i `sowa update` z ostrzeżeniem przed świeżą wersją, pobieranie źródeł do `.sowa/libs/`, ich hash przy każdym wczytaniu i ponowne pobranie w `sowa check --ci` |
| `src/rustlib.rs` | biblioteki z kodem w Ruście: reguły, ostrzeżenie, kompilacja przez cargo i nakładka, która zamienia wartości Sowy na typy Rusta |
| `src/review.rs` | `sowa review`: porównanie dwóch wersji projektu, kategorie, raport |
| `src/results.rs` | zmienione wyniki w `sowa review`: które funkcje porównać, porównanie, opis |
| `src/uses.rs` | użycie zasobów w `sowa review`: nowe, zmienione i usunięte wywołania |
| `src/graph.rs` | graf wywołań i typów programu, dla `src/results.rs` i `src/uses.rs` |
| `src/solver.rs` | czy jeden warunek wynika z drugiego, z kontrprzykładem, dla `sowa review` |
| `src/prove.rs` | dowody: linie `proof` dla `sowa check` i warunki wyniku dla `sowa review` |
| `src/prove_random.rs` | test dowodów na losowych programach |
| `src/algebra.rs` | rachunki dla `solver.rs` i `prove.rs`: ułamki, wielomiany, układy nierówności, szukanie sprzeczności |
| `src/cases.rs` | lista testów projektu: przykłady, property, proof, bloki `test`, warunki wyniku na losowych danych, bloki sowa z docs/ |
| `src/mutate.rs` | testy mutacyjne: lista mutantów, uruchomienie, raport |
| `src/guard.rs` | limit pamięci mutanta i wspólne miejsca na mutanty dla wszystkich poleceń `sowa` |
| `src/ask.rs` | `sowa ask`: dane do pytań, wybór i sprawdzenie przykładów, raport |
| `src/docslock.rs` | powiązania opisów z symbolami, hashe, uwagi i zapis `docs.lock` |
| `src/ci.rs` | `sowa check --ci`: zatwierdzenie z API GitHuba i zmienione pliki od niego |
| `src/sign.rs` | `[review]`, `sowa review --approve` i sprawdzenie podpisanego zatwierdzenia |
| `src/rust.rs` | wywołanie rustc dla `build` i `--release`: flagi dla programu i dla testów, runtime jako biblioteka, cache w `.sowa/` |
| `src/rtlib.rs`, `build.rs` | kompilacja runtime do bibliotek: `unwind` (Server), `back` (Server, który liczy w `threads.map`), `abort` i `mini` (z `ministd.rs`); `build.rs` wbudowuje je w `sowa`, razem z dwoma gotowymi programami bez kodu, z których powstaje plik z `sowa build --native` |
| `src/dump.rs` | `sowa dump ETAP ŚCIEŻKA`: wynik jednego kroku kompilacji jako tekst. Służy do porównań z [kompilatorem w Sowie](../compiler-sowa/docs/compiler.md) i tworzy dla niego szablony programów (`sowa dump template KATALOG`) |
| `src/sowa.js` | uruchamia program z `--target wasm`: daje mu wejście, wyjście, argumenty, zegar, losowanie, a gdy strona pozwoli, także obraz, klawisze, dźwięk i pliki. `sowa build` zapisuje go obok programu |
| `src/codegen_js.rs` | generator dla `--target js`: funkcje z `src/` bez uprawnień i to, czego używają, jako moduł JavaScriptu |
| `src/runtime.js` | runtime dla `--target js`: kwoty, typy, JSON, teksty i listy w JavaScripcie. Generator dokleja go na początku modułu i z jego treści wie, których typów i funkcji wbudowanych nie ma |
| `src/okno.html` | gotowa strona dla programu z `Window`, zapisywana jako `.sowa/index.html` |
| `src/ministd.rs` | zastępuje `std` w małych programach na macOS: wejście i wyjście, zmienne środowiska, czas, pamięć, początek programu |
| `src/runtime.rs` | runtime: moduł kompilatora dla `vm.rs` i `sowa run --native`, część programu z `sowa build --native`, a przy rustc osobna biblioteka; te same wartości, typy, JSON, baza przez FFI do SQLite, Http przez libcurl, generator losowych danych, raport z testów, okno i dźwięk na macOS (moduły `mac` i `mac_sound`) i na stronie (moduł `page`), okno i dźwięk na Linuksie (moduły `x11` i `linux_sound`) i wątki dla pętli równoległych (moduł `par`) |
| `src/runtime/server.rs` | serwer HTTP (`Server`) na kqueue albo epoll: moduł runtime w osobnym pliku. `rtlib.rs` wstawia go do `runtime.rs`, więc biblioteka dla programów to dalej jeden plik |
| `src/runtime_random.rs` | test na losowych danych: szybkie funkcje na tekstach z `runtime.rs` dają to samo co proste wersje z biblioteki standardowej |

## WebAssembly

`sowa build --target wasm` kompiluje ten sam kod Rusta co `sowa build`, tylko z `rustc --target wasm32-wasip1`, i zapisuje `.sowa/app.wasm` oraz `.sowa/sowa.js`, a dla programu z `Window` także stronę `.sowa/index.html`. Jak uruchomić to na stronie, pokazuje [browser.md](../docs/browser.md).

`sowa.js` to moduł bez zależności, z dwiema funkcjami:

- `load(source, { env })` pobiera i kompiluje program. Wystarczy raz. `source` to adres albo bajty pliku, np. w Node `await load(readFileSync(".sowa/app.wasm"))`. Wynik ma też [funkcje z `src/`](../docs/browser.md#wołanie-funkcji-z-javascriptu), np. `app.sales.discount.percent(12)`. `env` to zmienne środowiska dla tych funkcji: z `{ SOWA_LANG: "pl" }` ich błędy są po polsku. Można je pominąć.
- `run(app, { input, args, env, write, canvas, signal, sound, files })` uruchamia go od początku, z nową pamięcią, i zwraca `{ code, output, errors }`: kod wyjścia, to, co wypisał, i to, co trafiło na stderr. Wszystkie opcje można pominąć. `input` to tekst albo `Uint8Array`, `args` to argumenty programu, a `env` zmienne środowiska. `write` dostaje kolejne kawałki wyjścia jako `Uint8Array`; wtedy pole `output` jest puste. Przydaje się, gdy program wypisuje dane, które nie są tekstem, albo bardzo dużo tekstu.
  - `canvas` to element strony na obraz z `Window`. Mały obraz jest powiększany całkowitą liczbę razy, a większy od karty zmniejszany, chyba że strona sama wpisze elementowi `style.width`. Klawisze działają, gdy element jest aktywny.
  - `signal` (z `AbortController`) zamyka okno, tak jak Cmd+W na komputerze: `window.is_open()` daje fałsz i program sam się kończy.
  - `sound: true` pozwala grać przez `Speaker`.
  - `files` to miejsce na pliki z `dir`, np. `localStorage`. Klucz to katalog i ścieżka (`plansze/tasman.etp`), a każdy znak wartości to jeden bajt. Gdy miejsca zabraknie, zapis daje `FileRefused`.

Funkcje dla JavaScriptu dodaje `src/codegen_rs/js.rs`. Każda to eksport `app.wasm` o nazwie `sowa:` i nazwie funkcji:

- **Argumenty i wynik przechodzą jako JSON,** czytany i sprawdzany tak samo jak w serwerze. Krótkie wywołanie trwa ok. 2 µs, więc pętlę po wielu danych lepiej napisać w Sowie i przekazać całą listę.
- **Pamięć jest wspólna dla kolejnych wywołań,** a osobna od `run`. Powstaje przy pierwszym wywołaniu, a po przerwanym programie (np. zbyt głęboka rekurencja) następne dostaje nową.
- **Kwota powyżej ok. 90 bilionów to błąd,** bo liczba w JavaScripcie zgubiłaby grosze.
- **Program jest większy** o ok. 0,1 MB i kilka kB na każdą funkcję: `hello` ma 0,35 MB zamiast 0,25, a `bmd` 0,96 zamiast 0,79.

- **Zasoby:** `Terminal`, `Clock`, `Random`, `Files`, `Window`, `Speaker` i `Threads`. Inny zasób to błąd z linią `sowa.toml`, zanim ruszy rustc. Gdy strona nie dała `canvas`, `sound` albo `files`, a program tego używa, kończy się błędem, który mówi, czego brakuje.
- **Wejście trzeba podać z góry.** Program nie może poczekać, aż ktoś coś wpisze.
- **Program z oknem oddaje wątek przy każdym `show`,** więc strona działa normalnie. Wymaga to JSPI (`WebAssembly.Suspending`): Chrome i Edge od 137, Firefox od 153, Safari od 27, Node od 25. W starszej przeglądarce `run` kończy się błędem z tą listą.
- **Bez okna `run` zajmuje wątek aż do końca programu.** Dłuższe obliczenia uruchamiaj w workerze, bo inaczej strona przestanie odpowiadać.
- **Rekurencja jest płytsza.** Jej granicę wyznacza stos silnika JavaScriptu, a nie Sowa. Po przekroczeniu program kończy się tak jak zawsze: `błąd programu: zbyt głęboka rekurencja` i kod 1, ale może przepaść tekst, który czekał w buforze.
- **Jeden wątek.** [Pętle równoległe](#pętle-równoległe) i `threads.map` działają po kolei. Zegar podaje czas UTC.
- **Najwyżej 4 GB pamięci**, bo adresy są 32-bitowe.
- **Runtime kompiluje się przy pierwszym budowaniu projektu** (ok. 8 s) i zostaje w `.sowa/`. Nie jest wbudowany w `sowa`, żeby do jej zbudowania wystarczał zwykły Rust.
- `--target` nie łączy się z `--native` i `--panic-abort`, a `sowa run` i `sowa test` go nie mają. Testy uruchamia zwykłe `sowa test`.

`tests/wasm.rs` i `tests/natywny.rs` porównują w Node wyjście, komunikaty i kod wyjścia ze zwykłym programem. Okno, dźwięk i pliki sprawdza udawana strona `tests/wspolne/strona.mjs`, w Node od wersji 25 albo w Bunie. Bez rustc z `wasm32-wasip1` albo bez Node pomijają to z uwagą, a w CI zgłaszają błąd.

## Moduł JavaScriptu

`sowa build --target js` zapisuje `.sowa/app.js`: moduł z [tymi samymi funkcjami](../docs/browser.md#wołanie-funkcji-z-javascriptu), które ma `app.wasm`. Kiedy wybrać którą drogę, mówi [browser.md](../docs/browser.md). `src/codegen_js.rs` pisze kod funkcji, a `src/runtime.js` to gotowy początek modułu.

- **Zna tylko funkcje bez uprawnień,** więc nie ma w nim zasobów, `await` ani startu programu. Dlatego jest mały: nowa składnia dla zasobów go nie dotyczy.
- **Nieznana rzecz to błąd przy budowaniu.** Nową funkcję wbudowaną generator odrzuca sam, dopóki nie ma jej w `runtime.js`. Nie trzeba więc pamiętać o żadnej liście wyjątków.
- **`Int` i `Money` liczą się dokładnie.** `Int` ma w Sowie ten sam zakres co bezpieczna liczba w JavaScripcie, a `Money` to `BigInt` z 20 miejscami po przecinku.
- **Jedno wywołanie trwa ok. 0,2 µs** (`sales.discount` w Node 22 na Apple Silicon), bo dane nie przechodzą przez JSON.
- **Przeglądarka:** moduł używa `toWellFormed` i `with` z list, czyli Chrome i Edge od 111, Firefox od 119, Safari od 16.4.
- `--only` działa tylko z `--target js`, a `--target js`, tak jak `wasm`, tylko z `sowa build`.

`tests/js_module.rs` liczy w Node te same wyrażenia co `tests/wasm.rs` i porównuje moduł ze zwykłym programem, wiersz po wierszu, na projekcie `tests/js_module`. Nową konstrukcję dopisz właśnie tam.

## Pętle równoległe

Funkcja bez uprawnień niczego nie zmienia poza swoimi zmiennymi, więc obroty pętli łączy tylko to, co przechodzi w zmiennych z obrotu do obrotu. `src/codegen_rs/par.rs` ustala dla każdej takiej zmiennej, jak się zmienia:

| Zmienna | Co dostaje kawałek pętli |
|---|---|
| pętla tylko do niej dopisuje (lista, tekst, bajty, licznik `Int`), także przez funkcję, która robi tylko to | pustą; na końcu kawałki są sklejane po kolei |
| w każdym obrocie zmienia się o tyle samo | wartość policzoną z numeru obrotu |
| zwykle taka jak przed pętlą albo jak po poprzednim obrocie | przypuszczenie, sprawdzane po pętli |
| zależy od wszystkich wcześniejszych obrotów, ale jej liczenie to mała część pracy | wartość, którą wątek programu policzył wcześniej |
| stan, który często wraca do początkowego, jak po pustej linii w Markdownie | stan początkowy; poprzedni kawałek liczy dalej, aż trafi na ten sam stan |

Ostatni wiersz nie dotyczy liczb, rekordów z samych liczb i zmiennych, które tylko rosną: rzadko wracają do stanu początkowego. Skrót SHA-256 liczony w takich kawałkach byłby tylko wolniejszy.

Generator pisze pętlę w dwóch wersjach, podzielonej i zwykłej. Podzielona zostaje tylko wtedy, gdy cały kod, do którego dochodzi, używa funkcji runtime z listy bezpiecznych dla wątków. Pętla zaczyna zwyczajnie, a resztę wątki dzielą między siebie dopiero wtedy, gdy z czasu pierwszych obrotów widać, że się opłaci. Kawałek z błędem albo ze złym przypuszczeniem jest liczony jeszcze raz po kolei, więc komunikat błędu jest zawsze ten sam. Program z `Server` pętli nie dzieli.

Kawałek ze złym przypuszczeniem może trafić na pętlę, która prawie nigdy się nie kończy. Dlatego pętle `while`, do których dochodzi kod w wątku, pytają na początku obrotu, czy przerwać (`par::check`). Takie pytanie trwa dłużej niż dodanie dwóch liczb, więc pętla z licznikiem zmienianym o stałą mniejszą niż 64, bez drugiej pętli i bez wywołań funkcji programu, pyta raz na 64 obroty (`turn` w `src/codegen_rs/par.rs`). Uczenie sieci w `soai` na 20 wątkach skróciło się przez to z 1,55 do 1,28 s. Gdy taka pętla ma warunek `i < koniec`, a koniec się w niej nie zmienia, pytanie jest przed osobną pętlą na najwyżej 64 obroty, więc w najkrótszej pętli nie ma już nic poza kodem programu. Zliczanie wspólnych tagów 20 tysięcy wpisów na jednym wątku trwa przez to ok. 250 ms zamiast 305 ms.

Pętla nie jest dzielona, gdy przechodzi w niej z obrotu do obrotu numer, który zmienia się zawsze i nigdzie nie wraca do zera, np. `i = i + 1` w pętli wewnętrznej. Nie da się go zgadnąć, więc praca kawałków zawsze by przepadała.

- `SOWA_PAR=1` przy `sowa build` wypisuje wiersz dla każdej pętli, którą generator próbował podzielić: `convolve: pętla równoległa` albo `rank: pętla zwykła, bo w wątkach nie działa jeszcze: sort_by (w funkcji lowest)`. Pętli, której podzielić się nie da, bo każdy obrót zależy od poprzednich, tu nie ma.
- `SOWA_THREADS=1` przy uruchomieniu programu wyłącza wątki, a `SOWA_THREADS=n` ustawia ich liczbę. Serwer z `processes` ma przy `SOWA_THREADS=1` jeden proces.
- `SOWA_THREADS=test` dzieli na bardzo małe kawałki każdą pętlę, którą się da. `tests/petle.rs` porównuje tak wynik z `sowa run`, przy 1, 2, 7 i 20 wątkach także. Wszystkie małe programy sprawdza `SOWA_THREADS=test python3 tests/natywny/run.py target/release/sowa --tryb release`.

Duża lista w stanie pętli ogranicza podział. Lista jest wspólna tylko do pierwszej zmiany, więc kawałek, który robi na niej `replace_at`, kopiuje ją całą. Kopie ze wszystkich kawałków mogą mieć razem najwyżej 256 MB (`COPIES` w `mod par` w `src/runtime.rs`), a kopiowanie może trwać najwyżej połowę tego co praca kawałka. Gdy stan jest duży, kawałki są większe i jest ich mniej, a gdy wyszłoby ich mniej niż 4, pętla idzie po kolei, w miejscu i bez kopii. Listy, które pętla tylko wydłuża i zarazem czyta, kawałek oddaje od razu po pracy, więc mogą zająć razem 512 MB. Ile bajtów ma wartość, mówi `Val::weight`. Pilnuje tego test `duza_lista_nie_mnozy_pamieci` w `tests/petle.rs`.

Liczniki odwołań są zwykłymi liczbami, bez instrukcji atomowych (wyjątek: [`threads.map` w serwerze](#threadsmap-w-serwerze)). Wątek zmienia licznik tylko w tych wartościach, które sam utworzył w tej pętli. Zmiany liczników wspólnych wartości zapisuje i oddaje po pętli.

### `threads.map`

Generator (`threads_map` w `src/codegen_rs/par.rs`) wybiera jedną z dwóch dróg:

- **Lambda bez uprawnień** idzie przez `par::map`: te same wątki i ta sama lista bezpiecznych funkcji co przy pętlach, ale podział zaczyna się od razu, bez mierzenia. Pętle w środku lambdy idą wtedy po kolei. Dlatego gdy elementów jest najwyżej połowa liczby wątków, a w lambdzie są pętle do podzielenia, wątek programu liczy element sam i mierzy, ile dały jego pętle. Resztę rozdaje wątkom tylko wtedy, gdy tak będzie szybciej. Element z błędem też liczy jeszcze raz wątek programu. Gdy lambda używa czegoś spoza listy bezpiecznych, zostaje zwykłe `map`, a `sowa build` wypisuje uwagę z miejscem i powodem.
- **Lambda z `Http`** idzie przez `threads_http` w `src/runtime.rs`. Każdy element ma własny stos i działa w wątku programu. Gdy czeka na odpowiedź, runtime przełącza się na inny stos, a zapytania prowadzi `curl_multi`, najwyżej 16 naraz. Przełączanie to kilka instrukcji asemblera, osobno dla aarch64 i x86_64. Zapytania idą po jednym, gdy lista ma mniej niż 2 elementy, przy `SOWA_THREADS=1` i ze starszym libcurl (przed 7.66).

#### `threads.map` w serwerze

Serwer, który liczy w `threads.map`, dostaje rodzaj runtime `back` (`cfg(sowa_back)`). Inne serwery zostają przy `unwind`, więc niczego nie płacą. Wybiera go pierwsza linia programu, `rust::MAPS`. Kod jest w `par::back` w `src/runtime.rs`:

- **Zlecenie (`Job`) leży na stosie żądania**, które na nie czeka. Wątki biorą po jednym kawałku i przechodzą do następnego zlecenia, więc małe nie czeka za dużym. Ostatni wątek budzi serwer jednym bajtem w gnieździe (`crew::bell`).
- **Każde zlecenie ma swój numer**, zapisany w licznikach wartości, które utworzyło. Wątek zmienia zwyczajnie tylko liczniki ze swoim numerem, a zmiany pozostałych oddaje na końcu. Wątek serwera zmienia liczniki instrukcjami atomowymi, dopóki trwa jakieś zlecenie. Numerów jest 2^24 i wracają po kolei. Gdy żądanie trzyma wartości z numerem, który zaraz by wrócił, liczy po kolei.
- **Nic nie zniknie wątkom spod ręki**, bo żądanie trzyma wszystko, co widzi jego lambda, i kończy się dopiero po zleceniu, także po limicie czasu.
- **Transakcja trzyma całą bazę**, więc żądanie w `db.transaction` czeka na zlecenie bez oddawania wątku.
- **Limit czasu** sprawdza wątek przed każdym elementem, w pętlach `while` i w rekurencji. Strażnik z `limits` kończy program dopiero wtedy, gdy wątek przekroczy koniec czasu o jeszcze jeden limit (`overdue`).

Pilnuje tego `tests/server_threads.rs`.

`vm.rs`, `--native` i WebAssembly zamieniają `threads.map` na zwykłe `map`. Pilnują tego `tests/watki.rs` i złe użycia w `tests/wspolne/watki.rs`, a te drugie sprawdza też kompilator w Sowie.

## Testy pamięci

Kod maszynowy sam zwalnia pamięć, więc pomyłka w generatorze mogłaby zwolnić coś dwa razy albo wcale. Szuka tego kompilator zbudowany z kontrolą pamięci: zlicza bloki, których program nie oddał, i zamazuje oddane, więc użycie pamięci po zwolnieniu zmienia wynik albo przerywa program.

```sh
cd compiler
RUSTFLAGS="--cfg sowa_guard" cargo build --release --target-dir target/guard
python3 tests/natywny/wycieki.py target/guard/release/sowa          # programy testowe
python3 tests/natywny/run.py target/release/sowa --pamiec           # szczyt pamięci w tych, które dużo liczą
```

## Co sprawdza `sowa check`

- Sygnatura w `impl/` jest taka sama jak w `src/`, a każda funkcja z `src/` ma ciało w `impl/` w pliku o tej samej nazwie. Funkcja tylko w `impl/` jest prywatna dla swojego modułu.
- Nazwy typów, wariantów i funkcji są unikalne w pliku, a nazwy z plików wprost w `src/` w całym projekcie. Nieznane typy, nazwy i funkcje to błąd, a gdy taka nazwa jest w innym pliku, komunikat ją podaje (`jest sales.orders.total`).
- Katalogi w `src/` i pliki w nich mają nazwę z małych liter. Nazwa katalogu wprost w `src/` jest inna niż biblioteki i zmienne.
- Przypisanie do istniejącej nazwy bez `var` to błąd („jest niezmienne, użyj var”), a `var` o zajętej nazwie to przesłanianie. Nieużyte nazwy to uwaga.
- Uprawnienia nie są polami, elementami list ani wynikiem. Nie dostają też drugiej nazwy: nazwa uprawnienia stoi tylko przed metodą albo w argumencie, którego parametr jest uprawnieniem. Metody uprawnień są z listy (`Db`: `get`, `all`, `save`, `delete`, `transaction`; `DbRead`: `get`, `all`; `Clock`: `now`, `today`, `sleep`; `Http`: `post`, `get`; `Server`: `serve`; `Random`: `int`, `choice`, `token`; `Terminal`: `args`, `read`, `read_line`, `lines`, `chunks`, `read_bytes`, `write`, `write_bytes`, `write_error`, `exit`; `Window`: `is_open`, `show`, `set_title`, `pressed`, `held`; `Speaker`: `play`; `Threads`: `map`; `Files`: `read`, `lines`, `chunks`, `read_bytes`, `write`, `write_bytes`, `append`, `list`, `remove`; `ExecutableFiles`: `write`). Przy `Db`, `Terminal`, `Window`, `Speaker`, `Files` i `ExecutableFiles` sprawdza też liczbę, nazwy i typy argumentów (w `Db` typ tylko przy `collection`), a `x = terminal.write(…)` i `x = db.save(…)` to błąd, bo te metody nie mają wyniku. Metoda bez nawiasów (`terminal.args`) też jest błędem. Wyniku zapisu (`write`, `write_bytes`, `append`, `remove` w `Files` i `write` w `ExecutableFiles`) nie można pominąć. Uprawnienie przekazuje się tylko przez nazwę; `Db` można dać tam, gdzie `DbRead`.
- Parametry `main` to dokładnie zasoby z `[resources]` o tych samych typach (`Terminal`, `Window`, `Speaker`, `Threads`, `Clock` i `Random` bez ustawień dopisuje `src/project.rs` na podstawie `main` z `src/`), a `[resources.test]` ma tylko te nazwy. `args` i `input` zasobu `Terminal` mogą stać tylko w `[resources.test]`.
- W zasobie `Server` `listen` to adres z portem (bez niego `127.0.0.1:7777`), `cors` to `"*"` albo adres jednej strony bez ścieżki, a `static` to istniejący katalog w `impl/`, bez dowiązań symbolicznych po drodze. `Files` ma `dir` albo `static`, z tymi samymi regułami dla `static`, a `ExecutableFiles` tylko `dir`. Pole, którego typ zasobu nie ma, to błąd przy każdym typie.
- `only` przy zasobie w `[resources]` to niepusta lista modułów, w których wolno wywołać jego metodę. `src/only.rs` idzie od `main` za argumentami wywołań i zgłasza każde wywołanie metody w innym module, także w funkcji prywatnej, w lambdzie i na `tx` z `db.transaction`. Funkcji, do których zasób z `main` nie dochodzi, nie sprawdza. W `[resources.test]` `only` to błąd.
- Nic w `db.transaction` nie czeka na `Http`, `Tcp` ani `clock.sleep`, także w funkcji i w lambdzie ze zmiennej, którą transakcja wywołuje. Lambdy schowanej w liście `src/waits.rs` nie śledzi.
- Typ `Request` ma tylko pola, które serwer wypełnia (`method`, `path`, `query`, `body`, `headers`, `cookies`), a `body` to `String` albo `Bytes`. Funkcja z `web.serve` zwraca tylko odpowiedzi, które serwer umie wysłać. Ich treść stoi w `body`, adres w `Redirect` w `to`, a metody w `MethodNotAllowed` w `allow`. Każda może mieć jeszcze `cookies`. Inne pole albo same `Bytes` w `body` odpowiedzi to błąd, z podpowiedzią o `File`.
- `headers` i `cookies` to rekordy, w których każde pole ma typ `String | NoField`, a nazwa tylko litery ASCII, cyfry i `_`. Pole `cookie` w nagłówkach to błąd, bo ciasteczka mają własne miejsce.
- Atrapa ma sygnaturę `(HttpRequest) -> HttpResponse` albo `(Bytes) -> Bytes` i stoi w `tests/`.
- `match` z jedną wartością o znanym typie obsługuje każdy wariant albo ma `_`. `_` nie jest nazwą: w `_ = …`, `for`, lambdzie i wzorcu może się powtarzać, ale `var _` i odczytanie `_` to błędy.
- Zmienne lokalne mają typ wartości: z przypisania, z elementu listy w `for` i we wzorcu `[a, b]`, z parametru lambdy w `map`, `filter` i `sort_by`, z wariantu we wzorcu `Wariant v`. Wyrażenia dostają typ ze stałych, pól, wyników funkcji, konstruktorów, operatorów, `as`, `with`, `try` i metod list. Gdy typ jest znany, błędem jest: argument, który nie pasuje do parametru funkcji, `return` z wartością spoza wyniku, warunek `if` i `while` oraz argumenty `&&`, `||` i `not` inne niż `Bool`, porównanie wartości różnych typów, arytmetyka na czymś innym niż liczby (`+` łączy też teksty i listy), `var` z wartością innego typu i pole rekordu albo wariantu z wartością innego typu. Porównywane są też typy elementów list i słowników (`List<Float>` nie jest `List<Money>`). Nieznany typ niczego nie blokuje. `Int` pasuje tam, gdzie `Money` albo `Float`, ale zmienna, lista i słownik z `Float` albo `Money` nie przyjmują wartości `Int` bez zamiany: `lista łączy Int i Float; napisz to_float(n)`, `x ma typ Int, a dostaje Money; zacznij od to_money(n, 2)`. Literał całkowity sam bierze typ z miejsca, także ten przy `var`.
- Lambda nie pasuje do żadnego typu: `twice ma parametr n: Int, a dostaje lambda`. Nie ma pól i nie da się jej zamienić na tekst, JSON ani HTML, ani zapisać w bazie: `to_string bierze wartość, a dostaje lambdę`. Odwrotnie, `xs.map(3)` to `map bierze lambdę, a dostaje Int`.
- Przypisanie w lambdzie do `var` spoza niej to błąd, bo lambda ma kopię zmiennej: `sum jest spoza lambdy map, więc przypisanie w niej ginie; napisz pętlę for`.
- `Money` i `Float` nie mieszają się w działaniach, porównaniach, parametrach, polach ani wynikach. Liczba z kropką bierze typ z miejsca, w którym stoi: z parametru, pola, wyniku, drugiej strony działania, warunku typu, elementu listy. Bez tego jest `Float`.
- Metody mają tylko listy (`map`, `filter`, `reverse`) i uprawnienia. `s.trim()` i `m.get("a")` to błąd z podpowiedzią `trim(x)`, `get(x, …)`, a funkcja wbudowana bierze argumenty po kolei, bez nazw.
- `put(m, k, v)`, `drop_key(m, k)` i `replace_at(xs, i, x)` bez przypisania to błąd, bo słownik i lista się nie zmieniają, tylko powstaje nowa wartość. Błędem jest też `return` bez wartości w funkcji z wynikiem i [droga bez `return`](../docs/design.md#funkcje).
- Zapisy z innych języków (`m["a"]`, `{}`, `print`, `break`, `1 << 2`, `0xff`, `NaN`) dają błąd z odpowiednikiem w Sowie, np. `nie ma indeksowania [ ]: element listy albo bajt daje at(xs, i), a wpis słownika get(m, k); zmienia je xs = replace_at(xs, i, x) i m = put(m, k, v)`.
- `as` nie przelicza wartości, więc zamiana, która nigdy się nie uda, to błąd z podpowiedzią: `String nigdy nie jest Float; liczbę z napisu daje parse_float(s)`. Tak samo `String` na `Int`, `Money`, `Date`, `DateTime`, `Bytes` i słownik z kluczem innym niż `String`, `Float` na `Int` i `Money`, `Money` na `Float`, `Bytes` na `String`.
- Wartość, która może być błędem (`get`, `parse_float`, `to_text`, `files.read`), nie wejdzie do działania, pętli, argumentu ani wyniku bez `as … or`, `match` albo `try`: `+ dostaje Int | NoKey; obsłuż NoKey`. Błędem może być wariant albo rekord.
- Tak samo pole, które może mieć `NoValue` albo `NoField`: `return dostaje String | NoValue z t.deadline; obsłuż NoValue`. Wystarczy, że ta sama funkcja sprawdza to pole przez `is`, `==` albo wcześniejszy `match`; checker nie śledzi, w której gałęzi. Zmiennej (`d = t.deadline`) i pól z innymi wariantami nie sprawdza: tam zły typ wychodzi dopiero jako błąd programu.
- Kluczem słownika jest `Int`, `String`, `Bool`, `Date`, `DateTime` albo wariant bez danych. `for` działa tylko na liście.
- Konstruktor rekordu i wariantu dostaje dokładnie swoje pola po nazwie. `==` z wariantem z danymi to błąd (trzeba `is`).
- Błędy funkcji po `try` mieszczą się w wyniku funkcji, w której stoi `try`. W lambdzie `try` działa tylko wprost w `db.transaction(tx => …)`. W każdej innej, także zapisanej w zmiennej, to błąd, bo nie kończy funkcji.
- Działanie po `or` ma nawias: `(get(m, k) as Int or 0) + 1` albo `… or (0 + 1)`.
- Każda linia `proof` ma dowód. Gdy go nie ma, błąd pokazuje dane, dla których twierdzenie nie zachodzi, albo mówi, czego kompilator nie umie.
- Kolejność pod sygnaturą: `desc`, `doc`, `why`, `example`, `property`, `proof`. Pliki i nagłówki z `doc`/`why` istnieją, a `{Symbol}` w `desc` i w `docs/` wskazuje typ albo funkcję.
- `tests/`: pod `fn` stoją same testy, sygnatura jest taka sama jak w `src/`, a plik leży pod tą samą ścieżką. Nieznana, prywatna albo cudza funkcja, `desc` i `fn` bez testu to błędy. Nowa funkcja z ciałem jest tylko do testów: wołanie jej z `src/` albo `impl/` to błąd. Kroki bloków `test` i przykładów w `tests/` przechodzą te same sprawdzenia typów co kod.
- `run_main` działa tylko w `example`, `test` i w bloku `sowa` w `.md`. Każdy zasób `main` musi mieć wpis w `[resources.test]`, a `main` z `Server` nie da się tak uruchomić.
- Uwagi: `desc` dłuższy niż 3 linie, więcej niż 3 przykłady, property i proof razem, przykład dłuższy niż 5 linii, opis z `docs.lock` do przejrzenia.

## Reguły, których nie ma w specyfikacji

Kompilator musiał jakoś rozstrzygnąć rzeczy, których [specyfikacja](../docs/design.md) jeszcze nie opisuje. To propozycje do przejrzenia, a nie decyzje:

- **Literał `html"..."`.** W jednej linii kończy się na `"` poza `{}`. `html"` na końcu linii zaczyna literał wieloliniowy, który kończy linia zaczynająca się od `"`; wspólne wcięcie jest usuwane. Kompilator czyta tekst literału jak przeglądarka i wstawia wartość według miejsca:
  - w treści strony zamienia `& < > " '`, a `Html` i listy `Html` wstawia bez zmian,
  - w atrybucie w cudzysłowie albo w apostrofach robi to samo, a w `Html` zamienia `< > " '`,
  - na początku adresu w `href`, `src`, `action`, `formaction`, `data` i `xlink:href` przepuszcza adresy `http`, `https`, `mailto`, `tel` i adresy bez schematu, np. `/faktury/1`. Każdy inny, np. `javascript:…`, zamienia na `about:invalid`,
  - między atrybutami przyjmuje tylko `Html` z całymi atrybutami: `<input{checked}>`, gdzie `checked = html" checked"`. Atrybuty z kodem i z adresami muszą stać wprost w tagu.

  W pozostałych miejscach escapowanie nie chroni, więc wartość to błąd `sowa check`: w `<script>` i `<style>`, w `onclick` i innych `on…`, w `srcdoc`, w adresie `javascript:`, w nazwie tagu i atrybutu, w atrybucie bez cudzysłowu i w komentarzu. Tag, komentarz i skrypt muszą się kończyć w tym samym literale, w którym się zaczęły. Danych do skryptu używa się przez atrybut: `<button data-name='{name}'>`.
- **`try f(...)`.** Stoi tylko przed wywołaniem funkcji z programu, metodą uprawnienia z błędami (`ksef.post(...)`, `files.read(...)`) albo funkcją wbudowaną z błędami (`parse_int`, `parse_ints`, `parse_float`, `parse_money`, `parse_date`, `get`, `to_text`). Pierwszy wariant wyniku to sukces, a jeśli wartość pasuje do reszty wariantów, funkcja z `try` od razu ją zwraca. W przykładzie taki wynik to niezaliczony test.
- **`tekst as Rekord`.** Tekst zaczynający się od `{` albo `[` to JSON, a inny to dane formularza (`application/x-www-form-urlencoded`) z kluczami `lines[0].name`. Brakująca lista w formularzu i w danych z bazy to pusta lista, jeśli pozwala na to jej warunek, a w JSON-ie spoza programu dane wtedy nie pasują. `tekst as List<T>` i `tekst as Map<String, V>` czytają tylko JSON, a `{}` nie jest pustą listą. Kwoty w JSON-ie nie przechodzą przez liczby zmiennoprzecinkowe.
- **`NoValue`.** `null` w JSON-ie i brakujące pole, gdy typ pola go dopuszcza. Pole typu `List<T> | NoValue`, którego nie ma, to `NoValue`, a nie pusta lista.
- **`NoField`.** Brakujące pole, gdy typ pola go dopuszcza; ma wtedy pierwszeństwo przed `NoValue` i pustą listą. `null` pasuje tylko do `NoValue`. `to_json` i baza pomijają pole z `NoField`, a `NoField` w liście albo w słowniku to błąd programu, bo nie miałby tam czego pominąć.
- **Granice danych z zewnątrz.** Niepusty tekst bez `=` nie jest formularzem, więc nie pasuje do żadnego rekordu. Liczba w cudzysłowie pasuje do `Money`, a do `Int` i `Float` tylko w formularzu. JSON i formularz spoza programu mają najwyżej 1000 poziomów zagnieżdżenia, bo każdy zajmuje miejsce na stosie; dane z bazy tej granicy nie mają. Czas odczytu rośnie proporcjonalnie do długości danych, także przy typach, które zawierają same siebie: obiekt sprawdzony już z unią nie jest czytany drugi raz, a komunikat o błędzie pokazuje najwyżej 200 bajtów danych.
- **Baza.** `db.get<T>(kolekcja, key:)` zwraca `T | NoRow`, `db.all<T>(kolekcja)` zwraca listę po kluczu, `db.save(kolekcja, key:, value:)` zapisuje albo nadpisuje, a `db.delete(kolekcja, key:)` usuwa. Zapisane dane, które nie pasują do `T`, to błąd programu; komunikat podaje kolekcję, a klucza nie, bo bywa tajny. `db.transaction(tx => ...)` zwraca wynik lambdy albo `DbError`; transakcje na jednej bazie idą po kolei. Cofa ją błąd bazy, błąd programu, panika i `try` z błędem w jej lambdzie. `return` i `or return` ją zatwierdzają, także gdy zwracają błąd. Transakcja w transakcji cofa tylko siebie, chyba że jej błąd też przekaże `try`. W SQLite to jedna tabela `(collection, key, value)` z wartością w JSON-ie. Plik działa w trybie WAL, a `synchronous` ma wartość domyślną systemowego SQLite: na macOS `NORMAL`, na Linuksie `FULL`. Program z rustc czyta rekordy z `db.all` prosto do struktur, a gdy JSON ma inną postać, niż daje `to_json`, zwykłą drogą, z tym samym wynikiem.
- **Kolekcje w pamięci.** Kolekcja, którą program czyta przez `db.all` drugi raz, zostaje w pamięci jako gotowa lista, a następne zapisy trafiają w niej na swoje miejsce. Na jedną bazę przypada najwyżej 32 MB, a większa kolekcja jest za każdym razem czytana z bazy. Zmianę zrobioną przez inny program zdradza `PRAGMA data_version`, sprawdzane przed każdym użyciem listy. Po błędzie bazy i po cofniętej transakcji pamięć jest pusta.
- **Baza w serwerze.** Żądania, które przyszły w tej samej chwili, serwer zatwierdza razem, a odpowiedzi wysyła dopiero potem. Program tego nie widzi. Gdy coś się nie uda albo program zacznie robić coś poza bazą, np. użyje `Http`, serwer cofa całość, obsługuje te same żądania od nowa, każde osobno, i przez sekundę nie zatwierdza razem. Czas w logu nie obejmuje wspólnego zatwierdzenia. Dziennik SQLite (WAL) przepisuje do pliku bazy osobny wątek, więc żądania na to nie czekają. Przy ciągłym zapisie dziennik ma ok. 16 MB.
- **Serwer.** `web.serve(req => ...)` buduje rekord `Request` z programu (albo `HttpRequest`, gdy go nie ma): `method` to `Get`, `Post`, `Put`, `Patch` albo `Delete`, inne metody dostają 405, a `HEAD` to `Get` bez treści w odpowiedzi. `path` i `query` są takie jak w żądaniu: `%XX` w `query` rozwija `as`, a w `path` zostaje. `body` przy `Get` jest puste. Gdy ma typ `String`, treść musi być w UTF-8, a inna dostaje 400; przy `Bytes` program dostaje każdą. Kody odpowiedzi zebrane są w `RESPONSES` w `src/runtime.rs` i w [design.md](../docs/design.md#serwer). `Content-Type` wynika z wartości w `body`: `Html` to `text/html`, `String` to `text/plain`, `File` typ z końcówki nazwy, reszta `application/json`. Błąd programu to 500 z treścią „Błąd programu.” i wpis na stderr.
- **Strona z innego adresu.** Z `cors` serwer dodaje `Access-Control-Allow-Origin` do każdej odpowiedzi, także do błędów, i odpowiada 204 na `OPTIONS` dowolnej ścieżki, z metodami `GET, POST, PUT, PATCH, DELETE`, nagłówkiem `Content-Type` i tymi, które program ma w `Request.headers`. Bez `cors` `OPTIONS` dostaje 405.
- **Zapis z obcej strony.** `POST`, `PUT`, `PATCH` i `DELETE` dostają 403, gdy `Sec-Fetch-Site` jest inne niż `same-origin` i `none`, a bez tego nagłówka, gdy adres w `Origin` nie zgadza się z `Host`. Wyjątkiem jest `Origin` równy `cors` i `cors = "*"`. Żądanie bez obu nagłówków nie pochodzi z przeglądarki, więc przechodzi.
- **Nagłówki.** Nazwa pola porównuje się bez wielkości liter, a `_` znaczy `-`. Nagłówek, który ma `_` w nazwie, program widzi jako brak, bo za reverse proxy można nim podszyć się pod prawdziwy. Powtórzony nagłówek łączy się przez `, `.
- **Ciasteczka.** Nazwa musi zgadzać się co do znaku, a z dwóch o tej samej nazwie liczy się pierwsze. Zły zapis `%XX` to brak ciasteczka. W odpowiedzi wychodzą tylko te, które różnią się od przysłanych: `Path=/; Max-Age=34560000; HttpOnly; SameSite=Lax; Secure`, a usuwane z `Max-Age=0`. Odpowiedź z `Set-Cookie` ma też `Cache-Control: no-store`. `Secure` znika, gdy `Origin` to `http://localhost`, `http://127.0.0.1` albo `http://[::1]`.
- **Plik w odpowiedzi.** PROPOZYCJA: wbudowany rekord `File(name: String, content: Bytes)` daje `Content-Type` z końcówki nazwy, `Content-Disposition` i `X-Content-Type-Options: nosniff`. `inline` mają pdf, png, jpg, jpeg, gif, webp, avif i txt, a `attachment` z własnym typem csv, json, zip, docx i xlsx. Reszta, także html i svg, wychodzi jako `application/octet-stream`. Nazwa ze znakami spoza ASCII idzie drugi raz w `filename*=UTF-8''…`. Ma najwyżej 200 bajtów, a dłuższa traci koniec przed rozszerzeniem. `File` w liście albo w polu rekordu to błąd programu, jak `Bytes` w JSON-ie. Reguły są w `out_file` w `src/runtime.rs`.
- **Pliki strony.** Adres kończący się na `/` to `index.html` w tym katalogu. `sowa run` czyta plik z dysku przy każdym żądaniu, więc zmianę widać po odświeżeniu strony, a `sowa build` wkłada pliki do programu. Pliki ukryte (nazwa od kropki) i dowiązania są pomijane. Nie ma `ETag` ani `Cache-Control`.
- **Http.** `ksef.post(path, body)` wysyła `POST url + path` z tokenem `Bearer` ze zmiennej z `token_env` i zwraca `HttpResponse` albo `HttpError` (brak połączenia, 10 s bez odpowiedzi, odpowiedź dłuższa niż 64 MB). Ścieżka, która nie jest pusta i nie zaczyna się od `/` ani `?`, mogłaby zmienić serwer, więc to też `HttpError`, z powodem na stderr. Za przekierowaniem runtime nie idzie. Z `fake = "f"` woła czystą funkcję `f` z programu, po tym samym sprawdzeniu ścieżki.
- **Tcp.** PROPOZYCJA: [jedno połączenie z serwerem z `url`](../docs/design.md#połączenie-z-serwerem-tcp), dla bibliotek. Program wysyła i odbiera naraz, więc duże dane w obie strony się nie zakleszczą. TLS robi Secure Transport na macOS i OpenSSL na Linuksie, ładowane przy pierwszym użyciu. W programie z `Server` połączeń jest do 10, po jednym na rozmowę, a żądanie, które czeka na odpowiedź, oddaje wątek innym (`mod crew` w `runtime.rs`).
- **Alias unii.** PROPOZYCJA: po `type LoadError = NotFound | Unreadable` typ `type ImportError = LoadError` bez warunku to inna nazwa tej samej unii, więc `match` na `ImportError` obsługuje `NotFound` i `Unreadable`, a `try` przepuszcza je do wyniku z `ImportError`. Z warunkiem (`type Small = Int(value < 10)`) to zawężenie, jak dotąd.
- **Wyrażenia regularne.** `matches(tekst, wyrażenie)` zna znaki, `.`, klasy (`[a-z]`, `[^,]`, `\d`, `\w`, `\s` i ich wielkie odpowiedniki), `^`, `$`, nawiasy z `|` i powtórzenia (`?`, `*`, `+`, `{2}`, `{2,}`, `{2,5}`). Wyrażenie pasuje w dowolnym miejscu tekstu, więc do sprawdzenia całego trzeba `^…$`. Czas rośnie liniowo z długością tekstu przy każdym wyrażeniu, więc tekst od obcego klienta nie zatrzyma serwera. Dlatego nie ma odwołań do grup (`\1`) ani `(?=…)`. Powtórzenia są rozpisywane (`a{3}` to `aaa`), a wyrażenie ponad 10 000 znaków po rozpisaniu albo z ponad 200 nawiasami jeden w drugim to błąd programu. Program pamięta użyte wyrażenia, żeby nie czytać ich od nowa. Zajmują one najwyżej 32 MB, także gdy każde zapytanie przynosi inne.
- **Zegar.** `clock.now()` to `DateTime` w czasie lokalnym (w przeglądarce w UTC), `clock.utc()` to ta sama chwila w UTC, a `clock.today()` to `Date`. `clock.elapsed_ms()` to `Float`: milisekundy od startu programu, z zegara, którego nie przestawia zmiana godziny w systemie. `clock.sleep(ms)` w serwerze usypia tylko to żądanie, a inne idą dalej. Poza nim śpi cały program, a w przeglądarce strona działa dalej. Z `now` z `[resources.test]` zegar stoi, `elapsed_ms` zaczyna od zera, a `sleep` tylko je przesuwa.
- **Liczby.** `Int` to liczba całkowita (poza zakresem ±2⁵³ to błąd programu), `Money` to liczba dziesiętna bez zaokrągleń przy `+`, `-`, `*`; `/` liczy z 20 miejscami. `Float` to `f64`. `round(x, 2)` zaokrągla połówki od zera na zapisie dziesiętnym, więc `round(1.005, 2)` to `1.01` także dla `Float`. `Int` pasuje tam, gdzie `Money` albo `Float`.
- **Funkcje na liczbach.** `floor(x)` zwraca `Int`, `abs(x)` ten sam typ, `sqrt(x)` `Float` (z ujemnej błąd programu). `min(a, b)` i `max(a, b)` mają typ obu liczb, a gdy jedna to `Int`, typ drugiej; z równych zwracają pierwszą. `to_float(x)` bierze `Int`, `Money` albo `Float`, a `to_money(x, miejsca)` `Int` albo `Float`. `parse_float` przyjmuje wykładnik (`2.5e3`), ale nie `.5`, `1.` ani `nan`. `parse_ints` dzieli tekst na każdym białym znaku Unicode, a słowo czyta tak jak `parse_int`. `%` działa tylko na `Int`.
- **Słowniki.** `Map` to tablica z haszowaniem, która pamięta kolejność dodania. `put` i `drop_key` zmieniają ją w miejscu, gdy słownika nikt inny nie trzyma, a inaczej kopiują. W miejscu zmienia się też słownik w polu rekordu (`s = s with counts: put(s.counts, …)`) oraz lista i słownik w słowniku (`old = get(m, k) as … or …`, potem `m = put(m, k, …)`). Ziarno hasza jest losowe przy każdym uruchomieniu, żeby danymi z zewnątrz trudno było spowolnić słownik; kolejność od niego nie zależy. W JSON-ie jest obiektem, więc klucz inny niż `String` to błąd programu. `to_string(m)` daje `Map("a": 1)`.
- **Listy.** `replace_at` zmienia listę i bajty w miejscu na tych samych zasadach co `put` słownik, także w polu rekordu (`s = s with xs: replace_at(s.xs, i, x)`), a inaczej kopiuje. Indeks poza listą i bajt spoza 0–255 to błąd programu.
- **Bajty.** W JSON-ie `Bytes` to błąd programu z podpowiedzią `to_hex`. `to_string(b)` daje `Bytes(48656c)`. `slice(b, from, to)` kopiuje fragment, a zakres poza bajtami to błąd programu. Nie ma `for` po bajtach: jest `at(b, i)`. `out = out + b` dopisuje w miejscu na tych samych zasadach co przy listach.
- **Wykonanie.** Każda funkcja jest asynchroniczna i każde wywołanie czeka na wynik, więc kod w Sowie nie ma `async`. Warunki w typach są synchroniczne i nie mogą wołać funkcji z programu, metod, lambd, `or` ani `try`.
- **Warunki w runtime.** Każdy parametr i wynik funkcji jest sprawdzany z typem przy wywołaniu. Niespełniony warunek to błąd programu z nazwą funkcji, a nie zwykły wariant. `sowa run` podaje też miejsce i dane.
- **Warunki w `sowa check`.** Ten sam solver, który szuka dowodów, idzie przez każdą funkcję projektu i patrzy na argumenty, pola rekordów i wyniki (`misfits` w `prove.rs`). Błąd jest wtedy, gdy warunek jest złamany na każdej ścieżce, która dochodzi do danego miejsca, a uwaga, gdy na którejś nie wiadomo. W pętlach sam zgaduje, że licznik albo długość listy tylko rośnie, tylko maleje albo nie jest ujemna, i sprawdza to po jednym obrocie. Gdy ścieżek jest za dużo, cała funkcja dostaje jedną uwagę. Opis dla piszących jest w [design.md](../docs/design.md).
- **Typ zmiennej `var`.** PROPOZYCJA: `var` ma stały typ, a nadpisanie wartością innego typu to błąd w `sowa check`. Wyjątki: zmienna zaczęta od literału całkowitego, do której trafia `Money` albo `Float`, ma ten typ od początku (`var total = 0`, potem kwoty), a `[]` dostaje typ pierwszej listy ze znanym elementem. Runtime na to pozwala: taka zmienna staje się dynamiczna.
- **`==` na różnych typach.** PROPOZYCJA: w runtime `"1" == 1` to `false`, a `sowa check` zgłasza to jako błąd, bo taki warunek nigdy nie jest prawdziwy.
- **Typy w `impl/`.** Plik w `impl/` może definiować własne typy (np. `VatInputError` w `impl/issuing.impl.sowa`). Ich nazwy są globalne jak wszystkie inne.
- **Potwierdzanie opisów.** PROPOZYCJA: specyfikacja mówi, że `sowa review` „pyta” o opisy. Tu `sowa review --base` tylko je wypisuje, a potwierdza się osobno: `sowa review --confirm-docs` (wszystkie) albo `--confirm-docs=plik.md#sekcja` (jeden). Dzięki temu review działa bez terminala, np. w CI. Powiązanie to para (opis, symbol); nagłówek pliku z `doc`/`why` wiąże cały plik, a `{Symbol}` najbliższą sekcję nad nim.
- **Zatwierdzenie bez GitHuba.** PROPOZYCJA: `sowa check --approved-at REF` porównuje `REF` z katalogiem roboczym. Służy do sprawdzenia lokalnego i na platformach bez recenzji PR w API GitHuba.
- **Zatwierdzenie podpisem.** PROPOZYCJA: `[review] sign = true` zamienia recenzję PR na podpisany commit z `sowa review --approve`. `approvers` to lista `"@login"` (klucze do podpisu z GitHuba) albo adresów e-mail (klucze z `SOWA_ALLOWED_SIGNERS`). Wiersz `Sowa-Approved` ma katalog projektu względem korzenia repozytorium, więc jedno repozytorium może mieć kilka projektów z osobnymi zatwierdzeniami. Zatwierdzenie dotyczy drzewa plików commitu, a nie gałęzi: liczy się najnowszy ważny commit w historii `HEAD`, a zmiany po nim ocenia się jak po zatwierdzeniu PR. `[review] agent` jest przyjmowany, ale daje tylko uwagę, bo drugi agent-recenzent jeszcze nie działa.
- **Kategorie w review.** PROPOZYCJA, poza tabelą z [design.md](../docs/design.md#sowa-review): zmiana w `[review]` w `sowa.toml` to uprawnienie (zmienia, kto zatwierdza); nowy wariant w typie, który stoi w wyniku funkcji ze specyfikacji, to osłabienie, a w innym typie zwykła zmiana; zmienione albo usunięte ciało funkcji z `tests/` to usunięty test, a każdą nową i zmienioną raport wymienia pod listą zmian jako „do przeczytania”; zawężenie `type X = T(warunek)` bez zmiany znaczenia to zwykła zmiana z dopiskiem „to samo znaczenie”. Nowa funkcja z uprawnieniem to uprawnienie, a nowa czysta funkcja zwykła zmiana. Zmienione pliki strony z `static` raport wymienia z nazwy pod liczbą linii w `impl/`, bo skryptów w przeglądarce nie ogranicza żadne uprawnienie.
- **Mutacje na żądanie.** PROPOZYCJA: [specification.md](../docs/specification.md) pokazuje wynik mutacji w każdym `sowa review`. Tu mutacje ruszają tylko z `--mutate` (`sowa review --base REF --mutate`, `sowa test --mutate`), bo każdy mutant to osobne uruchomienie testów. Lista mutantów, które przeżyły, jest dodatkiem do wiersza z liczbami.
- **Warianty w solverze.** PROPOZYCJA: `value.status != Issued` przy typie `Issued | Paid | Cancelled` solver rozumie jako „jeden z pozostałych wariantów”, więc `== Paid` jest ostrzejsze od `!= Issued`, a kontrprzykładem jest konkretny wariant.
- **Losowe dane.** `property`, `proof` i warunki wyniku sprawdza się na tak samo losowanych parametrach. Warunek wyniku ma 10 przypadków albo tyle, ile podaje `--cases` lub `[test] cases`, a `property` i `proof` co najmniej 100. Ziarno jest z pliku i linii, więc wynik jest powtarzalny. Trzy pierwsze przypadki są skrajne (`EDGES`), a gdy skrajna wartość nie spełnia warunku z typu, zastępuje ją losowa. Warunek wyniku dostaje losowe dane, gdy funkcja stoi w `src/` aplikacji i nie ma uprawnień, także wtedy, gdy warunek jest udowodniony. Każdy błąd programu, np. dzielenie przez zero, to niezdany test. Funkcja, której danych nie da się wylosować albo która dla losowych danych nigdy nie zwróciła wartości z warunkiem (np. zawsze sam błąd), jest w podsumowaniu jako niesprawdzona. Losowy przypadek, który liczy się dłużej niż 5 s, przerywa testy i pokazuje swoje dane; `example` nie ma limitu. Generator korzysta z warunku (`value > 0`, `len(value) == 10`, `matches(value, "...")`, `only_digits`, `nip_checksum_ok`, `valid_email`, `starts_with`) i odrzuca wartości, które warunku nie spełniają. Gdy warunek wiąże pola albo parametry, np. `len(value.values) == value.rows * value.cols` albo `value.rows == a.cols`, generator wylicza z niego jedno pole lub długość listy, a resztę losuje (`links` w `src/codegen_rs.rs`, `gen_fit` w `src/runtime.rs`). Gdyby lista wyszła dłuższa niż 100 elementów, losuje jeszcze raz z małymi liczbami `Int`. Granice z warunku losuje częściej niż resztę. Teksty losuje też z listy trudnych przypadków (`<script>`, `&`, cudzysłowy, polskie litery). W typie, który zawiera sam siebie, od siódmego poziomu wybiera najkrótsze zakończenie.

## Ograniczenia

- Lambda z blokiem, która raz zwraca `Int`, a raz `Float` albo `Money`, daje listę z obiema liczbami, a `/` dzieli `Int` całkowicie. `sowa check` tego nie widzi.
- Słownik kopiuje się przy każdej zmianie, gdy stary jest jeszcze w rekordzie: przy `counts = put(s.counts, …)` i dopiero potem `s = s with counts: counts` oraz przy `with` w `with` (`x with inner: (x.inner with …)`). W pętli na dużym słowniku pole trzeba zmieniać wprost: `s = s with counts: put(s.counts, …)`. `get(m, k) as List<T>` sprawdza każdy element listy, więc długie listy szybciej zbiera `group_by`.
- Zmiana w liście list (`rows = replace_at(rows, y, replace_at(at(rows, y), x, v))`) kopiuje cały wiersz, bo w chwili zmiany trzyma go jeszcze `rows`. Szybciej działa jedna lista z indeksem `y * width + x`.
- `Files` nie czyta bajtów po kawałku: `read_bytes` wczytuje cały plik. `remove` usuwa tylko pliki, a katalog, także pusty, daje `FileRefused`.
- `ExecutableFiles` zapisuje z prawami 0755, niezależnie od `umask`, przez plik tymczasowy `.sowa-….tmp` w tym samym katalogu i `rename`. Po błędzie plik tymczasowy znika, a po nagłym zabiciu procesu może zostać. `Files` zapisuje w miejscu, a na macOS program nadpisany tak w czasie działania może się potem nie uruchomić.
- Serwer nie daje programowi adresu klienta. Program nie ustawia własnych nagłówków poza ciasteczkami. Plik powstaje w całości w pamięci, zanim serwer zacznie go wysyłać. Zapytania idą po kolei, na jednym rdzeniu. Inne rdzenie liczą tylko zlecenia z `threads.map` i skróty haseł.
- `match` na kilku wartościach nie jest sprawdzany pod kątem kompletności; brak pasującej gałęzi to błąd programu w runtime.
- Wnioskowanie typów jest lokalne i ostrożne: nie zawęża typu po `is` (`p.name` przechodzi, gdy pole `name` ma choć jedna z możliwości typu `p`), nie wyprowadza wyniku lambdy z blokiem, nie sprawdza, czy wartość z unią trzymana w zmiennej jest obsłużona (`y = get(m, k)`, potem `y + 1`), a słownik i lista budowane od pustych przyjmują wartości różnych typów (`Map<String, Int | String>`). Część błędów typów wychodzi więc dopiero w runtime albo w testach.
- Warunki w typach sprawdza tylko `sowa check`, a `build`, `run` i `test` nie. Nie patrzy na kod bibliotek (sprawdza go `sowa check` w ich katalogu) ani na `tests/`. Nic nie mówi, gdy nie zna typu wartości, w której `with` zmienia pole, np. po `with` na zmiennej z kilkoma wariantami. Z tekstów i `Float` zna tylko stałe i to, co sprawdził `if`, a z metod uprawnień tylko zakres `random.int`, więc inne warunki na nich dają uwagę.
- Porównywanie warunków w `sowa review` zna tylko arytmetykę liniową na liczbach całkowitych, `len`, pola i warianty. Mnożenie dwóch zmiennych, `matches` i wywołania funkcji porównuje tekstowo. Warunków na `Float` nie porównuje, więc każdą zmienioną granicę, także zaostrzoną, `sowa review` pokazuje w osłabieniach jako „nie udało się porównać”.
- Losowe kwoty są w pełnych groszach, więc nie pokażą błędu, który widać dopiero przy ułamku grosza. Z warunku na kilku polach generator wylicza tylko pole albo `len` pola, które stoi samo po jednej stronie `==`, `<`, `<=`, `>` lub `>=`. Przy innych, np. `value.width * 2 == len(value.rows) * 3`, zgaduje jak dotąd, tak samo przy słownikach (`Map`) i przy tekstach i datach w nierównościach. Warunku na elementach listy w wyniku (`-> List<Int(value > 0)>`) `sowa test` nie sprawdza na losowych danych, tak jak nie liczy go `sowa review`; sprawdza go runtime. Funkcje z uprawnieniem losowych danych nie dostają i podsumowanie ich nie wymienia. Pętla bez końca, która dokłada do listy, może przed upływem 5 s zająć dużo pamięci.
- „Wyniki” w `sowa review` to losowe dane, a nie dowód. Porównywany jest tylko zwrócony wynik, bez zapisów do bazy i wysłanych danych. Nowych funkcji i funkcji usuniętych raport tu nie wymienia. Zmiany samego `sowa.toml` i plików strony nie uruchamiają porównania. Projektu z biblioteką spoza repozytorium raport nie porówna, bo starej wersji nie ma obok niej.
- Udowodniony warunek wyniku nadal jest sprawdzany w runtime; dowód trafia tylko do raportu `sowa review`.
- Dowód nie wchodzi do funkcji z pętlą, z rekurencją i z uprawnieniami, nie zna `Float` ani treści tekstów poza stałymi i nie sprawdza, czy liczba nie wyjdzie poza zakres.
- `sowa review` nie ma wiersza `testy: 14 przykładów, 3 właściwości…` ze [specyfikacji](../docs/specification.md), `[review] agent` ani grupowania dużych zmian po module. Mutacje nie zmieniają wywołań ani stałych tekstowych i nie usuwają instrukcji.
- `sowa check --ci` w trybie PR działa tylko z GitHubem i potrzebuje `gh` z tokenem; w trybie podpisu `gh` jest potrzebny tylko do kluczy `@login`. `sowa review --approve` nie podpisuje kluczem GPG ani X.509, tylko SSH. Po force-pushu, który usunął zatwierdzony commit, check nie przechodzi i trzeba zatwierdzić PR ponownie.
