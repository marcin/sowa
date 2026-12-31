# Przykładowa biblioteka z kodem w Ruście: gzip

Pakuje i rozpakowuje dane w formacie gzip. Robi to pakiet [flate2](https://crates.io/crates/flate2), a biblioteka tylko go wywołuje. Używa jej program [pakuj](../pakuj/). Jak działają takie biblioteki i dlaczego są niebezpieczne, opisuje [docs/biblioteki.md](../../docs/biblioteki.md#kod-w-ruście).

- [src/gzip.sowa](src/gzip.sowa): specyfikacja, taka sama jak w każdej bibliotece.
- [rust/src/lib.rs](rust/src/lib.rs): kod. Każda funkcja ze specyfikacji to `pub fn` o tej samej nazwie.
- [rust/Cargo.toml](rust/Cargo.toml) i [rust/Cargo.lock](rust/Cargo.lock): użyte pakiety, ich wersje i sumy kontrolne.

Sprawdzenie. `sowa test` kompiluje kod w Ruście, więc za pierwszym razem pobiera pakiety z crates.io:

```sh
compiler/target/release/sowa check examples/gzip
compiler/target/release/sowa test examples/gzip
```
