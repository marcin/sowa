# Zatwierdzanie: agent pisze, człowiek zatwierdza

Zasada nadrzędna Sowy brzmi: agent pisze, człowiek zatwierdza. Ten dokument opisuje, jak „zatwierdza” działa w praktyce. Składnia i reguły są w [design.md](design.md#zatwierdzanie), a tu jest całość w jednym miejscu, z uzasadnieniem.

## Problem

Agent potrafi napisać dużo kodu szybko. Człowiek nie przeczyta każdej linii, więc musi wiedzieć, **które zmiany wymagają jego uwagi**. Zwykły diff tego nie mówi: nowa funkcja wysyłająca dane na zewnątrz wygląda w nim tak samo jak zmiana nazwy zmiennej.

Druga trudność: agent ma terminal. Każde zabezpieczenie, które da się „kliknąć” poleceniem albo edycją pliku, agent może obejść. Nie musi to być złośliwość. Wystarczy, że chce, żeby build przeszedł.

Trzecia: czas człowieka. Zatwierdzanie specyfikacji przed kodem zmusza do czytania pomysłu, który w trakcie implementacji i tak się zmieni. Zatwierdzanie po kodzie grozi tym, że człowiek przepuści specyfikację, którą agent dopasował do kodu.

## Co wymaga zatwierdzenia

| Co | Dlaczego człowiek | Gdzie |
|---|---|---|
| specyfikacja: typy, warunki, sygnatury z uprawnieniami, `example`, `property`, `proof` | kompilator sprawdzi, że kod jej się trzyma, ale nie wie, czy to dobra specyfikacja | `src/` |
| zmiana albo usunięcie testu | agent mógłby dopasować test do kodu; nowy test zgody nie wymaga | `tests/` |
| dokumentacja i decyzje | tekstu nie da się sprawdzić | `docs/` |
| opis funkcji, której sygnatura się zmieniła | tekst mógł się zdezaktualizować | `docs.lock` |
| zasoby i limity | adres serwera pocztowego albo bazy i [moduły, które go używają](#gdzie-wolno-używać-zasobu-only), to decyzja człowieka | `sowa.toml` |
| ustawienia CI | workflow uruchamia `sowa check --ci`, więc jego zmiana mogłaby wyłączyć sprawdzanie | `.github/` |
| opcjonalnie: kod wybranych modułów | gdy poprawności nie da się wyrazić w specyfikacji | pliki z `impl/` dopisane do CODEOWNERS |

Wszystko inne, czyli to, że kod trzyma się typów, uprawnień i przykładów, sprawdza kompilator. Człowiek nie musi.

## Zatwierdzenie na końcu

**1. Agent buduje.** W jednym PR zmienia `src/`, `impl/` i `docs/`, tyle razy, ile trzeba. Specyfikacja zmienia się razem z kodem. PR jest szkicem i niczego się w nim jeszcze nie zatwierdza. CI przy każdym pushu odświeża komentarz z `sowa review`, więc człowiek może zajrzeć wcześniej, ale nie musi.

**2. Całość działa.** Testy przechodzą, człowiek może program uruchomić albo obejrzeć podgląd. Agent [opisuje PR](pull-requests.md) i oznacza go jako gotowy.

**3. Człowiek zatwierdza raz.** Czyta wynik `sowa review --base main` (zob. niżej), w razie potrzeby zagląda do plików w `src/` i zatwierdza PR. Lista pokazuje zmianę netto względem `main`, a nie historię poprawek w PR. Jeśli agent w trakcie pracy poluzował warunek albo usunął test, to jest na górze listy, z kontrprzykładem. Jeśli osłabienie jest niepożądane, człowiek je odrzuca, a agent poprawia kod, a nie specyfikację.

**4. Po zatwierdzeniu specyfikacja stoi.** Agent może jeszcze poprawiać `impl/` i dopisywać testy w `tests/`. `sowa check --ci` pobiera z API GitHuba ostatnie zatwierdzenie PR przez właściciela z CODEOWNERS i commit, na którym je złożył. Potem sprawdza, czy od tego commitu zmienił się którykolwiek plik z właścicielem:

```
błąd: specyfikacja zmieniła się po zatwierdzeniu (zatwierdzone na 3f2a91c)
        src/issuing.sowa
      potrzebne ponowne zatwierdzenie PR
```

Tak samo działa test z `tests/`, którego po zatwierdzeniu brakuje albo który ma inne kroki:

```
        tests/main.test.sowa: usunięty albo zmieniony example total([]) == 0
```

Dotyczy to też [funkcji tylko do testów](design.md#funkcje-tylko-do-testów), np. atrapy serwera: nową wolno dopisać, a zmienionej trzeba zgody (`tests/fakes.test.sowa: usunięte albo zmienione ciało ksef_fake`).

Właścicieli wymienia CODEOWNERS z gałęzi docelowej, a nie z PR. Gdy agent w swoim PR dopisze się do CODEOWNERS, jego zatwierdzenie się nie liczy.

Check porównuje pliki w gicie, więc wszystko, z czego powstaje program, musi tam być widoczne. Błędem jest dowiązanie albo submoduł w katalogach projektu, katalog `src`, `impl`, `tests` albo `docs` poza projektem i `.sowa/` dodane do repozytorium. W `.sowa/` leży gotowy program, który działałby zamiast zatwierdzonego kodu.

`tests/` nie musi mieć właściciela w CODEOWNERS. Gdy ma, zgody wymaga także każdy nowy test.

Przy ponownym zatwierdzeniu `sowa review --base 3f2a91c` pokazuje tylko to, co zmieniło się od poprzedniego.

Ustawienia w ochronie `main`:

- `sowa check --ci` jest wymaganym checkiem,
- wymagane jest review od właściciela z CODEOWNERS,
- `.github/` ma właściciela w CODEOWNERS. W PR działa workflow z tego PR, więc agent mógłby usunąć z niego `sowa check --ci`, a wtedy nic by tego nie zgłosiło,
- „Dismiss stale approvals when new commits are pushed” jest **wyłączone**. Gdyby było włączone, każda poprawka w `impl/` kasowałaby zatwierdzenie, a człowiek musiałby zatwierdzać kod, którego nie czyta. Zmianę specyfikacji po zatwierdzeniu i tak wyłapie check z kroku 4.

Check musi się uruchamiać także po każdym zatwierdzeniu (`pull_request_review`), a checkout potrzebuje pełnej historii, żeby zatwierdzony commit był w repozytorium. Przykładowy workflow jest w [compiler/README.md](../compiler/README.md#przegląd-i-zatwierdzanie).

Dlaczego nie odwrotnie, czyli specyfikacja zatwierdzana przed kodem: człowiek czytałby pomysł, który nie wiadomo, czy zadziała. W trakcie implementacji prawie zawsze wychodzi coś, co zmienia specyfikację, więc zatwierdzałby dwa razy, a za pierwszym razem na próżno. Zatwierdzanie gotowej, działającej zmiany jest tańsze, a pułapkę dopasowania specyfikacji do kodu rozbraja porównanie z `main`.

## `sowa review`: zmiany w znaczeniu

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

Kolejność jest stała: uprawnienie, [dane w bazie](#dane-w-bazie), osłabienie, usunięty test, rozszerzenie, zwykłe (tabela w [design.md](design.md#sowa-review)). W bibliotece przed rozszerzeniem stoi jeszcze „psuje aplikacje”, a na końcu raportu [numer następnej wersji](libraries.md#numer-wersji). Nie trzeba niczego ustawiać: nowe uprawnienie jest zawsze na górze, bo zawsze znaczy „kod może zrobić coś, czego wcześniej nie mógł”.

**Osłabienie sprawdza solver.** Dla każdego zmienionego warunku `sowa review` pyta, czy stary warunek wynika z nowego:

- wynika: warunek jest taki sam albo ostrzejszy,
- nie wynika: warunek jest luźniejszy, a solver podaje kontrprzykład, np. „dopuszcza 101”,
- solver nie wie, np. przy arytmetyce nieliniowej: zmiana trafia do osłabień z dopiskiem „nie udało się porównać”.

Kierunek zależy od miejsca. Luźniejszy warunek w definicji typu albo w wyniku to osłabienie, bo reszta programu na nim polega. Luźniejszy warunek na parametrze to rozszerzenie: funkcja przyjmuje więcej danych, co widać, ale nic nie psuje. Ostrzejszy warunek na parametrze wyłapie kompilator u każdego wywołującego. Aplikacji, które używają biblioteki, jej autor nie widzi, więc w bibliotece taka zmiana ma kategorię „psuje aplikacje”.

Osłabieniem jest też zamiana `proof` na `property`: twierdzenie zostaje to samo, ale zamiast dowodu jest tylko 100 losowych przypadków. Zamiana w drugą stronę to zwykła zmiana.

### Dane w bazie

Testy działają na pustej bazie, a w prawdziwej są wartości zapisane przed zmianą. Gdy faktura dostaje pole `currency`, testy przechodzą, a program po wdrożeniu kończy się błędem na pierwszej starej fakturze. Dlatego `sowa review` bierze typy, którymi program z gałęzi bazowej czytał każdą kolekcję (`db.get<Invoice>`, `db.all<Invoice>`), i sprawdza, czy nowy program przeczyta każdą ich wartość:

```
  [3] dane w bazie    invoices          src/invoice.sowa:30         stare wartości nie pasują: nowe pole currency
                                                                    zamienia je upgrade_invoices
```

Pierwsza linia mówi, co się stanie ze starymi wartościami:

| Raport | Kiedy |
|---|---|
| „stare wartości nie pasują” | nowe pole bez wartości zastępczej, pole innego typu, inna nazwa pola |
| „część starych wartości może nie pasować” | ostrzejszy warunek, usunięty wariant; solver podaje przykład, np. „nie pasuje np. 0” |
| „zapis starej wartości skasuje jej pole `phone`” | pole usunięte z typu: odczyt je pomija, a następny zapis go już nie ma |
| „starych wartości typu `InvoiceBefore` nic już nie czyta” | usunięta funkcja, która je zamieniała; baza, która ominęła tamtą wersję, zostaje ze starymi wartościami |
| „program nie używa już tej kolekcji” | usunięta kolekcja albo zmieniona jej nazwa; raport podaje nową kolekcję z takimi wartościami |

Druga linia mówi, czy coś te wartości zamienia, czyli czy jest funkcja, która czyta je starym typem i zapisuje tę samą kolekcję. Najważniejsze są dwie odpowiedzi: „nic ich nie zamienia” i „zamienia je `upgrade_invoices`, ale program nigdzie tego nie wywołuje”.

Trzecia linia ostrzega przed złą kolejnością typów w odczycie. Z unii wygrywa pierwszy typ, który pasuje, a pole spoza typu się pomija. Przy `tx.all<InvoiceBefore | Invoice>` nowa faktura czyta się więc jako stara i traci walutę. Nowy typ musi stać pierwszy: `tx.all<Invoice | InvoiceBefore>`.

Zmiana, po której każda stara wartość dalej pasuje, nie ma tu wiersza: nowa lista, pole z `NoValue` albo `NoField`, nowy wariant, luźniejszy warunek.

Raport widzi typy, a nie dane:

- „Nie pasują” znaczy, że nie pasowałaby żadna wartość starego typu. Nie wie, czy w bazie w ogóle coś jest.
- „Zamienia je `upgrade_invoices`” nie znaczy, że robi to dobrze. Od tego jest test, który zapisuje stare wartości i uruchamia tę funkcję.
- Kolekcji, którą program z gałęzi bazowej tylko zapisywał, raport nie sprawdza, bo jej typu nie ma w kodzie.
- Typ może być prywatny, w `impl/`. Raport też go sprawdza, ale zmiana w `impl/` po zatwierdzeniu PR zatwierdzenia nie unieważnia.

### Użycie zasobów

Adres serwera i katalog ustala `sowa.toml`, więc kod nie połączy się z innym serwerem, a zmianę adresu widać na górze raportu jako „uprawnienie”. Funkcja, która ma już `ksef: Http`, może jednak zacząć wysyłać co innego albo pod inną ścieżkę, a jej kodu w `impl/` nikt nie czyta. Dlatego `sowa review` wypisuje każde nowe, zmienione i usunięte użycie sieci, plików i bazy, także w funkcjach z `impl/` i w bibliotekach:

```
Użycie zasobów (sieć, pliki, baza): 1 zmiana

  nowe       send_to_ksef  impl/ksef.impl.sowa:23  (ksef: https://ksef.example/api)
        ksef.post("/kopia", to_json(invoice))
```

Użycie to wywołanie metody (`ksef.post(…)`) i przekazanie zasobu innej funkcji (`send(x, ksef)`). Drugiej nazwy (`kopia = ksef`) zabrania kompilator. Gdy wywołanie jest to samo, ale zmienił się kod, od którego mogą zależeć jego dane, np. funkcja licząca ścieżkę, raport podaje obie funkcje:

```
      wywołania te same, ale zmienił się kod, od którego mogą zależeć ich dane:
        send_to_ksef  impl/ksef.impl.sowa:20, przez: to_ksef
```

To pełna lista z kodu, a nie próba na losowych danych, i niczego się w niej nie skraca do „i 5 innych”. Raport nie ocenia, czy użycie jest dobre. Zegara, losowości, terminala i okna nie obejmuje.

### Zmienione wyniki

Kodu z `impl/` człowiek nie czyta, a w `src/` widać tylko sygnatury i kilka przykładów. Zmiana, której nie sprawdza żaden test, mogłaby więc przejść niezauważona. Dlatego `sowa review` uruchamia starą i nową wersję na tych samych danych i pokazuje, gdzie wynik jest inny:

```
Wyniki: 3 funkcje dają inny wynik dla tych samych danych

  totals  inny wynik dla 6 z 1000 danych
      zmieniony kod: line_vat impl/invoice.impl.sowa:16, totals impl/invoice.impl.sowa:7
      line = Line(name: "Usługa", quantity: 1, unit_net: 33.33, vat: Vat23)
      line2 = Line(name: "Usługa", quantity: 1, unit_net: 33.33, vat: Vat23)
      totals([line, line2]).gross
        było: 81.99
        jest: 82.00

      zmienia się przez to także: list_page, to_ksef
      porównane: 9 funkcji, na każdą 1000 losowych danych
```

Tu agent zaczął zaokrąglać VAT osobno dla każdej pozycji. Specyfikacja się nie zmieniła i wszystkie testy przeszły.

O tym, co jest w raporcie, nie decyduje agent. Porównywane są funkcje ze `src/`, z których da się dojść do zmienionego kodu, także przez funkcje z `impl/`, typy i biblioteki. Przeniesienie reguły do `impl/` jej nie ukryje, jeśli wpływa na wynik funkcji ze `src/`.

Zmieniony wynik nie musi być błędem: człowiek ocenia, czy tak miało być. Dobry wynik warto zapisać jako `example`.

**„Bez różnic” to nie dowód.** Dane są losowe, więc raport może przeoczyć rzadki przypadek. Nie porówna też:

- nowej funkcji, bo nie ma starej wersji, i funkcji ze zmienionymi parametrami,
- funkcji, która nic nie zwraca, np. `main`, i tego, co funkcja zapisała w bazie albo wysłała: porównywany jest tylko zwrócony wynik. Zmiany w takim kodzie pokazuje [Użycie zasobów](#użycie-zasobów).

Funkcje ze zmienionymi parametrami i bez wyniku raport wymienia z nazwy jako nieporównane.

## `sowa ask`: pytania o luki

`sowa review` pokazuje, co się w specyfikacji zmieniło. `sowa ask` pokazuje, czego w niej brakuje: wynik, który daje obecny kod, a którego nie sprawdza żaden test.

```
$ sowa ask

1. vat_percent  src/types.sowa:18
   desc: „Stawka VAT w procentach. Zwolnienie (Exempt) liczy się jak 0%.”

   Przy takich danych:
     vat_percent(Vat5)
   wynik to 5. Żaden test tego nie sprawdza: po zmianie 5 → 6 w impl/types.impl.sowa:5
   wynik to 6, a testy dalej przechodzą.
   Czy obecny wynik jest dobry?

   Jeśli wynik jest dobry, dopisz pod fn vat_percent w src/types.sowa:
     example vat_percent(Vat5) == 5
   Jeśli nie, dopisz ten przykład z dobrym wynikiem i popraw kod w impl/.
```

1. Agent uruchamia `sowa ask`, gdy testy przechodzą, i wkleja pytania do PR.
2. Człowiek odpowiada „tak” albo podaje dobry wynik. Nie musi znać kodu, wystarczą dane i wynik.
3. Agent dopisuje `example` do `src/`, a przy złym wyniku poprawia też `impl/`. Pytanie już się nie powtórzy.

Agent nie odpowiada na pytania sam. Obecny wynik może być błędem, a `example` z takim wynikiem zapisałby błąd w specyfikacji. `sowa review` pokazuje nowe przykłady przed zatwierdzeniem.

Jak powstają pytania i czego nie znajdą: [compiler/README.md](../compiler/README.md).

## Gdzie wolno używać zasobu: `only`

Większości `impl/` człowiek nie czyta. Zatwierdza więc serwer w `sowa.toml` i wie, że program nie połączy się z innym, ale nie wie, **które miejsca w kodzie** coś do niego wysyłają. Agent może później dopisać w `impl/` prywatną funkcję, która wyśle coś jeszcze przez zasób dostępny w tym miejscu, i żadna sygnatura w `src/` się nie zmieni.

`only` przy zasobie to zamyka:

```toml
[resources]
ksef = { type = "Http", url = "https://ksef.example/api", only = ["ksef"] }
```

Metodę zasobu `ksef` wolno teraz wywołać tylko w `src/ksef.sowa` i `impl/ksef.impl.sowa`. Gdy agent dopisze w `impl/orders.impl.sowa` funkcję `audit`, która woła `ksef.post("/copy", body)`, program się nie skompiluje:

```
błąd: impl/orders.impl.sowa:6: ksef.post: zasobu ksef można używać tylko w ksef (only w sowa.toml), a to moduł orders; wywołaj funkcję stamtąd i przekaż jej ksef
```

Agent ma dwie drogi. Może użyć funkcji z `ksef`, czyli z pliku, który człowiek obserwuje, albo poprosić o zmianę listy. Listę zmienia człowiek, a `sowa review` pokazuje to na górze:

```
  [1] uprawnienie     ksef  sowa.toml:5   zmieniony zasób: Http: https://ksef.example/api  →  Http: https://ksef.example/api, tylko w ksef
```

Jak z tego korzystać:

1. **Zbierz używanie ważnego zasobu w jednym małym module**, np. `ksef`. Reszta programu woła jego funkcje i tylko przekazuje im zasób.
2. **Wpisz ten moduł w `only`.** Zacznij od zasobów, przez które dane wychodzą na zewnątrz albo giną: `Http`, `Tcp`, `Db`, `Files`.
3. **Dopisz `impl/ksef.impl.sowa` do CODEOWNERS**, jeśli chcesz zatwierdzać każdą zmianę w tym pliku. Samo `only` tego nie wymaga.

`only` nie sprawdza, co dozwolony moduł wysyła. Zmniejsza tylko liczbę plików, które trzeba pod tym kątem przeczytać. Inny moduł nadal może przekazać złe dane funkcji z `ksef`, dlatego jej parametry powinny mieć dokładne typy, np. `Invoice` zamiast `String`.

Listy nie da się obejść drugą nazwą, bo `kopia = ksef` to błąd kompilacji. Literówka w nazwie pola, np. `onyl`, też jest błędem. Pełne reguły są w [design.md](design.md#zasoby-resources-w-sowatoml), a odrzucone warianty w [rationale.md](rationale.md#only-gdzie-wolno-używać-zasobu-2026-12-30).

## Opisy: `docs.lock`

Tekstu nie da się sprawdzić, ale da się wykryć, że mógł się zdezaktualizować. `docs.lock` trzyma hash sygnatury z warunkami i uprawnieniami z chwili, gdy człowiek potwierdził opis. Po zmianie sygnatury `sowa check` wskazuje akapity do przejrzenia, a `sowa review` na końcu pyta o każdy. Szczegóły w [design.md](design.md#co-sprawdza-kompilator).

To jedyny plik z zatwierdzeniami w projekcie. Leży pod CODEOWNERS, więc agent może przygotować wpis, ale PR bez zgody właściciela nie wejdzie.

## Dlaczego tak

- **Gwarancję daje review, a nie plik.** Review PR już istnieje w każdym zespole i agent nie zatwierdzi sam swojego PR, o ile działa na własnym koncie (zob. [Kiedy CODEOWNERS nie wystarcza](#kiedy-codeowners-nie-wystarcza)). Sowa nie wymyśla nowego mechanizmu uprawnień, tylko mówi recenzentowi, na co patrzeć, i pilnuje, żeby po zatwierdzeniu specyfikacja się nie zmieniła.
- **Zatwierdza się znaczenie, nie kod.** Człowiek zatwierdza „ta funkcja może wysyłać e-maile przez smtp.webid.pl”, a nie każdą poprawkę w jej środku.
- **Jedno zatwierdzenie na PR.** Nie ma zatwierdzania funkcji po kolei, więc nie ma zmęczenia zatwierdzaniem, w którym po tygodniu klika się bez czytania.
- **Polityka też jest chroniona.** Agent nie doda zasobu w `sowa.toml`, bo ten plik też wymaga zgody właściciela.
- **Proces jest sprawdzany.** `sowa check` sprawdza, czy CODEOWNERS obejmuje `src/`, `docs/`, `sowa.toml` i `docs.lock`. Bez tego wszystkie powyższe zabezpieczenia byłyby tylko umową.

## Kiedy CODEOWNERS nie wystarcza

CODEOWNERS chroni tylko wtedy, gdy agent i człowiek to **dwie różne tożsamości**. W praktyce agent często działa na koncie człowieka: ten sam `gh auth`, ten sam token, ta sama tożsamość w gicie. Wtedy:

- autor PR i właściciel z CODEOWNERS to ta sama osoba, więc wymóg zgody właściciela albo nie da się spełnić, albo omija go uprawnienie admina,
- agent z tokenem admina może scalić PR z pominięciem reguł albo wypchnąć zmianę prosto na `main`.

CODEOWNERS działa, gdy spełnione są wszystkie warunki:

1. agent ma **osobne konto** (konto bota, GitHub App albo osobny token) bez prawa zatwierdzania i scalania,
2. gałąź `main` ma ochronę: wymagane review od właściciela z CODEOWNERS, wymagany `sowa check --ci` i **brak wyjątku dla adminów**,
3. token człowieka nie jest dostępny w środowisku agenta.

Jeśli choć jeden warunek nie jest spełniony, a zwłaszcza gdy ktoś pracuje sam z agentem na jednym koncie, zostaje podpis.

## Praca bez PR albo na jednym koncie

Kto pracuje sam z agentem, może zatwierdzać specyfikację podpisanym commitem:

```toml
[review]
approvers = ["reviewer@intum.com"]
sign      = true
```

`sowa review --approve` robi pusty commit podpisany kluczem SSH, tak jak podpisuje się commity w gicie. `sowa check --ci` sprawdza, czy ostatni taki commit ma podpis osoby z `approvers` i czy od niego nie zmienił się żaden plik specyfikacji. To ten sam check co w kroku 4 [Zatwierdzenia na końcu](#zatwierdzenie-na-końcu), tylko zatwierdzeniem jest commit, a nie review w PR.

### Kto jest na liście

`approvers` leży w `sowa.toml`, a ten plik może zmienić także agent. Dlatego liczy się lista z poprzedniego zatwierdzenia, a nie bieżąca:

1. Pierwsze zatwierdzenie podpisuje ktoś z listy, którą zatwierdza. Tu zaczyna się zaufanie, więc przed pierwszym `sowa review --approve` sprawdź, kto jest w `approvers`.
2. Każde następne podpisuje ktoś z listy zatwierdzonej przed nim. Nową osobę dopisuje więc ktoś, kto już na niej jest.
3. Wyłączenie `sign` zatwierdza się tak samo, podpisem.

```
błąd: specyfikacja zmieniła się po zatwierdzeniu (zatwierdzone na 6b259df, podpis @anna)
        sowa.toml
      potrzebne ponowne zatwierdzenie: sowa review --approve
      podpis @agent z 1c0e4d2 się nie liczy: tej osoby nie ma na liście approvers zatwierdzonej wcześniej
```

W PR liczy się lista z gałęzi docelowej, także gdy gałąź PR odeszła od niej wcześniej. PR, który dopiero włącza `sign`, potrzebuje oprócz podpisu zwykłej recenzji.

Gdy nikt z ostatniej listy nie może już podpisać, np. jedyna osoba skasowała konto, podaj listę w zmiennej `SOWA_APPROVERS` w ustawieniach CI, np. `@anna, @piotr`. Zastępuje ona wszystkie listy z repozytorium. Można jej używać stale: agent bez dostępu do ustawień CI w ogóle nie ma wtedy wpływu na to, kto zatwierdza.

### Klucz

Hasło do klucza nie wystarcza. Jeśli klucz jest odblokowany w `ssh-agent`, agent działający w tym samym terminalu też może nim podpisać. Klucz musi wymagać **potwierdzenia przy każdym użyciu**:

- klucz sprzętowy z dotknięciem (`ed25519-sk`, np. YubiKey),
- `ssh-add -c`, które przy każdym podpisie pyta w okienku systemowym,
- menedżer haseł, który pyta o zgodę przy każdym użyciu klucza (np. agent SSH w 1Password).

Wtedy agent może uruchomić `sowa review --approve`, ale podpisu bez człowieka nie złoży.

Klucz Ed25519 trzeba będzie wymienić. NIST uznaje krzywe krótsze niż 384 bity za przestarzałe, a [po 2027 roku ich nie dopuszcza](https://csrc.nist.gov/projects/crypto-transitions/timelines). Następcą ma być ML-DSA. Na razie `ed25519-sk` zostaje najlepszym wyborem, bo dotknięcie chroni przed agentem, a klucza sprzętowego z ML-DSA do podpisywania w gicie nie znamy. W Sowie niczego nie trzeba będzie zmieniać: podpis sprawdza `ssh-keygen`, więc wystarczy nowy klucz na koncie albo w `allowed_signers`.

Klucze do sprawdzenia podpisu nie mogą leżeć w repozytorium, bo agent dopisałby tam swój. Wpis `"@login"` w `approvers` bierze klucze do podpisu (Signing keys) z konta na GitHubie, a adres e-mail wiersze z pliku `allowed_signers` spoza repozytorium, wskazanego przez `SOWA_ALLOWED_SIGNERS` albo `git config gpg.ssh.allowedSignersFile`. Odwołanie osoby to usunięcie jej z `approvers` (zmiana w `sowa.toml`, więc też wymaga zatwierdzenia) albo usunięcie klucza z konta. Po usunięciu klucza jej dawne zatwierdzenia przestają się liczyć. Gdy to ona dodała następne osoby, zatwierdza odtąd ktoś z ostatniej listy, której podpis nadal da się sprawdzić, albo `SOWA_APPROVERS`. Jak to działa w kompilatorze, opisuje [compiler/README.md](../compiler/README.md#przegląd-i-zatwierdzanie).

## Drugi agent jako recenzent

Pomysł: jeden agent pisze kod, drugi, „pewniejszy”, go zatwierdza. Człowiek miałby wtedy mniej pracy. Sprawdzi się to jako filtr przed człowiekiem, ale nie zamiast niego:

- **Błędy się nakładają.** Dwa modele, zwłaszcza z tej samej rodziny, mają podobne ślepe plamy. Czego nie zauważył autor, często nie zauważy recenzent. Modele oceniają też łagodniej teksty podobne do własnych.
- **Autor może przekonać recenzenta.** Opis PR, komentarze w kodzie i `desc` to tekst, który czyta recenzent. Agent piszący, nawet bez złych zamiarów, uzasadni w nim osłabienie tak, że brzmi rozsądnie. W skrajnym przypadku to wstrzyknięcie poleceń.
- **Recenzent nie wie, czego chciał człowiek.** Zna tylko treść zadania. Nie oceni, czy rabat do 1000% to pomyłka, czy nowa oferta.

Dlatego agent-recenzent w Sowie nie decyduje o tym, co może zatwierdzić. Decydują kategorie z `sowa review`, czyli kompilator:

| Kategoria w `sowa review` | Kto zatwierdza |
|---|---|
| uprawnienie, dane w bazie, osłabienie, usunięty test, „psuje aplikacje”, zmiana w `docs.lock` | tylko człowiek; agent-recenzent pisze uwagi w PR |
| rozszerzenie, zwykłe | agent-recenzent albo człowiek |

Warunki, żeby to działało:

1. **Osobne konto** agenta-recenzenta (`[review] agent` w `sowa.toml`), z prawem zatwierdzania PR, ale bez prawa zapisu do repozytorium. Konto jest w zespole z CODEOWNERS, więc jego zatwierdzenie spełnia wymóg GitHuba, a `sowa check --ci` pilnuje reszty.
2. **Inny model niż u autora**, najlepiej od innego dostawcy. Błędy nakładają się wtedy rzadziej.
3. **Recenzent dostaje treść zadania, wynik `sowa review` i diff `src/`**, a nie opis PR, historię rozmowy ani uzasadnienia autora. Ocenia, czy specyfikacja pasuje do zadania, a nie czy autor ją dobrze obronił.
4. **`sowa check --ci` sprawdza kategorie**, a nie ufa recenzentowi: zatwierdzenie konta z `[review] agent` przy zmianie z kategorii „tylko człowiek” się nie liczy.

Zysk jest największy przy małych, częstych zmianach: nowa czysta funkcja, dodatkowy `example`, poprawka `desc`. Tam człowiek i tak klikałby „zatwierdź” bez czytania. Przy zmianach, które coś otwierają albo luzują, recenzent skraca pracę człowieka, bo wskazuje, na co patrzeć, ale jej nie zastępuje.

## Jak to robią inni

- **Design by contract** (Eiffel, SPARK, TLA+): kontrakt jest częścią kodu i jest sprawdzany, ale żadne narzędzie nie pokazuje recenzentowi, że kontrakt w zmianie jest słabszy niż przed nią.
- **[cargo-vet](https://github.com/mozilla/cargo-vet)** (Mozilla): audyty zależności zapisane w pliku z informacją, kto i co sprawdził. Dotyczy cudzych bibliotek, a nie własnego kodu.
- **Narzędzia do zmian w API** ([buf breaking](https://buf.build/docs/breaking/), [cargo-semver-checks](https://github.com/obi1kenobi/cargo-semver-checks)): wykrywają zmiany w interfejsie, które psują wywołujących. `sowa review` robi coś podobnego dla warunków i uprawnień, z solverem zamiast listy reguł.
- **[CODEOWNERS](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/about-code-owners)** (GitHub, GitLab): wymagana zgoda właściciela dla wybranych ścieżek. Sowa z tego korzysta, a nie zastępuje.
- **[Boruna](https://github.com/escapeboy/boruna)**: łańcuchy dowodowe z hashami dla wykonań, zob. [comparison.md](comparison.md).

## Otwarte pytania

- GitLab i inne platformy: jak `sowa check --ci` ma odczytać, na którym commicie człowiek zatwierdził zmianę?
- Duży PR ze specyfikacją: czy `sowa review` ma grupować zmiany po module, gdy jest ich kilkadziesiąt?
- Duża zmiana, przy której warto zapytać o kierunek wcześniej: wystarczy komentarz w szkicu PR z bieżącym `sowa review`, czy potrzebne jest coś więcej?
- Co z konfliktami w `docs.lock`, gdy dwa PR zatwierdzają różne opisy? Może jeden wiersz na symbol i sortowanie, żeby merge był prosty.
- Agent-recenzent: czy „usunięty test” zastąpiony mocniejszym `property` też musi iść do człowieka? Solver mógłby sprawdzić, że nowy test obejmuje stary.
