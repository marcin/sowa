# Przykładowy projekt: todobackend

Serwer zadań z bazą SQLite: REST API, strona w przeglądarce i fragmenty HTML dla HTMX. To przepisany na Sowę program [todobackend](https://github.com/anomalyco/blood/tree/427981f/bench/everyday/todobackend) z repozytorium języka Blood. Oryginał jest na licencji MIT ([LICENSE](LICENSE)).

![Strona z listą zadań: pole na nowe zadanie, trzy zadania, z których pierwsze jest odhaczone, i filtry pod listą](assets/screenshot.png)

Serwer przechodzi wszystkie publiczne testy [Todo-Backend](https://todobackend.com), tak samo jak oryginał. Co wyszło w Sowie szybciej, a co wolniej, opisuje [docs/comparison.md](docs/comparison.md).

Przykład pokazuje:

- tabelę adresów w jednym `match`: po lewej metoda i ścieżka, po prawej funkcja ([impl/api.impl.sowa](impl/api.impl.sowa)),
- JSON czytany prosto do rekordu i wysyłany z rekordu. Wszystko, co serwer może odpowiedzieć, jest w jednym typie, `Response` ([src/api.sowa](src/api.sowa)),
- `PATCH`, który zmienia tylko podane pola: `title: String | NoField` ([src/todos.sowa](src/todos.sowa)),
- numer zadania z licznika, nadawany w transakcji ([impl/todos.impl.sowa](impl/todos.impl.sowa)),
- stronę z JavaScriptem w zwykłym pliku i dostęp dla strony spod innego adresu, włączone w [sowa.toml](sowa.toml),
- dokumentację API, której przykłady są testami ([docs/api.md](docs/api.md)).

## Uruchomienie

Potrzebny jest Rust (cargo). Z katalogu głównego repozytorium:

```sh
cargo build --release --manifest-path compiler/Cargo.toml
compiler/target/release/sowa run examples/todobackend
```

Strona jest pod adresem http://127.0.0.1:3000, a zadania zapisują się w `examples/todobackend/todos.db`. API można wołać z terminala:

```sh
curl -d '{"title": "mleko"}' http://127.0.0.1:3000/todos
curl -X PATCH -d '{"completed": true}' http://127.0.0.1:3000/todos/1
curl http://127.0.0.1:3000/todos
```

`sowa build examples/todobackend` tworzy zwykły program `examples/todobackend/.sowa/app_rs`, ze stroną w środku. Baza `todos.db` powstaje w katalogu, w którym się go uruchomi.

Sprawdzenie:

```sh
compiler/target/release/sowa check examples/todobackend
compiler/target/release/sowa test examples/todobackend
```

## Struktura

Człowiek czyta `sowa.toml`, `src/` i `docs/`.

```
todobackend/
  sowa.toml            plik bazy, adres serwera, dostęp z innych stron, katalog strony
  src/
    todos.sowa         zadania i to, co można z nimi zrobić
    api.sowa           odpowiedzi serwera, zadanie w JSON-ie i na liście HTMX
  impl/
    todos.sowa         odczyt i zapis w bazie
    api.sowa           tabela adresów i funkcje, które odpowiadają
    public/index.html  strona: HTML, CSS i JavaScript z oryginału
  docs/
    api.md             adresy, błędy, HTMX, z testowanymi przykładami
    comparison.md      zgodność z oryginałem i pomiary
```

## Czego nie obsługuje

- Logowania. Każdy, kto łączy się z serwerem, widzi i zmienia wszystkie zadania. Serwer słucha tylko na tym komputerze, ale `cors = "*"` dopuszcza każdą stronę otwartą w przeglądarce ([docs/api.md](docs/api.md#adres-i-dostęp)).
- Dzielenia listy na strony. `GET /todos` zwraca wszystkie zadania.
- Kodu 405. Zła metoda pod znanym adresem, np. `PUT /todos`, daje 404.
- `order` poza zakresem ±2⁵³, w którym liczby całkowite są dokładne także w JavaScripcie.
