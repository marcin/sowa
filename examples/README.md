# Przykłady

Najszybciej pokazuje, o co chodzi, [invoices/](invoices/). Każdy projekt uruchomisz przez `sowa run examples/<nazwa>`, a testy przez `sowa test examples/<nazwa>`. Pliki `.sowa` leżące wprost w tym katalogu to krótkie przykłady składni.

- [hello/](hello/): najprostszy program: pyta o imię i wypisuje powitanie.
- [shop/](shop/): sklep w terminalu podzielony na katalogi. Funkcję woła się ścieżką do jej pliku: `sales.line.total(x)`.
- [amount/](amount/): program, który wypisuje kwotę słownie w wybranej walucie przez bibliotekę z gita, [slownie](https://github.com/sowalang/slownie).
- [transfer/](transfer/): program, który sprawdza numer rachunku biblioteką z gita, [iban](https://github.com/sowalang/iban). Dodaje ją jedno polecenie: `sowa add https://github.com/sowalang/iban`.
- [tasks/](tasks/): lista zadań w bazie PostgreSQL przez bibliotekę z gita, [postgres](https://github.com/sowalang/postgres), napisaną w całości w Sowie. [Pomiary](https://github.com/sowalang/postgres/blob/main/docs/porownanie.md) porównują ją z dziesięcioma znanymi sterownikami.
- [pack/](pack/): program, który pakuje tekst przez bibliotekę z kodem w Ruście, [gzip/](gzip/). W kodzie widać to po przedrostku: `rust.gzip.pack(data)`, a kompilator [ostrzega](../docs/libraries.md#kod-w-ruście), że takiego kodu nie sprawdza.
- [tetris/](tetris/): Tetris w oknie, z dźwiękiem: kolory, punkty i podgląd następnego klocka. Działa na macOS, Linuksie, w przeglądarce i na iPhonie.
- [sowalang/doom](https://github.com/sowalang/doom): chodzenie po mapie z Dooma w oknie, z teksturami, drzwiami i kluczem. Rysuje te same klatki co silnik w Bloodzie i służy do [porównania z nim](../docs/performance.md#sowa-i-blood).
- [primes/](primes/): liczenie liczb pierwszych w kilku wątkach naraz.
- [sowalang/soai-examples](https://github.com/sowalang/soai-examples): programy z biblioteką do AI z gita, [soai](https://github.com/sowalang/soai), napisaną w całości w Sowie. Pierwszy to zadanie z Olimpiady AI: dwa filtry, które naprawiają uszkodzone obrazy.
- [oi/](oi/): trzy zadania z olimpiad informatycznych, rozwiązane w całości w Sowie. Przechodzą wszystkie oficjalne testy, a w katalogu jest tabela z czasem i pamięcią. Uruchomisz je przez `sowa run examples/oi/<nazwa>`.
- [invoices/](invoices/): cały mały projekt do wystawiania faktur. Najszybciej pokazuje, o co chodzi.
- [weather/](weather/): pogoda w terminalu. Pobiera prognozę z otwartego serwera Open-Meteo, a testy działają bez sieci.
- [weather-from-files/](weather-from-files/): mały program z wiersza poleceń: argumenty, plik czytany wiersz po wierszu, słownik i `Float`.
- [fakturownia_web/](fakturownia_web/): aplikacja webowa napisana tak, jakby pisał ją agent: wystawienie, zapis w bazie, wysyłka do KSeF. W [PR.md](fakturownia_web/PR.md) jest wynik `sowa review`, z którego człowiek ją zatwierdza.
- [ttfx_decrypt/](ttfx_decrypt/): efekt `decrypt` z [ttfx](https://github.com/omacom/ttfx) przepisany na Sowę. Wyjście jest identyczne z ttfx bajt w bajt, a przykład służy do pomiaru szybkości ([wyniki](../docs/performance.md#sowa-i-rust-pisany-ręcznie)). [ttfx_decrypt_fast/](ttfx_decrypt_fast/) to ten sam efekt z inną pętlą animacji: w każdej klatce przelicza tylko zmienione wiersze. W Ruście jest ok. 1,3–1,6 raza szybszy od ttfx.
- [benchmarks/](benchmarks/): dwa programy z publicznych benchmarków, w których porównuje się języki: liczenie π i szukanie podobnych wpisów. [Wyniki](../docs/performance.md#sowa-i-inne-języki) są obok C, Rusta, Javy, Swifta, Node, Buna, Pythona i Ruby.
- [bmd/](bmd/): konwerter Markdowna na HTML, kopia programu `bmd` z języka [Blood](https://github.com/anomalyco/blood). Wyjście jest identyczne bajt w bajt. Służy do [porównania z Bloodem](../docs/performance.md#sowa-i-blood), a [bmd_web/](bmd_web/) uruchamia go [w przeglądarce](../docs/browser.md) i podaje stronę serwerem w Sowie.
- [bcsv/](bcsv/): program do plików CSV: liczenie, wybór kolumn, filtr i statystyki. Kopia pięciu poleceń `bcsv` z Blooda, z tym samym wynikiem i tymi samymi komunikatami błędów. Duże pliki zwykle przerabia szybciej niż oryginał, a najwięcej traci przy liczeniu wierszy w pliku z cudzysłowami; [comparison.md](bcsv/docs/comparison.md) mówi, ile i dlaczego.
- [todobackend/](todobackend/): serwer zadań z bazą SQLite: REST API, strona i HTMX, kopia programu `todobackend` z Blooda. Pokazuje JSON w obie strony, pliki strony i [porównanie szybkości serwera](../docs/performance.md#sowa-i-blood).
- [server/](server/): strona, na której widać, jak działa serwer HTTP: wolne żądania nie blokują szybkich, a pięć kliknięć naraz daje jedną wysyłkę.
- [outbox/](outbox/): serwer, który przyjmuje faktury od razu, a wysyła je w tle. Gdy druga strona nie działa, faktury czekają w bazie.
- [sowalang/tasman1](https://github.com/sowalang/tasman1): gra logiczna z 1995 roku przepisana z Turbo Pascala. Działa w oknie i gra dźwiękiem głośnika PC, a testy porównują jej ekrany co do punktu z klatkami oryginału. Działa na macOS, Linuksie i w przeglądarce.
- [sowalang/soweb-examples](https://github.com/sowalang/soweb-examples): aplikacje webowe z frameworkiem [soweb](https://github.com/sowalang/soweb). Pierwsza to lista klientów w PostgreSQL, w której AI proponuje zmiany przez MCP, a człowiek zatwierdza je na stronie.
