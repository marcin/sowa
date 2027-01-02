# Założenia

## Zasada nadrzędna

Agent pisze, człowiek zatwierdza. Człowiek zatwierdza specyfikację: typy, sygnatury z uprawnieniami, opisy i przykłady. Robi to raz, gdy całość już działa, a kodu nie czyta: ciała funkcji leżą osobno, w `impl/`, i pilnują ich kompilator, testy i uprawnienia (zob. [Specyfikacja i kod](#specyfikacja-i-kod) i [Zatwierdzanie](#zatwierdzanie)). Z tego wynika reszta:

1. **Jak najmniej wiedzy do przeczytania.** Kod ma być zrozumiały dla kogoś, kto zna tylko podstawy: operatory, `if`, `return`, wywołania funkcji. Każda rzecz, którą trzeba sprawdzić w dokumentacji, to koszt.
2. **Dłuższe i oczywiste wygrywa z krótkim i sprytnym.** Agentowi nie przeszkadza pisanie więcej, a recenzentowi przeszkadza zgadywanie.
3. **Rygorystyczne granice, swobodne wnętrze.** Sygnatury, warunki na typach, uprawnienia i błędy są jawne i sprawdzane. To one są recenzowane, i tylko one. Ciało funkcji może być żmudne, bo kompilator pilnuje zgodności z sygnaturą.
4. **Jeden sposób na jedną rzecz.** Mała, stabilna semantyka, bez makr i bez „magii” (monkey-patching, `method_missing`, otwarte klasy, ukryte hooki, globalny stan).
5. **Znajoma składnia, nowa semantyka.** Składnia ma przypominać to, co ludzie i modele już znają (Rust, TypeScript, Ruby). Nowość jest w tym, co kompilator sprawdza.
6. **Sprawdzanie w kompilacji.** Tam, gdzie się da, błąd ma wyjść przed uruchomieniem, a nie na produkcji.

## Składnia (ustalona)

Pełna gramatyka, z wcięciami i pierwszeństwem operatorów, jest w [grammar.md](grammar.md).

### Funkcje

Słowo kluczowe to `fn`. Zawsze jawne typy parametrów i wyniku. Zawsze jawne `return`, bez niejawnego zwracania ostatniego wyrażenia.

```
fn apply_discount(total: Money, pct: Percent) -> Money
  return total - total * pct / 100
```

Jeśli funkcja ma `->`, każda droga przez nią kończy się `return`. Droga bez `return` to błąd kompilacji:

```
fn discount(total: Money) -> Money
  if total > 100         // błąd: gdy warunek nie jest spełniony, nie ma `return`
    return total / 10

fn twice(n: Int) -> Int
  n * 2                  // błąd: wynik tej linii ginie
```

Tak samo kończy się blok w lambdzie, która ma coś zwrócić, np. w `map` i `filter`, oraz blok po `or`. Po `while true` nie trzeba nic dopisywać, bo z tej pętli wychodzi tylko `return`.

Warunek w osobnej linii funkcji, np. `total > 0`, to błąd kompilacji, bo jego wynik ginie. Trzeba go zwrócić przez `return` albo użyć w `if`. W `test` i w `example` na kilka linii taka linia jest [sprawdzeniem](#test-z-kilku-kroków-test).

### Typy z warunkami

W nawiasie za typem piszesz zwykły warunek. Sprawdzana wartość zawsze nazywa się **`value`**.

```
type Price    = Money(value > 0)
type Percent  = Int(value >= 0 && value <= 100)
type NonEmpty = List(len(value) > 0)
type Even     = Int(value % 2 == 0)
type Valid    = Order(value.total > 0 && len(value.items) > 0)
```

Reguły:

- W warunku typu `value` zawsze oznacza sprawdzaną wartość. Poza warunkiem to zwykła nazwa, więc parametr, pole i zmienna mogą się tak nazywać.
- Gdy w tym miejscu widać też parametr albo zmienną `value`, warunek z `value` jest błędem. Kompilator nie zgaduje, o którą wartość chodzi: `fn pick(value: Int, top: Int(value >= 0))` wymaga innej nazwy pierwszego parametru. Sam parametr może się tak nazywać, bo w swoim typie jeszcze nie jest widoczny: `fn read(value: Int(value >= 0))`.
- Sprawdzanej wartości nie można nazwać inaczej: `Int(n => n % 2 == 0)` i dawne `Int(α % 2 == 0)` to błędy kompilacji ([dlaczego nie własna nazwa](rationale-2027.md#w-warunku-typu-tylko-value-2027-01-01), [dlaczego nie `α`](rationale-2027.md#value-zamiast-α-w-warunkach-typów-2027-01-01)).
- W warunkach używamy zwykłych operatorów i `&&`, w kolejności jak na osi liczbowej: `value >= 0 && value <= 100`.
- Nie ma zapisu łańcuchowego `0 <= value <= 100`, bo w C, Javie i JS znaczy on co innego.
- Nie ma zakresów `0..100`, bo w różnych językach inaczej traktują górną granicę.
- Nie ma predykatów typu `.positive?` czy `.between?`. Piszemy `value > 0`.

Warunek można napisać bezpośrednio przy parametrze i może on odwoływać się do wcześniejszych parametrów:

```
fn slice(list: List, start: Int(value >= 0), end: Int(value > start)) -> List
```

#### Warunek wyniku

Warunek można też napisać przy typie wyniku. `value` oznacza wtedy wynik, a warunek może odwoływać się do parametrów:

```
fn apply_discount(total: Money(value >= 0), pct: Percent) -> Money(value <= total)

fn totals(lines: List<Line>(len(value) > 0), discount: Percent) -> Totals(value.gross == value.net + value.vat)

fn issue_invoice(form: InvoiceForm, db: Db, clock: Clock) -> Invoice(value.status == Issued) | IssueError
```

Przy wyniku z błędami warunek dotyczy tylko wariantu, przy którym stoi. Nie ma osobnego słowa `ensures`: warunek wyniku zapisuje się tak samo jak warunek parametru.

Kompilator próbuje udowodnić warunek wyniku przy każdym `return`. Jeśli nie umie, np. gdy wynik liczy pętla, wstawia sprawdzenie w runtime. `sowa review` pokazuje, które warunki są udowodnione, a które tylko sprawdzane. Niespełniony warunek wyniku to błąd programu, a nie wariant w typie wyniku, bo oznacza błąd w kodzie, a nie w danych.

`sowa test` wywołuje też każdą funkcję ze `src/`, która ma warunek w wyniku i nie ma uprawnień, na 10 zestawach parametrów. Trzy pierwsze są skrajne: najmniejsze wartości (0, pusta lista, dolna granica z typu), ujemne i największe. Pozostałe są losowe. Nie trzeba do tego pisać żadnego testu. Tak wychodzi na jaw również zbyt szeroki typ parametru. Z `total: Money` warunek `value <= total` byłby fałszywy, bo rabat od kwoty ujemnej ją zwiększa:

```
BŁĄD src/discount.sowa:3: warunek wyniku apply_discount
    przypadek 2 z 10:
    total = -1.00
    pct = 25
    błąd programu: apply_discount: wynik: -0.75 nie jest Money(value <= total) (warunek)
    te dane pasują do typów parametrów: popraw kod albo zawęź typ parametru
```

Inną liczbę zestawów podaje się w poleceniu, np. `sowa test --cases 100`, albo na stałe w `sowa.toml`. Parametr polecenia jest ważniejszy:

```toml
[test]
cases = 50   # zestawów parametrów na każdy warunek wyniku, domyślnie 10
```

`property` i `proof` zawsze dostają co najmniej 100 zestawów, bo ktoś je napisał po to, żeby je sprawdzać. Mniejsze `cases` ich nie osłabia, a większe zwiększa też ich liczbę. Dane są przy każdym uruchomieniu te same, więc ponowne `sowa test` nie znajdzie nic nowego. Żeby szukać dalej, trzeba zwiększyć liczbę.

### Warianty

Typ może mieć kilka wariantów, oddzielonych `|`. Wariant bez danych to sama nazwa, a wariant z danymi ma w nawiasie pola, zawsze z nazwami:

```
type InvoiceStatus = Issued | SentToKsef(reference: KsefReference, sent_at: DateTime)

type Route = InvoiceList | NewInvoice | CreateInvoice
  | ShowInvoice(number: InvoiceNumber) | SendToKsef(number: InvoiceNumber) | UnknownPath

type KsefError = KsefRejected(reason: String) | KsefUnavailable
```

Wartość tworzy się jak rekord, z nazwanymi polami: `ShowInvoice(number: "FV/2026/0042")`. Każde pole musi dostać wartość swojego typu, tak samo w `with`. Gdy zmienna może być jednym z kilku wariantów, wartość w `with` musi pasować do tego pola w którymś z nich. Wariant bez danych to sama nazwa: `Issued`. Długą listę wariantów łamie się przed `|`.

W `match` gałąź wariantu nadaje nazwę całej wartości, a pola czyta się przez kropkę:

```
match route(req.method, req.path)
  ShowInvoice r => return get_invoice(r.number, db)
  SendToKsef r  => return post_ksef(r.number, db, clock, ksef)
  UnknownPath   => return NotFound(body: not_found_page())
  ...
```

Reguły:

- **Pola mają nazwy.** Nie ma pól bez nazw, jak `ShowInvoice(String)` w Ruście. `SentToKsef("KSEF-1", now)` nic nie mówi recenzentowi, a `SentToKsef(reference: "KSEF-1", sent_at: now)` tak.
- **Nazwę pomija się, gdy gałąź jej nie używa:** `SentToKsef => return "w KSeF"`. Nieużywana nazwa to błąd, tak jak przy zmiennych.
- **Gałąź może mieć blok.** Pod `=>` stoi wtedy blok z wcięciem, zakończony `return`, tak jak po `or`.
- **Nie ma rozkładania na pola w `match`.** Zamiast `ShowInvoice(number: n) =>` jest `ShowInvoice r =>` i `r.number`. To ten sam zapis co przy rekordach i błędach (`Receipt r => return r`).
- **Pola mogą mieć warunki**, tak jak parametry: `Redirect(to: String(starts_with(value, "/")))` nie przepuści przekierowania na inną domenę. Adres `//inny.example`, który wygląda jak ścieżka, a prowadzi na inną stronę, [odrzuca serwer](#serwer).
- **Warunek może dotyczyć wariantu.** Dla wariantu bez danych wystarczy `==`: `Invoice(value.status == Issued)`. Dla wariantu z danymi jest `is`: `Invoice(value.status is SentToKsef)`, tak jak w `if input is not Percent`.
- **Nazwa wariantu jest unikalna w projekcie, a gdy `src/` ma [katalogi](#katalogi-w-src), to w katalogu.** Tworzenie wartości i `match` używają samej nazwy, bez `Route.`, więc dwa typy z wariantem `NotFound` to błąd kompilacji.
- **Błędy to też warianty**, więc mogą nieść dane: `KsefRejected(reason: String)`.
- **Gałąź może objąć całą unię, jeśli ta ma nazwę.** `IssueError e => ...` obsługuje wszystkie warianty `IssueError`. Nowy wariant w `IssueError` nie psuje tej gałęzi, ale psuje każdy `match`, który rozpisuje jego warianty, np. w funkcji z komunikatami dla użytkownika.
- **`as` zawęża unię.** `invoice = find_invoice(number, db) as Invoice or return NotFound(...)` zostawia tylko wariant `Invoice`, a `invoice as Invoice(value.status == Issued) or ...` sprawdza przy tym warunek.

### Zmienne: bez `let`, z `var`

Domyślnie każda nazwa jest niezmienna i nie ma słowa kluczowego. Tylko zmienne, które się zmieniają, oznacza się `var`.

```
pct = input as Percent or return InvalidDiscount
amount = apply_discount(total, pct)

var total = 0
for item in items
  total = total + item.price
```

Reguły:

- `nazwa = wartość` tworzy nową, niezmienną nazwę.
- `var nazwa = wartość` tworzy zmienną, którą później można nadpisać przez `nazwa = ...`.
- Nadpisanie nazwy bez `var` to błąd: „total jest niezmienne, użyj var”.
- Nie ma przesłaniania nazw. Nie można ponownie użyć nazwy, która jest już w zasięgu, np. parametru. Trzeba wybrać nową, opisową nazwę (`clean = trim(input)`).
- Nieużywana nazwa to błąd, więc literówki (`totl = total + 1`) wychodzą przy kompilacji.

Najczęstszy przypadek, czyli stała, nie ma żadnego słowa kluczowego. `var` pojawia się rzadko i od razu mówi recenzentowi, że ta wartość się zmienia.

### Zamiana wartości: `as ... or`

Zwykła wartość staje się typem z warunkiem przez `as`. Jeśli warunek nie jest spełniony, wykonuje się to, co stoi po `or`. Czyta się jak zdanie: „zamień na Percent albo zwróć InvalidDiscount”. `as` sprawdza wartość, ale jej nie przelicza: tekst na liczbę zamienia `parse_int`, a na datę `parse_date`, więc `text as Int` i `text as Date` to błędy kompilacji. Wyjątkiem są rekord, lista i słownik, bo `body as Config` i `body as List<Task>` czytają tekst: [Dane z zewnątrz](#dane-z-zewnątrz-json-i-formularz).

```
pct = input as Percent or return InvalidDiscount
```

Po `or` może stać:

- `return` z błędem, jak wyżej,
- wartość domyślna tego samego typu: `pct = input as Percent or 0`,
- blok z wcięciem, gdy trzeba zrobić coś więcej. Blok musi kończyć się `return`:

```
pct = input as Percent or
  log("zły rabat: " + input)
  return InvalidDiscount
```

`or` jest wolne, bo w warunkach logicznych używamy `&&` i `||`. `or` nie zastępuje `||`: stoi tylko po `as`. Po `or` stoi jedna wartość, a działanie wymaga nawiasu, żeby było widać, co do czego należy: `(get(m, k) as Int or 0) + 1` albo `get(m, k) as Int or (0 + 1)`. Bez nawiasu `sowa check` zgłasza błąd i podaje oba zapisy.

Zamiast `as ... or` można też użyć zwykłego `if` z `is`:

```
if input is not Percent
  return InvalidDiscount
pct = input as Percent
```

`sowa check` sprawdza warunek wszędzie tam, gdzie wartość wchodzi w typ z warunkiem: w argumencie funkcji, w polu rekordu i wariantu (także w `with`) i w wyniku. Sprawdzenie przez `as` albo `if` wystarczy, żeby kompilator wiedział, że warunek zachodzi:

```
fn discount(price: Money(value >= 0), pct: Percent) -> Money(value <= price)

discount(200, 150)      // błąd: discount ma parametr pct: Percent, a 150 nigdy nie pasuje
discount(200, n)        // uwaga: discount ma parametr pct: Percent, a nie wiadomo, czy n pasuje
if n >= 0 && n <= 100
  discount(200, n)      // w porządku
```

- **Błąd** jest wtedy, gdy wartość nigdy nie spełnia warunku. Program przerwałby się w tym miejscu za każdym razem.
- **Uwaga** jest wtedy, gdy kompilator nie wie, czy warunek zachodzi. Program się zbuduje, a warunku pilnuje przy każdym wywołaniu. Uwagę usuwa `as … or` albo `if`, a czasem zawężenie typu parametru, z którego ta wartość pochodzi.
- Przy wyniku jest tylko błąd. Wyniki, których nie udało się udowodnić, pokazuje `sowa review`.

Warunek w typie parametru może używać wcześniejszych parametrów, np. `fn between(low: Int, high: Int(value >= low))`. Własnej nazwy parametru ani późniejszych w nim nie ma: wartość, której dotyczy, to zawsze `value`.

O tekście spoza programu, np. z `body as Config`, mówi osobna sekcja: [Dane z zewnątrz](#dane-z-zewnątrz-json-i-formularz).

### Dane z zewnątrz: JSON i formularz

`body as Task` czyta rekord z tekstu. Tekst, który zaczyna się od `{` albo `[`, to JSON. Każdy inny to dane formularza, np. `title=a&done=true`. Tak samo zapisana jest część adresu po `?`.

Lista i słownik też mogą być całą treścią. NBP podaje kursy jako `[{"effectiveDate":"2026-12-30","rates":[…]}]`:

```
type RateTable
  effectiveDate: Date
  rates: List<Rate>

tables = body as List<RateTable> or return StrangeAnswer
```

- **Dane, które nie pasują do typu, dają to, co stoi po `or`.** Tak działa niepoprawny JSON, brak pola i niespełniony warunek. Pola, których nie ma w typie, są pomijane.
- **Liczba w cudzysłowie to w JSON-ie tekst**, więc `{"order": "5"}` nie pasuje do `order: Int`. W formularzu wszystko jest tekstem, więc tam `order=5` pasuje. Kwotę (`Money`) wolno wziąć w cudzysłów także w JSON-ie, bo tak zapisuje ją wiele serwerów.
- **Niepusty tekst bez `=` nie jest formularzem** i nie pasuje do żadnego rekordu. Pusty tekst to formularz bez żadnego pola.
- **Listę i słownik czyta się tylko z JSON-a**: listę z `[...]`, a słownik z `{...}`. Pusty tekst, formularz ani `{}` nie dają pustej listy, więc odpowiedź z błędem nie wygląda jak brak danych. Pole z listą też czyta się w JSON-ie tylko z `[...]`.
- **Pole z listą musi być w JSON-ie**, nawet gdy lista jest pusta. Gdy serwer je wtedy pomija, mówi o tym typ: `results: List<Place> | NoField`. W formularzu brak takiego pola to pusta lista, bo inaczej nie da się jej tam zapisać.
- **JSON i formularz mogą mieć najwyżej 1000 poziomów zagnieżdżenia.** Głębsze nie pasują do żadnego typu.

### Brak wartości: `NoValue`

W Sowie nie ma `null`. Pole, które może być puste, mówi to w typie wbudowanym wariantem `NoValue`:

```
type Task
  title: String
  deadline: String | NoValue

fn deadline_text(task: Task) -> String
  return task.deadline as String or "bez terminu"
```

To zwykły wariant, więc obsługuje go też `match`:

```
match task.deadline
  String d => return d
  NoValue  => return "bez terminu"
```

- **Z JSON-a** (`body as Task`) `NoValue` powstaje z `null` i z brakującego pola, a w formularzu z brakującego pola. Tylko tam, gdzie typ go dopuszcza: `null` albo brak pola `title` znaczy, że dane nie pasują do `Task`.
- **Pusty tekst to nie `NoValue`.** `"deadline": ""` daje `""`, także z formularza.
- **Do JSON-a** (`to_json`, baza) `NoValue` zapisuje się jako `null`.
- **Konstruktor podaje każde pole**, więc pisze się `Task(title: "a", deadline: NoValue)`.
- **`NoValue` jest dla danych z zewnątrz.** Gdy brak ma w programie swoje znaczenie, np. jako wynik funkcji, lepsza jest własna nazwa: `Invoice | NoInvoice`.
- **Literówka w nazwie takiego pola** nie daje błędu, tylko zawsze `NoValue`. Dlatego w `src/` powinien stać przykład na prawdziwej odpowiedzi serwera, w której to pole ma wartość.

#### Pole, którego nie podano: `NoField`

Gdy ktoś z zewnątrz zmienia dane, trzeba odróżnić „usuń termin” od „terminu nie ruszaj”. W pierwszym przypadku pole ma `null`, a w drugim nie ma go wcale. Służy do tego drugi wbudowany wariant, `NoField`:

```
type TaskPatch
  title: String | NoField
  deadline: String | NoValue | NoField

match patch.deadline
  String day => return task with deadline: day
  NoValue    => return task with deadline: NoValue
  NoField    => return task
```

- **`NoField` to tylko brak pola.** `{"title": null}` nie pasuje do `title: String | NoField`. Przy `T | NoValue | NoField` `null` daje `NoValue`, a brak pola `NoField`. W formularzu nie ma `null`, więc zostaje sam brak pola.
- **Do JSON-a takie pole nie trafia.** `to_json(TaskPatch(title: "a", deadline: NoField))` to `{"title":"a"}`.
- **Najpierw wybór, potem sprawdzenie.** Wartość z zewnątrz trzeba sprawdzić dopiero po wybraniu między nową a starą:

```
title = (patch.title as String or task.title) as Title or return InvalidTitle
```

Krótsze `patch.title as Title or task.title` też się kompiluje, ale pusty tytuł nie pasuje do `Title`, więc po cichu zostałby stary.

### Liczby: `Int`, `Float`, `Money`

| Typ | Co to jest | Przykład |
|---|---|---|
| `Int` | liczba całkowita, do ±2⁵³; `/` dzieli całkowicie | `7 / 2 == 3` |
| `Float` | liczba zmiennoprzecinkowa (64 bity): średnie, pomiary, geometria | `7.0 / 2 == 3.5` |
| `Money` | dokładna liczba dziesiętna: kwoty | `net * 0.23` bez błędu zaokrąglenia |

`42` to `Int`. Liczba z kropką bierze typ z miejsca, w którym stoi, a gdy miejsce go nie określa, jest `Float`:

```
half = 0.5                   // Float

fn vat(net: Money) -> Money
  return net * 0.23          // Money, bo net to Money
```

Reguły:

- **`Money` i `Float` się nie mieszają.** `price * rate` z `rate: Float` to błąd kompilacji, bo `Float` zaokrągla i kwota mogłaby po cichu zgubić grosz. Zamienia się jawnie: `to_money(rate, 2)` podaje liczbę miejsc, a `to_float(price)` porzuca dokładność.
- **`Int` pasuje tam, gdzie `Float` albo `Money`.** `price * 2` i `Stats(low: 10, …)` nie wymagają zamiany.
- **Do zmiennej, listy i słownika z `Float` albo `Money` `Int` wchodzi tylko przez `to_float(n)` albo `to_money(n, 2)`.** Pisze się `x = to_money(n, 2)`, `[to_float(n), 0.5]`, `xs + [to_float(n)]` i `put(m, k, to_money(n, 2))`. Inaczej liczba zostałaby `Int` i dzielenie jej przez `Int` ucinałoby ułamek, więc `sowa check` zgłasza błąd. Literał sam bierze typ z miejsca: `[3, 0.5]` to `[3.0, 0.5]`, a `x = 3` w zmiennej z `Money` to kwota 3,00. Dotyczy to też pierwszej wartości: `var sum = 0`, do której pętla dodaje kwoty, od początku trzyma `Money`, a `var x = n`, które potem dostaje kwotę, to błąd z podpowiedzią `zacznij od to_money(n, 2)`. Lista, która ma trzymać oba typy, mówi to w typie: `List<Num>`, gdzie `type Num = Int | Float`. Literał zostaje w niej sobą: w `List<Int | Money>` lista `[1, price]` zaczyna się od `Int` 1, a nie od kwoty 1,00. Tak samo działają słownik i `replace_at`.
- **Nie ma `NaN` ani nieskończoności.** Dzielenie przez zero i wynik poza zakresem to błąd programu, tak jak przy `Int`.
- **`to_string` nie używa wykładnika** i daje najkrótszy zapis: `3.0` to `3`, a `0.1 + 0.2` w `Float` to `0.30000000000000004`. Do podanej liczby miejsc zaokrągla `round(x, 2)`, połówki od zera.
- **`min(a, b)` i `max(a, b)`** dają mniejszą i większą z dwóch liczb. `Int` obok kwoty albo `Float` zamienia się tak jak przy `+`, więc przy cenie 2,50 `max(price, 3) / 4` to 0,75, a nie 0. `Money` z `Float` to błąd kompilacji. Największą liczbę z listy znajduje pętla z `best = max(best, x)`.
- **Tekst na datę** zamienia `parse_date`. Przyjmuje `RRRR-MM-DD` i zwraca `Date | NotADate`, także dla dnia, którego nie ma w kalendarzu (`2023-02-29`). Dni dodaje i odejmuje biblioteka [`time`](https://github.com/sowalang/time), a `+` i `-` na datach to błąd kompilacji.
- **Tekst na liczbę** zamieniają `parse_int`, `parse_float` i `parse_money`. Zwracają liczbę albo `NotANumber`, także gdy liczba jest poza zakresem, więc `n = try parse_int(text)` przekazuje błąd wyżej (zob. [Błędy](#błędy)).
- **Tekst na listę liczb** zamienia `parse_ints`: `parse_ints("3 10\n-7")` to `[3, 10, -7]`. Liczby całkowite rozdzielają odstępy i końce wierszy. Pusty tekst daje `[]`, a gdy choć jedno słowo nie jest taką liczbą, wynik to `NotANumber`.

### Listy: `map`, `filter`, `reverse`

Lista ma trzy metody. Każda zwraca nową listę:

| Metoda | Co zwraca |
|---|---|
| `xs.map(x => x * 2)` | wynik lambdy dla każdego elementu |
| `xs.filter(x => x > 0)` | elementy, dla których lambda daje `true` |
| `xs.reverse()` | te same elementy od ostatniego do pierwszego |

Reszta to zwykłe funkcje, np. `len(xs)`, `sum(xs)` i `sort_by(xs, x => x.name)`.

Lambdę przyjmuje tylko to, co ją wywołuje: `map`, `filter`, `sort_by`, `group_by`, `threads.map`, `db.transaction` i `web.serve`. Można ją też trzymać w zmiennej i na liście. Lambda bez parametru, `() => …`, działa tylko jako [`background`](#praca-w-tle-background) w `web.serve`. Lambda w miejscu zwykłej wartości, np. `twice(x => x + 1)` przy `fn twice(n: Int)`, to błąd kompilacji. Tak samo zwykła wartość w miejscu lambdy, np. `xs.map(3)`.

### Listy: zmiana elementu

`replace_at(xs, i, x)` zwraca listę, w której element o indeksie `i` to `x`. Indeksy liczą się od 0, tak jak w `at(xs, i)`:

```
type Image
  width: Int
  pixels: List<Int>

fn paint(image: Image, x: Int, y: Int, color: Int) -> Image
  return image with pixels: replace_at(image.pixels, y * image.width + x, color)
```

Reguły:

- **Lista jest wartością.** `replace_at` jej nie zmienia, tylko zwraca nową, więc pisze się `xs = replace_at(xs, i, x)`. Wywołanie bez przypisania to błąd kompilacji. Runtime zmienia listę w miejscu, gdy nikt inny jej nie używa, i nie kopiuje całości. Dotyczy to też listy w polu rekordu, jak w `paint`.
- **Indeks poza listą to błąd programu**, tak jak w `at`. `replace_at` nie wydłuża listy; element na końcu dodaje `xs + [x]`.
- **Element musi pasować do listy.** `replace_at(xs, 0, "a")` przy `xs: List<Int>` to błąd kompilacji.
- **Siatkę najszybciej trzyma jedna lista** z indeksem `y * width + x`. Przy liście list `rows = replace_at(rows, y, replace_at(at(rows, y), x, v))` kopiuje za każdym razem cały wiersz.

### Słowniki: `Map<K, V>`

`get` zwraca `V | NoKey`, więc brak klucza trzeba obsłużyć, jak każdy inny błąd:

```
fn count_words(words: List<String>) -> Map<String, Int>
  var counts = empty_map()
  for w in words
    counts = put(counts, w, (get(counts, w) as Int or 0) + 1)
  return counts
```

| Funkcja | Wynik |
|---|---|
| `empty_map()` | pusty słownik; typ bierze z miejsca albo z pierwszych wpisów |
| `put(m, k, v)` | słownik z wpisem `k` → `v`, nowym albo nadpisanym |
| `drop_key(m, k)` | słownik bez klucza `k` |
| `get(m, k)` | `V \| NoKey` |
| `has_key(m, k)`, `len(m)` | `Bool`, `Int` |
| `keys(m)`, `values(m)` | listy |
| `group_by(items, x => klucz)` | `Map<K, List<T>>`; klucze w kolejności pierwszego wystąpienia |

Reguły:

- **Słownik jest wartością.** `put` i `drop_key` nie zmieniają słownika, tylko zwracają nowy, więc w pętli stoi `counts = put(counts, …)`. Runtime zmienia go w miejscu, gdy nikt inny go nie używa, i nie kopiuje całości.
- **Kolejność to kolejność dodania.** Nadpisanie jej nie zmienia, a klucz usunięty i dodany ponownie staje na końcu. `==` nie patrzy na kolejność.
- **Klucz** to `String`, `Int`, `Bool`, `Date`, `DateTime` albo wariant bez danych.
- **`for` idzie po liście**, więc po słowniku pisze się `for k in keys(m)`.
- **W JSON-ie** `Map<String, V>` to obiekt. Czyta się go jako pole rekordu (`body as Config`) albo wprost: `body as Map<String, V>`.
- **W `match`** cały słownik łapie `Map m`, a gdy typ ma nazwę (`type Labels = Map<String, Int>`), także `Labels m`.

### Bajty i bity: `Bytes`

`Bytes` to dane, które nie są tekstem: obrazy, archiwa, skróty. Tekst i bajty zamieniają `to_bytes(s)` i `to_text(b)`; ta druga zwraca `String | NotText`. `bytes([72, 105])` robi bajty z liczb od 0 do 255, `at(b, i)` zwraca jeden bajt jako `Int`, `replace_at(b, i, x)` daje bajty z jednym zmienionym, `slice(b, from, to)` wycina fragment od bajtu `from` do bajtu przed `to`, `a + b` łączy, `len(b)` liczy, a `to_hex(b)` daje zapis szesnastkowy. `sha256(b)` to skrót SHA-256, zawsze 32 bajty. Do haseł się nie nadaje, bo liczy się za szybko: do nich są [`password_hash` i `password_matches`](#hasła).

`File(name: "faktura.pdf", content: b)` to bajty z nazwą pliku. Ten wbudowany typ przyjmuje [odpowiedź serwera](#plik-w-odpowiedzi).

Działania na bitach to funkcje na nieujemnych `Int`: `bit_and`, `bit_or`, `bit_xor`, `shift_left(a, n)` i `shift_right(a, n)`. Liczba ujemna i wynik ponad 2⁵³ − 1 to błąd programu. Resztę składa się z nich, np. obrót 32-bitowy:

```
fn rotate_left(x: Int, n: Int) -> Int
  low = bit_and(x, shift_left(1, 32 - n) - 1)
  return bit_or(shift_left(low, n), shift_right(x, 32 - n))
```

### Uprawnienia

Funkcja może zrobić coś poza liczeniem tylko przez **uprawnienie**, które dostała w parametrze. Uprawnienie to wartość jednego z wbudowanych typów, np. `Db`, `Clock` albo `Http`:

```
fn issue_invoice(form: InvoiceForm, db: Db, clock: Clock) -> Invoice | IssueError

fn send_invoice(invoice: Invoice, mail: Tcp) -> Sending | SendError
```

Operacje wywołuje się na uprawnieniu: `clock.today()`, `clock.sleep(100)`, `ksef.post("/invoices", body)`, `db.save(...)`. Nie ma globalnych funkcji w rodzaju `current_date()` czy `http_post(url, ...)`, więc bez uprawnienia nie ma czym wysłać e-maila ani odczytać daty.

Reguły:

- **Funkcja bez uprawnień w parametrach jest czysta.** Nie łączy się z siecią, nie czyta zegara ani bazy. Widać to w sygnaturze, bez osobnego słowa kluczowego. Wyjątek to parametr, który sam jest funkcją (zob. [Funkcje przyjmujące funkcje](#funkcje-przyjmujące-funkcje)).
- **Uprawnienia nie da się utworzyć w kodzie.** Nie ma konstruktora `Http("https://gdzies.com")`. Wszystkie uprawnienia dostaje `main` od runtime, według `[resources]` w `sowa.toml` (zob. niżej), i przekazuje je dalej w parametrach.
- **Uprawnienie przechodzi tylko przez parametry.** Nie można go zapisać w polu rekordu, zwrócić z funkcji ani trzymać w zmiennej globalnej.
- **Uprawnienie nie ma drugiej nazwy.** W ciele funkcji można tylko wywołać jego metodę (`ksef.post(...)`) albo przekazać je funkcji w parametrze (`send(invoice, ksef)`). `kopia = ksef`, `[ksef]`, `match ksef` i `ksef as Http` to błąd kompilacji. Dzięki temu widać z kodu, dokąd uprawnienie idzie.
- **Uprawnienie można zawęzić, ale nie poszerzyć.** `Db` można przekazać tam, gdzie funkcja chce `DbRead`, ale nie odwrotnie.
- **Uprawnienia stoją na końcu listy parametrów.** Pilnuje tego formatter, żeby było je widać w jednym miejscu.

Kto wywołuje funkcję z uprawnieniem, musi to uprawnienie mieć. Agent nie przemyci wysyłki e-maila w funkcji, która miała tylko czytać z bazy, bo nie ma czym jej wykonać:

```
fn notify(id: UserId, receipt: Receipt, db: DbRead, mail: Tcp)
  user = get_user(id, db)
  send_receipt(user.email, receipt, mail)
```

Wbudowane typy uprawnień:

| Typ | Na co pozwala | Zasób w `sowa.toml` |
|---|---|---|
| `Db` | czytać, zapisywać i usuwać w bazie | adres bazy |
| `DbRead` | tylko czytać z bazy | ten sam co `Db` |
| `Server` | odpowiadać na zapytania HTTP pod jednym adresem | adres i port, domyślnie `127.0.0.1:7777` |
| `Clock` | odczytać bieżącą datę i [czas](#czas), zmierzyć, ile coś trwało, zaczekać | – |
| `Random` | losować liczby, elementy listy i [klucze](#losowanie) | – |
| `Log` | pisać do logów | – |
| `Http` | wysyłać zapytania pod jeden adres | adres bazowy, np. `https://api.bank.pl` |
| `Tcp` | wymieniać bajty z jednym serwerem, np. z bazą PostgreSQL albo serwerem poczty | adres, np. `postgres://db.webid.pl:5432/sklep` |
| `Files` | czytać i zapisywać pliki w jednym katalogu | katalog albo pliki wbudowane w program |
| `ExecutableFiles` | zapisywać w jednym katalogu pliki, które można uruchomić | katalog |
| `Terminal` | czytać argumenty i wejście programu, pisać na wyjście, zakończyć program | – |
| `Window` | pokazywać obraz w oknie i czytać klawisze | – |
| `Speaker` | grać dźwięk | – |
| `Threads` | pracować w kilku wątkach naraz | – |

Własnych typów uprawnień na razie nie ma.

#### Czas

- `clock.today()` to dzisiejsza data, a `clock.now()` data i godzina na zegarze komputera, na którym działa program. W przeglądarce oba są w UTC.
- `clock.utc()` to ta sama chwila w UTC, czyli taka sama na każdym komputerze. Nie ma w niej zmiany czasu na letni i zimowy, więc nadaje się do zapisania w bazie i do liczenia, ile minęło.

```
fn start_session(user: String, db: Db, clock: Clock)
  db.save("sessions", key: user, value: clock.utc())
```

Oba mają typ `DateTime`, który nie pamięta strefy. Kompilator nie zauważy więc, że program porównuje jeden z drugim. Godzinę w podanej strefie liczy biblioteka [`time`](https://github.com/sowalang/time): `time.to_local(clock.utc(), warsaw)`.

**Ile coś trwało, mierzy `clock.elapsed_ms()`.** To liczba milisekund od startu programu, typu `Float`, bo ma też ułamki:

```
fn build_report(orders: List<Order>, terminal: Terminal, clock: Clock)
  start = clock.elapsed_ms()
  report = summarize(orders)
  took = clock.elapsed_ms() - start
  terminal.write(report + "\nPoliczone w " + to_string(round(took, 1)) + " ms\n")
```

`DateTime` się do tego nie nadaje: ma dokładność jednej sekundy, a zegar komputera ktoś może w trakcie przestawić. `clock.elapsed_ms()` tylko rośnie. Każdy program liczy od własnego startu, więc tej liczby nie zapisuj w bazie.

#### Losowanie

- `random.int(1, 6)` to liczba z przedziału, razem z końcami.
- `random.choice(list)` to element listy. Pusta lista to błąd programu.
- `random.token()` to tekst, którego nikt nie odgadnie, np. klucz sesji albo link do zmiany hasła. Ma 32 znaki: litery od `a` do `z` i cyfry od `2` do `7`.

**Do kluczy służy tylko `token`.** Kto zna dość dużo liczb z `int` i `choice`, może obliczyć następne. Klucz daje za każdym razem system, także wtedy, gdy `Random` ma w `[resources]` ustawione `seed`. Tylko w testach bierze się z ziarna, żeby każde uruchomienie było takie samo.

#### Hasła

Hasła nie zapisuje się w bazie, tylko jego skrót:

```
fn sign_up(login: String, password: String, db: Db, random: Random)
  db.save("users", key: login, value: password_hash(password, random.token()))

fn can_log_in(login: String, password: String, db: DbRead) -> Bool
  hash = db.get<String>("users", key: login) as String or ""
  return password_matches(password, hash)
```

- **`password_hash(password, random.token())` daje skrót**, z którego nie da się odczytać hasła. Dwie osoby z tym samym hasłem mają przez `random.token()` różne skróty. Inny tekst w drugim argumencie to błąd programu.
- **`password_matches(password, hash)` mówi, czy hasło pasuje.** Zły albo pusty `hash` to `false`. Liczy się tak samo długo jak dobry, więc po czasie odpowiedzi nie widać, czy konto istnieje.
- **Jeden skrót liczy się ok. 0,1 s i zajmuje 16 MB pamięci.** To celowe: kto wykradnie bazę, sprawdzi niewiele haseł na sekundę. W testach trwa to tyle samo, więc `property` ze 100 hasłami to ok. 10 s.
- **W serwerze czeka tylko to zapytanie**, a serwer obsługuje następne, tak jak przy [czekaniu na sieć](#zapytanie-które-czeka-na-sieć). W `db.transaction` czekają wszyscy, więc policz skrót przed transakcją.
- Ustawień nie ma. Algorytm to `scrypt`, jeden z zalecanych przez [OWASP](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html), a skrót ma zapis znany z innych języków: `$scrypt$ln=14,r=8,p=5$…$…`. `password_matches` czyta więc też skróty np. z biblioteki `passlib` w Pythonie.

#### Terminal i pliki

```
fn main(terminal: Terminal, files: Files)
  match terminal.args()
    [path] => print_errors(path, files, terminal)
    _ => terminal.write_error("użycie: sowa run -- PLIK\n")

fn print_errors(path: String, files: Files, terminal: Terminal)
  match count_errors(path, files)
    Int n => terminal.write(to_string(n) + "\n")
    FileError => terminal.write_error("nie można czytać " + path + "\n")

fn count_errors(path: String, files: Files) -> Int | FileError
  var count = 0
  for line in try files.lines(path)
    if starts_with(line, "ERROR")
      count = count + 1
  return count
```

| `Terminal` | Wynik |
|---|---|
| `args()` | `List<String>`: argumenty po `--` w `sowa run KATALOG -- raport.txt` |
| `read()`, `read_bytes()` | reszta wejścia: `String` albo `Bytes` |
| `read_line()` | `String`: jeden wiersz, np. odpowiedź na pytanie; po końcu wejścia pusty tekst |
| `lines()` | `List<String>`: wiersze wejścia, bez `\n` albo `\r\n` na końcu |
| `chunks()` | `List<Bytes>`: wejście w kawałkach po wiele całych wierszy, razem z ich końcami |
| `write(text)`, `write_bytes(bytes)` | na wyjście; koniec wiersza trzeba dopisać (`"\n"`) |
| `write_error(text)` | na stderr |
| `exit(code)` | kończy program z kodem 0–255 |

| `Files` | Wynik |
|---|---|
| `read(path)` | `String \| NotText \| FileError` |
| `read_bytes(path)` | `Bytes \| FileError` |
| `lines(path)` | `List<String> \| FileError`: wiersze, jak w `Terminal` |
| `chunks(path)` | `List<Bytes> \| FileError`: kawałki, jak w `Terminal` |
| `list(path)` | `List<String> \| FileError`: nazwy po kolei, katalogi z `/` na końcu |
| `write(path, text)`, `write_bytes(path, bytes)`, `append(path, text)` | `FileSaved \| FileError`; brakujące katalogi powstają same |
| `remove(path)` | `FileSaved \| FileError` |

| `ExecutableFiles` | Wynik |
|---|---|
| `write(path, bytes)` | `FileSaved \| FileError`; brakujące katalogi powstają same |

- **`FileError` to `NoFile | FileRefused`.** `NoFile`: nie ma takiego pliku. `FileRefused`: każda inna przeszkoda, np. brak praw, katalog zamiast pliku albo ścieżka poza `dir`.
- **`Files` widzi tylko katalog `dir`.** Ścieżki liczą się od niego. `..`, ścieżka bezwzględna i dowiązanie nie wyjdą poza ten katalog. `.`, `..` i ukośnik na końcu znikają ze ścieżki przed otwarciem pliku: `a/../b.txt` i `b.txt/` to `b.txt`. Względny `dir` liczy się od katalogu projektu, a gdy zbudowany program uruchamia się ręcznie, od katalogu bieżącego. Na iPhonie leży w danych aplikacji, na początku jest pusty i znika razem z aplikacją.
- **`read_line` czeka na jeden wiersz.** Najpierw pokazuje się wszystko, co program wypisał. `read_line` nie odróżnia pustego wiersza od końca wejścia; gdy to ważne albo wierszy jest wiele, służy do tego pętla po `lines()`.
- **Pętla czyta po jednym wierszu.** `for line in try files.lines(path)` i `for line in terminal.lines()` nie wczytują całości, więc plik może być większy niż pamięć. Gdy program w trakcie pętli zmieni ten plik, pętla i tak przejdzie po wierszach z chwili, w której się zaczęła. Każde inne użycie `lines` daje zwykłą listę.
- **`chunks` czyta duży plik po kawałku.** Każdy kawałek to wiele całych wierszy, zwykle kilka MB, więc praca nad nim [dzieli się między rdzenie](compilation.md#pętle-na-wielu-rdzeniach). Kawałki złożone razem to dokładnie cała treść. Pętla po `chunks` tak jak po `lines` nie wczytuje całości, a `return` kończy czytanie. Tekst z kawałka daje `to_text(chunk)`, a zły UTF-8 to wtedy `NotText`, a nie błąd programu:

  ```
  for chunk in try files.chunks(path)
    text = to_text(chunk) as String or return NotText
    count = count + count_errors(text)
  ```

  Kawałek kończy się po `\n`, więc nie przecina znaku ani `\r\n`. Tylko ostatni może nie mieć `\n`. Wiersz dłuższy od kawałka zostaje cały. Gdzie dokładnie kończy się kawałek, program nie może zakładać, dlatego w `sowa test` każdy ma jeden wiersz. `terminal.chunks()` czeka, aż uzbiera cały kawałek albo wejście się skończy, więc do rozmowy z użytkownikiem służą `lines` i `read_line`.
- **`remove` usuwa pliki, a nie katalogi.** Z dowiązania usuwa samo dowiązanie, a jego cel zostaje. `list` pokazuje dowiązanie do katalogu bez `/`, więc przejście po podkatalogach zawsze się kończy.
- **Pliki do uruchomienia tworzy tylko `ExecutableFiles`.** Po `output.write("hello", code)` plik `hello` można uruchomić. `dir` i ścieżki działają jak w `Files`. To uprawnienie niczego nie czyta, nie usuwa ani nie uruchamia. Nowy plik zastępuje stary dopiero wtedy, gdy jest cały, więc nieudany zapis zostawia starą wersję.
- **`Files` nie nadaje prawa do uruchomienia, ale też go nie odbiera.** Program nadpisany przez `files.write_bytes` nadal można uruchomić. Kto ma `Files` z tym samym katalogiem, może więc zmienić program, który już tam jest.
- **`static` zamiast `dir` wbudowuje pliki w program**, np. szablony, żeby program działał bez nich na dysku: `templates = { type = "Files", static = "impl/templates" }`. Można je tylko czytać: `write`, `write_bytes`, `append` i `remove` dają `FileRefused`. Katalog ma te same reguły co [`static` serwera](#serwer): leży w `impl/`, więc człowiek nie zatwierdza tych plików, a `sowa review` wymienia zmienione. Pliki ukryte i dowiązania są pomijane. `sowa run` czyta pliki z dysku, a `sowa build` wkłada je do programu.
- **Wyniku zapisu nie można pominąć**, tak jak żadnego wyniku, który [może być błędem](#błędy). Inaczej program nie zauważyłby pełnego dysku.
- **Tekst to UTF-8.** Plik w innym kodowaniu daje w `read` wariant `NotText`, a w `lines` i na wejściu programu błąd programu. Inne dane czyta się przez `read_bytes` albo `chunks`.

#### Okno

`Window` to jedno okno z obrazem, klawiatura i dotyk. Biała kropka, którą strzałka przesuwa w prawo:

```
fn main(window: Window)
  var x = 0
  while window.is_open()
    window.show(picture(x), 32)
    if contains(window.held(), "right") && x < 31
      x = x + 1

fn picture(x: Int) -> List<Int>
  var pixels = []
  while len(pixels) < 32 * 24
    pixels = pixels + [0]
  return replace_at(pixels, 12 * 32 + x, 16777215)
```

| `Window` | Wynik |
|---|---|
| `is_open()` | `Bool`: prawda, dopóki człowiek nie zamknie okna |
| `show(pixels, width)` | pokazuje obraz; `pixels` to `List<Int>`, kolory punktów wiersz po wierszu od góry |
| `pressed()` | `List<String>`: klawisze naciśnięte od ostatniego pytania; przytrzymany klawisz jest tu raz |
| `held()` | `List<String>`: klawisze, które są teraz trzymane |
| `touched()` | `List<Int>`: punkty obrazu dotknięte od ostatniego pytania |
| `fingers()` | `List<Int>`: punkty obrazu, na których palce są teraz |
| `size()` | `WindowSize` z polami `width` i `height`: największy obraz, który pokaże się bez zmniejszania |
| `language()` | `String`: język z ustawień systemu albo przeglądarki, np. `pl` albo `en` |
| `set_title(text)` | zmienia tytuł okna, na początku `Sowa` |
| `share(text)` | na telefonie otwiera zwykłe „Udostępnij”, a na komputerze kopiuje tekst do schowka |
| `opened_link()` | `String`: link, którym ktoś otworzył program, a gdy go nie ma, pusty tekst; każdy link jest tu raz |

- **Kolor to liczba:** `czerwony * 65536 + zielony * 256 + niebieski`, każda składowa od 0 do 255. Wysokość obrazu wynika z długości listy. Niepełny wiersz i kolor spoza zakresu to błąd programu.
- **Okno otwiera pierwszy `show`.** Wcześniej `is_open` też daje prawdę, więc wystarcza jedna pętla. Bez ekranu, np. na serwerze, dopiero to pierwsze `show` jest błędem, więc program, który okna nie otwiera, działa wszędzie. Mały obraz jest powiększany bez rozmywania: na komputerze całkowitą liczbę razy, a na telefonie, także w przeglądarce, aż wypełni całą szerokość albo wysokość.
- **`show` trzyma stałe tempo: najwyżej 60 obrazów na sekundę.** Czeka tyle, ile trzeba, więc program nie potrzebuje zegara, żeby gra szła równo. Gdy obliczenia trwają dłużej, obrazów jest mniej, a zaległych nikt nie nadrabia.
- **Klawisze i dotyk zbiera `show`.** Pętla bez `show` nie zobaczy nowych klawiszy, palców ani zamknięcia okna.
- **Dotknięty punkt to numer na liście `pixels`** z ostatniego `show`: kolumna to `point % width`, a wiersz `point / width`. Mysz z wciśniętym przyciskiem jest jednym palcem. Dotknięcie obok obrazu się nie liczy.
- **`size()` mówi, ile jest miejsca**, zwykle więcej, niż obraz potrzebuje. Gra na cały ekran z pikselami powiększonymi 4 razy robi obraz o szerokości `window.size().width / 4`. Na telefonie to część ekranu bez wycięcia, a na iPhonie także bez paska na dole, na macOS i Linuksie przed pierwszym `show` 4/5 ekranu, a potem wnętrze okna, na stronie karta przeglądarki w pikselach ekranu, których na telefonie jest zwykle 3 razy więcej niż pikseli CSS. Rozmiar może się zmienić, np. po obróceniu telefonu. W testach to zawsze 1280 na 720.
- **`language()` to sam język, bez kraju:** `pl-PL` to `pl`. Gdy system go nie podaje, a także w testach, to `en`. Program sam decyduje, jakie języki zna, np. `polish = window.language() == "pl"`.
- **`share` działa po dotknięciu albo naciśnięciu klawisza.** Bez tego przeglądarka nic nie udostępni ani nie skopiuje. Program nie dowiaduje się, czy człowiek coś wysłał, czy zamknął „Udostępnij”. Na Linuksie tekst jest w schowku, dopóki program działa.
- **`opened_link()` podaje cały link.** W przeglądarce to adres strony z częścią po `#`, np. `https://webid.pl/graj#abc`; bez niej wynik jest pusty. Aplikację na telefonie otwiera link, który zaczyna się od nazwy projektu, z `-` zamiast `_`: projekt `my_game` otwiera `my-game://graj#abc`. Na macOS i Linuksie, a także w testach, wynik jest zawsze pusty. Link może napisać każdy, więc program musi go sprawdzić tak jak inne dane z zewnątrz. Pytaj o niego w pętli, bo nowy może przyjść, gdy program już działa.
- **Nazwy klawiszy:** `left`, `right`, `up`, `down`, `space`, `enter`, `escape`, `tab`, `backspace`, `shift`, `control`, `option`, a pozostałe nazywają się jak ich znak, małą literą: `a`, `7`.
- **Zamknięte okno nie kończy programu.** Kończy go pętla z `is_open`, więc program może jeszcze coś zapisać.
- **Działa na macOS, na Linuksie (X11, a na Waylandzie przez XWayland), w przeglądarce** (`sowa build --target wasm`), **na iPhonie** (`sowa build --target ios`, [szczegóły](rationale-2027.md#sowa-na-iphonie-i-dotyk-2027-01-02)) **i na Androidzie** (`sowa build --target android`, [szczegóły](rationale-2027.md#sowa-na-androidzie-2027-01-02)). Na innym systemie pierwsze użycie okna to błąd programu.

Całe programy z oknem to [examples/tetris](../examples/tetris/) i [doom](https://github.com/sowalang/doom).

#### Dźwięk

`Speaker` gra dźwięk podany jako lista próbek, czyli kolejnych wychyleń membrany głośnika. Krótki sygnał o częstotliwości 441 Hz przy każdym naciśnięciu spacji:

```
fn main(window: Window, speaker: Speaker)
  while window.is_open()
    window.show([0], 1)
    if contains(window.pressed(), "space")
      speaker.play(beep())

fn beep() -> List<Int>
  var samples = []
  while len(samples) < 4410
    if len(samples) % 100 < 50
      samples = samples + [8000]
    else
      samples = samples + [-8000]
  return samples
```

| `Speaker` | Wynik |
|---|---|
| `play(samples)` | gra dźwięk; `samples` to `List<Int>`, 44100 próbek na sekundę |

- **Próbka to liczba od -32768 do 32767.** Zero to cisza. Inna wartość to błąd programu.
- **`play` nie czeka na koniec dźwięku.** Następny `play` gra po poprzednim, a nie razem z nim.
- **Koniec programu ucisza dźwięk.**
- **Komputer bez głośników to nie błąd:** program działa dalej, tylko po cichu.
- **Działa na macOS, na Linuksie (ALSA, także przez PipeWire i PulseAudio), na telefonie i w przeglądarce**, a tam dopiero po pierwszym klawiszu albo kliknięciu. Na innym systemie pierwsze użycie głośnika to błąd programu.

Dźwięk liczony próbka po próbce jest w [tasman](https://github.com/sowalang/tasman1).

#### Wątki

`threads.map` robi to samo co `map`, ale dla kilku elementów naraz:

```
fn load(ids: List<Int>, ksef: Http, threads: Threads) -> List<Invoice>
  return threads.map(ids, id => fetch(id, ksef))
```

| `Threads` | Wynik |
|---|---|
| `map(list, x => …)` | lista wyników w kolejności `list` |

- **Wynik jest taki sam jak po kolei**, także błąd programu: zgłaszany jest ten z najwcześniejszego elementu.
- **W lambdzie wolno użyć tylko jednego uprawnienia: `Http`.** Inne to błąd kompilacji, bo kolejność zapisów w bazie albo tekstów na ekranie byłaby za każdym razem inna. Zapis robi się po `threads.map`, z gotowej listy.
- **Drugi argument to zawsze lambda**, a nie nazwa funkcji: `threads.map(ids, id => fetch(id, ksef))`.
- **Zapytania idą po najwyżej 16 naraz.** Ich kolejność u drugiej strony jest dowolna.
- **Po błędzie programu część dalszych zapytań mogła już wyjść.** Po kolei zatrzymałby je pierwszy błąd, a tu do 15 następnych elementów mogło już zacząć pracę i wysłać np. `post`. Następne już nie zaczynają. Gdy jeden zły element ma zatrzymać całą wysyłkę, sprawdź wszystkie przed `threads.map`.
- **Kilka wątków ma program z `sowa build` i `run --release`.** `sowa run`, `sowa test`, `--native` i WebAssembly liczą po kolei, z tym samym wynikiem. `SOWA_THREADS=1` wyłącza wątki przy uruchomieniu.
- **Gdy lambda używa czegoś, co w wątkach jeszcze nie działa**, np. `Map` albo `sort_by`, elementy liczą się po kolei. `sowa build` o tym ostrzega: `uwaga: impl/main.impl.sowa:3: threads.map liczy tu po kolei, bo w wątkach nie działa jeszcze: sort_by (w funkcji rank)`.
- **W programie z `Server` obliczenia idą na innych rdzeniach, a serwer obsługuje w tym czasie inne zapytania.** Dzieje się tak także przy liście z jednym elementem: `threads.map([year], y => report(y, rows))`. Czeka tylko to zapytanie, które zawołało `threads.map` ([co jeszcze warto wiedzieć](optimizing-programs.md#długie-liczenie-w-serwerze)).

Zadania w tle w pamięci programu, kolejki między wątkami i liczenie na karcie graficznej to [plan](rationale.md#wątki-2026-12-31), a nie obecny język. Serwer może za to robić coś [w tle obok zapytań](#praca-w-tle-background), a zadania, które dzieli kilka serwerów, zapisuje w bazie biblioteka [`sojob`](https://github.com/sowalang/sojob). Przykład: [examples/primes](../examples/primes/).

#### Baza

Baza ma kolekcje, a w kolekcji wartości pod kluczami. Kolekcji się nie zakłada, powstaje przy pierwszym zapisie.

```
fn close_task(id: String, db: Db) -> Task | NoTask
  task = db.get<Task>("tasks", key: id) as Task or return NoTask
  closed = task with done: true
  db.save("tasks", key: id, value: closed)
  return closed
```

| `Db` | Wynik |
|---|---|
| `get<T>(collection, key: k)` | `T \| NoRow` |
| `all<T>(collection)` | `List<T>` w kolejności kluczy |
| `save(collection, key: k, value: v)` | brak: dodaje wartość albo zastępuje starą |
| `delete(collection, key: k)` | brak: usuwa wartość, a gdy nie ma takiego klucza, nic nie robi |
| `transaction(tx => ...)` | to, co zwróci lambda, albo `DbError` |

- **`DbRead` ma tylko `get` i `all`**, więc z sygnatury widać, że funkcja niczego nie zmieni.
- **Pole z listą można dodać do typu, gdy w bazie są już dane.** W starszych wartościach ta lista jest pusta. Jeśli warunek na to nie pozwala, np. `len(value) > 0`, starsze wartości nie pasują do typu.
- **Wartość, która nie pasuje do typu, to błąd programu**, w `get` i w `all`. Tak jest po zmianie typu, gdy w bazie została stara wartość. `NoRow` znaczy więc zawsze, że takiego klucza nie ma, i `as Counter or Counter(last: 0)` nie zastąpi starego licznika zerem. Starą wartość czyta się razem z jej dawnym typem, np. `all<Invoice | InvoiceBefore>`.
- **Klucz jest tekstem**, także gdy poda się liczbę, więc `10` stoi przed `9`. Inną kolejność daje `sort_by`.
- **Czy stare wartości pasują do zmienionego typu, mówi [`sowa review`](#sowa-review)**, w wierszu „dane w bazie”.
- **Czy było co usunąć, mówi wcześniejszy `get`.** Zapis i usunięcie nie mają wyniku, a `x = db.delete(...)` to błąd kompilacji.
- **Transakcja zapisuje wszystko albo nic.** Służy do kilku zapisów, które muszą się udać razem, i dostaje osobne uprawnienie `tx`. Cofa ją błąd bazy (wynik to wtedy `DbError`), błąd programu i `try`, który przekazuje błąd: ten błąd jest wtedy wynikiem transakcji. `return` ją zatwierdza, także gdy zwraca błąd, np. `return NoStock`.

Usunięcie całej kolekcji to pętla w transakcji:

```
fn delete_tasks(db: Db) -> Int | DbError
  return db.transaction(tx =>
    tasks = tx.all<Task>("tasks")
    for task in tasks
      tx.delete("tasks", key: task.id)
    return len(tasks)
  )
```

#### Serwer

`main` podaje serwerowi funkcję, która z zapytania robi odpowiedź. Typy `Request` i `Response` definiuje program w `src/`, więc człowiek widzi, co serwer przyjmuje i co może odpowiedzieć:

```
type Request
  method: Method
  path: String
  query: String
  body: String

type Response = Ok(body: Task | List<Task>) | NoContent | BadRequest(body: String) | NotFound(body: String)

fn main(db: Db, web: Server)
  web.serve(req => handle(req, db))

fn handle(req: Request, db: Db) -> Response
  match req.method, segments(req.path)
    Get,    ["tasks"]     => return list_tasks(req.query, db)
    Get,    ["tasks", id] => return get_task(id, db)
    Delete, ["tasks", id] => return delete_task(id, db)
    _ => return NotFound(body: "nie ma takiego adresu")
```

`Request` ma te pola, których program potrzebuje: `method`, `path`, `query`, `body`, [`headers` i `cookies`](#nagłówki-i-ciasteczka). `path` jest zapisana tak jak w adresie, więc spacja to `%20`. `query` to część adresu po `?`. Czyta się ją jak formularz: `req.query as TaskFilter or return BadRequest(body: "zły filtr")`.

`body` to zwykle `String`. Treść, która nie jest poprawnym tekstem w UTF-8, dostaje wtedy kod 400, zanim zobaczy ją program. Program, który przyjmuje też zdjęcia albo inne pliki, wpisuje w `Request` `body: Bytes`. Dostaje wtedy bajty takie, jakie przyszły, a tekst robi z nich przez `to_text(req.body)`. Typ jest jeden dla całego programu. Formularz z plikami rozkłada na części biblioteka, a nie serwer ([dlaczego](rationale-2027.md#treść-żądania-jako-bajty-2027-01-02)).

| Odpowiedź | Kod HTTP |
|---|---|
| `Ok` | 200 |
| `Created` | 201 |
| `Accepted` | 202: przyjęte, ale jeszcze niezrobione |
| `NoContent` | 204, bez treści |
| `Redirect` | 303, z adresem w polu `to` |
| `BadRequest` | 400 |
| `Unauthorized` | 401: nie wiadomo, kto pyta |
| `Forbidden` | 403: wiadomo, kto pyta, ale mu nie wolno |
| `NotFound` | 404 |
| `MethodNotAllowed` | 405, z listą dozwolonych metod w polu `allow: List<Method>` |
| `UnsupportedMediaType` | 415: treść innego rodzaju, niż program przyjmuje, np. nie JSON |
| `InternalServerError` | 500 |
| `BadGateway` | 502 |
| `Unavailable` | 503 |

- **Rodzaj treści wynika z typu `body`.** `Html` to strona, `String` zwykły tekst, [`File`](#plik-w-odpowiedzi) plik, a każda inna wartość wychodzi jako JSON. Nagłówka nikt nie ustawia, więc tekst od użytkownika nie stanie się przez pomyłkę stroną ze skryptem.
- **Tekst wstawiony do `html"…"` nie stanie się skryptem.** Kompilator zna miejsce każdej wartości na stronie: w treści i w atrybucie zamienia znaki specjalne, w `href` nie przepuszcza `javascript:`, a w `<script>` i `onclick` wartość to błąd `sowa check` ([dokładne reguły](../compiler/README.md#reguły-których-nie-ma-w-specyfikacji)).
- **Adres przekierowania to ścieżka (`/invoices`) albo pełny adres (`https://inny.example/x`).** Adres, który zaczyna się od `//` albo `/\`, wygląda jak ścieżka, ale przeglądarka przejdzie z nim na inną stronę. Dlatego to błąd programu i kod 500. Spacje, znaki sterujące i polskie litery w adresie serwer zapisuje jako `%XX`.
- **Kod jest pisany tak, jakby zapytania szły po jednym.** Między `get` a `save` nie wejdzie inne zapytanie. Następne zaczyna się tylko wtedy, gdy bieżące się skończy albo czeka na `Http`, `Tcp`, `clock.sleep`, [`threads.map`](#wątki) lub [skrót hasła](#hasła) ([niżej](#zapytanie-które-czeka-na-sieć)).
- **Długie liczenie wstrzymuje pozostałe zapytania**, bo działają w jednym wątku. Przenieś je do [`threads.map`](#wątki), a policzą je inne rdzenie. Skróty haseł robią to same. Przed zapomnianym liczeniem chroni [`max_request_seconds`](#limity-programu-program-w-sowatoml).
- **Błąd programu kończy tylko jedno zapytanie.** Klient dostaje kod 500 bez szczegółów, szczegóły trafiają na stderr, a serwer działa dalej. Wyjątkiem jest rekurencja bez końca: w programie z `sowa build` kończy cały program.
- **Każde zapytanie ma wiersz w logu**, z metodą, ścieżką, kodem i czasem. Części adresu po `?` tam nie ma, bo bywają w niej hasła i kody. Log wyłącza [`log = false`](#kilka-procesów-serwera).

W `sowa.toml` serwer ma sześć pól, wszystkie do wyboru. Cztery opisujemy tutaj, a `processes` i `log` [niżej](#kilka-procesów-serwera):

```toml
[resources]
web = { type = "Server", listen = "127.0.0.1:3000", cors = "https://app.example", static = "impl/public", max_body_mb = 20 }
```

- **`listen` to adres i port.** Bez tego pola serwer działa pod `127.0.0.1:7777`, czyli widać go tylko z tego komputera. Dostęp z sieci trzeba wpisać, np. `0.0.0.0:7777`. `sowa review` pokazuje adres także wtedy, gdy jest domyślny.
- **`cors` wpuszcza strony spod innego adresu.** Bez tego pola obca strona nie odczyta odpowiedzi, a jej `POST`, `PUT`, `PATCH` i `DELETE` dostaną 403 i [nie dojdą do programu](#żądania-z-obcej-strony). Wartość to jeden adres albo `"*"`, czyli każda strona. Na pytania przeglądarki o zgodę (`OPTIONS`) serwer odpowiada sam.
- **`static` to katalog z plikami strony**: HTML, CSS, skrypty, obrazki. `GET /app.js` daje plik `app.js`, a `GET /` plik `index.html`. Plik ma pierwszeństwo przed programem. `sowa build` wkłada te pliki do programu.
- **Katalog `static` leży w `impl/`**, więc człowiek nie zatwierdza tych plików. Skryptów w przeglądarce nie ograniczają jednak uprawnienia, dlatego `sowa review` wymienia zmienione pliki strony.
- **`max_body_mb` to największa treść żądania**, od 1 do 1024 MB (1 MB to 1024 × 1024 bajtów). Bez tego pola limit to 1 MB, a na dłuższą treść serwer odpowiada sam kodem 413. Cała treść jest w pamięci, zanim program ją zobaczy, więc 100 osób, które naraz przesyłają po 20 MB, to 2 GB. Podnieś limit tylko tyle, ile trzeba, a całą pamięć programu ogranicz przez [`max_memory_mb`](#limity-programu-program-w-sowatoml). `sowa review` pokazuje to pole.

W `[resources.test]` serwera nie ma. Przykład woła `handle` wprost: `handle(Request(method: Get, path: "/tasks", query: "", body: ""), db) == Ok(body: [])`.

##### Kilka procesów serwera

Serwer odpowiada z jednego rdzenia. Gdy to za mało, włącz kilka procesów:

```toml
[resources]
web = { type = "Server", processes = 8, log = false }
```

- **`processes` to liczba procesów**, od 1 do 256. Bez tego pola jest jeden. Każdy wykonuje całe `main`, ma własne połączenia z bazą i odpowiada na tym samym porcie, a nowe połączenie bierze ten, który akurat jest wolny.
- **Zapytania w różnych procesach idą naraz.** Dlatego `processes` większe niż 1 obok `Db`, `Files` albo `ExecutableFiles` z `dir` to błąd `sowa check`: między `get` a `save` mógłby wejść inny proces. Dane trzymaj wtedy w bazie za `Tcp`, np. w Postgresie, która [sama ich pilnuje](#zapytanie-które-czeka-na-sieć). Z `Window` też się nie da, bo okno należy do jednego procesu.
- **To, co `main` robi przed `web.serve`, dzieje się w każdym procesie**, np. tworzenie tabel. Pierwszy proces robi to sam, a pozostałe ruszają dopiero, gdy on już odpowiada. Zmianę w bazie zapisz więc tak, żeby można ją było powtórzyć: `create table if not exists`.
- **[Pracę w tle](#praca-w-tle-background) wykonuje jeden z nich**, więc dwa wywołania `background` dalej nie trwają naraz.
- **[Zatrzymanie](#zatrzymanie-serwera) działa tak samo jak przy jednym**: każdy proces kończy to, co zaczął, a drugi sygnał kończy wszystkie od razu.
- **Gdy jeden proces padnie, kończą się wszystkie**, z tym samym kodem. Nie zostaje więc serwer, który działa w połowie.
- **Limity z [`[program]`](#limity-programu-program-w-sowatoml) dotyczą każdego procesu osobno**: `max_memory_mb = 200` przy 8 procesach to razem do 1600 MB.
- **Kilka procesów ma program z `sowa build`**, także z `--native`, i z `run --release`. `sowa run` ma zawsze jeden. `SOWA_THREADS=1` też zostawia jeden.
- **`log = false` wyłącza wiersz o każdym zapytaniu.** Przydaje się, gdy log pisze już serwer przed programem, np. nginx. Błędy programu dalej trafiają na stderr.
- **`sowa review` pokazuje oba pola**: `procesy: 8, bez logu zapytań`.

Ile to daje i co odrzuciliśmy: [rationale-2027.md](rationale-2027.md#kilka-procesów-serwera-2027-01-02).

##### Plik w odpowiedzi

Fakturę PDF, obrazek albo eksport CSV program wysyła jako `File`:

```
type Response = Ok(body: File) | NotFound(body: String)

fn show_invoice(number: String, db: Db) -> Response
  invoice = find_invoice(number, db) as Invoice or return NotFound(body: "nie ma takiej faktury")
  return Ok(body: File(name: number + ".pdf", content: invoice_pdf(invoice)))
```

- **Rodzaj pliku wynika z końcówki nazwy.** Przeglądarka otwiera `pdf`, `png`, `jpg`, `gif`, `webp`, `avif` i `txt`, a resztę zapisuje na dysku, np. `csv`, `zip` i `xlsx`.
- **`html` i `svg` też tylko się zapisują.** Może w nich być skrypt, a otwarty pod adresem programu działałby w imieniu zalogowanej osoby. Stronę wysyłaj jako `Html`.
- **Nazwa może pochodzić od użytkownika.** Serwer zamienia w niej `/`, `\`, `"`, znaki sterujące i zmieniające kierunek pisma na `_`. Polskie litery i spacje zostają, a pusta nazwa to `file`.
- **Same `Bytes` w `body` to błąd kompilacji**, bo nie wiadomo, co to za plik.

##### Nagłówki i ciasteczka

Program czyta tylko te nagłówki i ciasteczka, które wymieni w typie. Każda nazwa to pole typu `String | NoField`, bo zapytanie może przyjść bez niej:

```
type Headers
  authorization: String | NoField

type Cookies
  session: String | NoField

type Request
  method: Method
  path: String
  body: String
  headers: Headers
  cookies: Cookies

type Response = Ok(body: Html) | Redirect(to: String, cookies: Cookies) | Unauthorized(body: String)
```

Pole `cookies` w odpowiedzi mówi, jakie ciasteczka ma mieć przeglądarka. Tekst ustawia ciasteczko, a `NoField` je usuwa:

```
return Redirect(to: "/", cookies: req.cookies with session: key)
return Redirect(to: "/login", cookies: req.cookies with session: NoField)
```

- **Odpowiedź bez pola `cookies` niczego nie zmienia.** Serwer wysyła tylko te ciasteczka, które różnią się od przysłanych, więc `cookies: req.cookies` też nic nie zmienia.
- **Ciasteczko jest zawsze bezpieczne.** Skrypt na stronie go nie odczyta (`HttpOnly`), a obca strona nie wyśle go z formularzem (`SameSite=Lax`). Poza własnym komputerem działa tylko przez HTTPS (`Secure`). Tych ustawień nie da się osłabić.
- **Ciasteczko żyje 400 dni**, bo dłużej nie pozwalają przeglądarki. Kiedy wygasa sesja, decyduje program, np. według daty zapisanej w bazie.
- **Wartość to dowolny tekst.** Serwer sam zapisuje znaki specjalne jako `%XX` i tak samo je odczytuje. Nazwa z wartością może mieć najwyżej 4096 bajtów, a dłuższe ciasteczko to błąd programu.
- **Wartość od użytkownika można zmienić w przeglądarce.** W ciasteczku trzymaj klucz sesji, a nie nazwisko albo uprawnienia. Resztę zapisz w bazie pod tym kluczem.
- **Nazwa nagłówka to małe litery i `_` zamiast `-`**: `mcp_protocol_version` to `MCP-Protocol-Version`. Powtórzony nagłówek wychodzi jako jeden tekst z przecinkami. Ciasteczko ma w kodzie tę samą nazwę co w przeglądarce.
- **Innych nagłówków program nie ustawia.** `Unauthorized` dostaje od serwera `WWW-Authenticate: Bearer`, a `MethodNotAllowed` nagłówek `Allow`.
- **Opis błędu programu nie pokazuje nagłówków ani ciasteczek**, bo są w nich hasła. Zamiast wartości stoi `Cookies(…)`, a gdy program podał ją dalej, np. `user_of(key = …)`. Widać za to, co program sam z niej policzył, np. skrót, i klucz, który dopiero utworzył.
- **Logowanie sprawdzi zwykły `example`**: `handle(...) == Redirect(to: "/", cookies: Cookies(session: "k1"))`. W `test` ciasteczka z odpowiedzi można podać w następnym zapytaniu.

Na własnym komputerze przez zwykłe HTTP Safari zapisze tylko ciasteczko z odpowiedzi na formularz albo inny `POST`, `PUT`, `PATCH` lub `DELETE`. Chrome i Firefox zapiszą każde.

##### Żądania z obcej strony

Obca strona może wysłać formularz na adres Twojego serwera, a przeglądarka zalogowanej osoby wyśle go w jej imieniu. Dlatego serwer odpowiada 403 na `POST`, `PUT`, `PATCH` i `DELETE`, które przeglądarka wysłała ze strony pod innym adresem. Program takiego zapytania nie widzi i nie musi dodawać do formularzy ukrytych pól z kodem.

- **`GET` przechodzi zawsze**, bo każdy może zrobić link do Twojej strony. Niczego więc nie zapisuj ani nie usuwaj po `GET`.
- **Inny program przechodzi**, np. webhook, `curl` albo aplikacja w telefonie. Tylko przeglądarka mówi, z jakiej strony wysyła.
- **Adres z `cors` przechodzi.** Trzeba go podać także wtedy, gdy obca strona odsyła do Ciebie klienta przez `POST`, np. po płatności.
- **Poddomena to też inny adres.** `app.example.com` nie wyśle formularza do `api.example.com` bez `cors`.
- Za reverse proxy bez HTTPS serwer musi dostać `Host`, który wpisał użytkownik.

##### Zapytanie, które czeka na sieć

Gdy zapytanie czeka na odpowiedź z `Http`, na wysłanie e-maila albo na serwer z `Tcp`, np. na PostgreSQL, serwer obsługuje następne. Kod wygląda zwyczajnie, bez `async` i bez blokad:

```
fn send(number: String, db: Db, ksef: Http) -> Response
  invoice = db.get<Invoice>("invoices", key: number) as Invoice or return NotFound(body: number)
  if invoice.sent
    return BadRequest(body: "już wysłana")
  answer = ksef.post("/invoices", number) as HttpResponse or return BadGateway(body: "KSeF nie odpowiada")
  db.save("invoices", key: number, value: invoice with sent: true)
  return Ok(body: answer.body)
```

- **Dane, które zapytanie przeczytało przed wysłaniem i zapisze po nim, są do jego końca jego.** Drugie kliknięcie „wyślij” dla tej samej faktury czeka, a potem widzi `sent: true`. Faktura nie wyjdzie dwa razy i żaden zapis nie zginie. Inna faktura nie czeka.
- **Zwykły odczyt nigdy nie czeka.** Gdy zapytanie zapisało coś przed wysłaniem, inne mogą to już zobaczyć.
- **Czekanie w `db.transaction` to błąd kompilacji.** Dotyczy `Http`, `Tcp` i `clock.sleep`, także w funkcji, którą transakcja wywołuje. Transakcja trzyma całą bazę, więc czekaliby wszyscy. Wysyłaj przed transakcją albo po niej.
- **Transakcja, która zapisuje też do drugiej bazy**, czeka najpierw na koniec wszystkich zapytań, które trzymają jakieś dane.
- **`threads.map` i skrót hasła w `db.transaction` liczą na miejscu.** Transakcja trzyma całą bazę, więc inne zapytania wtedy czekają. Policz przed transakcją.
- **Baza za `Tcp` sama pilnuje swoich danych.** Między dwoma zapytaniami SQL może wejść inne zapytanie do serwera i zmienić ten sam wiersz. Zapis, który zależy od odczytu, zmieść w jednym zapytaniu SQL, np. `update accounts set balance = balance - $1 where id = $2 and balance >= $1`. `postgres.transaction` tu nie pomoże: bierze listę zapytań znaną z góry, więc żadne nie może zależeć od wyniku poprzedniego.
- **Obcy serwer ma 10 s na odpowiedź.** Potem program dostaje `HttpError`. Czas, gdy serwer przez co najmniej sekundę zajmuje się czymś innym, np. długim liczeniem, się nie liczy.
- **Dwa zapytania, które potrzebują nawzajem swoich danych**, nie czekają na siebie bez końca. Jedno może się skończyć błędem „wartość zmieniła się, gdy żądanie czekało na odpowiedź z sieci”.
- **Zatrzymany serwer kończy zapytania, które już zaczął**, także te, które czekają na sieć ([niżej](#zatrzymanie-serwera)). Po awarii, np. braku prądu, nie dokończy ich nikt. Gdy faktura wyszła, a program stanął przed `save`, w bazie nie ma śladu wysyłki.
- Naraz może czekać 4000 zapytań, a na macOS 900 połączeń z obcymi serwerami. E-maili wysyła się naraz najwyżej 32. Reszta czeka w kolejce.
- Działa to tak samo w `sowa run`, w programie z `sowa build` i z `--native`. `SOWA_THREADS=1` przywraca obsługę po jednym.

Jak to działa i co odrzuciliśmy: [rationale-2027.md](rationale-2027.md). Przykład ze stroną: [examples/server](../examples/server/).

##### Pauza: `clock.sleep`

`clock.sleep(ms)` czeka tyle milisekund. Przydaje się, gdy trzeba o coś zapytać jeszcze raz:

```
fn wait_for_courier(number: Int, clock: Clock, courier: Http) -> Ready | NotReady
  for delay in [100, 500, 2000]
    answer = courier.get("/orders/" + to_string(number)) as HttpResponse or return NotReady
    if answer.body == "ready"
      return Ready
    clock.sleep(delay)
  return NotReady
```

- **W serwerze czeka tylko to zapytanie**, a serwer obsługuje następne. Dane trzyma tak samo, jak przy czekaniu na sieć. Czas pauzy liczy się do `max_request_seconds`.
- **W testach pauza nie trwa.** `clock.sleep(3000)` przesuwa zegar z `[resources.test]` o 3 s i program idzie dalej.
- Zero i liczba ujemna nic nie robią.

##### Praca w tle: `background`

Wysłanie faktury nie musi trzymać przeglądarki. Strona zapisuje w bazie, co jest do zrobienia, a robi to funkcja podana jako `background`:

```
fn main(db: Db, ksef: Http, web: Server)
  web.serve(req => handle(req, db), background: () => send_waiting(db, ksef))
```

`() => …` to lambda bez parametru. Działa tylko tutaj.

- **Serwer woła tę funkcję w kółko, sekundę po końcu poprzedniego wywołania.** Pierwszy raz od razu po starcie, więc kończy to, co zostało sprzed restartu. Dwa wywołania nigdy nie trwają naraz. Gdy chcesz zrobić więcej bez przerwy, napisz w funkcji pętlę.
- **Gdy nie ma nic do zrobienia, funkcja ma się skończyć.** Czekanie w środku, np. `while true` z `clock.sleep`, wstrzymałoby [zatrzymanie serwera](#zatrzymanie-serwera) aż do drugiego sygnału.
- **Jedno wywołanie jest jak jedno zapytanie.** Gdy czeka na sieć, serwer obsługuje strony, a długie liczenie wstrzymuje wszystkich. Obowiązuje je `max_request_seconds`.
- **Błąd programu kończy tylko jedno wywołanie.** Szczegóły trafiają na stderr, a następne rusza po sekundzie. Co już jest w bazie, zostaje, więc nic nie trzeba wznawiać.
- **Wyniku nikt nie czyta.** `return` z wartością to błąd kompilacji, tak samo jak pominięty błąd, np. samo `() => ksef.post("/a", "x")`. Co się nie udało, zapisz w bazie albo w logu.
- **Po wysyłce nie zapisuj w kolekcji, którą przed wysyłką czytało `all`.** Dane, które wywołanie przeczytało i potem zapisze, są do jego końca jego. Przy `all` to cała kolekcja, więc każda strona, która chce w niej coś zapisać, czekałaby na KSeF. Trzymaj osobno listę numerów do wysłania i skreślaj z niej na początku następnego wywołania, jak w [examples/outbox](../examples/outbox/impl/outbox.impl.sowa).
- **Po awarii wysyłka może się powtórzyć.** Gdy faktura wyszła, a program padł przed `save`, następne wywołanie wyśle ją drugi raz. Druga strona musi rozpoznać powtórkę, np. po numerze.
- **Każdy uruchomiony serwer ma swoją pracę w tle**, jedną także przy [kilku procesach](#kilka-procesów-serwera). Dwa serwery z jedną bazą wysłałyby więc to samo dwa razy. Wtedy zadania trzyma [`sojob`](https://github.com/sowalang/sojob): każde bierze tylko jeden proces. `sojob` ponawia też z coraz dłuższą przerwą. W `background` wołaj `sojob.try_next`, które oddaje `NoJob`, gdy nic nie czeka. `sojob.next` jest dla osobnego procesu, bo samo czeka na zadanie.

W testach woła się tę funkcję wprost. Jedno wywołanie w teście to jedno wywołanie w serwerze, a atrapy pochodzą z `[resources.test]`:

```
test Strona widzi, że faktura wyszła
  handle(Request(method: Post, path: "/invoices/7"), db) is Accepted
  send_waiting(db, ksef)
  handle(Request(method: Get, path: "/invoices/7"), db) == Ok(body: Invoice(number: "7", state: Sent))
```

Dlaczego tak, a nie jak w Erlangu: [rationale-2027.md](rationale-2027.md#praca-w-tle-obok-serwera-2027-01-02). Cały program: [examples/outbox](../examples/outbox/).

##### Zatrzymanie serwera

Ctrl+C i zwykłe zatrzymanie przy wdrożeniu (`SIGTERM`, np. z `systemctl stop` i `docker stop`) nie przerywają pracy w połowie:

- **Serwer przestaje przyjmować nowe połączenia, a zaczęte zapytania i zaczętą pracę w tle kończy.** Nowej pracy w tle już nie zaczyna. Gdy jest na co czekać, wypisuje `Sowa: kończę to, co zaczęte; następne Ctrl+C kończy od razu`.
- **Drugi sygnał kończy program od razu.** `docker stop` po 10 s, a Kubernetes po 30 s zabijają program bez pytania. Dłuższej pracy ustaw tam więcej czasu albo ogranicz ją przez `max_request_seconds`.

#### Zasoby: `[resources]` w `sowa.toml`

Uprawnienia, które program w ogóle dostaje, wymienia `sowa.toml`:

```toml
[resources]
db    = { type = "Db", url = "postgres://localhost/invoices" }
clock = { type = "Clock" }
mail  = { type = "Tcp", url = "smtp://smtp.webid.pl:587?from=faktury@webid.pl", only = ["mailer"] }
```

```
fn main(db: Db, clock: Clock, mail: Tcp)
```

- **Zasób bez ustawień nie potrzebuje wpisu.** `Terminal`, `Window`, `Speaker`, `Threads`, `Clock` i `Random` działają od razu, gdy są parametrem `main` w `src/`, a wpis `clock` wyżej można pominąć. Wpis jest potrzebny, gdy jest co ustawić: adres, katalog, `seed_env`.
- Runtime przekazuje zasoby do `main` według nazw parametrów. Parametr bez zasobu o tej nazwie albo zasób innego typu to błąd kompilacji.
- Skoro uprawnienia nie da się utworzyć w kodzie, `mail` w każdej funkcji to `smtp.webid.pl:587`. Biblioteka [mailer](https://github.com/sowalang/mailer), która wysyła e-maile, też nie poda innego adresu. Człowiek zatwierdza raz: „faktury wolno wysyłać przez smtp.webid.pl”.
- `Http` łączy się tylko z serwerem z `url`, a kod podaje samą ścieżkę: `ksef.post("/invoices", body)`. Zob. [Zapytania do serwera](#zapytania-do-serwera-http).
- **`Random` bez `seed` i `seed_env` bierze ziarno z systemu**, więc liczb nie da się odgadnąć z chwili startu. Do kluczy i tak służy tylko [`random.token()`](#losowanie).
- `Tcp` też łączy się tylko z serwerem z `url`. Zob. [Połączenie z serwerem](#połączenie-z-serwerem-tcp).
- **`only` mówi, w których modułach wolno używać zasobu**, czyli wywołać jego metodę. Pole jest nieobowiązkowe i działa przy każdym typie zasobu:

  ```toml
  ksef = { type = "Http", url = "https://ksef.example/api", only = ["ksef"] }
  ```

  - `"ksef"` to `src/ksef.sowa` i `impl/ksef.impl.sowa`, a moduł w katalogu to np. `"tax/rate"`. Biblioteka jest jednym modułem i ma nazwę z `[libraries]`, np. `only = ["postgres"]`. Moduł, którego nie ma, to błąd.
  - Przekazać zasób dalej może każdy. `main` woła `send(invoice, ksef)`, choć nie ma go na liście, ale `ksef.post(...)` w `main` albo w `impl/orders.impl.sowa` to błąd kompilacji.
  - Reguła dotyczy tego jednego zasobu, a nie typu. Drugi `Http` ma swoją listę albo żadnej.
  - `only` nie pilnuje, co moduł z listy wysyła. Zmniejsza liczbę plików, które trzeba pod tym kątem przeczytać.
  - Przykładów i testów `only` nie dotyczy, bo dostają zasoby z `[resources.test]`.
- `sowa run` przekazuje te same adresy do runtime jako jedyne dozwolone połączenia. Przy kompilacji do TypeScriptu i uruchamianiu w Deno: `--allow-net=smtp.webid.pl:587,localhost:5432`. To druga linia obrony, na wypadek błędu w kompilatorze.
- Nowy zasób to zmiana w `sowa.toml` albo w sygnaturze `main` w `src/`, a oba są pod CODEOWNERS.

Listy „który plik może mieć jakie uprawnienia” nie trzeba prowadzić. Pokazują to sygnatury w `src/`: jeśli żadna funkcja w `src/invoice.sowa` nie ma uprawnień, cały moduł jest czysty, razem z funkcjami pomocniczymi w `impl/`, bo nie mają skąd ich dostać.

#### Zapytania do serwera: `Http`

Metody to `get`, `post`, `put`, `patch` i `delete`. Wszystkie biorą ścieżkę, a `post`, `put` i `patch` także treść. Wynik to `HttpResponse | HttpError`:

```
type KsefHeaders
  authorization: String
  x_request_id: String | NoField

fn close_session(id: String, token: String, ksef: Http) -> HttpResponse | HttpError
  headers = KsefHeaders(authorization: "Bearer " + token, x_request_id: NoField)
  return ksef.delete("/sessions/" + id, headers: headers)
```

- **Ścieżka nie zmienia serwera.** Jest pusta albo zaczyna się od `/` lub `?`. Inna, np. `@inny.pl/x`, daje `HttpError`, także w testach z atrapą. Runtime nie idzie też za przekierowaniem: program dostaje je jako zwykłą odpowiedź, np. ze statusem 302.
- **Nagłówki to rekord w argumencie `headers`**, zawsze podanym z nazwą. Można go pominąć. Pole `x_request_id` to nagłówek `X-Request-Id`: `_` zamienia się w `-`, a każda część zaczyna się wielką literą. Serwery nie rozróżniają w nazwach wielkich i małych liter.
- **Pole ma typ `String` albo `String | NoField`.** Przy `NoField` nagłówek nie jest wysyłany.
- **Wartości nagłówków nie ma w [opisie błędu programu](#nagłówki-i-ciasteczka)**, bo bywają w nich hasła. Zamiast nich stoi `KsefHeaders(…)`. Dotyczy to każdego typu, który program albo biblioteka podaje w `headers:`, także przed pierwszym zapytaniem. Nazwa typu jest dowolna. Token w zwykłym parametrze, jak `token: String` wyżej, opis pokazuje.
- **Trzy nagłówki runtime dodaje sam**: `Content-Type: application/json`, `User-Agent: sowa`, a przy `token_env` w `sowa.toml` także `Authorization: Bearer …`. Nagłówek z kodu zastępuje taki sam dodany przez runtime.
- **Nagłówki połączenia to błąd kompilacji**, np. `host`, `content_length` i `connection`. Ustawia je samo połączenie, a własny `host` mógłby zmienić serwer.
- **Wartość ze znakiem sterującym, np. z końcem linii, daje `HttpError`**, także w testach z atrapą. Inaczej tekst od użytkownika mógłby dopisać do zapytania następny nagłówek.
- **Odpowiedź może mieć do 64 MB**, a dłuższa to `HttpError`. W logu o błędzie nie ma wartości nagłówków ani części adresu po `?`, bo bywają w nich hasła i kody.
- **Atrapa nie dostaje nagłówków.** `HttpRequest` ma tylko `method`, `path` i `body`. Nagłówki sprawdzisz przez `example` przy funkcji, która je tworzy.

#### Połączenie z serwerem: `Tcp`

`Tcp` służy do pisania bibliotek, które rozmawiają z serwerem jego własnym protokołem. Aplikacja zwykle tylko przekazuje go bibliotece, np. [postgres](https://github.com/sowalang/postgres) do bazy albo [mailer](https://github.com/sowalang/mailer) do e-maili:

```toml
[resources]
db = { type = "Tcp", url = "postgres://db.webid.pl:5432/sklep", login_env = "DB_LOGIN", only = ["postgres"] }
```

```
fn count_people(db: Tcp) -> Int | postgres.QueryFailed | TcpError
  return (try postgres.query("select id from people", [], db)).count
```

- **`url`** ma nazwę protokołu, serwer i port, a dalej to, co czyta biblioteka. Hasła tu nie ma: **`login_env`** wskazuje zmienną środowiskową z tekstem `użytkownik:hasło`.
- **TLS jest obowiązkowy**, poza serwerem na tym samym komputerze. Certyfikat i nazwa serwera są zawsze sprawdzane i nie da się tego wyłączyć. Gdy certyfikat podpisał własny urząd firmy, jego plik podaje **`ca = "certs/ca.pem"`**. Z `ca` TLS jest obowiązkowy także na tym samym komputerze.
- **Połączenie jest jedno** i zostaje otwarte do końca programu. Zerwane biblioteka otwiera od nowa.
- **Serwer otwiera do 10 połączeń**, dopiero gdy są potrzebne. Jedna rozmowa, od `open()` do `done()` albo `close()`, ma połączenie dla siebie. Gdy wszystkie są zajęte, następna czeka w kolejce.

| Metoda | Co robi |
|---|---|
| `open()` | zaczyna rozmowę i łączy, jeśli trzeba; `true` to nowe połączenie, na którym trzeba się zalogować |
| `start_tls()` | przechodzi na TLS |
| `push(bytes)` | dokłada dane do wysłania, nie czeka na odpowiedź |
| `ask(bytes)` | wysyła dane i zwraca początek odpowiedzi |
| `more()` | zwraca następny kawałek odpowiedzi |
| `done()` | odpowiedź jest cała, koniec rozmowy; połączenie czeka na następną |
| `close()` | zamyka połączenie |
| `url()`, `login()`, `needs_tls()` | ustawienia zasobu |
| `remember(key, bytes)`, `recall(key)` | pamięć połączenia, np. numery zapamiętanych zapytań; znika razem z nim |
| `nonce()` | losowe bajty do logowania |

`login`, `open`, `start_tls`, `ask` i `more` mogą zwrócić `TcpError`, a powód jest na stderr.

**Gdy serwer zamknie nieużywane połączenie**, np. po restarcie, `open()` to zauważa i łączy się od nowa. Nie pomoże to tylko wtedy, gdy zamknie je dokładnie w chwili, w której wychodzi pytanie. Wtedy `ask` albo `more` zwraca `TcpError`, a program nie wie, czy serwer dostał pytanie. Sowa nie wysyła go drugi raz, bo mogłaby coś zapisać dwa razy.

#### Limity programu: `[program]` w `sowa.toml`

Kto uruchamia cudzy program, może ustawić, jak długo ma działać i ile pamięci zająć:

```toml
[program]
max_seconds = 10        # po tylu sekundach program się kończy
max_memory_mb = 256     # tyle pamięci może zająć (1 MB to 1024 × 1024 bajtów)
max_request_seconds = 5 # tylko serwer: tyle może trwać jedno zapytanie albo jedno wywołanie background
```

- Wartości to liczby całkowite od 1 do 1000000000. Bez sekcji `[program]` limitów nie ma.
- **Gospodarz może limit tylko obniżyć.** Przy uruchamianiu podaje `SOWA_MAX_SECONDS`, `SOWA_MAX_MEMORY_MB` albo `SOWA_MAX_REQUEST_SECONDS`. Obowiązuje mniejsza z dwóch wartości. Zła wartość zmiennej sprawia, że program się nie uruchamia.
- Po przekroczeniu program wypisuje na stderr powód i skąd jest limit, np. `[sowa] program działał dłużej niż 10 s (max_seconds w sowa.toml)`, i kończy się z kodem 124 (czas) albo 137 (pamięć).
- Czas to zwykły zegar od startu programu, razem z czekaniem na klawiaturę i sieć. Serwer też zatrzyma się po `max_seconds`.
- **`max_request_seconds` liczy czas jednego zapytania w serwerze**, więc wymaga zasobu `Server`:
  - `clock.sleep` kończy się po tym czasie razem z zapytaniem, z kodem 503,
  - czekanie na `Http` i `Tcp`, także w kolejce, kończy się wtedy zwykłym błędem (`HttpError`, `TcpError`), więc program może jeszcze zapisać, że się nie udało,
  - po takim błędzie nie wiadomo, czy druga strona nie dostała wiadomości: mogła ją przyjąć, a tylko nie zdążyć odpowiedzieć,
  - próba wysłania czegoś po tym czasie kończy zapytanie kodem 503,
  - czas liczy się od chwili, gdy serwer zaczyna zapytanie, więc nie obejmuje czekania, aż skończy liczyć poprzednie,
  - `threads.map` wysyła naraz tylko w programie z `sowa build` i `run --release`. W `sowa run` i z `--native` wysyła po kolei, więc to samo zapytanie może się tam nie zmieścić w limicie,
  - liczenie w `threads.map` kończy się po tym czasie razem z zapytaniem, z kodem 503, a serwer działa dalej. Wątek sprawdza czas przed każdym elementem, w pętli `while` i w rekurencji. Jeden element, który ma tylko długie pętle `for` i trwa ponad dwa razy dłużej niż limit, kończy cały program z kodem 124,
  - jedno wywołanie funkcji z [`background`](#praca-w-tle-background) podlega tym samym regułom. Zamiast kodu 503 jest wiersz na stderr, a następne wywołanie rusza po sekundzie,
  - zapytanie, które tyle samo czasu liczy bez przerwy poza `threads.map`, kończy cały program z kodem 124. Nie da się go bezpiecznie przerwać w połowie, a serwer i tak nikomu wtedy nie odpowiada. Program na serwerze powinno więc wznawiać coś z zewnątrz, np. systemd.
- Limitów pilnuje osobny wątek, którego bez limitów nie ma. Program bez nich działa tak samo szybko jak przedtem.
- Pamięć jest mierzona co 0,2–50 ms, tym częściej, im bliżej limitu, więc program może go przekroczyć o kilka MB. Na macOS liczy się to, co pokazuje Monitor aktywności, a na Linuksie RSS, bez pamięci przeniesionej do swapu.
- Limity działają w `sowa run` i w programie z `sowa build`, także z `--native`. Nie dotyczą `sowa check` i `sowa test`. W WebAssembly ich nie ma, bo czasu i pamięci pilnuje przeglądarka albo inny program, który go uruchamia.
- `sowa review` pokazuje podniesienie i usunięcie limitu jako osłabienie.

**To nie jest pełna piaskownica.** Typy i uprawnienia ograniczają, do czego program sięga, a limity, ile czasu i pamięci zużywa. Nie ograniczają miejsca na dysku, liczby zapytań ani obciążenia procesora. Biblioteka w Ruście i błąd w kompilatorze są poza tą ochroną. Autor programu wybiera też `[resources]`, więc gospodarz musi je przeczytać. Przy naprawdę obcym kodzie potrzebna jest jeszcze izolacja w systemie, np. osobne konto albo kontener.

#### Zasoby w testach: `[resources.test]`

Przykład funkcji z uprawnieniem potrzebuje bazy, zegara albo serwera. `sowa test` bierze je z `[resources.test]`:

```toml
[resources.test]
db    = { type = "Db", url = "memory" }
clock = { type = "Clock", now = "2026-09-27T10:00:00" }
ksef  = { type = "Http", fake = "ksef_fake" }
```

```
fn issue_invoice(form: InvoiceForm, db: Db, clock: Clock) -> Invoice(value.status == Issued) | IssueError
  example
    line = LineForm(name: "Usługa", quantity: "1", unit_net: "100", vat: "23")
    form = InvoiceForm(buyer_name: "Firma", buyer_nip: "123-456-32-18", buyer_email: "biuro@webid.pl", lines: [line])
    invoice = try issue_invoice(form, db, clock)
    invoice.number == "FV/2026/0001"
```

| Typ | W `[resources.test]` |
|---|---|
| `Db`, `DbRead` | `url = "memory"`: pusta baza w pamięci |
| `Clock` | `now = "..."`: stały czas, taki sam z `clock.now()` i `clock.utc()`. `clock.elapsed_ms()` zaczyna od zera. `clock.sleep` nie czeka, tylko przesuwa oba |
| `Random` | `seed = 1`: te same liczby i klucze przy każdym uruchomieniu |
| `Log` | zawsze w pamięci |
| `Http` | `fake = "nazwa_funkcji"`: atrapa serwera (zob. niżej) |
| `Tcp` | `fake = "nazwa_funkcji"`: atrapa serwera (zob. niżej) |
| `Files` | `dir = "memory"`: pusty katalog w pamięci, albo `static = "impl/templates"`: te same pliki co w programie |
| `ExecutableFiles` | `dir = "memory"`: nic nie trafia na dysk, a przykład widzi tylko wynik zapisu |
| `Terminal` | `args = ["dane.txt"]`, `input = "raz\ndwa\n"`: argumenty i wejście, domyślnie puste; to, co program wypisze, ginie, a `exit` to błąd testu. Wynik całego programu sprawdza [`run_main`](#test-całego-programu-run_main) |
| `Window` | bez wpisu: okna nie ma, klawiszy nikt nie naciska, a pierwszy `show` je zamyka, więc pętla z `is_open` przechodzi raz |
| `Speaker` | bez wpisu: nic nie gra, a próbki są sprawdzane tak samo |
| `Threads` | bez wpisu: `map` liczy po kolei |

Reguły:

- **W przykładzie nazwa uprawnienia to zasób testowy.** `db` w przykładzie to baza z `[resources.test]`. W `property` i `proof` tak samo: dane generuje się tylko dla zwykłych parametrów.
- **Każdy przykład dostaje świeże zasoby.** Pusta baza i zegar ustawiony na `now`, także dla każdego przypadku w `property` i `proof`. Przykłady nie zależą od siebie ani od kolejności, więc `FV/2026/0001` jest zawsze pierwszym numerem.
- **Przykład może mieć kilka linii.** Samo słowo `example`, a pod nim blok z wcięciem, jak przy `desc`. Linia, która nie jest przypisaniem, jest sprawdzeniem, także w pętli, w `if`, w `match` i w lambdzie. Test przechodzi, gdy wszystkie wykonane sprawdzenia są prawdziwe. Wywołanie, które nic nie zwraca, np. `db.save(…)`, to zwykły krok. `try` przy błędzie kończy test porażką i pokazuje ten błąd. Tak samo działa blok `sowa` w `.md`. Limit długości to `example_lines`.
- **Atrapa zewnętrznego serwera to czysta funkcja.** `fake = "ksef_fake"` wskazuje funkcję z `tests/` bez uprawnień: `fn ksef_fake(req: HttpRequest) -> HttpResponse`. Jest czysta, więc to samo zapytanie daje zawsze tę samą odpowiedź. Dla `Tcp` to `fn db_fake(sent: Bytes) -> Bytes`: dostaje bajty wysłane do serwera, a zwraca jego odpowiedź.
- **Atrapa stoi w całości w `tests/`**, np. w `tests/fakes.test.sowa`, bo to [kod tylko do testów](#funkcje-tylko-do-testów). W `src/` albo `impl/` to błąd kompilacji. Gdy biblioteka ma gotową atrapę, np. `postgres.fake`, funkcja w `tests/` ją woła.
- **Człowiek czyta atrapę.** Zapisuje ona założenia o cudzym serwerze, a testy przechodzą tylko wobec tych założeń. Atrapa, która wszystko przyjmuje, ułatwiłaby agentowi testy, więc `sowa review` wymienia każdą nową i zmienioną, a po zatwierdzeniu PR jej zmiana wymaga zgody.
- **Te same nazwy i typy co w `[resources]`.** Zasób testowy innego typu to błąd kompilacji. Brak zasobu testowego to błąd tylko wtedy, gdy potrzebuje go jakiś przykład. `Terminal` bez wpisu ma w testach puste argumenty i wejście, `Window`, `Speaker` i `Threads` wpisu nie mają nigdy, a `Clock` i `Random` potrzebują `now` i `seed`, żeby wynik był zawsze ten sam.
- **Biblioteka ma tylko `[resources.test]`.** Jej przykłady i testy potrzebują uprawnień, ale w programie dostaje je od aplikacji.
- **Testy i program nie dzielą zasobów.** `sowa test` nigdy nie używa `[resources]`, a `sowa run` nigdy nie używa `[resources.test]`. W testach runtime nie dostaje żadnego adresu w `--allow-net`, więc test nie połączy się z prawdziwym serwerem nawet przez pomyłkę.
- **Zmiana zasobu testowego albo atrapy zmienia istniejące testy**, więc `sowa review` pokazuje ją w kategorii „usunięty test”.

#### Funkcje przyjmujące funkcje

Lambda może użyć uprawnienia z otoczenia:

```
fn save_all(invoices: List<Invoice>, db: Db)
  invoices.each(i => save_invoice(i, db))
```

`each` nie ma w sygnaturze żadnego uprawnienia. Może zrobić tylko to, co przekazana funkcja, a tę wywołujący mógł zbudować tylko z uprawnień, które sam ma. Pełna reguła brzmi więc tak: funkcja, która nie ma w parametrach ani uprawnień, ani funkcji, jest czysta. Funkcja z parametrem-funkcją może zrobić to, co ta funkcja, i nic więcej.

Dzięki temu sygnatura `map` czy `each` zostaje prosta. Przy efektach w sygnaturze (`effects Net`) trzeba by efektów generycznych, jak wiersze efektów w Koce.

### Specyfikacja i kod

Szczegóły, zagrożenia i porównanie z innymi językami: [specification.md](specification.md).

Człowiek zatwierdza specyfikację, a kodu nie czyta. Specyfikacja leży w `src/`, a ciała funkcji w `impl/`:

Te katalogi, i `docs/` na opisy, są domyślne, więc najkrótszy `sowa.toml` ma tylko nazwę:

```toml
[project]
name = "hello"
```

Inny katalog podaje się w `[project]`, np. `src = "spec"`.

Obrazki projektu, np. zrzut ekranu do README, leżą w `assets/`. Nie trzeba ich nigdzie wpisywać. `assets/icon.png` to ikona aplikacji na telefon (`sowa build --target ios` i `--target android`): kwadratowy PNG bez przezroczystości, najlepiej 1024 na 1024.

Plik w `src/` to specyfikacja modułu, bez ciał funkcji, i ma rozszerzenie `.sowa`. Plik w `impl/` ma tę samą nazwę i rozszerzenie `.impl.sowa`. Powtarza linię `fn`, a pod nią ma kod:

```
// src/types.sowa
fn read_nip(input: String) -> Nip | InvalidNip
  desc Zamienia NIP wpisany przez użytkownika (z kreskami lub spacjami) na Nip.

  example read_nip("123-456-32-18") == "1234563218"
  example read_nip("123") == InvalidNip

// impl/types.impl.sowa
fn read_nip(input: String) -> Nip | InvalidNip
  digits = remove(remove(input, "-"), " ")
  return digits as Nip or return InvalidNip
```

- Sygnatura w `impl/` musi być identyczna jak w `src/`, razem z uprawnieniami. Zmiana sygnatury wymaga więc zmiany w `src/`, a ta zgody człowieka.
- `impl/` może mieć własne funkcje pomocnicze i typy. Są prywatne: spoza modułu widać tylko `src/`. Funkcja pomocnicza dostaje uprawnienie tylko od funkcji z `src/`, która je ma.
- `example`, `property` i `proof` w `src/` to specyfikacja, a w `impl/` własne testy agenta. Gdy testów jest dużo, trafiają do [`tests/`](#testy-w-tests).
- Plik z rozszerzeniem z innego katalogu, np. `impl/types.sowa` albo `tests/types.sowa`, to błąd kompilacji.
- Kod spoza Sowy może być tylko w bibliotece z wpisem `rust = "…"` w `sowa.toml` ([biblioteki](#biblioteki)), a jego funkcje mają specyfikację w jej `src/`.
- `impl/` nie ma właściciela w CODEOWNERS i jest zwinięty w PR (`impl/** linguist-generated=true` w `.gitattributes`). `sowa check` sprawdza, czy CODEOWNERS obejmuje `src/`, `docs/`, `sowa.toml` i `docs.lock`.

Kod wybranego modułu można też czytać: wystarczy dopisać plik z `impl/` do CODEOWNERS i wyłączyć mu zwijanie w `.gitattributes` (`impl/numbering.impl.sowa -linguist-generated`). `sowa.toml` nic o tym nie wie.

### Testy w `tests/`

W `src/` stoją 1–3 przykłady na funkcję, te, które pomagają ją zrozumieć. Reszta testów leży w `tests/`, w plikach o tych samych ścieżkach co w `src/`, z rozszerzeniem `.test.sowa`. Zapis jest ten sam: linia `fn`, a pod nią `example`, `property` i `proof`:

```
// tests/sales/discounts.test.sowa
fn discount(quantity: Quantity) -> Percent
  example discount(1) == 0
  example discount(11) == 5
  example discount(49) == 5
```

| Gdzie | Co | Kto czyta | Zmiana albo usunięcie |
|---|---|---|---|
| `src/` | przykłady, bez których człowiek źle zrozumie funkcję | człowiek | wymaga zgody |
| `tests/` | przypadki brzegowe, naprawione błędy, testy całego programu | człowiek widzi podsumowanie w `sowa review` | wymaga zgody |
| `impl/` | robocze testy agenta, także funkcji prywatnych | nikt | dowolna |

- **Dopisać test do `tests/` wolno zawsze**, także po zatwierdzeniu PR. Nowy test niczego nie osłabia. W `sowa review` nowe testy funkcji to jedna linia, np. `sales.discount  5 nowych testów`.
- **Zmieniony albo usunięty test** stoi w `sowa review` na górze, jako „usunięty test”, a po zatwierdzeniu PR unieważnia zatwierdzenie. Test można przenieść do innego pliku w `tests/`.
- Pod `fn` z testami funkcji ze `src/` nie ma `desc`, `doc`, `why` ani ciała, a sygnatura jest taka sama jak w `src/`. Funkcje prywatne testuje się w `impl/`.
- `tests/` nie ma limitu liczby ani długości przykładów. Katalog nie jest obowiązkowy.

#### Funkcje tylko do testów

Funkcja z ciałem w `tests/` jest tylko do testów: woła ją `fake` z `[resources.test]`, test albo inna funkcja z `tests/`. `src/` i `impl/` nie mogą jej wołać, to błąd kompilacji. Z samego miejsca w projekcie widać więc, że to nie jest część programu.

```
// tests/fakes.test.sowa
fn ksef_fake(req: HttpRequest) -> HttpResponse
  desc Przyjmuje każdą fakturę.
  example ksef_fake(HttpRequest(method: Get, path: "/", body: "")).status == 404
  if req.path == "/invoices"
    return HttpResponse(status: 200, body: "{\"reference\": \"KSEF-1\"}")
  return HttpResponse(status: 404, body: "")
```

- Cała funkcja stoi w jednym miejscu: sygnatura, `desc`, `why`, testy i ciało. W `src/` nie ma po niej śladu.
- Funkcja pomocnicza zwraca wynik, a porównuje go test. Porównanie w osobnej linii funkcji to [błąd kompilacji](#funkcje).
- Plik może się nazywać dowolnie. Katalog liczy się tak jak w `src/`: funkcja z `tests/sales/` nazywa się `sales.nazwa`.
- Może wołać każdą funkcję programu, także prywatną z `impl/`.
- Nową funkcję wolno dopisać zawsze. Zmiana albo usunięcie ciała działa jak zmiana testu: w `sowa review` jest „usuniętym testem”, a po zatwierdzeniu PR wymaga zgody.
- Typy nie mogą stać w `tests/`, to błąd.

#### Test z kilku kroków: `test`

Test, który dotyczy kilku funkcji, nie pasuje pod żadną z nich. Zapisuje się go w `tests/` jako `test`, z opisem do końca linii i krokami pod spodem:

```
test Zapłacić fakturę można tylko raz
  line = Line(name: "Usługa", quantity: 1, unit_net: 100, vat: Vat23)
  form = InvoiceForm(buyer_name: "Firma", buyer_nip: "123-456-32-18", buyer_email: "biuro@webid.pl", discount: 0, lines: [line])
  invoice = try issue_invoice(form, db, clock)
  paid = try pay_from_bank(invoice, 123, db)
  paid.status == Paid
  pay_from_bank(paid, 123, db) == AlreadyPaid
```

Kroki działają jak w `example` na kilka linii: linia, która nie jest przypisaniem, jest sprawdzeniem, także w pętli, a błąd po `try` kończy test porażką. Zasoby z `[resources.test]` są świeże dla każdego testu i wspólne dla jego kroków. Opis trafia do komunikatu o błędzie, więc nie może się powtórzyć w pliku. Plik, w którym są same bloki `test`, może mieć dowolną nazwę. `test` działa tylko w `tests/`.

#### Test całego programu: `run_main`

`run_main` uruchamia `main` tak, jak zrobiłby to człowiek w terminalu, i oddaje to, co program wypisał:

```
test Program pyta o imię i wita
  r = run_main(input: "Marta\n")
  r.output == "Jak się nazywasz? Witaj, Marta!\n"
  r.code == 0

test Brak pliku to komunikat na stderr i kod 2
  r = run_main(args: ["count", "brak.csv"])
  r.errors == "bcsv: brak.csv: No such file or directory\n"
  r.code == 2
```

- `input` to tekst na wejściu, a `args` to argumenty. Oba podaje się z nazwą i oba można pominąć: wtedy są puste.
- Wynik to `ProgramResult` z polami `output: String` (stdout), `errors: String` (stderr) i `code: Int` (kod wyjścia).
- `main` dostaje zasoby z `[resources.test]`, te same co reszta testu. Można więc najpierw zapisać plik przez `files.write`, potem uruchomić program, a na końcu sprawdzić bazę. Drugie `run_main` w tym samym teście widzi dane z pierwszego.
- Działa w `example`, `test` i w bloku `sowa` w `.md`. W kodzie programu, w `property` i w `proof` to błąd kompilacji. Funkcja w programie nie może nazywać się `run_main`.
- `main` z zasobem `Server` działa bez końca, więc `run_main` go nie uruchomi. Taki program testuje się przez funkcję, która zamienia żądanie na odpowiedź, np. `handle(...)`.

### Katalogi w `src/`

Większy program dzieli się na katalogi, np. `src/catalog/`, `src/stock/` i `src/sales/`, z tymi samymi ścieżkami w `impl/`. Nazwa to wtedy ścieżka do pliku z kropkami, więc z samego kodu widać, który plik otworzyć. Nie ma `import`:

```
// src/main.sowa
fn sell(code: String, quantity: Quantity) -> String | catalog.product.Unknown | stock.level.TooFew

// impl/main.impl.sowa
fn sell(code: String, quantity: Quantity) -> String | catalog.product.Unknown | stock.level.TooFew
  product = try catalog.product.find(code)
  left = try stock.level.left_after(code, quantity)
  line = sales.Line(product: product, quantity: quantity)
  return sales.line.describe(line) + ", zostało: " + to_string(left)
```

| Gdzie leży | Co to jest | Jak się pisze |
|---|---|---|
| `src/types.sowa` | typ `Quantity` | `Quantity` |
| `src/sales/line.sowa` | funkcja `total` | `sales.line.total(x)` |
| `src/sales/line.sowa` | typ `Line`, czyli o nazwie pliku | `sales.Line` |
| `src/stock/level.sowa` | wariant `TooFew` | `stock.level.TooFew` |
| `src/sales/reports/yearly.sowa` | funkcja `total` | `sales.reports.yearly.total(x)` |

- **Bez przedrostka** jest tylko to, co leży w tym samym pliku albo wprost w `src/`. Wprost w `src/` trzyma się typy wspólne, np. `Quantity` w `src/types.sowa`. Do innego pliku, także w tym samym katalogu, pisze się całą nazwę od `src/`.
- **Typ o nazwie pliku jej nie powtarza.** `Line` z `sales/line.sowa` to `sales.Line`, a `InvoiceLine` z `billing/invoice_line.sowa` to `billing.InvoiceLine`. Tak samo jest z wariantem. Zapis `sales.line.Line` też działa i znaczy to samo, ale komunikaty i `sowa review` pokazują krótszy. Funkcje zawsze mają nazwę pliku.
- Dwa pliki w katalogu mogą mieć te same nazwy (`catalog.product.describe` i `sales.line.describe`). Nazwa z pliku wprost w `src/` nie może się powtórzyć w katalogu, więc `Quantity` wszędzie znaczy to samo. Wyjątek to [krótka nazwa](#krótka-nazwa-typu) typu z tego katalogu, bo to ten sam typ.
- Katalogów w katalogach może być dowolnie dużo, ale nazwa rośnie z każdym, więc zwykle wystarcza jeden poziom albo dwa.
- Nazwa katalogu i pliku w katalogu składa się z małych liter a-z, cyfr i `_`. Tak jak katalog wprost w `src/` nie może nazywać się zmienna, parametr ani biblioteka (tej można [nadać inną nazwę](#biblioteki)), więc lepiej `sales` niż `orders`, bo zmienna `orders` jeszcze się przyda. Nazwa pliku i dalszego katalogu niczego nie zajmuje.
- Do własnego typu wpisuje się cały typ z innego pliku w katalogu, a nie pojedynczy wariant. `to_string` i JSON pomijają katalog i plik.
- Tak samo pisze się w `docs/`: `{sales.discount.percent}` i `sales.discount.percent(49) == 5` w bloku `sowa`. Test `tests/sales/line.test.sowa` widzi nazwy z `sales/line.sowa` bez przedrostka, tak jak `impl/sales/line.impl.sowa`.

Mały program nie potrzebuje katalogów: pliki wprost w `src/` widzą się nawzajem bez przedrostków. Przykład z katalogami: [shop](../examples/shop/).

### Krótka nazwa typu

Typ z katalogu albo z biblioteki, którego program używa często, może dostać krótką nazwę. To jedna linia w `src/`:

```
// src/types.sowa
type Product = catalog.Product
type LocalPath = soweb.LocalPath
type Redirect = soweb.Redirect
```

- **To ten sam typ pod drugą nazwą.** `Product` i `catalog.Product` można mieszać, a `Product(code: …, name: …, price: …)` tworzy wartość tak samo jak `catalog.Product(…)`.
- **Działa też dla wariantu:** po trzeciej linii można pisać `Redirect(to: …)`, także w `match`. Jedna linia to jedna nazwa, więc typ nie przynosi krótkich nazw swoich wariantów.
- **Obowiązuje jak każdy typ z tego pliku:** wprost w `src/` w całym programie, a w katalogu w tym pliku, w jego kodzie w `impl/` i w jego testach.
- **Nazwa nie może być zajęta.** Drugi typ albo wariant o tej nazwie to błąd kompilacji, więc krótka nazwa zawsze znaczy jedno. Nową nazwę z biblioteki dopisuje człowiek albo agent, a nie jej nowa wersja.
- **Komunikaty i `sowa review` pokazują pełną nazwę,** np. `catalog.Product`.
- Po prawej stronie stoi nazwa z kropką, bez warunku. `type Id = Int` albo `type Price = Money(value > 0)` to jak dotąd zwykły typ, a nie krótka nazwa.
- Funkcje krótkich nazw nie mają: `catalog.product.find(code)` zawsze mówi, gdzie szukać.

### Biblioteki

Szczegóły, plan i odrzucone warianty: [libraries.md](libraries.md).

Biblioteka to zwykły projekt Sowy bez `main` i bez zasobów. Aplikacja wymienia ją w `sowa.toml`:

```toml
[libraries]
slownie = { path = "../slownie" }
```

i używa jej funkcji, typów i wariantów zawsze z nazwą biblioteki. Nie ma `import`:

```
fn label(total: Money(value >= 0 && value <= 999999999), code: String) -> String
  match slownie.currency(code)
    slownie.UnknownCurrency => return "nieznana waluta"
    slownie.Currency c => return "Słownie: " + slownie.amount_in(total, c)
```

- Bibliotekę z gita dodaje `sowa add ADRES [WERSJA]`. W `sowa.toml` powstaje linia `iban = { git = "https://github.com/sowalang/iban", version = "0.1.0", hash = "sha384-…" }`. Źródeł nie ma w repozytorium aplikacji: kompilator pobiera je po tagu `v0.1.0` do `.sowa/libs/`, gdy ich tam nie ma, i za każdym razem porównuje z hashem. `sowa check --ci` pobiera wersję jeszcze raz i porównuje ([libraries.md](libraries.md#skąd-pewność-że-nikt-nie-podmienił-biblioteki)).
- `sowa update` podnosi wszystkie biblioteki z gita do najnowszych wersji zgodnych według numeru, a te, które się blokują, razem. Niezgodną wersję biblioteki, którą program sam woła, tylko wypisuje. Niczego z bibliotek nie uruchamia ([libraries.md](libraries.md#nowsze-wersje)).
- W czasie pracy wpis może wskazywać gałąź: `iban = { git = "https://github.com/sowalang/iban", branch = "main" }`. Dopisuje go `sowa add ADRES --branch main`, a to samo polecenie jeszcze raz pobiera nowszy kod i nie zmienia wpisu. `sowa check`, `test` i `run` ostrzegają, a `sowa build` i `sowa check --ci` to błąd. W bibliotece taki wpis jest błędem zawsze ([libraries.md](libraries.md#niewydany-kod-z-gałęzi)).
- Publiczne są tylko funkcje i typy z jednego pliku: `src/<nazwa>.sowa`. Nie ma słowa `pub`.
- Typ z katalogu biblioteka oddaje przez [krótką nazwę](#krótka-nazwa-typu) w tym pliku. Po `type Form = forms.input.Form` w `src/soweb.sowa` aplikacja pisze `soweb.Form` i nie wie, gdzie ten typ leży. Tak samo nazywają go komunikaty i `sowa review`, więc można go potem przenieść do innego pliku bez zmiany w aplikacjach.
- Biblioteka nie ma własnych uprawnień. Może wziąć w parametrze `Http`, `Tcp` albo `Clock`, a wtedy aplikacja przekazuje jej swój zasób, np. `postgres.query(sql, values, db)`. Funkcja bez uprawnienia w sygnaturze jest czysta.
- Do własnego typu wpisuje się cały typ z biblioteki, a nie pojedynczy wariant. `to_string` i JSON pomijają nazwę biblioteki.
- Nazwa biblioteki w Sowie jest w aplikacji zajęta: nie może tak się nazywać zmienna, parametr ani katalog w `src/`.
- Gdy nazwę biblioteki ma już katalog albo inna biblioteka, nadaje się jej w aplikacji inną: `sales_lib = { path = "../sales", name = "sales" }`. W kodzie `sales.orders.total(x)` jest wtedy z katalogu, a `sales_lib.total(x)` z biblioteki. Bez konfliktu inna nazwa to błąd.
- Biblioteka może używać innych bibliotek i też wymienia je w swoim `[libraries]`. Aplikacja ma w `sowa.toml` wszystkie, także te, których sama nie woła, każdą w jednej wersji. Brakujące dopisuje `sowa add` ([libraries.md](libraries.md#biblioteka-która-używa-innej)).
- `sowa check` w aplikacji sprawdza też biblioteki. Ich przykłady uruchamia `sowa test` w katalogu biblioteki.
- Nowa albo zmieniona pozycja w `[libraries]` stoi w `sowa review` na górze, przy uprawnieniach.
- Biblioteka może mieć kod w Ruście: `rust/` zamiast `impl/` i wpis `gzip = { rust = "../gzip" }`. W aplikacji przed jej nazwą zawsze stoi `rust.`: `rust.gzip.pack(data)`, `rust.gzip.UnpackError`. Tylko w takim programie nazwa `rust` jest zajęta. Takiego kodu kompilator nie sprawdza, więc jest niebezpieczny: `sowa check`, `test`, `run` i `build` ostrzegają o tym za każdym razem i radzą napisać bibliotekę w Sowie ([libraries.md](libraries.md#kod-w-ruście)).

### Zatwierdzanie

Uzasadnienie i porównanie z innymi narzędziami: [approval.md](approval.md).

#### Zatwierdzenie na końcu

1. **Agent buduje.** W jednym PR zmienia `src/`, `impl/` i `docs/` tyle razy, ile trzeba. Specyfikacja może się zmieniać razem z kodem. Nikt niczego jeszcze nie zatwierdza.
2. **Całość działa.** Testy przechodzą, a człowiek może program uruchomić albo obejrzeć podgląd. Agent oznacza PR jako gotowy.
3. **Człowiek zatwierdza raz.** CI wkleja do PR wynik `sowa review --base main`, czyli zmiany w znaczeniu względem `main`, a nie historię poprawek w PR. Osłabienia i usunięte testy są na górze (zob. niżej). Człowiek zatwierdza PR.
4. **Po zatwierdzeniu specyfikacja stoi.** Agent może jeszcze poprawiać `impl/`, np. po uwagach z CI. `sowa check --ci` porównuje commit, na którym człowiek zatwierdził PR, z bieżącym. Jeśli od tego czasu zmienił się którykolwiek plik z właścicielem w CODEOWNERS, check nie przechodzi:

```
błąd: specyfikacja zmieniła się po zatwierdzeniu (zatwierdzone na 3f2a91c)
        src/issuing.sowa
      potrzebne ponowne zatwierdzenie PR
```

Człowiek nie traci czasu na specyfikację, która w trakcie pracy i tak się zmieni. Zatwierdza wersję końcową, a jednocześnie widzi, że działa.

Warunki: `sowa check --ci` jest wymaganym checkiem w ochronie `main`, a „Dismiss stale approvals” jest wyłączone, żeby poprawki w `impl/` nie kasowały zatwierdzenia. Agent ma osobne konto bez prawa zatwierdzania i scalania. Szczegóły w [approval.md](approval.md#kiedy-codeowners-nie-wystarcza).

O tym, kto może zatwierdzać, decyduje wersja sprzed zmiany: CODEOWNERS z gałęzi docelowej, a przy `[review] sign = true` lista `approvers` z poprzedniego zatwierdzenia ([approval.md](approval.md#kto-jest-na-liście)).

Zatwierdzenie jest jedno na PR i obejmuje całą specyfikację. Nie ma zatwierdzania funkcji po kolei ani plików z zatwierdzeniami poza `docs.lock`.

#### `sowa review`

Polecenie porównuje specyfikację z gałęzią bazową i pokazuje zmiany w znaczeniu, a nie w tekście:

```
$ sowa review --base main

Specyfikacja (src/, docs/, sowa.toml): 5 zmian

  [1] uprawnienie     send_reminder  src/sending.sowa:24   nowa funkcja z Tcp (mail: smtp://smtp.webid.pl:587?from=faktury@webid.pl)
  [2] osłabienie      Percent        src/types.sowa:5      value <= 100  →  value <= 1000
                                                           dopuszcza np. 101
  [3] usunięty test   totals         src/invoice.sowa:50   property totals(lines, discount).net <= totals(lines, 0).net
  [4] rozszerzenie    read_nip       src/types.sowa:24     parametr: String(len(value) <= 20)  →  String
  [5] zwykłe          line_net       src/invoice.sowa:38   nowy example

Opisy do przejrzenia (docs.lock): user/invoices.md#rabat
```

Kategorie mają stałą kolejność i nie wymagają konfiguracji:

| Kategoria | Co | Dlaczego tak wysoko |
|---|---|---|
| uprawnienie | funkcja dostaje nowe uprawnienie; nowy albo zmieniony zasób w `[resources]`; nowa albo zmieniona biblioteka w `[libraries]` | kod może zrobić coś, czego wcześniej nie mógł |
| dane w bazie | wartości zapisane przed zmianą nie pasują do nowego typu, stracą pole przy zapisie albo nikt ich już nie czyta; pod spodem nazwa funkcji, która je zamienia, albo „nic ich nie zamienia” ([approval.md](approval.md#dane-w-bazie)) | testy działają na pustej bazie, więc błąd wyszedłby dopiero po wdrożeniu |
| osłabienie | luźniejszy warunek w definicji typu albo w wyniku; nowy wariant błędu w wyniku; `proof` zamieniony na `property` | gwarancje, na których polega reszta programu, są słabsze |
| usunięty test | usunięty albo zmieniony `example`, `property`, `proof`, `test` lub blok `sowa` w `.md`; zmieniony zasób w `[resources.test]`; zmieniona albo usunięta [funkcja z `tests/`](#funkcje-tylko-do-testów), np. atrapa; mniejsze `cases` w `[test]` | agent mógł dopasować test do kodu |
| psuje aplikacje | tylko w [bibliotece](libraries.md#numer-wersji): zmiana w jej publicznym pliku, po której stare użycie może się nie skompilować, np. ostrzejszy warunek na parametrze, nowy albo przestawiony parametr, usunięta funkcja, nowe pole rekordu | autor biblioteki nie widzi aplikacji, które jej używają |
| rozszerzenie | luźniejszy warunek na parametrze | funkcja przyjmuje więcej danych; to widać, ale niczego nie psuje |
| zwykłe | reszta: nowy przykład, nowe testy w `tests/` (jedna linia na funkcję), nowa czysta funkcja, zmiana `desc` | |

Osłabienie rozpoznaje solver: sprawdza, czy stary warunek wynika z nowego. Jeśli nie wynika, pokazuje kontrprzykład, np. „dopuszcza 101”. Gdy solver nie umie tego rozstrzygnąć, np. przy arytmetyce nieliniowej, zmiana trafia do osłabień z dopiskiem „nie udało się porównać”. Lepiej pokazać za dużo, niż przepuścić osłabienie.

Pod zmianami w specyfikacji jest część „Użycie zasobów”: każde nowe, zmienione i usunięte użycie sieci, plików i bazy w kodzie, także w `impl/` i w bibliotekach ([approval.md](approval.md#użycie-zasobów)).

Dalej jest część „Wyniki”: funkcje ze `src/`, które dla tych samych danych dają inny wynik niż w gałęzi bazowej, z przykładem („było”, „jest”) i miejscem zmiany w kodzie. Obejmuje każdą funkcję ze `src/`, do której sięga zmiana, więc agent nie wybiera, co człowiek zobaczy. Dane są losowe: brak różnic to nie dowód ([approval.md](approval.md#zmienione-wyniki)).

Na końcu `sowa review` pyta o opisy, które mogły się zdezaktualizować. Potwierdzenie zapisuje wiersz w `docs.lock` (punkt 5 w [Co sprawdza kompilator](#co-sprawdza-kompilator)).

#### Bez PR albo na jednym koncie

Kto pracuje sam z agentem na jednym koncie, może zatwierdzać podpisanym commitem:

```toml
[review]
approvers = ["reviewer@intum.com"]
sign      = true
```

`sowa review --approve` robi pusty commit podpisany kluczem SSH, a `sowa check --ci` sprawdza, czy podpis należy do osoby z `approvers` i czy od tego commitu nie zmieniła się specyfikacja. Klucz musi wymagać potwierdzenia przy każdym użyciu (klucz sprzętowy, `ssh-add -c`), bo odblokowanego klucza w `ssh-agent` agent też może użyć. To opcja, a nie domyślne zachowanie, bo wymaga konfiguracji.

#### Drugi agent jako recenzent

Opcjonalnie drugi agent, na osobnym koncie i najlepiej z innym modelem, może zatwierdzać PR-y, w których `sowa review` pokazuje tylko rozszerzenia i zwykłe zmiany:

```toml
[review]
agent = "sowa-reviewer"   # konto agenta-recenzenta
```

`sowa check --ci` uznaje zatwierdzenie tego konta tylko wtedy, gdy w zmianie nie ma nowego uprawnienia, osłabienia, usuniętego testu ani zmiany w `docs.lock`. Wtedy potrzebny jest człowiek. Granicę wyznaczają kategorie z `sowa review`, a nie ocena agenta. Uzasadnienie i ryzyka: [approval.md](approval.md#drugi-agent-jako-recenzent).

### Błędy

Możliwe błędy są częścią typu wyniku i zapisuje się je przez `|`. Pierwsza możliwość to zwykły wynik, a błędem jest każdy wariant i rekord po niej, np. `NoStock` z polem `left` w `-> Int | NoStock`.

```
type PaymentError = CardDeclined | NoFunds | Timeout

fn charge(card: Card, amount: Price, bank: Http) -> Receipt | PaymentError
```

- `try` przekazuje błąd wyżej: jeśli wynik jest błędem, funkcja kończy się i go zwraca. Działa tak samo przed funkcją z programu, metodą uprawnienia i funkcją wbudowaną: `parse_int`, `parse_ints`, `parse_float`, `parse_money`, `parse_date`, `get` i `to_text`.
- `match` obsługuje błąd na miejscu. Kompilator pilnuje, żeby żaden przypadek nie został pominięty. Po dodaniu nowego wariantu każdy niepełny `match` przestaje się kompilować.
- **Błędu nie można pominąć.** `charge(card, amount, bank)` w osobnej linii funkcji to błąd kompilacji, bo program poszedłby dalej tak, jakby płatność się udała. Tak samo jest z `mailer.send`, `http.post`, `db.transaction` i z `xs.map(x => save(x, db))`, gdy na liście mogą być błędy. Wynik, który nie może być błędem, np. liczbę, wolno zostawić bez użycia. W `test` taka linia jest [sprawdzeniem](#test-z-kilku-kroków-test), więc błąd kończy test porażką.
- **Gdy błąd naprawdę nie ma znaczenia**, wynik przypisuje się do nazwy od `_`, np. gdy zamówienie jest już zapisane, a e-mail to tylko dodatek: `_sent = mailer.send(letter, mail)`. Taka nazwa mówi czytającemu, że program celowo idzie dalej także po błędzie. Nazwa bez `_`, której nic nie czyta, daje uwagę „sent nie jest używane”.

```
match charge(user.card, amount)
  Receipt r    => return r
  CardDeclined => return Declined
  NoFunds      => return Declined
  Timeout      => return retry_later()
```

`_` to nie nazwa, tylko znak, że wartość nie jest potrzebna. Może stać w `_ = …`, `for _ in xs`, `_ => …` i we wzorcu `match`, dowolnie wiele razy w jednej funkcji. Nie da się go odczytać ani zapisać z nim `var`: `return _ + 1` i `var _ = 1` to błędy kompilacji.

Lambda czyta zmienne z zewnątrz, ale nie może ich zmieniać: `sum = sum + x` w `xs.map(x => …)` to błąd kompilacji, bo lambda ma tylko kopię i przypisanie by zginęło. Sumuje się w pętli `for`, a z `db.transaction` wartość oddaje `return`.

`try` w lambdzie działa tylko wtedy, gdy stoi ona wprost w `db.transaction(tx => …)`, bo tam kończy transakcję. W każdej innej to błąd kompilacji: w `map`, `filter`, `sort_by`, `group_by` i `web.serve`, a także w lambdzie zapisanej w zmiennej, na liście albo w polu. Lambda nie może zakończyć funkcji, więc pisze się pętlę:

```
fn numbers(texts: List<String>) -> List<Int> | NotANumber
  var out = []
  for t in texts
    out = out + [try parse_int(t)]
  return out
```

### Dokumentacja: `desc`, `doc`, `why`, `example`, `property`, `proof`

Dokumentacja i założenia są częścią języka, a nie komentarzami. Kompilator je zna i sprawdza.

Każde założenie powinno trafić na najwyższy poziom, na jaki się da:

| Poziom | Przykład | Zapis |
|---|---|---|
| sprawdzane | „rabat jest od 0 do 100”, „rabat nie zwiększa kwoty”, „rabat 0 nie zmienia kwoty”, „nie łączy się z siecią” | typ z warunkiem, warunek wyniku, `proof`, uprawnienia w parametrach |
| testowane | „rabat 20% od 100 daje 80”, „strona faktury zawiera jej numer” | `example`, `property` |
| opisowe | co robi funkcja, instrukcja dla użytkownika, dlaczego tak | `desc`, `doc`, `why` |

Każde słowo ma jedną formę, więc po samym słowie widać, czy to tekst, czy odnośnik:

| Słowo | Co zawiera | Forma |
|---|---|---|
| `desc` | co robi funkcja albo typ, krótko | tekst bez cudzysłowu: w tej samej linii albo w bloku z wcięciem |
| `doc` | dokumentacja dla użytkownika | ścieżka do pliku `.md`, opcjonalnie z `#sekcją` |
| `why` | dlaczego tak: założenie, wymóg biznesowy albo decyzja | ścieżka do pliku `.md`, opcjonalnie z `#sekcją` |
| `example` | przykład, który uruchamia się jako test i pojawia się w dokumentacji | wyrażenie |
| `property` | warunek, który ma być prawdziwy dla dowolnych danych; sprawdzany na losowych (zob. niżej) | wyrażenie z nazwami parametrów |
| `proof` | to samo, ale kompilator musi znaleźć [dowód](#dowody-proof) | wyrażenie z nazwami parametrów |

Test, który nie należy do jednej funkcji, zapisuje się słowem `test` w katalogu [`tests/`](#testy-w-tests).

Linie stoją pod sygnaturą w stałej kolejności: `desc`, `doc`, `why`, `example`, `property`, `proof`. Każdą z nich można powtórzyć, np. dwie linie `why`, gdy funkcja wynika z dwóch decyzji. `desc`, `doc` i `why` działają też pod definicją typu.

Funkcja ma trzy grupy oddzielone pustą linią, żeby się nie zlewały. Kolejności i odstępów pilnuje formatter:

1. opis: `desc`, `doc`, `why`,
2. przykłady: `example`, `property`, `proof`,
3. kod (w `impl/`).

Przykłady są osobno, bo to kod, a nie tekst. Czyta się je inaczej niż opis, a przy kilku przykładach opis ginąłby w grupie.

```
fn issue_invoice(form: InvoiceForm, db: Db, clock: Clock) -> Invoice(value.status == Issued) | IssueError
  doc user/invoices.md#wystawianie-faktury
  why decisions/002-gapless-numbering.md
  why decisions/003-separate-sending.md

  buyer = try read_buyer(form)
  ...
```

```
fn apply_discount(total: Money(value >= 0), pct: Percent) -> Money(value <= total)
  desc Odejmuje rabat procentowy od kwoty.
  doc discounts.md#naliczanie-rabatu
  why decisions/discount-on-gross.md

  example apply_discount(100, 20) == 80
  proof apply_discount(total, 0) == total

  return total - total * pct / 100
```

Przykłady w tym dokumencie mają ciało pod dokumentacją, żeby było widać całą funkcję. W projekcie ciało leży w `impl/`.

`property` to warunek, który ma być prawdziwy dla dowolnych danych. Nazwy parametrów funkcji oznaczają w nim dowolną wartość typu tego parametru. Dane generuje kompilator z typów z warunkami, np. dla `Percent` najpierw 0, 25 i 100, a potem losowe. Gdy warunek wiąże kilka pól, np. `len(value.values) == value.rows * value.cols`, dane też do niego pasują. `example` sprawdza jeden przypadek, a `property` całą klasę przypadków, więc trudniej dopasować do niego kod. W `property` można użyć tylko nazw parametrów funkcji, pod którą stoi, i stałych. `sowa test` sprawdza ją na 100 zestawach takich danych, a na 10 [warunki wyniku](#warunek-wyniku).

Brakującą grupę się pomija, bez podwójnych pustych linii. W typie z polami opis stoi na górze, a pola pod nią, po pustej linii.

Przed `fn` zawsze stoi pusta linia, żeby `desc` poprzedniej definicji nie zlewał się z sygnaturą funkcji. Typy mogą stać jeden pod drugim, także z opisem:

```
type Percent  = Int(value >= 0 && value <= 100)
  desc Rabat procentowy, od 0 do 100 włącznie.
type Quantity = Int(value > 0)
  desc Liczba sztuk na pozycji.

fn apply_discount(total: Money, pct: Percent) -> Money
```

`desc` na kilka linii działa tak samo jak blok po `or`: samo słowo, a pod nim tekst z wcięciem. Blok kończy się tam, gdzie kończy się wcięcie.

```
fn read_discount(input: Int) -> Percent | DiscountError
  desc
    Zamienia rabat wpisany przez użytkownika na Percent.
    Wartości spoza zakresu nie są przycinane do 0 albo 100,
    tylko zwracają InvalidDiscount.
  why decisions/no-discount-clamping.md
```

Reguły:

- **Tekst `desc` jest dosłowny.** Nie ma cudzysłowów ani znaków ucieczki. `"`, `#` i `//` w środku są zwykłym tekstem. Jedyny wyjątek to odnośnik `{Symbol}`, który działa tak samo jak w `.md` (zob. niżej).
- **`desc` jest krótki, reszta trafia do `.md`.** Kilka linii przy kodzie jest w porządku, a dłuższy tekst blokuje limit z `sowa.toml`. Instrukcja dla użytkownika to `doc`, a uzasadnienie to `why`.
- **Ścieżki liczą się od katalogu z dokumentacją** podanego w `sowa.toml` (`docs = "docs"`), więc nie powtarzamy `docs/` w każdej linii. Obowiązuje najbliższy `sowa.toml` w górę drzewa katalogów.
- **Sekcja** (`#nagłówek`) ma nazwę w stylu GitHuba: małe litery, spacje jako `-`, polskie litery zostają, np. `#płatność`.

#### Dowody: `proof`

`proof` zapisuje się tak samo jak `property`, ale `sowa check` nie losuje danych, tylko szuka dowodu, że warunek zachodzi zawsze. Brak dowodu to błąd. `sowa build` i `sowa run` dowodów nie szukają, tak samo jak nie uruchamiają przykładów.

```
example apply_discount(200, 25) == 150     // ten jeden przypadek
property apply_discount(price, 0) == price // 100 losowych przypadków
proof apply_discount(price, 0) == price    // wszystkie dane
```

W `proof` stoi samo twierdzenie. Dowodu nikt nie pisze ani nie czyta, szuka go kompilator. Gdy twierdzenie jest fałszywe, `sowa check` pokazuje dane, dla których nie zachodzi:

```
błąd: src/invoice.sowa:39: proof nie zachodzi
    line = Line(name: "a", quantity: 1, unit_net: 0.005, vat: Vat23)
    discount = 36
    line_net(line, 0) == line.unit_net * line.quantity
        lewa strona:  0.01
        prawa strona: 0.005
```

Gdy nie znajdzie ani dowodu, ani takich danych, mówi, czego nie umie. Wtedy zmienia się kod, zawęża typ parametru albo zostawia `property`:

```
błąd: src/invoice.sowa:50: nie umiem udowodnić, że zawsze totals(lines, discount).net <= totals(lines, 0).net;
      o wyniku totals wiadomo tylko to, co mówi jego typ, bo funkcja ma pętlę
    popraw kod, zawęź typ parametru albo zamień proof na property
```

- **Co mówi dowód.** Warunek zachodzi dla wszystkich wartości z typów parametrów, a po drodze nic się nie psuje: żadnego dzielenia przez zero, pozycji poza listą ani wartości, która nie pasuje do typu. Linia `proof` przechodzi to samo sprawdzenie typów co ciało funkcji.
- **Muszą istnieć dane.** Gdy żadna wartość nie spełnia warunków w typach parametrów, np. `Int(value > 0 && value < 0)`, `proof` jest błędem, bo niczego by nie sprawdzał.
- **Czego nie mówi.** Program może przerwać działanie, gdy liczba wyjdzie poza zakres. Dowód nie zagląda też do funkcji z pętlą, z rekurencją i z uprawnieniami. O ich wyniku wie tylko to, co mówi typ, a zgodności z typem pilnuje runtime.
- **Do czego się nadaje.** Do liczb całkowitych, kwot, wariantów, rekordów i prostych działań na listach. Dla `Float`, treści tekstów i HTML oraz wyników pętli zostaje `property`.
- **Kwota może mieć ułamki grosza.** Jeśli twierdzenie zachodzi tylko dla pełnych groszy, musi to mówić typ: `type Cents = Money(round(value, 2) == value)`.
- **Zamiana `proof` na `property` to osłabienie**, więc `sowa review` pokazuje ją na górze. Zamiana w drugą stronę to zwykła zmiana.
- **`sowa test` liczy `proof` na 100 losowych przypadkach**, tak samo jak `property`. Gdyby kompilator pomylił się w dowodzie, jest szansa, że wyjdzie to tutaj.

`proof` działa w `src/`, `impl/` i `tests/`. Oznacza się nim jedno twierdzenie, a nie cały moduł, więc w tej samej funkcji mogą stać `example`, `property` i `proof`. Dlaczego tak: [rationale.md](rationale.md#proof-trzeci-rodzaj-sprawdzenia-2026-12-30).

#### Limity

Tekst i przykłady przy kodzie mają limity. Po przekroczeniu `sowa check` zgłasza ostrzeżenie z prośbą o przeniesienie do `.md` albo do [`tests/`](#testy-w-tests). Pilnuje tego `sowa check`, a nie formatter, bo formatter tylko układa kod i niczego nie zgłasza.

Wartości domyślne są w języku, a projekt może je zmienić w `sowa.toml`:

```toml
[limits]
desc_lines    = 3   # linii w desc; dłuższy opis przenieś do .md i wskaż przez doc
examples      = 3   # example, property i proof razem na funkcję; resztę przenieś do tests/ albo do bloków sowa w .md
example_lines = 5   # linii w jednym przykładzie
```

```
ostrzeżenie: src/invoice.sowa:44 totals ma 4 przykłady (limit 3 z sowa.toml)
             przenieś część do bloku ```sowa w pliku .md, np. decisions/001-vat-on-rate-total.md
```

Przykład przeniesiony do bloku ` ```sowa ` w `.md` dalej jest testem. Często pasuje tam lepiej: przykład, który udowadnia decyzję, leży przy jej opisie. Przypadki, które niczego nie tłumaczą, a tylko pilnują kodu, należą do `tests/`.

Agent, który dostanie takie ostrzeżenie, mógłby po prostu usunąć przykład zamiast go przenieść. Dlatego `sowa check` pokazuje przy każdej funkcji wszystkie jej testy, z kodu i z `.md` razem:

```
totals: 2 testy (1 w kodzie, 1 w decisions/001-vat-on-rate-total.md)
```

Blok ` ```sowa ` liczy się jako test każdej funkcji, którą wywołuje. Spadek liczby testów widać w wyniku i w diffie.

#### Nagłówek pliku

`desc`, `doc` i `why` na samej górze pliku, bez wcięcia i przed pierwszą definicją, opisują cały plik. Tu trafiają odnośniki do ogólnych założeń, które dotyczą wielu funkcji naraz:

```
desc Faktura, pozycje i sumy.
why design.md#kwoty
why design.md#obliczenia-i-uprawnienia

type Line
  ...
```

- Nagłówek zastępuje komentarz na początku pliku. Komentarz może się zdezaktualizować po cichu, a odnośnik w nagłówku kompilator sprawdza tak jak każdy inny.
- `desc`, `doc` albo `why` bez wcięcia w środku pliku to błąd, bo nie wiadomo, czego dotyczy.

#### Co sprawdza kompilator

1. **Plik istnieje.** Brak pliku po `doc` albo `why` to błąd kompilacji.
2. **Sekcja istnieje.** `#naliczanie-rabatu` musi odpowiadać nagłówkowi w pliku. Zmiana nagłówka w `.md` psuje build, a nie zostawia martwego linku.
3. **Odnośniki `{Symbol}`.** W `.md` i w `desc` można pisać `{apply_discount}` albo `{Percent}`.
   - Kompilator sprawdza, czy taki symbol istnieje. Zmiana nazwy w kodzie psuje build, a nie zostawia martwego odnośnika.
   - Typ z warunkiem renderuje się jako opis warunku, np. `{Percent}` → „od 0 do 100”, więc tekst dla użytkownika nie rozjedzie się z walidacją.
   - Funkcja renderuje się jako nazwa z linkiem do sygnatury.
   - Sekcja `.md`, w której stoi `{Symbol}`, jest powiązana z tym symbolem w `docs.lock` (punkt 5), nawet jeśli żaden `doc` ani `why` na nią nie wskazuje.
4. **Przykłady w `.md` są testami.** Blok kodu oznaczony `sowa` w pliku `.md` kompiluje się i uruchamia tak jak `example`.
5. **Wykrywanie nieaktualnego opisu.** Tekstu nie da się sprawdzić, ale da się wykryć, że mógł się zdezaktualizować. Kompilator zapamiętuje hash sygnatury z warunkami i uprawnieniami z chwili, gdy ktoś zatwierdził opis. Gdy się zmienią, zgłasza ostrzeżenie:

   ```
   ostrzeżenie: discounts.md#naliczanie-rabatu nie był przeglądany
                od zmiany apply_discount (zmieniła się sygnatura)
   ```

   Hashe trzymamy w osobnym pliku `docs.lock`, żeby nie zaśmiecać kodu. Zatwierdzenie opisu aktualizuje ten plik. To łączy się z zasadą nadrzędną: agent zmienia kod, a człowiek potwierdza, że założenie nadal obowiązuje.

Jedna sekcja `.md` może opisywać kilka funkcji. Ostrzeżenie pojawia się wtedy, gdy zmieni się którakolwiek z nich. Sekcja jest powiązana z symbolem na dwa sposoby: przez `doc` albo `why` w kodzie oraz przez `{Symbol}` w jej tekście. Dla nagłówka pliku hash obejmuje sygnatury wszystkich definicji w pliku.

## Poza zakresem (na razie)

Te pomysły padły, ale nie są jeszcze rozpisane. Szczegóły w [rationale.md](rationale.md).

- zapytania o program (`query callers(charge) where takes Http`)
- pochodzenie kodu (`@origin(agent: ..., reviewed: false)`) i polityki wdrożeń
- zadania w tle w pamięci programu (`threads.start`), kolejki między wątkami i liczenie na karcie graficznej ([plan](rationale.md#wątki-2026-12-31))
- procesy z supervisorem i obserwowalnym stanem, w stylu Erlanga. W serwerze zastępuje je [praca w tle](#praca-w-tle-background)
- kompilacja do kodu maszynowego: kierunek to liczenie referencji jak w Koce i Roc, bez borrow checkera
- aplikacja webowa: serwer, formularze, HTML (przykład [fakturownia_web](../examples/fakturownia_web/))
- kod użytkowników w Sowie kompilowany na serwerze albo do WASM: bezpieczny, bo kod bez uprawnień jest czysty
