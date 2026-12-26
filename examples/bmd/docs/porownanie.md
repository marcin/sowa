# Porównanie z Bloodem

[Blood](https://github.com/anomalyco/blood) to nowy język kompilowany do kodu maszynowego, z naciskiem na szybkie budowanie. `bmd` to jeden z programów w jego repozytorium. Porównanie dotyczy wersji Blood 0.0.23, commit `8e8035d`.

W skrócie:

- **W pracy Sowa jest szybsza.** Od zmiany w kodzie do wyniku testów mija 0,03 s, a w Bloodzie 0,72 s.
- **Budowanie gotowego programu jest w Sowie wolniejsze**: 6,0 s, a w Bloodzie 0,6 s po zmianie i 1,7 s od zera.
- **Gotowy program w Sowie jest wolniejszy**: na pliku 1,9 MB ok. 40 razy. Na zwykłym README różnica to ok. 2 ms.

## Co porównano

Oryginalny `bmd` umie więcej niż kopia w Sowie, np. koloruje wyjście w terminalu. Porównanie czasów budowania z całym `bmd` byłoby więc na korzyść Sowy. Dlatego w Bloodzie powstał mały program o tym samym zakresie: czyta standardowe wejście, woła `md.to_html` z oryginalnego pakietu `pkg/md` i wypisuje wynik. Pakiety są bez własnych testów.

Testy są wspólne. To 281 wejść z testów `pkg/md` z wynikiem wypisanym przez `bmd --html`, zapisanych w obu językach. W Sowie dochodzą do nich 83 przykłady z `src/`, więc `sowa test` uruchamia 364 testy, a `blood test` 281.

## Zgodność bajt w bajt

Wyjście `sowa build` porównano z `bmd --html`:

| Wejście | Różnice |
|---|---|
| 302 pliki `.md` z repozytoriów Blooda i Sowy, razem 2 MB | 0 |
| jeden plik 1,9 MB sklejony z plików `.md` | 0 |
| 10 000 losowych dokumentów z kawałków składni Markdowna | 0 |
| 18 wejść z tysiącami powtórzeń jednego znaku albo zapisu | 0 |

`sowa run` sprawdzono na 400 losowych dokumentach, też bez różnic. Wcześniejsze wersje kopii przeszły jeszcze 40 000 losowych dokumentów.

## Sprawdzanie, testy i budowanie

Mediana czasu całego polecenia na Apple M3 Ultra, 2026-12-26. „Po zmianie” znaczy: zmieniona jedna funkcja czytająca tekst akapitu (7 prób, a przy rustc 5). „Od zera” znaczy: usunięty cache Blooda i katalog `.sowa` (3 próby). Blood działał bez demona w tle.

| | Sowa, po zmianie | Blood, po zmianie | Sowa, od zera | Blood, od zera |
|---|---|---|---|---|
| sprawdzenie: `sowa check`, `blood check` | **0,015 s** | 0,050 s | **0,015 s** | 0,94 s |
| testy: `sowa test`, `blood test` | **0,026 s** | 0,72 s | **0,028 s** | 1,94 s |
| szybki program: `sowa run`, `blood build --dev` | **0,018 s** | 0,31 s | **0,018 s** | 1,32 s |
| gotowy program: `sowa build`, `blood build --release` | 6,0 s | **0,58 s** | 6,1 s | **1,70 s** |
| testy po rustc: `sowa test --release` | 6,5 s | – | 8,4 s | – |

`sowa run` nie tworzy pliku: to czas od polecenia do gotowego HTML-a z README tego repozytorium.

## Szybkość programu

Czas całego procesu i największe zużycie pamięci. Mediana z 21 uruchomień dla małego pliku i z 9 dla dużego.

| Program | README, 10 KB | pamięć | duży plik, 1,9 MB | pamięć | rozmiar programu |
|---|---|---|---|---|---|
| `bmd --html` (oryginał z wydania) | 3,8 ms | 2,5 MB | 11 ms | 3,5 MB | 1,1 MB |
| Blood, mały program, `--release` | **3,4 ms** | 2,2 MB | **10 ms** | 12 MB | 0,7 MB |
| Blood, mały program, `--dev` | 3,9 ms | 3,9 MB | 31 ms | 14 MB | 5,6 MB |
| Sowa, `sowa build` | 5,5 ms | 2,8 MB | 382 ms | 23 MB | 1,5 MB |
| Sowa, `sowa run` | 18 ms | 9,8 MB | 864 ms | 41 MB | – |

## Skąd wynik

`sowa test` i `sowa run` nie tworzą kodu maszynowego. Kompilator zamienia program na funkcje w pamięci i od razu je uruchamia, więc nie ma na co czekać. Ceną jest wolniejsze działanie: na dużym pliku ok. 2 razy wolniej niż po `sowa build`.

`sowa build` oddaje cały program rustc, który za każdym razem kompiluje go od nowa. Blood ma własny kompilator i pamięta wyniki poprzedniego budowania, więc po zmianie robi tylko część pracy.

Gotowy program w Bloodzie jest szybszy głównie z trzech powodów:

- czyta bajty i szuka znaków specjalnych w blokach po 16–64 bajty naraz (SIMD). Kopia w Sowie zamienia linię na listę znaków i ogląda je po kolei, bo tak kod czyta się najłatwiej,
- przechowuje pozycje w tekście, a Sowa tworzy nowe napisy,
- Sowa sprawdza warunki z typów także w gotowym programie.

## Co ta kopia poprawiła w Sowie

- **`lista = lista + nowe` w pętli** dopisuje w miejscu. Wcześniej kopiowała całą listę i duży plik trwał kilkanaście sekund.
- **`lista[i]`** nie sprawdza za każdym razem typu całej listy. Razem z innymi poprawkami typów czas dużego pliku spadł z 1,86 do 0,38 s.
- **Długi `match` z napisu na napis** staje się tablicą. Tu jest to 2125 nazw znaków takich jak `&copy;`. `sowa build` skrócił się z 12,7 do 6,0 s, a program zmalał z 3,2 do 1,5 MB.
- **Pięć różnic** między `sowa test` a programem po rustc zniknęło i ma testy.

Następny krok to budowanie: runtime i niezmienione pliki można kompilować osobno, tak jak w `sowa test --release` runtime jest osobną biblioteką.

## Słaby punkt

Oryginał liczy w czasie proporcjonalnym do długości wejścia. Kopia przy bardzo głębokim zagnieżdżeniu zwalnia z kwadratem. 10 000 list jedna w drugiej to 23 s, 10 000 par `[` i `]` 12 s, a 10 000 cytatów 5 s. W zwykłych dokumentach tego nie widać, ale program, który przyjmuje tekst od obcych osób, powinien ograniczyć długość wejścia.

## Jak powtórzyć

Zgodność, z oryginalnym `bmd` w `$BMD`:

```sh
compiler/target/release/sowa build examples/bmd
for f in $(git ls-files '*.md'); do
  examples/bmd/.sowa/app_rs < $f | cmp - <($BMD --html < $f) || echo "różnica: $f"
done
```

Mały program w Bloodzie:

```
pub fn main() -> u8 {
    provide { std.sys.SystemStdio } {
        try { run()?; 0u8 } catch { _ => 1u8 }
    }
}

priv fn run() needs { std.sys.Stdio } fails { std.sys.IoError, std.Malformed } {
    let raw = std.bytes.Bytes.with_capacity(65_536)
    loop {
        let n = std.sys.Stdio.read_in(mut raw)?
        if n == 0 { break }
    }
    let html = std.bytes.of_str(md.to_html(raw.to_str()?))
    std.sys.Stdio.write_out(html.view_of())?
}
```
