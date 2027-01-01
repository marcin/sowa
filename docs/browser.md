# Sowa w przeglądarce (WebAssembly)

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

Błędy programu, np. dzielenie przez zero, są po angielsku, a z `env: { SOWA_LANG: "pl" }` w `run` po polsku. Gotowa strona `index.html` wybiera polski, gdy jest to język przeglądarki.

Działa to w Chrome i Edge od wersji 137, w Firefoksie od 153 i w Safari od 27. Dźwięk zaczyna się po pierwszym klawiszu albo kliknięciu, bo wcześniej przeglądarka na niego nie pozwala.

## Co działa

- **Działają `Terminal`, `Clock`, `Random`, `Files`, `Window`, `Speaker` i `Threads`.** `Db`, `Server`, `Http`, `Tcp`, `Mailer` i `ExecutableFiles` to błąd przy budowaniu. Pliki z katalogu na dysku (`dir`) są na stronie w jej pamięci (`localStorage`), osobno w każdej przeglądarce.
- **Szybkość:** konwersja 10 MB Markdowna trwa ok. 2 razy dłużej niż w zwykłym programie na jednym wątku. `app.wasm` ma 0,2–0,7 MB, a po spakowaniu gzipem ok. jednej trzeciej tego.
- Pozostałe opcje i ograniczenia opisuje [compiler/README.md](../compiler/README.md#webassembly).
