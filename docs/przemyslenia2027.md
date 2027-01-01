# Przemyślenia 2027

Dalszy ciąg [przemyslenia.md](przemyslenia.md). To, co opisane tu jako propozycja, nie jest jeszcze częścią języka.

## Lekkie procesy z Elixira i serwer, który czeka (2027-01-01)

**Stan: propozycja, do decyzji człowieka.** Rozwija punkt 3 planu z sekcji [Wątki](przemyslenia.md#wątki-2026-12-31): „Serwer, który obsługuje inne zapytania, gdy jedno czeka na `Http`”.

Pytanie brzmiało: czy warto wziąć z Elixira lekkie procesy? Odpowiedź: warto wziąć to, że czekanie jednego zapytania nie zatrzymuje reszty. Samych procesów w języku nie.

### Problem

Serwer obsługuje zapytania po jednym, a `Http` i `Mailer` wstrzymują cały program. Próba: jedno zapytanie czeka 2 s na obcy serwer, a 0,2 s po nim przychodzi zwykłe zapytanie o stronę.

| Zwykłe zapytanie | Czas |
|---|---|
| gdy nic innego się nie dzieje | 0,001–0,002 s |
| gdy inne czeka na obcy serwer | 1,8 s |

Jeden wolny obcy serwer zatrzymuje więc stronę wszystkim. `Http` czeka najwyżej 10 s, a `Mailer` 20 s. `threads.map` tu nie pomaga, bo przyspiesza zapytania wewnątrz jednej obsługi.

### Co dają procesy w Elixirze

| Cecha | Czy Sowa jej potrzebuje |
|---|---|
| Czekanie jednego procesu nie wstrzymuje innych | tak, to jest opisany wyżej problem |
| Długie liczenie nie wstrzymuje innych | rzadziej. Lekkie wątki tego nie dadzą, bo oddają procesor tylko wtedy, gdy czekają |
| Błąd kończy jeden proces | już jest: błąd programu kończy tylko jedno zapytanie |
| Procesy nie mają wspólnej pamięci | już jest: wartości się nie zmieniają, a zmienne nie przeżywają zapytania |
| Stan w pamięci procesu i nadzorca, który wznawia proces | na razie nie: stan aplikacji jest w jej bazie i przeżywa restart |

### Stan jest w bazie aplikacji

Sowa nie ma własnej, wspólnej bazy. Aplikacja ma bazę tylko wtedy, gdy wpisze ją w `[resources]`, np. `db = { type = "Db", url = "sqlite:todos.db" }`, i każda ma swój plik. Nazwy kolekcji i typy wartości wybiera aplikacja. W pliku SQLite wszystkie kolekcje leżą w jednej tabeli `sowa_kv` (kolekcja, klucz, wartość), ale w kodzie tej tabeli nie widać.

### Propozycja

1. **Lekkie wątki ukryte w runtime.** Gdy zapytanie czeka na `Http` albo `Mailer`, serwer bierze następne. Kod wygląda tak samo jak dziś, bez `async` i `await`. Osobne stosy i przełączanie między nimi ma już `threads.map`. Wszystko działa dalej w jednym wątku systemu, więc wartości nie potrzebują blokad.
2. **Zadania w tle zapisane w bazie.** Wysłanie e-maila albo faktury nie musi trzymać przeglądarki. Zadanie zapisuje się razem z danymi, przeżywa restart i jest ponawiane. To coś innego niż `threads.start` z planu, które kończy się razem z funkcją. Ponawianie wymaga, żeby druga strona rozpoznała powtórkę, bo inaczej drugie `post` wystawi drugą fakturę.
3. **Liczenie zapytań na wielu rdzeniach.** Na końcu i tylko wtedy, gdy pokaże to pomiar: liczniki odwołań działają dziś w jednym wątku.

### Co z gwarancją „między `get` a `save` nikt nie wejdzie”

Dziś [nie wejdzie inne zapytanie](zalozenia.md#serwer). Po punkcie 1 mogłoby wejść tam, gdzie program czeka:

```
invoice = find_invoice(number, db)
ksef.post("/invoices", body)      // tu może wejść inne zapytanie
db.save("invoices", …)            // może nadpisać jego zmianę
```

Są dwa różne kłopoty:

- **Nadpisana zmiana.** `save` zapisuje fakturę odczytaną przed czekaniem.
- **Podwójna wysyłka.** W [fakturownia_web](../examples/fakturownia_web/) `post_ksef` sprawdza, czy faktura jest już wysłana, a komentarz obiecuje: „drugi klik niczego nie wysyła”. Drugi klik w trakcie czekania zobaczyłby fakturę jeszcze niewysłaną i wysłałby ją drugi raz.

| Wariant | Ocena |
|---|---|
| **A. W czasie czekania przechodzą tylko zapytania, które czytają** | **proponowany pierwszy krok.** Zapytanie, które chce coś zapisać albo wysłać, czeka na koniec poprzedniego i zaczyna od nowa. Podwójnej wysyłki i nadpisania nie ma, a człowiek nie uczy się żadnej reguły. Koszt: zapisy i wysyłki dalej idą po jednym |
| **B. Wchodzi każde zapytanie, a kompilator pilnuje reguły** | możliwy drugi krok. Gwarancja brzmi: **między wywołaniami na zewnątrz nikt się nie wtrąci**. Zapis danych odczytanych przed `Http` to błąd kompilacji: trzeba je odczytać jeszcze raz, w transakcji. Ta reguła chroni przed nadpisaniem, ale **nie przed podwójną wysyłką**. Na to trzeba przed wysłaniem zapisać np. stan „wysyłana” |
| C. Wchodzi każde zapytanie, bez sprawdzania | odrzucone: wyścig, którego z kodu nie widać |

Zaczynanie od nowa w wariancie A jest możliwe, bo zapytanie nie zostawiło jeszcze śladu. Tak samo działa już [wspólny zapis](przemyslenia.md#inne-decyzje). Strony będą się otwierać w czasie czekania, a to najczęstszy przypadek. Wariant B warto robić dopiero wtedy, gdy zapisy czekające na siebie okażą się kłopotem w prawdziwej aplikacji, a zadania w tle go nie usuną.

Jedno zmieni się także w wariancie A. Gdy zapytanie zapisze coś przed `Http`, a resztę po nim, inne zapytanie przeczyta stan pośredni.

### Odrzucone

- **Procesy w języku (`spawn`, `send`, `receive`):** żeby przeczytać taki kod, trzeba wiedzieć, kto do kogo wysyła, w jakiej kolejności i co czeka w skrzynce. Tego nie widać w sygnaturach.
- **Nadzorcy i stan w pamięci procesu:** po restarcie stan znika albo trzeba go odtworzyć, więc i tak potrzebna jest baza. Wraca to do rozważenia przy połączeniach otwartych na stałe, np. czacie. Wcześniejszy szkic `process … supervised` jest w [przemyslenia.md](przemyslenia.md#szkice-na-później).
- **`async` i `await`:** dzielą funkcje na dwa rodzaje, a czytelnik musi wiedzieć, który jest który ([Wątki](przemyslenia.md#wątki-2026-12-31)).
- **Cały program w wielu wątkach albo procesach:** `get` i `save` bez transakcji dawałyby wyścigi, których z kodu nie widać.

### Otwarte pytania

- **`Http` w `db.transaction`.** Dziś wolno. W próbie transakcja czekała 2 s na obcy serwer i przez ten czas inny program nie mógł nic zapisać w bazie (`database is locked`). Czy kompilator ma tego zabronić? Przy lekkich wątkach chyba musi.
- **Limity.** Ile zapytań może czekać naraz i co dostaje następne: 503 czy miejsce w kolejce? Stos w `threads.map` rezerwuje 256 MB adresów (pamięć zajmuje tylko to, czego dotknie), a zadań jest najwyżej 16. Serwer potrzebuje innych liczb.
- **`Mailer`.** Przełączanie w `threads.map` obejmuje tylko `Http`.
- **`sowa run` i `--native`.** `threads.map` liczy tam po kolei. Czy serwer też może, skoro różni się tylko czas odpowiedzi?
- **Testy.** Jak w `tests/` zapisać „drugi klik w czasie wysyłki”?
- **Zadania w tle.** Jak wyglądają w kodzie? Czy kolejka jest zwykłą kolekcją aplikacji, którą widać w `src/`, czy Sowa trzyma ją sama?

### Po czym poznać, że działa

- Próba z początku: zwykłe zapytanie w czasie czekania trwa kilka milisekund zamiast 1,8 s.
- Dwa kliknięcia „wyślij do KSeF” w tej samej chwili dają jedną wysyłkę.
- Program, który nie używa `Http`, nie zwalnia.
