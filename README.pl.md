# Sowa

**AI pisze kod. Ty zatwierdzasz specyfikację. Resztę sprawdza kompilator.**

[sowalang.org](https://sowalang.org) · [Szybki start](#szybki-start) · [Przykłady](examples/README.md) · [Dokumentacja](#dokumentacja) · [In English](README.md)

Agent w godzinę napisze 800 linii kodu. Nikt ich uczciwie nie przeczyta, więc review kończy się na „wygląda OK”.

Sowa to język programowania, który odwraca ten układ. Czytasz i zatwierdzasz krótką specyfikację, a kod, którego nie czytasz, nie może wyjść poza to, na co jest twoja zgoda. Pilnuje tego kompilator, a nie dobra wola agenta.

## Trzy rzeczy, których agent nie zrobi po cichu

Każdą z tych prób wykonaliśmy na projekcie [examples/invoices](examples/invoices/), który wystawia faktury. Wyniki są prawdziwe, z `SOWA_LANG=pl`, bo domyślnie Sowa pisze po angielsku. `…` oznacza pominięty fragment.

### 1. Nie wyśle danych tam, gdzie nie powinien

Agent dopisuje w funkcji liczącej pozycję faktury wysyłkę kopii na obcy adres:

```
$ sowa check
…
błąd: impl/invoice.impl.sowa:2: nieznana nazwa mail
…
```

Poczta to uprawnienie, a ta funkcja go nie dostała. Agent próbuje więc dopisać je sobie sam:

```
$ sowa check
…
błąd: impl/invoice.impl.sowa:1: sygnatura różni się od specyfikacji (src/invoice.sowa:34):
  src:  fn line_net(line: Line, discount: Percent) -> Money(value >= 0)
  impl: fn line_net(line: Line, discount: Percent, mail: Tcp) -> Money(value >= 0)
…
```

### 2. Nie osłabi zasad, żeby testy przeszły

Agent może zmienić specyfikację, ale wtedy zobaczysz to na samej górze, od najbardziej ryzykownej zmiany:

```
$ sowa review --base main
Specyfikacja (src/, docs/, tests/, sowa.toml): 3 zmiany

  [1] uprawnienie     send_reminder  src/sending.sowa:17   nowa funkcja z Tcp (mail: smtp://smtp.webid.pl:587?from=faktury@webid.pl)
  [2] osłabienie      Percent        src/types.sowa:5      value >= 0 && value <= 100  →  value >= 0 && value <= 1000
                                                           dopuszcza np. 101
  [3] usunięty test   totals         src/invoice.sowa:50   property totals(lines, discount).net <= totals(lines, 0).net
```

To skrót: pełny wynik pokazuje też, kto jeszcze może wysyłać pocztę i które opisy trzeba przejrzeć. Zamiast diffu całego kodu dostajesz trzy decyzje. W repozytorium z CODEOWNERS i `sowa check --ci` taka zmiana nie przejdzie bez twojej zgody.

### 3. Nie ukryje błędu w kodzie, którego nie czytasz

Agent myli znak i rabat podnosi cenę. Łapie to przykład ze specyfikacji, reguła sprawdzana na losowych danych i przykład z dokumentacji dla użytkownika:

```
$ sowa test
…
BŁĄD src/invoice.sowa:38: przykład (line_net)
    line_net(Line(name: "Usługa", quantity: 2, unit_net: 50, vat: Vat23), 10) == 90
    lewa strona:  110.00
    prawa strona: 90.00
…
3 z 32 testów nie przechodzi. Przechodzą: …
```

## PR, który mówi, co się zmieniło

Zwykły PR pokazuje zmienione linie, a co z nich wynika, musisz ustalić sam. W Sowie mówi to kompilator:

| | Zwykły PR | PR w Sowie |
|---|---|---|
| nowy dostęp do sieci, plików albo bazy | gdzieś w diffie | na samej górze, z adresem serwera |
| luźniejszy warunek | `100` zmienione na `1000` | „osłabienie” i wartość, która teraz przechodzi |
| usunięty albo zmieniony test | jeden z wielu plików | osobna pozycja na liście |
| inny wynik dla tych samych danych | dowiesz się na produkcji | funkcja, dane, poprzedni wynik i nowy |
| zmiana w samym kodzie | czytasz całość | „nie wymaga przeglądu” |

Wyniki są porównywane na losowych danych, więc brak różnic to mocna wskazówka, a nie dowód. Raport wkleja do opisu PR agent albo dodaje go CI jako komentarz, a `sowa check --ci` pilnuje, żeby po twojej zgodzie nic w specyfikacji się nie zmieniło. Zobacz [poprawkę w bibliotece](https://github.com/sowalang/search/pull/2), [całą aplikację w jednym PR](examples/fakturownia_web/PR.md) i [zasady takiego opisu](docs/pull-requests.md).

## Szybki start

Na macOS i Linuksie, bez Rusta:

```sh
curl -fsSL https://sowalang.org/install | sh
git clone https://github.com/sowalang/sowa
sowa run sowa/examples/hello
```

[Skrypt instalacyjny](install.sh) umieszcza jeden program w `~/.local/bin` i niczego więcej nie zmienia. `sowa check`, `sowa test` i `sowa run` działają od razu. `sowa build` potrzebuje [Rusta](https://rustup.rs), chyba że z `--native` na macOS na Apple Silicon. Programy z bazą danych korzystają z systemowego SQLite. W minimalnym Linuksie, np. w obrazie Dockera, może go nie być: na Debianie i Ubuntu zainstaluj `libsqlite3-0`. Możesz też [zbudować kompilator samodzielnie](compiler/README.md).

Komunikaty są domyślnie po angielsku. Polskie włącza `export SOWA_LANG=pl` albo opcja `--lang pl`.

Nie musisz uczyć się składni. Wklej swojemu agentowi:

```text
Zainstaluj Sowę: curl -fsSL https://sowalang.org/install | sh
Sklonuj https://github.com/sowalang/sowa. W tym repozytorium przeczytaj AGENTS.md i docs/specification.md, obejrzyj examples/invoices.
Potem napisz w Sowie program, który … Pokaż mi do zatwierdzenia tylko pliki z src/.
```

## Jak wygląda kod

To czytasz ty:

```
// src/offer.sowa
type Price   = Money(value > 0)
type Percent = Int(value >= 0 && value <= 100)
type SendError = mailer.Refused | TcpError

fn apply_discount(price: Price, pct: Percent) -> Money(value <= price)
  desc Cena po rabacie. Nigdy wyższa niż przed rabatem.
  example apply_discount(200, 25) == 150
  proof apply_discount(price, 0) == price

fn send_offer(to: mailer.Address, price: Price, mail: Tcp) -> mailer.Delivery | SendError
  desc Wysyła ofertę e-mailem.
```

To pisze agent:

```
// impl/offer.impl.sowa
fn apply_discount(price: Price, pct: Percent) -> Money(value <= price)
  return price - price * pct / 100

fn send_offer(to: mailer.Address, price: Price, mail: Tcp) -> mailer.Delivery | SendError
  return try mailer.send(mailer.message(to, "Oferta", html"<p>Cena: {price} zł</p>"), mail)
```

- **`value` to sprawdzana wartość.** `Percent` nigdy nie będzie spoza zakresu 0–100.
- **`example` to test, a `proof` to dowód.** `proof` ma zachodzić dla każdej ceny. Gdy kompilator nie znajdzie dowodu, zgłasza błąd. Gdzie dowodu nie będzie, zostaje `property`: ten sam zapis, sprawdzany na 100 losowych danych.
- **`mail: Tcp` to uprawnienie.** `apply_discount` go nie ma, więc nie wyśle e-maila. Jedyny serwer poczty to ten zatwierdzony w `sowa.toml`. Rozmawia z nim biblioteka [`mailer`](https://github.com/sowalang/mailer).
- **`mailer.Delivery | SendError`** mówi, że wysyłka może się nie udać. `try` przekazuje błąd wyżej.

Kod z `impl/` też da się czytać: wystarczy znać `if`, `return` i wywołania funkcji. Nie ma makr, a każdą rzecz pisze się na jeden sposób.

## Jak to działa na co dzień

1. Opisujesz agentowi, co ma powstać.
2. Agent pisze specyfikację, kod i testy, aż całość działa.
3. Czytasz `sowa review` i zatwierdzasz raz, gotową wersję.
4. Agent poprawia dalej `impl/` bez pytania. Zmiana specyfikacji albo istniejącego testu wymaga nowej zgody i pilnuje tego CI (`sowa check --ci`).

Czym różni się to od innych języków i narzędzi, mówi [porównanie](docs/comparison.md#czego-nie-ma-w-innych-językach).

### Czego Sowa nie załatwi

Funkcja, która ma uprawnienie do poczty, nadal może wysłać złą treść. Sowa pokaże ci, które funkcje je mają, ale zła specyfikacja da zły program. Słabe strony projektu opisuje [ocena](docs/assessment.md), a granice zatwierdzania [approval.md](docs/approval.md#kiedy-codeowners-nie-wystarcza).

## Co już działa

<img src="examples/tetris/assets/screenshot.png" alt="Tetris napisany w Sowie" width="260" align="right">

- [Faktury](examples/invoices/): mały projekt, od którego najlepiej zacząć.
- [Tetris](examples/tetris/) i [mapa z Dooma](https://github.com/sowalang/doom): w oknie, a Tetris także w przeglądarce i jako [natywna aplikacja na iPhonie i Androidzie](#na-telefonie).
- [Tasman](https://github.com/sowalang/tasman1), gra logiczna z 1995 roku przepisana z Turbo Pascala: w oknie na macOS i w przeglądarce. W nową wersję, z regułami w Sowie, można zagrać na [tasman.pl](https://tasman.pl/).
- [Serwer zadań](examples/todobackend/): SQLite, REST API i HTMX.
- [Klient PostgreSQL](https://github.com/sowalang/postgres) napisany w całości w Sowie.
- [Aplikacja do faktur z KSeF](examples/fakturownia_web/) razem z [wynikiem `sowa review`](examples/fakturownia_web/PR.md), z którego człowiek ją zatwierdza.
- [Lista klientów](https://github.com/sowalang/soweb-examples), w której AI proponuje zmiany, a człowiek je zatwierdza.
- [Sześć zadań z Olimpiady Sztucznej Inteligencji](https://github.com/sowalang/soai-examples), np. rozpoznawanie zaburzeń serca w zapisie EKG.
- [Trzy zadania z olimpiad informatycznych](examples/oi/): przechodzą wszystkie oficjalne testy, ale dwa przekraczają limit pamięci.
- [Kompilator Sowy napisany w Sowie](compiler-sowa/docs/compiler.md), który buduje sam siebie.
- [Prototyp małego systemu operacyjnego](https://github.com/sowalang/soos): nowa wersja programu wchodzi na serwer tylko z podpisem człowieka.

[Wszystkie przykłady](examples/README.md)

<br clear="right">

## Sowa i Blood

[Blood](https://github.com/anomalyco/blood) stawia na szybkość, a Sowa na to, żeby człowiek wiedział, co zatwierdza. Przy okazji nie jest wolna. Te same programy w obu językach, Apple M3 Ultra (28 rdzeni), pomiary z końca grudnia 2026 i z Blooda 0.0.26 (pierwszy wiersz z 2 stycznia 2027 i z Blooda 0.0.30):

| | Sowa | Blood |
|---|---|---|
| testy po małej zmianie | **0,02 s** | 0,55 s |
| serwer z SQLite, lista 3 zadań, zapytania na sekundę | **160 400** | 86 100 |
| filtr po liczbie w CSV, 560 MB | **145 ms** | 328 ms |
| liczba wierszy CSV z cudzysłowami, 532 MB | 108 ms | **72 ms** |
| pamięć przy statystykach z CSV, 56 MB | 27 MB | **3 MB** |

Na dużych plikach Sowa sama dzieli pracę między wszystkie rdzenie. Blood domyślnie używa jednego i zużywa mniej procesora oraz pamięci. Gdy Sowa ma 4 wątki zamiast 28, zwykle traci przewagę. Program do CSV w Bloodzie też umie użyć więcej rdzeni: z `--jobs 4` liczy wiersze i statystyki 2–5 razy szybciej niż Sowa. Wszystkie pomiary, także te przegrane, i sposób ich powtórzenia są w [docs/performance.md](docs/performance.md).

## W przeglądarce

<a name="gra-w-oknie-i-na-stronie"></a><a name="serwer-strony-w-sowie"></a>`sowa build --target wasm` buduje program, który w całości działa na stronie. Ten sam Tetris działa w oknie i w przeglądarce. Strona może też wołać pojedyncze funkcje Sowy, np. `app.sales.discount.percent(12)`, z warunkami z typów. Gdy potrzebuje tylko funkcji, `sowa build --target js` zapisuje je jako mały moduł JavaScriptu. [Jak to uruchomić](docs/browser.md)

## Na telefonie

`sowa build --target ios` i `--target android` budują natywną aplikację, bez HTML-a, JavaScriptu i projektu w Xcode albo Android Studio. Pierwszą jest [Tetris](examples/tetris/): niecały 1 MB, a cała gra jest w Sowie. Budowanie działa na macOS na Apple Silicon, a `--target android` wymaga Sowy nowszej niż 0.3.5, Javy i Android SDK. Na własnego iPhone’a aplikację trzeba podpisać swoim kontem Apple. `Files`, `Server` i `Tcp` na telefonach jeszcze nie działają. [Jak uruchomić Tetrisa](examples/tetris/README.md#uruchomienie)

## Biblioteki

Bibliotekę może wydać każdy jako repozytorium gita, a `sowa add` [dodaje ją do projektu](docs/libraries.md). Po nazwie widać, co to za biblioteka:

- **Z przedrostkiem `so`:** osobny produkt, który można opisać niezależnie. Na przykład framework do stron WWW to [`soweb`](https://github.com/sowalang/soweb), a mały system operacyjny to [`soos`](https://github.com/sowalang/soos), na razie prototyp.
- **Bez przedrostka:** biblioteka do jednej znanej rzeczy, nazwana tak jak ona: [`postgres`](https://github.com/sowalang/postgres), [`crypto`](https://github.com/sowalang/crypto).

W tabeli są dotychczasowe biblioteki z tej organizacji i `soos`. Bibliotekę dodaje się, podając jej adres:

```sh
sowa add https://github.com/sowalang/postgres
```

| Nazwa | Do czego jest |
|---|---|
| [`soai`](https://github.com/sowalang/soai) | uczenie maszynowe: sieci neuronowe, lasy losowe, modele z PyTorcha i filtry obrazu |
| [`soweb`](https://github.com/sowalang/soweb) | framework webowy, na razie serwer MCP, przez który AI proponuje zmiany, a człowiek je zatwierdza, i ekran, który zmienia się w przeglądarce bez wczytywania strony |
| [`soos`](https://github.com/sowalang/soos) | mały system operacyjny, prototyp: program do uruchomienia, a nie biblioteka do dodania |
| [`postgres`](https://github.com/sowalang/postgres) | klient bazy PostgreSQL: zapytania, transakcje i hurtowe wstawianie |
| [`sojob`](https://github.com/sowalang/sojob) | zadania w tle zapisane w PostgreSQL, z ponawianiem |
| [`crypto`](https://github.com/sowalang/crypto) | skróty, szyfrowanie, podpisy i tokeny JWT, tylko z algorytmami, które według dzisiejszej wiedzy oprą się komputerom kwantowym; sprawdza też hasła bcrypt z innych aplikacji; jeszcze bez niezależnego audytu |
| [`time`](https://github.com/sowalang/time) | terminy, różnice dat i strefy czasowe |
| [`pdf`](https://github.com/sowalang/pdf) | pliki PDF, np. faktury i raporty |
| [`mailer`](https://github.com/sowalang/mailer) | e-maile z załącznikami przez serwer SMTP |
| [`search`](https://github.com/sowalang/search) | wyszukiwanie w tekstach, które zna polską odmianę i poprawia literówki |
| [`iban`](https://github.com/sowalang/iban) | sprawdza i zapisuje numery rachunków bankowych |
| [`slownie`](https://github.com/sowalang/slownie) | liczby i kwoty słownie po polsku |

Wszystkie biblioteki mają wersje 0.x, więc ich funkcje i typy mogą się jeszcze zmienić. `time`, `pdf` i `sojob` wymagają Sowy 0.3.1 albo nowszej, a `mailer` 0.3.2. Przykłady kodu dla każdej biblioteki są na [sowalang.org/pl/libraries](https://sowalang.org/pl/libraries), a wszystkie repozytoria na [github.com/sowalang](https://github.com/sowalang).

## Adresy w przykładach

W przykładach, dokumentacji i testach używaj adresów z domeny `webid.pl`, we wszystkich repozytoriach [sowalang](https://github.com/sowalang): `db.webid.pl`, `https://api.webid.pl`, `biuro@webid.pl`. Wymyślona domena, np. `firma.pl`, może należeć do kogoś obcego.

## Dokumentacja

- [Specyfikacja i kod](docs/specification.md): podział na `src/` i `impl/`, uprawnienia, co blokuje które zagrożenie.
- [Zatwierdzanie](docs/approval.md): `sowa review`, `docs.lock`, CODEOWNERS i praca bez PR.
- [Opis PR](docs/pull-requests.md): co agent pokazuje człowiekowi i gdzie wkleja wynik Sowy.
- [Dowodzenie i testowanie](docs/proving-and-testing.md): `example`, `property` i `proof`, i czego nie zauważą.
- [Biblioteki](docs/libraries.md): `sowa add` z gita i skąd pewność, że nikt biblioteki nie podmienił.
- [Zasady i składnia](docs/design.md) oraz [gramatyka](docs/grammar.md) na jedną stronę.
- [Kompilacja](docs/compilation.md): przez Rusta, `--native` i inne cele.
- [Szybkość](docs/performance.md) i [jak pisać szybkie programy](docs/optimizing-programs.md).
- [Porównanie z innymi językami](docs/comparison.md) i [przemyślenia](docs/rationale.md): skąd te decyzje i co odrzuciliśmy.
- [Kompilator](compiler/README.md): wszystkie polecenia i opcje.
- [Kolorowanie składni w VS Code](editors/vscode/).

## Status

Wersja 0.3, wczesny etap: składnia może się jeszcze zmienić. CI na każdym PR sprawdza i testuje wszystkie projekty z [examples/](examples/README.md), a także Dooma i drugą grę, [tasman](https://github.com/sowalang/tasman1). `sowa build` korzysta z Rusta. Szybsze budowanie bez niego (`--native`) działa na razie tylko na macOS na Apple Silicon.

Uwagi i krytyka są mile widziane w [Issues](https://github.com/sowalang/sowa/issues).

## Licencja

[MIT](LICENSE). Przykłady przepisane z cudzych programów mają obok własny plik `LICENSE` z licencją oryginału.
