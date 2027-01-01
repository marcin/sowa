# Założenia

## Zakres

Program robi to samo co pięć poleceń oryginalnego `bcsv`: `count`, `headers`, `select`, `filter` i `stats`. Wypisuje dokładnie to samo, razem z komunikatami błędów i kodem wyjścia. Różnice są w [comparison.md](comparison.md).

Wynik idzie na stdout, a błąd na stderr, z `bcsv: ` na początku. Kod wyjścia to 0 albo 2.

Plik musi leżeć w bieżącym katalogu albo głębiej, bo tyle pozwala `sowa.toml`. Każdy inny można podać przez stdin: `bcsv count < /tmp/a.csv`.

## Czytanie

Program czyta plik i stdin kawałkami po kilka MB i od razu liczy. Nie trzyma więc w pamięci całego pliku, a `headers` kończy po pierwszym wierszu. Terminal i pliki dostają tylko {main} i {read_and_answer}, a reszta to funkcje z tekstu w tekst.

```sowa
headers = Work(command: Headers, source: InFile(path: "../a.csv"), headers: true, dialect: comma())
read_and_answer(headers, terminal, files) == FileRefused
```

Kawałek to zawsze całe linie, ale komórka w cudzysłowie może przejść do następnego, nawet kilka razy. Wtedy {read_next} pamięta jej początek.

```sowa
first = read_next(nothing_read(), "\"a\n", comma())
second = read_next(first, "b\n", comma())
second.rows == [] && second.started == ["\"a\n", "b\n"] && second.ending == Unclosed(line: 1, byte: 1)
read_next(second, "c\",\"d\n", comma()).ending == Unclosed(line: 3, byte: 9)
read_next(second, "c\"\n", comma()).rows == ["\"a\nb\nc\""]
```

`select` i `filter` wypisują wynik po każdym kawałku, więc plik i wynik mogą być większe niż pamięć. Gdy błąd jest dalej w pliku, początek wyniku jest już wypisany. O błędzie mówią wtedy stderr i kod wyjścia 2:

```sowa
r = run_main(args: ["select", "a"], input: "a\n1\n\"x")
r.output == "a\n1\n"
r.errors == "bcsv: unclosed quote at line 3, byte 5\n"
r.code == 2
```

`count` i `stats` znają wynik dopiero po całym pliku, więc przy błędzie nie wypisują nic.

## Argumenty

Opcje mogą stać przed poleceniem, za nim i między jego argumentami. Znak po `-d` i `-q` można podać osobno, przykleić albo dać po `=` w długiej nazwie. `tab` i `\t` znaczą tabulator.

```sowa
semicolon = Work(command: Count, source: Stdin, headers: true, dialect: Dialect(separator: ";", quote: "\""))
read_request(["-d", ";", "count"]) == semicolon
read_request(["count", "-d;"]) == semicolon
read_request(["count", "--delimiter", ";"]) == semicolon
read_request(["--delimiter=;", "count"]) == semicolon
tab = Work(command: Count, source: Stdin, headers: true, dialect: Dialect(separator: "\t", quote: "'"))
read_request(["count", "-d", "tab", "-q", "'"]) == tab
read_request(["count", "-d", "\\t", "--quote='"]) == tab
read_request(["count", "--tsv", "--tsv", "--quote", "'"]) == tab
```

Brak pliku i `-` to stdin. Po `--` wszystko jest zwykłym słowem, więc `-` znaczy tam plik o takiej nazwie.

```sowa
read_request(["headers", "-"]) == Work(command: Headers, source: Stdin, headers: true, dialect: comma())
read_request(["select", "-"]) == Work(command: Select(columns: "-"), source: Stdin, headers: true, dialect: comma())
read_request(["headers", "--", "-"]) == Work(command: Headers, source: InFile(path: "-"), headers: true, dialect: comma())
read_request(["stats", "n", "--", "--tsv"])
  == Work(command: Stats(column: "n"), source: InFile(path: "--tsv"), headers: true, dialect: comma())
```

W `filter` trzecie słowo to wartość, więc `-7`, `-.5`, `-h` i `-d` nie są tam opcjami.

