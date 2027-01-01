# Sowa

Język programowania na erę AI: **kod pisze agent, człowiek (lub bardziej zaufany agent) zatwierdza specyfikację**.

Agent w godzinę napisze 800 linii kodu. Nikt ich uczciwie nie przeczyta, więc review kończy się na „wygląda OK”. Sowa odwraca ten układ: człowiek czyta i zatwierdza krótką specyfikację, a kod, którego nie czyta, nie może wyjść poza to, co zatwierdził. Pilnuje tego kompilator, a nie dobra wola agenta.

## Jak wygląda kod

Najprostszy program ma dwa pliki. W `src/` jest specyfikacja, którą zatwierdza człowiek: co funkcja robi, jaki ma typ i przykład, który jest testem.

```
// src/main.sowa
fn greet(name: String) -> String
  desc Powitanie osoby o podanym imieniu.
  example greet("Marta") == "Witaj, Marta!"

fn main(terminal: Terminal)
  desc Pyta o imię i wypisuje powitanie.
```

W `impl/` jest kod, który pisze agent i którego człowiek nie musi czytać:

```
// impl/main.impl.sowa
fn greet(name: String) -> String
  return "Witaj, " + name + "!"

fn main(terminal: Terminal)
  terminal.write("Jak się nazywasz? ")
  name = terminal.read_line()
  terminal.write(greet(name) + "\n")
```

```
$ sowa run examples/hello
Jak się nazywasz? Marta
Witaj, Marta!
```

Cały program jest w [examples/hello/](examples/hello/).

### Większy przykład: oferta z rabatem

```
// src/offer.sowa – to czyta człowiek
type Price   = Money(α > 0)
type Percent = Int(α >= 0 && α <= 100)
type Email   = String(valid_email(α))

fn apply_discount(price: Price, pct: Percent) -> Money(α <= price)
  desc Cena po rabacie. Nigdy wyższa niż przed rabatem.
  example apply_discount(200, 25) == 150
  proof apply_discount(price, 0) == price

fn send_offer(to: Email, price: Price, mail: Mailer) -> Sent | MailError
  desc Wysyła ofertę e-mailem.
```

```
// impl/offer.impl.sowa – to pisze agent
fn apply_discount(price: Price, pct: Percent) -> Money(α <= price)
  return price - price * pct / 100

fn send_offer(to: Email, price: Price, mail: Mailer) -> Sent | MailError
  return try mail.send(to, "Oferta", html"<p>Cena: {price} zł</p>")
```

- **`α` to sprawdzana wartość.** `Percent` nigdy nie będzie spoza zakresu 0–100, a cena po rabacie nie będzie wyższa niż przed nim.
- **`example` to test, a `proof` to dowód.** `example` sprawdza jeden przypadek. `proof` ma zachodzić dla każdej ceny: kompilator sam szuka dowodu, a gdy go nie znajdzie, `sowa check` kończy się błędem. Tam, gdzie dowodu nie będzie, np. gdy wynik liczy pętla, zostaje `property`: ten sam zapis, sprawdzany na 100 losowych danych. Warunek `α <= price` w wyniku `apply_discount` Sowa sprawdza też na losowych danych, domyślnie na 10.
- **`Sent | MailError`** mówi, że wysyłka może się nie udać. `try` przekazuje błąd wyżej.
- **`mail: Mailer` to uprawnienie.** `apply_discount` go nie ma, więc nie wyśle e-maila.

Uprawnienia nie da się utworzyć w kodzie. Jedyny `Mailer` w programie to serwer zatwierdzony w `sowa.toml`:

```toml
[resources]
mail = { type = "Mailer", server = "smtp.firma.pl:587", from = "oferty@firma.pl" }
```

## Jak działa zatwierdzanie

Jeśli agent w `impl/` spróbuje wysłać ofertę innym serwerem, zapisać coś do bazy albo zwrócić nowy rodzaj błędu, kod się nie skompiluje. Żeby to zrobić, musi zmienić `src/`, a tego nie da się scalić bez zgody człowieka.

