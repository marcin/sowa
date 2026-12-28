# Kompilator Sowy (prototyp)

Najprostszy kompilator, który wystarcza, żeby sprawdzić, przetestować i uruchomić [examples/fakturownia_web](../examples/fakturownia_web/). Napisany w Ruście bez zależności z crates.io. W pracy (`sowa test`, `sowa run`) wykonuje program od razu, bez rustc. Na wydanie (`sowa build`) tłumaczy cały projekt na Rusta i kompiluje go rustc do jednego pliku wykonywalnego. Bazę daje systemowy `libsqlite3`, a zapytania HTTP systemowy libcurl.

**Deprecated:** drugi backend, `--bun`, tłumaczy projekt na jeden plik JavaScript, który uruchamia [Bun](https://bun.sh) (baza z `bun:sqlite`). Jest przestarzały i nie dostaje nowych funkcji. Nie zna `Float`, `Map`, `Bytes`, operacji na bitach, `Files` ani metod `args`, `read_line`, `lines`, `read_bytes`, `write_bytes` i `write_error` z `Terminal`, ani bibliotek z `[libraries]`: program, który ich używa, z `--bun` kończy się błędem kompilacji z plikiem i linią.

`sowa review` porównuje specyfikację z inną wersją w gicie i sortuje zmiany od najbardziej ryzykownej, a mały solver rozstrzyga, czy zmieniony warunek jest luźniejszy, i podaje kontrprzykład. `sowa check --ci` pilnuje, żeby po zatwierdzeniu PR albo podpisanym zatwierdzeniu (`sowa review --approve`) specyfikacja się nie zmieniła. `sowa review` pokazuje też, które warunki wyniku kompilator udowodnił, a z `--mutate` wynik testów mutacyjnych. Warunki sprawdza runtime przy każdym `return`, także te udowodnione.

## Użycie

```
cargo build --release --manifest-path compiler/Cargo.toml
sowa check [KATALOG]               # sprawdza projekt
sowa test [KATALOG]                # przykłady, property (po 100 przypadków) i bloki sowa z docs/
sowa test --watch [KATALOG]        # to samo po każdej zmianie w plikach (działa też z check i run)
sowa test --release [KATALOG]      # to samo przez rustc, na testy z ciężkimi obliczeniami
sowa build [KATALOG]               # kompiluje program do KATALOG/.sowa/app_rs
sowa run [--fake ZASÓB] [KATALOG]  # sprawdza i uruchamia, bez rustc (z --release przez rustc)
sowa run [KATALOG] -- raport.txt   # wszystko po -- to argumenty programu (terminal.args())
sowa review --base REF [KATALOG]   # zmiany w znaczeniu specyfikacji względem REF (gałąź, tag, commit)
sowa review --confirm-docs[=OPIS]  # zapisuje w docs.lock przejrzane opisy (wszystkie albo jeden)
sowa review --approve [KATALOG]    # zatwierdza specyfikację z HEAD commitem podpisanym kluczem SSH
sowa check --ci [KATALOG]          # czy specyfikacja nie zmieniła się po zatwierdzeniu (PR albo podpis)
sowa check --approved-at REF       # to samo bez GitHuba: REF to zatwierdzony commit
sowa test --bun / build --bun / run --bun   # Deprecated: przez Buna, KATALOG/.sowa/app.js
```

`KATALOG` to katalog z `sowa.toml` albo dowolny katalog pod nim. `--fake ksef` bierze opis zasobu `ksef` z `[resources.test]`, czyli atrapę. `rustc` jest szukany w `SOWA_RUSTC`, potem w `PATH`, potem w `~/.cargo/bin/rustc`, a Bun w `SOWA_BUN`, potem w `PATH`, potem w `~/.bun/bin/bun`. `--rust` to dawna nazwa domyślnego backendu i nadal działa.

**Praca bez rustc.** `sowa test` i `sowa run` nie kompilują programu do pliku. Kompilator zamienia go w pamięci na domknięcia Rusta (`src/vm.rs`) i od razu wykonuje, na tym samym runtime, który trafia do gotowego programu. Po zmianie w kodzie wynik testów każdego z przykładów jest po ok. 0,01 s. To nie jest kod maszynowy, więc ciężkie obliczenia trwają do ok. 10 razy dłużej niż po `sowa build`. Do nich służy `--release`.

**`--watch`** przy `check`, `test` i `run` powtarza polecenie po każdej zmianie w `sowa.toml`, `src/`, `impl/` albo `docs/`, także w bibliotekach. Od zapisu pliku do wyniku mija ok. 0,04 s. Polecenie działa w osobnym procesie, więc test w pętli bez końca nie blokuje obserwowania, a `sowa run --watch` po zmianie uruchamia serwer od nowa.

**Wydanie przez rustc.** `sowa build` i `sowa run --release` kompilują `main` do `.sowa/app_rs`, a `sowa test --release` testy do `.sowa/test_rs`, zawsze z `rustc -O`. Każda funkcja Sowy to osobny plik Rusta w `.sowa/app_rs.d/`, a rustc zapamiętuje wynik dla każdego pliku (`-C incremental`), więc po zmianie jednej funkcji kompiluje od nowa tylko ją i funkcje, w które została wklejona. Runtime jest gotową biblioteką wbudowaną w `sowa`. Gdy `rustc` ma inną wersję niż ta, którą zbudowano `sowa`, runtime kompiluje się raz w `.sowa/` (ok. 4 s). Na macOS program bez zasobów `Server` i `Files` nie zawiera biblioteki standardowej Rusta: kilka funkcji systemu, których potrzebuje, daje pod tymi samymi nazwami `src/ministd.rs`. Najmniejszy program ma dzięki temu 0,17 MB zamiast 0,45 MB. Wszystko leży w `.sowa/` i po usunięciu tego katalogu budowanie zaczyna się od zera. Program nie zawiera nazw funkcji; do profilowania zostawia je `SOWA_SYMBOLS=1`. Bez zmian w kodzie kompilacja jest pomijana.

Wynik i komunikaty wszystkich trybów są takie same, łącznie z wylosowanymi przypadkami property. Pilnuje tego `cargo test`: projekt [tests/zgodnosc](tests/zgodnosc/) używa większości konstrukcji języka, także z testami, które celowo nie przechodzą, a `tests/zgodnosc.rs` porównuje wyjście bez rustc i przez rustc. To samo robią osobne projekty testowe dla `Float`, `Map`, `Bytes`, `Terminal` i `Files` w [tests/](tests/). Działają wszystkie zasoby: `Db`, `Clock`, `Random`, `Terminal`, `Files`, `Server`, `Http` i `Mailer`. Zasób powstaje dopiero, gdy test go używa.

**Terminal i Files.** `for line in terminal.lines()` i `for line in try files.lines(p)` czytają po jednym wierszu: 500 MB i 7,5 mln wierszy to ok. 1 s i mniej niż 10 MB pamięci, w `sowa run` tak samo jak przez rustc. Pętla zabiera całe wejście także wtedy, gdy kończy ją `return`. Wszystko, co program wypisał, jest na wyjściu przed `write_error`, przed `exit` i przed czekaniem na wejście albo na sieć. W oknie terminala każdy wiersz widać od razu. Gdy ktoś zamknie wyjście (`sowa run … | head -1`), program kończy się po cichu z kodem 141, a błąd programu daje kod 1. Katalogiem bieżącym w `sowa run` jest katalog projektu, więc ścieżki z argumentów liczą się od niego. `--fake terminal` bierze argumenty i wejście z `[resources.test]`, a wypisuje naprawdę. Napisy w `sowa.toml` znają `\n`, `\r`, `\t`, `\"` i `\\`.

**Server** to HTTP/1.1 na `std::net`, bez crate'ów. Jedno żądanie idzie na połączenie (`Connection: close`). Nie ma TLS, HTTP/2 ani `Transfer-Encoding: chunked` w żądaniu (to ostatnie dostaje 411). Nagłówki mają limit 16 KB, a treść 1 MB (413). Odczyt i zapis mają po 5 s. Każde połączenie czyta i pisze własny wątek, więc wolny klient nie wstrzymuje innych. Program woła tylko wątek główny, po kolei, jak w Bunie. HTTPS daje reverse proxy przed aplikacją (Caddy, nginx). **Http** wysyła zapytania przez systemowy libcurl (`libcurl.4.dylib` na macOS, `libcurl.so.4` na Linuksie). Runtime ładuje go przez `dlopen` przy pierwszym zapytaniu, więc program bez `Http` go nie potrzebuje. Bez libcurl zapytanie kończy się `HttpError` i wpisem w logu. **Mailer** wysyła e-maile przez ten sam libcurl (SMTP). W Bunie działa tylko `server = "memory"`.

`--panic-abort` (nie działa z `--bun`, przy `test` i `run` oznacza też `--release`) kompiluje program z zasobem `Server` z `-C panic=abort`. Inne programy są tak kompilowane zawsze. Program jest wtedy ok. 2% szybszy, a plik wykonywalny ok. 10% mniejszy, bo znika kod rozwijania stosu. Błędy Sowy idą przez `Result` i działają tak samo. Inaczej zachowuje się tylko panika, czyli błąd w kompilatorze albo w runtime: proces kończy się od razu, bez sprzątania. Dla serwera opcja nie jest domyślna, bo z nią panika w obsłudze jednego żądania zatrzymałaby cały serwer. Bez niej serwer łapie panikę i odpowiada 500 tylko temu żądaniu.

## Przegląd i zatwierdzanie

`sowa review --base main` wypakowuje projekt z `main` (`git archive`) do katalogu tymczasowego, ładuje obie wersje i porównuje je symbol po symbolu: zasoby i `[review]` w `sowa.toml`, typy, sygnatury, `example`, `property`, `desc`/`doc`/`why`, nagłówki plików i bloki `sowa` w `docs/`. Każda zmiana dostaje kategorię (uprawnienie, osłabienie, usunięty test, rozszerzenie, zwykłe), a lista jest posortowana od najbardziej ryzykownej. Pod listą są: funkcje, które mają każde uprawnienie („Mailer (mail) mają tylko: …”), liczba zmienionych linii w `impl/` z plikami z CODEOWNERS do przeczytania i opisy z `docs.lock` do przejrzenia. Gdy w `REF` nie ma projektu, wszystko jest nowe, a zwykłe zmiany są zliczone w jednej linii.

**Solver** (`src/solver.rs`) sprawdza, czy stary warunek wynika z nowego. Warunek zamienia na alternatywę koniunkcji porównań liniowych na liczbach całkowitych (`α.x + 2 <= α.y`, `len(α) == 10`; `Money` w groszach), testów wariantu (`α.status == Paid`) i atomów, których nie rozumie (wywołania funkcji, `matches`). Koniunkcję `nowy && !stary` rozwiązuje eliminacją Fouriera–Motzkina na liczbach całkowitych. Dla dowodów `Money` jest liczbą wymierną (w runtime nie musi być w groszach): nierówność ostra zostaje ostra, a zamiast kontrprzykładu solver odpowiada „nie wiem”. Rozwiązanie to kontrprzykład („dopuszcza np. 101”, „dopuszcza np. α.status = Cancelled”). Atom, którego nie rozumie, jest porównywany tylko tekstowo; gdy od niego zależy wynik, zmiana dostaje „nie udało się porównać” i trafia do osłabień.

**Warunki wyniku** (`src/prove.rs`). Pod liczbą zmienionych linii w `impl/` jest wiersz `warunki wyniku: 10 udowodnionych, 3 sprawdzane w runtime (format_number, line_net, save_new_invoice)`. Liczą się funkcje z warunkiem w typie wyniku, których plik w `impl/` albo w `src/` się zmienił, a w nowym projekcie wszystkie. Dowód przechodzi ciało funkcji i przy każdym miejscu, z którego funkcja zwraca wartość (`return`, `or return`, `try`), pyta solver, czy znane fakty dają warunek z α zamienionym na zwracaną wartość. Fakty to:

- warunki typów parametrów,
- warunek `if` na jego gałęzi, a zaprzeczony po `if`, którego gałąź kończy się `return`,
- warunek z `x = e as T(...) or return` (z `or d`: warunek albo `x == d`),
- warunek wyniku wołanej funkcji z argumentami w miejscu parametrów (`t = totals(lines)`, `x = try f(...)`, gałąź `Invoice invoice =>` w `match` na wywołaniu),
- wariant w gałęzi `match` na nazwie albo polu.

Stałe lokalne bez uprawnień podstawia się do warunku, a pole konstruktora i `with` zamienia na przypisaną wartość, więc `return Totals(net: net, vat: vat, gross: net + vat)` spełnia `α.gross == α.net + α.vat` także przy `var net`. Zmienne `var`, przypisywane kilka razy, zmienne pętli i parametry lambd nie dają faktów, bo w chwili `return` fakt mógłby już nie zachodzić. Tak samo wyrażenia z uprawnieniem (`db.get(...)`) i lambdą. Bez dowodu zostają m.in. warunki z `matches` i z mnożenia dwóch zmiennych (`format_number`, `line_net`) oraz wynik z lambdy w `db.transaction` (`save_new_invoice`).

**Testy mutacyjne** (`src/mutate.rs`): `sowa test --mutate` i `sowa review --base REF --mutate`. Kompilator robi w ciałach funkcji z `impl/` drobne zmiany: `+`↔`-`, `*`↔`/`, `<`↔`<=`, `>`↔`>=`, `==`↔`!=`, `&&`↔`||`, liczba `n` na `n+1`, `true`↔`false`, `!x` na `x`. Nie zmienia `main`, atrap ani warunków w typach, bo warunki to specyfikacja. Każdy mutant to osobny proces `sowa test` bez rustc z `SOWA_MUTANT=K`, który kończy się na pierwszym niezdanym teście. Mutanty idą równolegle, każdy z limitem czasu 10 × czas testów bez mutacji (co najmniej 2 s). Mutant jest wykryty, gdy któryś test nie przechodzi, program kończy się błędem albo przekracza czas. Wynik to `mutacje wykryte przez testy: 23 z 35` i lista tych, które przeżyły, z miejscem w kodzie (`impl/storage.sowa:27  next_seq: + → -`). W review mutuje się tylko funkcje ze zmienionych plików `impl/`.

**`docs.lock`** (`src/docslock.rs`) ma wiersz na każde powiązanie opisu z symbolem: sekcję `.md` albo cały plik, symbol, sposób powiązania (`doc`, `why` albo `{}`), 6 znaków hasha, kto i kiedy przejrzał. `sowa check` zgłasza uwagę przy każdym opisie, którego hash się zmienił albo którego jeszcze nie ma w pliku. `sowa review --confirm-docs` zapisuje bieżące hashe z adresem z `git config user.email`. Plik jest pod CODEOWNERS, więc potwierdzenie agenta i tak czeka na zgodę właściciela.

**`sowa check --ci`** (`src/ci.rs`) czyta przez `gh api` recenzje PR, bierze ostatnie zatwierdzenie osoby z CODEOWNERS (zespół `@org/nazwa` rozwija przez API, co wymaga `read:org`) i porównuje zatwierdzony commit z głową PR. Zmiana w `src/`, `docs/`, `sowa.toml`, `docs.lock`, CODEOWNERS albo w pliku z właścicielem to błąd. Zmiana w innych plikach `impl/` przechodzi. Bez zatwierdzenia check przechodzi z uwagą, bo wymóg zatwierdzenia egzekwuje ochrona gałęzi.

**Zatwierdzenie podpisem** (`src/sign.rs`) jest dla pracy bez PR albo na jednym koncie, gdzie recenzji PR nie ma albo agent mógłby ją złożyć sam. Włącza je `[review]` w `sowa.toml`:

```toml
[review]
approvers = ["@marcin", "reviewer@intum.com"]
sign      = true
```

`sowa review --approve` robi na bieżącej gałęzi pusty commit podpisany kluczem SSH z `git config user.signingkey` (`gpg.format = ssh`), z wierszem `Sowa-Approved: <katalog projektu>`. Commit powstaje przez `git commit-tree`, więc nie zabiera niczego z indeksu. Gdy pliki specyfikacji mają zmiany poza commitem, `--approve` odmawia. `sowa check --ci` szuka najnowszego commitu z `Sowa-Approved` dla tego projektu, z ważnym podpisem osoby z `approvers`, i porównuje go z katalogiem roboczym, jak `--approved-at`. Commit podpisany innym kluczem albo dla innego projektu się nie liczy. Klucze nie pochodzą z repozytorium, bo agent mógłby dopisać swój: `@login` bierze klucze do podpisu (Signing keys) z konta na GitHubie, a adres e-mail wiersze z pliku `allowed_signers` z `SOWA_ALLOWED_SIGNERS` albo `git config gpg.ssh.allowedSignersFile`. Klucz powinien wymagać potwierdzenia przy każdym użyciu (klucz sprzętowy albo `ssh-add -c`), bo agent na tym samym komputerze może go użyć.

Workflow tego repozytorium to [.github/workflows/sowa.yml](../.github/workflows/sowa.yml). Buduje kompilator, uruchamia `cargo test`, `sowa check` i `sowa test` na każdym `examples/*/sowa.toml`, w PR `sowa check --ci`, a raport `sowa review` względem gałęzi docelowej wstawia jako jeden komentarz w PR, poprawiany przy każdym pushu. Checkout bierze głowę PR z `fetch-depth: 0`: zatwierdzony commit musi być w repozytorium, a przy podpisie porównanie idzie z katalogiem roboczym, więc nie może to być commit scalenia z `main`. Na Linuksie kompilator i programy z `Db` potrzebują `libsqlite3-dev`.

Czasy kompilacji i działania w różnych ustawieniach, w tym z Cranelift, są w [docs/kompilacja.md](../docs/kompilacja.md).

## Pliki

| Plik | Co robi |
|---|---|
| `src/lexer.rs` | tokeny z wcięciami (`Indent`/`Dedent`), literały `html"..."`, linie `desc`/`doc`/`why` |
| `src/parser.rs` | drzewo składni (`src/ast.rs`) z pliku `.sowa` i z bloku `sowa` w Markdownie |
| `src/project.rs`, `src/toml.rs` | `sowa.toml`, pliki z `src/` i `impl/`, nagłówki i bloki z `docs/`, CODEOWNERS, `.gitattributes` |
| `src/env.rs` | nazwy całego programu: typy, warianty, funkcje; wbudowane typy i funkcje |
| `src/check.rs` | reguły projektu (niżej) |
| `src/codegen.rs` | JavaScript dla `--bun` (Deprecated): typy jako opisy w runtime, funkcje jako `async function`, testy |
| `src/runtime.js` | runtime doklejany na początek programu: wartości, typy, JSON, formularze, baza, HTTP, serwer, testy |
| `src/codegen_rs.rs` | Rust dla `sowa build` i `--release`: każda funkcja w osobnym pliku; typy znane w kompilacji jako typy Rusta (`i64`, `Str`, `Strs`, `Rc<Vec<T>>`, `struct`, `enum`), reszta jako dynamiczne `V`; błędy przez `?`, lambdy jako domknięcia |
| `src/codegen_rs/unions.rs` | warianty jako `struct`, a unie jako `enum` Rusta: tworzenie, `match`, `is`, `as`, `try` |
| `src/vm.rs` | program w pamięci dla `sowa test` i `run`: drzewo składni zamienione na domknięcia, `Int` i `Bool` w rejestrach, zmienne w ramkach na wspólnym stosie |
| `src/watch.rs` | `--watch`: wykrywanie zmian i ponowne uruchamianie polecenia |
| `src/moves.rs` | analiza dla `vm.rs` i `codegen_rs.rs`: który odczyt zmiennej jest ostatni i może przenieść wartość zamiast ją klonować oraz które pole i wartość słownika można wyjąć, bo zaraz dostaną nową |
| `src/library.rs` | biblioteki z `[libraries]`: wczytanie, reguły, zamiana `slownie.amount(x)` na wywołanie funkcji, a `slownie.Currency` na typ |
| `src/review.rs` | `sowa review`: porównanie dwóch wersji projektu, kategorie, raport |
| `src/solver.rs` | czy jeden warunek wynika z drugiego, z kontrprzykładem |
| `src/prove.rs` | dowód warunku wyniku z faktów w ciele funkcji, dla `sowa review` |
| `src/mutate.rs` | testy mutacyjne: lista mutantów, uruchomienie, raport |
| `src/docslock.rs` | powiązania opisów z symbolami, hashe, uwagi i zapis `docs.lock` |
| `src/ci.rs` | `sowa check --ci`: zatwierdzenie z API GitHuba i zmienione pliki od niego |
| `src/sign.rs` | `[review]`, `sowa review --approve` i sprawdzenie podpisanego zatwierdzenia |
| `src/rust.rs` | wywołanie rustc dla `build` i `--release`: flagi dla programu i dla testów, runtime jako biblioteka, cache w `.sowa/` |
| `src/rtlib.rs`, `build.rs` | kompilacja runtime do bibliotek: `unwind` (Server), `abort` i `mini` (z `ministd.rs`); `build.rs` wbudowuje je w `sowa` |
| `src/ministd.rs` | zastępuje `std` w małych programach na macOS: wejście i wyjście, zmienne środowiska, czas, pamięć, początek programu |
| `src/runtime.rs` | runtime: moduł kompilatora dla `vm.rs`, a przy rustc osobna biblioteka; te same wartości, typy, JSON, baza przez FFI do SQLite, serwer na `std::net`, Http przez libcurl, generator property i raport |

## Co sprawdza `sowa check`

- Sygnatura w `impl/` jest taka sama jak w `src/`, a każda funkcja z `src/` ma ciało w `impl/` w pliku o tej samej nazwie. Funkcja tylko w `impl/` jest prywatna dla swojego modułu.
- Nazwy typów, wariantów i funkcji są unikalne w projekcie. Nieznane typy, nazwy i funkcje to błąd.
- Przypisanie do istniejącej nazwy bez `var` to błąd („jest niezmienne, użyj var”), a `var` o zajętej nazwie to przesłanianie. Nieużyte nazwy to uwaga.
- Uprawnienia nie są polami, elementami list ani wynikiem. Metody uprawnień są z listy (`Db`: `get`, `all`, `save`, `transaction`; `DbRead`: `get`, `all`; `Clock`: `now`, `today`; `Http`: `post`, `get`; `Mailer`: `send`; `Server`: `serve`; `Random`: `int`, `choice`; `Terminal`: `args`, `read`, `read_line`, `lines`, `read_bytes`, `write`, `write_bytes`, `write_error`, `exit`; `Files`: `read`, `lines`, `read_bytes`, `write`, `write_bytes`, `append`, `list`, `remove`). Przy `Terminal` i `Files` sprawdza też liczbę, nazwy i typy argumentów, a `x = terminal.write(…)` to błąd, bo `write` nie ma wyniku. Metoda bez nawiasów (`terminal.args`) też jest błędem. Wyniku zapisu (`write`, `write_bytes`, `append`, `remove` w `Files`) nie można pominąć. `mail.send` dostaje tekst, tekst i `Html`. Uprawnienie przekazuje się tylko przez nazwę; `Db` można dać tam, gdzie `DbRead`.
- Parametry `main` to dokładnie zasoby z `[resources]` o tych samych typach (`Terminal`, `Clock` i `Random` bez ustawień dopisuje `src/project.rs` na podstawie `main` z `src/`), a `[resources.test]` ma tylko te nazwy. `args` i `input` zasobu `Terminal` mogą stać tylko w `[resources.test]`.
- Atrapa ma sygnaturę `(HttpRequest) -> HttpResponse`, a jej ciało jest w CODEOWNERS i ma `-linguist-generated`.
- `match` z jedną wartością o znanym typie obsługuje każdy wariant albo ma `_`.
- Zmienne lokalne mają typ wartości: z przypisania, z elementu listy w `for` i we wzorcu `[a, b]`, z parametru lambdy w `map`, `filter` i `sort_by`, z wariantu we wzorcu `Wariant v`. Wyrażenia dostają typ ze stałych, pól, wyników funkcji, konstruktorów, operatorów, `as`, `with`, `try` i metod list. Gdy typ jest znany, błędem jest: argument, który nie pasuje do parametru funkcji, `return` z wartością spoza wyniku, warunek `if` i `while` oraz argumenty `&&`, `||` i `not` inne niż `Bool`, porównanie wartości różnych typów, arytmetyka na czymś innym niż liczby (`+` łączy też teksty i listy), `var` z wartością innego typu i pole rekordu z wartością innego typu. Porównywane są też typy elementów list i słowników (`List<Float>` nie jest `List<Money>`). Nieznany typ niczego nie blokuje. `Int` pasuje tam, gdzie `Money` albo `Float`, ale zmienna, lista i słownik z `Float` albo `Money` nie przyjmują wartości `Int` bez zamiany: `lista łączy Int i Float; napisz to_float(n)`, `x ma typ Int, a dostaje Money; zacznij od to_money(n, 2)`. Literał całkowity sam bierze typ z miejsca, także ten przy `var`.
- Przypisanie w lambdzie do `var` spoza niej to błąd, bo lambda ma kopię zmiennej: `sum jest spoza lambdy map, więc przypisanie w niej ginie; napisz pętlę for`.
- `Money` i `Float` nie mieszają się w działaniach, porównaniach, parametrach, polach ani wynikach. Liczba z kropką bierze typ z miejsca, w którym stoi: z parametru, pola, wyniku, drugiej strony działania, warunku typu, elementu listy. Bez tego jest `Float`.
- Metody mają tylko listy (`map`, `filter`, `reverse`) i uprawnienia. `s.trim()` i `m.get("a")` to błąd z podpowiedzią `trim(x)`, `get(x, …)`, a funkcja wbudowana bierze argumenty po kolei, bez nazw.
- `put(m, k, v)` i `drop_key(m, k)` bez przypisania to błąd, bo słownik się nie zmienia, tylko powstaje nowy. Błędem jest też `return` bez wartości w funkcji, która zwraca np. `Int` albo `List`.
- Zapisy z innych języków (`m["a"]`, `{}`, `print`, `break`, `1 << 2`, `0xff`, `NaN`) dają błąd z odpowiednikiem w Sowie, np. `nie ma indeksowania [ ]: element listy albo bajt daje at(xs, i), a wpis słownika get(m, k)`.
- `as` nie przelicza wartości, więc zamiana, która nigdy się nie uda, to błąd z podpowiedzią: `String nigdy nie jest Float; liczbę z napisu daje parse_float(s)`. Tak samo `String` na `Int`, `Money`, `Date`, `DateTime`, `Bytes`, `List` i `Map`, `Float` na `Int` i `Money`, `Money` na `Float`, `Bytes` na `String`.
- Wartość, która może być błędem (`get`, `parse_float`, `to_text`, `files.read`), nie wejdzie do działania, pętli, argumentu ani wyniku bez `as … or`, `match` albo `try`: `+ dostaje Int | NoKey; obsłuż NoKey`.
- Tak samo pole, które może mieć `NoValue`: `return dostaje String | NoValue z t.deadline; obsłuż NoValue`. Wystarczy, że ta sama funkcja sprawdza to pole przez `is`, `==` albo wcześniejszy `match`; checker nie śledzi, w której gałęzi. Zmiennej (`d = t.deadline`) i pól z innymi wariantami nie sprawdza: tam zły typ wychodzi dopiero jako błąd programu.
- Kluczem słownika jest `Int`, `String`, `Bool`, `Date`, `DateTime` albo wariant bez danych. `for` działa tylko na liście.
- Konstruktor rekordu i wariantu dostaje dokładnie swoje pola po nazwie. `==` z wariantem z danymi to błąd (trzeba `is`).
- Błędy funkcji po `try` mieszczą się w wyniku funkcji, w której stoi `try`. W lambdzie `map`, `filter`, `sort_by` i `group_by` `try` to błąd, bo nie kończy funkcji.
- Działanie po `or` ma nawias: `(get(m, k) as Int or 0) + 1` albo `… or (0 + 1)`.
- Kolejność pod sygnaturą: `desc`, `doc`, `why`, `example`, `property`. Pliki i nagłówki z `doc`/`why` istnieją, a `{Symbol}` w `desc` i w `docs/` wskazuje typ albo funkcję.
- Uwagi: `desc` dłuższy niż 3 linie, więcej niż 3 przykłady i property, przykład dłuższy niż 5 linii, opis z `docs.lock` do przejrzenia.

## Reguły, których nie ma w specyfikacji

Kompilator musiał jakoś rozstrzygnąć rzeczy, których [specyfikacja](../docs/zalozenia.md) jeszcze nie opisuje. To propozycje do przejrzenia, a nie decyzje:

- **Literał `html"..."`.** W jednej linii kończy się na `"` poza `{}`. `html"` na końcu linii zaczyna literał wieloliniowy, który kończy linia zaczynająca się od `"`; wspólne wcięcie jest usuwane. Każda wartość w `{}` jest escapowana (`& < > " '`, wszystkie pięć wszędzie, bez rozróżniania miejsca), a `Html` i listy `Html` wstawiają się bez zmian.
- **`try f(...)`.** Stoi tylko przed wywołaniem funkcji z programu, metodą uprawnienia z błędami (`mail.send(...)`, `files.read(...)`) albo funkcją wbudowaną z błędami (`parse_int`, `parse_float`, `parse_money`, `parse_date`, `get`, `to_text`). Pierwszy wariant wyniku to sukces, a jeśli wartość pasuje do reszty wariantów, funkcja z `try` od razu ją zwraca. W przykładzie taki wynik to niezaliczony test.
- **`tekst as Rekord`.** Tekst zaczynający się od `{` albo `[` to JSON, a inny to dane formularza (`application/x-www-form-urlencoded`) z kluczami `lines[0].name`. Brakująca lista w formularzu to pusta lista. Kwoty w JSON-ie nie przechodzą przez liczby zmiennoprzecinkowe.
- **`NoValue`.** `null` w JSON-ie i brakujące pole, gdy typ pola go dopuszcza. Pole typu `List<T> | NoValue`, którego nie ma, to `NoValue`, a nie pusta lista. `--bun` go nie zna.
- **Baza.** `db.get<T>(kolekcja, key:)` zwraca `T | NoRow` (albo `DbError`, gdy zapisane dane nie pasują do `T`), `db.all<T>(kolekcja)` zwraca listę po kluczu, `db.save(kolekcja, key:, value:)` zapisuje albo nadpisuje. `db.transaction(tx => ...)` zwraca wynik lambdy albo `DbError`; transakcje na jednej bazie idą po kolei. W SQLite to jedna tabela `(collection, key, value)` z wartością w JSON-ie.
- **Serwer.** `web.serve(req => ...)` buduje rekord `Request` z programu (albo `HttpRequest`, gdy go nie ma): `method` to `Get`, `Post`, `Put`, `Patch` albo `Delete`, inne metody dostają 405. Warianty odpowiedzi mapują się na statusy: `Ok` 200, `Redirect` 303 z `Location: to`, `BadRequest` 400, `NotFound` 404, `BadGateway` 502, inne 500. Pole `body` to treść `text/html; charset=utf-8`. Błąd programu to 500 i wpis w logu.
- **Http.** `ksef.post(path, body)` wysyła `POST url + path` z tokenem `Bearer` ze zmiennej z `token_env` i zwraca `HttpResponse` albo `HttpError` (brak połączenia, 10 s bez odpowiedzi). Ścieżka, która nie jest pusta i nie zaczyna się od `/` ani `?`, mogłaby zmienić serwer, więc to też `HttpError`, z powodem na stderr. Za przekierowaniem runtime nie idzie. Z `fake = "f"` woła czystą funkcję `f` z programu, po tym samym sprawdzeniu ścieżki.
- **Mailer.** PROPOZYCJA: `mail.send(to: String, subject: String, body: Html)` zwraca `Sent | MailError`, gdzie wbudowany `MailError` to `MailRejected | MailTimeout`. Brak połączenia albo 20 s bez odpowiedzi to `MailTimeout`, każda odmowa serwera to `MailRejected`. Zasób ma `server` (`host:port`), `from` (nadawca) i `login_env` (zmienna z `użytkownik:hasło`). Port 465 to SMTPS, na innych portach STARTTLS jest obowiązkowy, poza serwerem na `localhost`. Treść idzie jako `text/html` w base64. Nowa linia albo `<>` w adresie lub temacie to `MailRejected`. `server = "memory"` niczego nie wysyła i zwraca `Sent`. Załączników (np. PDF) nie ma, to otwarte pytanie.
- **Alias unii.** PROPOZYCJA: `type SendError = MailError` bez warunku to inna nazwa tej samej unii, więc `match` na `SendError` obsługuje `MailRejected` i `MailTimeout`, a `try` przepuszcza je do wyniku z `SendError`. Z warunkiem (`type Small = Int(α < 10)`) to zawężenie, jak dotąd.
- **Zegar.** `clock.now()` to `DateTime` w czasie lokalnym, `clock.today()` to `Date`. W testach zegar stoi na `now` z `[resources.test]`.
- **Liczby.** `Int` to liczba całkowita (poza zakresem ±2⁵³ to błąd programu), `Money` to liczba dziesiętna bez zaokrągleń przy `+`, `-`, `*`; `/` liczy z 20 miejscami. `Float` to `f64`. `round(x, 2)` zaokrągla połówki od zera na zapisie dziesiętnym, więc `round(1.005, 2)` to `1.01` także dla `Float`. `Int` pasuje tam, gdzie `Money` albo `Float`.
- **Funkcje na liczbach.** `floor(x)` zwraca `Int`, `abs(x)` ten sam typ, `sqrt(x)` `Float` (z ujemnej błąd programu). `to_float(x)` bierze `Int`, `Money` albo `Float`, a `to_money(x, miejsca)` `Int` albo `Float`. `parse_float` przyjmuje wykładnik (`2.5e3`), ale nie `.5`, `1.` ani `nan`. `%` działa tylko na `Int`.
- **Słowniki.** `Map` to tablica z haszowaniem, która pamięta kolejność dodania. `put` i `drop_key` zmieniają ją w miejscu, gdy słownika nikt inny nie trzyma, a inaczej kopiują. W miejscu zmienia się też słownik w polu rekordu (`s = s with counts: put(s.counts, …)`) oraz lista i słownik w słowniku (`old = get(m, k) as … or …`, potem `m = put(m, k, …)`). Ziarno hasza jest losowe przy każdym uruchomieniu, żeby danymi z zewnątrz trudno było spowolnić słownik; kolejność od niego nie zależy. W JSON-ie jest obiektem, więc klucz inny niż `String` to błąd programu. `to_string(m)` daje `Map("a": 1)`.
- **Bajty.** W JSON-ie `Bytes` to błąd programu z podpowiedzią `to_hex`. `to_string(b)` daje `Bytes(48656c)`. Nie ma wycinania fragmentu ani `for` po bajtach: jest `at(b, i)`.
- **Wykonanie.** Każda funkcja jest asynchroniczna i każde wywołanie czeka na wynik, więc kod w Sowie nie ma `async`. Warunki w typach są synchroniczne i nie mogą wołać funkcji z programu, metod, lambd, `or` ani `try`.
- **Warunki w runtime.** Każdy parametr i wynik funkcji jest sprawdzany z typem przy wywołaniu. Niespełniony warunek to błąd programu z nazwą funkcji, a nie zwykły wariant.
- **Typ zmiennej `var`.** PROPOZYCJA: `var` ma stały typ, a nadpisanie wartością innego typu to błąd w `sowa check`. Wyjątki: zmienna zaczęta od literału całkowitego, do której trafia `Money` albo `Float`, ma ten typ od początku (`var total = 0`, potem kwoty), a `[]` dostaje typ pierwszej listy ze znanym elementem. Runtime na to pozwala: w Bunie zmienna nie ma typu, a w Ruście staje się dynamiczna.
- **`==` na różnych typach.** PROPOZYCJA: w runtime `"1" == 1` to `false`, a `sowa check` zgłasza to jako błąd, bo taki warunek nigdy nie jest prawdziwy.
- **Typy w `impl/`.** Plik w `impl/` może definiować własne typy (np. `VatInputError` w `impl/issuing.sowa`). Ich nazwy są globalne jak wszystkie inne.
- **Potwierdzanie opisów.** PROPOZYCJA: specyfikacja mówi, że `sowa review` „pyta” o opisy. Tu `sowa review --base` tylko je wypisuje, a potwierdza się osobno: `sowa review --confirm-docs` (wszystkie) albo `--confirm-docs=plik.md#sekcja` (jeden). Dzięki temu review działa bez terminala, np. w CI. Powiązanie to para (opis, symbol); nagłówek pliku z `doc`/`why` wiąże cały plik, a `{Symbol}` najbliższą sekcję nad nim.
- **Zatwierdzenie bez GitHuba.** PROPOZYCJA: `sowa check --approved-at REF` porównuje `REF` z katalogiem roboczym. Służy do sprawdzenia lokalnego i na platformach bez recenzji PR w API GitHuba.
- **Zatwierdzenie podpisem.** PROPOZYCJA: `[review] sign = true` zamienia recenzję PR na podpisany commit z `sowa review --approve`. `approvers` to lista `"@login"` (klucze do podpisu z GitHuba) albo adresów e-mail (klucze z `SOWA_ALLOWED_SIGNERS`). Wiersz `Sowa-Approved` ma katalog projektu względem korzenia repozytorium, więc jedno repozytorium może mieć kilka projektów z osobnymi zatwierdzeniami. Zatwierdzenie dotyczy drzewa plików commitu, a nie gałęzi: liczy się najnowszy ważny commit w historii `HEAD`, a zmiany po nim ocenia się jak po zatwierdzeniu PR. `[review] agent` jest przyjmowany, ale daje tylko uwagę, bo drugi agent-recenzent jeszcze nie działa.
- **Kategorie w review.** PROPOZYCJA, poza tabelą z [zalozenia.md](../docs/zalozenia.md#sowa-review): zmiana w `[review]` w `sowa.toml` to uprawnienie (zmienia, kto zatwierdza); nowy wariant w typie, który stoi w wyniku funkcji ze specyfikacji, to osłabienie, a w innym typie zwykła zmiana; zmienione ciało atrapy w `impl/` to usunięty test; zawężenie `type X = T(warunek)` bez zmiany znaczenia to zwykła zmiana z dopiskiem „to samo znaczenie”. Nowa funkcja z uprawnieniem to uprawnienie, a nowa czysta funkcja zwykła zmiana.
- **Mutacje na żądanie.** PROPOZYCJA: [specyfikacja.md](../docs/specyfikacja.md) pokazuje wynik mutacji w każdym `sowa review`. Tu mutacje ruszają tylko z `--mutate` (`sowa review --base REF --mutate`, `sowa test --mutate`), bo każdy mutant to osobne uruchomienie testów. Lista mutantów, które przeżyły, jest dodatkiem do wiersza z liczbami.
- **Warianty w solverze.** PROPOZYCJA: `α.status != Issued` przy typie `Issued | Paid | Cancelled` solver rozumie jako „jeden z pozostałych wariantów”, więc `== Paid` jest ostrzejsze od `!= Issued`, a kontrprzykładem jest konkretny wariant.
- **Property.** Parametry bez uprawnień są losowane z typu: 100 przypadków, ziarno z pliku i linii, więc wynik jest powtarzalny. Generator korzysta z warunku (`α > 0`, `len(α) == 10`, `matches(α, "...")`, `only_digits`, `nip_checksum_ok`, `valid_email`, `starts_with`) i odrzuca wartości, które warunku nie spełniają. Teksty losuje też z listy trudnych przypadków (`<script>`, `&`, cudzysłowy, polskie litery).

## Ograniczenia

- Lambda z blokiem, która raz zwraca `Int`, a raz `Float` albo `Money`, daje listę z obiema liczbami, a `/` dzieli `Int` całkowicie. `sowa check` tego nie widzi.
- Słownik kopiuje się przy każdej zmianie, gdy stary jest jeszcze w rekordzie: przy `counts = put(s.counts, …)` i dopiero potem `s = s with counts: counts` oraz przy `with` w `with` (`x with inner: (x.inner with …)`). W pętli na dużym słowniku pole trzeba zmieniać wprost: `s = s with counts: put(s.counts, …)`. `get(m, k) as List<T>` sprawdza każdy element listy, więc długie listy szybciej zbiera `group_by`.
- `Files` nie czyta bajtów po kawałku: `read_bytes` wczytuje cały plik. `remove` usuwa tylko pliki, a katalog, także pusty, daje `FileRefused`.
- `match` na kilku wartościach nie jest sprawdzany pod kątem kompletności; brak pasującej gałęzi to błąd programu w runtime.
- Wnioskowanie typów jest lokalne i ostrożne: nie zawęża typu po `is`, nie wyprowadza wyniku lambdy z blokiem, nie sprawdza, czy wartość z unią trzymana w zmiennej jest obsłużona (`y = get(m, k)`, potem `y + 1`), a słownik i lista budowane od pustych przyjmują wartości różnych typów (`Map<String, Int | String>`). Warunków w typach (`Int(α > 0)`) nie sprawdza, tylko ich podstawę. Część błędów typów wychodzi więc dopiero w runtime albo w testach.
- Solver zna tylko arytmetykę liniową na liczbach całkowitych, `len`, pola i warianty. Mnożenie dwóch zmiennych, `matches` i wywołania funkcji porównuje tekstowo. Warunków na `Float` nie dowodzi ani nie porównuje, więc każdą zmienioną granicę, także zaostrzoną, `sowa review` pokazuje w osłabieniach jako „nie udało się porównać”.
- Udowodniony warunek wyniku nadal jest sprawdzany w runtime; dowód trafia tylko do raportu `sowa review`. Dowód nie wchodzi do lambd ani do `match` na kilku wartościach, a warunek wołanej funkcji bierze tylko z jej typu wyniku (bez jej ciała).
- `sowa review` nie ma wiersza `testy: 14 przykładów, 3 właściwości…` ze [specyfikacji](../docs/specyfikacja.md), `[review] agent` ani grupowania dużych zmian po module. Mutacje nie zmieniają wywołań ani stałych tekstowych i nie usuwają instrukcji.
- `sowa check --ci` w trybie PR działa tylko z GitHubem i potrzebuje `gh` z tokenem; w trybie podpisu `gh` jest potrzebny tylko do kluczy `@login`. `sowa review --approve` nie podpisuje kluczem GPG ani X.509, tylko SSH. Po force-pushu, który usunął zatwierdzony commit, check nie przechodzi i trzeba zatwierdzić PR ponownie.
