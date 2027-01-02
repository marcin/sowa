# Porównanie z Bloodem

[Blood](https://github.com/anomalyco/blood) to nowy język kompilowany do kodu maszynowego, z naciskiem na szybkie budowanie. `bmd` to jeden z programów w jego repozytorium. Czasy są z 2 stycznia 2027, z Sowy 0.3.4 i Blooda 0.0.30 (commit `c28f090`). Starsze pomiary mają podaną datę. Zgodność i [słaby punkt](#słaby-punkt) sprawdzono na wersji 0.0.26 (commit `5e39bf1`).

W skrócie:

- **W pracy Sowa jest szybsza.** Od zmiany w kodzie do wyniku testów mija 0,02 s, a w Bloodzie 0,55 s.
- **Gotowy program Sowa buduje szybciej**: po zmianie `sowa build` (przez Rust, domyślnie) trwa 0,45 s, `sowa build --native` 0,03 s, a Blood 0,77 s.
- **Na małym pliku różnicy nie widać**: README tego repozytorium z 26 grudnia (10 KB) wszystkie programy zamieniają w ok. 2 ms. Program w Bloodzie jest mniejszy: ma 615 KB, po `sowa build` 831 KB, a po `--native` 1094 KB.
- **Na pliku ok. 2 MB czasy są podobne, a na 30 MB Sowa jest 2,2 raza szybsza.** Plik 1,9 MB Sowa po `sowa build` zamienia w 6,2 ms, a Blood w 7,1 ms. Przy pliku 2,1 MB po polsku jest to 7,5 i 8,1 ms, a przy 30 MB 47 i 103 ms. Sowa używa przy tym wielu rdzeni, a Blood jednego. Program po `--native` też używa jednego i jest 5–7 razy wolniejszy od Blooda.

## Co porównano

Oryginalny `bmd` umie więcej niż kopia w Sowie, np. koloruje wyjście w terminalu. Porównanie czasów budowania z całym `bmd` byłoby więc na korzyść Sowy. Dlatego w Bloodzie powstał mały program o tym samym zakresie: czyta standardowe wejście, woła `md.to_html` z oryginalnego pakietu `pkg/md` i wypisuje wynik. Pakiety są bez własnych testów.

Testy są wspólne. To 281 wejść z testów `pkg/md` z wynikiem wypisanym przez `bmd --html`, zapisanych w obu językach. W Sowie dochodzi do nich 91 własnych: 83 przykłady z `src/`, 5 warunków wyniku i 3 testy z `tests/`. W tym pomiarze `sowa test` uruchamiał więc 372 testy, a `blood test` 281.

## Zgodność bajt w bajt

Wyjście `sowa build` porównano z `bmd --html`:

| Wejście | Różnice |
|---|---|
| 314 plików `.md` z repozytoriów Blooda i Sowy, razem 2 MB | 0 |
| jeden plik 1,9 MB sklejony z plików `.md` | 0 |
| 15 000 losowych dokumentów z kawałków składni Markdowna | 0 |
| 1500 losowych dokumentów z powtarzającymi się nagłówkami | 0 |
| 6000 losowych dokumentów, także z pętlą pociętą na najmniejsze kawałki i po `--native` | 0 |
| plik 30 MB | 0 |
| 60 wejść z tysiącami powtórzeń jednego znaku albo zapisu | 0 |

`sowa run` daje to samo co program po `sowa build`.

## Sprawdzanie, testy i budowanie

Mediana czasu całego polecenia na Apple M3 Ultra, 2027-01-02. „Po zmianie” znaczy: zmieniona jedna funkcja czytająca tekst akapitu (7–11 prób). „Od zera” znaczy: bez cache Blooda i katalogu `.sowa` (3–5 prób). Sowa i Blood działały na przemian.

| | Sowa, po zmianie | Blood, po zmianie | Sowa, od zera | Blood, od zera |
|---|---|---|---|---|
| sprawdzenie: `sowa check`, `blood check` | **0,028 s** | 0,034 s | **0,03 s** | 0,40 s |
| testy: `sowa test`, `blood test` | **0,02 s** | 0,55 s | **0,03 s** | 1,95 s |
| szybki program: `sowa run`, `blood build --dev` | **0,02 s** | 0,19 s | **0,02 s** | 0,98 s |
| gotowy program: `sowa build`, `blood build --release` | **0,45 s** | 0,77 s | **1,12 s** | 1,40 s |
| gotowy program: `sowa build --native` (macOS na Apple Silicon) | **0,03 s** | – | **0,03 s** | – |
| testy po rustc: `sowa test --release` | 0,68 s | – | 2,99 s | – |

`sowa run` nie tworzy pliku: to czas od polecenia do gotowego HTML-a. `blood build --dev` po zmianie trwa w jednych powtórzeniach ok. 0,2 s, a w innych ok. 0,3 s. Prawdopodobnie zależy to od zawartości cache. W tabeli jest najkrótsza mediana.

`--native` tworzy kod maszynowy bez rustc i nie ma cache, więc oba czasy są takie same. Program działa wtedy wolniej (niżej).

„Od zera” w `sowa build` zakłada, że `rustc` jest w tej samej wersji co ten, którym zbudowano `sowa`. Przy innej wersji pierwsze budowanie w projekcie trwa ok. 3 s dłużej, bo kompiluje się też runtime.

## Szybkość programu

Czas całego procesu i największe zużycie pamięci na Apple M3 Ultra, 2027-01-02. Wejście to plik podany przez `<`, a wyjście trafia do `/dev/null`. Programy działały na przemian. Mediana z 41 uruchomień dla małego pliku, z 21–30 dla plików ok. 2 MB i z 9 dla 30 MB. Wynik wszystkich trzech jest identyczny.

| Program | plik 10 KB | plik 1,9 MB, głównie po angielsku | pamięć | plik 2,1 MB, po polsku | pamięć | plik 30 MB | pamięć | rozmiar programu |
|---|---|---|---|---|---|---|---|---|
| `sowa build` (Rust, domyślnie) | 1,7 ms | **6,2 ms** | 20 MB | **7,5 ms** | 20 MB | **47 ms** | 208 MB | 831 KB |
| `sowa build --native` | 1,8 ms | 38 ms | 13 MB | 56 ms | **14 MB** | 602 ms | **154 MB** | 1094 KB |
| Blood `--release` | 1,6 ms | 7,1 ms | **12 MB** | 8,1 ms | **14 MB** | 103 ms | 177 MB | **615 KB** |

Czasy pliku 1,9 MB dla `sowa build` i Blooda są z osobnego pomiaru. Mierzony razem z pozostałymi plikami trwał 6,7 i 8,3 ms. Ten sam program w Sowie zbudowany 31 grudnia, mierzony na przemian z obecnym, ma takie same czasy.

Sowa po `sowa build` [dzieli długie pętle między rdzenie](../../../docs/compilation.md#pętle-na-wielu-rdzeniach), tu do 20 z 28. Na jednym rdzeniu (`SOWA_THREADS=1`) plik 1,9 MB zajmuje jej 18,5 ms, 2,1 MB 23 ms, a 30 MB 265 ms. Wszystkie rdzenie razem pracują 28, 36 i 415 ms, a w Bloodzie 8, 7 i 100 ms. Na mniejszym komputerze przewaga maleje. Przy 8 wątkach te trzy pliki trwają 7,1, 8,2 i 60 ms, a przy 4 wątkach 8,4, 10,2 i 90 ms.

Pozostałe sposoby, zmierzone 2026-12-29 na podobnych plikach z Bloodem 0.0.23:

| Program | plik 10 KB | plik 1,9 MB | pamięć | plik 2,1 MB, po polsku | pamięć | rozmiar programu |
|---|---|---|---|---|---|---|
| `bmd` (oryginał) | 2,0 ms | 9,0 ms | 3,7 MB | 9,0 ms | 3,4 MB | 1097 KB |
| Blood `--dev` | 2,3 ms | 29 ms | 13,6 MB | 30 ms | 16,4 MB | 5642 KB |
| `sowa run` | 18 ms | 460 ms | 27,7 MB | 541 ms | 29,5 MB | – |

Plik 1,9 MB jest sklejony z plików `.md` z repozytoriów Blooda i Sowy, plik 2,1 MB z samych plików `.md` tego repozytorium, a plik 30 MB to podobny tekst (1,9 MB) powtórzony 16 razy.

Wcześniej były tu dla pliku 1,9 MB czasy 36 ms (Sowa) i 22 ms (Blood), czyli różnica 1,6 raza. Tamten skrypt podawał tekst potokiem i do obu programów doliczał czas przesyłania, więc różnica wydawała się mniejsza. Tak samo zmierzone dziś wychodzi 31 i 18 ms. Gdy program czyta z potoku, np. `cat plik | bmd`, taka różnica jest prawdziwa, ale o szybkości samego programu więcej mówi czytanie z pliku.

## Skąd wynik

`sowa test` i `sowa run` nie tworzą kodu maszynowego. Kompilator zamienia program na funkcje w pamięci i od razu je uruchamia, więc nie ma na co czekać. Ceną jest wolniejsze działanie przy dużej pracy.

`sowa build --native` też nie czeka na rustc: sam tworzy kod maszynowy, ale upraszcza go mniej niż rustc. Nie dzieli też pętli między rdzenie. Dlatego program działa tu 6–13 razy wolniej niż po `sowa build`.

`sowa build` zapisuje każdą funkcję jako osobny plik Rusta, a rustc pamięta wynik dla każdego pliku. Po zmianie jednej funkcji kompiluje tylko ją i te, w które została wklejona. Runtime jest gotową biblioteką wbudowaną w `sowa`.

Gotowy program w Bloodzie robi to samo 3–5 razy mniejszą pracą procesora, głównie z trzech powodów:

- przechowuje pozycje w tekście i pisze HTML od razu do jednego bufora. Kopia w Sowie buduje najpierw listę zdarzeń, a dla każdego akapitu osobno HTML i sam tekst. Zmiana wymagałaby innej specyfikacji w `src/`,
- szuka znaków specjalnych w blokach po 16–64 bajty naraz (SIMD). Runtime Sowy też to robi, ale w mniejszej liczbie miejsc,
- [nie ma ukrytych liczników odwołań](https://github.com/anomalyco/blood/blob/5e39bf1/docs/blood-defaults.md). Kopia w Sowie trzyma tysiące krótkich tekstów i list, a każda z nich ma licznik.

## Co ta kopia poprawiła w Sowie

Pierwsza wersja tej kopii budowała się 6,0 s i zamieniała plik 1,9 MB w 382 ms. Teraz to w `sowa build` 0,45 s i 6,2 ms. Język się nie zmienił, tylko kompilator i ciała funkcji w `impl/`:

- **Budowanie po funkcji**, jak wyżej, z gotowym runtime.
- **Napisy.** Tekst do 15 bajtów leży w samej wartości, a wycinek i `chars(t)` nie kopiują tekstu. `out = out + …` dopisuje w miejscu, także w `sowa run`.
- **Warianty i unie** są zwykłymi enumami Rusta, więc `match` nie porównuje nazw, a warunki typów nie wymagają ogólnej postaci wartości.
- **Pamięć.** Małe bloki wracają na listę i są używane ponownie, zamiast chodzić za każdym razem do systemu.
- **Program na macOS** nie zawiera biblioteki standardowej Rusta, więc jest mniejszy i szybciej startuje. Na Linuksie zawiera ją nadal.
- **Pętle na wielu rdzeniach** i łączenie pętli, która buduje listę, z tą, która po niej przechodzi. Kod przykładu się przez to nie zmienił.
- **Identyfikatory nagłówków** liczy osobna funkcja, która pamięta zajęte nazwy w `Map`, a nie w liście. Reszta pracy dzieli się przez to między rdzenie, a czas nie rośnie już z kwadratem liczby nagłówków: plik 114 MB trwał 2,73 s, a trwa 0,20 s. Ta i podobne zasady są w [optimizing-programs.md](../../../docs/optimizing-programs.md).
- **Wątki nie przeszkadzają sobie w pamięci**: nie zapisują już miejsc obok danych, które czytają inne. Plik 30 MB przyspieszył razem z poprzednią zmianą z 76 do 36 ms.
- **Tekst z polskimi literami** nie jest już wyraźnie wolniejszy: plik 2,1 MB przyspieszył z 34 do 8,5 ms.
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
