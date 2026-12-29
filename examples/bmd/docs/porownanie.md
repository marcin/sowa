# Porównanie z Bloodem

[Blood](https://github.com/anomalyco/blood) to nowy język kompilowany do kodu maszynowego, z naciskiem na szybkie budowanie. `bmd` to jeden z programów w jego repozytorium. Porównanie dotyczy wersji Blood 0.0.23, commit `8e8035d`.

W skrócie:

- **W pracy Sowa jest szybsza.** Od zmiany w kodzie do wyniku testów mija 0,03 s, a w Bloodzie 0,76 s.
- **Gotowy program Sowa buduje szybciej**: 0,42 s po zmianie i 0,91 s od zera, a Blood 0,60 i 1,76 s.
- **Na małym pliku różnicy nie widać**: README tego repozytorium (10 KB) oba programy zamieniają w ok. 2 ms. **Program Sowy jest mniejszy: 516 KB, a w Bloodzie 682 KB.**
- **Na dużym pliku szybszy jest Blood, 2,5–4,5 raza**: plik 1,9 MB zamienia w 8 ms, a Sowa w 21 ms. Na pliku 2,1 MB z polskim tekstem jest to 8 i 37 ms.

## Co porównano

Oryginalny `bmd` umie więcej niż kopia w Sowie, np. koloruje wyjście w terminalu. Porównanie czasów budowania z całym `bmd` byłoby więc na korzyść Sowy. Dlatego w Bloodzie powstał mały program o tym samym zakresie: czyta standardowe wejście, woła `md.to_html` z oryginalnego pakietu `pkg/md` i wypisuje wynik. Pakiety są bez własnych testów.

Testy są wspólne. To 281 wejść z testów `pkg/md` z wynikiem wypisanym przez `bmd --html`, zapisanych w obu językach. W Sowie dochodzą do nich 83 przykłady z `src/`, więc `sowa test` uruchamia 364 testy, a `blood test` 281.

## Zgodność bajt w bajt

Wyjście `sowa build` porównano z `bmd --html`:

| Wejście | Różnice |
|---|---|
| 314 plików `.md` z repozytoriów Blooda i Sowy, razem 2 MB | 0 |
| jeden plik 1,9 MB sklejony z plików `.md` | 0 |
| 15 000 losowych dokumentów z kawałków składni Markdowna | 0 |
| 1500 losowych dokumentów z powtarzającymi się nagłówkami | 0 |
| 60 wejść z tysiącami powtórzeń jednego znaku albo zapisu | 0 |

`sowa run` daje to samo co program po `sowa build`.

## Sprawdzanie, testy i budowanie

Mediana czasu całego polecenia na Apple M3 Ultra, 2026-12-27. „Po zmianie” znaczy: zmieniona jedna funkcja czytająca tekst akapitu (9 prób). „Od zera” znaczy: usunięty cache Blooda i katalog `.sowa` (5 prób). Sowa i Blood działały na przemian, a Blood bez demona w tle.

| | Sowa, po zmianie | Blood, po zmianie | Sowa, od zera | Blood, od zera |
|---|---|---|---|---|
| sprawdzenie: `sowa check`, `blood check` | **0,02 s** | 0,06 s | **0,02 s** | 0,97 s |
| testy: `sowa test`, `blood test` | **0,03 s** | 0,76 s | **0,03 s** | 1,93 s |
| szybki program: `sowa run`, `blood build --dev` | **0,02 s** | 0,31 s | **0,02 s** | 1,34 s |
| gotowy program: `sowa build`, `blood build --release` | **0,42 s** | 0,60 s | **0,91 s** | 1,76 s |
| testy po rustc: `sowa test --release` | 0,61 s | – | 2,95 s | – |

`sowa run` nie tworzy pliku: to czas od polecenia do gotowego HTML-a z README tego repozytorium. Jeśli potrzebny jest plik z programem, a nie sam wynik, po zmianie najszybciej daje go `blood build --dev` (0,31 s wobec 0,42 s w `sowa build`).

„Od zera” zakłada, że `rustc` jest w tej samej wersji co ten, którym zbudowano `sowa`. Przy innej wersji pierwsze budowanie w projekcie trwa ok. 3 s dłużej, bo kompiluje się też runtime.

## Szybkość programu

Czas całego procesu i największe zużycie pamięci na Apple M3 Ultra, 2026-12-29. Wejście to plik podany przez `<`, a wyjście trafia do `/dev/null`. Programy działały na przemian. Mediana z 41 uruchomień dla małego pliku, z 21 dla pliku 1,9 MB i z 15 dla pliku 2,1 MB (`sowa run` 3 razy mniej).

| Program | README, 10 KB | plik 1,9 MB, głównie po angielsku | pamięć | plik 2,1 MB, po polsku | pamięć | rozmiar programu |
|---|---|---|---|---|---|---|
| `bmd` (oryginał) | 2,0 ms | 9,0 ms | **3,7 MB** | 9,0 ms | **3,4 MB** | 1097 KB |
| Blood `--release` | **1,8 ms** | **8,2 ms** | 11,7 MB | **8,3 ms** | 14,4 MB | 682 KB |
| Blood `--dev` | 2,3 ms | 29 ms | 13,6 MB | 30 ms | 16,4 MB | 5642 KB |
| `sowa build` | 1,9 ms | 21 ms | 9,2 MB | 37 ms | 11,6 MB | **516 KB** |
| `sowa run` | 18 ms | 460 ms | 27,7 MB | 541 ms | 29,5 MB | – |

Plik 1,9 MB jest sklejony z plików `.md` z repozytoriów Blooda i Sowy, a plik 2,1 MB z samych plików `.md` tego repozytorium.

Wcześniej były tu dla pliku 1,9 MB czasy 36 ms (Sowa) i 22 ms (Blood), czyli różnica 1,6 raza. Tamten skrypt podawał tekst potokiem i do obu programów doliczał czas przesyłania, więc różnica wydawała się mniejsza. Tak samo zmierzone dziś wychodzi 31 i 18 ms. Gdy program czyta z potoku, np. `cat plik | bmd`, taka różnica jest prawdziwa, ale o szybkości samego programu więcej mówi czytanie z pliku.

## Skąd wynik

`sowa test` i `sowa run` nie tworzą kodu maszynowego. Kompilator zamienia program na funkcje w pamięci i od razu je uruchamia, więc nie ma na co czekać. Ceną jest wolniejsze działanie przy dużej pracy.

`sowa build` zapisuje każdą funkcję jako osobny plik Rusta, a rustc pamięta wynik dla każdego pliku. Po zmianie jednej funkcji kompiluje tylko ją i te, w które została wklejona. Runtime jest gotową biblioteką wbudowaną w `sowa`.

Gotowy program w Bloodzie jest na dużym pliku szybszy głównie z trzech powodów:

- przechowuje pozycje w tekście i pisze HTML od razu do jednego bufora. Kopia w Sowie buduje najpierw listę zdarzeń, a dla każdego akapitu osobno HTML i sam tekst. Zmiana wymagałaby innej specyfikacji w `src/`,
- szuka znaków specjalnych w blokach po 16–64 bajty naraz (SIMD). Runtime Sowy też to robi, ale tylko dla jednego szukanego znaku i dla sprawdzenia, czy tekst jest w ASCII,
- nie zwalnia na polskich literach. Ten sam plik 2,1 MB z literami zamienionymi na ASCII (`ą` na `a`) Sowa zamienia w 21 ms zamiast 37 ms, a Blood w 7,6 ms zamiast 8,3 ms.

## Co ta kopia poprawiła w Sowie

Pierwsza wersja tej kopii budowała się 6,0 s i zamieniała plik 1,9 MB w 382 ms. Teraz to 0,42 s i 21 ms. Język się nie zmienił, tylko kompilator i ciała funkcji w `impl/`:

- **Budowanie po funkcji**, jak wyżej, z gotowym runtime.
- **Napisy.** Tekst do 15 bajtów leży w samej wartości, a wycinek i `chars(t)` nie kopiują tekstu. `out = out + …` dopisuje w miejscu, także w `sowa run`.
- **Warianty i unie** są zwykłymi enumami Rusta, więc `match` nie porównuje nazw, a warunki typów nie wymagają ogólnej postaci wartości.
- **Pamięć.** Małe bloki wracają na listę i są używane ponownie, zamiast chodzić za każdym razem do systemu.
- **Program na macOS** nie zawiera biblioteki standardowej Rusta, więc jest mniejszy i szybciej startuje. Na Linuksie zawiera ją nadal.
- **Długi `match` z napisu na napis** jest tablicą. Tu to 2125 nazw znaków takich jak `&copy;`.

## Słaby punkt

Oryginał liczy w czasie proporcjonalnym do długości wejścia. Głębokie zagnieżdżenie list, cytatów i nawiasów już kopii nie szkodzi, ale trzy przygotowane wejścia nadal ją zwalniają bardziej, niż rośnie tekst:

| Wejście | Sowa | Blood |
|---|---|---|
| 16 000 definicji i tyle samo odnośników | 0,09 s | 0,009 s |
| 1600 coraz dłuższych ciągów odwróconych apostrofów | 0,43 s | 0,015 s |
| 8000 pustych linii po liście głębokiej na 8000 | 0,36 s | 0,005 s |

W `sowa run` kwadratowe jest też samo zagnieżdżenie: 4000 list jedna w drugiej to 1,4 s. W zwykłych dokumentach tego nie widać, ale program, który przyjmuje tekst od obcych osób, powinien ograniczyć długość wejścia.

## Jak powtórzyć

Zgodność, z oryginalnym `bmd` w `$BMD`:

```sh
compiler/target/release/sowa build examples/bmd
for f in $(git ls-files '*.md'); do
  examples/bmd/.sowa/app_rs < $f | cmp - <($BMD --html < $f) || echo "różnica: $f"
done
```

Duży plik po polsku, czyli pliki `.md` tego repozytorium sklejone kilka razy (jego długość zmienia się razem z nimi):

```sh
for i in 1 2 3 4 5; do git ls-files '*.md' | xargs cat; done | head -c 2100000 | iconv -c -f UTF-8 -t UTF-8 > duzy.md
time examples/bmd/.sowa/app_rs < duzy.md > /dev/null
time $BMD --html < duzy.md > /dev/null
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
