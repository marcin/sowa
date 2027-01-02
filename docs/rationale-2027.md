# Przemyślenia 2027

Dalszy ciąg [rationale.md](rationale.md).

## Lekkie procesy z Elixira i serwer, który czeka (2027-01-01)

**Stan: zrobione.** Opis dla piszącego program: [Zapytanie, które czeka na sieć](design.md#zapytanie-które-czeka-na-sieć). Przykład ze stroną: [examples/server](../examples/server/).

Pytanie brzmiało: czy warto wziąć z Elixira lekkie procesy? Odpowiedź: warto wziąć to, że czekanie jednego zapytania nie zatrzymuje reszty. Samych procesów w języku nie.

### Problem

Serwer obsługiwał zapytania po jednym, a `Http` i wbudowana wtedy poczta (`Mailer`) wstrzymywały cały program. Jeden wolny obcy serwer zatrzymywał stronę wszystkim, `Http` na najwyżej 10 s, a poczta na 20 s.

Próba: jedno zapytanie czeka 2 s na obcy serwer, a 0,2 s po nim przychodzi zwykłe zapytanie o stronę.

| Zwykłe zapytanie | Czas |
|---|---|
| przed zmianą | 1,8 s |
| po zmianie | 0,0003–0,0004 s |

### Co dają procesy w Elixirze

| Cecha | Sowa |
|---|---|
| Czekanie jednego procesu nie wstrzymuje innych | jest: zapytanie, które czeka, oddaje wątek |
| Długie liczenie nie wstrzymuje innych | jest, gdy liczy się w [`threads.map`](#liczenie-w-serwerze-na-innych-rdzeniach-2027-01-01). W Erlangu działa to samo z siebie, więc nie można zapomnieć. W Sowie przed zapomnianym chroni limit `max_request_seconds` |
| Program używa wszystkich rdzeni | do liczenia w `threads.map` tak. **Same zapytania obsługuje jeden rdzeń, tu Erlang jest lepszy** |
| Błąd kończy jeden proces | jest, poza rekurencją bez końca |
| Procesy nie mają wspólnej pamięci | jest: wartości się nie zmieniają, a zmienne nie przeżywają zapytania |
| Dwa procesy, które zmieniają ten sam wiersz w bazie | **Sowa jest lepsza:** pilnuje tego sama. W Elixirze trzeba pamiętać o blokadzie wiersza, jednym procesie na wiersz albo numerze wersji |
| Stan w pamięci procesu i nadzorca, który wznawia proces | nie ma: stan aplikacji jest w jej bazie i przeżywa restart. Pracę w tle serwer woła od nowa także po błędzie ([`background`](#praca-w-tle-obok-serwera-2027-01-02)) |

### Stan jest w bazie aplikacji

Sowa nie ma własnej, wspólnej bazy. Aplikacja ma bazę tylko wtedy, gdy wpisze ją w `[resources]`, np. `db = { type = "Db", url = "sqlite:todos.db" }`, i każda ma swój plik. Nazwy kolekcji i typy wartości wybiera aplikacja. W pliku SQLite wszystkie kolekcje leżą w jednej tabeli `sowa_kv` (kolekcja, klucz, wartość), ale w kodzie tej tabeli nie widać.

### Jak to działa

- **Każde zapytanie, które może czekać, ma własny stos.** Gdy woła `Http`, runtime przełącza się na następne zapytanie, a wraca, gdy przyjdzie odpowiedź. Wszystko działa dalej w jednym wątku systemu, więc wartości nie potrzebują blokad. Pamięć zajmuje tylko ta część stosu, której zapytanie użyje.
- **Program, który na nic nie czeka, nie ma osobnych stosów** i działa tak jak dotąd.
- **Kompilator sprawdza, czy po wysłaniu zapytanie może jeszcze coś zapisać.** Jeśli tak, runtime pamięta klucze, które zapytanie czytało i zapisywało. Inne zapytanie, które chce taki klucz zmienić albo przeczytać go przed własnym wysłaniem, czeka na koniec pierwszego.
- **Zapytanie, które nic jeszcze nie wysłało, może zacząć od nowa**, bo nie zostawiło śladu. Tak samo działa [wspólny zapis](rationale.md#inne-decyzje). Dzięki temu drugie kliknięcie „wyślij” widzi fakturę już wysłaną.
- **Transakcja, która zostawia ślad w środku, zaczyna dopiero wtedy, gdy nikt inny niczego nie trzyma.** Ślad to wysłanie albo zapis do drugiej bazy. Po nim transakcji nie da się już powtórzyć, a czekać z otwartą nie wolno, bo jej cofnięcie zabrałoby też cudze zapisy. Inne zapytania nie zostawiają w tym czasie śladu, więc transakcja na pewno się doczeka.
- **Limitu 10 s na odpowiedź pilnuje serwer, a nie libcurl.** Libcurl liczy też czas, gdy wątek był zajęty i nikt nie odbierał odpowiedzi. Program dostawał wtedy `HttpError`, choć wysłanie się udało, i mógł wysłać drugi raz.

### Dwa kłopoty, których to pilnuje

```
invoice = find_invoice(number, db)
ksef.post("/invoices", body)      // tu wchodzą inne zapytania
db.save("invoices", …)
```

- **Nadpisana zmiana:** `save` zapisuje fakturę odczytaną przed czekaniem.
- **Podwójna wysyłka:** drugi klik w czasie czekania widzi fakturę jeszcze niewysłaną. W [fakturownia_web](../examples/fakturownia_web/) komentarz obiecuje „drugi klik niczego nie wysyła”, więc runtime musi tego dotrzymać.

| Wariant | Ocena |
|---|---|
| **Wchodzi każde zapytanie, a runtime pilnuje kluczy, których używa to czekające** | **wybrane.** Dwie różne faktury wychodzą naraz, a ta sama po kolei. Człowiek nie uczy się żadnej reguły |
| W czasie czekania przechodzą tylko zapytania, które czytają | odrzucone: zapisy i wysyłki dalej szłyby po jednym, więc jeden wolny serwer blokowałby wszystkie formularze |
| Kompilator zabrania zapisać dane odczytane przed `Http` | odrzucone: to nowa reguła do nauczenia, a przed podwójną wysyłką nie chroni |
| Wchodzi każde zapytanie, bez sprawdzania | odrzucone: wyścig, którego z kodu nie widać |

### Porównanie z Elixirem

Apple M3 Ultra, klient na tym samym komputerze, program z `sowa build`. Po stronie Elixira 1.19 Bandit i Finch, czyli serwer i klient HTTP, na których zwykle stoi Phoenix. Odpowiedź to jedno słowo, a obcy serwer odpowiada po 2 s. W wierszach z przepustowością jest mediana z trzech prób.

| Próba | Sowa przed zmianą | Sowa | Elixir |
|---|---|---|---|
| zapytań na sekundę, 64 połączenia | 142 tys. | 143 tys. | 110 tys. |
| 800 zapytań naraz czeka na obcy serwer, razem | po kolei, więc ok. 27 min | 2,1 s | 2,2 s |
| zwykłe zapytanie w tym czasie, mediana | czeka | 0,07–0,09 ms | 0,14–0,15 ms |
| pamięć programu po tych próbach | | 38 MB | 199 MB |

Sowa używa przy tym jednego rdzenia, a Elixir wielu. Gdy odpowiedź wymaga dłuższego liczenia, trzeba je w Sowie przenieść do [`threads.map`](#liczenie-w-serwerze-na-innych-rdzeniach-2027-01-01).

### Czekanie w transakcji to błąd kompilacji

`db.transaction` trzyma całą bazę. Gdyby w środku czekała na obcy serwer, staliby wszyscy, nawet 10 s. W kodzie tego nie widać, a w testach wszystko działa, bo atrapa odpowiada od razu. Dlatego `Http`, `Tcp` i `clock.sleep` w transakcji to błąd kompilacji, także w funkcji, którą transakcja wywołuje ([założenia](design.md#zapytanie-które-czeka-na-sieć)).

Odrzucone:

- **Zostawić, a opisać w dokumentacji:** kto jej nie przeczyta, dowie się dopiero od wolnego serwera.
- **Uwaga zamiast błędu:** nie ma programu, któremu to czekanie jest potrzebne. Wysyła się przed transakcją albo po niej.
- **Wpuszczać innych w trakcie transakcji:** widzieliby dane zapisane do połowy.

Analiza nie śledzi lambdy schowanej w liście. Taki program się kompiluje i działa, tylko transakcja wstrzymuje wtedy innych.

### Pauza: `clock.sleep`

Bez pauzy program, który czekał na gotowy wynik u obcego serwera, pytał bez przerwy. W [examples/server](../examples/server/) było to ok. 50 tys. pytań w 3 s, a z `clock.sleep(100)` jest 20–30. Opis: [Pauza](design.md#pauza-clocksleep).

Odrzucone:

- **Globalne `sleep(ms)`:** funkcja, która czeka, wyglądałaby w sygnaturze na czystą.
- **Osobne uprawnienie `Timer`:** jedno słowo więcej do nauczenia, a pauza i tak należy do zegara.
- **Sekundy albo typ czasu (`2s`):** sekundy wymagałyby ułamków, a typ czasu to nowa składnia dla jednej metody. Milisekundy to liczba całkowita, jak w JavaScripcie.
- **Prawdziwe czekanie w testach:** test ponawiania trwałby tyle, ile ponawianie.

### Limity czasu i pamięci

Żeby na swoim serwerze dać innym uruchamiać programy w Sowie, trzeba ograniczyć ich czas i pamięć. Opis: [Limity programu](design.md#limity-programu-program-w-sowatoml). Program bez limitów nie zwolnił: różnica czasu przed zmianą i po niej mieści się w tym, co między kolejnymi uruchomieniami.

Odrzucone:

- **Sprawdzanie czasu w pętlach i wywołaniach:** spowolniłoby także programy bez limitów albo wymagało drugiej wersji każdego programu.
- **Przerwanie zapytania sygnałem w dowolnym miejscu:** zostawiłoby w połowie zmianę w pamięci albo w bazie. Dlatego zapytanie, które liczy bez przerwy dłużej niż `max_request_seconds`, kończy cały program.
- **Limity tylko w systemie (`ulimit`, kontener):** na macOS nie ograniczają pamięci, a program kończy się wtedy bez słowa o powodzie. Przy obcym kodzie i tak są potrzebne jako druga warstwa.

### Odrzucone

- **Procesy w języku (`spawn`, `send`, `receive`):** żeby przeczytać taki kod, trzeba wiedzieć, kto do kogo wysyła, w jakiej kolejności i co czeka w skrzynce. Tego nie widać w sygnaturach.
- **Nadzorcy i stan w pamięci procesu:** po restarcie stan znika albo trzeba go odtworzyć, więc i tak potrzebna jest baza. Wraca to do rozważenia przy połączeniach otwartych na stałe, np. czacie. Wcześniejszy szkic `process … supervised` jest w [rationale.md](rationale.md#szkice-na-później).
- **`async` i `await`:** dzielą funkcje na dwa rodzaje, a czytelnik musi wiedzieć, który jest który ([Wątki](rationale.md#wątki-2026-12-31)).
- **Cały program w wielu wątkach:** liczniki odwołań musiałyby być bezpieczne w wątkach, co zwolniłoby każdy program.

### Następne kroki

1. **Kilka procesów serwera z `Db`.** Z bazą za `Tcp` już działają ([`processes`](#kilka-procesów-serwera-2027-01-02)). Trudność: pilnowanie kluczy musi wtedy działać między procesami.
2. **Zadania w tle zapisane w bazie.** Zrobione: w jednym serwerze wystarczy [`background`](#praca-w-tle-obok-serwera-2027-01-02), a przy kilku robi to biblioteka [`sojob`](#biblioteka-sojob-2027-01-02). Wysłanie e-maila albo faktury nie musi trzymać przeglądarki. Zadanie zapisuje się razem z danymi, przeżywa restart i jest ponawiane. Ponawianie wymaga, żeby druga strona rozpoznała powtórkę, bo inaczej drugie `post` wystawi drugą fakturę.

### Otwarte pytania

- **Testy.** Jak w `tests/` zapisać „drugi klik w czasie wysyłki”? Dziś sprawdzają to tylko testy kompilatora.

## Literał obok kwoty w liście na oba typy (2027-01-01)

**Stan: zrobione.** Reguła: [design.md](design.md), „Do zmiennej, listy i słownika z `Float` albo `Money`…”.

### Problem

Biblioteka `postgres` przyjmuje wartości zapytania jako `List<Value>`, a `Value` to m.in. `Int`, `Float` i `Money`. W `[1, price]` literał `1` brał typ od kwoty obok, więc do bazy szło `1.00`, a kolumna `int` odpowiadała błędem `22P02`. Zmienna `id` z wartością 1 w tym samym miejscu działała. W `[1, 2.5]` było podobnie: `1` stawało się `Float`, więc `match` wybierał gałąź `Float`.

### Decyzja

Gdy miejsce, do którego trafia lista, przyjmuje i `Int`, i `Float` albo `Money`, literał zachowuje się jak zmienna: `1` to `Int`, a `2.5` to `Float`. Zamiana literału jest po to, żeby w liście samych kwot dzielenie nie ucinało groszy. W liście na oba typy autor sam napisał, że chce je rozróżniać.

Bez zmian zostaje lista bez takiego typu: `[3, price]` przypisane do zmiennej to dwie kwoty.

### Odrzucone

- **Literał zawsze bierze typ sąsiada.** Ta sama lista znaczyła co innego z literałem i ze zmienną, a `sowa check` nic o tym nie mówił.
- **Literał zostaje sobą także w `at([3, price], 0) / n` i `sum([…]) / n`, gdy wynik ma typ `Int | Money`.** Typ w tym miejscu ma liczba, a nie lista. Dzielenie zaczęłoby ucinać grosze: z 1,50 robiłoby się 1.

## `matches` bez nawrotów (2027-01-01)

**Stan: zrobione.** Opis: [compiler/README.md](../compiler/README.md#reguły-których-nie-ma-w-specyfikacji), „Wyrażenia regularne”.

`matches` próbowało po kolei wszystkich sposobów dopasowania. Przy `^([a-z0-9]+[.-]?)+@[a-z]+$`, czyli zwykłym sprawdzeniu adresu, 30 znaków od obcego klienta zajmowało serwer na 30 s, a każdy następny znak podwajał ten czas. Teraz wyrażenie jest automatem, który czyta tekst raz.

Odrzucone:

- **Ostrzeżenie w `sowa check` o groźnym wyrażeniu:** agent i człowiek musieliby wiedzieć, czym są nawroty, a rozpoznanie takich wyrażeń nie jest pewne.
- **Limit kroków:** ten sam tekst raz by pasował, a raz kończył program błędem.
- **Biblioteka `regex` z Rusta:** program z `sowa build` kompiluje się bez pobierania paczek, a ta dołożyłaby do niego więcej kodu niż cały dzisiejszy silnik.
- **Odwołania do grup i `(?=…)`:** wymagają nawrotów.

## Porównanie w pętli w teście też jest sprawdzeniem (2027-01-01)

**Stan: zrobione.** Reguła: [design.md](design.md), „Przykład może mieć kilka linii”.

### Problem

W `test` i w `example` na kilka linii sprawdzane były tylko linie na samej górze. Porównanie w `for`, `while`, `if`, `match` albo w lambdzie było liczone, a jego wynik ginął. Pętla po przypadkach nie mogła więc zawieść, nawet na złym kodzie, i nic o tym nie mówiło. Wyszło to w bibliotece `search`: test odmiany słów przechodził na kodzie, który miał błąd.

### Decyzja

Linia, która nie jest przypisaniem, jest sprawdzeniem wszędzie w teście. Wyjątkiem jest wywołanie, które z definicji nic nie zwraca, np. `db.save(…)` albo funkcja bez typu wyniku: to zwykły krok. Wcześniej na górze testu kończyło się porażką „wynik: (brak wartości)”, a przypisać go nie można, więc zapis do bazy trzeba było schować w pętli, w `run_main` albo w funkcji, która coś zwraca.

### Odrzucone

- **Błąd kompilacji przy porównaniu w pętli.** Pętla po przypadkach to naturalny zapis, a człowiek i tak czyta ją jako sprawdzenie.
- **Przyjmowanie każdego wywołania, które oddało brak wartości.** O tym, czy linia jest krokiem, decyduje sygnatura, a nie to, co akurat wyszło. Inaczej zły wynik mógłby przejść jako krok.

## Warunek w osobnej linii funkcji to błąd (2027-01-01)

**Stan: zrobione.** Reguła: [design.md](design.md#funkcje).

### Problem

W teście `twice(x) == 5` w osobnej linii jest sprawdzeniem. W zwykłej funkcji, także w funkcji pomocniczej w `tests/`, ta sama linia była liczona, a jej wynik ginął. Kto przeniósł sprawdzenia z testu do funkcji pomocniczej, miał test, który przechodził także na złym kodzie.

### Decyzja

`sowa check` zgłasza błąd, gdy w osobnej linii funkcji stoi porównanie, `is`, `not` albo warunek z `&&` i `||`. W poprawnym programie jest niepotrzebna, a gdy ważne jest samo wywołanie w środku, wystarczy ono bez porównania.

### Odrzucone

- **Sprawdzenia w funkcjach z `tests/`.** Ta sama linia znaczyłaby co innego zależnie od katalogu, a porażka wskazywałaby funkcję zamiast testu. Funkcja pomocnicza może zwrócić wynik, a test go porówna.
- **Ostrzeżenie zamiast błędu.** Test, który niczego nie sprawdza, wygląda jak test, który przechodzi, a ostrzeżenie łatwo przeoczyć.

### Otwarte pytanie

- **Inne wyniki, które giną:** `n + 1` albo `contains(xs, 3)` w osobnej linii też nic nie robi. Czy `sowa check` ma zgłaszać każdy pominięty wynik? Własna funkcja może mieć skutki, np. zapisywać do bazy, więc jej wywołanie musiałoby zostać dozwolone. Pominięty [błąd](#pominięty-błąd-to-błąd-kompilacji-2027-01-01) `sowa check` już zgłasza.

## Pominięty błąd to błąd kompilacji (2027-01-01)

**Stan: zrobione.** Reguła: [design.md](design.md#błędy).

### Problem

`save(task, db)`, które zwraca `Saved | TooLong`, mogło stać w osobnej linii funkcji. Gdy zapis się nie udał, program szedł dalej i wypisywał „zapisane”. Sygnatura obiecywała, że błędu nie da się przeoczyć, a `sowa check` pilnował tego tylko przy zapisie do pliku i przy `net.start_tls`. Tak samo ginął `DbError` z transakcji: program na bazie tylko do odczytu kończył się kodem 0, choć niczego nie zapisał.

### Decyzja

`sowa check` zgłasza błąd, gdy w osobnej linii funkcji, także pomocniczej w `tests/`, stoi wywołanie, którego wynik może być błędem. Obejmuje to funkcje programu, funkcje wbudowane, metody uprawnień, `db.transaction` i listę z błędami z `xs.map(…)`. Komunikat podaje, jaki błąd ginie, a `try` podpowiada tylko tam, gdzie wolno go napisać.

Unia pod własną nazwą, np. `type Saving = Saved | DiskFull`, nie mówi, który wariant jest błędem, więc jej też nie wolno pominąć. Komunikat wymienia wtedy wszystkie warianty.

Błędem bywa też rekord, np. `type NoStock` z polem `left` w `-> Int | NoStock`. Na początku reguła szukała tylko wariantów, więc taki błąd ginął. Przechodził też użyty jako wartość: `1 + take(2)` przerywało program dopiero w działaniu. Teraz oba miejsca traktują rekord tak jak wariant, a pierwsza możliwość w typie to zwykły wynik, tak jak w `try`.

Gdy taka linia kończy funkcję albo lambdę, która ma coś zwrócić, brakuje w niej `return`. Zgłasza ją wtedy tylko reguła [drogi bez `return`](#droga-bez-return-to-błąd-2027-01-01), żeby jedna linia nie dostała dwóch różnych rad.

W 243 projektach (przykłady, testy, narzędzia i biblioteki) nie było ani jednego takiego miejsca, więc reguła niczego w nich nie zmienia.

### Odrzucone

- **Ostrzeżenie zamiast błędu.** Program, który zgubił błąd, wygląda jak program, który działa, a ostrzeżenie łatwo przeoczyć.
- **Zgłaszanie każdego pominiętego wyniku.** Funkcja, która zapisuje do bazy i zwraca liczbę wierszy, bywa wołana tylko dla zapisu. Liczba nie mówi, że coś się nie udało.
- **Każda druga możliwość w typie.** `-> Int | String` to dwie zwykłe wartości i żadna nie mówi, że coś się nie udało. Taki wynik wolno pominąć.
- **Zakaz błędów z polami, które nie są wariantami.** Rekord z opisem błędu czyta się tak samo jak wariant z polami, a programy już go używają.
- **Tylko unie zapisane wprost w sygnaturze.** Wystarczyłoby nadać unii nazwę, żeby reguła przestała działać.

### Błąd, który nie ma znaczenia

Czasem program ma iść dalej także po błędzie, np. gdy zamówienie jest już zapisane, a nie udało się wysłać powiadomienia. Zapisuje się to tak: `_sent = mailer.send(…)`. Działało to już wcześniej, bo nazwa od `_` wyłącza uwagę „nie jest używane”. Nazwa zostaje w kodzie i mówi, co pominięto.

Komunikat o pominiętym błędzie tego zapisu nie podpowiada. Agent wybierałby go wtedy jako najkrótszą poprawkę, a zwykle błąd trzeba obsłużyć.

Odrzucone:

- **Osobne słowo, np. `ignore mailer.send(…)`:** człowiek musiałby poznać kolejne słowo, a nazwa od `_` mówi to samo.
- **Samo `_ = mailer.send(…)`:** nie mówi, co pominięto, choć kompilator to przyjmuje.

Koszt: `_sent = …` stoi zwykle w `impl/`, którego `sowa review` nie pokazuje. Gdy błąd ma znaczenie, powinien mówić o tym typ wyniku funkcji albo test z atrapą, która zwraca błąd.

## Droga bez `return` to błąd (2027-01-01)

**Stan: zrobione.** Reguła: [design.md](design.md#funkcje).

### Problem

Funkcja `twice(n: Int) -> Int` z samą linią `n * 2` przechodziła `sowa check`, tak samo jak funkcja z `return` tylko w `if`. Program przerywał się dopiero w działaniu albo wypisywał „(brak wartości)”. Sygnatura obiecywała wynik, a właśnie sygnaturę czyta człowiek.

### Decyzja

Jeśli funkcja ma `->`, każda droga przez nią kończy się `return`. To samo dotyczy bloku po `or` i bloku w lambdzie, która ma coś zwrócić: w `map`, `filter`, `sort_by`, `group_by` i `serve` zawsze, a w `transaction` wtedy, gdy gdzieś zwraca wartość. Komunikat wskazuje ostatnią linię takiej drogi i mówi, kiedy program do niej trafia.

`return` bez wartości jest błędem przy każdym typie wyniku. Wcześniej kompilator sprawdzał to tylko dla typów wbudowanych.

### Odrzucone

- **Wynikiem jest ostatnia linia**, jak w Ruście i w Rubym. Byłyby dwa sposoby zwracania wartości, a czytelnik musiałby wiedzieć, która linia jest ostatnia. Zapomniany `return` w `if` i tak by został.
- **Ostrzeżenie zamiast błędu.** Taki program nie ma poprawnego wyniku, więc nie ma czego przepuszczać.
- **Wyjątek dla funkcji, która zwraca tylko błąd** (`-> FileError` i puste `return`, gdy się udało). Sygnatura mówiłaby, że wynikiem jest zawsze błąd. Sukces ma swoją nazwę, np. `FileSaved | FileError`.

## Lambda w miejscu zwykłej wartości to błąd (2027-01-02)

**Stan: zrobione.** Reguła: [design.md](design.md#listy-map-filter-reverse).

### Problem

`sowa check` nie znało typu lambdy, a nieznany typ niczego nie blokuje. `twice(x => x + 1)` przy `fn twice(n: Int)` przechodziło więc przez `check`, a program przerywał się dopiero w tym miejscu. Tak samo `xs.map(3)`. `to_string(f)` nie przerywało programu, tylko dawało tekst `(function)`, a `html"{f}"` wstawiało go na stronę.

### Decyzja

Lambda ma w `sowa check` własny typ, który nie pasuje do żadnego innego. Zgłaszają ją więc te same reguły, które zgłaszają `String` w miejscu `Int`: w argumencie, polu rekordu, `var`, wyniku, działaniu, warunku i pętli. Tam, gdzie pasuje każda wartość (`to_string`, `to_json`, `html`, zapis w bazie), lambda jest osobnym błędem.

Lambda w zmiennej, na liście, w `==` i w `match` działa, więc zostaje dozwolona.

### Odrzucone

- **Lambda tylko wprost w wywołaniu, nigdy w zmiennej.** Reguła byłaby krótsza, ale `f = x => x * 2` i `xs.map(f)` czyta się dobrze i działa.
- **Tekst `(function)` z `to_string`.** Nikt go nie potrzebuje, a na stronie albo w pliku wygląda jak dane.

## Pole wariantu pilnuje swojego typu (2027-01-02)

**Stan: zrobione.** Reguła: [design.md](design.md#warianty).

### Problem

`sowa check` porównywało typy pól tylko w rekordach. `Paid(amount: "a")` przy `Paid(amount: Int)` przechodziło więc przez `check` i `build`, a program przerywał się dopiero w tym miejscu. Tak samo `Paid(amount: parse_int(s))` z nieobsłużonym błędem i `paid with amount: "a"`. Z wariantów składają się wyniki i błędy funkcji, więc pomyłka wychodziła na jaw najczęściej w rzadko używanej gałęzi.

### Decyzja

Wariant ma te same reguły co rekord, w konstruktorze i w `with`. Czytelnik nie musi pamiętać, że jedne pola są sprawdzane, a inne nie.

`with` z polem, którego typ nie ma, jest błędem także na wariancie i na typie z kilkoma wariantami, gdy nie ma go żaden z nich. To ta sama reguła co przy odczycie pola.

### Odrzucone

- **Błąd w `with`, gdy pola nie ma choć jeden wariant.** `if x is Paid` i `return x with amount: 3` jest poprawne, a `sowa check` nie śledzi, co już sprawdziło `is`.

## `with`, gdy zmienna ma kilka wariantów (2027-01-02)

**Stan: zrobione.** Reguła: [design.md](design.md#warianty).

### Problem

Przy `type Payment = Free | Paid(amount: Int)` i `x: Payment` linia `x with amount: "a"` przechodziła przez `sowa check`, choć nie pasuje do żadnego wariantu, więc zawsze przerywała program. Z kolei `x with cost: 2.5` przy polu `cost: Money` przerywało program, choć na jednym wariancie ten sam zapis daje kwotę.

### Decyzja

Wartość musi pasować do tego pola w którymś z wariantów. Gdy nie pasuje w żadnym, `sowa check` zgłasza błąd: `pole Paid.amount ma typ Int, a dostaje String`, a gdy pole ma kilka wariantów: `pole Payment.amount ma typ Int | String, a dostaje Bool`.

Literał bierze typ pola tak jak wszędzie, więc `2.5` staje się kwotą. Wyjątek: gdy pole ma w różnych wariantach różne listy albo słowniki liczb, np. `List<Int>` i `List<Float>`, literał `[1, 2]` zostaje listą `Int`. Zamieniony na `List<Float>` przestałby pasować do pierwszego wariantu.

### Odrzucone

- **Wartość musi pasować w każdym wariancie, który ma to pole.** Przy `First(v: Int) | Second(v: String)` zapis `if x is Second` i `return x with v: "a"` jest poprawny, a `sowa check` nie śledzi, co już sprawdziło `is`.

### Czego to nie obejmuje

- **Wartość dobra dla innego wariantu.** `x with v: "a"` nadal przerywa program, gdy `x` jest akurat `First`. Po `x as Second` i w gałęzi `Second s` liczy się już tylko ten jeden typ.

## Warunek pola w `with` na wariancie (2027-01-02)

**Stan: zrobione.** Reguła: [design.md](design.md#typy-z-warunkami).

### Problem

Przy `type Payment = Free | Paid(amount: Int(value > 0))` linia `paid with amount: -1` przechodziła przez `sowa check` i zawsze przerywała program. Na rekordzie ten sam zapis był błędem, tak samo `Paid(amount: -1)`.

### Decyzja

Wariant ma w `with` te same reguły co rekord. Gdy `x` może być jednym z kilku wariantów, liczy się każdy, który ma zmieniane pola:

| `x with amount: …` | `sowa check` |
|---|---|
| wartość nie pasuje do żadnego z nich | błąd: `Paid ma pole amount: Int(value > 0), a -1 nigdy nie pasuje` |
| nie pasuje do któregoś albo tego nie wiadomo | uwaga: `…, a nie wiadomo, czy n pasuje` |
| pasuje do każdego | nic |

`match`, `as` i `is` zawężają wariant, więc po nich liczy się już tylko ten jeden. Po `if x is Refund` z `return` w środku liczą się pozostałe.

### Odrzucone

- **Błąd, gdy wartość nie pasuje do choć jednego wariantu.** Program działa, dopóki `x` jest innym wariantem. Błąd ma znaczyć, że przerwie się za każdym razem.
- **Nic, gdy wariant nie jest znany.** Uwaga pokazuje miejsce, w którym program może się przerwać, tak samo jak przy argumencie funkcji.

### Czego to nie obejmuje

- **Drugie `with` na tej samej wartości.** Po `y = x with note: "a"` nie wiadomo, którym wariantem jest `y`, więc przy `y with amount: -1` `sowa check` milczy, a program przerywa się jak dotąd.

## Wartość w `html"…"` według miejsca (2027-01-01)

**Stan: zrobione.** Reguły: [compiler/README.md](../compiler/README.md#reguły-których-nie-ma-w-specyfikacji), „Literał `html"..."`”.

[rationale.md](rationale.md) od początku zakładało escapowanie według miejsca, ale kompilator zamieniał wszędzie te same pięć znaków. To chroni treść i atrybut w cudzysłowie. Nie chroni `<a href="{url}">` przed `javascript:…`, `<h1 title={name}>` przed dopisaniem `onclick=…` ani wartości w `<script>`. Teraz zły adres nie trafia na stronę, a pozostałych dwóch miejsc nie przepuszcza `sowa check`.

Odrzucone:

- **Zamiana wartości na tekst w JavaScripcie, jak w `html/template` w Go:** czytelnik musiałby znać drugi zestaw reguł, a kompilator rozumieć JavaScript. Atrybut `data-…` daje to samo bez nowych reguł.
- **Błąd programu przy złym adresie:** jeden wpis obcego klienta wyłączałby całą stronę z listą.
- **Ostrzeżenie zamiast błędu:** program ze znaną dziurą dałoby się zbudować.
- **Osobny typ `Url`:** zwykły adres z bazy wymagałby zamiany w każdym miejscu, a i tak trzeba by wiedzieć, w których atrybutach go użyć.
- **Zakaz wartości w `style="…"`:** kolory i szerokości z danych są częste. Wartość nie wyjdzie z atrybutu, ale może zmienić wygląd elementu.

Czego to nie obejmuje:

- **`<script src="{url}">`** przyjmuje każdy adres `http` i `https`. Nie wolno tam dać adresu od obcego klienta.
- **Atrybuty bibliotek JavaScriptu**, które same są kodem, np. `@click`, `x-on:click` i `v-on:click`. Kompilator zna tylko `on…` i `hx-on…`.
- **Szablony, które przeglądarka czyta inaczej niż zwykłą stronę:** `<!--` i drugi `<script>` w środku `<script>` albo niedomknięty tag w `<textarea>` i `<title>`.

## `_` to nie nazwa (2027-01-02)

**Stan: zrobione.** Reguła: [design.md](design.md#błędy).

### Problem

`_` był zwykłą nazwą, której nie dało się zmienić. Drugie `_ =` w tej samej funkcji dawało więc błąd „`_` jest niezmienne, użyj var”, a ta rada prowadziła donikąd. Tak samo `for _ in` w `for _ in` i `_ => …` w `_ => …`. Jednocześnie `_` dało się odczytać, więc `_ = x` nie mówiło na pewno, że wartość nie jest potrzebna.

### Decyzja

`_` znaczy „tej wartości nie używam” i nie jest nazwą. Może stać dowolnie wiele razy w `_ = …`, `for _ in`, `_ => …` i we wzorcu `match`, a każde jest osobne. Odczytanie `_` i `var _` to błędy kompilacji.

Błąd, który celowo się pomija, nadal dostaje nazwę, np. `_sent = mailer.send(…)`: [Błąd, który nie ma znaczenia](#błąd-który-nie-ma-znaczenia).

Uprawnienie nadal nie może stać po `_ =`. [Odrzuciliśmy to](rationale.md#uprawnienie-bez-drugiej-nazwy-2026-12-30), bo `_` dało się odczytać. Ten powód zniknął, ale reguła „uprawnienie ma tylko nazwę z parametru” jest prostsza bez wyjątków.

### Odrzucone

- **Zakaz `_ =`.** `_` działa już w `for`, lambdzie i `match`, więc zakaz tylko tutaj byłby kolejnym wyjątkiem do zapamiętania.
- **Tylko jaśniejszy komunikat przy drugim `_ =`.** Autor musiałby wymyślić drugą nazwę dla wartości, której nie chce.
- **Odczyt ostatniego `_`.** To byłaby zwykła zmienna bez `var`, którą zmienia każda kolejna linia.
- **Ta sama reguła dla nazw od `_`, np. `_sent`.** To zwykłe nazwy: można je odczytać i nie mogą się powtórzyć. Dzięki temu wyjątek jest jeden.

## Czy zmiana w kompilatorze nie spowalnia programów (2027-01-01)

**Stan: zrobione.** Jak tego używać: [performance.md](performance.md#czy-zmiana-w-kompilatorze-nie-spowalnia-programów).

### Problem

Testy pilnują, żeby programy dawały te same wyniki, ale nie żeby działały równie szybko. Zmiana w runtime albo w generatorze kodu mogła po cichu zwolnić każdy program.

### Decyzja

CI buduje te same programy kompilatorem z `main` i z PR, a potem porównuje liczbę instrukcji procesora. Ponad 3% więcej blokuje PR. Administrator może go mimo to scalić, gdy zmiana jest warta tej ceny.

Program porównujący wyniki i program, który pisze komentarz w PR, są w Sowie. W powłoce jest tylko to, czego Sowa nie umie: budowanie kompilatorów i uruchamianie programów pod licznikiem instrukcji.

### Odrzucone

- **Pomiar czasu.** Na tym samym kompilatorze wahał się o 3–19%, więc limit 3% dawałby fałszywe alarmy, a większy przepuszczałby prawdziwe spowolnienia.
- **Zapisane w repozytorium wyniki wzorcowe.** Liczba instrukcji zależy od wersji rustc i od komputera. Plik trzeba by poprawiać po każdej aktualizacji, a wtedy łatwo zatwierdzić razem z nią spowolnienie.
- **Mediana z kilku uruchomień.** Słowniki układają klucze losowo i czasem dokładają instrukcji, ale nigdy nie ujmują. Najmniejszy wynik jest prawie stały, a mediana różniła się o 2% bez żadnej zmiany w kodzie.
- **Małe programy.** Mierzą głównie start programu i różnią się o 12% bez powodu.
- **Programy w wersji z PR.** Kompilator w Sowie rośnie przy prawie każdej zmianie, więc `sowa check` na nim zwalniałby zawsze.
- **Etykieta w PR, która wyłącza blokadę.** Administrator i tak może scalić PR, więc byłby to drugi sposób na to samo.

### Otwarte pytania

- **Uprawnienie do uruchamiania innych programów.** Bez niego narzędzia dla programistów potrzebują powłoki, tak jak tutaj. Z nim trzeba by rozstrzygnąć, jak ograniczyć, co program może uruchomić, bo uruchomiony program nie podlega uprawnieniom Sowy.

## Klucz, którego nikt nie odgadnie: `random.token()` (2027-01-01)

**Stan: zrobione.** Opis: [Losowanie](design.md#losowanie).

Sesja, link do zmiany hasła i klucz API potrzebują tekstu, którego nie da się odgadnąć. `random.int` się do tego nie nadaje: to szybki generator, a z kilku jego wyników można obliczyć następne. W kodzie klucz złożony z `random.int` wygląda poprawnie, więc człowiek nie zauważyłby błędu.

- **32 znaki, 160 bitów.** To więcej, niż potrzeba, a klucz nadaje się do adresu, ciasteczka i nazwy pliku. Małe litery i cyfry bez `0` i `1` da się też przepisać z kartki.
- **Ziarno z `[resources]` nie działa na klucz.** Kto ustawi `seed`, żeby powtarzać przebieg gry albo symulacji, nie osłabi przy tym logowania. Także `sowa run --fake` daje prawdziwe klucze.
- **W testach klucz bierze się z ziarna**, bo zwykły `example` musi za każdym razem dać to samo.

Odrzucone:

- **Osobne uprawnienie, np. `Secrets`:** kolejny typ do poznania, a pozwala na to samo co `Random`.
- **Długość w parametrze, `random.token(16)`:** zła liczba osłabiłaby klucz, a żadna inna nie jest potrzebna.
- **`random.bytes(n)`:** program i tak musiałby zamienić bajty na tekst.
- **Bezpieczne także `int` i `choice`:** byłoby prościej, bo zniknęłaby zasada „do kluczy tylko `token`”. Programy, które dużo losują, byłyby jednak wolniejsze; nie zmierzyliśmy, o ile. Do sprawdzenia, gdy ktoś będzie potrzebował np. krótkiego kodu z SMS-a.

## Hasła: `password_hash` i `password_matches` (2027-01-01)

**Stan: zrobione.** Opis: [Hasła](design.md#hasła).

### Problem

Do logowania brakowało jednej rzeczy: skrótu hasła, który liczy się celowo długo. Zwykły skrót, np. SHA-256, da się sprawdzać miliardami na sekundę, więc z wykradzionej bazy szybko wychodzą słabsze hasła.

Plan był taki, że zrobi to biblioteka. Okazało się, że nie może:

- **W Sowie jest za wolno.** PBKDF2 z 600 tys. powtórzeń, czyli tyle, ile zaleca OWASP, trwa:

  | | Czas |
  |---|---|
  | OpenSSL | 0,06 s |
  | Sowa, `sowa build` | 0,5 s |
  | Sowa, `--native` | 1 s |
  | Sowa, `sowa run` i `sowa test` | ok. 20 s (z pomiaru na 60 tys.) |

  Każdy test logowania trwałby więc po 20 s, a kto obniżyłby liczbę powtórzeń, osłabiłby hasła. W gotowym programie każde logowanie zatrzymywałoby na 0,5 s cały serwer, bo biblioteka nie ma jak liczyć w osobnym wątku.
- **Biblioteka w Ruście nie może być z gita**, a biblioteka z gita może używać [tylko innych z gita](libraries.md#biblioteka-która-używa-innej). `soweb` jest z gita, więc nie mógłby mieć logowania. Kodu w Ruście kompilator też nie sprawdza.

### Decyzja

Dwie zwykłe funkcje w języku. Liczy je runtime, więc `sowa run` i `sowa test` są tak samo szybkie jak gotowy program. To wyjątek: reszta logowania, czyli konta i sesje, należy do biblioteki. Kiedy taki wyjątek jest dobry, mówi [reguła](#http-w-kompilatorze-czy-w-bibliotece-2027-01-01).

- **Algorytm `scrypt`, 16 MB i ok. 0,09 s na skrót.** To jeden z zestawów z listy OWASP (`N=2^14, r=8, p=5`). Pamięć jest ważna: karta graficzna liczy tysiące prostych skrótów naraz, ale nie ma na każdy po 16 MB.
- **Sól jest parametrem, a nie uprawnieniem.** `password_hash(password, random.token())` mówi, skąd bierze się losowość. Funkcja zależy tylko od parametrów, więc działa w `example` i w bibliotece, a biblioteka nie dostaje `Random`. Kompilator nie sprawdza, czy to świeży klucz, ale tekst o innym wyglądzie, np. `"sól"` albo login, kończy się błędem programu.
- **Ustawienia stoją w skrócie.** Gdy za kilka lat je podniesiemy, stare skróty dalej będą działać.
- **Zły skrót nie jest błędem.** Brak konta, pusty tekst i zepsuty zapis dają `false` po tym samym czasie. Osobny wynik kusiłby, żeby odpowiedzieć „nie ma takiego konta”. Skrót z za dużymi ustawieniami (ponad 128 MB i ok. 0,4 s) też nie pasuje, żeby jeden wiersz w bazie nie zatrzymał serwera.
- **W serwerze liczą osobne wątki systemu, najwyżej 4.** Reszta czeka w kolejce, więc fala logowań zajmie na skróty najwyżej 64 MB i nie wstrzyma innych zapytań.
- **W transakcji skrót liczy się na miejscu i nie jest błędem kompilacji**, inaczej niż `Http`. Trwa krótko i zawsze się kończy, a obcy serwer może milczeć 10 s.

### Odrzucone

| Wariant | Dlaczego nie |
|---|---|
| skrót liczy PostgreSQL (rozszerzenie `pgcrypto`, 0,05–0,2 s) | nie wymaga zmian w języku i nie zatrzymuje serwera, ale hasło idzie do bazy jawnym tekstem i może trafić do jej logów, `bcrypt` bierze tylko pierwsze 72 bajty hasła, program z wbudowanym `Db` zostaje bez logowania, a test z atrapą bazy nie sprawdzi, czy hasło pasuje |
| w języku samo `sha256`, a reszta w bibliotece | same skróty dla 600 tys. powtórzeń to w Ruście 0,5 s, a serwer przez ten czas stoi |
| metoda `random.password_hash(password)` | bez drugiego argumentu, ale biblioteka nie dostaje `Random`, więc `soweb` nie mógłby jej użyć |
| PBKDF2 | prostszy, ale nie potrzebuje pamięci, więc karta graficzna łamie go dużo szybciej |
| Argon2id | pierwszy na liście OWASP, ale to więcej kodu do napisania i sprawdzenia, bo runtime nie ma bibliotek z zewnątrz; `scrypt` OWASP też zaleca |
| gotowa biblioteka systemu, np. OpenSSL | nie ma jej na każdym komputerze ani w przeglądarce |
| słabsze ustawienia w testach | test sprawdzałby inne skróty niż te w bazie, a 0,1 s da się znieść |
| ustawienia w parametrze | zła liczba osłabiłaby hasła, a człowiek nie ma jak jej ocenić |

### Otwarte pytania

- **Podnoszenie ustawień.** Program nie wie, że skrót jest stary i przy udanym logowaniu warto policzyć go od nowa. Dodać funkcję, gdy ustawienia pierwszy raz się zmienią?
- **Hasło w opisie błędu programu.** Opis na stderr pokazuje parametry funkcji i treść żądania, więc przy błędzie w logowaniu może pokazać hasło. Ukrywać parametry i pola o nazwie `password`?

## Liczenie w serwerze na innych rdzeniach (2027-01-01)

**Stan: zrobione.** `threads.map` w programie z `Server` liczy na innych rdzeniach, a serwer obsługuje w tym czasie inne zapytania ([design.md](design.md#wątki)). Składnia się nie zmieniła.

Pytanie brzmiało: czy jeden wątek nie jest problemem? Przy zwykłych zapytaniach nie, bo jedno zajmuje kilka mikrosekund, a czekanie na sieć i bazę go nie blokuje. Problemem było tylko długie liczenie: raport liczony 1 s zatrzymywał wszystkich na 1 s.

40 elementów `fib(37)` i `fib(38)` w jednym zapytaniu, M3 Ultra (28 rdzeni):

| | Po kolei | Na innych rdzeniach |
|---|---|---|
| całe zapytanie | 7,3 s | 0,87 s |
| zwykłe zapytanie w tym czasie | czeka do końca, więc do 7,3 s | mediana 0,25 ms, 99% poniżej 2,5 ms |

### Jak to działa

- **Zapytanie czeka jak na sieć.** Oddaje wątek serwera, a wraca, gdy ostatni element jest gotowy. Zasady dla bazy są więc te same: danych, które zapytanie przeczytało i zapisze, nie zmieni w tym czasie nikt inny.
- **Dane są wspólne, bez kopiowania.** Wartości w Sowie się nie zmieniają, więc wątki mogą je czytać razem z serwerem. Uważać trzeba tylko na liczniki odwołań. Wątek zapisuje zmiany u siebie i oddaje je na końcu, a wątek serwera zmienia liczniki instrukcjami atomowymi, ale tylko wtedy, gdy trwa jakieś zlecenie.
- **Inne serwery nic nie płacą.** Osobny rodzaj runtime dostaje tylko serwer, który liczy w `threads.map`.
- **Błąd i limit czasu kończą jedno zapytanie.** Element z błędem liczy jeszcze raz wątek serwera, bo tylko on umie złożyć komunikat.

### Odrzucone

- **Kopia danych dla każdego wątku, jak w Erlangu:** kopiowanie dużej listy trwa czasem dłużej niż samo liczenie i podwaja pamięć.
- **Osobny proces (`fork`):** wynik trzeba by przesyłać między procesami, a `fork` w programie z wątkami i otwartą bazą jest niebezpieczny.
- **Automatyczne przenoszenie długich zapytań:** między odczytem a zapisem mogłoby wejść inne zapytanie w miejscu, którego w kodzie nie widać. `threads.map` to miejsce pokazuje.
- **Nowe słowo, np. `background`:** `threads.map` robi to samo i jest już znane.
- **Jeden rodzaj runtime dla wszystkich serwerów:** zwolniłby też te, które niczego długo nie liczą.
- **Sprawdzanie czasu w pętlach `for`:** zwolniłoby każdą pętlę. Gdy jeden element z samymi pętlami `for` trwa ponad dwa razy dłużej niż limit, program kończy się z kodem 124.

## Kilka procesów serwera (2027-01-02)

**Stan: zrobione.** Reguła: [design.md](design.md#kilka-procesów-serwera).

### Problem

Serwer w Sowie ma jeden wątek, więc na komputerze z 16 rdzeniami używał jednego. Program, który odpowiada pustą stroną, dawał 120 tys. odpowiedzi na sekundę, a Elysia na Bunie, która ma proces na każdym rdzeniu, 720 tys.

### Decyzja

`processes = 8` przy serwerze w `sowa.toml`. Program z `sowa build` dzieli się na samym początku, przed pierwszym wątkiem i otwarciem czegokolwiek. Proces nadrzędny tylko pilnuje pozostałych. Tyle odpowiedzi na `GET /` na sekundę daje ten sam program (Linux w Dockerze na Apple M3 Ultra, 16 rdzeni razem z klientem, środek z czterech pomiarów, które różnią się od niego zwykle o 10–20%):

| | 64 połączenia | 512 połączeń |
|---|---|---|
| jeden proces | 120 tys. | 120 tys. |
| `processes = 4` | 530 tys. | 750 tys. |
| `processes = 8` | 740 tys. | 1040 tys. |
| `processes = 12` | 830 tys. | 1060 tys. |
| `processes = 16` | 800 tys. | 970 tys. |
| Elysia na Bunie, proces na każdym rdzeniu | 720 tys. | 970 tys. |

Powyżej 8 procesów zysk jest mały, bo na tych samych 16 rdzeniach działa też klient. Wiersze z `processes` mają `log = false`, ale log wysłany do `/dev/null` nie zmienia wyniku.

- **Włącza się to wpisem w `sowa.toml`**, więc człowiek widzi to i zatwierdza. Bez wpisu nic się nie zmienia: zapytania idą po jednym.
- **Z `Db` i z plikami to błąd.** Kod w Sowie jest pisany tak, jakby między `get` a `save` nic nie mogło wejść. Przy kilku procesach nie byłoby to prawdą, a w kodzie nic by tego nie pokazało. Baza za `Tcp` pilnuje danych sama i program od początku musi się z tym liczyć.
- **Pierwszy proces dochodzi do `web.serve` sam.** Dzięki temu tabele tworzy jeden proces, a zajęty port to jeden komunikat, a nie osiem.
- **Pracę w tle ma tylko pierwszy proces.** Kto dopisze `processes` do działającego programu, nie zacznie wysyłać każdej faktury osiem razy.
- **O zatrzymaniu mówi procesom tylko nadrzędny.** Ctrl+C i systemd dają sygnał wszystkim naraz. Proces, który słuchałby też ich, dostałby dwa i przerwał to, co zaczął.

### Odrzucone

- **Tyle procesów, ile rdzeni, bez wpisu:** program, który działał poprawnie, po aktualizacji Sowy mógłby zacząć gubić zapisy.
- **`processes = "auto"`:** ten sam program miałby na każdym komputerze inne zużycie pamięci i inną liczbę połączeń z bazą. Liczbę widać w `sowa review`.
- **Podział dopiero w `web.serve`:** `main` wykonałoby się raz, ale wszystkie procesy miałyby wspólne połączenie z bazą i mieszałyby w nim odpowiedzi. Na macOS program padałby też przy pierwszym zapytaniu HTTPS, bo biblioteki systemu nie działają po podziale programu, który ma już wątki. Z tego samego powodu `sowa run`, także z `--native`, ma jeden proces: wykonuje program w kompilatorze.
- **Osobne gniazdo w każdym procesie (`SO_REUSEPORT`):** na Linuksie przy 64 połączeniach o ok. 15% szybciej, a przy 512 o ok. 4%, ale system dzieli połączenia bez patrzenia, kto jest zajęty, więc zapytanie mogłoby czekać na długie liczenie, choć inne procesy nic nie robią. Na macOS nie dzieli ich wcale.
- **Ponowne uruchamianie procesu, który się skończył:** ukrywałoby błąd. Robi to system (systemd, Docker), jak przy jednym procesie.

## Kto może zatwierdzać (2027-01-01)

**Stan: zrobione.** Opis: [Kto jest na liście](approval.md#kto-jest-na-liście).

`sowa check --ci` czytał CODEOWNERS i `[review] approvers` z wersji, którą sprawdzał. Agent mógł więc dopisać siebie i sam zatwierdzić resztę zmian, a usunięcie `sign = true` wyłączało sprawdzanie. Teraz decyduje lista sprzed zmiany.

Odrzucone:

- **Lista tylko poza repozytorium:** najmocniejsza, ale każdy projekt musiałby ją ustawić w CI, a z repozytorium nie byłoby widać, kto zatwierdza. Została jako `SOWA_APPROVERS`.
- **Lista z najnowszego commitu na `main`:** przy pracy bez PR agent sam wypycha na `main`.
- **Zmiana listy wymaga podpisu wszystkich z poprzedniej:** jedna niedostępna osoba blokuje projekt.
- **Sprawdzanie, czy gotowy program w `.sowa/` pasuje do kodu:** skrót zapisany obok programu można podmienić razem z nim. Zakaz trzymania `.sowa/` w gicie jest prostszy, a w CI katalog i tak powstaje od nowa.
- **Porównywanie treści, na którą wskazuje dowiązanie:** kompilator musiałby śledzić pliki poza projektem i poza repozytorium. Zwykły plik niczego nie komplikuje.
- **Te same błędy w zwykłym `sowa check`:** na komputerze autora dowiązanie nikomu nie szkodzi. Liczy się dopiero tam, gdzie od wyniku zależy zgoda na scalenie.

## Nagłówki i ciasteczka (2027-01-01)

**Stan: zrobione.** Opis dla piszącego program: [Nagłówki i ciasteczka](design.md#nagłówki-i-ciasteczka) i [Żądania z obcej strony](design.md#żądania-z-obcej-strony).

Bez nagłówków i ciasteczek nie było logowania ani sesji. Obca strona mogła też wysłać formularz w imieniu osoby, która ma otwartą aplikację. Serwer MCP musi z kolei sprawdzać `Origin` i kilka innych nagłówków oraz odpowiadać 405 na `GET`.

### Decyzje

- **Nazwy stoją w typie.** `headers` i `cookies` to rekordy, więc z `src/` widać, co program czyta i co zapisuje w przeglądarce. Literówka w kodzie to błąd kompilacji.
- **Każde pole to `String | NoField`.** Zapytanie może przyjść bez nagłówka, więc program musi napisać, co wtedy robi.
- **Odpowiedź podaje stan, a nie polecenia.** `cookies: req.cookies with session: key` mówi, co przeglądarka ma mieć po odpowiedzi. Ustawianie, zmiana i usuwanie to jeden zapis, a w teście ciasteczka z odpowiedzi pasują wprost do następnego zapytania.
- **Bezpieczne ustawienia ciasteczka są na stałe.** `HttpOnly`, `SameSite=Lax` i `Secure` to w innych językach trzy osobne ustawienia, o których trzeba pamiętać przy każdym ciasteczku.
- **Ochrona przed obcą stroną jest w serwerze, a nie w programie.** Wszystkie dzisiejsze przeglądarki mówią w `Sec-Fetch-Site`, skąd przyszło zapytanie. Starszym zostaje porównanie `Origin` z `Host`. Tę samą regułę ma `CrossOriginProtection` w Go 1.25. Ukryte pole z kodem w każdym formularzu nie jest więc potrzebne.
- **`Secure` znika tylko na własnym komputerze**, gdy `Origin` to `http://localhost`, `http://127.0.0.1` albo `http://[::1]`. Safari nie zapisuje tam ciasteczek `Secure`, więc logowanie w trakcie pisania programu by nie działało.
- **`MethodNotAllowed` ma pole `allow`.** W 2026 odrzuciliśmy tę odpowiedź, bo lista metod powtarza tabelę adresów z `match`. Zmieniliśmy zdanie: MCP każe odpowiedzieć 405 na `GET`, a HTTP wymaga wtedy nagłówka `Allow`. Kto nie potrzebuje 405, dalej odpowiada `NotFound`.

### Odrzucone

- **Dowolne nagłówki w odpowiedzi:** `Content-Type: text/html` przy tekście od użytkownika zrobiłby z niego stronę ze skryptem. Agent mógłby też otworzyć API obcym stronom w nieczytanym `impl/`.
- **`headers: Map<String, String>`:** z typu nie widać, co program czyta, a literówka w nazwie daje po cichu brak nagłówka.
- **`List<Cookie>` z nazwą, wartością i ustawieniami:** nazwy w tekście, osobny sposób na usuwanie i ustawienia, które można pomylić.
- **Ustawienia ciasteczek w `sowa.toml`:** nie znaleźliśmy programu, który potrzebuje słabszych. Przy `SameSite=None` ciasteczko szłoby z każdym zapytaniem obcej strony.
- **Ciasteczko ważne do zamknięcia przeglądarki:** telefony i przeglądarki, które przywracają karty, i tak go nie usuwają. Koniec sesji musi pilnować program.
- **Podpisane ciasteczka z danymi użytkownika:** takiej sesji nie da się zakończyć przed czasem. Klucz w ciasteczku i reszta w bazie to jeden sposób, który działa zawsze.
- **Ukryty błąd zamiast 403:** serwer podaje w treści, co ustawić w `sowa.toml`. Inaczej programista długo szukałby, czemu powrót z płatności nie działa.

### Ograniczenia

- **Nazwy ciasteczek z `-` i `__Host-` są niedostępne**, bo pole rekordu ich nie zapisze. `__Host-` chroni przed ciasteczkiem ustawionym przez inną poddomenę.
- **Ciasteczek nie wyśle obca strona nawet z `cors`.** Serwer nie podaje `Access-Control-Allow-Credentials`, więc aplikacja pod innym adresem musi używać `Authorization`.
- **Safari na własnym komputerze** nie zapisze ciasteczka z odpowiedzi na `GET`, bo przy `GET` przeglądarka nie podaje `Origin`.
- **Strona, która udaje, że jej adres to Twój komputer** (DNS rebinding), ma zgodne `Origin` i `Host`. Serwer nie zna swojego publicznego adresu, więc program dostępny tylko lokalnie musi sam porównać `Origin` z listą.

## `put`, `patch`, `delete` i nagłówki w `Http` (2027-01-01)

**Stan: zrobione.** Opis dla piszącego program: [Zapytania do serwera](design.md#zapytania-do-serwera-http).

`Http` umiał tylko `get` i `post`, a jedynym własnym nagłówkiem był stały token z `token_env`. To za mało na większość cudzych API. KSeF po zalogowaniu wydaje token ważny kilkanaście minut, więc nie może on stać w zmiennej środowiska. Inne API chcą klucza w `X-Api-Key`, numeru w `Idempotency-Key` albo zmiany przez `PATCH`.

### Decyzje

- **Nagłówki to rekord, tak jak w serwerze.** Człowiek widzi w typie, co program wysyła, a literówka w kodzie to błąd kompilacji. Reguła nazw jest ta sama: `x_api_key` to `X-Api-Key`.
- **`headers` ma zawsze nazwę.** Przy `ksef.post("/x", a, b)` nie widać, co jest treścią, a co nagłówkami.
- **Opis błędu nie pokazuje wartości typów podanych w `headers:`.** Pokazuje wartości parametrów, a w nagłówkach bywają hasła. Kompilator zna te typy przed startem programu, także z bibliotek, więc hasło jest ukryte, zanim wyjdzie pierwsze zapytanie.
- **Nagłówek z kodu zastępuje domyślny.** Dwa nagłówki `Authorization` albo `Content-Type` serwery czytają różnie.
- **Nagłówki połączenia to błąd kompilacji.** Własny `host` mógłby zmienić serwer, a `content_length` koniec zapytania.
- **Koniec linii w wartości daje `HttpError`, zanim cokolwiek wyjdzie.** Sprawdzenie jest przed atrapą, tak jak przy ścieżce, więc błąd widać już w testach.
- **`delete` nie ma treści.** Standard nie mówi, co ona znaczy, a część serwerów odrzuca takie zapytanie.
- **Argumenty `Http` sprawdza teraz `sowa check`.** Brak argumentu, zły typ i nieznana nazwa kończyły się dotąd błędem w działaniu, a argument ponad liczbę był po cichu pomijany.
- **`put`, `patch` i `delete` wychodzą po nowym połączeniu, tak jak `post`.** Na połączeniu, które serwer właśnie zamknął, libcurl wysyła zapytanie drugi raz.

### Odrzucone

- **`headers: Map<String, String>`:** literówka w nazwie daje po cichu zapytanie bez nagłówka, a z typu nie widać, co program wysyła.
- **Nazwa typu dowolna, a ukrywanie wartości od pierwszego zapytania:** błąd przed tym zapytaniem pokazałby hasło.
- **Nazwa typu z końcówką `Headers`** (tak było do 2027-01-02): człowiek musiał znać regułę, a opis ukrywał też zwykły rekord, np. `PageHeaders` z tytułem strony w programie bez sieci.
- **Typ `Secret` na hasła i tokeny** ([#157](https://github.com/sowalang/sowa/pull/157)): ukryłby też `token: String`, ale to nowe pojęcie, a parametry w opisie błędu pokazuje tylko `sowa run`. Wróć do niego, gdy prawdziwy program będzie przekazywał token między funkcjami.
- **Ostrzeżenie przy `token_env` razem z polem `authorization`:** to zwykły przypadek. Stały token służy do logowania, a wydany po nim do reszty zapytań.
- **Nagłówki w `sowa.toml`:** token z logowania powstaje dopiero w działaniu.

### Ograniczenia

- **Nagłówek z `_` w nazwie jest niedostępny**, bo `_` w polu znaczy `-`.
- **Hasło w zwykłym parametrze widać w opisie błędu**, np. `token: String`, z którego funkcja dopiero tworzy nagłówek.

### Otwarte pytania

- **Atrapa nie widzi nagłówków**, więc test całego programu nie wykryje zapytania bez tokenu. Możliwe rozwiązanie: program podaje własny typ zapytania z polem `headers`, tak jak `Request` w serwerze.
- **Nagłówki odpowiedzi** nie są dostępne, np. `Location`, `ETag` i `Retry-After`.

## HTTP w kompilatorze czy w bibliotece (2027-01-01)

**Stan: ustalone.** Serwer i klient HTTP zostają w kompilatorze. Logowanie, sesje, role, MCP i webhooki to biblioteki, np. [soweb](https://github.com/sowalang/soweb).

Serwer HTTP to kod w Ruście, a każdy nowy kod odpowiedzi wymaga zmiany w dwóch kompilatorach i nowej wersji Sowy. [PostgreSQL](rationale.md#postgresql-i-tcp-2027-01-01) poszedł odwrotną drogą: w kompilatorze jest samo `Tcp`, a cały protokół w bibliotece. Baz jest jednak wiele, a HTTP jedno i rzadko się zmienia.

### Reguła

Do kompilatora trafia tylko to, co spełnia choć jeden warunek:

- **Wymaga uprawnienia.** `Server` z adresem w `sowa.toml` mówi człowiekowi, że program słucha w sieci. Biblioteka nie ma własnych uprawnień.
- **Musi chronić każdy program.** Ustawień ciasteczek i odpowiedzi 403 dla obcej strony nie da się wyłączyć w nieczytanym `impl/`.
- **Musi znać typy aplikacji.** `sowa check` zna pola `Request` i warianty `Response`, więc zła nazwa odpowiedzi to błąd kompilacji.
- **Wolniejsza wersja w Sowie byłaby mniej bezpieczna**, a do tego potrzebuje tego wiele programów i jest na to jeden ustalony sposób. Tak jest ze [skrótem hasła](#hasła-password_hash-i-password_matches-2027-01-01): kto wykradł bazę, zgaduje hasła szybkim programem, więc wolny skrót po naszej stronie oznacza słabszą ochronę przy tym samym czekaniu. Samo długie liczenie już nie wystarcza, bo przenosi je na inne rdzenie [`threads.map`](#liczenie-w-serwerze-na-innych-rdzeniach-2027-01-01). Obrazki i PDF-y pisze się więc w Sowie, a gdy to za wolne, jako [biblioteki w Ruście](libraries.md#kod-w-ruście), które na razie nie mogą być z gita i liczą na miejscu. Jedyny wyjątek to [`sha256`](#skrót-danych-sha256-2027-01-02).

### Odrzucone

- **Serwer HTTP jako biblioteka:** Sowa nie ma uprawnienia do przyjmowania połączeń, a biblioteka nie może dostać funkcji ani typu z aplikacji. Musiałaby mieć własny `Request` ze słownikiem nagłówków, a pętlę z połączeniami pisałby każdy program zamiast jednej linii `web.serve(…)`.
- **Serwer HTTP jako biblioteka w Ruście:** kompilator nie sprawdza jej kodu, a z `sowa.toml` nie byłoby widać, że program słucha w sieci.
- **Klient HTTP jako biblioteka nad `Tcp`:** da się go napisać już dziś, ale trzeba by od nowa napisać to, co umie systemowy `libcurl`. Obecny klient to ok. 160 linii.

### Kiedy do tego wrócić

Dziś biblioteka nie może dostać od aplikacji funkcji `handle`, więc nie da się w niej napisać `web.serve(req => handle(req, db))`. Wracamy do tematu, gdy stanie się jedno z dwojga:

- **W Sowie będzie można podać funkcję jako parametr i pisać [typy ogólne](#typy-ogólne-2027-01-01).** Biblioteka przyjmie wtedy `handle` razem z typami aplikacji.
- **Będzie potrzebny drugi protokół, w którym program przyjmuje połączenia**, np. własny serwer poczty. Trzeba wtedy i tak dodać uprawnienie do ich przyjmowania.

Linia `web.serve(…)` w programach może przy tym zostać taka sama.

## Pliki w odpowiedzi serwera (2027-01-01)

**Stan: zrobione.** Opis dla piszącego program: [Plik w odpowiedzi](design.md#plik-w-odpowiedzi).

Biblioteka `pdf` robi fakturę jako `Bytes`, ale program nie mógł jej oddać w przeglądarce. Serwer wysyłał tylko `Html`, tekst i JSON.

### Decyzje

- **Plik to bajty z nazwą:** `File(name: String, content: Bytes)`. Typ jest wbudowany, więc ten sam plik przyjmie serwer i biblioteka, np. poczta.
- **Rodzaj pliku wynika z końcówki nazwy.** Nazwa i tak jest potrzebna, bo pod nią plik zapisze się na dysku. Osobne pole z rodzajem mogłoby jej przeczyć.
- **Przeglądarka otwiera tylko rodzaje z krótkiej listy, w których nie ma skryptu działającego w imieniu programu.** `html`, `svg` i nieznane końcówki zapisują się na dysku, a `nosniff` nie pozwala przeglądarce zgadywać. Plik od jednego użytkownika nie przejmie więc konta drugiego.
- **Nazwę czyści runtime, a nie program.** Koniec wiersza w nazwie dodałby nagłówek, a znak odwracający kierunek pisma pokazałby `exe` jako `pdf`.

### Co jeszcze się zmieniło

- **Własny typ nie może się nazywać `File`**, tak samo jak `HttpResponse`.
- **`sowa check` sprawdza pola wbudowanych rekordów.** Wcześniej `HttpResponse(status: "200", body: 7)` przechodziło.

### Odrzucone

| Wariant | Dlaczego nie |
|---|---|
| same `Bytes` w `body` | nie wiadomo, co to za plik, a zgadywanie z pierwszych bajtów może zrobić z obrazka stronę |
| pole `content_type` | agent mógłby wpisać `text/html` przy pliku od użytkownika |
| osobna odpowiedź `Download(...)` | lista odpowiedzi to kody HTTP, a plik może iść też z `Created` |
| pole „otwórz czy zapisz” w `File` | pomyłka otwierałaby groźny plik |

### Otwarte pytania

- **Zapis zamiast otwarcia.** Program nie może kazać przeglądarce zapisać PDF-a. Może to zrobić strona: `<a href="/faktura.pdf" download>`.
- **Duże pliki.** Plik powstaje w całości w pamięci. Wysyłanie w kawałkach i wznawianie pobierania (`Range`) wymaga osobnego projektu.
- **Plik od użytkownika.** Serwer nie przyjmuje jeszcze plików z formularza.

## Poczta w bibliotece (2027-01-01)

**Stan: zrobione.** E-maile wysyła biblioteka [`mailer`](https://github.com/sowalang/mailer) nad `Tcp`, a uprawnienia `Mailer` już nie ma. Przykład: [examples/invoices](../examples/invoices/).

Według [reguły](#reguła) poczta nie musi być w kompilatorze:

- **Uprawnieniem może być `Tcp`.** Serwer, login i to, że używa go tylko `mailer`, stoją w `sowa.toml`. Adres nadawcy też, w `url` zasobu.
- **Typów aplikacji nie musi znać.** Wiadomość wygląda tak samo w każdym programie.
- **Szybkość nie ma znaczenia.** Program czeka na serwer poczty dłużej, niż składa wiadomość.

Załączniki, kopie i adres do odpowiedzi nie wymagają wtedy zmian w dwóch kompilatorach ani nowej wersji Sowy.

To zmiana, która psuje programy z `Mailer`. Kompilator mówi w błędzie, skąd wziąć bibliotekę.

### Odrzucone

- **`mail.send(…, attachments: […])` w kompilatorze:** działało, ale po nim przyszłyby kopie, adres do odpowiedzi i kilku odbiorców, każde w dwóch kompilatorach.
- **Zostawienie obu sposobów:** czytający musiałby znać oba i wiedzieć, czym się różnią.

## Typy ogólne (2027-01-01)

**Stan: na razie ich nie dodajemy.** Typy ogólne (generyki) pozwalają napisać jedną funkcję dla wielu typów, np. `last`, która zwraca ostatni element listy faktur, klientów albo liczb. W Sowie mają to tylko rzeczy wbudowane: `List<Invoice>`, `Map<String, Int>`, `.map(…)`. Własnej takiej funkcji ani typu napisać się nie da.

Dlaczego czekamy:

- **Nie mamy programu, który by ich potrzebował.** [Kompilator w Sowie](../compiler-sowa/docs/compiler.md) powstał bez nich, a `soweb` zwraca wynik, który aplikacja rozpoznaje przez `match`.
- **`<T>` to nowe pojęcie** dla każdego, kto czyta kod, a raz dodanej składni trudno się pozbyć.

### Czy to ważne, gdy kod pisze agent

Mniej niż dawniej. Głównym powodem było pisanie tego samego wiele razy, a agentowi to nie przeszkadza. Zostają trzy inne:

- **Człowiek czyta każdą kopię**, która trafi do `src/`.
- **Błąd trzeba poprawić we wszystkich kopiach**, a agent może którąś pominąć.
- **Biblioteka nie zna typów aplikacji**, więc agent pisze w każdej aplikacji od nowa to, co mogłoby być raz napisane i sprawdzone.

### Szybkość

Typy ogólne nie muszą spowalniać programów. Zależy to od tego, co zrobi z nimi kompilator:

| Sposób | Program | Koszt |
|---|---|---|
| **osobna kopia kodu dla każdego typu**, jak w Ruście | tak szybki, jak z funkcjami napisanymi ręcznie | dłuższa kompilacja i większy plik |
| jeden wspólny kod dla wielu typów, częściowo tak robi Go | może być wolniejszy, bo typ poznaje dopiero w trakcie działania | krótsza kompilacja i mniejszy plik |

Gotowy program dostałby osobne kopie, a wspólny kod najwyżej `sowa run` i `sowa test`. Tak samo zakłada [rationale.md](rationale.md) w części „Dlaczego kompilacja może być szybsza niż w Ruście”. Program, który typów ogólnych nie używa, nie płaci nic.

### Kiedy do tego wrócić

- Dwie albo trzy biblioteki mają tę samą funkcję skopiowaną dla różnych typów.
- Do języka trafia kolejna funkcja tylko dlatego, że nie da się jej napisać w bibliotece.

Zaczęlibyśmy od samych bibliotek: `<T>` pisze autor biblioteki, a w aplikacji widać zwykłe `last(invoices)`.

## Aplikacje webowe: czego brakuje w języku (2027-01-01)

Framework webowy [soweb](https://github.com/sowalang/soweb) ma własne repozytorium, a jego kierunek i odrzucone warianty opisuje [docs/design.md](https://github.com/sowalang/soweb/blob/main/docs/design.md). Tu są tylko braki Sowy, które wyszły przy pierwszej aplikacji, [clients](https://github.com/sowalang/soweb-examples): liście klientów w PostgreSQL, w której AI proponuje zmiany przez MCP, a człowiek je zatwierdza.

- **Formularz, API i MCP z typu.** W aplikacji `ClientForm` i pola strony są napisane ręcznie obok `ClientData`, tak samo jak opis narzędzi dla AI.
- **Pole o nazwie `type`.** To słowo jest zajęte, a wymaga go JSON Schema i wiele innych formatów. `soweb` składa więc taki JSON ze słownika.
- **JavaScript z czystych funkcji.** Zrobione jako [`--target js`](#funkcje-dla-strony-jako-javascript-2027-01-01).
- **Zmiany w tabelach.** Aplikacja tworzy tabelę przy starcie, ale nie umie jej później zmienić. Propozycja: [Zmiana typu, gdy w bazie są już dane](#zmiana-typu-gdy-w-bazie-są-już-dane-2027-01-01).

### Otwarte pytania

- **Bajt zerowy w tekście.** PostgreSQL go nie przyjmuje, więc formularz z `%00` kończy się odpowiedzią 500. Czy serwer powinien odrzucać takie żądanie sam?

## `value` zamiast `α` w warunkach typów (2027-01-01)

**Stan: zrobione.** Składnia: [Typy z warunkami](design.md#typy-z-warunkami).

Warunek „od 0 do 100” zapisywało się `Int(α >= 0 && α <= 100)`. Teraz to `Int(value >= 0 && value <= 100)`.

Dlaczego:

- **Czytelnik musiał się nauczyć, co znaczy `α`.** Słowo `value` mówi to samo, a tłumaczyć go nie trzeba. To kryterium nadrzędne projektu: jak najmniej wiedzy potrzebnej do przeczytania kodu.
- **`α` nie ma na klawiaturze.** Agentowi to nie przeszkadza, ale człowiek, który poprawia warunek albo pisze komentarz w PR, musiał je skądś skopiować. Skrót `\a`, który miał to rozwiązać, nigdy nie powstał.
- **Warunek z `α` to pierwsza rzecz, jaką ktoś nowy widzi w README.** Wygląda jak notacja matematyczna, a to zwykłe porównanie.

`α` wybraliśmy, bo nikt tak nie nazywa zmiennych ([historia](rationale.md#jak-doszliśmy-do-α)). `value` bywa nazwą parametru i pola, więc potrzebna była reguła:

| Pytanie | Decyzja | Odrzucone i dlaczego |
|---|---|---|
| w warunku widać też parametr albo zmienną `value` | błąd, a tę drugą wartość trzeba nazwać inaczej | sprawdzana wartość zasłania parametr po cichu: `fn cut(value: Int) -> Int(value >= 0)` czyta się jak warunek na parametrze |
| `fn read(value: Int(value >= 0))` | dozwolone | błąd: parametr nie jest jeszcze widoczny w swoim typie, a oba słowa oznaczają tę samą wartość |
| stary zapis z `α` | błąd: „zamiast `α` napisz `value`” | ciche czytanie `α` jako `value`: dwa zapisy tego samego, a czytelnik musi znać oba. Kompilator robił tak przez krótki czas, aż biblioteki i gry przeszły na `value` |

Wydania bibliotek z `α` w typach już się nie kompilują, więc aplikacja musi przejść na nowszą wersję. `sowa review` też nie wczyta bazy, w której jest `α`: zamianę w projekcie trzeba scalić, zanim przejdzie on na nowy kompilator. Opisy typów w `docs.lock` mają skrót z tekstu, więc po zamianie trzeba je przejrzeć jeszcze raz.

W całym repozytorium na regułę o nazwie trafił jeden parametr: `position(value: …)` w przykładzie `weather` nazywa się teraz `point`.

Odrzucone nazwy:

- **`x`, `n`:** to najczęstsze nazwy zmiennych, więc błąd o tej samej nazwie pojawiałby się ciągle.
- **`it`:** krótsze, ale `it >= 0` nie mówi, o co chodzi, a w Rubym i Kotlinie oznacza parametr lambdy.
- **`self`:** w wielu językach to obiekt, na którym woła się metodę, a Sowa nie ma metod własnych typów.
- **Tylko własna nazwa (`n => n >= 0`):** dłużej w najczęstszym przypadku i w każdym typie inne słowo.

## W warunku typu tylko `value` (2027-01-01)

**Stan: zrobione.** Składnia: [Typy z warunkami](design.md#typy-z-warunkami).

Ten sam warunek dało się zapisać na dwa sposoby: `Int(value % 2 == 0)` i z własną nazwą, `Int(n => n % 2 == 0)`. Został pierwszy.

- **Czytelnik musiał znać oba zapisy**, a drugi wygląda jak funkcja, choć to zwykły warunek.
- **Własna nazwa miała sens przy `α`**: dało się ją wpisać z klawiatury. Słowo `value` też się da.
- **Nikt jej nie używał.** Poza dokumentacją i testami kompilatora były w repozytorium dwa takie typy, oba w przykładzie, który ten zapis pokazywał. W bibliotekach i aplikacjach z `sowalang` nie było żadnego. Dlatego nie ma okresu przejściowego.

| Pytanie | Decyzja | Odrzucone i dlaczego |
|---|---|---|
| stary zapis `n => …` | błąd, który mówi, co usunąć i co wpisać | kompilator nadal go czyta: zostają dwa sposoby, a nie ma kodu, któremu by to pomogło |
| w warunku widać też parametr `value` | trzeba go nazwać inaczej albo dać warunkowi osobny typ, np. `type Small = Int(value <= 9)` | własna nazwa tylko w tym przypadku: wyjątek, który trzeba znać, a wystarczy inna nazwa parametru |
| jedna forma w projekcie | pilnuje jej składnia | ustawienie formattera: ten sam typ wyglądałby inaczej w każdym projekcie |

## Losowe dane do warunku na kilku polach (2027-01-01)

**Stan: zrobione.** Opis: „Losowe dane” w [compiler/README.md](../compiler/README.md).

### Problem

Generator losował każde pole osobno, a potem sprawdzał warunek. Dla tablicy z `len(value.values) == value.rows * value.cols` trafiał tylko w najmniejsze kształty, bo lista miała najwyżej 4 elementy, a dla dwóch pasujących do siebie tablic zwykle w nic. W bibliotece `soai` nawet przy 200 przypadkach 10 z 20 funkcji z warunkiem wyniku było niesprawdzonych. Człowiek widział „niesprawdzone” i nie miał czego poprawić.

### Decyzja

Warunek już mówi, jak policzyć jedno pole z pozostałych. Generator losuje `rows` i `cols`, liczy `rows * cols` i losuje listę tej długości. Tak samo dla parametrów: `b: Matrix(value.rows == a.cols)` dostaje tyle wierszy, ile `a` ma kolumn. Gotową wartość sprawdza cały warunek, więc błąd w wyliczaniu nie przepuści złych danych.

W `soai` niesprawdzone zostały 2 funkcje z 20, obie to czytniki plików. Nikt nie musiał niczego dopisać.

Większość takich tablic jest mała. Gdy lista wychodzi dłuższa niż 100 elementów, generator losuje jeszcze raz z małymi liczbami. Mała tablica mieści się w raporcie, a większość błędów widać już na niej.

Testy funkcji, która naprawdę długo liczy, trwają teraz dłużej, bo dostaje ona prawdziwe dane. W przykładzie `network_pruning` z uczeniem sieci `sowa test` trwa 5 s zamiast 2 s.

### Odrzucone

| Wariant | Dlaczego nie |
|---|---|
| własny generator pisany przez człowieka (`generate` przy typie) | nowa składnia i kod do przeczytania, a warunek mówi to samo |
| więcej prób | tablicy 3 na 4 generator nie trafiłby nigdy, bo losował listy do 4 elementów, a przy dłuższych trafienie jest jeszcze rzadsze |
| skracanie listy do pasującej długości | działa tylko dla `len`, a nie dla `value.rows == a.cols` |

### Otwarte pytania

- Z `sum(value.parts) == value.total` generator wylicza `total`, a nie części. Czy ma umieć też rozdzielić podaną sumę na części, np. gdy `total` ma własny warunek? Na razie zgaduje, bo żaden projekt tego nie potrzebował.

## Bez backendu dla Buna (2027-01-01)

**Stan: zrobione.** Opcji `--bun` nie ma, a `sowa` odpowiada na nią „nieznana opcja --bun”.

### Problem

`--bun` tłumaczył program na JavaScript. Był [przestarzały](rationale.md) od 26 grudnia i nie dostawał nowych funkcji, a i tak kosztował:

- przy każdej zmianie w języku trzeba było dopisać, czego ten backend nie zna, albo poprawić jego runtime,
- 1300 linii runtime w JavaScripcie powtarzało to, co robi runtime w Ruście,
- czytelnik dokumentacji trafiał na uwagi „oprócz `--bun`” w wielu miejscach.

Nic już nie dawał: `sowa test` bez rustc jest szybszy i nie wymaga Buna, a do przeglądarki jest [WebAssembly](browser.md).

### Decyzja

Backend znika w całości. Ten sam program wykonują nadal trzy niezależne drogi: w pamięci, przez rustc i przez `--native`. Testy porównują ich wyniki, więc błąd w jednej widać bez czwartej.

Generator JavaScriptu przy okazji zgłaszał błędy, których nie szukał nikt inny, np. nieznaną nazwę w treści funkcji. Ta część została jako [names.rs](../compiler/src/names.rs) i nie generuje już żadnego kodu.

`sowa.js` z `sowa build --target wasm` działa dalej w przeglądarce, Node i Bunie. To inny plik: uruchamia WebAssembly, a nie tłumaczy programu.

### Odrzucone

| Wariant | Dlaczego nie |
|---|---|
| zostawić jako przestarzały | każda zmiana w języku dalej wymagałaby poprawki albo nowego wyjątku |
| `--bun` jako opcja bez skutku, jak `--rust` | program działałby inaczej, niż prosi użytkownik, i nikt by się nie dowiedział dlaczego |
| przenieść do osobnego repozytorium | ktoś musiałby go tam dalej poprawiać, a kod i tak zostaje w historii gita |

## Funkcje dla strony jako JavaScript (2027-01-01)

**Stan: propozycja.** Działa w kompilatorze w Ruście jako `sowa build --target js`. Użycie: [browser.md](browser.md#same-funkcje-jako-javascript).

### Problem

[soweb](https://github.com/sowalang/soweb) ma odpowiadać na każdy znak w formularzu od razu, bez czekania na serwer. Robi to ta sama funkcja w Sowie, którą liczy serwer, więc nikt nie pisze reguł drugi raz w JavaScripcie. `--target wasm` już to umie, ale formularz potrzebuje kilku funkcji, a dostaje cały program:

- `app.wasm` ma co najmniej 0,35 MB, a po spakowaniu ok. jednej trzeciej tego, i przeglądarka musi go skompilować przed pierwszym znakiem,
- autor strony potrzebuje Rusta z rustup i dodatkowej biblioteki, choć `--native` obywa się bez Rusta.

### Decyzja

`sowa build --target js --only change,show` tłumaczy wybrane funkcje i to, czego używają, na jeden moduł. Formularz faktury z wyszukiwarką klientów i zakładkami zajmuje 18 kB po spakowaniu.

To nie jest powrót [`--bun`](#bez-backendu-dla-buna-2027-01-01), choć runtime w JavaScripcie znowu jest w repozytorium. Różnica jest w zakresie:

| | `--bun` | `--target js` |
|---|---|---|
| Co tłumaczy | cały program | funkcje bez uprawnień |
| Zasoby, baza, serwer, `await`, testy | tak | nie ma |
| Kod | generator ok. 950 linii, runtime ok. 1300 | generator ok. 520, runtime ok. 900 |
| Nowa funkcja w języku | trzeba dopisać albo poprawić runtime | do czasu dopisania to błąd przy budowaniu, bez żadnej zmiany w generatorze |
| Co daje, czego nie ma gdzie indziej | nic | mały plik dla strony |

Koszt zostaje: `runtime.js` liczy to samo co `runtime.rs`, więc mogą się rozejść. Pilnuje tego test, który porównuje moduł ze zwykłym programem na wszystkich konstrukcjach. Przy jego pisaniu wyszło kilka różnic, np. `007` w JSON-ie i wzorzec z `\-`, i są poprawione.

### Odrzucone

| Wariant | Dlaczego nie |
|---|---|
| tylko `--target wasm` | rozmiar i kompilacja przed pierwszym znakiem, a do budowania Rust z rustup |
| mniejszy `app.wasm` z samych wybranych funkcji | sam runtime w Ruście to większość pliku, a Rust dalej byłby potrzebny |
| reguły formularza napisane w JavaScripcie | drugi raz to samo, a człowiek zatwierdza tylko `src/` |
| cały język od razu, z `Float`, `Map` i `Bytes` | formularz ich nie potrzebuje. Dopiszemy, gdy poprosi o to prawdziwa strona |
| inny wynik albo wyjątek na stronie, gdy moduł czegoś nie zna | człowiek zobaczyłby to dopiero u klienta. Błąd przy budowaniu podaje linię |
| TypeScript zamiast JavaScriptu | typy sprawdził już `sowa check`, a przeglądarka i tak dostaje JavaScript |
| lista funkcji w `sowa.toml` zamiast `--only` | trzeba by ją pilnować osobno, tak jak przy [`--target wasm`](rationale.md#wołanie-funkcji-z-javascriptu-2027-01-01) |

### Otwarte pytania

- **Kompilator w Sowie** nie ma jeszcze `--target js`. W odróżnieniu od `wasm` nie potrzebuje do tego rustc, więc może go dostać.
- **Wzorce z `matches`** liczy na stronie przeglądarka, która przy niektórych wzorcach działa bardzo długo. W programie [nie ma tego problemu](#matches-bez-nawrotów-2027-01-01). Czy `--target js` ma takie wzorce odrzucać?
- **Plik `app.js` trzeba skopiować do katalogu strony** i zbudować program jeszcze raz, bo `static` jest wbudowany w program. Czy `sowa build` ma to robić sam?

## `min`, `max` i `parse_ints` (2027-01-01)

**Stan: zrobione.** Reguły: [design.md](design.md#liczby-int-float-money).

### Problem

Mniejszą albo większą z dwóch liczb każdy projekt pisał sam, za każdym razem pod inną nazwą: `smaller`, `larger`, `max_int`, `max_one`. Sam kompilator w Sowie miał `smaller` i `larger` w dwóch plikach. W trzech zadaniach z olimpiad powtarzała się też ta sama funkcja na 32 linie, która czyta liczby z wejścia.

### Decyzja

`min(a, b)` i `max(a, b)` działają na `Int`, `Money` i `Float` i łączą typy tak jak `+`. Nie ma więc osobnej reguły do zapamiętania, a `max(price, 3)` zostaje kwotą także wtedy, gdy wygrywa 3. Dowody znają obie funkcje: z `max(n, 1)` wynika, że wynik to co najmniej 1.

`parse_ints(text)` zwraca `List<Int> | NotANumber`, z tym samym błędem co `parse_int`.

Funkcja z programu, która ma taką samą nazwę, ma pierwszeństwo, więc istniejące programy działają jak dotąd.

### Odrzucone

| Wariant | Dlaczego nie |
|---|---|
| `max(xs)` dla listy | pusta lista nie ma największego elementu, więc wynik miałby jeszcze jeden wariant do obsłużenia. Pętla pokazuje, od czego zaczyna |
| `max(a, b, c)` | `max(a, max(b, c))` nie wymaga nowej reguły |
| teksty i daty w `min` i `max` | żaden przykład tego nie potrzebował, a większy tekst zależy od kolejności znaków |
| `Money` obok `Float` | wynik miałby typ zależny od danych; `+` też tego nie przyjmuje |
| biblioteka z czytaniem liczb | od liczb na wejściu zaczyna się wiele małych programów, a biblioteka to wpis w `sowa.toml` i cudzy kod do przejrzenia |
| `words(text)` i pętla z `parse_int` | pętla wraca do każdego programu, a lista słów zajmuje więcej pamięci niż same liczby |
| `parse_ints` na `Bytes` | druga postać tej samej funkcji. Kawałek z `chunks` zamienia na tekst `to_text` |

## Biblioteka `time` (2027-01-01)

**Stan: pierwsza wersja** jest w [sowalang/time](https://github.com/sowalang/time). Ma dodawanie dni i miesięcy, różnicę dat, dzień tygodnia, sekundy od 1970 roku i strefy czasowe.

### Problem

Termin płatności jest w każdej fakturze, a `issued_on + 14` i `paid_on - due_on` to błąd kompilacji. Każdy program liczyłby więc dni sam, a o pomyłkę tu łatwo: luty, lata przestępne, koniec roku. Stref czasowych nie było wcale.

### Decyzja

- **Biblioteka, a nie kompilator.** Według [reguły](#http-w-kompilatorze-czy-w-bibliotece-2027-01-01) nic tu nie wymaga uprawnienia ani wiedzy kompilatora.
- **Funkcje z nazwą jednostki:** `time.add_days(issued_on, 14)`, `time.days_between(due_on, paid_on)`. Czytający nie musi wiedzieć, czy 14 to dni, czy sekundy.
- **Data spoza lat 0–9999 to błąd programu**, jak za duża liczba, a nie wariant w wyniku. Inaczej każdy termin płatności wymagałby `or`.
- **`add_months` z 31 stycznia daje 28 lutego**, czyli ostatni dzień miesiąca, tak jak w Javie i w PostgreSQL.
- **Przy zmianie czasu `to_utc` nie zwraca błędu.** Z powtórzonej godziny bierze pierwszą, a pominiętą przesuwa do przodu, tak jak Java i kalendarze (RFC 5545).
- **Nazwa `time`:** obejmuje daty, godziny i strefy, a tak samo nazywają się biblioteki do czasu w wielu językach. Koszt: w aplikacji zmienna i parametr nie mogą nazywać się `time`. Pole rekordu może.
- **Dane stref są w bibliotece**, z całą historią z bazy IANA. Program daje ten sam wynik na każdym komputerze i nie potrzebuje uprawnienia do plików systemu.

### Odrzucone

| Wariant | Dlaczego nie |
|---|---|
| `date + 14` i `date2 - date1` w kompilatorze | krótsze, ale przy `DateTime` nie widać, czy to dni, czy sekundy, a zmiana obejmowałaby oba kompilatory, wszystkie cele i dowodzenie |
| `add_days` z wynikiem `Date \| OutOfRange` | każde użycie musiałoby obsłużyć przypadek, który w zwykłym programie nie występuje |
| wariant dla godziny pominiętej i powtórzonej | dotyczy dwóch godzin w roku, a obsługi wymagałby przy każdym wywołaniu. Można go dodać jako drugą funkcję |
| strefy z plików systemu | wynik zależałby od komputera, a program potrzebowałby dostępu do `/usr/share/zoneinfo`, którego nie ma np. w Windows |
| tylko zmiany od 1970 roku | dane byłyby mniejsze o ok. 30%, ale dawne daty, np. urodzenia, miałyby po cichu zły czas |
| nazwa `dates` | nie mówi o godzinach ani strefach, a też blokuje zmienną, np. listę dat |
| nazwa `datetime` | nie blokuje częstej zmiennej, ale jest dłuższa w każdym wywołaniu |

### Otwarte pytania

- **Chwila w UTC i czas miejscowy mają ten sam typ**, `DateTime`, więc kompilator nie wykryje ich pomylenia. Dodać osobny typ na czas miejscowy?

## Brak pola z listą w JSON-ie (2027-01-01)

**Stan: zrobione.** Reguły: [Dane z zewnątrz](design.md#dane-z-zewnątrz-json-i-formularz).

### Problem

Gdy w JSON-ie nie ma pola, dane nie pasują do typu. Wyjątkiem było pole z listą: Sowa wstawiała wtedy pustą listę i nic o tym nie mówiła.

```
type Order
  lines: List<Line>
  note: String | NoValue
```

`{"error":"limit"}` czytało się jako `Order` bez pozycji i bez uwagi. Program nie odróżniał odpowiedzi z błędem od pustego zamówienia, a design.md obiecywał, że odróżni.

Z warunkiem `lines: List<Line>(len(value) > 0)` takie dane też przechodziły i program dostawał pustą listę, której typ zabrania. Tak samo było przy odczycie z bazy.

### Decyzja

| Skąd dane | Brak pola z listą wcześniej | Teraz |
|---|---|---|
| JSON z zewnątrz | pusta lista | dane nie pasują, jak przy każdym innym polu |
| formularz | pusta lista | pusta lista, bo formularz nie umie jej zapisać |
| własna baza | pusta lista | pusta lista, bo rekord mógł powstać przed dodaniem pola |

Warunek listy jest sprawdzany zawsze, więc `len(value) > 0` nie przepuści pustej listy znikąd.

Gdy serwer naprawdę pomija pole, mówi o tym typ: `results: List<Place> | NoField`. To składnia, która już była.

### Co się zepsuło

Z 26 projektów w tym repozytorium i 11 repozytoriów z github.com/sowalang testy przestały przechodzić tylko w `examples/weather`. Open-Meteo nie podaje `results`, gdy nie zna miejsca. Wystarczyło dopisać `| NoField` w jednym typie, a kod został bez zmian.

Kompilator nie ostrzeże o takim miejscu, bo nie wie, co przysyła serwer. Program zachowa się wtedy tak, jak przy każdej innej niepasującej odpowiedzi.

### Odrzucone

| Wariant | Dlaczego nie |
|---|---|
| zostawić i tylko opisać w design.md | czytelnik musiałby znać wyjątek, którego w typie nie widać |
| ta sama reguła dla bazy | stary rekord przestałby pasować, `db.get` dałby `DbError`, a `as Invoice or return NoInvoice` zrobiłby z tego „nie ma takiej faktury” |
| błąd także w formularzu | formularz bez żadnej pozycji nie dałby się odczytać |
| uwaga przy każdym polu z listą | większość serwerów podaje pustą listę, więc uwaga byłaby prawie zawsze niepotrzebna |

### Otwarte pytania

- **Nowe pole innego typu w bazie.** Po dodaniu do typu pola `Int` stary rekord znika z `db.get` w opisany wyżej sposób, a `db.all` kończy się błędem programu. Propozycja: [Zmiana typu, gdy w bazie są już dane](#zmiana-typu-gdy-w-bazie-są-już-dane-2027-01-01).

## Czas w UTC: `clock.utc()` (2027-01-01)

**Stan: propozycja, zrobiona w obu kompilatorach.** Opis dla piszącego program: [Czas](design.md#czas).

### Problem

`clock.now()` daje godzinę w strefie komputera, a program nie wie, jaka to strefa. Nie ma więc skąd wziąć chwili: ani do terminu ważności tokenu, ani do przeliczenia na inną strefę. Działało to tylko z `TZ=UTC`, a o tym łatwo zapomnieć, bo na serwerze strefą zwykle jest UTC i błąd widać dopiero na innym komputerze.

### Decyzja

- **`clock.utc()` zwraca `DateTime`**, tak jak `clock.now()`. Sekundy od 1970 roku liczy z niego `time.to_unix`.
- **W testach oba dają to samo**, czyli `now` z `[resources.test]`, także po `clock.sleep`. Test nie zależy od strefy komputera.
- **Strefy zostają w bibliotece.** Kompilator daje tylko to, czego biblioteka nie może wziąć sama.

### Odrzucone

| Wariant | Dlaczego nie |
|---|---|
| `clock.now()` w UTC | istniejące programy po cichu pokazałyby inną godzinę, a `clock.today()` po północy inną datę |
| liczba sekund od 1970 roku, np. `clock.unix()` | na liczbie nie widać, jaka to chwila, a z `DateTime` da się ją obliczyć |
| `clock.now("Europe/Warsaw")` | baza stref musiałaby być w kompilatorze i w każdym programie z zegarem |
| metoda z nazwą strefy komputera | wynik programu zależałby od ustawień komputera, a system nie zawsze tę nazwę zna |
| osobne `utc = "..."` w `[resources.test]` | dwa czasy, które trzeba ze sobą uzgodnić. Przeliczenie na strefę sprawdza się z samym `now` |

### Otwarte pytania

- **Osobny typ na chwilę w UTC.** Dziś kompilator nie wykryje porównania `clock.utc()` z `clock.now()`. Osobny typ by je wykrył, ale to jeszcze jedno pojęcie do poznania.

## Skrót danych: `sha256` (2027-01-02)

**Stan: zrobione.** Opis: [Bajty i bity](design.md#bajty-i-bity-bytes).

### Problem

SHA-256 liczyła biblioteka `crypto`, w samej Sowie ok. 120 MB/s. Serwer, który liczy skrót przesłanego pliku, spędzał na tym ok. 88% czasu i obsługiwał ok. 6 razy mniej zapytań niż program w Ruście (Axum).

### Decyzja

`sha256(b)` to funkcja w języku i liczy ją runtime. **To świadomy wyjątek od [reguły](#http-w-kompilatorze-czy-w-bibliotece-2027-01-01)**, według której samo długie liczenie nie wystarcza. Powody:

- **Runtime i tak ma SHA-256**, bo potrzebuje go `password_hash`. Dochodzi sama nazwa i użycie instrukcji procesora.
- **Biblioteka tej szybkości nie osiągnie.** Procesory mają do SHA-256 osobne instrukcje, a Sowa do nich nie sięga. Z nimi program z `sowa build` liczy ok. 1,4 GB/s (Linux, x86-64), czyli ponad 10 razy szybciej.
- **Algorytm jest jeden i się nie zmieni.** Wynik zależy tylko od bajtów, więc nie ma ustawień ani nowych wersji.

Reszta kryptografii, także HMAC, SHA-384 i SHA-512, zostaje w `crypto`. Ta biblioteka traci własne `sha256` i używa wbudowanego, żeby nie było dwóch.

Zalecenie dla haseł się nie zmienia: służy do nich `password_hash`, bo zwykły skrót da się zgadywać miliardami na sekundę.

### Odrzucone

| Wariant | Dlaczego nie |
|---|---|
| szybszy kod w bibliotece | dwie próby: jedna dała tyle samo, druga wychodziła poza zakres `Int` |
| kod w Ruście w bibliotece z gita | kompilator go nie sprawdza, a dziś w ogóle na to [nie pozwala](libraries.md#kod-w-ruście) |
| `sha256` także w `crypto` | dwie nazwy na to samo |
| liczenie w osobnym wątku serwera, jak `password_hash` | 1 MB trwa poniżej 1 ms, a przekazanie pracy też kosztuje |

## Ile coś trwało: `clock.elapsed_ms()` (2027-01-02)

**Stan: propozycja, zrobiona w obu kompilatorach.** Opis dla piszącego program: [Czas](design.md#czas).

### Problem

Program nie mógł zmierzyć, ile trwało jego własne działanie. `DateTime` ma dokładność jednej sekundy, a zegar komputera można w trakcie przestawić. Publiczne porównania szybkości języków, np. [related_post_gen](https://github.com/zupat/related_post_gen), wymagają, żeby program sam wypisał czas liczenia bez wczytywania danych, a to bywa kilka milisekund.

### Decyzja

- **`clock.elapsed_ms()` zwraca milisekundy od startu programu**, a różnica dwóch odczytów to czas tego, co było między nimi. Jednostka jest w nazwie, więc nie trzeba jej szukać w dokumentacji.
- **Wynik to `Float`**, bo przy kilku milisekundach liczba całkowita myli się o kilkanaście procent.
- **W testach liczy tylko `clock.sleep`.** Zaczyna od zera, więc funkcja, która mierzy czas, daje w `example` zawsze to samo.

### Odrzucone

| Wariant | Dlaczego nie |
|---|---|
| milisekundy w `DateTime` | każdy zapis czasu w bazie i w JSON-ie wyglądałby inaczej, a przestawienie zegara dalej psułoby pomiar |
| milisekundy od 1970 roku | na liczbie nie widać, jaka to chwila, tak jak przy `clock.unix()`, a zegar można przestawić |
| `Int` | pomiar 2,4 ms pokazałby 2 ms |
| osobny typ na czas trwania | jeszcze jedno pojęcie do poznania, a `clock.sleep` bierze już zwykłą liczbę milisekund |
| `clock.measure(() => …)` | wynik liczenia trzeba by wyjmować razem z czasem, a dwa odczyty i odejmowanie czyta się od razu |

## Biblioteka `crypto` (2027-01-01)

**Stan: wydana wersja 0.3.0** w [sowalang/crypto](https://github.com/sowalang/crypto). Ma SHA-256, HMAC, szyfrowanie AES-256-GCM, base64, podpisy ML-DSA-65, tokeny JWT i sprawdzanie haseł bcrypt.

### Problem

`postgres` miał własne SHA-256, HMAC i base64, a `soweb` drugie base64. Następna biblioteka napisałaby je trzeci raz. Nie było też jak podpisać danych ani wydać tokenu.

Zwykły wybór do podpisów, czyli RSA, P-256 albo Ed25519, jest na wylocie. Duży komputer kwantowy złamie je wszystkie, a NIST [nie dopuszcza](https://csrc.nist.gov/projects/crypto-transitions/timelines) nowych podpisów krzywymi krótszymi niż 384 bity już po 2027 roku.

### Decyzja

- **Biblioteka, a nie kompilator.** Według [reguły](#http-w-kompilatorze-czy-w-bibliotece-2027-01-01) nic tu nie wymaga uprawnienia ani wiedzy kompilatora, a w Sowie jest dość szybkie: podpis trwa ok. 3 ms, a sprawdzenie ok. 1 ms.
- **Tylko to, co oprze się komputerom kwantowym.** SHA-256 i HMAC NIST dopuszcza bez daty końcowej. Do podpisów jest ML-DSA-65, zestaw parametrów, który NIST zaleca jako domyślny. W JWT zapis jest z [RFC 9964](https://www.rfc-editor.org/rfc/rfc9964).
- **Algorytm wybiera nazwa funkcji:** `shared_jwt` to HMAC, a `public_jwt` to ML-DSA-65. Nagłówek tokenu może to tylko potwierdzić. Znane włamania przez `alg: none` i przez klucz publiczny użyty jako klucz HMAC są więc niemożliwe.
- **Token musi mieć `aud` i `exp`.** Bez nich `shared_jwt` daje `BadClaims`, a przy odczycie trzeba podać odbiorcę i czas. Nie da się o tym zapomnieć.
- **Losowość jest parametrem**, jak sól w `password_hash`, bo biblioteka nie dostaje `Random`.
- **Jedna kopia dla bibliotek.** `soweb` używa `crypto` od wersji 0.3.0, a `postgres` od 0.1.1.

### Hasła bcrypt z innych aplikacji

Aplikacja w Sowie, która loguje ludzi z bazy aplikacji w Rails albo PHP, musi sprawdzić skróty `$2a$12$…`. Wbudowane [`password_matches`](#hasła-password_hash-i-password_matches-2027-01-01) ich nie czyta. Robi to `crypto.bcrypt_matches(password, hash)`.

- **Wolniejszy kod nie osłabia tu ochrony.** To wyjątek od [reguły](#http-w-kompilatorze-czy-w-bibliotece-2027-01-01), przez którą `password_hash` jest w kompilatorze: tam szybkość decyduje o tym, jak mocny skrót można zapisać. W bcrypt koszt jest już zapisany w skrócie, więc wolniejsze sprawdzanie tylko wydłuża logowanie. Różnica jest mała: koszt 12 trwa w Sowie ok. 0,28 s, a w gemie `bcrypt`, napisanym w C, ok. 0,22 s (M3 Ultra).
- **Serwera to nie zatrzymuje.** `threads.map` liczy skrót na innym rdzeniu. W czasie sześciu logowań naraz inne zapytania trwały najwyżej 3 ms.
- **Tylko sprawdzanie.** Nowe hasła zapisuje `password_hash`, więc biblioteka nie ma `bcrypt_hash`.
- **Koszt najwyżej 14**, czyli ok. 1,1 s. Każdy następny podwaja czas, więc jeden wiersz w bazie mógłby zająć rdzeń na długo.
- **Hasło ze znakiem `\0` nie pasuje do niczego.** bcrypt powtarza hasło w kółko z `\0` na końcu, więc `"a\0a"` pasowałoby do skrótu hasła `"a"`.

### Szyfrowanie (2027-01-02)

Programy trzymają w bazie telefony, tokeny do cudzych usług i klucze API. Kto dostanie kopię bazy, czyta to wszystko. `crypto.encrypt(data, about, key, random)` szyfruje takie dane, a `crypto.decrypt` je odczytuje. Jest w `sowalang/crypto` od wersji 0.3.0.

- **AES-256-GCM.** NIST [nie planuje z niego rezygnować](https://csrc.nist.gov/pubs/ir/8547/final) z powodu komputerów kwantowych, a AES-256 ma u niego najwyższy, piąty poziom odporności. Od razu podpisuje dane, więc zmienione dają `CannotDecrypt`.
- **Każda wiadomość ma własny klucz**, policzony według [XAES-256-GCM](https://c2sp.org/XAES-256-GCM). Sam AES-256-GCM z losowym `nonce` ma limit ok. 4 mld wiadomości na klucz, a po jego przekroczeniu rośnie ryzyko, że dwie dostaną ten sam `nonce`. Człowiek musiałby o tym pamiętać.
- **`about` jest obowiązkowe** i mówi, czego dotyczą dane, np. `"telefon klienta 5"`. Bez niego ktoś, kto umie zmieniać bazę, ale nie ma klucza, mógłby przenieść zaszyfrowaną wartość do innego wiersza.
- **Zły `random` nie otwiera danych.** `nonce` to HMAC z `random`, `about` i danych. Stały tekst zamiast `random.token()` zdradza najwyżej to, że dwie wiadomości są takie same. W zwykłym GCM powtórzony `nonce` zdradza treść obu i pozwala podrabiać podpisy. Kosztuje to ok. 16% czasu szyfrowania.
- **Biblioteka, a nie kompilator.** Według [reguły](#http-w-kompilatorze-czy-w-bibliotece-2027-01-01) szyfrowanie trafiłoby do kompilatora, gdyby wersja w Sowie była mniej bezpieczna. AES zwykle zamienia bajty tablicą, a wtedy czas odczytu z pamięci zależy od klucza. Tu jest liczony na bitach, bez tablic i warunków zależnych od klucza. Liczba instrukcji dla różnych kluczy i danych różniła się o mniej niż 0,1%, w programie z `sowa build` i z `--native`.
- **Szybkość wystarcza do pól w bazie i małych plików:** krótki tekst ok. 0,04 ms, a duże dane ok. 20 MB/s na rdzeń (M3 Ultra). Instrukcje AES w procesorze są wielokrotnie szybsze, ale wymagałyby kodu w kompilatorze.

### Odrzucone

| Wariant | Dlaczego nie |
|---|---|
| RS256, ES256 i EdDSA w JWT | nowy program zaczynałby od algorytmów, które zaraz trzeba wymienić. Ceną jest to, że biblioteka nie sprawdzi tokenów od Google i podobnych usług |
| podpis podwójny, ML-DSA razem z Ed25519 | chroni, gdyby w ML-DSA znalazł się błąd, ale to dwa razy więcej kodu, a RFC 9964 takiego zapisu nie ma |
| ML-DSA-87 i SHA-384 do wyboru | człowiek musiałby wiedzieć, co wybrać. Można je dodać, gdy ktoś będzie ich potrzebował |
| jedna funkcja `jwt(claims, key, alg)` | algorytm stałby się danymi, czyli tym, od czego zaczynają się znane włamania |
| czas brany w bibliotece z `Clock` | `clock.now()` jest w strefie komputera i jej nie podaje, więc przy złej strefie token żyłby o kilka godzin za długo |
| bcrypt w `password_matches` | runtime każdego programu urósłby dla starych baz, a potrzebuje tego niewiele aplikacji |
| `bcrypt_hash` | byłyby dwa sposoby zapisu hasła, a `password_hash` jest mocniejszy: zajmuje 16 MB pamięci, więc zgadywanie na kartach graficznych jest droższe |
| ML-DSA w kompilatorze | [odrzucone wcześniej](rationale.md#biblioteki-z-gita-2027-01-01): błąd byłby tam groźniejszy. W bibliotece dotyczy tylko programów, które jej używają |
| samo AES-256-GCM, z `nonce` na 12 bajtów | odczytałby je każdy program, ale ma limit wiadomości na klucz, o którym trzeba pamiętać. XAES-256-GCM to dalej AES-256-GCM, tylko z osobnym kluczem, więc odczyt w innym języku to kilka linii więcej |
| ChaCha20-Poly1305 | w samym programie szybszy i prostszy, ale nie należy do algorytmów NIST |
| AES-GCM-SIV | też znosi powtórzony `nonce`, ale nie jest normą NIST, a `nonce` ma 12 bajtów |
| warunek w typie `random`, np. `String` z 32 znaków `a-z2-7` | `sowa check` pokazywałby uwagę przy każdym `encrypt`, bo nie zna długości `random.token()`. HMAC chroni przed tą samą pomyłką bez uwag |
| `encrypt` bez `about`, z drugą funkcją dla chętnych | prawie nikt by jej nie użył, a podmiany wartości w bazie nie widać w testach |

### Otwarte pytania

- **Szyfrowanie pliku po kawałku.** Teraz całe dane muszą się zmieścić w pamięci. Kawałki trzeba by ponumerować i oznaczyć ostatni, żeby nikt ich nie przestawił ani nie uciął.
- **Zmiana klucza.** Program sam musi wiedzieć, którym kluczem zaszyfrował daną wartość.
- **Długość `random.token()`.** Kompilator zna tylko `String`, więc przy `new_key(random.token() + random.token())` pokazuje uwagę, że nie wiadomo, czy tekst pasuje. Nauczyć go, że to 32 znaki `a-z2-7`?
- **Stały czas działania.** Sowa nie obiecuje, że te same działania trwają tyle samo dla każdego klucza. Kto mógłby dokładnie mierzyć podpisywanie na tym samym komputerze, mógłby się czegoś o kluczu dowiedzieć. Szyfrowanie sprawdziły [pomiary](#szyfrowanie-2027-01-02), ale nowa wersja kompilatora może to zmienić.

## Zmiana typu, gdy w bazie są już dane (2027-01-01)

**Stan: przyjęte.** Część 1 jest w [#156](https://github.com/sowalang/sowa/pull/156), część 2 w [#160](https://github.com/sowalang/sowa/pull/160), a część 3 nie wymaga zmian w kompilatorze. „Problem” opisuje zachowanie sprzed tych zmian.

### Problem

Program zapisuje w bazie wartości swoich typów. Gdy typ się zmieni, stare wartości zostają takie, jakie były. Nic o tym nie ostrzega: `sowa check` i `sowa test` przechodzą, bo testy zaczynają od pustej bazy.

Próba na `examples/invoices`: w bazie są dwie faktury, a `Invoice` dostaje pole `currency: Currency`, gdzie `Currency = Pln | Eur`. Nowa wersja na tej samej bazie:

| Zapytanie | Odpowiedź |
|---|---|
| strona istniejącej faktury | 404, „nie ma takiej faktury” |
| wystawienie nowej faktury | 500, `Invoice: brak pola currency` |

Gorzej jest, gdy program sam wstawia wartość na początek. Próba z licznikiem numerów, który z `Int` stał się rekordem:

```
counter = db.get<Counter>("counters", key: "invoices") as Counter or Counter(last: 0)
```

Stary licznik nie pasuje do `Counter`, więc numeracja rusza od nowa. **Nowa faktura zastąpiła starą pod tym samym numerem, a program skończył się bez błędu.**

Przyczyna: `db.get` na niepasującą wartość odpowiada `DbError`, a `as … or …` traktuje to tak samo jak `NoRow`. W design.md wynik to `T | NoRow` i o `DbError` nie ma słowa. W naszych przykładach, narzędziach i bibliotekach jest 15 odczytów przez `get` i żaden nie obsługuje `DbError`.

Co się dzieje ze starymi wartościami po każdej zmianie:

| Zmiana w typie | `get … as … or …` | `all` |
|---|---|---|
| nowe pole z listą, `\| NoValue` albo `\| NoField` | działa | działa |
| nowy wariant | działa | działa |
| inne nowe pole, nowa nazwa pola, inny typ pola | „nie ma” | błąd programu |
| ostrzejszy warunek, usunięty wariant, nowe pole w wariancie | „nie ma”, gdy wartość nie pasuje | błąd programu, gdy choć jedna nie pasuje |
| usunięte pole | działa, ale następny zapis kasuje dane z tego pola | działa |
| nowa nazwa kolekcji | „nie ma” | pusta lista |

### Propozycja

Bez nowej składni. Trzy części, każda przydatna osobno.

**1. Wartość, która nie pasuje do typu, to błąd programu także w `db.get`.** Tak jest już w `db.all`. Wynik `get` to wtedy naprawdę `T | NoRow`, a `as … or …` znaczy tylko „nie ma takiego klucza”. Licznik z przykładu wyżej zatrzyma program, zamiast nadpisać fakturę. Serwer odpowie 500 na to jedno zapytanie. Komunikat podaje kolekcję i pole, np. `kolekcja invoices: Invoice: brak pola currency`.

**2. `sowa review` mówi o danych, które już są w bazie.** Bierze typ każdej kolekcji z `get` i `all` w wersji bazowej i porównuje go z typem w nowej, razem z typami w środku, np. `Buyer` w `Invoice`. Na górze raportu jest:

```
[1] dane w bazie    invoices  src/invoice.sowa:30   stare wartości nie pasują: nowe pole currency
                                                    zamienia je upgrade_invoices
```

Bez funkcji, która czyta stary typ, druga linia to „nic ich nie zamienia”. Usunięte pole i kolekcja, której program już nie używa, też się tu pokazują ([approval.md](approval.md)).

**3. Stare wartości zamienia zwykła funkcja.** W `src/` jest stary typ i to, skąd bierze się nowa wartość. Że stare faktury były w złotych, wie tylko człowiek, więc to właśnie zatwierdza:

```
type InvoiceBefore
  desc Faktura bez waluty, tak jak zapisywała ją poprzednia wersja programu.
  number: InvoiceNumber
  buyer: Buyer
  lines: List<Line>(len(value) > 0)
  discount: Percent
  issued_on: Date
  status: InvoiceStatus

fn with_currency(old: InvoiceBefore) -> Invoice(value.currency == Pln)
  desc Wszystkie faktury sprzed tej zmiany były w złotych.

fn upgrade_invoices(db: Db) -> Int | DbError
  desc Zamienia stare faktury przy starcie programu i zwraca ich liczbę. Wszystkie albo żadną.
```

W `impl/`:

```
fn upgrade_invoices(db: Db) -> Int | DbError
  return db.transaction(tx =>
    var count = 0
    for invoice in tx.all<Invoice | InvoiceBefore>("invoices")
      count = count + upgrade(invoice, tx)
    return count
  )

fn upgrade(invoice: Invoice | InvoiceBefore, db: Db) -> Int
  old = invoice as InvoiceBefore or return 0
  save_invoice(with_currency(old), db)
  return 1
```

W odczycie nowy typ stoi przed starym, `Invoice | InvoiceBefore`, bo wygrywa pierwszy, który pasuje, a pole spoza typu się pomija. Przy odwrotnej kolejności każda nowa faktura czytałaby się jako stara i dostałaby złotówki. Przed tym też ostrzega `sowa review`.

`main` woła `upgrade_invoices(db)` przed `web.serve`. Na kopii `examples/invoices` stare faktury znów się otwierają, a nowa dostała kolejny numer. Drugi start nie zamienia niczego. Przy 100 tys. małych rekordów cały pierwszy start trwał 0,31 s, a każdy następny 0,1 s.

Koszt: 39 linii dla jednego pola, z czego 16 w `src/`, i do tego test. Gdy brak wartości ma sens, wystarczy jedna linia, `currency: Currency | NoValue`, i niczego nie trzeba zamieniać.

### Inne warianty

**Wartość domyślna w typie.** Tej składni dziś nie ma:

```
type Invoice
  currency: Currency = Pln
```

To najkrótszy zapis. Nie widać jednak, czy `Pln` dotyczy tylko starych faktur, czy też JSON-a z zewnątrz, formularza i `Invoice(…)` bez waluty. Przy pierwszym z nich wróciłby błąd opisany w [Braku pola z listą w JSON-ie](#brak-pola-z-listą-w-json-ie-2027-01-01). Nie pomaga też przy zmianie nazwy, typu pola, warunku ani wariantu.

**Numerowane kroki w katalogu `migrations/`.** Sowa uruchamiałaby każdy krok raz i zapisywała w bazie, które już były. Tak działa większość frameworków i duża baza nie jest czytana przy każdym starcie. Człowiek musi jednak znać nowy katalog, kolejność kroków i stan, którego nie widać w kodzie, a stary typ i tak trzeba gdzieś zapisać.

### Odrzucone

| Wariant | Dlaczego nie |
|---|---|
| `db.get` daje `T \| NoRow \| DbError`, a `check` każe obsłużyć `DbError` | każdy odczyt miałby gałąź na coś, co naprawia się raz przy wydaniu nowej wersji |
| Sowa sama wstawia `0`, `""` albo pierwszy wariant | to zgadywanie. W `invoices` zero w polu z kwotą wygląda jak prawdziwa kwota |
| sprawdzanie całej bazy przy każdym starcie | start trwałby tym dłużej, im więcej danych, także bez żadnej zmiany w typach |
| brak zamiany jako błąd w `sowa check --ci` | wersja bazowa mogła nigdy nie działać na prawdziwych danych, a wtedy nie ma czego zamieniać |

### Otwarte pytania

- **Klucz w komunikacie.** Pomógłby znaleźć rekord, ale bywa tajny, np. klucz sesji. Proponuję podawać tylko kolekcję i pole.
- **Powrót do poprzedniej wersji programu.** Stara wersja czyta nowe faktury, ale przy zapisie gubi walutę. W próbie faktura w euro po takim zapisie i ponownej zamianie była w złotych, bez żadnego błędu. Pomogłoby odrzucanie pól, których typ nie zna, ale wtedy stara wersja nie otworzyłaby żadnej nowej faktury.
- **Kiedy usunąć `InvoiceBefore`.** Dopiero gdy każda baza przeszła przez nową wersję, a tego z kodu nie widać.
- **Próba na kopii prawdziwej bazy.** Polecenie, które czyta wskazany plik obecnymi typami i wypisuje, co nie pasuje, znalazłoby też wartości starsze niż wersja bazowa.
- **Inne znaczenie przy tym samym typie**, np. kwota w groszach zamiast w złotych. Tego nie wykryje żaden z wariantów.
- **PostgreSQL.** Tabele są tam w SQL-u, więc Sowa nie zna ich typów. Nową kolumnę da się dziś dodać przez `alter table … add column if not exists …` przy starcie. Listę kroków, z których każdy wykonuje się raz, lepiej dodać do biblioteki `postgres` niż do języka.

## Limit pamięci testów mutacyjnych (2027-01-01)

Opis: [compiler/README.md](../compiler/README.md), „Testy mutacyjne”.

### Problem

Mutacja warunku albo kroku pętli często daje pętlę bez końca. Gdy pętla dokłada do listy, rośnie też pamięć, a mutanta przerywał dopiero limit czasu: 10 razy tyle, ile trwają testy. Testy `crypto` trwają 11 s, więc taki mutant rósł prawie 2 minuty.

1 stycznia 2027 dwa polecenia z `--mutate` zajęły razem prawie 190 GB i komputer z 256 GB pamięci przestał odpowiadać. Jeden mutant miał 138 GB, drugi 51 GB. Każde polecenie uruchamiało przy tym 28 mutantów naraz, a po przerwanym poleceniu mutanty działały dalej.

### Decyzja

- **Mutant, który zajmie więcej niż 2 GB, jest przerywany i liczy się jako wykryty**, tak jak ten, który przekroczy czas. Na komputerze, który ma mniej niż 4 GB na rdzeń, limit jest mniejszy, żeby wszystkie mutanty zmieściły się w połowie pamięci.
- **Testy, które same potrzebują dużo pamięci, mają większy limit:** dwa razy tyle, ile zajęły bez mutacji. Inaczej każdy mutant byłby wykryty, także ten, którego testy nie zauważają. Naraz działa ich wtedy mniej.
- **Wszystkie polecenia użytkownika na jednym komputerze dzielą się rdzeniami.** Miejsca to pliki z blokadą w `/tmp/sowa-tests-<numer użytkownika>`. System zwalnia blokadę także po zabitym procesie.
- **Mutant kończy się, gdy zniknie polecenie, które go uruchomiło.**

To samo dotyczy `sowa ask`, a limit pamięci także części „Wyniki” w `sowa review`. Ta nie czeka na wspólne miejsca, bo ma 20 s na całość i przy zajętym komputerze pokazywałaby mniej.

Dwa przebiegi `--mutate` na `crypto` uruchomione naraz zajmowały przez 50 s pomiaru razem najwyżej 2,2 GB, a zwykle 0,4 GB. Wyniki i czas mutacji w `examples/invoices`, `examples/fakturownia_web` i `examples/ttfx_decrypt` się nie zmieniły.

### Odrzucone

| Wariant | Dlaczego nie |
|---|---|
| krótszy limit czasu | 2 s wystarczą, żeby zająć kilka gigabajtów, a wolny, lecz poprawny mutant byłby liczony jako wykryty |
| `SOWA_MAX_MEMORY_MB` także w testach | to limit programu u gospodarza, a `sowa test` celowo go do siebie nie stosuje |
| limit pamięci systemu (`ulimit -v`) | na macOS nie działa, a na Linuksie liczy też zarezerwowane adresy, których program nie używa |
| mniej mutantów naraz w każdym poleceniu | jedno polecenie działałoby wolniej, także wtedy, gdy nic innego nie działa |
| limit w zwykłym `sowa test` | pętla bez końca jest tam rzadka, a test, który naprawdę potrzebuje pamięci, przestałby przechodzić |

## Podnoszenie wersji bibliotek: `sowa update` (2027-01-01)

**Stan: zrobione.** Opis: [nowsze wersje](libraries.md#nowsze-wersje).

### Problem

O nowej wersji biblioteki nic nie mówiło. Trzeba było samemu sprawdzić każde repozytorium i dla każdej biblioteki uruchomić `sowa add`. Bez podanego numeru bierze ono najnowszą wersję, także niezgodną. Poprawka błędu nie trafiała więc do programu, dopóki ktoś sobie o niej nie przypomniał.

### Decyzja

- **Jedno polecenie bez opcji.** Podnosi wszystkie biblioteki z gita do najnowszych zgodnych wersji. Do zmiany jednej jest już `sowa add`.
- **Zgodność mówi numer**, według tej samej reguły, która decyduje, czy wersja wystarcza [bibliotece używającej innej](libraries.md#biblioteka-która-używa-innej). Wersję niezgodną `sowa update` tylko wypisuje, razem z gotowym poleceniem. Wyjątkiem jest [biblioteka, której program sam nie woła](#biblioteki-które-się-blokują).
- **Zła wersja nie zatrzymuje pozostałych.** Inaczej jedna biblioteka z błędem wstrzymywałaby poprawki we wszystkich. Całość jest sprawdzana przed każdą zmianą, a `sowa.toml` zapisywany raz, na końcu.
- **Nic z bibliotek się nie uruchamia**, tak samo jak przy `sowa add`. Na końcu stoją polecenia `sowa review` dla każdej zmienionej biblioteki i `sowa test` dla programu.

To nie wraca do odrzuconej [najnowszej pasującej wersji](rationale.md#biblioteki-które-używają-innych). Tam nowa wersja przychodziłaby sama, przy okazji innej zmiany. Tu ktoś o nią prosi, a każda zmiana stoi w `sowa.toml` i na górze raportu z `sowa review`.

### Odrzucone

- **`sowa review` i testy programu od razu w `sowa update`:** tak było w planie. Oba uruchamiają kod nowej wersji, zanim ktokolwiek zobaczy, co się w niej zmieniło. Z tego samego powodu nie robi tego [`sowa add`](rationale.md#świeża-wersja-i-przykłady-ze-starej).
- **`sowa update iban`:** argument jest we wszystkich poleceniach katalogiem projektu, a jedną bibliotekę zmienia `sowa add`.
- **Opcja, która podnosi też do wersji niezgodnych:** taka zmiana zwykle wymaga poprawek w programie, więc lepiej robić je po jednej bibliotece.
- **Pomijanie wersji młodszych niż tydzień:** świeża wersja bywa pilną poprawką. Zostaje ostrzeżenie, takie samo jak w `sowa add`.
- **Informacja o nowej wersji w `sowa check`:** pytanie przez sieć trwa dłużej niż całe sprawdzenie, a wynik zależałby od dnia, a nie od kodu.

### Koszty

- W 0.x numer [nie ostrzega](rationale.md#numer-wersji) przed zmianą, która psuje program, więc `sowa update` ją weźmie. Tak samo, gdy autor pomyli numer. Pokażą to `sowa check` i `sowa review`, a stare wersje wracają po cofnięciu zmian w `sowa.toml`.

### Biblioteki, które się blokują

Od 2027-01-02 `sowa add` i `sowa update` podnoszą je razem. Przykład: `soweb` i `postgres` używają `crypto`, a stare wersje obu nie pasują do nowego `crypto`. Nie dało się wtedy podnieść żadnej z trzech: `crypto` zatrzymywały obie, `soweb` zatrzymywał stary `postgres`, a `postgres` stary `soweb`. Jedyną radą było usunąć wpis z `sowa.toml` i dodać go jeszcze raz.

Te trzy biblioteki zatrzymał sam numer: `crypto` 0.3.0 było wtedy niezgodne z 0.2.0, choć stary kod z nim działa. Odkąd zgodność mówi [pierwsza liczba](rationale.md#numer-wersji), podnoszą się osobno. Wspólna zmiana jest potrzebna, gdy rośnie pierwsza liczba albo nie zgadzają się typy.

- **Blokującą bibliotekę dołącza się do tej samej zmiany**, w najnowszej zgodnej wersji. Całość jest sprawdzana naraz i albo zmienia się wszystko, albo nic. Cargo, Bundler i pub też szukają wersji dla wszystkich bibliotek naraz, ale wybierają z wielu, a tu próbuje się jednej. Komunikat mówi wtedy dokładnie, co z nią jest nie tak.
- **Niezgodną wersję biblioteki, której program sam nie woła, `sowa update` bierze**, gdy wymaga jej nowa wersja innej. Kod, który ją woła, jest w bibliotekach, a te są sprawdzane przed zmianą. Gdy program woła ją sam, decyduje człowiek.
- **`sowa add` robi to samo bez pytania**, bo wypisuje każdą zmienioną bibliotekę i powód, a `sowa review` pokazuje je jeszcze raz.

Odrzucone:

- **Szukanie wśród wszystkich wersji:** znalazłoby czasem zestaw, którego tu nie widać, np. starszą wersję bez błędu. Wynik trudno jednak wytłumaczyć, a każda próba to pobranie i sprawdzenie typów.
- **Rada, co usunąć i dodać ręcznie:** tak było. Przy trzech bibliotekach człowiek sam układał kolejność.

Koszt: biblioteka może oddawać typ z tej, której program nie woła, np. `shop.half(i).amount`. Zmianę w takim typie pokaże dopiero `sowa check` w programie.

## Biblioteka `sojob` (2027-01-02)

**Stan: pierwsza wersja** jest w [sowalang/sojob](https://github.com/sowalang/sojob). Zadania leżą w tabeli PostgreSQL, a wykonuje je serwer w [`background`](#praca-w-tle-obok-serwera-2027-01-02) albo osobny proces.

### Problem

Wysłanie faktury do KSeF trwa kilka sekund i czasem się nie udaje. Gdy robi to strona, użytkownik czeka, a po błędzie musi pamiętać, żeby spróbować jeszcze raz. Gdy program padnie między zapisem faktury a wysyłką, nikt się o tym nie dowie.

### Jak to robią inni

Porównaliśmy kilkanaście bibliotek. W Rails 8 nowe aplikacje dostają [Solid Queue](https://github.com/rails/solid_queue), które trzyma zadania w bazie, a nie w Redisie.

| Co | Kto tak robi | `sojob` |
|---|---|---|
| zadanie i dane w jednej transakcji | [River](https://github.com/riverqueue/river), [Oban](https://github.com/oban-bg/oban), Solid Queue, gdy ma tę samą bazę | tak, `add` to zapytanie do transakcji aplikacji |
| wynik i koniec zadania w jednej transakcji | River (`JobCompleteTx`) | tak, `done` przyjmuje zmiany aplikacji |
| `for update skip locked`: każdy proces bierze inne zadanie i nie czeka na innych | River, Oban, Solid Queue, [pgmq](https://github.com/pgmq/pgmq) | tak |
| spóźniony proces niczego nie zapisze | River, [Absurd](https://github.com/earendil-works/absurd) | tak, przez numer zabrania `claim` |
| aplikacja sama pyta o zadanie | Absurd, pgmq | tak, bo Sowa nie ma typu funkcji |
| 15–25 prób z coraz dłuższą przerwą | River, Oban, [Sidekiq](https://github.com/sidekiq/sidekiq) | 15 prób przez ok. 1,5 doby |
| koniec bez dalszych prób | River (`JobCancel`), Oban (`:cancel`) | `give_up` |
| budzenie przez `LISTEN`/`NOTIFY` | [GoodJob](https://github.com/bensheldon/good_job), [Graphile Worker](https://github.com/graphile/worker) | nie, pytanie co sekundę |

### Decyzja

- **Biblioteka, a nie kompilator.** Według [reguły](#http-w-kompilatorze-czy-w-bibliotece-2027-01-01) wystarczy jej `Tcp`, które dostaje od aplikacji.
- **Kolejka to jedna tabela `sojob_jobs`** w bazie aplikacji. Tylko wtedy zadanie i dane mogą być w jednej transakcji.
- **Pętla jest w aplikacji:** `next`, a potem `done`, `failed` albo `give_up`. Czytający widzi w kodzie, co się dzieje po błędzie.
- **W `background` zadanie bierze `try_next`.** Nie czeka: gdy żadnego nie ma, od razu oddaje `NoJob`. `next` wstrzymałoby tam zatrzymanie serwera.
- **`try_next` oddaje też błąd połączenia**, a `next` go ukrywa, bo pyta dalej samo. W `background` następne pytanie i tak jest po sekundzie, a program może zapisać w logu, że baza nie odpowiada.
- **Rodzaje zadań to warianty** (`SendInvoice(number: Int) | SendReminder(number: Int)`) zapisane w JSON-ie, więc `match` pilnuje, że każdy ma swój kod.
- **Jeden klucz to jedno zadanie, a ponowne `add` nie gubi zmiany.** Gdy zadanie trwa, po zakończeniu uruchamia się jeszcze raz. Koszt: drugie kliknięcie „wyślij” w trakcie wysyłania też uruchamia je drugi raz.
- **`key` i `request` dla obcych serwerów.** Zadanie może wykonać się dwa razy, więc serwer musi rozpoznać powtórkę. `key` służy do rzeczy, które mają się stać raz, a `request` do takich, które się powtarzają.
- **Zadanie, które za każdym razem zabija proces, też ma limit prób.** Liczymy zabrania, a nie zgłoszone błędy.

### Odrzucone

| Wariant | Dlaczego nie |
|---|---|
| ponowne `add` nic nie robi, gdy klucz już jest | gubi zmianę, która przyszła w trakcie pracy. W próbie z 20 kluczami straciło ją 9. Graphile Worker nazywa taki tryb `unsafe_dedupe` |
| ponowne `add` zawsze dodaje drugie zadanie | dwa procesy robiłyby naraz to samo dla jednego klucza |
| rozpoznawanie spóźnionego procesu po numerze próby | `retry` liczy próby od nowa, więc stary proces mógł skończyć cudze zadanie |
| blokady doradcze (advisory locks), jak w GoodJob | trzymają się połączenia i nie działają z PgBouncerem w trybie transakcyjnym |
| zapis każdego kroku, jak w [DBOS](https://github.com/dbos-inc/dbos-transact-py) i [Temporal](https://github.com/temporalio/temporal) | trzeba znać zasady, według których kod po restarcie wznawia się w środku. Kroki da się zrobić przez `add` w `done` |
| `try_next` oddaje `NoJob` także wtedy, gdy baza nie odpowiada | awaria bazy wyglądałaby jak pusta kolejka |
| `next` z limitem czekania, np. `next(db, clock, 0)` | czytający musi wiedzieć, co znaczy `0`, a praca w tle dostałaby niepotrzebny `Clock` |
| w przykładzie pętla w `background` aż do `NoJob` | przy długiej kolejce serwer nie zatrzymałby się, dopóki nie zrobi jej całej. Bez pętli robi jedno zadanie na sekundę, a gdy to za mało, jest osobny proces |
| kolejka jako kolekcja w `src/` aplikacji | każdy program pisałby sam te same zapytania, a o pomyłkę łatwo |

### Otwarte pytania

- **Testy aplikacji.** Atrapa bazy musi znać treść zapytań `sojob`. Czy biblioteka powinna dać gotowe odpowiedzi dla `postgres.fake`?
- **Zadania o stałej porze**, np. codziennie o 6:00, i zadania z opóźnieniem.

## Praca w tle obok serwera (2027-01-02)

**Stan: zrobione.** Reguły: [Praca w tle](design.md#praca-w-tle-background) i [Zatrzymanie serwera](design.md#zatrzymanie-serwera). Przykład: [examples/outbox](../examples/outbox/).

Pytanie brzmiało: co trzeba zrobić, żeby do wysyłki w tle nie była potrzebna kolejka zadań, tak jak w Elixirze? Odpowiedź: serwer musi umieć robić coś obok zapytań i nie przerywać tego w połowie przy wdrożeniu.

### Problem

`web.serve` nigdy się nie kończy, więc program z serwerem nie mógł robić nic poza odpowiadaniem. Każda wysyłka w tle wymagała drugiego programu i kolejki w PostgreSQL. Przy jednym serwerze z SQLite to więcej pracy niż sama wysyłka.

Do tego SIGTERM, czyli zwykłe zatrzymanie przy wdrożeniu, zabijał program od razu. Faktura mogła wyjść, a w bazie nie zostawał po tym ślad.

### Decyzja

```
web.serve(req => handle(req, db), background: () => send_waiting(db, ksef))
```

- **Jedno nowe słowo i jeden nowy zapis:** `background` i lambda bez parametru `() => …`.
- **Wszystko, co serwer robi, widać w jednej linii**, a uprawnienia pracy w tle w jej argumentach.
- **Nadzorca nie jest potrzebny.** W Erlangu wznawia proces, który stracił stan. Tu stan jest w bazie, a każde wywołanie zaczyna od jej przeczytania, więc wznowienie to po prostu następne wywołanie.
- **Przerwa to zawsze sekunda**, tak jak pytanie o zadania w `sojob`. Nie ma czego ustawiać ani szukać w kodzie.
- **Zatrzymanie kończy to, co zaczęte**, w każdym serwerze, także bez `background`.

Co wybrać:

| Sytuacja | Rozwiązanie |
|---|---|
| jeden serwer | `background` i lista rzeczy do wysłania w bazie |
| kilka serwerów z jedną bazą albo ponawianie z coraz dłuższą przerwą | `background` i `sojob.try_next` |
| więcej niż jedno zadanie na sekundę albo zadania, które długo liczą | `sojob.next` w osobnym procesie |
| coś, co wolno zgubić, np. odświeżenie kursów walut | samo `background` |

### Zapis po wysyłce wstrzymuje innych

Serwer pilnuje, żeby dane przeczytane przed czekaniem nie zmieniły się przed zapisem. `all` czyta całą kolekcję, więc gdy po wysyłce jest w niej zapis, cała jest zajęta do końca wywołania. Tak samo działa to w zwykłym zapytaniu, ale w pracy w tle łatwiej na to trafić, bo zaczyna się od „znajdź wszystkie, które czekają”.

Pomiar: obcy serwer odpowiada po 3 s, a w połowie tego czasu przychodzi zapis innej faktury.

| `send_waiting` | Zapis innej faktury |
|---|---|
| bierze z `all` faktury, a po wysyłce zapisuje je w tej samej kolekcji | 2,4 s |
| bierze z `all` listę numerów, a skreśla z niej w tej samej pętli, w której wysyła | 2,4 s |
| bierze z `all` listę numerów, a skreśla z niej na początku następnego wywołania | 0,0006 s |

Odczyty nie czekają w żadnym wariancie. Ostatni wiersz to [examples/outbox](../examples/outbox/impl/outbox.impl.sowa).

### Odrzucone

| Wariant | Dlaczego nie |
|---|---|
| `spawn`, `send`, `receive` | patrz [wyżej](#lekkie-procesy-z-elixira-i-serwer-który-czeka-2027-01-01): z sygnatur nie widać, kto do kogo pisze |
| `web.every(1000, () => …)` przed `web.serve` | druga metoda i liczba, a praca i serwer stoją w dwóch miejscach. Nie widać też, czy działa przed startem serwera |
| `background: _ => …` | `_` nie jest nazwą, a czytający pytałby, co tu przychodzi |
| `background: now => …` z bieżącym czasem | zegar bez uprawnienia `Clock` |
| zwykła nazwa funkcji, `background: send_waiting` | nie ma gdzie podać `db` i `ksef` |
| długość przerwy do ustawienia | jeszcze jedna liczba do zrozumienia. Rzadszą pracę funkcja odróżni sama po czasie zapisanym w bazie |
| następne wywołanie od razu, gdy poprzednie coś zrobiło | przy stałym błędzie zalałoby obcy serwer zapytaniami |
| wynik `Bool`: „jest więcej do zrobienia” | czytający musi wiedzieć, co znaczy `true`. Pętla w funkcji mówi to samo |
| zatrzymanie przerywa `clock.sleep` w pracy w tle | pauza bywa między wysyłką a zapisem, np. przy czekaniu na wynik, więc ślad po wysyłce by zginął |
| ponawianie i liczenie prób w `web.serve` | robi to `sojob`, a proste przypadki ich nie potrzebują |
| luźniejsza ochrona po `all`, np. wpuszczanie zapisu innych kluczy | zepsułaby kod, który liczy coś z całej kolekcji, np. następny numer faktury z długości listy |

### Otwarte pytania

- **Uwaga z `sowa check`**, gdy praca w tle czyta kolekcję przez `all`, a zapisuje w niej po wysyłce. Dziś o tym, że wstrzyma to innych, mówi tylko dokumentacja.
- **Kilka prac w jednym serwerze.** Dziś funkcja w `background` woła je po kolei, więc wolna opóźnia następne.
- **Test zatrzymania.** W `tests/` nie da się go zapisać. Zatrzymanie sprawdzają tylko testy kompilatora.

## Treść żądania w kawałkach i odpowiedź 415 (2027-01-02)

**Stan: zrobione.** Reguły: [Server](../compiler/README.md) i [tabela odpowiedzi](design.md).

Klient, który nie zna z góry długości treści, wysyła ją w kawałkach (`Transfer-Encoding: chunked`). Robi tak np. `fetch` w Node ze strumieniem i `curl -T -`. Serwer odpowiadał na to kodem 411, więc takie programy nie mogły rozmawiać z aplikacją w Sowie.

- **Program nie widzi różnicy.** `req.body` to zawsze cała treść, więc w `src/` ani w `impl/` nic się nie zmienia. Limit 1 MB jest ten sam.
- **Opisy kawałków też mają limit 1 MB.** Przy kawałkach po jednym bajcie opisy są pięć razy dłuższe niż treść, a dopiski po średniku mogą być jeszcze dłuższe.
- **`Content-Length` razem z `chunked` to błąd 400.** Standard pozwala wybrać `chunked`, ale właśnie na tej różnicy między dwoma serwerami polega przemycanie żądań.
- **`UnsupportedMediaType` to kod 415**, czyli treść innego rodzaju, niż program przyjmuje. Rodzaj treści program czyta z nagłówka `content_type` i sam decyduje.

### Odrzucone

- **Serwer sam odpowiada 415, gdy program czyta `req.body as Invoice`, a treść nie jest podpisana jako JSON:** ten sam zapis czyta też formularz, a wiele prostych klientów nie podaje rodzaju treści. Dziś działające programy zaczęłyby odmawiać.
- **Nagłówki po treści w `Request`:** prawie nikt ich nie wysyła, a program nie wiedziałby, czy nagłówek przyszedł przed treścią, czy po niej.

## Większa treść żądania: `max_body_mb` (2027-01-02)

**Stan: propozycja, zrobiona w obu kompilatorach.** Reguły: [Server](design.md#serwer).

Serwer przyjmował najwyżej 1 MB treści i nie dało się tego zmienić. Zdjęcie z telefonu ma zwykle kilka MB, więc program, który przyjmuje zdjęcia, odpowiadał kodem 413. Teraz limit podnosi `max_body_mb` przy serwerze, od 1 do 1024.

- **Domyślnie dalej 1 MB.** Treść czeka w pamięci, więc większy limit pozwala obcej osobie zająć jej więcej. Decyduje o tym człowiek: pole stoi w `sowa.toml`, a `sowa review` pokazuje `treść żądania do 20 MB`.
- **Treść dalej jest w całości w pamięci.** To wystarcza na zdjęcia i dokumenty. Pliki po kilka GB wymagają czytania po kawałku albo zapisu na dysk, a to osobna decyzja.
- **Opisy kawałków dalej mają limit ok. 1 MB**, także przy większym `max_body_mb`. Inaczej obcy program mógłby przysłać mało treści w bardzo wielu kawałkach i zająć dużo więcej pamięci.
- **Limit jest jeden dla całego serwera**, bo serwer czyta treść, zanim program zobaczy adres.

### Odrzucone

| Wariant | Dlaczego nie |
|---|---|
| wyższy limit domyślny | każdy program potrzebowałby więcej pamięci na obce żądania, także ten, który przyjmuje tylko krótkie formularze |
| pole w `[program]` obok `max_memory_mb` | tamte limity może obniżyć gospodarz przez zmienne środowiska, a ten należy do jednego serwera |
| osobny limit dla każdego adresu | w `sowa.toml` powstałaby druga lista adresów obok `handle` |

## Treść żądania jako bajty (2027-01-02)

**Stan: zrobione.** Reguły: [Server](design.md#serwer).

Do aplikacji w Sowie nie dało się przesłać zdjęcia ani PDF-a. Serwer przyjmował tylko treść, która jest poprawnym tekstem, a na każdą inną odpowiadał kodem 400. Teraz program może wpisać w `Request` `body: Bytes` zamiast `body: String`:

```
type Request
  method: Method
  path: String
  headers: Headers
  body: Bytes
```

- **Serwer daje same bajty.** Formularz z plikami (`multipart/form-data`) rozkłada na części biblioteka, np. soweb. Taki kod nie potrzebuje żadnych uprawnień, więc może być w bibliotece i zmieniać się bez nowej wersji języka.
- **Typ jest jeden dla całego programu**, bo serwer czyta treść, zanim program zobaczy adres. Program z plikami robi tekst sam, przez `to_text(req.body)`, i sam odpowiada, gdy to nie jest tekst.
- **Programy z `body: String` działają tak jak dotąd**, razem z kodem 400 dla treści, która nie jest tekstem.
- **Limit 1 MB zostaje domyślny.** Większy ustawia [`max_body_mb`](#większa-treść-żądania-max_body_mb-2027-01-02).

### Odrzucone

| Wariant | Dlaczego nie |
|---|---|
| plik jako pole formularza: `req.body as Upload`, gdzie `Upload` ma pole `file: File` | `as` musiałoby znać nagłówek `content_type`, bo bez niego nie wiadomo, gdzie kończy się część formularza. Język dostałby też na stałe jeden format przesyłania plików |
| lista `req.files` obok `req.body` | drugie miejsce z danymi z tego samego formularza. Serwer czytałby pliki także tam, gdzie program ich nie chce |
| `body: String \| Bytes` i wybór w serwerze | ten sam adres dostawałby raz tekst, a raz bajty, zależnie od tego, co ktoś przyśle |

## Sowa na iPhonie i dotyk (2027-01-02)

**Stan: przyjęte.** `sowa build --target ios`, dotyk i `window.size()` działają i są w [design.md](design.md#okno). Dotyku używa [Tetris](../examples/tetris/), który uruchamia się na prawdziwym iPhonie.

Pytanie brzmiało: czy program w Sowie może być zwykłą aplikacją na iPhone'a, bez HTML-a, JavaScriptu i WebAssembly? Może. Tetris to jeden plik z kodem maszynowym (0,7 MB), a cały jego kod jest w Sowie.

### Jak powstaje aplikacja

Kod maszynowy na iOS i na macOS jest ten sam, bo procesor jest ten sam. `--target ios` robi więc zwykły program z `--native`, zmienia w nim zapisaną platformę, dokłada `Info.plist` i podpisuje. Okno w runtime samo rozpoznaje iPhone'a i zamiast okna macOS otwiera obraz na całym ekranie. Nie trzeba rustc ani projektu w Xcode, ale `codesign` z macOS tak.

### Dotyk

| `Window` | Wynik |
|---|---|
| `touched()` | `List<Int>`: punkty obrazu dotknięte od ostatniego pytania |
| `fingers()` | `List<Int>`: punkty obrazu, na których palce są teraz |

To ta sama para co `pressed()` i `held()`. Liczba jest numerem punktu w liście `pixels`, którą program podał w `show`. Kolumna to `point % width`, a wiersz `point / width`:

```
for point in window.touched()
  pixels = replace_at(pixels, point, 16777215)
```

Mysz z wciśniętym przyciskiem jest jednym palcem, więc ten sam program działa na komputerze, na stronie i na telefonie. Dotknięcie obok obrazu się nie liczy.

| Inny zapis | Dlaczego nie |
|---|---|
| typ `Point(x, y)` | czytelniejszy przy rysowaniu w dwóch wymiarach, ale to nowy typ wbudowany, a `show` i tak liczy punkty po kolei |
| dotyk jako klawisze (`left`, `space`) | runtime musiałby wiedzieć, gdzie program narysował przyciski |
| zdarzenia „początek, ruch, koniec” | trzeba znać ich kolejność i pilnować, który palec jest który |

Człowiek wybrał liczbę zamiast `Point`: nie dodaje pojęcia, a tych samych numerów używa `show`.

### Rozmiar ekranu

Obraz o stałym rozmiarze zostawia na telefonie czarne pasy, bo ma inne proporcje niż ekran. `window.size()` podaje, ile miejsca ma program, więc sam dobiera rozmiar obrazu:

```
fn columns(size: WindowSize) -> Int
  return size.width / 4
```

Rozmiar jest w tych samych punktach, w których okno powiększa obraz: obraz tej wielkości pokaże się 1 do 1.

| Inny zapis | Dlaczego nie |
|---|---|
| `List<Int>` z dwiema liczbami | nie widać, która jest szerokością |
| osobne `width()` i `height()` | między dwoma pytaniami telefon mógł się obrócić |
| typ o nazwie `Size` | zająłby nazwę, której programy chcą dla siebie |

Na telefonie obraz wypełnia całą szerokość albo wysokość, więc powiększenie bywa ułamkowe, np. 4,9 raza. Przy całkowitym gra o szerokości 246 punktów zajmowałaby na iPhonie 82% szerokości. Jedne piksele są przez to o punkt szersze od innych, ale na gęstym ekranie telefonu tego nie widać. Na komputerze okno ma od razu rozmiar obrazu, więc powiększenie zostaje całkowite.

Strona w przeglądarce robi to samo co aplikacja: na telefonie wypełnia całą szerokość albo wysokość, a na komputerze powiększa całkowitą liczbę razy. Liczy przy tym prawdziwe piksele ekranu, nie piksele CSS, bo na telefonie jeden piksel CSS to zwykle 3 na 3 piksele ekranu i całkowite powiększenie zostawiało szerokie czarne pasy.

### Język człowieka

Gra w dwóch językach ma od razu pokazać ten, w którym człowiek używa telefonu. `window.language()` podaje jego kod, np. `pl`.

| Inny zapis | Dlaczego nie |
|---|---|
| razem z krajem, `pl-PL` | każdy program musiałby odciąć kraj, a `== "pl"` po cichu by nie działało |
| lista języków w kolejności z ustawień | prawie każdy program potrzebuje tylko pierwszego |
| osobny zasób | nowe uprawnienie na jeden napis, a pyta o niego tylko program z ekranem |

### Udostępnianie i linki

W grze można ułożyć własną planszę i wysłać ją komuś linkiem. `window.share(text)` wysyła tekst, a `window.opened_link()` podaje link, którym ktoś otworzył program. Ta sama pętla działa w przeglądarce i w aplikacji:

```
link = window.opened_link()
if link != ""
  game = with_shared(game, link)
```

Link jest tu raz, tak jak klawisz w `pressed()`, bo nowy może przyjść także wtedy, gdy program już działa.

| Inny zapis | Dlaczego nie |
|---|---|
| osobne `copy(text)` i `share(text)` | program musiałby wiedzieć, czy działa na telefonie, a człowiekowi chodzi o to samo: wysłać tekst |
| `share` z tytułem i osobnym linkiem | aplikacje różnie je łączą, a link w tekście rozpoznaje każda |
| wynik `share`, np. czy wysłano | Android tego nie mówi, więc program nie mógłby na nim polegać |
| link jako `String?` | pusty tekst nie jest linkiem, więc wystarcza jedno porównanie |
| link w `terminal.args()` | nie pokazałby linku, który przyszedł w trakcie działania |
| początek linku wpisany w `sowa.toml` | drugie miejsce z nazwą projektu |

Przeglądarka pozwala udostępniać dopiero po podniesieniu palca, a program widzi już samo dotknięcie. Dlatego strona trzyma tekst, aż palec się podniesie.

Na Androidzie link otwarty przy działającej aplikacji tworzy jej drugie okno w tym samym procesie. Program jest jeden i przechodzi do nowego okna, a stare znika.

### Pliki na iPhonie

`Files` z `dir = "data"` zapisuje w danych aplikacji, w `Library/Application Support/data`. System nie pozwala pisać nigdzie indziej, a katalogu nikt nie mógłby tam założyć, więc program zakłada go sam. Katalog z projektu nie trafia do aplikacji. Pliki, które mają w niej być od początku, wbudowuje `static`.

| Inny sposób | Dlaczego nie |
|---|---|
| osobny zasób na ustawienia i postęp gry | drugi sposób na to samo, a `to_json` i `as` już zapisują i czytają dowolny typ |
| katalog `Documents` | jest na pliki, które człowiek sam ogląda i przenosi |

### Ikona i `assets/`

Ikona leży w `assets/icon.png`, a `--target ios` i `--target android` same ją znajdują i zmniejszają programem `sips` z macOS. Wpis w `sowa.toml` byłby drugim miejscem z tą samą informacją.

### Otwarte pytania

- **Palce bez tożsamości.** `fingers()` nie mówi, który palec jest który. Przyciskom to wystarcza, a rysowaniu dwoma palcami naraz nie.

### Czego jeszcze nie ma

- **`ExecutableFiles`, `Server` i `Tcp` na iPhonie.** `--target ios` odrzuca je z komunikatem. Programów do uruchomienia aplikacja na iPhonie tworzyć nie może.
- **Podpisu na prawdziwy telefon.** `--target ios` podpisuje tylko „na miejscu”, a iPhone wymaga profilu z konta Apple. Profil i podpis trzeba dziś dołożyć samemu.
- **Próby w App Store.**
- **Linków `https://` otwierających aplikację.** Na iPhonie wymagają płatnego konta Apple, a na obu telefonach pliku na stronie, który potwierdza, że należy do tej samej osoby. Dziś taki link otwiera przeglądarkę, a aplikację otwiera `nazwa-projektu://`.
- **Nazwy aplikacji.** Pod ikoną stoi nazwa projektu, a identyfikator to na razie `app.sowa.NAZWA`.

## Sowa na Androidzie (2027-01-02)

**Stan: przyjęte.** `sowa build --target android` działa. Okno, dotyk, `window.size()` i dźwięk są takie same jak [na iPhonie](#sowa-na-iphonie-i-dotyk-2027-01-02), więc program się nie zmienia. [Tetris](../examples/tetris/) jest sprawdzony w emulatorze, a na prawdziwym telefonie jeszcze nie.

### Jak powstaje aplikacja

Kod maszynowy funkcji z Sowy jest ten sam co z `--native`, bo procesor jest ten sam. Inny jest system: na macOS i iOS runtime woła te same biblioteki, a na Androidzie inne i w innym formacie pliku. Dlatego `sowa` ma w sobie drugi gotowy runtime, zbudowany razem z kompilatorem. `--target android` dopisuje do niego kod programu, a narzędzia z Android SDK robią z tego plik APK. Aplikacja nie ma ani linii w Javie czy Kotlinie: system uruchamia kod maszynowy przez gotową klasę `NativeActivity`.

Budowanie nie potrzebuje rustc, NDK ani Android Studio. Potrzebuje SDK z `build-tools` i platformą 36 albo nowszą oraz Javy, bo bez niej nie działa program podpisujący.

Android 11 to najstarsza wersja, na której aplikacja się zainstaluje. Działa tylko na telefonach z 64-bitowym procesorem ARM, czyli na prawie wszystkich.

### Co robi telefon, a co program

- **Aplikacja w tle stoi.** `show` czeka, aż człowiek do niej wróci, więc gra sama się zatrzymuje.
- **Obrócenie telefonu nie zaczyna programu od nowa.** Zmienia się tylko `window.size()`.
- **Przycisk powrotu zamyka aplikację**, a `pressed()` i `held()` są na Androidzie zawsze puste.
- **Tekst z `Terminal` i błąd programu trafiają do dziennika**: `adb logcat -s sowa`.

### Co odrzuciliśmy

| Inny sposób | Dlaczego nie |
|---|---|
| strona z WebAssembly w aplikacji | działa już w przeglądarce, a celem była aplikacja bez HTML-a i JavaScriptu |
| biblioteka z NDK (`native-activity`, GameActivity) | trzeba by ją pobierać, a potrzebne jest kilkadziesiąt funkcji, które system już ma |
| `rustup target add aarch64-linux-android` i rustc u człowieka | druga ścieżka budowania, wolniejsza i z kolejnym programem do zainstalowania |

### Czego jeszcze nie ma

- **`Files`, `ExecutableFiles`, `Server`, `Tcp`, `Http` i `Db` na Androidzie.** `--target android` odrzuca je z komunikatem. `Http` i `Db` potrzebują bibliotek, których Android nie udostępnia aplikacjom.
- **Podpisu do Google Play.** Aplikacja ma podpis do prób. Sklep wymaga własnego klucza i formatu AAB zamiast APK.
- **Budowania poza macOS na Apple Silicon.** Własny kompilator Sowy działa na razie tylko tam.
