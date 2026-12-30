# Dowodzenie i testowanie

Jak Sowa sprawdza, że kod robi to, co obiecuje specyfikacja. Dokładne reguły i składnia są w [zalozenia.md](zalozenia.md#dowody-proof), a odrzucone warianty w [przemyslenia.md](przemyslenia.md#proof-trzeci-rodzaj-sprawdzenia-2026-12-30).

## Trzy metody

```
fn apply_discount(total: Money(α >= 0), pct: Percent) -> Money(α <= total)
  example apply_discount(200, 25) == 150      // ten jeden przypadek
  property apply_discount(total, 0) == total  // 100 przypadków
  proof apply_discount(total, 0) == total     // wszystkie dane
```

`property` i `proof` mówią tu to samo, żeby było widać różnicę. W projekcie pisze się jedno z nich.

| | `example` | `property` | `proof` |
|---|---|---|---|
| co sprawdza | jeden przypadek | co najmniej 100 przypadków | wszystkie wartości z typów parametrów |
| skąd dane | wpisuje autor | losuje kompilator z typów | nie potrzebuje danych |
| kiedy | `sowa test` | `sowa test` | `sowa check`, a w `sowa test` jeszcze raz na losowych danych |
| gdy się nie uda | wynik obu stron | dane i wynik obu stron | dane, dla których jest fałszywe, albo powód braku dowodu |
| czego nie zauważy | błędu przy innych danych | błędu przy rzadkich danych | pomyłki w samym twierdzeniu |

Do tego dochodzi [warunek wyniku](#warunek-wyniku), np. `-> Money(α <= total)`. Nie trzeba do niego pisać żadnego testu.

**Ten sam błąd, trzy wyniki.** Do ciała `apply_discount` dopisujemy błąd dla jednej kwoty:

```
  if total == 1234.56
    return 0
  return total - total * pct / 100
```

`example` i `property` przechodzą, bo ta kwota się nie trafiła. `proof` jest błędem:

```
błąd: src/discount.sowa:5: nie umiem udowodnić, że zawsze apply_discount(total, 0) == total
    popraw kod, zawęź typ parametru albo zamień proof na property
```

## `example`: jeden przypadek

Kompilator liczy obie strony i je porównuje. Przykład jest zarazem dokumentacją: najszybciej pokazuje, co funkcja robi. Dlatego przy funkcji stoją 1–3 przykłady, a przypadki brzegowe i naprawione błędy w [`tests/`](zalozenia.md#testy-w-tests).

Słabość: kod można dopasować do przykładu, choćby przez `if total == 200`.

## `property`: losowe dane

Nazwy parametrów oznaczają dowolne wartości ich typów. Kompilator losuje dane z typu razem z warunkiem, więc `Percent` jest zawsze od 0 do 100.

- **Trzy pierwsze przypadki są skrajne:** najmniejsze wartości (0, pusta lista), ujemne i największe. Pozostałe są losowe.
- **Dane są zawsze te same.** Zależą od pliku i linii, więc błąd da się powtórzyć, ale samo ponowne `sowa test` nic nowego nie znajdzie. Więcej przypadków daje `sowa test --cases 1000`.
- **Błąd programu to też niezdany test**, np. dzielenie przez zero.

```
BŁĄD src/discount.sowa:5: property apply_discount(total, pct) == total * (100 - pct) / 100
    przypadek 16 ze 100:
    total = 862.57
    pct = 37
    apply_discount(total, pct) == total * (100 - pct) / 100
        lewa strona:  0.00
        prawa strona: 543.4191
```

**Ograniczenie.** Gdy typ ma tylko jedną granicę, losowane są wartości do 1000 od niej: dla `Money(α >= 0)` od 0 do 1000. Błędu, który zaczyna się od 5000, nie znajdzie więc nawet `--cases 10000`. Taki próg trzeba sprawdzić przez `example` albo `proof`.

## `proof`: dowód

W `proof` stoi samo twierdzenie. Dowodu nikt nie pisze ani nie czyta: szuka go kompilator, a jego brak to błąd `sowa check`.

### Jak powstaje

Kompilator przechodzi przez kod z nieznanymi wartościami zamiast konkretnych. Dla `proof apply_discount(total, 0) == total`:

```
total                              dowolna kwota, o której wiadomo tylko: total >= 0
apply_discount(total, 0)           wchodzi do ciała funkcji i podstawia pct = 0
  = total - total * 0 / 100        wzór z return
  = total                          po uproszczeniu
total == total                     zachodzi zawsze
```

- **`if` i `match`:** każda gałąź jest sprawdzana osobno. W gałęzi `if total > 100` wiadomo dodatkowo, że `total > 100`.
- **Nierówności:** kompilator zakłada, że twierdzenie jest fałszywe, i szuka sprzeczności z tym, co wie. Gdy ją znajdzie, twierdzenie jest prawdziwe.
- **Wszystko po drodze musi się udać:** nie ma dzielenia przez zero, pozycji poza listą ani wartości, która nie pasuje do typu.
- **Limit jest w krokach, a nie w sekundach**, więc wynik nie zależy od szybkości komputera.

### Gdy funkcja ma pętlę

Do funkcji z pętlą, rekurencją albo uprawnieniami dowód nie wchodzi. O jej wyniku wie to, co mówi typ, a przy funkcji bez uprawnień także to, że dla tych samych argumentów wynik jest ten sam. Czasem to wystarcza, np. w [fakturownia_web](../examples/fakturownia_web/src/ksef.sowa):

```
proof to_ksef(invoice).net == totals(invoice.lines).net
```

```
lewa strona:   to_ksef wywołuje totals(invoice.lines) → nieznane T, a do pola net wpisuje T.net
prawa strona:  totals(invoice.lines)                  → to samo T, więc też T.net
```

Ten dowód mówi, że do KSeF idzie ta sama kwota, którą liczy `totals`. **Nie mówi, że `totals` liczy dobrze.** Gdy pętla w `totals` doda 5 zł za dużo, obie strony są błędne tak samo i `proof` przechodzi. Tego pilnują `example` i `property` przy `totals`:

```
property totals(lines).net == sum(lines.map(l => line_net(l)))
```

### Gdy dowodu nie ma

Kompilator szuka wtedy na losowych danych przypadku, dla którego twierdzenie jest fałszywe, i pokazuje najkrótszy:

```
błąd: src/discount.sowa:5: proof nie zachodzi
    total = 0.03
    pct = 2
    apply_discount(total, 0) == total
        lewa strona:  0.0297
        prawa strona: 0.03
```

Gdy nic nie znajdzie, pisze „nie umiem udowodnić”. To nie znaczy, że twierdzenie jest fałszywe. Można poprawić kod, zawęzić typ parametru albo zamienić `proof` na `property`. Ta zamiana to osłabienie, więc `sowa review` pokazuje ją na górze.

## Warunek wyniku

`-> Money(α <= total)` to też obietnica. Pilnują jej trzy rzeczy:

1. **Próba dowodu.** `sowa review` pokazuje, które warunki są udowodnione. Brak dowodu nie jest tu błędem.
2. **`sowa test`** wywołuje funkcję z `src/` na 10 zestawach danych, jeśli funkcja nie ma uprawnień. Liczbę zmienia `--cases` albo `[test] cases` w `sowa.toml`.
3. **Runtime** sprawdza warunek przy każdym wywołaniu, także udowodniony. Zły wynik przerywa program, zamiast pójść dalej.

## Co wybrać

| Chcę | Użyj |
|---|---|
| pokazać, co funkcja robi | `example` |
| zapisać, co zawsze wiadomo o wyniku | warunek wyniku |
| zapisać regułę o kwotach, liczbach całkowitych, wariantach albo rekordach | `proof` |
| zapisać regułę o tekstach, HTML, `Float` albo wyniku pętli | `property` |
| pilnować naprawionego błędu | `example` w `tests/` |

Najpierw warto spróbować `proof`, a gdy dowodu nie ma, zostawić `property`. Każda reguła potrzebuje też choć jednego `example`: `proof apply_discount(total, 0) == total` przejdzie także wtedy, gdy funkcja zawsze zwraca `total`.

## Jak to się nazywa gdzie indziej

- **`property`** to testowanie własności (*property-based testing*), znane z QuickCheck i Hypothesis.
- **`proof`** to wykonanie symboliczne (*symbolic execution*) z automatycznym solverem. Funkcja z pętlą jest w nim funkcją nieinterpretowaną (*uninterpreted function*), a nierówności rozwiązuje eliminacja Fouriera-Motzkina.
- **Typy z warunkami** to typy uściślone (*refinement types*), znane z Liquid Haskell.

Najbliżej jest do **Dafny** i **Liquid Haskell**: tam też warunki stoją przy kodzie, a dowodu szuka automat, zwykle solver Z3. Sowa ma własny, prostszy solver. Umie mniej, ale nie trzeba instalować osobnego programu.

### Czym to się różni od Leana

Lean, Rocq (dawniej Coq), Isabelle i Agda służą do dowodów matematycznych. Cel jest ten sam, twierdzenie prawdziwe dla wszystkich danych, ale droga inna:

| | Lean | Sowa |
|---|---|---|
| kto pisze dowód | człowiek albo AI, krok po kroku, z pomocą automatów | nikt, szuka go kompilator |
| co da się udowodnić | prawie całą matematykę, także pętle i rekurencję | proste własności kwot, liczb, wariantów i rekordów |
| gdy się nie uda | dopisuje się kolejne kroki | zmienia się kod, typ albo `proof` na `property` |
| czemu trzeba ufać | małemu jądru, które sprawdza każdy krok | całemu solverowi |

Ostatni wiersz to słabość Sowy: nie zapisuje dowodu, który dałoby się sprawdzić osobno. Dlatego `sowa test` liczy `proof` także na losowych danych, a runtime dalej sprawdza warunki typów. Jak sprawdzany był sam solver, opisują [przemyślenia](przemyslenia.md#proof-trzeci-rodzaj-sprawdzenia-2026-12-30).

## TODO: droga do pełnych dowodów

Cel: udowodnić wszystko, co się da, a na końcu mieć dowody sprawdzane tak jak w Leanie. Jedno się nie zmienia: **człowiek czyta tylko twierdzenie w `src/`**. Dowód, jeśli trzeba go pisać, pisze agent w `impl/`.

Stan na 30.12.2026: w przykładach dowód mają 52 z 72 warunków wyniku i 3 z 11 reguł, które były w `property`. Z pozostałych 8 jedna jest fałszywa, trzy dotyczą sum i adresów, a cztery HTML.

To propozycja, a nie ustalona składnia. Każdy etap ma sens także bez następnych.

### Etap 1: lepsze testy i komunikaty

- [ ] Losować także duże liczby. Dziś przy jednej granicy dane kończą się na 1000 od niej. Dotyczy to też szukania danych, dla których `proof` jest fałszywy.
- [ ] Brać dane z kodu: gdy w `impl/` stoi `total > 5000`, sprawdzać 5000 i sąsiednie wartości.
- [ ] Gdy dowodu nie ma, pokazać gałąź, w której się nie udał, np. „gdy `total == 1234.56`”, i co było o niej wiadomo.
- [ ] `sowa check --proofs`: lista wszystkich warunków wyniku i `proof`, z dowodem albo z powodem, dlaczego go nie ma.

Gotowe, gdy błąd dla jednej kwoty z początku tego dokumentu daje komunikat z tą kwotą.

### Etap 2: dowód, który sprawdza ktoś inny

Dziś trzeba wierzyć całemu solverowi. Każda nowa reguła zwiększa ryzyko fałszywego dowodu, dlatego ten etap jest przed pętlami.

- [ ] Solver zapisuje dowód jako listę kroków, a nie samo „tak”. Dla nierówności wystarczą liczby, przez które mnoży się znane nierówności, żeby wyszła sprzeczność.
- [ ] Osobny, mały program sprawdzający (jądro) czyta te kroki. Nie szuka niczego sam, więc może mieć kilkaset linii.
- [ ] `sowa check` uznaje dowód dopiero wtedy, gdy przyjmie go jądro.

Gotowe, gdy celowy błąd w solverze nie może już dać fałszywego dowodu, tylko brak dowodu. Poza jądrem zostaje jeszcze tłumaczenie kodu Sowy na kroki, które trzeba sprawdzać testami jak dziś.

### Etap 3: listy

- [ ] Pamiętać, co wiadomo o elementach po `filter` i `map`, także gdy lista zmienia typ.
- [ ] Prawa dla `sum`, `len`, `map`, `filter` i `distinct`, np. suma nieujemnych liczb jest nieujemna.
- [ ] Suma po grupach równa się sumie całości. Na tym opiera się `totals`.

### Etap 4: pętle

Do dowodu o pętli potrzebny jest niezmiennik: zdanie prawdziwe przed pętlą i po każdym obrocie.

- [ ] Kompilator sam szuka prostych niezmienników: `net >= 0`, `i <= len(xs)`, `net` to suma z dotychczasowych elementów.
- [ ] Gdy nie znajdzie, agent dopisuje niezmiennik w `impl/`. Zły niezmiennik nic nie psuje, bo kompilator też go sprawdza. To nowa składnia, wcześniej [odrzucona](przemyslenia.md#proof-trzeci-rodzaj-sprawdzenia-2026-12-30), bo utrudnia czytanie kodu. Do decyzji: czy wolno jej użyć, jeśli stoi tylko w `impl/`.

Gotowe, gdy `property totals(lines).net == sum(lines.map(l => line_net(l)))` można zamienić na `proof`.

### Etap 5: rekurencja i zakończenie programu

- [ ] Dowód przez indukcję: twierdzenie dla mniejszych danych wolno założyć.
- [ ] Dowód, że rekurencja i pętla `while` się kończą, bo coś maleje przy każdym kroku.
- [ ] Zakres liczb: dowód, że wynik się w nim mieści, albo wyraźna lista miejsc, gdzie może się nie zmieścić. Dziś dowód to pomija.

### Etap 6: teksty, HTML i `Float`

- [ ] Teksty: sklejanie, długość, `contains`, `starts_with`, wzorce z `matches`.
- [ ] HTML: dowód, że tekst użytkownika nigdy nie staje się znacznikiem. Wystarczy udowodnić to raz dla `to_string`, a nie dla każdej strony osobno.
- [ ] `Float`: dowód z błędem zaokrąglenia, np. „wynik różni się najwyżej o 0,001”. Równość jest tu rzadko prawdziwa.

### Etap 7: uprawnienia

- [ ] Opis tego, co robią `Db`, `Http` i `Clock`, jako reguły, np. po zapisie odczyt daje to samo.
- [ ] Twierdzenia o stanie: „po `issue_invoice` w bazie jest dokładnie jedna faktura więcej”.

Taki dowód jest prawdziwy tylko wtedy, gdy opis zgadza się z prawdziwą bazą albo serwerem. Tego nie da się udowodnić, można to tylko testować.

### Etap 8: Lean

- [ ] Zapisać znaczenie Sowy w Leanie: wartości, typy z warunkami, funkcje, pętle.
- [ ] `sowa export --lean`: funkcje i linie `proof` jako definicje i twierdzenia Leana.
- [ ] Łatwe dowody tłumaczyć na Leana automatycznie z kroków z etapu 2.
- [ ] Trudne dowody pisze agent w Leanie, w osobnym katalogu, który w PR jest zwinięty tak jak `impl/`. Sprawdza je jądro Leana, więc nikt nie musi ich czytać.
- [ ] Lean jest potrzebny tylko w projektach, które mają takie dowody. Zwykłe `sowa check` działa bez niego.

Gotowe, gdy twierdzenie, którego solver nie umie, przechodzi `sowa check` dzięki dowodowi w Leanie, a w `src/` nadal jest jedną linią `proof`.

### Etap 9: kompilator

Dowód mówi o kodzie w Sowie, a uruchamia się program wynikowy.

- [ ] Dowód, że tłumaczenie na Rusta nie zmienia wyniku programu, albo sprawdzanie tego przy każdej kompilacji.
- [ ] Do tego czasu: porównywanie obu dróg (`sowa test` i `sowa test --release`) na losowych programach.

To największy etap i może się nie opłacać. Nawet po nim zostaje zaufanie do rustc.

### Czego nie da się osiągnąć

- **Automatu, który udowodni wszystko.** Matematyka to wyklucza: zawsze będą prawdziwe twierdzenia, dla których trzeba podpowiedzi albo których nie da się rozstrzygnąć. Dlatego `property` zostaje na stałe.
- **Dowodu, że twierdzenie jest tym, o co chodziło.** `proof` nie zauważy, że w specyfikacji jest zła stawka VAT. To nadal sprawdza człowiek, a pomagają mu przykłady.
- **Dowodu o świecie zewnętrznym:** sieci, dysku, cudzym serwerze.

**Od czego zacząć:** etap 1 jest mały i od razu poprawia testy. Potem etapy 2–4, bo sumy w pętlach to najczęstszy brak w programach do faktur. O Leanie warto decydować po etapie 4, gdy będzie wiadomo, ile twierdzeń nadal nie ma dowodu.