```sowa
read_request(["filter", "n", "==", "-h"])
  == Work(command: Filter(column: "n", operator: Equal, wanted: "-h"), source: Stdin, headers: true, dialect: comma())
read_request(["filter", "n", "!=", "-d"])
  == Work(command: Filter(column: "n", operator: NotEqual, wanted: "-d"), source: Stdin, headers: true, dialect: comma())
read_request(["filter", "n", ">=", "-.5"])
  == Work(command: Filter(column: "n", operator: GreaterOrEqual, wanted: "-.5"), source: Stdin, headers: true, dialect: comma())
read_request(["filter", "n", "contains", "x", "a.csv"])
  == Work(command: Filter(column: "n", operator: Contains, wanted: "x"), source: InFile(path: "a.csv"), headers: true, dialect: comma())
read_request(["filter", "n", ">", "1"])
  == Work(command: Filter(column: "n", operator: Greater, wanted: "1"), source: Stdin, headers: true, dialect: comma())
read_request(["filter", "n", "<=", "1"])
  == Work(command: Filter(column: "n", operator: LessOrEqual, wanted: "1"), source: Stdin, headers: true, dialect: comma())
read_request(["select", "-h", "1", "2"]) == ShowHelp
read_request(["stats", "1", "2", "-7"])
  == Failed(message: "error: unexpected argument '-7' found\n\nUsage: bcsv [OPTIONS]\n\nFor more information, try '--help'.\n")
```

Pomoc wygrywa z wersją i z błędem w poleceniu, ale nie z błędem w opcjach. Wersja musi być jedynym argumentem.

```sowa
read_request(["-hV"]) == ShowHelp
read_request(["--help", "cnt"]) == ShowHelp
read_request(["-V"]) == ShowVersion
read_request(["--version"]) == ShowVersion
read_request(["-V", "count"]) == Failed(message: "use --version on its own")
```

Błędy mówią, co poprawić:

```sowa
read_request([]) == Failed(message: "missing command (try 'bcsv --help')")
read_request(["select"]) == Failed(message: "'select' requires a column list (e.g. bcsv select 1,3 [FILE])")
read_request(["stats"]) == Failed(message: "'stats' requires COL (e.g. bcsv stats amount [FILE])")
read_request(["filter", "a", "=="]) == Failed(message: "'filter' requires COL OP VAL (e.g. bcsv filter col '==' val [FILE])")
read_request(["filter", "a", "=", "1"])
  == Failed(message: "unknown operator '=' (expected ==, !=, contains, >, <, >=, or <=)")
read_request(["count", "a.csv", "b.csv"]) == Failed(message: "unexpected argument 'b.csv' for 'count'")
read_request(["headers", "--no-headers"]) == Failed(message: "'headers' cannot be used with --no-headers")
read_request(["count", "--tsv", "-d;"]) == Failed(message: "choose either --delimiter or --tsv")
read_request(["count", "-q,"]) == Failed(message: "delimiter and quote must differ")
read_request(["count", "-d", "ab"])
  == Failed(message: "delimiter must be one byte other than CR or LF (or \\t / tab), got 'ab'")
read_request(["count", "-q", "\n"])
  == Failed(message: "quote must be one byte other than CR or LF (or \\t / tab), got '\n'")
read_request(["count", "-q", "\r"])
  == Failed(message: "quote must be one byte other than CR or LF (or \\t / tab), got '\r'")
```

Błędy samych opcji mają dłuższą postać:

```sowa
end = "\n\nUsage: bcsv [OPTIONS]\n\nFor more information, try '--help'.\n"
read_request(["--foo=1"]) == Failed(message: "error: unexpected argument '--foo' found" + end)
read_request(["--=1"]) == Failed(message: "error: unexpected argument '--=1' found" + end)
read_request(["-x"]) == Failed(message: "error: unexpected argument '-x' found" + end)
read_request(["-d"]) == Failed(message: "error: a value is required for '--delimiter <CHAR>' but none was supplied" + end)
read_request(["--help=1"]) == Failed(message: "error: unexpected value '1' for '--help' found; no more were expected" + end)
read_request(["--tsv=1"]) == Failed(message: "error: unexpected value '1' for '--tsv' found; no more were expected" + end)
read_request(["--version=1"]) == Failed(message: "error: unexpected value '1' for '--version' found; no more were expected" + end)
read_request(["--no-headers=1"])
  == Failed(message: "error: unexpected value '1' for '--no-headers' found; no more were expected" + end)
read_request(["-d;", "-d;"]) == Failed(message: "error: the argument '--delimiter <CHAR>' cannot be used multiple times" + end)
read_request(["-q'", "-q'"]) == Failed(message: "error: the argument '--quote <CHAR>' cannot be used multiple times" + end)
```

