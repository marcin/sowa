# postgres

Biblioteka w języku [Sowa](https://github.com/sowalang/sowa): klient bazy PostgreSQL. Cały protokół jest napisany w Sowie: logowanie, zapytania, transakcje i hurtowe wstawianie. W małych zapytaniach i JSON-ie jest w czołówce sterowników, a milion wierszy czyta wolniej niż najlepsze ([pomiary](docs/porownanie.md)). Przykładowy program: [tasks](https://github.com/sowalang/sowa/tree/main/examples/tasks).

**Wersje 0.x są próbne.** Funkcje i typy mogą się zmienić w każdej wersji.

```sh
sowa add https://github.com/sowalang/postgres
```

## Jak użyć

`sowa add` dopisuje bibliotekę do `sowa.toml`. Adres bazy dopisuje się samemu:

```toml
[resources]
db = { type = "Tcp", url = "postgres://db.firma.pl:5432/sklep", login_env = "DB_LOGIN", only = ["postgres"] }
```

`DB_LOGIN` to zmienna środowiskowa z tekstem `użytkownik:hasło`. Program łączy się przy pierwszym zapytaniu.

```
type Person
  id: Int
  name: String

type PeopleError = postgres.QueryFailed | TcpError | BadRow

fn people(city: String, db: Tcp) -> List<Person> | PeopleError
  rows = try postgres.query("select id, name from people where city = $1", [city], db)
  return postgres.json(rows) as List<Person> or return BadRow
```

Wartości idą osobno od SQL, więc nie zmienią jego treści. Wszystkie funkcje opisuje [src/postgres.sowa](src/postgres.sowa).

| Chcę | Funkcja |
|---|---|
| wykonać zapytanie | `query` |
| dostać rekordy albo odpowiedź w JSON-ie | `json` |
| dostać jedną kolumnę | `ints`, `floats`, `texts`, `blobs` |
| wykonać wszystko albo nic | `transaction` |
| wstawić dużo wierszy | `insert_all` |
| szukać po liście wartości | `array`, np. `where id = any($1)` |

## Testy bez bazy

`sowa test` nie łączy się z bazą. Odpowiada za nią atrapa, która zna zapytania programu:

```toml
[resources.test]
db = { type = "Tcp", fake = "test_db" }
```

Atrapa stoi w `tests/`, bo to kod tylko do testów:

```
// tests/fakes.test.sowa
fn test_db(sent: Bytes) -> Bytes
  return postgres.fake(sent, [
    postgres.Answer(sql: "select id, name from people where city = $1", values: ["Kraków"], columns: ["id", "name"], rows: [[1, "Jan"]]),
  ])
```

Zapytanie albo wartości, których nie ma na liście, kończą się `QueryFailed`. Atrapa nie sprawdza SQL: czy baza go przyjmie, pokaże dopiero uruchomiony program.

## Co warto wiedzieć

- **Szyfrowanie (TLS) jest obowiązkowe**, poza bazą na tym samym komputerze. Certyfikat musi pasować do nazwy serwera. Gdy podpisał go własny urząd, jego plik podaje `ca` w `sowa.toml`. Na macOS działa TLS 1.2, ale nie 1.3, więc serwer, który przyjmuje tylko 1.3, odmówi połączenia.
- **Hasło** baza sprawdza przez SCRAM-SHA-256, domyślne od PostgreSQL 14. Starego MD5 biblioteka nie zna.
- **Zerwane połączenie** wraca samo przy następnym zapytaniu. To, które zostało przerwane, kończy się `TcpError` i nie wiadomo, czy baza je wykonała. Biblioteka go nie powtarza.
- **Powtarzane zapytania** baza analizuje raz na połączenie.
- **Połączenia.** Program z `Server` otwiera ich do 10, więc długie zapytanie nie wstrzymuje innych żądań. Zwykły program ma jedno.
- **Zmiana, która zależy od obecnej wartości,** musi być jednym zapytaniem, np. `update accounts set balance = balance - $1 where id = $2 and balance >= $1`. Między osobnym `select` a `update` inne żądanie może zmienić ten sam wiersz.
- **Transakcja** to lista zapytań znana z góry. Zapytanie nie może zależeć od wyniku poprzedniego.
- **Daty:** `DateTime` w Sowie nie ma strefy ani ułamków sekund, więc `as` je pomija. Pełny zapis daje `texts`.
- **Duże liczby:** `Int` mieści się w ±2⁵³. Większy `bigint` czyta `texts`.

## Czego nie ma

`LISTEN`/`NOTIFY`, `COPY` do pliku, wyników czytanych po kawałku (cały wynik jest w pamięci) i adresów przez gniazdo Uniksa.

## Zmiany w bibliotece

```sh
sowa check
sowa test
sowa review --base main
```

Testy działają bez bazy. Z prawdziwym serwerem, także przez TLS, sprawdza bibliotekę [test w repozytorium Sowy](https://github.com/sowalang/sowa/blob/main/compiler/tests/postgres.rs).

Wynik tych poleceń wklej do opisu PR. Resztę opisu, czyli co ma przejrzeć człowiek, tłumaczy [Opis PR w Sowie](https://github.com/sowalang/sowa/blob/main/docs/pull-requests.md).

Wersja to tag `vX.Y.Z`. Wydanego tagu się nie przesuwa: programy mają w `sowa.toml` hash plików i odrzucą inną treść. Poprawka to zawsze nowa wersja.

## Licencja

[MIT](LICENSE)
