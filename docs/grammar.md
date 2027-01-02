# Gramatyka

Składnia Sowy w jednym miejscu: znaki i wcięcia, deklaracje, instrukcje, wyrażenia i ich pierwszeństwo. Opis odpowiada temu, co dziś przyjmuje kompilator (`compiler/src/lexer.rs` i `parser.rs`). Znaczenie konstrukcji, czyli uprawnienia, warunki typów i dokumentacja, opisuje [design.md](design.md).

Zapis:

- `"fn"` to znak albo słowo wpisane dosłownie;
- `[ x ]` oznacza, że `x` jest opcjonalne;
- `{ x }` oznacza, że `x` powtarza się zero lub więcej razy;
- `a | b` oznacza jedną z możliwości;
- `NL`, `INDENT` i `DEDENT` to koniec linii, wejście w blok z większym wcięciem i wyjście z niego.

## Znaki

- **Wcięcia** robi się spacjami. Tabulator to błąd. Blok to linie z większym wcięciem niż linia nad nim. Linia z mniejszym wcięciem musi wrócić dokładnie do wcięcia któregoś z otwartych bloków.
- **Komentarz** to `//` do końca linii. Pusta linia i linia z samym komentarzem nic nie znaczą.
- **Nazwa** zaczyna się literą albo `_`, a dalej ma litery, cyfry i `_`. Litery mogą być spoza ASCII, np. `ż`.
- **Liczby:** `42` to `Int`, a `12.50` bierze typ z miejsca, w którym stoi: `Money` albo `Float`, a bez tego `Float` (zob. [design.md](design.md#liczby-int-float-money)). Nie ma zapisu `1e3`, `0x10`, `.5` ani `1_000`.
- **Tekst** to `"..."` w jednej linii, ze znakami specjalnymi `\n`, `\t`, `\r`, `\"` i `\\`.
- **Html:** `html"<b>{name}</b>"` w jednej linii albo `html"` na końcu linii, a pod nim linie aż do linii, która po wcięciu zaczyna się od `"`. W `{...}` stoi wyrażenie. Wspólne wcięcie linii jest usuwane. Gdzie na stronie wolno wstawić wartość, opisuje [compiler/README.md](../compiler/README.md#reguły-których-nie-ma-w-specyfikacji).
- **Słowa kluczowe:** `fn`, `type`, `return`, `match`, `if`, `else`, `for`, `while`, `in`, `var`, `try`, `as`, `or`, `is`, `not`, `with`, `true`, `false`. Nie mogą być nazwami.
- **Słowa na początku linii:** `desc`, `doc` i `why` zamieniają resztę linii w tekst dosłowny. Samo `desc` bierze linie z większym wcięciem pod spodem. `example`, `property` i `proof` mają znaczenie tylko w ciele funkcji, a `test` tylko na początku linii bez wcięcia w `tests/`; reszta tej linii to opis.

### Kiedy nowa linia nic nie znaczy

- **W nawiasach** `( )`, `[ ]` i `{ }` nowa linia i wcięcie nic nie znaczą. Wyjątek to linia zakończona `=>`: pod nią stoi blok lambdy, który kończy się linią z mniejszym wcięciem, np. `)`.
- **Linia zaczynająca się od `|`, `||`, `->`, `==`, `!=` albo `&&`** jest ciągiem poprzedniej. Tak łamie się długą unię, sygnaturę albo warunek.
- **Inne operatory nie przedłużają linii.** Linia zaczynająca się od `+`, `or` albo `with` to błąd. Wyrażenie, które się nie mieści, bierze się w nawiasy.

## Plik

```
plik        = { dyrektywa NL } { typ | funkcja }
plik_testów = { funkcja | test }                               // w tests/
test        = "test" tekst blok
dyrektywa   = "desc" tekst | "desc" NL INDENT linie DEDENT | "doc" tekst | "why" tekst
```

Dyrektywy przed pierwszą deklaracją to nagłówek pliku.

## Typy

```
typ         = "type" nazwa "=" typ_wyr NL [ INDENT { dyrektywa NL } DEDENT ]
            | "type" nazwa NL [ INDENT { dyrektywa NL } { nazwa ":" typ_wyr NL } DEDENT ]

typ_wyr     = typ_człon { "|" typ_człon }
typ_człon   = [ biblioteka "." ] nazwa [ "<" typ_wyr { "," typ_wyr } ">" ] [ "(" reszta ")" ]
reszta      = nazwa ":" typ_wyr { "," nazwa ":" typ_wyr }     // pola wariantu
            | wyr                                              // warunek z value
```

Pierwsza postać to alias, zawężenie albo unia (`type Percent = Int(value >= 0 && value <= 100)`, `type Route = Home | Show(number: String)`). Druga to rekord z polami w bloku. Po `=` może stać tylko typ w jednej linii, łamany przed `|`.

## Funkcje

```
funkcja     = "fn" nazwa "(" [ param { "," param } [ "," ] ] ")" [ "->" typ_wyr ] NL
              [ INDENT { dyrektywa NL | przykład | własność | dowód | instr } DEDENT ]
param       = nazwa ":" typ_wyr
przykład    = "example" wyr NL | "example" blok
własność    = "property" wyr NL
dowód       = "proof" wyr NL
```

`desc`, `doc` i `why` muszą stać przed pierwszą instrukcją, a `example`, `property` i `proof` mogą stać w dowolnym miejscu, ale w tej kolejności. Które elementy wolno pisać w `src/`, które w `impl/`, a które w `tests/`, sprawdza kompilator (zob. [design.md](design.md#specyfikacja-i-kod)).

## Instrukcje

```
blok        = NL INDENT { instr } DEDENT
instr       = "return" [ wyr ] NL
            | "var" nazwa "=" wyr NL
            | nazwa "=" wyr NL
            | "if" wyr blok [ "else" ( blok | instr_if ) ]
            | "for" nazwa "in" wyr blok
            | "while" wyr blok
            | "match" wyr { "," wyr } NL INDENT { gałąź } DEDENT
            | wyr NL
gałąź       = wzorzec { "," wzorzec } "=>" ( instr | blok )
wzorzec     = "_" | tekst | nazwa | [ biblioteka "." ] Nazwa [ nazwa ] | "[" [ wzorzec { "," wzorzec } ] "]"
```

- `nazwa = wyr` tworzy nową nazwę albo, gdy nazwę utworzono przez `var`, nadpisuje ją.
- `_` w miejscu nazwy w `_ = wyr`, `for _ in wyr`, `_ => wyr` i `Nazwa _` pomija wartość i nie tworzy nazwy. `var _` i `_` jako wyrażenie to błędy.
- W `else if` drugie `if` jest zwykłą instrukcją, więc łańcuch może mieć dowolną długość.
- Wzorzec zaczynający się wielką literą to typ albo wariant, z opcjonalną nazwą całej wartości (`ShowInvoice r`). Mała litera wiąże dowolną wartość, a `_` pasuje do wszystkiego bez nazwy. Nie ma wzorców liczbowych ani rozkładania na pola.
- Instrukcja, której wyrażenie kończy się blokiem (lambda z blokiem, `or` z blokiem), nie ma już osobnego końca linii.

## Wyrażenia

Od najniższego pierwszeństwa do najwyższego:

| Poziom | Zapis | Łączność |
|---|---|---|
| lambda | `x => wyr`, `x => blok`, `() => wyr`, `() => blok` | – |
| lub | `a \|\| b` | lewostronna |
| i | `a && b` | lewostronna |
| zaprzeczenie | `not a` | prawostronna |
| porównanie | `a == b`, `!=`, `<`, `<=`, `>`, `>=`, `a is T`, `a is not T` | brak |
| zamiana i kopia | `a as T`, `a as T or …`, `a with pole: wyr, …` | lewostronna |
| dodawanie | `a + b`, `a - b` | lewostronna |
| mnożenie | `a * b`, `a / b`, `a % b` | lewostronna |
| jednoargumentowe | `-a`, `try a` | prawostronna |
| przyrostkowe | `f(…)`, `a.pole`, `a.metoda(…)`, `a.metoda<T>(…)` | lewostronna |
| proste | liczba, tekst, html, `true`, `false`, nazwa, `[a, b]`, `(wyr)` | – |

```
wyr         = nazwa "=>" ( wyr | blok ) | lub
lub         = i { "||" i }
i           = nie { "&&" nie }
nie         = "not" nie | porówn
porówn      = zamiana [ ( "==" | "!=" | "<" | "<=" | ">" | ">=" ) zamiana | "is" [ "not" ] typ_wyr ]
zamiana     = suma { "as" typ_wyr [ "or" alt ] | "with" pole { "," pole } }
alt         = "return" [ wyr ] | blok | wartość
wartość     = nazwa "=>" ( wyr | blok ) | { "not" } jedno { "as" typ_wyr [ "or" alt ] }
pole        = nazwa ":" wyr
suma        = iloczyn { ( "+" | "-" ) iloczyn }
iloczyn     = jedno { ( "*" | "/" | "%" ) jedno }
jedno       = "-" jedno | "try" jedno | przyr
przyr       = proste { "(" argumenty ")" | "." nazwa [ "<" typ_wyr { "," typ_wyr } ">" ] [ "(" argumenty ")" ] }
argumenty   = [ arg { "," arg } [ "," ] ]
arg         = nazwa ":" wyr | wyr
proste      = liczba | tekst | html | "true" | "false" | nazwa | "[" [ wyr { "," wyr } [ "," ] ] "]" | "(" wyr ")"
```

Reguły, które łatwo przeoczyć:

- **Porównania się nie łączą.** `a < b < c` to błąd składni. Pisze się `a < b && b < c` (zob. [design.md](design.md#typy-z-warunkami)).
- **`not` obejmuje całe porównanie:** `not a == b` znaczy `not (a == b)`.
- **Wartość pola w `with` sięga do przecinka.** `p with ok: p.n >= 0` znaczy `p with ok: (p.n >= 0)`. Przecinek kończy wartość tylko wtedy, gdy po nim stoi `nazwa:`, a w przeciwnym razie należy do otaczającego nawiasu. `with` z polami w kolejnych liniach działa tylko w nawiasach, bo poza nimi nowa linia kończy instrukcję.
- **Po `or` stoi jedna wartość**, także z `not`, `-` albo `try` z przodu: `x as Int or -1`. Działanie, porównanie, `&&`, `||`, `is` i `with` wymagają nawiasu: `(x as Int or 0) + 1` albo `x as Int or (0 + 1)`. Bez nawiasu to błąd składni, który podaje oba zapisy. Kolejne `as … or` nawiasu nie potrzebuje: `a as Int or b as Int or 0` znaczy `a as Int or (b as Int or 0)`.
- **`or` to nie lub logiczne.** Stoi tylko po `as Typ` i mówi, co zrobić, gdy zamiana się nie uda. Lub logiczne to `||`, a `a > 0 or b > 0` to błąd składni z podpowiedzią.
- **`try` wiąże mocniej niż działania:** `try f(x) + 1` znaczy `(try f(x)) + 1`. Stoi tylko przed wywołaniem funkcji, także wbudowanej (`try parse_int(s)`), albo metody uprawnienia.
- **Wywołać można tylko funkcję po nazwie albo metodę.** Lambdy w zmiennej nie wywołuje się przez `f(x)`. Lambda ma dokładnie jeden parametr.
- **`biblioteka.funkcja(…)` wygląda jak metoda.** To wywołanie funkcji z biblioteki, gdy nazwa przed kropką stoi w `[libraries]` w `sowa.toml` (zob. [design.md](design.md#biblioteki)). Osobnej składni nie ma. Nazwa biblioteki może też stać przed typem i wariantem: `slownie.Currency`, `slownie.Eur`. Przed biblioteką w Ruście stoi jeszcze `rust.`: `rust.gzip.pack(data)`, `rust.gzip.NotGzip`.
- **Argumenty mogą mieć nazwy:** `Line(name: "A", quantity: 1)`. Rekord i wariant z polami tworzy się tylko z nazwami pól.

## Propozycje do decyzji

- **PROPOZYCJA: ciąg linii także po `+`, `-` i `or`.** Dziś długie wyrażenie arytmetyczne łamie się tylko w nawiasach. Lista operatorów, od których może zaczynać się ciąg linii, mogłaby objąć też `+`, `-`, `*`, `/`, `or` i `with`.