## Surowy tekst

{read_table} i {cells} dzielą tekst, ale go nie zmieniają: komórka `"a ""b"""` zostaje z cudzysłowami. Treść daje dopiero {cell_text}. Dzięki temu kod nie robi nic z komórkami, których polecenie nie potrzebuje.

## Wiersze

Wiersz kończy się na `\n`, `\r\n` albo na samym `\r`. Pusta linia to wiersz bez komórek. Sam koniec linii na końcu pliku nie zaczyna nowego wiersza.

```sowa
read_table("a\r\n\rb\r", comma()).rows == ["a", "", "b"]
read_table("a\r\r\n", comma()).rows == ["a", ""]
read_table("a\rb\r", comma()).rows == ["a", "b"]
read_table("a\rb", comma()).rows == ["a", "b"]
read_table("", comma()).rows == []
read_table("\n", comma()).rows == [""]
```

Cudzysłów otwiera komórkę tylko na jej początku. W otwartej komórce koniec linii i separator to zwykły tekst.

```sowa
read_table("a\"b\nc", comma()).rows == ["a\"b", "c"]
read_table("\"a\r\nb\rc\nd\",e\nf", comma()).rows == ["\"a\r\nb\rc\nd\",e", "f"]
```

BOM, czyli niewidoczny znak, od którego Excel zaczyna plik, znika. Bajty liczą się jednak razem z nim. Miejsce błędu to początek komórki, której nikt nie zamknął.

```sowa
bom = char(65279)
read_table(bom + "a\n", comma()).rows == ["a"]
read_table(bom + "a\n1,\"x", comma()).ending == Unclosed(line: 2, byte: 8)
read_table("a,b\r1,\"x\r\ny\rz\nq", comma()).ending == Unclosed(line: 2, byte: 7)
read_table("a,b\n\"x\ry\",2\n\"zz", comma()).ending == Unclosed(line: 4, byte: 13)
```

## Komórki

Podwojony cudzysłów w komórce to jeden cudzysłów. Gdy po zamykającym cudzysłowie stoi coś jeszcze, cała komórka jest zwykłym tekstem, razem z cudzysłowami.

Przy wypisywaniu cudzysłowy zostają tylko tam, gdzie są potrzebne: gdy w komórce jest separator, cudzysłów albo koniec linii.

```sowa
cell_csv("\"a\nb\"", comma()) == "\"a\nb\""
cell_csv("\"a\rb\"", comma()) == "\"a\rb\""
cell_csv("\"a\"\"b\"", comma()) == "\"a\"\"b\""
cell_csv("\"a;b\"", comma()) == "a;b"
```

## Kolumny

Kolumnę podaje się numerem od 1 albo nazwą z nagłówka. Same cyfry to zawsze numer, nawet gdy jest kolumna o takiej nazwie. Gdy dwie kolumny mają tę samą nazwę, liczy się pierwsza.

```sowa
find_column("a", ["b", "a", "a"], true) == 1
find_column("1", ["x", "1"], true) == 0
find_column("002", ["a", "b"], true) == 1
find_column("1", ["a"], false) == 0
find_column("a", ["a"], false) == Failed(message: "cannot reference column 'a' by name with --no-headers")
find_column("c", ["a"], true) == Failed(message: "no column named 'c'")
find_column("0", ["a"], true) == Failed(message: "column indices are 1-based (got 0)")
find_column("1", [], true) == Failed(message: "column index 1 out of range (0 columns)")
find_column(" ", ["a"], true) == Failed(message: "empty column name in selector ' '")
```

Spacje na brzegach nic nie znaczą, chyba że nagłówek ma dokładnie taką nazwę.