Agent pracuje swobodnie, aż całość działa. Wtedy zamiast diffu 800 linii człowiek dostaje listę decyzji, od najbardziej ryzykownej:

```
$ sowa review --base main

Specyfikacja (src/, docs/, sowa.toml): 3 zmiany

  [1] uprawnienie     send_reminder  src/sending.sowa:24   nowa funkcja z Mailer (mail: smtp.firma.pl:587)
  [2] osłabienie      Percent        src/types.sowa:5      α <= 100  →  α <= 1000
                                                           dopuszcza np. 101
  [3] usunięty test   totals         src/invoice.sowa:50   property totals(lines, discount).net <= totals(lines, 0).net

Kod (impl/): 3 pliki, 120 linii, nie wymaga przeglądu.
```

Człowiek zatwierdza raz. Potem agent może jeszcze poprawiać `impl/`, ale każda zmiana w `src/` wymaga ponownego zatwierdzenia i pilnuje tego CI.

W `src/` zostają 1–3 przykłady, które tłumaczą funkcję. Reszta testów leży w `tests/`, razem z testami całego programu:

```
// tests/main.test.sowa
test Program pyta o imię i wita
  r = run_main(input: "Marta\n")
  r.output == "Jak się nazywasz? Witaj, Marta!\n"
  r.code == 0
```

Agent może dopisać test w każdej chwili, ale zmiana albo usunięcie testu trafia na górę listy i wymaga zgody.

## Sowa i Blood

