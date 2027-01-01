# Porównanie ze sterownikami PostgreSQL

Biblioteka `postgres` w Sowie obok dziesięciu znanych sterowników z siedmiu języków. Pomiar z 2027-01-01.

**W skrócie:**

- **Małe zapytania, wiele zapytań naraz i JSON: w czołówce.** Przed Sową jest tylko libpq (C), a w JSON-ie także tokio-postgres (Rust). Dotyczy to zwykłego `sowa build`; z `--native` jest wolniej.
- **Odczyt miliona wierszy: piąte miejsce z jedenastu.** pgx i tokio-postgres robią to w 0,16 s, Sowa i gem `pg` z Ruby w 0,26 s.
- **Wstawienie miliona wierszy: piąte miejsce.** tokio-postgres 0,15 s, Sowa 0,27 s.
- **Pamięć przy dużych wynikach to słaba strona.** Sowa trzyma cały wynik (236 MB), a tokio-postgres, libpq i pgx czytają go po kawałku (5, 11 i 19 MB).

## Wyniki

Mediana czasu w sekundach, od startu programu do jego końca. Najlepszy wynik w kolumnie jest pogrubiony.

| Sterownik | Język | Logowanie | 30 tys. małych zapytań | Odczyt 1 mln wierszy | JSON z 1 mln wierszy | 200 tys. `INSERT` naraz | Wstawienie 1 mln wierszy |
|---|---|---|---|---|---|---|---|
| **Sowa** | Sowa | 0,009 | 0,742 | 0,256 | 0,222 | 0,307 | 0,271 |
| **Sowa `--native`** | Sowa | 0,013 | 0,769 | 0,445 | 0,386 | 0,380 | 0,310 |
| libpq | C | 0,017 | **0,692** | 0,174 | **0,198** | **0,280** | 0,156 |
| tokio-postgres | Rust | **0,007** | 1,078 | 0,165 | 0,210 | 0,911 | **0,147** |
| pgx | Go | 0,009 | 0,815 | **0,162** | 0,330 | 0,354 | 0,159 |
| Bun SQL | JavaScript | 0,013 | 0,869 | 0,206 | 0,323 | 1,940 | 0,679 |
| asyncpg | Python | 0,056 | 0,896 | 0,348 | 0,965 | 0,342 | 0,257 |
| gem `pg` | Ruby | 0,078 | 0,817 | 0,258 | 0,722 | 0,611 | 0,403 |
| pgjdbc | Java | 0,179 | 0,871 | 0,494 | – | 0,630 | 0,309 |
| postgres.js | JavaScript | 0,047 | 0,915 | 0,304 | 0,436 | 36,8 | 0,831 |
| psycopg 3 | Python | 0,084 | 1,099 | 0,311 | 0,879 | 1,678 | 0,362 |
| node-postgres | JavaScript | 0,049 | 1,074 | 0,456 | 0,597 | 19,4 | 0,947 |

pgjdbc nie ma wyniku w JSON-ie, bo Java nie ma go w standardowej bibliotece. Różnice do ok. 10% to szum, np. Sowa i libpq przy małych zapytaniach albo tokio-postgres i Sowa w JSON-ie.

Czas procesora i pamięć najszybszych sterowników i gema `pg`, dla tych samych zadań:

| Sterownik | CPU: małe zapytania | CPU: odczyt | CPU: JSON | CPU: wstawienie | Pamięć: odczyt | Pamięć: JSON |
|---|---|---|---|---|---|---|
| Sowa | 0,275 s | 0,208 s | 0,238 s | 0,257 s | 236 MB | 286 MB |
| Sowa, jeden wątek | – | 0,177 s | 0,150 s | 0,262 s | 202 MB | 156 MB |
| libpq | 0,223 s | 0,098 s | 0,112 s | 0,078 s | 11 MB | 11 MB |
| tokio-postgres | 0,348 s | 0,102 s | 0,178 s | 0,058 s | 5 MB | 65 MB |
| pgx | 0,673 s | 0,120 s | 0,359 s | 0,145 s | 19 MB | 384 MB |
| gem `pg` | 0,335 s | 0,251 s | 0,683 s | 0,395 s | 27 MB | 532 MB |

**Sowa liczy w kilku wątkach.** Kompilator sam dzieli pętle, które czytają kolumny i składają JSON, a libpq i tokio-postgres używały tu jednego. Z jednym wątkiem (`SOWA_THREADS=1`) Sowa potrzebuje 0,317 s na odczyt i 0,291 s na JSON.

## Skąd te różnice

- **Małe zapytania** to głównie czekanie na serwer. Sowa wysyła całe zapytanie jednym zapisem i pamięta, że baza już je zna, więc sama zużywa mało procesora.
- **Wiele zapytań naraz.** `transaction` wysyła je bez czekania na odpowiedzi, tak jak tryb potokowy w libpq i `Batch` w pgx. node-postgres wysyła następne dopiero po odpowiedzi na poprzednie.
- **JSON** Sowa składa prosto z bajtów od bazy i nie tworzy po drodze rekordów.
- **Odczyt.** tokio-postgres, pgx i asyncpg biorą liczby w formacie binarnym i zamieniają każdy wiersz od razu po przyjściu. Sowa bierze tekst, zapamiętuje cały wynik i dopiero potem czyta kolumny. Dzięki temu każdy typ PostgreSQL jest czytelny, ale liczby trzeba zamieniać z tekstu.
- **Wstawianie.** `insert_all` używa `COPY`, jak najszybsze sterowniki, ale w formacie tekstowym i z listy, która cała jest w pamięci. Programy z `COPY` w innych językach tworzyły wiersze w trakcie wysyłania.