```sowa
find_column(" a ", ["a", " a "], true) == 1
find_column(" ", ["a", " "], true) == 1
find_columns("a, ", ["a", " "], true) == [0, 1]
find_column(" a b ", ["x", "a b"], true) == 1
find_column(" 1 ", ["a"], false) == 0
```

Od 2⁶⁴ numer jest za duży, żeby go w ogóle sprawdzać:

```sowa
find_column("18446744073709551615", ["a"], true)
  == Failed(message: "column index 18446744073709551615 out of range (1..=1)")
find_column("18446744073709551616", ["a"], true) == Failed(message: "column index '18446744073709551616' is too large")
find_column("100000000000000000000", ["a"], true) == Failed(message: "column index '100000000000000000000' is too large")
```

Lista w `select` to jeden wiersz CSV z przecinkami, także przy innym separatorze pliku. Źle postawiony cudzysłów jest tu błędem.

```sowa
find_columns("", ["a"], true) == Failed(message: "empty column name in selector ''")
find_columns("a\"b", ["a"], true)
  == Failed(message: "unescaped quote in column selector 'a\"b' (wrap in '\"' and double inner '\"')")
find_columns("\"a\"b", ["a"], true) == Failed(message: "text after closing quote in column selector '\"a\"b'")
find_columns("a,\"b", ["a"], true) == Failed(message: "unclosed quote in column selector 'a,\"b'")
find_columns("a\nb", ["a"], true)
  == Failed(message: "unquoted line break in column selector 'a\\nb' (wrap multiline names in '\"')")
```

## Liczby

Liczba to cyfry z opcjonalnym znakiem, kropką i wykładnikiem. Kropka może stać na początku albo na końcu. Przecinek dziesiętny, spacje i `0x1` to już tekst.

```sowa
read_number("+5") == 5.0
read_number("5.") == 5.0
read_number("5.e1") == 50.0
read_number("-5.") == -5.0
read_number("") == NotANumber
read_number("1,5") == NotANumber
read_number("0x1") == NotANumber
read_number("inf") == NotANumber
```

`Float` ma ok. 16 cyfr, więc dwie różne długie liczby mogą być w nim równe. Wtedy {number_order} porównuje same cyfry.

```sowa
number_order("10.0", "9") == After
number_order("1", "1.0") == Same
number_order("007", "7") == Same
number_order("9007199254740992", "9007199254740993") == Before
number_order("-9007199254740993", "-9007199254740992") == Before
number_order("9007199254740993", "+9007199254740993") == Same
number_order("9007199254740993", "9007199254740992.0") == Same
number_order("9999999999999999999", "10000000000000000000") == Before
number_order("10000000000000000000", "9999999999999999999") == After
number_order("1", "x") == NotANumber
```

{number_text} zapisuje wynik tak jak oryginał:

```sowa
number_text(0.0) == "0.0"
number_text(2.5) == "2.5"
number_text(0.0001) == "0.0001"
number_text(0.000025) == "2.5e-5"
number_text(1000000000000000.0) == "1000000000000000.0"
number_text(10000000000000000.0) == "1e16"
number_text(-10500000000000000.0) == "-1.05e16"
```

## Polecenia

`count` podaje liczbę wierszy danych i liczbę komórek w pierwszym wierszu. `headers` numeruje nazwy kolumn, a tabulator i koniec linii w nazwie pokazuje jako `\t` i `\n`. `select` i `filter` wypisują CSV z tym samym separatorem, co na wejściu.

```sowa
answer(Count, "", true, comma()) == "0\t0\n"
answer(Count, "a,b\n1,2\n", false, comma()) == "2\t2\n"
answer(Count, "a\n", true, comma()) == "0\t1\n"
answer(Headers, "a\tb,\"c\nd\"\n", true, comma()) == "1\ta\\tb\n2\tc\\nd\n"
answer(Select(columns: "2,a"), "a,b\n1,2\n", true, comma()) == "b,a\n2,1\n"
answer(Select(columns: "2"), "a;b\n1;2\n", false, Dialect(separator: ";", quote: "\"")) == "b\n2\n"
```

`filter` zawsze wypisuje nagłówek, a z `--no-headers` sprawdza też pierwszy wiersz. Brakująca komórka jest pusta.

