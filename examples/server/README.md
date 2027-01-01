# Przykładowy projekt: jak działa serwer HTTP

Jedna strona, na której widać, jak zachowuje się serwer Sowy. Stronę i wszystkie odpowiedzi daje ten sam program, bez innych usług i bez internetu.

![Oś czasu: pięć wolnych żądań i dwa szybkie, które kończą się w ich trakcie](screenshot.png)

## Uruchomienie

W katalogu głównym repozytorium:

```
cargo build --release --manifest-path compiler/Cargo.toml
compiler/target/release/sowa run examples/server > /dev/null
```

Potem otwórz http://127.0.0.1:7777/. Zamiast `run` można `build`, a potem `examples/server/.sowa/app_rs`. Baza to plik `examples/server/server.db`.

Bez `> /dev/null` serwer wypisuje każde żądanie, także pytania o stan kuriera, a tych są **dziesiątki tysięcy na jedno wolne żądanie**. Błędy programu widać zawsze.

## Na co patrzeć

- **Wolne i szybkie.** Wolne żądanie zamawia kuriera i czeka 2–3 s. Szybkie kliknięte w tym czasie wraca po kilku milisekundach, choć program ma jeden wątek.
- **Pięć kliknięć, jedna wysyłka.** Kurier dostaje jedno zlecenie, a cztery żądania dostają odpowiedź „już nadana”. Liczbę zleceń liczy kurier po stronie serwera.
- **Wpisy.** Zwykły zapis i odczyt: JSON, kody 201 i 400.

Strona pokazuje najwyżej 5 wolnych naraz, bo przeglądarka otwiera do jednego adresu 6 połączeń. Setki naraz widać z terminala:

```
for i in $(seq 200); do curl -s -o /dev/null -w '%{time_total}\n' -X POST http://127.0.0.1:7777/wolne & done; wait
```

Każde kończy się po około 3 s, a nie jedno po drugim.

## Skąd wolny kurier

Sowa nie ma `sleep` ([otwarte pytanie](../../docs/przemyslenia2027.md#otwarte-pytania)). Wolny obcy serwer gra więc ten sam program: zasób `kurier` w `sowa.toml` to `Http` z adresem samego serwera. `POST /kurier/zlecenia` zapisuje czas przyjęcia, a `GET /kurier/zlecenia/{numer}` odpowiada „w drodze”, dopóki nie miną 3 sekundy zegara. Żądanie, które zamówiło kuriera, pyta w pętli, najdłużej 10 sekund. Zmieniając port, zmień go w `kurier` i w `web`.

Serwer musi mieć włączone czekanie na sieć: z `SOWA_THREADS=1` wołanie samego siebie nie dostanie odpowiedzi.

## Testy

```
compiler/target/release/sowa check examples/server
compiler/target/release/sowa test examples/server
```

Testy nie używają sieci: kuriera udaje funkcja `kurier_fake` z `tests/fakes.test.sowa`.

## Struktura

| Plik | Zawartość |
|---|---|
| `src/parcels.sowa` | paczki i zamawianie kuriera |
| `src/courier.sowa` | udawany kurier |
| `src/posts.sowa` | lista wpisów |
| `src/web.sowa` | żądania, odpowiedzi i `main` |
| `impl/public/index.html` | strona; fragmenty kodu na niej są przepisane z `impl/` |
