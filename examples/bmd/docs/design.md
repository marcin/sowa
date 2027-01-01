# Założenia

## Zakres

Program robi to samo co `bmd --html` z [Blooda](https://github.com/anomalyco/blood): czyta Markdown ze standardowego wejścia i wypisuje HTML. Wzorem jest zachowanie oryginału, a nie sama specyfikacja CommonMark, więc przy różnicy między nimi program wypisuje to co `bmd`.

Obsługuje [CommonMark](https://spec.commonmark.org/), a do tego tabele, `~~przekreślenie~~` i listy zadań `- [x]`. Adres wpisany bez nawiasów, np. `https://x.pl`, zostaje zwykłym tekstem, tak jak w `bmd --html`.

## Dwa przebiegi

`read_document` dzieli tekst na bloki i zwraca listę zdarzeń, np. `ListStart`, `ItemStart`, `Paragraph`. `to_html` zamienia zdarzenia na HTML i dopiero wtedy czyta wyróżnienia i odnośniki w akapitach.

Przebiegi są dwa, bo o dwóch rzeczach wiadomo za późno:

- definicja `[a]: /x` może stać na końcu dokumentu, a działa też przed tym miejscem,
- to, czy lista jest luźna, wiadomo dopiero na jej końcu, a zależy od tego `<p>` już w pierwszym elemencie.

Nagłówek dostaje `id` zrobione z tekstu w Markdownie: zostają litery ASCII, cyfry i `_`, a odstępy i `-` stają się jednym `-`. Polskie litery znikają. Powtórzony `id` dostaje numer: `a`, `a-1`, `a-2`.

## Kolumny

O tym, do czego należy linia, decyduje wcięcie w kolumnach, a nie w znakach. Tabulator sięga do następnej kolumny podzielnej przez 4. Blok może zużyć tylko część tabulatora. Reszta zostaje w polu `spare` i wraca do treści jako spacje.

## Znaki

Reguły Markdowna mówią o kilku rodzajach znaków: interpunkcja ASCII, dowolna interpunkcja, odstęp ASCII, dowolny odstęp. Każdy rodzaj to osobna funkcja w `characters.sowa`, żeby reguły dało się czytać słowami.

Nazwy takie jak `&copy;` to pełna lista z HTML-a. Zajmuje większość `impl/characters.impl.sowa`. Nieznana nazwa zostaje zwykłym tekstem. Znak o numerze 0 zamienia się w `U+FFFD`.

Koniec linii `\r\n` albo `\r` znaczy to samo co `\n`. Znak `U+FEFF` na początku pliku znika.

## Surowy HTML

HTML wpisany w Markdown nigdy nie trafia na stronę jako HTML. `<b>` staje się tekstem `&lt;b&gt;`. Program i tak musi rozpoznać znaczniki, bo wewnątrz nich `*` i `_` nic nie znaczą, a blok HTML nie dzieli się na akapity.

## Odnośniki

Cel można podać w nawiasie, `[a](/x "tytuł")`, albo przez etykietę: `[a][b]`, `[a][]`, `[a]`. Etykiety porównuje się bez różnicy wielkości liter i odstępów. Gdy ta sama etykieta ma dwie definicje, liczy się pierwsza. Odnośnik nie może stać w odnośniku, więc wygrywa wewnętrzny.

## Bezpieczne adresy

Markdown może pochodzić od obcej osoby. Adres trafia na stronę tylko wtedy, gdy jest względny albo ma schemat `http`, `https` lub `mailto`. W innym wypadku zostaje sam tekst odnośnika albo opis obrazu, np. z `[a](javascript:b)` zostaje `a`.

Przeglądarka pomija niektóre znaki sterujące w adresie, więc `java\nscript:` to dla niej `javascript:`. `is_safe_url` też je pomija.

## Bloki

Każda linia przechodzi trzy kroki:

1. które otwarte cytaty i elementy list ją obejmują,
2. czy jest dalszym ciągiem kodu, HTML-a, tabeli albo akapitu,
3. jakie nowe bloki otwiera. Może ich być kilka, np. `> - # Tytuł`.

Linia bez `>` albo bez wcięcia listy nadal należy do akapitu, jeśli nie zaczyna nowego bloku. Specyfikacja nazywa to leniwym ciągiem dalszym.

## Tabele

Tabelę zaczyna linia z `|`, pod którą stoi linia wyrównania, np. `|---|:-:|`, z tą samą liczbą kolumn. Wiersz z mniejszą liczbą komórek dostaje puste, a nadmiarowe komórki znikają. `|` w kodzie albo po `\` nie dzieli wiersza.

## Wyróżnienia

`*` i `_` łączą się w pary według reguł CommonMark: ciąg otwiera albo zamyka wyróżnienie zależnie od znaków obok niego. Przekreślenie wymaga dokładnie `~~`. Ciąg bez pary zostaje zwykłym tekstem.