```sowa
at_least_2 = Filter(column: "1", operator: GreaterOrEqual, wanted: "2")
answer(at_least_2, "n\n1\n2\n3\n", true, comma()) == "n\n2\n3\n"
answer(at_least_2, "1\n2\n", false, comma()) == "2\n"
answer(Filter(column: "b", operator: Equal, wanted: ""), "a,b\n1\n2,x\n", true, comma()) == "a,b\n1\n"
answer(Filter(column: "a", operator: NotEqual, wanted: "x"), "a,b\n\"1\",\"2,3\"\nx,1\n", true, comma()) == "a,b\n1,\"2,3\"\n"
answer(Filter(column: "a", operator: Equal, wanted: ""), "a\n\"\"\n", true, comma()) == "a\n\"\"\n"
```

Wszystkie porównania:

```sowa
passes("a", Equal, "a") && not passes("a", Equal, "b")
passes("a", NotEqual, "b") && not passes("a", NotEqual, "a")
passes("abc", Contains, "b") && not passes("abc", Contains, "x")
not passes("9", Greater, "9") && not passes("9", Greater, "10")
passes("9", Less, "10") && not passes("10", Less, "10") && not passes("11", Less, "10")
passes("9", GreaterOrEqual, "9.0") && passes("10", GreaterOrEqual, "9") && not passes("8", GreaterOrEqual, "9")
passes("9", LessOrEqual, "9.0") && passes("8", LessOrEqual, "9") && not passes("10", LessOrEqual, "9")
not passes("x", GreaterOrEqual, "9") && not passes("x", LessOrEqual, "9")
not passes("a", Greater, "a") && not passes("a", Less, "a") && passes("a", Less, "b")
passes("a", GreaterOrEqual, "a") && passes("a", LessOrEqual, "a")
```

Pusty wiersz i wiersz z jedną pustą komórką to nie to samo. `select` jednej kolumny wypisuje więc `""`, a nie pustą linię.

Gdy błędów jest kilka, liczy się ten, który stoi wcześniej w pliku. Zła nazwa kolumny wychodzi już przy nagłówku, więc wygrywa z niezamkniętym cudzysłowem niżej. `headers` czyta tylko pierwszy wiersz i błędu niżej nie widzi.

```sowa
answer(Select(columns: "z"), "a\n\"x", true, comma()) == Failed(message: "no column named 'z'")
answer(Select(columns: "z"), "\"a", true, comma()) == Failed(message: "unclosed quote at line 1, byte 1")
answer(Select(columns: "a"), "a\n\"x", true, comma()) == Failed(message: "unclosed quote at line 2, byte 3")
answer(Headers, "a\n\"x", true, comma()) == "1\ta\n"
```

## Statystyki

`stats` pomija komórki, które nie są liczbami. Wynik to jeden wiersz CSV pod nagłówkiem.

```sowa
answer(Stats(column: "n"), "n\n2\nbrak\n4\n", true, comma())
  == "count,sum,min,max,mean,stddev\n2,6.0,2.0,4.0,3.0,1.0\n"
answer(Stats(column: "2"), "a,1\nb,\"3\"\n", false, comma())
  == "count,sum,min,max,mean,stddev\n2,4.0,1.0,3.0,2.0,1.0\n"
```

Zwykłe dodawanie gubi małe liczby przy dużych: `1e16 + 1` to dla komputera znowu `1e16`. Dlatego {stats_line} zbiera zgubione cyfry osobno (suma Neumaiera), a odchylenie liczy od pierwszej wartości (sposób Welforda). Oryginał robi tak samo, więc zgadzają się też ostatnie cyfry.

```sowa
stats_line([10000000000000000.0, 1.0, -10000000000000000.0]) == "3,1.0,-1e16,1e16,0.3333333333333333,8164965809277260.0"
stats_line([1.0, 10000000000000000.0, -10000000000000000.0]) == "3,1.0,-1e16,1e16,0.3333333333333333,8164965809277260.0"
stats_line([7.0]) == "1,7.0,7.0,7.0,7.0,0.0"
stats_line([5.0, 1.0, 9.0, 2.0]) == "4,17.0,1.0,9.0,4.25,3.112474899497183"
```
