# Jak pisać szybkie programy

Zasady wyszły z pracy nad [bmd](../examples/bmd/), [bcsv](../examples/bcsv/) i [Doomem](https://github.com/sowalang/doom). Przy każdej jest zmierzony zysk (Apple M3 Ultra, 28 rdzeni). Pisz tak od razu, bo żadna z nich nie utrudnia czytania. Gdy szybsza wersja jest mniej czytelna, najpierw zmierz, czy to miejsce w ogóle ma znaczenie.

Przyspieszaj w `impl/`. `src/` pisz dla czytelnika i nie zmieniaj go dla szybkości.

## W skrócie

1. Czy coś już było, sprawdzaj w `Map`, a nie w rosnącej liście.
2. Pracę nad pojedynczymi elementami trzymaj w osobnej pętli, a jej koniec w zmiennej. Kompilator podzieli ją między rdzenie.
3. Duży plik czytaj kawałkami.
4. Dla częstego, prostego przypadku zrób krótką drogę na początku funkcji.
5. Nie trzymaj drugiej kopii listy, którą zmieniasz.
6. Bajty i kolory trzymaj w `Bytes`, a nie w `List<Int>`.
7. Mierz program z `sowa build`, na dwóch rozmiarach danych.

## Najpierw liczba kroków

**Szukanie w liście, która rośnie, jest kwadratowe.** `contains(used, id)` przegląda całą listę, więc dwa razy dłuższy plik to cztery razy dłuższa praca. `Map` znajduje od razu:

```
fn repeated(names: List<String>) -> List<String>
  var seen = empty_map()
  var out = []
  for name in names
    if has_key(seen, name)
      out = out + [name]
    seen = put(seen, name, true)
  return out
```

W bmd tak liczone są identyfikatory nagłówków. Plik 114 MB zamieniał się w HTML 2,73 s, a teraz 0,20 s.

**Zapamiętaj wynik szukania.** Jeśli coś się nie zmienia, policz to raz i trzymaj w polu rekordu. W Doomie każda postać pamięta sektor, w którym stoi, zamiast szukać go w każdej klatce.

**Ogranicz długość danych od obcych.** Kilka miejsc w programie zawsze może zostać wolnych dla złośliwego wejścia, więc serwer powinien odrzucić za długi tekst.

## Pętle, które dzielą się między rdzenie

Program z `sowa build` [sam dzieli długie pętle](compilation.md#pętle-na-wielu-rdzeniach). Pętla się nadaje, gdy:

- jest w funkcji bez uprawnień,
- w każdym obrocie robi coś większego: woła funkcję programu albo ma w sobie drugą pętlę,
- z obrotu na obrót przechodzi tylko dopisywanie do listy lub tekstu, suma liczb `Int`, licznik zmieniany o stałą liczbę albo zmienna, która co jakiś czas wraca do wartości początkowej,
- jest to `for` po liście albo `while i < koniec`, w którym `i` rośnie w każdym obrocie o 1, a `koniec` to liczba, zmienna, pole, `len(xs)` albo ich suma lub różnica.

**Iloczyn w warunku `while` policz przed pętlą.** Pętla `while i < width * height` działa na jednym rdzeniu. Wystarczy zmienna:

```
fn brightness(width: Int, height: Int) -> List<Int>
  count = width * height
  var out = []
  var i = 0
  while i < count
    out = out + [pixel(i)]
    i = i + 1
  return out
```

Przy 160 tysiącach elementów dało to 92 ms zamiast 1711 ms. To samo dotyczy dzielenia i wywołania funkcji innej niż `len`.

**Liczb `Float` nie sumuj z obrotu na obrót w pętli z drogą pracą.** Wynik dodawania `Float` zależy od kolejności, więc taka pętla zostaje na jednym rdzeniu. Zamień pętle miejscami: zewnętrzna idzie po wynikach i dopisuje gotową sumę, a wewnętrzna ją liczy.

```
// Każdy neuron osobno: dzieli się między rdzenie.
fn all_sums(errors: List<Float>, inputs: List<Float>, neurons: Int) -> List<Float>
  var out = []
  var neuron = 0
  while neuron < neurons
    out = out + [weighted_sum(errors, inputs, neuron)]
    neuron = neuron + 1
  return out
```

W [soai](https://github.com/sowalang/soai) uczenie sieci sumowało poprawki wag wiersz po wierszu. Po zamianie na neuron po neuronie trwało 2,0 s zamiast 2,8 s, a wynik jest ten sam co do bitu przy każdej liczbie rdzeni.

**Nie mieszaj drogiej pracy ze stanem zależnym od wszystkich obrotów.** `Map` z tym, co już było, zmusza całą pętlę do liczenia po kolei. Podziel ją na dwie:

```
// Droga praca, każdy element osobno: dzieli się między rdzenie.
fn all_keys(titles: List<String>) -> List<String>
  var out = []
  for title in titles
    out = out + [key(title)]
  return out

// Tania praca po kolei.
fn first_ones(titles: List<String>) -> List<String>
  var seen = empty_map()
  var out = []
  for name in all_keys(titles)
    if not has_key(seen, name)
      out = out + [name]
      seen = put(seen, name, true)
  return out
```

W bmd numeracja nagłówków w tej samej pętli co HTML dawała 14,8 ms na pliku 1,9 MB, a w osobnej funkcji 7,4 ms.

**Czyść zmienne, gdy przestają być potrzebne.** Program tnie pętlę na kawałki i zgaduje, że zmienna ma na początku kawałka wartość początkową. Gdy akapit się skończył, ustaw `text = ""` od razu, a nie dopiero przy następnym akapicie. W bmd dało to 7,9 ms zamiast 9,4 ms.

**Nie zmieniaj dużej listy w pętli z drogą pracą.** Kawałek, który robi `replace_at` na liście z poprzednich obrotów, musi mieć jej kopię. Kopie mają limit, więc przy liście od ok. 30 MB taka pętla liczy po kolei. Policz drogą część w osobnej pętli, która tylko dopisuje, a listę zmień w drugiej.

**Sprawdź, czy pętla się dzieli.** `SOWA_PAR=1 sowa build` wypisuje funkcje, w których pętla jest równoległa, a przy pętli zwykłej także powód, np. `rank: pętla zwykła, bo w wątkach nie działa jeszcze: sort_by (w funkcji lowest)`. Jeśli się da, przenieś takie wywołanie przed pętlę albo za nią. Gdy twojej pętli nie ma na liście, sprawdź warunki wyżej.

Dopisywanie kilku elementów naraz (`out = out + [r, g, b]`) nie przeszkadza.

### Zwykła pętla czy `threads.map`

Przy samych obliczeniach wybierz zwykłą pętlę. Korzysta z tych samych wątków co [`threads.map`](design.md#wątki) i nie potrzebuje uprawnienia: ta sama praca na tekstach trwa w obu 18 ms, a na jednym rdzeniu 176 ms. `threads.map` jest potrzebne, gdy program ma wysłać wiele zapytań `Http` naraz albo długo liczyć w serwerze.

### Długie liczenie w serwerze

Zapytania do serwera działają w jednym wątku, więc raport liczony 2 s zatrzymałby wszystkie na 2 s. `threads.map` przenosi liczenie na inne rdzenie:

```
fn yearly(req: Request, rows: List<Row>, threads: Threads) -> Response
  year = req.path
  return Ok(body: at(threads.map([year], y => report(y, rows)), 0))
```

- **Jeden element też warto zlecić.** Nie policzy się szybciej, ale inne zapytania nie czekają. Zwykła pętla w serwerze nigdy się nie dzieli, więc pracę, którą da się podzielić, podaj jako kilka elementów.
- **Zlecaj liczenie dłuższe niż ok. 0,1 ms.** Samo zlecenie kosztuje ok. 10 µs. Listy nie są przy tym kopiowane, więc ich wielkość nie ma znaczenia.
- **Przeczytaj uwagi z `sowa build`.** Przy „threads.map liczy tu po kolei” serwer nadal stoi przez cały czas liczenia. Częsty powód to całe `req` w lambdzie: wyjmij przed nią pole, jak `year` wyżej. Pozostałe to `Map`, `sort_by` i funkcje z biblioteki w Ruście.
- **Między odczytem a zapisem do bazy może wejść inne zapytanie**, tak samo jak przy czekaniu na `Http`. Danych, które zapytanie przeczytało i zapisze, [pilnuje serwer](design.md#zapytanie-które-czeka-na-sieć).
- **Po limicie `max_request_seconds` zapytanie dostaje 503**, a serwer działa dalej. Bez limitu źle dobrane dane mogą zająć rdzenie na długo, więc w serwerze ustaw go zawsze.
- `sowa run`, `--native`, `SOWA_THREADS=1` i `--panic-abort` nie przenoszą liczenia: serwer wtedy czeka.

## Duże pliki

**Czytaj kawałkami i licz od razu.** `files.read(path)` trzyma w pamięci cały plik. Pętla po [`files.chunks(path)`](design.md#terminal-i-pliki) daje po kilka MB całych linii. Policz z kawałka to, co potrzebne, dodaj do wyniku i zapomnij kawałek:

```
fn count_all(path: String, files: Files) -> Int | NotText | FileError
  var count = 0
  for chunk in try files.chunks(path)
    text = to_text(chunk) as String or return NotText
    count = count + count_errors(text)
  return count
```

Pracę nad kawałkiem daj do funkcji bez uprawnień, tu `count_errors`. Tylko jej pętle dzielą się między rdzenie.

W bcsv `count` na pliku 560 MB zajmuje 9 MB pamięci zamiast 683 MB, a `headers` kończy po pierwszym wierszu: 2 ms zamiast 67 ms. Zamiana kawałka na tekst przez `to_text(chunk)` nie kopiuje danych.

**Z kawałka zapamiętaj wynik, nie wiersze.** Każdy wiersz ze `split` trzyma w pamięci cały swój kawałek. Lista wierszy w rekordzie ze stanem zatrzymałaby go, choć potrzebna jest już tylko suma.

**Wypisuj wynik po każdym kawałku.** Funkcja bez uprawnień robi z kawałka tekst, a pętla po kawałkach od razu woła `terminal.write`. W bcsv `select` na 560 MB zajmuje 83 MB pamięci zamiast 270, a pierwszy wiersz jest po 2 ms zamiast 141. Gdy błąd może wyjść dopiero na końcu pliku, napisz w `src/`, że początek wyniku jest już wtedy wypisany.

**Zadbaj o to, co przechodzi do następnego kawałka.** Kawałek kończy się po linii, ale komórka CSV w cudzysłowie może trwać dalej. Trzymaj jej początek w rekordzie ze stanem, tak jak `read_next` w bcsv.

**`lines` wybieraj do małej pracy na wierszu** i do czytania na bieżąco. Pętla jest prostsza, ale działa na jednym rdzeniu.

## Teksty

**Dopisuj przez `out = out + …`.** Tekst i lista rosną wtedy w miejscu, bez kopiowania. Nie trzeba zbierać kawałków w liście, żeby na końcu użyć `join`.

**Dziel przez `split`.** Kawałki nie kopiują tekstu, tylko pamiętają miejsce w nim. `split` i `contains` przeglądają po kilkanaście bajtów naraz, a duży tekst na kilku rdzeniach, więc są dużo szybsze niż pętla po `chars`.

**Liczby rozdzielone odstępami czytaj przez `parse_ints`.** Milion liczb z wejścia program czyta i dodaje w 25 ms, a przez `split` i `parse_int` w 39 ms.

**Zacznij od krótkiej drogi.** Większość danych jest prosta, a jedno sprawdzenie na początku pozwala pominąć całą trudną część:

```
fn unquoted(cell: String) -> String
  if not contains(cell, "\"")
    return cell
  return join(split(cell, "\"\""), "\"")
```

W bcsv plik bez cudzysłowów idzie prosto przez `split`: `count` na 56 MB przyspieszył z 17 do 9 ms. Podobnie `parse_float` przed wyrażeniem regularnym skróciło `filter` z 1101 do 352 ms.

**Nie buduj listy, gdy potrzebujesz jednej rzeczy z niej.** Na pytanie „czy linia kończy się w środku komórki” wystarczy przejść po `split(line, quote)` i pamiętać jeden `Bool`, bez listy komórek. Szukając jednej komórki, wyjdź z pętli przez `return`, gdy ją masz. Całość dziel dopiero dla wierszy, które wypisujesz. W bcsv na pliku z cudzysłowami `count` przyspieszył na jednym rdzeniu z 272 do 96 ms, a `stats` z 521 do 200 ms.

**Skończ, gdy masz to, czego szukasz.** Żeby odczytać trzecią komórkę, nie rób listy wszystkich, tylko wyjdź z pętli:

```
fn plain_cell(row: String, column: Int(value >= 0), dialect: Dialect) -> String
  var i = 0
  for piece in split(row, dialect.separator)
    if i == column
      return piece
    i = i + 1
  return ""
```

Taka pętla nie tworzy listy, a tekst powstaje tylko dla zwracanego kawałka.

## Listy i rekordy

**Nie trzymaj drugiej kopii listy, którą zmieniasz.** Lista zmienia się w miejscu tylko wtedy, gdy nikt inny jej nie ma. Tu przy pierwszej zmianie kopiuje się cała, bo `game` nadal ją trzyma:

```
fn slow_hit(game: Game, i: Int) -> Game
  var lives = game.lives
  lives = replace_at(lives, i, 0)
  return game with lives: lives
```

Tu nic się nie kopiuje:

```
fn hit(game: Game, i: Int) -> Game
  return game with lives: replace_at(game.lives, i, 0)
```

Jedna taka zmiana skróciła start Dooma z 51 do 25 ms.

**Małe liczby trzymaj w `Bytes`.** Liczba od 0 do 255 zajmuje w `Bytes` jeden bajt, a w `List<Int>` osiem. Dotyczy to kolorów, obrazów i danych z plików.

**Przygotuj miejsce raz.** Gdy długość wyniku jest znana, a kolejność wypełniania dowolna, zrób listę od razu całą i podmieniaj elementy przez `replace_at`.

**W pętlach po numerach pisz `while i < koniec`** ze stałym krokiem i sięgaj do listy przez `at`, `replace_at` i `len`. Program sprawdza wtedy numery raz przed pętlą, a nie w każdym obrocie. Listę z pola rekordu włóż przed pętlą do zmiennej: `colors = scene.colors`.

**Gdy potrzebny jest sam element, a nie jego numer, pisz `for`.** Jest krótszy i nie wolniejszy. Liczenie, ile razy coś wystąpiło, to jedna pętla:

```
fn one_more(counts: Bytes, posts: List<Int>) -> Bytes
  var out = counts
  for post in posts
    out = replace_at(out, post, at(out, post) + 1)
  return out
```

Trzymaj taką pętlę w osobnej funkcji, jak tutaj. Pętla, która sama jest w pętli dzielonej między wątki, działa na razie wolniej. Największą wartość znajdź po tej pętli, a nie w niej, bo dodatkowy warunek w każdym obrocie ją spowalnia.

**Bajty przeskakuj samym `i = i + 1`.** Pętla `while i < len(b) && at(b, i) <= x` z takim ciałem sprawdza po 64 bajty naraz. Dotyczy to też `<`, `>`, `>=`, `==` i `!=`, gdy `x` to liczba albo zmienna.

## Jak mierzyć

- **Mierz `sowa build`.** `sowa run` i `sowa test` służą do szybkiej pracy, a program działa w nich wiele razy wolniej. `--native` buduje najszybciej, ale nie dzieli pętli.
- **Zmierz dwa rozmiary danych**, np. 2 i 20 MB. Gdy czas rośnie szybciej niż dane, szukaj kwadratu, zanim zaczniesz cokolwiek innego.
- **Porównuj na przemian**: stara wersja, nowa, stara, nowa, i bierz medianę z kilkunastu prób.
- **Zmierz też z `SOWA_THREADS=1`.** Widać wtedy, ile daje sam kod, a ile rdzenie. Na zwykłym laptopie rdzeni jest kilka razy mniej.
- **Znajdź wolne miejsce, zanim coś zmienisz.** `SOWA_SYMBOLS=1 sowa build` zostawia w programie nazwy funkcji, więc `sample` na macOS i `perf` na Linuksie pokażą, która zajmuje czas.
- **Po zmianie porównaj wyjście bajt w bajt** ze starą wersją na dużym pliku i na losowych danych. Dziel je też na najmniejsze kawałki przez `SOWA_THREADS=test`.
