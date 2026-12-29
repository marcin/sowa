# Porównanie z Bloodem

[Blood](https://github.com/anomalyco/blood) to nowy język kompilowany do kodu maszynowego, z naciskiem na szybkie budowanie. [todobackend](https://github.com/anomalyco/blood/tree/427981f/bench/everyday/todobackend) to jeden z programów w jego repozytorium: serwer zadań z bazą SQLite, REST API, stroną i fragmentami HTML dla HTMX. Porównanie dotyczy wersji Blood 0.0.25, commit `427981f`.

W skrócie:

- **Oba serwery robią to samo.** Przechodzą wszystkie 16 publicznych testów Todo-Backend, a strona działa identycznie.
- **W pracy Sowa jest szybsza.** Wynik testów jest po 0,007 s od zmiany, a w Bloodzie po 4,9 s, choć nie są to te same testy (niżej). Gotowy program powstaje w 0,20 s, a w Bloodzie w 1,6 s.
- **Odczyt jest szybszy w Sowie**, od 1,1 do 1,9 raza. Samą stronę i nowe połączenia oba serwery obsługują tak samo szybko.
- **W zapisie raz szybsza jest Sowa, raz Blood.** Zmiana zadania (`PATCH /todos/1`) jest zawsze szybsza w Sowie, od 1,2 do 2,5 raza. Dodawanie jest w Sowie 2 razy szybsze tylko dlatego, że SQLite z macOS lżej zapisuje na dysk. Gdy oba programy zapisują tak samo, szybciej dodaje Blood.
- **Blood jest lepszy** na bardzo długiej liście (odhaczenie jednego z 1000 zadań trwa w nim prawie o połowę krócej) i w komunikatach o błędnym JSON-ie.

## Co porównano

Adresy i odpowiedzi są te same, a [strona](../impl/public/index.html) jest skopiowana z oryginału i ma zmieniony tylko podtytuł. Oba serwery działają na jednym wątku i trzymają dane w SQLite w trybie WAL. Sowa wypisuje log każdego zapytania, a Blood nie.

SQLite nie jest to samo. Sowa używa biblioteki z systemu (w macOS 15.7 to wersja 3.43.2), a Blood ma w programie własną, napisaną od nowa w Bloodzie.

| Liczba linii | Sowa | Blood |
|---|---|---|
| kod serwera | 287 (`src/` 100, `impl/` 187) | 370 |
| strona | 721 | 723 |
| testy | w `src/` i w [api.md](api.md) | 1252 |

W Sowie człowiek czyta specyfikację, czyli `src/`, `docs/api.md` i `sowa.toml`. To 224 linie.

## Zgodność

| Sprawdzenie | Wynik |
|---|---|
| 16 [publicznych testów](https://github.com/TodoBackend/todo-backend-js-spec) Todo-Backend w Chrome, ze strony pod innym adresem | Blood, `sowa build` i `sowa run` przechodzą wszystkie |
| te same kliknięcia na stronie w Chrome: dodanie czterech zadań, odhaczenie, filtry, zmiana tytułu, usunięcie, ponowne wczytanie | po każdym kroku widać to samo |
| 61 zapytań do API, HTMX i strony, także błędnych | 41 odpowiedzi takich samych, 20 różnych |

Porównanie odpowiedzi pomija odstępy w HTML-u i w JSON-ie, podtytuł strony i dopisek `charset=utf-8`, który dodaje Sowa. Różnice:

- W 13 odpowiedziach kod 400 jest ten sam, a inny jest tekst błędu. Blood podaje pole i miejsce: ``field `title`: expected str, found Token.End at 1:10``. Sowa podaje, czego oczekuje: `expected title (text) and optional completed (true or false) and order (integer)`.
- W 3 odpowiedziach inne są nagłówki CORS albo brakuje znaku nowej linii po `Not Found`.
- W 4 odpowiedziach inny jest kod HTTP:

| Zapytanie | Sowa | Blood |
|---|---|---|
| `PUT /todos` | 404 | 405 z listą metod w nagłówku `Allow` |
| `OPTIONS` pod nieznanym adresem | 204 | 404 |
| `POST /todos` z danymi formularza zamiast JSON-a | 201 | 400 |
| `order` większe niż 2⁵³ | 400 | 201 |

## Sprawdzanie, testy i budowanie

Mediana czasu całego polecenia na Apple M3 Ultra, 2026-12-28. Przed każdym poleceniem zmienia się ta sama linia w obu programach, licznik niezrobionych zadań. Sowa i Blood działały na przemian, po 9 prób (`blood test` 2, a „od zera” 1), Blood bez demona w tle.

| | Sowa | Blood |
|---|---|---|
| sprawdzenie: `sowa check`, `blood check` | **0,005 s** | 0,08 s |
| testy: `sowa test`, `blood test` | **0,007 s** | 4,9 s |
| działający serwer: `sowa run`, `blood build --dev` | **0,009 s** | 1,0 s |
| gotowy program: `sowa build`, `blood build --release` | **0,20 s** | 1,6 s |
| gotowy program od zera | **0,41 s** | 6,8 s |
| testy po rustc: `sowa test --release` | 0,33 s | – |

Testy sprawdzają co innego. `blood test` (7 testów) uruchamia prawdziwy serwer, wysyła do niego zapytania przez sieć i sprawdza też JavaScript strony. `sowa test` (13 testów) woła funkcje wprost, na bazie w pamięci. Sieć, CORS i wiele zapytań w jednym połączeniu sprawdzają w Sowie testy kompilatora, a JavaScriptu strony nie sprawdza nic.

## Szybkość serwera

Zapytania na sekundę przez jedno i przez osiem otwartych połączeń. Pytający program działał na tym samym komputerze, każdy pomiar trwał 0,8 s, Sowa i Blood na przemian. Wszystkie odpowiedzi miały kod 2xx.

### Odczyt

| Zapytanie | 1 połączenie: Sowa | Blood | 8 połączeń: Sowa | Blood |
|---|---|---|---|---|
| `GET /todos`, 3 zadania | **47 900** | 36 700 | **134 300** | 78 800 |
| `GET /todos`, 1000 zadań (112 KB) | **3 380** | 2 680 | **4 290** | 3 080 |
| `GET /todos/1` | **48 500** | 43 800 | **139 300** | 107 200 |
| `GET /htmx/todos`, 1000 zadań | **2 210** | 1 240 | **2 550** | 1 330 |
| `GET /`, strona 21 KB | 54 900 | 53 300 | 122 000 | 118 100 |
| `GET /todos/1`, za każdym razem nowe połączenie | 15 700 | 16 100 | 34 300 | 33 700 |

### Zapis

| Zapytanie | Połączenia | Sowa | Blood | Blood z zapisem na dysk jak w Sowie |
|---|---|---|---|---|
| `POST /todos` | 1 | 29 000 | 15 100 | **29 400** |
| | 8 | 38 000 | 18 000 | **54 900** |
| `PATCH /todos/1` | 1 | **34 700** | 18 600 | 27 800 |
| | 8 | **65 400** | 25 700 | 46 800 |
| `PATCH /htmx/todos/1/toggle`, 20 zadań | 1 | **28 300** | 15 700 | 22 600 |
| | 8 | **45 700** | 20 900 | 32 600 |
| `PATCH /htmx/todos/1/toggle`, 1000 zadań | 1 | 5 600 | 9 300 | **10 800** |
| | 8 | 6 300 | 11 000 | **13 300** |

Raz na kilkaset zmian SQLite czeka na dysk. Blood czeka wtedy, aż dysk potwierdzi zapis (`F_FULLFSYNC`, tu średnio 3,6 ms). SQLite z macOS pilnuje tylko kolejności zapisów (`F_BARRIERFSYNC`, 0,35 ms). W obu programach zanik zasilania może zabrać ostatnie zmiany, ale nie psuje bazy. Ostatnia kolumna pokazuje Blooda z tym lżejszym zapisem, czyli różnicę między samymi programami. Gdy na odwrót to Sowa czeka na potwierdzenie, w każdym wierszu szybszy jest ten sam program, który jest tu pogrubiony.

## Program, start i pamięć

| | Sowa | Blood |
|---|---|---|
| rozmiar programu | **0,8 MB** | 5,0 MB, razem z SQLite |
| start z istniejącą bazą | 6 ms | **5 ms** |
| start z nową bazą | **8 ms** | 45 ms |
| pamięć po pierwszym zapytaniu | **3 MB** | 6 MB |
| pamięć po tej samej długiej pracy | **14 MB** | 24 MB |

Start to czas od uruchomienia do pierwszej odpowiedzi, mediana z 20 prób. Przy nowej bazie Blood też głównie czeka na dysk: z lżejszym zapisem startuje w 17 ms.

## Skąd wynik

- **Testy i budowanie.** `sowa test` i `sowa run` nie tworzą kodu maszynowego, a `sowa build` kompiluje tylko funkcje programu. Serwer HTTP, JSON i obsługa bazy są gotowe w runtime, a SQLite jest w systemie. Blood ma serwer HTTP i SQLite w źródłach, więc przy budowaniu od zera kompiluje także je.
- **Odczyt.** Według profilu jedno `GET /todos` przy ośmiu połączeniach to w obu programach ok. 5 µs pracy systemu: sieć i blokady pliku bazy. Reszta to w Sowie ok. 2 µs, a w Bloodzie ok. 8 µs, z czego 3 µs zajmuje samo kopiowanie pamięci.
- **Dodawanie.** Nowe zadanie zmienia w Sowie trzy strony bazy: rekord, indeks kluczy i licznik numerów. W Bloodzie dwie, bo numer zadania jest od razu kluczem tabeli.
- **Długa lista.** Po odhaczeniu trzeba policzyć niezrobione zadania. Blood pyta o liczbę bazę (`SELECT count(*)`), a Sowa czyta wszystkie zadania.

## Co ta kopia poprawiła w Sowie

Przed tym przykładem serwer w Sowie umiał tylko strony HTML, a z bazy nie dało się nic usunąć. Doszły:

- JSON w odpowiedziach (rekord albo lista w `body`) i kody 201, 204 i 500,
- `query`, czyli część adresu po `?`,
- `cors` i `static` w `sowa.toml`: dostęp dla strony spod innego adresu i katalog z plikami strony,
- `NoField`: w `PATCH` brak pola znaczy co innego niż `null`,
- `db.delete`,
- wiele zapytań w jednym połączeniu i jedna pętla dla wszystkich połączeń. Mały program obsługuje dzięki temu 4–6 razy więcej zapytań na sekundę niż wcześniej,
- granice dla danych z zewnątrz, np. głębokość JSON-a. Bez nich jedno zapytanie mogło zatrzymać serwer na minutę.

## Słaby punkt

- **Baza w Sowie podaje jedną wartość albo wszystkie.** Filtr, liczenie i sortowanie robi program, więc czas rośnie z liczbą zadań. Odhaczenie jednego z 1000 zadań trwa 0,18 ms, a w Bloodzie 0,11 ms (z lżejszym zapisem 0,09 ms).
- **Komunikat o błędnym JSON-ie nie wskazuje pola.** `body as NewTodo or …` mówi tylko, że treść nie pasuje do typu.
- **JavaScriptu strony nie sprawdza żaden test** i nie ograniczają go uprawnienia.
- **Pomiary są tylko z macOS.** Na Linuksie SQLite z systemu zwykle czeka na dysk po każdej zmianie. Zapis w Sowie będzie tam wolniejszy, ale zanik zasilania nie zabierze potwierdzonych zmian.

## Jak powtórzyć

Z katalogu głównego repozytorium. Baza `todos.db` powstaje w bieżącym katalogu:

```sh
cargo build --release --manifest-path compiler/Cargo.toml
compiler/target/release/sowa build examples/todobackend
examples/todobackend/.sowa/app_rs
```

W Bloodzie, z katalogu jego repozytorium. Serwer zajmuje ten sam port:

```sh
blood build --release bench.everyday.todobackend.main -o todobackend
./todobackend
```

Szybkość mierzy `ab`, który jest w każdym macOS, a w Linuksie w pakiecie `apache2-utils`. Tabele powstały własnym programem, a `ab` pokazuje te same proporcje:

```sh
echo '{"title":"mleko"}' > mleko.json
curl -d @mleko.json -H 'Content-Type: application/json' http://127.0.0.1:3000/todos
ab -q -k -c 8 -n 100000 http://127.0.0.1:3000/todos
ab -q -k -c 8 -n 50000 -m PATCH http://127.0.0.1:3000/htmx/todos/1/toggle
ab -q -k -c 8 -n 50000 -p mleko.json -T application/json http://127.0.0.1:3000/todos
```

„Failed requests” to tu odpowiedzi innej długości niż pierwsza, bo zmieniają się numery i liczniki. Błędy byłyby w wierszu „Non-2xx responses”.

Publiczne testy działają w przeglądarce. Usuwają wszystkie zadania z serwera:

```sh
git clone https://github.com/TodoBackend/todo-backend-js-spec
python3 -m http.server 8000 --directory todo-backend-js-spec
```

i strona `http://127.0.0.1:8000/index.html?http://127.0.0.1:3000/todos`.
