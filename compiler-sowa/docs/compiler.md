# Kompilator Sowy w Sowie

To kompilator Sowy napisany w Sowie. Sprawdza projekt i buduje z niego gotowy program, bez Rusta i bez linkera.
Umie zbudować sam siebie. Na razie działa tylko na macOS na Apple Silicon.

```text
sh compiler-sowa/bootstrap.sh                          buduje kompilator, wynik: compiler-sowa/.sowa/app
compiler-sowa/.sowa/app check examples/hello           sprawdza projekt
compiler-sowa/.sowa/app build examples/hello           buduje program do examples/hello/.sowa/app
```

Komunikaty są po angielsku, a z `--lang pl` po polsku. Zmiennej `SOWA_LANG` ten kompilator nie czyta, bo program
w Sowie nie widzi zmiennych środowiskowych.

Katalog projektu podaje się względem bieżącego katalogu. Kompilator nie widzi niczego poza nim, więc ścieżki
bezwzględne i z `..` nie działają.

## Skąd wiadomo, że działa

Wzorcem jest kompilator w Ruście (`compiler/`). Oba mają dawać to samo: ten sam plik programu co do bajtu i te same
komunikaty. Pilnuje tego `compiler/tests/kompilator_w_sowie.rs`, a przy pracy `bootstrap.sh`:

1. Kompilator w Ruście buduje kompilator w Sowie. To etap 1.
2. Etap 1 buduje te same źródła. To etap 2.
3. Etap 2 buduje je jeszcze raz. To etap 3.

Wszystkie trzy pliki muszą być takie same.

Test buduje oboma kompilatorami wszystkie projekty z `examples/`. Duże gry mają własne repozytoria, więc przed zmianą
w generatorze kodu warto dodać je z dysku:

```sh
git clone https://github.com/sowalang/doom ../doom
git clone https://github.com/sowalang/tasman1 ../tasman1
SOWA_PROJEKTY=../../doom:../../tasman1 cargo test --release --manifest-path compiler/Cargo.toml --test kompilator_w_sowie
```

Każdy krok kompilacji da się wypisać i porównać osobno, np. `dump ir PROJEKT` w obu kompilatorach. Dzięki temu widać,
w którym miejscu zaczyna się różnica. Listę kroków ma `dump`. W Sowie `dump` zawsze podaje komunikaty po polsku, więc
kompilator w Ruście uruchom wtedy z `SOWA_LANG=pl`.

## Droga od plików do programu

| Katalog | Co robi | W Ruście |
| --- | --- | --- |
| `load` | czyta `sowa.toml`, źródła, biblioteki i `docs/` | `project.rs`, `library.rs`, `gitlib.rs`, `rustlib.rs`, `dirs.rs`, `short.rs`, `toml.rs` |
| `syntax` | tekst → drzewo (`tree.sowa`), miejsca wartości w `html"..."` | `lexer.rs`, `parser.rs`, `html.rs` |
| `names` | co znaczy nazwa: typy, funkcje, uprawnienia | `env.rs` |
| `checking` | błędy i uwagi: typy, uprawnienia, czekanie w transakcji, drogi bez `return`, opisy, testy | `check.rs`, `waits.rs`, `returns.rs`, `names.rs` |
| `docslock` | które opisy człowiek już przejrzał | `docslock.rs` |
| `facts` | małe pytania o drzewo i stałe, z których korzysta generator | `codegen_rs.rs`, `runtime.rs` |
| `moves` | który odczyt zmiennej jest ostatni, więc zabiera wartość zamiast ją kopiować | `moves.rs` |
| `late_saves` | które kolekcje zapytanie może zapisać po wysłaniu czegoś na zewnątrz albo po pauzie | `late.rs` |
| `lower` | drzewo → kod pośredni (`ir.sowa`) | `native/{lower,expr,call,flow,func,data,program}.rs` |
| `tidy` | krótszy kod pośredni | `native/{opt,inline,choose,reuse}.rs` |
| `machine` | kod pośredni → rozkazy procesora ARM64 | `native/arm.rs` |
| `image` | rozkazy i dane → podpisany plik programu macOS | `native/{image,sha}.rs`, `sha384.rs` |
| `builder` | łączy kroki od `lower` do `image` | `native/build.rs` |
| `irtext`, `dump` | kod pośredni jako tekst, do porównań | `dump.rs` |

Najtrudniejszą część opisuje [lower.md](lower.md).

## Do czego ma dostęp

Widać to w sygnaturze `main`:

- `files`: czyta projekt, tylko z bieżącego katalogu i niżej,
- `templates`: gotowy początek każdego programu, wbudowany w kompilator,
- `output`: zapisuje zbudowany program, też tylko w bieżącym katalogu i niżej,
- `terminal`: argumenty i komunikaty.

Nie ma `Http` ani `Db`, więc kompilator nie wyśle nigdzie kodu, który czyta.

## Czego jeszcze nie ma

- **Poleceń `test`, `run`, `review` i `ask`.** Ma je tylko kompilator w Ruście.
- **`build --target wasm`.** Program WebAssembly powstaje przez rustc, a ten kompilator rustc nie używa.
- **`build --target js`.** [Moduł JavaScriptu](../../docs/browser.md#same-funkcje-jako-javascript) dla strony tworzy na razie tylko kompilator w Ruście.
- **`build --target ios`.** [Aplikację na iPhone'a](../../docs/rationale-2027.md#sowa-na-iphonie-i-dotyk-2027-01-02) tworzy na razie tylko kompilator w Ruście.
- **Budowania programów z [biblioteką w Ruście](../../docs/libraries.md#kod-w-ruście).** `check` je sprawdza i ostrzega, a `build` odsyła do kompilatora w Ruście.
- **Dowodów (`proof`).** `check` wypisuje przy nich uwagę, że ich nie sprawdził.
- **Sprawdzania warunków w typach.** Błędy i uwagi o wartościach, które nie pasują do warunku (`Int(value <= 100)`), daje
  tylko `sowa check` z kompilatora w Ruście, bo robi to ten sam solver co dowody. Zbudowany program pilnuje warunków tak samo.
- **Własnego runtime.** Początek programu (`templates`) to biblioteka napisana w Ruście: pamięć, teksty, słowniki, serwer,
  baza. Buduje ją `bootstrap.sh`, więc do zbudowania kompilatora od zera Rust jest nadal potrzebny. Do używania
  gotowego już nie.
- **Linuksa i procesorów Intela.**