[Blood](https://github.com/anomalyco/blood) to nowy język kompilowany do kodu maszynowego, z naciskiem na szybkie budowanie. Trzy programy z jego repozytorium i silnik Dooma napisany w Bloodzie mają kopie w Sowie, więc da się porównać oba języki na tej samej pracy. **Sowa szybciej sprawdza, testuje i buduje, a jej serwer obsługuje więcej zapytań. Obraz w grze rysuje trochę szybciej i w tej samej pamięci. Na dużych plikach zwykle szybsza jest Sowa, tym wyraźniej, im większy plik**. Blood szybciej liczy wiersze w CSV z cudzysłowami, a na plikach do kilkudziesięciu MB wygrywa jeszcze kilka innych pomiarów. Sowa dzieli tam pracę między wiele rdzeni, a Blood używa jednego oraz dużo mniej procesora, a przy CSV także pamięci.

Gotowy program Sowa buduje na dwa sposoby: `sowa build` tłumaczy go na Rusta (domyślnie), a `sowa build --native` sam tworzy kod maszynowy, na razie tylko na macOS na Apple Silicon.

| | Sowa, `sowa build` (Rust, domyślnie) | Sowa, `sowa build --native` | Blood |
|---|---|---|---|
| **Praca nad kodem, po małej zmianie** | | | |
| testy konwertera Markdowna (`sowa test`, bez budowania) | **0,03 s** | **0,03 s** | 0,76 s |
| gotowy program: konwerter Markdowna | 0,42 s | **0,02 s** | 0,51 s |
| gotowy program: serwer zadań | 0,19 s | **0,007 s** | 1,3 s |
| **Serwer z bazą SQLite, zapytania na sekundę** | | | |
| lista 3 zadań w JSON-ie | **160 400** | 138 000 | 86 100 |
| lista 1000 zadań w JSON-ie | **6 330** | 2 770 | 3 150 |
| dodanie zadania | **75 300** | 73 600 | 18 700 |
| dodanie zadania, gdy oba tak samo zapisują na dysk | **75 300** | 73 600 | 48 100 |
| **Gra: mapa z Dooma, 320×168 punktów** | | | |
| narysowanie jednej klatki | **0,108 ms** | 0,195 ms | 0,115 ms |
| start | **4,6 ms** | 7,2 ms | 5,1 ms |
| pamięć | 8 MB | 8–9 MB | 8 MB |
| **Pliki** | | | |
| Markdown na HTML, 10 KB | 1,8 ms | 2,0 ms | 1,8 ms |
| Markdown na HTML, 1,9 MB | **7,1 ms** | 36 ms | 7,6 ms |
| Markdown na HTML, 30 MB | **36 ms** | 518 ms | 80 ms |
| nazwy kolumn z CSV, 560 MB | 2,0 ms | 2,2 ms | 1,9 ms |
| filtr po liczbie w CSV, 56 MB | **23 ms** | 216 ms | 34 ms |
| filtr po liczbie w CSV, 560 MB | **145 ms** | 2110 ms | 328 ms |
| filtr po liczbie w CSV z cudzysłowami, 532 MB | **312 ms** | 7380 ms | 534 ms |
| statystyki z CSV, 56 MB | 26 ms | 133 ms | **24 ms** |
| statystyki z CSV, 560 MB | **197 ms** | 1308 ms | 224 ms |
| statystyki z CSV z cudzysłowami, 532 MB | **236 ms** | 3560 ms | 255 ms |
| liczba wierszy CSV, 56 MB | 9 ms | 28 ms | **7,4 ms** |
| liczba wierszy CSV, 560 MB | 62 ms | 232 ms | 62 ms |
| liczba wierszy CSV z cudzysłowami, 532 MB | 108 ms | 1220 ms | **72 ms** |
| czas procesora przy statystykach, 56 MB, wszystkie rdzenie razem | 82 ms | 132 ms | **23 ms** |
| pamięć przy statystykach, 56 MB | 27 MB | 26 MB | **3 MB** |
| pamięć przy filtrze po liczbie, 560 MB | 70 MB | 42 MB | **3 MB** |

Długie pętle program po `sowa build` sam dzieli między rdzenie ([jak to działa](docs/kompilacja.md#pętle-na-wielu-rdzeniach)). Pomiar był na komputerze z 28 rdzeniami. Na tym samym komputerze z 8 wątkami Markdown 1,9 MB trwa 6,9 ms, 30 MB 51 ms, a filtr i statystyki na 56 MB 24 i 25 ms. Z 4 wątkami jest to 8,6, 79, 36 i 30 ms, więc Blood dorównuje albo wygrywa. W CSV z cudzysłowami Blood wygrywa już przy 8 wątkach: filtr na 532 MB trwa wtedy w Sowie 593 ms, a statystyki 334 ms. `--native` buduje najszybciej, ale pętli nie dzieli, więc na długich tekstach i listach program jest dużo wolniejszy.

Pełne porównania mówią też, co kopie robią inaczej niż oryginały, skąd biorą się różnice i jak powtórzyć pomiar:

- [bmd](examples/bmd/docs/porownanie.md): Markdown na HTML. Wynik identyczny bajt w bajt. Na plikach ok. 2 MB czasy są podobne: po angielsku o 7% szybsza jest Sowa, a po polsku o 13% Blood. Na 30 MB Sowa jest szybsza 2,2 raza. Wobec `--native` Blood jest szybszy 5–7 razy.
- [bcsv](examples/bcsv/docs/porownanie.md): pliki CSV. Oba programy czytają plik kawałkami i od razu wypisują wynik, więc plik i wynik mogą być większe niż pamięć. Na małych plikach, przy nazwach kolumn i przy liczbie wierszy na 560 MB czasy są podobne. Bez cudzysłowów na 560 MB Sowa wygrywa całą resztę, a na 56 MB filtry i wybór kolumn. Gdy w pliku są cudzysłowy, Sowa wygrywa filtry, a na 532 MB także wybór kolumn i statystyki. Liczbę wierszy Blood podaje wtedy 1,5–2 razy szybciej.
- [todobackend](examples/todobackend/docs/porownanie.md): serwer z SQLite, REST API i HTMX. Blood lepiej opisuje błędy w JSON-ie, jego baza zajmuje mniej miejsca i jest szybszy, gdy zadań jest ponad 180 tys., a od `--native` już przy 1000.
- [doom](https://github.com/sowalang/doom/blob/main/docs/porownanie.md): chodzenie po mapie z Dooma w oknie. Klatki identyczne co do punktu. Po `sowa build` gra rysuje je o 6% szybciej niż Blood, startuje o 10% szybciej i zajmuje tyle samo pamięci. Po `--native` rysuje 1,7 raza wolniej niż Blood. Przy 60 klatkach na sekundę obie wersje mają duży zapas.
- [kompilacja.md](docs/kompilacja.md#pętla-zmiana--test): sześć małych programów i czas od zmiany do wyniku testu, także na tle Rusta.

Pomiary są z 30 grudnia 2026 (gra i pliki z 31 grudnia), z Apple M3 Ultra i Blooda 0.0.26. Tylko czas testów jest z 27 grudnia i Blooda 0.0.23.

## Czego nie ma w innych językach

Porównanie objęło popularne języki i kilkadziesiąt projektów języków dla AI ([porównanie](docs/porownanie.md)). W Sowie zatwierdzanie jest egzekwowane, czego nie ma w żadnym z przejrzanych projektów:

1. **Specyfikacja to granica, a nie widok.** Człowiek zatwierdza `src/` przez CODEOWNERS, `impl/` jest w PR zwinięty, a kompilator nie pozwala kodowi wyjść poza specyfikację. W OCamlu (`.mli`) i Adzie (`.ads`) podział plików służy kompilacji, a w Sowie odpowiedzialności. Kod wybranego modułu możesz też czytać: wystarczy dopisać go do CODEOWNERS. [Specyfikacja i kod](docs/specyfikacja.md)
2. **Zatwierdzasz raz, działającą całość.** Nie czytasz pomysłu, który za godzinę się zmieni. Agent buduje, aż testy przejdą, a ty zatwierdzasz wersję końcową. Po zatwierdzeniu `sowa check --ci` pilnuje, że specyfikacja już się nie zmieni, a poprawki w `impl/` nie wymagają ponownej zgody. [Zatwierdzanie](docs/zatwierdzanie.md)
3. **Lista decyzji zamiast diffu.** Nowe uprawnienie, luźniejszy warunek w typie, usunięty test: `sowa review` wyciąga je z całej zmiany i ustawia na górze. Czy warunek jest luźniejszy, rozstrzyga solver i pokazuje kontrprzykład („dopuszcza 101”). Zwykły diff pokazuje to tak samo jak zmianę nazwy zmiennej.
4. **Uprawnienia jako zwykłe parametry.** `mail: Mailer` w sygnaturze znaczy „ten jeden serwer z `sowa.toml`”, a funkcja bez takich parametrów jest czysta. Nie trzeba osobnej konfiguracji architektury: z sygnatur w `src/` widać, który moduł może wysyłać, a który tylko liczy. Pole `only` przy zasobie mówi, [w których modułach wolno go używać](docs/zatwierdzanie.md#gdzie-wolno-używać-zasobu-only). Deno ma listę dozwolonych hostów, ale dla całego programu i dopiero w runtime. Języki z object capabilities (E, Pony, Austral) znają ten pomysł. Sowa łączy go z zatwierdzaniem: nowe uprawnienie zawsze jest na górze listy.
5. **Testy, których agent nie osłabi.** `example`, `property`, `proof` i warunki wyniku (`-> Money(α <= total)`) w `src/` są częścią specyfikacji, więc agent nie poprawi testu, żeby przeszedł. `proof` kompilator udowadnia dla wszystkich danych, a `property` i warunki wyniku sprawdza na losowych, generowanych z typów. Testy mutacyjne (`--mutate`) pokazują, ile drobnych zmian w kodzie testy wykrywają, a których nie. `sowa ask` zamienia te niewykryte na [pytania do człowieka](docs/zatwierdzanie.md#sowa-ask-pytania-o-luki) z gotowym `example`.
6. **Opisy, które nie zestarzeją się po cichu.** Doctesty (Rust, Elixir) sprawdzają kod w dokumentacji, ale nie tekst. Gdy zmieni się sygnatura, `docs.lock` wskaże akapity, które trzeba przejrzeć. Odnośniki z kodu do `.md` i `{Symbol}` w `.md` sprawdza kompilator.
7. **Proces, którego nie da się obejść po cichu.** `sowa check` sprawdza też sam proces: czy CODEOWNERS obejmuje `src/`, `docs/`, `sowa.toml` i `docs.lock`. Bez tego wszystkie powyższe zabezpieczenia byłyby tylko umową.

## A jeśli chcesz czytać kod

Kod w Sowie ma być zrozumiały dla kogoś, kto zna tylko `if`, `return` i wywołania funkcji. Bez makr, bez magii, jeden sposób na jedną rzecz:

```
type Percent = Int(α >= 0 && α <= 100)

fn checkout(user: User, input: Int, bank: Http, db: Db) -> Receipt | CheckoutError
  pct = input as Percent or return InvalidDiscount
  amount = apply_discount(cart_total(user.cart), pct) as Price or return EmptyCart
  return try pay(user, amount, bank, db)
```

Z samej sygnatury widać, że funkcja łączy się z bankiem, zapisuje do bazy i może zwrócić `CheckoutError`, a `Percent` nigdy nie będzie spoza zakresu 0–100.

## W przeglądarce (WebAssembly)

`sowa build --target wasm` buduje program, który w całości działa na stronie, bez obliczeń na serwerze i bez instalowania czegokolwiek u odwiedzającego. Rust musi mieć bibliotekę dla WebAssembly, co ustawia się raz:

```sh
rustup target add wasm32-wasip1
```

Rust z Homebrew jej nie ma. Wtedy zainstaluj Rusta z [rustup.rs](https://rustup.rs) i podaj jego kompilator: `SOWA_RUSTC=~/.cargo/bin/rustc sowa build …`.

```sh
sowa build --target wasm examples/hello
```

W `examples/hello/.sowa/` powstają dwa pliki: program `app.wasm` i `sowa.js`, który go uruchamia. Skopiuj je do katalogu ze stroną, np. `strona/impl/public/`, i dodaj tam `index.html`:

```html
<!doctype html>
<meta charset="utf-8">
<input id="name" value="Marta">
<button id="go">Powitaj</button>
<pre id="result"></pre>

<script type="module">
  import { load, run } from "./sowa.js";

  const app = await load("./app.wasm");
  document.getElementById("go").onclick = async () => {
    const input = document.getElementById("name").value + "\n";
    const { output, errors } = await run(app, { input });
    document.getElementById("result").textContent = output + errors;
  };
</script>
```

#### Serwer strony w Sowie

Przeglądarka nie wczyta programu z pliku otwartego z dysku (`file://`), więc potrzebny jest serwer plików. Może to być dowolny, także w Sowie:

```toml
# strona/sowa.toml
[project]
name = "strona"

[resources]
web = { type = "Server", listen = "127.0.0.1:7777", static = "impl/public" }
```

```
// strona/src/main.sowa
type Request
  path: String

type Response = NotFound(body: String)

fn main(web: Server)
```

```
// strona/impl/main.impl.sowa
fn main(web: Server)
  web.serve(req => NotFound(body: "Nie ma strony " + req.path))
```

Po `sowa run strona` strona jest pod adresem http://localhost:7777.

`input` to wejście terminala, a `output` to, co program wypisał. Program widzi tylko to, co dostał od `run`: nie ma dostępu do strony, ciasteczek ani sieci. Gotowy przykład z serwerem to [podgląd Markdowna na żywo](examples/bmd_web/), a te same dwa pliki działają też w Node i w Bunie.

### Gra w oknie i na stronie

Ten sam program z `Window` działa jako okno na komputerze (`sowa run`) i na stronie. Gotowa strona `index.html` powstaje obok programu, więc wystarczy skopiować trzy pliki do katalogu serwera. Tu jest to `strona` [z góry](#serwer-strony-w-sowie), ale może być dowolny serwer plików:

```sh
sowa build --target wasm examples/tetris
mkdir -p strona/impl/public
cp examples/tetris/.sowa/{index.html,sowa.js,app.wasm} strona/impl/public/
sowa run strona
```

Gra jest pod adresem http://localhost:7777. Na własnej stronie `run` dostaje miejsce na obraz, zgodę na dźwięk i miejsce na pliki:

```js
await run(app, { canvas: document.querySelector("canvas"), sound: true, files: localStorage });
```

Działa to w Chrome i Edge od wersji 137, w Firefoksie od 153 i w Safari od 27. Dźwięk zaczyna się po pierwszym klawiszu albo kliknięciu, bo wcześniej przeglądarka na niego nie pozwala.

### Co działa

- **Działają `Terminal`, `Clock`, `Random`, `Files`, `Window`, `Speaker` i `Threads`.** `Db`, `Server`, `Http`, `Tcp`, `Mailer` i `ExecutableFiles` to błąd przy budowaniu. Pliki z katalogu na dysku (`dir`) są na stronie w jej pamięci (`localStorage`), osobno w każdej przeglądarce.
- **Szybkość:** konwersja 10 MB Markdowna trwa ok. 2 razy dłużej niż w zwykłym programie na jednym wątku. `app.wasm` ma 0,2–0,7 MB, a po spakowaniu gzipem ok. jednej trzeciej tego.
- Pozostałe opcje i ograniczenia opisuje [compiler/README.md](compiler/README.md#webassembly).

## Zobacz

- [examples/hello/](examples/hello/): najprostszy program: pyta o imię i wypisuje powitanie.
- [examples/shop/](examples/shop/): sklep w terminalu podzielony na katalogi. Funkcję z innego katalogu woła się z jego nazwą: `sales.total(x)`.
- [examples/amount/](examples/amount/): program, który wypisuje kwotę słownie w wybranej walucie przez bibliotekę z gita, [slownie](https://github.com/sowalang/slownie).
- [examples/transfer/](examples/transfer/): program, który sprawdza numer rachunku biblioteką z gita, [iban](https://github.com/sowalang/iban). Dodaje ją jedno polecenie: `sowa add https://github.com/sowalang/iban`.
- [examples/tasks/](examples/tasks/): lista zadań w bazie PostgreSQL przez bibliotekę z gita, [postgres](https://github.com/sowalang/postgres), napisaną w całości w Sowie. [Pomiary](https://github.com/sowalang/postgres/blob/main/docs/porownanie.md) porównują ją z dziesięcioma znanymi sterownikami.
- [examples/pack/](examples/pack/): program, który pakuje tekst przez bibliotekę z kodem w Ruście, [examples/gzip/](examples/gzip/). W kodzie widać to po przedrostku: `rust.gzip.pack(data)`, a kompilator [ostrzega](docs/biblioteki.md#kod-w-ruście), że takiego kodu nie sprawdza.
- [examples/tetris/](examples/tetris/): Tetris w oknie: kolory, punkty i podgląd następnego klocka. Działa na macOS i w przeglądarce.
- [sowalang/doom](https://github.com/sowalang/doom): chodzenie po mapie z Dooma w oknie, z teksturami, drzwiami i kluczem. Rysuje te same klatki co silnik w Bloodzie i służy do [porównania z nim](#sowa-i-blood).
- [examples/primes/](examples/primes/): liczenie liczb pierwszych w kilku wątkach naraz.
- [examples/invoices/](examples/invoices/): cały mały projekt do wystawiania faktur. Najszybciej pokazuje, o co chodzi.
- [examples/weather/](examples/weather/): pogoda w terminalu. Pobiera prognozę z otwartego serwera Open-Meteo, a testy działają bez sieci.
- [examples/weather-from-files/](examples/weather-from-files/): mały program z wiersza poleceń: argumenty, plik czytany wiersz po wierszu, słownik i `Float`.
- [examples/fakturownia_web/](examples/fakturownia_web/): aplikacja webowa napisana tak, jakby pisał ją agent: wystawienie, zapis w bazie, wysyłka do KSeF. W [PR.md](examples/fakturownia_web/PR.md) jest wynik `sowa review`, z którego człowiek ją zatwierdza.
- [examples/ttfx_decrypt/](examples/ttfx_decrypt/): efekt `decrypt` z [ttfx](https://github.com/omacom/ttfx) przepisany na Sowę. Wyjście jest identyczne z ttfx bajt w bajt, a przykład służy do pomiaru szybkości (niżej). [examples/ttfx_decrypt_fast/](examples/ttfx_decrypt_fast/) to ten sam efekt z inną pętlą animacji: w każdej klatce przelicza tylko zmienione wiersze. W Ruście jest ok. 1,3–1,6 raza szybszy od ttfx.
- [examples/bmd/](examples/bmd/): konwerter Markdowna na HTML, kopia programu `bmd` z języka [Blood](https://github.com/anomalyco/blood). Wyjście jest identyczne bajt w bajt. Służy do [porównania z Bloodem](#sowa-i-blood), a [examples/bmd_web/](examples/bmd_web/) uruchamia go [w przeglądarce](#w-przeglądarce-webassembly) i podaje stronę serwerem w Sowie.
- [examples/bcsv/](examples/bcsv/): program do plików CSV: liczenie, wybór kolumn, filtr i statystyki. Kopia pięciu poleceń `bcsv` z Blooda, z tym samym wynikiem i tymi samymi komunikatami błędów. Duże pliki zwykle przerabia szybciej niż oryginał, a najwięcej traci przy liczeniu wierszy w pliku z cudzysłowami; [porownanie.md](examples/bcsv/docs/porownanie.md) mówi, ile i dlaczego.
- [examples/todobackend/](examples/todobackend/): serwer zadań z bazą SQLite: REST API, strona i HTMX, kopia programu `todobackend` z Blooda. Pokazuje JSON w obie strony, pliki strony i [porównanie szybkości serwera](#sowa-i-blood).
- [examples/server/](examples/server/): strona, na której widać, jak działa serwer HTTP: wolne żądania nie blokują szybkich, a pięć kliknięć naraz daje jedną wysyłkę.
- [sowalang/tasman](https://github.com/sowalang/tasman): gra logiczna z 1995 roku przepisana z Turbo Pascala. Działa w oknie i gra dźwiękiem głośnika PC, a testy porównują jej ekrany co do punktu z klatkami oryginału. Działa na macOS i w przeglądarce.
- [docs/specyfikacja.md](docs/specyfikacja.md): specyfikacja i kod osobno, izolacja, uprawnienia, co blokuje które zagrożenie.
- [docs/zatwierdzanie.md](docs/zatwierdzanie.md): zatwierdzenie na końcu, `sowa review`, `docs.lock`, CODEOWNERS i kiedy to nie wystarcza.
- [docs/zalozenia.md](docs/zalozenia.md): zasady i ustalona składnia.
- [docs/dowodzenie-i-testowanie.md](docs/dowodzenie-i-testowanie.md): `example`, `property` i `proof`: jak działają, czego nie zauważą i co wybrać.
- [docs/gramatyka.md](docs/gramatyka.md): gramatyka na jedną stronę: wcięcia, deklaracje, instrukcje i pierwszeństwo operatorów.
- [docs/biblioteki.md](docs/biblioteki.md): wszystko o bibliotekach. Jak pobrać bibliotekę z gita, jak zrobić i wydać własną, skąd pewność, że nikt jej nie podmienił, i co jest w planie.
- [docs/przemyslenia.md](docs/przemyslenia.md): skąd te decyzje, odrzucone warianty, otwarte pytania, podobne projekty.
- [docs/porownanie.md](docs/porownanie.md): tabele porównawcze z popularnymi językami i z językami ery AI.
- [docs/kompilacja.md](docs/kompilacja.md): kompilacja przez Rusta, własny kompilator (`--native`) i przestarzały (Deprecated) JS dla Buna, ich czasy, Cranelift i inne możliwe cele.
- [compiler-sowa/](compiler-sowa/docs/kompilator.md): kompilator Sowy napisany w Sowie. Buduje sam siebie, a programy daje te same co do bajtu co kompilator w Ruście. Na razie tylko `check` i `build`, na macOS na Apple Silicon.
- [docs/optymalizacja-programow.md](docs/optymalizacja-programow.md): jak od razu pisać szybkie programy i jak je mierzyć.
- [docs/ocena.md](docs/ocena.md): szczera ocena, mocne i słabe strony, następny krok.
- [examples/](examples/): krótkie przykłady składni.
- [editors/vscode/](editors/vscode/): kolorowanie składni w VS Code.

## Szybkość

Program w Sowie kompiluje się do Rusta. Backend JavaScript dla Buna (`--bun`) jest przestarzały (Deprecated) i nie dostaje nowych funkcji. Backend Rust zna typy w kompilacji. Wartość czytaną ostatni raz przenosi zamiast ją klonować, więc `map` i `with` zmieniają listę i rekord w miejscu, jak w Koka, Lean i Roc.

[examples/ttfx_decrypt](examples/ttfx_decrypt/) robi dokładnie tę samą pracę co ttfx, czyli Rust pisany ręcznie. Wejście to 60 wierszy tekstu, a wynik 1664 klatki, razem 44 MB wyjścia (macOS, Apple Silicon, mediana z 5 uruchomień):

| Program | Czas | RAM |
|---|---|---|
| ttfx (Rust pisany ręcznie) | 59 ms | 28 MB |
| Sowa → Rust | 53 ms | 14 MB |
| Sowa → Bun (Deprecated) | 2,48 s | 406 MB |

Na wejściu 4 razy większym Sowa → Rust jest ok. 12% wolniejsza od ttfx. Szczegóły, zgodność bajt w bajt i sposób powtórzenia pomiaru są w [porownanie.md](examples/ttfx_decrypt/docs/porownanie.md).

[examples/ttfx_decrypt_fast](examples/ttfx_decrypt_fast/) daje to samo wyjście, ale w każdej klatce przelicza tylko wiersze w trakcie sceny, a tekst składa tylko ze zmienionych wierszy. W Ruście liczy 60 wierszy w 41 ms zamiast 55 ms (ttfx), a 180 wierszy w 130 ms zamiast 213 ms, czyli ok. 1,3–1,6 raza szybciej. W Bunie jest wolniejszy od pierwszej wersji. Szczegóły są w [porownanie.md](examples/ttfx_decrypt_fast/docs/porownanie.md).

Porównanie z Bloodem jest [wyżej](#sowa-i-blood).

## Status

[compiler/](compiler/) to kompilator. W pracy `sowa test` i `sowa run` działają od razu, bez rustc: wynik testów jest po ok. 0,01 s od zmiany, a z `--watch` pojawia się sam po zapisie pliku. `sowa build` kompiluje program przez Rusta. Z `--native` (nowość, na razie tylko macOS na Apple Silicon) `sowa build` i `sowa run` używają własnego kompilatora Sowy: gotowy program powstaje w kilka–kilkadziesiąt milisekund, bez rustc ([pomiary](docs/kompilacja.md#własny-kompilator---native)). `sowa build --target wasm` daje program dla [przeglądarki](#w-przeglądarce-webassembly). `sowa check`, `sowa test` i `sowa run` działają na [examples/fakturownia_web](examples/fakturownia_web/), [examples/invoices](examples/invoices/), [examples/weather](examples/weather/), [examples/weather-from-files](examples/weather-from-files/), [examples/ttfx_decrypt](examples/ttfx_decrypt/), [examples/ttfx_decrypt_fast](examples/ttfx_decrypt_fast/), [examples/bmd](examples/bmd/), [examples/bcsv](examples/bcsv/), [examples/todobackend](examples/todobackend/), [examples/tetris](examples/tetris/), [tasman](https://github.com/sowalang/tasman) i [doom](https://github.com/sowalang/doom). Działają też `sowa review --base main` z małym solverem, który podaje kontrprzykłady, `docs.lock` i `sowa check --ci` z zatwierdzeniem z GitHuba albo podpisanym commitem (`sowa review --approve`) ([przykład wyniku](examples/fakturownia_web/PR.md)). CI tego repozytorium uruchamia je na każdym PR. `sowa review` pokazuje też, które warunki wyniku kompilator udowodnił, a z `--mutate` wynik testów mutacyjnych. Uwagi i krytyka mile widziane.

## Licencja

[MIT](LICENSE). Przykłady przepisane z cudzych programów mają obok własny plik `LICENSE` z licencją oryginału.
