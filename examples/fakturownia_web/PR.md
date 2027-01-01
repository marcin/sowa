# PR: fakturownia_web

Przykład, jak wygląda PR, w którym agent AI napisał całą aplikację, a człowiek ją zatwierdza. Wynik `sowa review` niżej pochodzi z kompilatora z [compiler/](../../compiler), a numery linii zgadzają się z plikami w tym katalogu.

## Zadanie dla agenta

> Aplikacja webowa do faktur. Formularz: nabywca (nazwa, NIP, e-mail) i pozycje (nazwa, ilość, cena netto, stawka VAT). Faktura dostaje numer FV/rok/kolejny i trafia do bazy. Z jej strony można wysłać ją do KSeF (https://ksef.pl/api, POST /invoices, JSON, odpowiedź z numerem KSeF). Błąd KSeF nie może zgubić faktury.

## Opis PR od agenta

> Nowa aplikacja `fakturownia_web`.
>
> - Wystawienie i wysyłka to dwa kroki ([decyzja 001](docs/decyzje/001-ksef-osobnym-krokiem.md)). Wystawienie nie ma `Http`.
> - Numer nadaje się w transakcji razem z zapisem, bez luk (`impl/storage.impl.sowa`).
> - Ponowna wysyłka zakłada, że ksef.pl dla tego samego numeru zwraca ten sam numer KSeF ([decyzja 002](docs/decyzje/002-ponowna-wysylka.md)). To założenie jest w atrapie `ksef_fake`. Do potwierdzenia: dokumentacja ksef.pl tego nie opisuje.
> - Testy: 24 przykłady, 4 `property`, 1 `proof`, 2 bloki `sowa` w instrukcji i 2 testy atrapy. Wszystkie na `[resources.test]`, bez sieci.
> - Poza zakresem: logowanie, CSRF, korekty, prawdziwy format FA.

## Wynik `sowa review`

Prawdziwy wynik kompilatora dla PR, który dodaje ten katalog, przy pustym `docs.lock` (`main` bez projektu). W katalogu `docs.lock` jest już wypełniony, czyli taki, jaki zostaje po przejrzeniu opisów.

```
$ sowa review --base main --mutate

Specyfikacja (src/, docs/, tests/, sowa.toml): nowy projekt, 18 zmian, reszta zwykła

  [1] uprawnienie     db                sowa.toml:12          nowy zasób Db: sqlite:fakturownia.db
  [2] uprawnienie     ksef              sowa.toml:16          nowy zasób Http: https://ksef.example/api, token z KSEF_TOKEN
  [3] uprawnienie     web               sowa.toml:17          nowy zasób Server: nasłuch 0.0.0.0:8080
  [4] uprawnienie     find_invoice      src/storage.sowa:13   nowa funkcja z DbRead (db: sqlite:fakturownia.db)
  [5] uprawnienie     get_invoice       src/web.sowa:50       nowa funkcja z DbRead (db: sqlite:fakturownia.db)
  [6] uprawnienie     get_list          src/web.sowa:43       nowa funkcja z DbRead (db: sqlite:fakturownia.db)
  [7] uprawnienie     handle            src/web.sowa:37       nowa funkcja z Db, Clock, Http (db: sqlite:fakturownia.db, clock, ksef: https://ksef.example/api)
  [8] uprawnienie     issue_invoice     src/issuing.sowa:42   nowa funkcja z Db, Clock (db: sqlite:fakturownia.db, clock)
  [9] uprawnienie     list_invoices     src/storage.sowa:16   nowa funkcja z DbRead (db: sqlite:fakturownia.db)
 [10] uprawnienie     main              src/main.sowa:4       nowa funkcja z Db, Clock, Http, Server (db: sqlite:fakturownia.db, clock, ksef: https://ksef.example/api, web: 0.0.0.0:8080)
 [11] uprawnienie     mark_sent         src/storage.sowa:22   nowa funkcja z Db (db: sqlite:fakturownia.db)
 [12] uprawnienie     post_invoice      src/web.sowa:46       nowa funkcja z Db, Clock (db: sqlite:fakturownia.db, clock)
 [13] uprawnienie     post_ksef         src/web.sowa:52       nowa funkcja z Db, Clock, Http (db: sqlite:fakturownia.db, clock, ksef: https://ksef.example/api)
 [14] uprawnienie     save_new_invoice  src/storage.sowa:8    nowa funkcja z Db (db: sqlite:fakturownia.db)
 [15] uprawnienie     send_to_ksef      src/ksef.sowa:37      nowa funkcja z Http, Db, Clock (ksef: https://ksef.example/api, db: sqlite:fakturownia.db, clock)

      DbRead (db) mają tylko: find_invoice, list_invoices, get_list, get_invoice
      Db (db) mają tylko: issue_invoice, send_to_ksef, main, save_new_invoice, mark_sent, handle, post_invoice, post_ksef
      Clock (clock) mają tylko: issue_invoice, send_to_ksef, main, handle, post_invoice, post_ksef
      Http (ksef) mają tylko: send_to_ksef, main, handle, post_ksef
      Server (web) ma tylko: main

 [16] usunięty test   db                sowa.toml:23          nowy zasób testowy Db: w pamięci
 [17] usunięty test   clock             sowa.toml:24          nowy zasób testowy Clock: zegar zatrzymany na 2026-09-27T10:00:00
 [18] usunięty test   ksef              sowa.toml:25          nowy zasób testowy Http: atrapa ksef_fake
      zwykłe: 26 typów, 15 czystych funkcji, 24 example, 4 property, 1 proof, 2 bloki sowa w docs/, 2 testy w tests/

Funkcje do testów (tests/), do przeczytania: ksef_fake (tests/ksef_fake.test.sowa:5)

Kod (impl/): 7 plików, 301 linii.
      do przeczytania (CODEOWNERS): impl/storage.impl.sowa (40 linii)
      reszta nie wymaga przeglądu
      warunki wyniku: 11 udowodnionych, 2 sprawdzane w runtime (format_number, save_new_invoice)
      mutacje wykryte przez testy: 22 z 34
      przeżyły, bo żaden test ich nie wykrywa:
        impl/invoice.impl.sowa:5   line_net: 2 → 3
        impl/invoice.impl.sowa:13  totals: 2 → 3
        impl/issuing.impl.sowa:32  issue_invoice: 1 → 2
        impl/issuing.impl.sowa:36  issue_invoice: 1 → 2
        impl/issuing.impl.sowa:36  issue_invoice: + → -
        impl/storage.impl.sowa:27  next_seq: 1 → 2
        impl/storage.impl.sowa:27  next_seq: + → -
        impl/types.impl.sowa:4     vat_percent: 8 → 9
        impl/types.impl.sowa:5     vat_percent: 5 → 6
        impl/web.impl.sowa:86      form_page: 0 → 1
        impl/web.impl.sowa:89      form_page: 1 → 2
        impl/web.impl.sowa:89      form_page: + → -

Opisy do przejrzenia (docs.lock):
      decyzje/001-ksef-osobnym-krokiem.md: cały plik, #001-wysyłka-do-ksef-jest-osobnym-krokiem, #decyzja, #dlaczego, #konsekwencje
      decyzje/002-ponowna-wysylka.md: cały plik, #002-ponowna-wysyłka-do-ksef-jest-bezpieczna, #jak-tego-pilnować
      uzytkownik/faktury.md: #faktury, #stawki-vat, #sumy, #wystawianie-faktury, #wysyłka-do-ksef
      zalozenia.md: #błędy, #dane-z-formularza, #kwoty, #nip, #numeracja, #testy, #uprawnienia
      po przejrzeniu: sowa review --confirm-docs
```

## Co sprawdza człowiek

Najpierw uruchamia aplikację (`sowa run --fake ksef examples/fakturownia_web`, potem http://localhost:8080) i przechodzi cały przepływ: formularz z błędną ilością, poprawna faktura, wysyłka, drugi klik. Potem czyta wynik od góry:

1. **Zasoby [1]–[3].** Czy program ma łączyć się tylko z tą bazą i z ksef.pl. `web` nasłuchuje na `0.0.0.0:8080`, a aplikacja nie ma logowania ([poza zakresem](docs/zalozenia.md#poza-zakresem)). Tu człowiek decyduje, czy to ma być `127.0.0.1`.
2. **Kto ma `Http`.** Linia „Http (ksef) mają tylko” pokazuje jeden łańcuch: `main`, `handle`, `post_ksef`, `send_to_ksef`. `post_invoice` i `issue_invoice` go nie mają, więc wystawienie niczego nie wysyła, i to bez czytania `impl/`.
3. **Kto ma `Db`, a kto `DbRead` [4]–[15].** Strony, które tylko pokazują (`get_list`, `get_invoice`), nie zapiszą niczego.
4. **Atrapa [18].** Jest wymieniona pod listą jako „do przeczytania”. Człowiek czyta `tests/ksef_fake.test.sowa` i potwierdza założenie z decyzji 002 albo je odrzuca. Tego żaden solver nie rozstrzygnie, bo dotyczy cudzego serwera.
5. **Numeracja.** Czyta `impl/storage.impl.sowa`: licznik i faktura w jednej transakcji.
6. **Mutacje.** Nie czyta kodu, tylko listę mutantów, które przeżyły. `vat_percent: 8 → 9` znaczy, że żaden przykład nie liczy stawki 8% ani 5% (w `src/types.sowa` są tylko 23% i 0%). `next_seq: 1 → 2` w linii 27 znaczy, że żaden test nie wystawia dwóch faktur po kolei, więc skok numeru o 2 przeszedłby niezauważony. Takie luki człowiek odsyła agentowi jako brakujące `example` w `src/`. Warunki wyniku bez dowodu (`format_number`, `save_new_invoice`) sprawdza runtime, a pierwszy także `sowa test` na losowych danych. `save_new_invoice` ma `Db`, więc losowych danych nie dostaje.
7. **Opisy.** Czyta sekcje z listy, a potem uruchamia `sowa review --confirm-docs`. Polecenie zapisuje w `docs.lock` bieżące hashe z jego adresem z `git config user.email`. Commit z `docs.lock` idzie do tego samego PR.

Osłabień i rozszerzeń nie ma, bo projekt jest nowy: nie ma starego warunku, z którym można by porównać. Kodu w `impl/web.impl.sowa`, `impl/issuing.impl.sowa` i pozostałych człowiek nie czyta. Pilnują go typy w `src/`, przykłady, `property` i `proof`.

## Po zatwierdzeniu

Agent dostaje z CI uwagę o literówce w komunikacie i poprawia `impl/web.impl.sowa`. To przechodzi, bo `impl/web.impl.sowa` nie ma właściciela.

Potem agent „przy okazji” zmienia atrapę, żeby 422 zwracała też dla pustej listy pozycji. `sowa check --ci` tego nie przepuszcza:

```
błąd: specyfikacja zmieniła się po zatwierdzeniu (zatwierdzone na 8c41d0e)
        tests/ksef_fake.test.sowa: usunięte albo zmienione ciało ksef_fake
      potrzebne ponowne zatwierdzenie PR
```

Przy ponownym zatwierdzeniu `sowa review --base 8c41d0e` pokazuje tylko tę zmianę, w kategorii „usunięty test” („zmieniona funkcja do testów”), bo zmiana atrapy zmienia to, wobec czego przechodzą istniejące testy.
