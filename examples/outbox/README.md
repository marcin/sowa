# Przykładowy projekt: wysyłka w tle

Serwer przyjmuje fakturę od razu, a wysyła ją potem. Strona nie czeka na KSeF, a gdy KSeF nie działa, faktura czeka w bazie i wychodzi, gdy znowu działa. Nie ma do tego drugiego programu ani kolejki.

Całość trzyma się na jednej linii w [impl/web.impl.sowa](impl/web.impl.sowa):

```
web.serve(req => handle(req, db), background: () => send_waiting(db, ksef))
```

Serwer woła `send_waiting` w kółko, sekundę po końcu poprzedniego wywołania. Zasady opisuje [docs/design.md](../../docs/design.md#praca-w-tle-background).

## Uruchomienie

KSeF udaje tu atrapa z testów, więc nic nie wychodzi do sieci:

```
compiler/target/release/sowa run --fake ksef examples/outbox
```

W drugim oknie:

```
$ curl -X POST http://127.0.0.1:7778/invoices/7
{"number":"7","state":"Waiting"}
$ curl http://127.0.0.1:7778/invoices/7      # po sekundzie
{"number":"7","state":"Sent"}
```

Faktury `400` atrapa nie przyjmuje (`Rejected`), a faktura `503` czeka bez końca i zatrzymuje następne, tak jak przy awarii KSeF. Żeby zacząć od nowa, usuń `examples/outbox/outbox.db`.

## Testy

```
compiler/target/release/sowa check examples/outbox
compiler/target/release/sowa test examples/outbox
```

Testy wołają `send_waiting(db, ksef)` wprost, jak każdą inną funkcję. Jedno wywołanie w teście to jedno wywołanie w serwerze.

## Struktura

| Plik | Zawartość |
|---|---|
| `src/outbox.sowa` | faktura, jej stany i wysyłka |
| `src/web.sowa` | zapytania, odpowiedzi i `main` |
| `tests/fakes.test.sowa` | atrapa KSeF |
