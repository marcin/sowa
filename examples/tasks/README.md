# Przykładowy projekt: lista zadań w PostgreSQL

Mały program na bibliotece [postgres](../postgres/). Dodaje, wypisuje i odhacza zadania:

```
$ createdb tasks
$ export TASKS_DB_LOGIN="jan:hasło"
$ compiler/target/release/sowa run examples/tasks -- add "Kup mleko"
Dodane: 1. Kup mleko
$ compiler/target/release/sowa run examples/tasks -- list
1. Kup mleko
$ compiler/target/release/sowa run examples/tasks -- done 1
Zrobione
```

- [sowa.toml](sowa.toml): adres bazy, zmienna z hasłem i `only`, czyli które moduły mogą z nią rozmawiać.
- [src/store.sowa](src/store.sowa): zadania w bazie. Tabelę tworzy pierwsze `add`.
- [impl/store.impl.sowa](impl/store.impl.sowa): zapytania. Wiersze stają się rekordami przez `postgres.json(rows) as List<Task>`.
- [impl/fakes.impl.sowa](impl/fakes.impl.sowa): atrapa bazy. Testy działają bez PostgreSQL.

Sprawdzenie:

```sh
compiler/target/release/sowa check examples/tasks
compiler/target/release/sowa test examples/tasks
```
