# bmd_web

Podgląd Markdowna na żywo. Tekst przelicza w karcie przeglądarki program [bmd](../bmd/) skompilowany do WebAssembly, a stronę podaje serwer w Sowie. Wpisany tekst nie opuszcza przeglądarki.

Potrzebny jest Rust z [rustup.rs](https://rustup.rs) i raz polecenie `rustup target add wasm32-wasip1`. Z katalogu głównego repozytorium:

```sh
sowa build --target wasm examples/bmd
cp examples/bmd/.sowa/app.wasm examples/bmd/.sowa/sowa.js examples/bmd_web/impl/public/
sowa run examples/bmd_web
```

Strona jest pod adresem http://localhost:7777. Serwer zatrzymuje Ctrl+C.

```
bmd_web/
  sowa.toml            adres serwera i katalog z plikami strony
  src/main.sowa        main(web: Server)
  impl/main.impl.sowa  odpowiedź, gdy pliku nie ma
  impl/public/
    index.html         strona
    app.wasm, sowa.js  skopiowane po zbudowaniu bmd, poza repozytorium
```

`sowa build examples/bmd_web` wkłada pliki strony do programu, więc działa on potem bez tego katalogu.
