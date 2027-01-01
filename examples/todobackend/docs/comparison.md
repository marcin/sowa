# Porównanie z Bloodem

[Blood](https://github.com/anomalyco/blood) to nowy język kompilowany do kodu maszynowego, z naciskiem na szybkie budowanie. [todobackend](https://github.com/anomalyco/blood/tree/427981f/bench/everyday/todobackend) to jeden z programów w jego repozytorium: serwer zadań z bazą SQLite, REST API, stroną i fragmentami HTML dla HTMX. Szybkość serwera i budowanie gotowego programu porównano z wersją 0.0.26 (commit `5e39bf1`), a resztę z 0.0.25 (commit `427981f`).

W skrócie:

- **Oba serwery robią to samo.** Przechodzą wszystkie 16 publicznych testów Todo-Backend, a strona działa identycznie.
- **W pracy Sowa jest szybsza.** Wynik testów jest po 0,007 s od zmiany, a w Bloodzie po 4,9 s, choć nie są to te same testy (niżej). Gotowy program powstaje w 0,19 s (`sowa build`, przez Rust, domyślnie) albo w 0,007 s (`sowa build --native`), a w Bloodzie w 1,3 s.
- **Odczyt jest szybszy w Sowie**, po `sowa build` od 1,2 do 2,5 raza. Samą stronę i nowe połączenia oba serwery obsługują tak samo szybko.
- **Zapis też jest szybszy w Sowie**, po `sowa build` od 1,9 do 4 razy. Część tej przewagi bierze się stąd, że SQLite z macOS lżej zapisuje na dysk. Gdy oba programy zapisują tak samo, Sowa jest szybsza od 1,1 do 2,7 raza.
- **Program po `--native` przegrywa na długiej liście.** Przy kilku zadaniach jest prawie tak szybki jak po `sowa build`. Przy 1000 zadań jest od niego 2–5 razy wolniejszy w `GET /todos` i w odhaczaniu, czyli wolniejszy też od Blooda.
- **Blood jest lepszy** w komunikatach o błędnym JSON-ie, jego baza zajmuje 3,5 raza mniej miejsca, a z gotową bazą startuje trochę szybciej (2,9 wobec 3,6 ms). Szybszy jest też przy ponad 180 tys. zadań, bo takiej listy Sowa nie trzyma już w pamięci.

## Co porównano

Adresy i odpowiedzi są te same, a [strona](../impl/public/index.html) jest skopiowana z oryginału i ma zmieniony tylko podtytuł. Oba serwery odpowiadają na zapytania w jednym wątku i trzymają dane w SQLite w trybie WAL. Sowa ma jeszcze drugi wątek, który w tle przepisuje dziennik bazy do jej pliku. Sowa wypisuje też log każdego zapytania, a Blood nie.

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

Mediana czasu całego polecenia na Apple M3 Ultra, 2026-12-28. Przed każdym poleceniem zmienia się ta sama linia w obu programach, licznik niezrobionych zadań. Sowa i Blood działały na przemian, po 9 prób (`blood test` 2), Blood bez demona w tle.

| | Sowa | Blood |
|---|---|---|
| sprawdzenie: `sowa check`, `blood check` | **0,005 s** | 0,08 s |
| testy: `sowa test`, `blood test` | **0,007 s** | 4,9 s |
| działający serwer: `sowa run`, `blood build --dev` | **0,009 s** | 1,0 s |
| testy po rustc: `sowa test --release` | 0,33 s | – |

Gotowy program, 2026-12-30, Blood 0.0.26 (po zmianie mediana z 7 prób, od zera z 5, a w Bloodzie z 3):

| | po zmianie | od zera |
|---|---|---|
| `sowa build` (Rust, domyślnie) | 0,19 s | 0,45 s |
| `sowa build --native` (macOS na Apple Silicon) | **0,007 s** | **0,006 s** |
| `blood build --release` | 1,3 s | 9,5 s |

Testy sprawdzają co innego. `blood test` (7 testów) uruchamia prawdziwy serwer, wysyła do niego zapytania przez sieć i sprawdza też JavaScript strony. `sowa test` (13 testów) woła funkcje wprost, na bazie w pamięci. Sieć, CORS i wiele zapytań w jednym połączeniu sprawdzają w Sowie testy kompilatora, a JavaScriptu strony nie sprawdza nic.

## Szybkość serwera

Zapytania na sekundę przez jedno i przez osiem otwartych połączeń, 2026-12-30, Blood 0.0.26. Pytający program działał na tym samym komputerze, a serwery na przemian. To mediany z 3–5 pomiarów po 0,35–0,7 s. Wszystkie odpowiedzi miały kod 2xx.

### Odczyt

| Zapytanie | Połączenia | `sowa build` (Rust, domyślnie) | `sowa build --native` | Blood |
|---|---|---|---|---|
| `GET /todos`, 3 zadania | 1 | **52 600** | 47 900 | 39 600 |
| | 8 | **160 400** | 138 000 | 86 100 |
| `GET /todos`, 1000 zadań | 1 | **5 710** | 2 630 | 2 830 |
| | 8 | **6 330** | 2 770 | 3 150 |
| `GET /todos/1` | 1 | **52 800** | 52 100 | 43 300 |
| | 8 | 152 500 | **157 500** | 103 600 |
| `GET /htmx/todos`, 1000 zadań | 1 | **3 200** | 2 250 | 1 270 |
| | 8 | **3 420** | 2 400 | 1 370 |
| `GET /`, strona 21 KB | 1 | 55 400 | 53 400 | 54 100 |
| | 8 | 156 600 | 145 300 | 159 900 |

Gdy każde `GET /todos/1` otwiera nowe połączenie, oba serwery są równie szybkie: 35 200 w Sowie i 34 200 w Bloodzie przy ośmiu naraz (2026-12-29, `sowa build`).

### Zapis

| Zapytanie | Połączenia | `sowa build` (Rust, domyślnie) | `sowa build --native` | Blood | Blood z zapisem na dysk jak w Sowie |
|---|---|---|---|---|---|
| `POST /todos` | 1 | 32 800 | **33 300** | 15 500 | 31 200 |
| | 8 | **75 300** | 73 600 | 18 700 | 48 100 |
| `PATCH /htmx/todos/1/toggle`, 20 zadań | 1 | **32 800** | 29 400 | 17 000 | 23 500 |
| | 8 | **85 000** | 68 500 | 21 500 | 33 400 |
| `PATCH /htmx/todos/1/toggle`, 1000 zadań | 1 | **20 700** | 6 550 | 9 530 | 10 900 |
| | 8 | **36 100** | 7 720 | 11 500 | 13 400 |

Raz na kilkaset zmian SQLite czeka na dysk. Blood czeka wtedy, aż dysk potwierdzi zapis (`F_FULLFSYNC`, tu średnio 3,6 ms). SQLite z macOS pilnuje tylko kolejności zapisów (`F_BARRIERFSYNC`, 0,35 ms). W obu programach zanik zasilania może zabrać ostatnie zmiany, ale nie psuje bazy. Ostatnia kolumna pokazuje Blooda z tym lżejszym zapisem, czyli różnicę między samymi programami. Gdy na odwrót to Sowa czeka na potwierdzenie, jest szybsza od zwykłego Blooda od 1,6 do 3,9 raza (2026-12-29, `sowa build`).

Najwolniejsze zapytania też są w Sowie krótsze. W pomiarze z 29 grudnia (`sowa build`) jedno na tysiąc dodań przy ośmiu połączeniach trwa dłużej niż 1,3 ms, a w Bloodzie dłużej niż 19 ms (z lżejszym zapisem 1,7 ms).

## Program, start i pamięć

| | `sowa build` (Rust, domyślnie) | `sowa build --native` | Blood |
|---|---|---|---|
| rozmiar programu | **0,9 MB** | 1,2 MB | 5,1 MB, razem z SQLite |
| start z istniejącą bazą | 3,6 ms | 3,7 ms | **2,9 ms** |
| start z nową bazą | **4,7 ms** | **4,7 ms** | 41 ms |
| pamięć po pierwszym zapytaniu | **3 MB** | **3 MB** | 6 MB |
| pamięć po 500 tys. tych samych zapytań | **43 MB** | – | 74 MB |
| plik bazy ze 100 tys. zadań | 11,7 MB | – | **3,3 MB** |
| dziennik bazy przy ciągłym zapisie | 16,5 MB | – | **2,5 MB** |

Rozmiar, start i pamięć po pierwszym zapytaniu są z 2026-12-30, a trzy ostatnie wiersze z 2026-12-29 i bez `--native`. Start to czas od uruchomienia do pierwszej odpowiedzi, mediana z 15 prób. Przy nowej bazie Blood głównie czeka na dysk. Plik bazy jest w Sowie większy, bo zadanie leży w nim jako JSON razem z nazwami pól, a klucze są jeszcze raz w indeksie.

## Skąd wynik

- **Testy i budowanie.** `sowa test` i `sowa run` nie tworzą kodu maszynowego, a `sowa build` kompiluje tylko funkcje programu. Serwer HTTP, JSON i obsługa bazy są gotowe w runtime, a SQLite jest w systemie. Blood ma serwer HTTP i SQLite w źródłach, więc przy budowaniu od zera kompiluje także je.
- **Odczyt.** Lista zadań zostaje w Sowie w pamięci, a baza mówi tylko, czy nie zmienił jej inny program. Jedno `GET /todos` przy ośmiu połączeniach to w obu programach 3,8 µs procesora w systemie (sieć i blokady pliku bazy). Reszta to w Sowie 2,3 µs, a w Bloodzie 8,9 µs.
- **Zapis.** Nowe zadanie zmienia w Sowie trzy strony bazy (rekord, indeks kluczy i licznik numerów), a w Bloodzie dwie, bo numer zadania jest od razu kluczem tabeli. Sowa nadrabia to z zapasem. Zapytania, które przyszły w tej samej chwili, zatwierdza razem, a odpowiedzi wysyła dopiero potem. Dziennik bazy przepisuje do jej pliku drugi wątek, więc zapytania na to nie czekają.
- **Procesor.** Razem z drugim wątkiem dodanie zadania kosztuje przy ośmiu połączeniach 13 µs, a w Bloodzie 20 µs. Przy jednym połączeniu odrobinę oszczędniejszy jest Blood: 20 wobec 21 µs.
- **`--native`.** Serwer HTTP i baza są w runtime, takim samym w obu programach, więc krótkie zapytania trwają podobnie. Przy 1000 zadań więcej pracy przypada prawdopodobnie na kod samego programu, który po rustc jest szybszy. Dokładnej przyczyny jeszcze nie zbadano.
- **Długa lista.** Po odhaczeniu trzeba policzyć niezrobione zadania. Blood pyta o liczbę bazę (`SELECT count(*)`), a Sowa liczy je w pamięci.

## Co ta kopia poprawiła w Sowie

Przed tym przykładem serwer w Sowie umiał tylko strony HTML, a z bazy nie dało się nic usunąć. Doszły:

- JSON w odpowiedziach (rekord albo lista w `body`) i kody 201, 204 i 500,
- `query`, czyli część adresu po `?`,
- `cors` i `static` w `sowa.toml`: dostęp dla strony spod innego adresu i katalog z plikami strony,
- `NoField`: w `PATCH` brak pola znaczy co innego niż `null`,
- `db.delete`,
- wiele zapytań w jednym połączeniu i jedna pętla dla wszystkich połączeń. Mały program obsługuje dzięki temu 4–6 razy więcej zapytań na sekundę niż wcześniej,
- szybsza baza w serwerze: wspólny zapis, lista w pamięci i dziennik przepisywany w tle. Kod przykładu się nie zmienił. Przy ośmiu połączeniach dodawanie przyspieszyło z 38 do 75 tys. na sekundę, a odhaczenie jednego z 1000 zadań z 6 do 26 tys.,
- granice dla danych z zewnątrz, np. głębokość JSON-a. Bez nich jedno zapytanie mogło zatrzymać serwer na minutę.

## Słaby punkt

- **Baza w Sowie podaje jedną wartość albo wszystkie.** Filtr, liczenie i sortowanie robi program, więc czas rośnie z liczbą zadań: odhaczenie jednego z 20 trwa 0,03 ms, a jednego z 1000 już 0,06 ms (w Bloodzie 0,11 ms). Lista zostaje w pamięci, dopóki ma do 32 MB, czyli do ok. 180 tys. krótkich zadań. Dłuższą Sowa czyta z bazy przy każdym zapytaniu i wtedy szybszy jest Blood: odhaczenie jednego z 250 tys. zadań trwa w nim 11 ms, a w Sowie 56 ms.
- **Baza zajmuje więcej miejsca** niż w Bloodzie: plik jest 3,5 raza większy, a dziennik przy ciągłym zapisie dochodzi do 16,5 MB.
- **Komunikat o błędnym JSON-ie nie wskazuje pola.** `body as NewTodo or …` mówi tylko, że treść nie pasuje do typu.
- **JavaScriptu strony nie sprawdza żaden test** i nie ograniczają go uprawnienia.
- **Pomiary są tylko z macOS.** Na Linuksie SQLite z systemu zwykle czeka na dysk po każdej zmianie. Zapis w Sowie będzie tam wolniejszy, ale zanik zasilania nie zabierze potwierdzonych zmian. Zapytania zatwierdzane razem czekają na dysk raz, a nie każde osobno.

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
