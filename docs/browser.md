# Sowa w przeglądarce

Są dwie drogi:

| | `sowa build --target wasm` | `sowa build --target js` |
|---|---|---|
| **Do czego** | cały program na stronie, np. gra, albo jego funkcje | [same funkcje](#same-funkcje-jako-javascript), np. sprawdzanie formularza |
| **Co powstaje** | `app.wasm` (0,2–1 MB) i `sowa.js` | `app.js`, zwykły moduł JavaScriptu (od 34 kB, a po spakowaniu gzipem od 10 kB) |
| **Co zna** | cały język | język bez `Float`, `Map` i `Bytes` |
| **Czego potrzebuje** | Rusta z biblioteką dla WebAssembly | niczego |

## Cały program (WebAssembly)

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

## Wołanie funkcji z JavaScriptu

Strona może też zawołać pojedynczą funkcję z `src/`, bez uruchamiania całego programu. Dzięki temu formularz na stronie i serwer liczą według tych samych, zatwierdzonych reguł. Tu rabat z [examples/shop](../examples/shop/), po `sowa build --target wasm examples/shop`:

```html
<!doctype html>
<meta charset="utf-8">
<input id="quantity" type="number" value="12"> sztuk
<p id="result"></p>

<script type="module">
  import { load } from "./sowa.js";

  const app = await load("./app.wasm");
  const quantity = document.getElementById("quantity");
  const show = () => {
    let text;
    try {
      text = `Rabat: ${app.sales.discount.percent(quantity.valueAsNumber)}%`;
    } catch (e) {
      if (e.param !== "quantity") throw e;
      text = "Podaj liczbę sztuk od 1 do 1000";
    }
    document.getElementById("result").textContent = text;
  };
  quantity.oninput = show;
  show();
</script>
```

Dla 12 sztuk strona pokazuje `Rabat: 5%`. Dla 0 sztuk `percent` rzuca wyjątek, bo `Quantity` to liczba od 1 do 1000: warunki z typów działają też tutaj. Strona pokazuje wtedy `Podaj liczbę sztuk od 1 do 1000`.

- **Które funkcje:** wszystkie z `src/`, które nie mają uprawnień. Ich listę wypisuje `sowa build`. Funkcja `percent` z `src/sales/discount.sowa` to `app.sales.discount.percent`, a `sell` z pliku wprost w `src/` to `app.sell`. W bibliotece są to funkcje z `src/<nazwa>.sowa`, a `main` nie jest potrzebny.
- **Dane mają taki kształt jak w JSON-ie:** rekord to obiekt, lista to tablica, `Money` to liczba, data to tekst, `NoValue` to `null`, wariant bez danych to tekst `"Issued"`, a z danymi obiekt `{ $v: "Circle", r: 2 }`.
- **Błąd z typu wyniku to zwykły wynik,** np. `"Unknown"`. Wyjątek oznacza zły argument albo błąd programu.
- **Przy złym argumencie `e.param` to nazwa parametru,** np. `"quantity"`, więc formularz wie, przy którym polu pokazać własny tekst. `e.message` ma dokładny opis dla programisty. Błąd programu nie ma `e.param`.
- **Nie da się zawołać** funkcji z `Bytes`, ze słownikiem o kluczu innym niż `String` ani z parametrem `Html`.

## Same funkcje jako JavaScript

Gdy strona potrzebuje tylko kilku funkcji, wystarczy jeden mały plik bez WebAssembly:

```sh
sowa build --target js --only sales.discount.percent examples/shop
```

`examples/shop/.sowa/app.js` to zwykły moduł. Zamiast `load` jest `import`, a dalej wszystko działa tak samo jak [wyżej](#wołanie-funkcji-z-javascriptu): te same dane, warunki z typów i `e.param`.

```html
<script type="module">
  import { sales } from "./app.js";

  document.title = `Rabat: ${sales.discount.percent(12)}%`;
</script>
```

- **`--only` wybiera funkcje,** kilka po przecinku. W pliku jest tylko to, czego one używają. Bez `--only` są w nim wszystkie funkcje dla JavaScriptu.
- **Wynik jest taki sam jak w programie,** także dla kwot i dużych liczb. Funkcja, której moduł nie umie policzyć, to błąd przy budowaniu, a nie inny wynik na stronie.
- **Nie działają jeszcze** `Float`, `Map`, `Bytes` i funkcje, które ich używają, a oprócz nich `parse_date`, `parse_ints`, `bit_and`, `bit_or`, `bit_xor`, `shift_left`, `shift_right` i [biblioteki w Ruście](libraries.md#kod-w-ruście). Błąd podaje linię i nazwę, np. `--target js nie zna jeszcze Map`. Funkcje, które się bez nich obejdą, wybierz przez `--only`.
- **Błędy są po polsku,** gdy strona ma `<html lang="pl">`, a w Node i w Bunie z `SOWA_LANG=pl`.
- **Wzorce z `matches` liczy tu przeglądarka.** Wzorzec z powtórzeniem w powtórzeniu, np. `([a-z]+-?)+`, może jej zająć bardzo dużo czasu na długim tekście, który nie pasuje. W programie Sowy czas zawsze rośnie tylko z długością tekstu.

## Serwer strony w Sowie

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

`input` to wejście terminala, a `output` to, co program wypisał. Program widzi tylko to, co dostał od `run`: nie ma dostępu do strony, ciasteczek ani sieci. Gotowy przykład z serwerem to [podgląd Markdowna na żywo](../examples/bmd_web/), a te same dwa pliki działają też w Node i w Bunie.

## Gra w oknie i na stronie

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

Błędy programu, np. dzielenie przez zero, są po angielsku, a z `env: { SOWA_LANG: "pl" }` w `run` po polsku. Dla [wołanych funkcji](#wołanie-funkcji-z-javascriptu) podaje się to w `load`. Gotowa strona `index.html` wybiera polski, gdy jest to język przeglądarki.

Działa to w Chrome i Edge od wersji 137, w Firefoksie od 153 i w Safari od 27. Dźwięk zaczyna się po pierwszym klawiszu albo kliknięciu, bo wcześniej przeglądarka na niego nie pozwala.

## Co działa w WebAssembly

- **Działają `Terminal`, `Clock`, `Random`, `Files`, `Window`, `Speaker` i `Threads`.** `Db`, `Server`, `Http`, `Tcp` i `ExecutableFiles` to błąd przy budowaniu. Pliki z katalogu na dysku (`dir`) są na stronie w jej pamięci (`localStorage`), osobno w każdej przeglądarce.
- **Szybkość:** konwersja 10 MB Markdowna trwa ok. 2 razy dłużej niż w zwykłym programie na jednym wątku. `app.wasm` ma 0,2–1 MB, a po spakowaniu gzipem ok. jednej trzeciej tego.
- Pozostałe opcje i ograniczenia opisuje [compiler/README.md](../compiler/README.md#webassembly), także dla [modułu JavaScriptu](../compiler/README.md#moduł-javascriptu).