## Przez TLS

Osobny, wcześniejszy pomiar 20 tys. małych zapytań przez TLS i SCRAM, przed ostatnimi zmianami w bibliotece: Sowa 0,57–0,63 s, libpq 0,55–0,77 s, Bun SQL 0,67–0,70 s. Pozostałych sterowników przez TLS nie mierzyliśmy.

## Jak mierzyliśmy

- **Sprzęt:** Apple M3 Ultra, 28 rdzeni, 256 GB, macOS. Baza PostgreSQL 18.1 na tym samym komputerze, połączenie bez TLS, logowanie SCRAM-SHA-256.
- **Dane:** tabela `items` z milionem wierszy (`id int`, `name text`, `price float8`), 58 MB.
- **Jeden program na sterownik**, jedno połączenie. Porównaliśmy też ich wyniki: sumy, liczbę wierszy i długość JSON-a. Były takie same, tylko JSON z Pythona i Ruby jest dłuższy, bo pisze `1.0` zamiast `1`.
- **Powtórzenia:** pierwszych pięć wierszy tabeli 7 razy, pozostałe 5 razy, na przemian. postgres.js i node-postgres przy 200 tys. `INSERT` tylko raz. Gem `pg` oraz odczyt porcjami w libpq (także dla JSON-a) i w psycopg zmierzyliśmy osobno, 5–7 razy. Sowa, mierzona obok nich dla kontroli, wypadła tak samo jak wcześniej, z różnicą do 2%.
- **Wstawianie w Sowie** zmierzyliśmy ponownie, 7 razy, po przyspieszeniu w wersji 2.0.3. Poprzednia wersja miała w tym pomiarze 0,319 s, libpq 0,171 s, a tokio-postgres 0,161 s, czyli komputer był o 7–10% wolniejszy niż przy reszcie tabeli.
- **Każdy sterownik swoim najlepszym sposobem, jaki znamy.** Wstawianie miliona wierszy: `COPY`, a w Bun SQL, postgres.js i node-postgres jedno `INSERT` z `unnest`.
- **Gem `pg`** działał z YJIT, jak domyślnie w Rails. Używał wyników binarnych, odczytu porcjami po 1000 wierszy i trybu potokowego. To sam gem, bez ActiveRecord, którego nie mierzyliśmy.
- **Programów pomiarowych nie ma w repozytorium.**
- **Komputer nie był pusty:** w tle działały zwykłe programy i indeksowanie dysku.

| Zadanie | Co robi program |
|---|---|
| Logowanie | łączy się i wykonuje `select 1` |
| 30 tys. małych zapytań | jedno po drugim, `select id, name, price from items where id = $1` |
| Odczyt | `select id, name, price from items`, suma liczb i długości nazw |
| JSON | ten sam wynik jako tekst JSON w pamięci |
| 200 tys. `INSERT` naraz | osobne zapytania w jednej transakcji, sposobem sterownika na wiele zapytań |
| Wstawienie | milion wierszy `(id, name)` do pustej tabeli tymczasowej |

Wersje: libpq 18, tokio-postgres 0.7.19, pgx 5.14.1 (Go 1.27.5), pgjdbc 42.7.15 (OpenJDK 24.0.2), asyncpg 0.32.0 z uvloop 0.24.0 i psycopg 3.3.11 z modułem w C (Python 3.13.14), postgres.js 4.4.0 i node-postgres 8.23.1 (Node 22.23.5), Bun 1.4.3, gem pg 1.7.1 z libpq 19 (Ruby 4.0.10).

## Jak czytać te liczby

- **To jeden komputer i jedno połączenie.** Przez prawdziwą sieć o czasie małych zapytań decyduje droga do serwera, a nie sterownik. Wielu połączeń naraz nie mierzyliśmy, a Sowa ich jeszcze nie ma.
- **Czas zawiera start programu.** W Javie, Pythonie i Ruby to 0,05–0,18 s w każdym zadaniu, a Java dopiero po chwili działa pełną szybkością. W długo działającym serwerze wypadłyby lepiej.
- **Node przy 200 tys. `INSERT`** dostał wszystkie zapytania od razu, w jednym `Promise.all`. W mniejszych porcjach może być dużo szybszy.
- **Nie ma tu** Npgsql (.NET), bo na tym komputerze nie było .NET, ani pg-native i sqlx.

Wspólnego, aktualnego rankingu sterowników z różnych języków nie znaleźliśmy. Inne pomiary: [go_db_bench](https://github.com/jackc/go_db_bench) (Go, od autora pgx), [sterowniki w Node](https://dev.to/nigrosimone/benchmarking-postgresql-drivers-in-nodejs-node-postgres-vs-postgresjs-17kl) i [TechEmpower o potokowaniu](https://www.techempower.com/blog/2018/10/30/framework-benchmarks-round-17/).
