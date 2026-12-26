fn main(terminal: Terminal, files: Files)
  args = terminal.args()
  var tryb = ""
  if len(args) > 0
    tryb = at(args, 0)
  if tryb == "raport"
    raport(terminal, files)
  else if tryb == "bajty"
    bajty(terminal, files)
  else if tryb == "pliki"
    terminal.write(przepisz(files, 3000) + "\n")
    terminal.write(dubluj(files) + "\n")
    terminal.write(dlugie(files, 100000) + "\n")
  else if tryb == "utf8"
    zly_utf8(terminal, files)
  else if tryb == "warunek"
    warunki(terminal)
  else if tryb == "wyjscie"
    wyjscie(terminal)
  else if tryb == "zakres"
    zakres(terminal, parse_int(at(args, 1)) as Int or 0)
  else if tryb == "json"
    for line in terminal.lines()
      terminal.write(sklad(line) + "\n")
      terminal.write(to_json(line as Sklad) + "\n")
  else
    terminal.write_error("nieznany tryb [" + tryb + "]\n")
    terminal.exit(2)

// Liczy słowa z wejścia, zapisuje raport jako JSON i czyta go z powrotem.
fn raport(terminal: Terminal, files: Files)
  var m = empty_map()
  var ceny = empty_map()
  var n = 0
  for line in terminal.lines()
    n = n + 1
    a = files.append("log.txt", to_string(n) + ": " + line + "\n")
    match a
      FileSaved => terminal.write_error("+")
      FileError => terminal.write_error("-")
    for w in split(line, " ")
      if w != ""
        m = put(m, w, (get(m, w) as Int or 0) + 1)
        ceny = put(ceny, w, (get(ceny, w) as List<Float> or []) + [to_float(len(w)) / 2])
  s = Sklad(stany: m, ceny: ceny, razem: n, udzial: n)
  j = to_json(s)
  terminal.write(j + "\n")
  w = files.write("out/raport.json", j)
  match w
    FileSaved => terminal.write("zapisane\n")
    FileError => terminal.write("błąd zapisu\n")
  r = files.read("out/raport.json") as String or "brak"
  z = r as Sklad
  terminal.write(to_string(z == s) + " " + to_string(to_json(z) == j) + "\n")
  terminal.write(to_string(z.stany) + "\n")
  terminal.write(to_string(files.lines("log.txt") as List<String> or []) + "\n")
  terminal.write(to_string(files.list(".") as List<String> or []) + "\n")

fn bajty(terminal: Terminal, files: Files)
  b = terminal.read_bytes()
  terminal.write(to_string(len(b)) + " " + to_string(adler(b)) + " " + to_string(fnv(b)) + " " + opis(b) + "\n")
  terminal.write_bytes(odwroc(b) + bytes([10]))
  w = files.write_bytes("b.bin", b + odwroc(b))
  match w
    FileSaved => terminal.write("zapisane\n")
    FileError => terminal.write("błąd zapisu\n")
  c = files.read_bytes("b.bin") as Bytes or bytes([])
  terminal.write(to_hex(c) + " " + to_string(c == b + odwroc(b)) + "\n")
  terminal.write_bytes(c)

fn zly_utf8(terminal: Terminal, files: Files)
  w = files.write_bytes("z.txt", to_bytes("raz\r\ndwa\n") + bytes([195, 40, 10]) + to_bytes("cztery\n"))
  terminal.write(to_string(w is FileSaved) + "\n")
  terminal.write_error("przed pętlą\n")
  match wypisz(terminal, files, "z.txt")
    FileSaved => terminal.write("po pętli\n")
    FileError => terminal.write("błąd\n")

fn wypisz(terminal: Terminal, files: Files, path: String) -> FileSaved | FileError
  for line in try files.lines(path)
    terminal.write("wiersz " + line + "\n")
  return FileSaved

// Każda liczba z wejścia musi być udziałem; pierwsza zła kończy program.
fn warunki(terminal: Terminal)
  var m = empty_map()
  for line in terminal.lines()
    x = to_float(parse_int(line) as Int or 0) / 100
    m = put(m, line, x)
    terminal.write(line + " " + to_string(scisle(x)) + " " + to_string(len(m)) + "\n")
    terminal.write_error(to_string(m) + "\n")

fn scisle(x: Udzial) -> Float
  return x * 100

fn wyjscie(terminal: Terminal)
  var m = empty_map()
  for line in terminal.lines()
    m = put(m, line, (get(m, line) as Int or 0) + 1)
    terminal.write(line + " ")
    terminal.write_error(to_string(len(m)) + "\n")
    if len(m) == 3
      terminal.write(to_string(m) + "\n")
      terminal.exit(3)
  terminal.write(to_string(m) + "\n")

// Kończy się błędem w środku: przesunięcie poza Int albo bajt 256, zależnie od argumentu.
fn zakres(terminal: Terminal, od: Int)
  var i = 250
  var acc = bytes([])
  while i < 260
    terminal.write(to_string(shift_left(1, i - od)) + " ")
    acc = acc + bytes([i])
    terminal.write(to_hex(acc) + "\n")
    i = i + 1

fn sklad(s: String) -> String
  pusty = Sklad(stany: put(empty_map(), "?", 0), ceny: empty_map(), razem: 0, udzial: 0)
  x = s as Sklad or pusty
  if has_key(x.stany, "?")
    return "zły"
  return to_json(x)

fn drzewo(s: String) -> String
  d = s as Drzewo
  var suma = 0.0
  for k in d.kwoty
    suma = suma + to_float(floor(k / 2))
  return to_json(d) + " " + to_string(at(d.kwoty, 0) / 2) + " " + to_string((get(d.wagi, "k") as Float or 0.0) / 2)

fn kopie(n: Int) -> String
  var a = put(empty_map(), "start", 0)
  b = a
  lista = [a]
  var i = 0
  while i < n
    a = put(a, "k" + to_string(i), i)
    i = i + 1
  r = to_string(b) + " " + to_string(len(a)) + " " + to_string(a)
  c = zmien(at(lista, 0))
  return r + " " + to_string(c)

fn zmien(m: Map<String, Int>) -> Map<String, Int>
  var k = m
  k = put(k, "start", 100)
  return k

fn usuwanie(slowa: List<String>) -> String
  var m = empty_map()
  for s in slowa
    m = put(m, s, (get(m, s) as Int or 0) + 1)
  przed = m
  for k in keys(m)
    if (get(m, k) as Int or 0) < 2
      m = drop_key(m, k)
  var r = empty_map()
  for k in sort_by(keys(m), x => x)
    r = put(r, k, get(m, k) as Int or 0)
  return to_string(przed) + " " + to_string(m) + " " + to_string(r)

fn mapa_map(slowa: List<String>) -> String
  var m = empty_map()
  for s in slowa
    litera = at(split(s, ""), 0)
    wnetrze = get(m, litera) as Map<String, Int> or empty_map()
    m = put(m, litera, put(wnetrze, s, (get(wnetrze, s) as Int or 0) + 1))
  return to_string(m)

fn niepusta(n: Int) -> String
  var m = empty_map()
  var i = 0
  while i < n
    m = put(m, to_string(i), i)
    i = i + 1
  pusta = put(empty_map(), "brak", 1)
  x = m as Niepusta or pusta
  if has_key(x, "brak")
    return "pusta"
  return to_string(len(x))

fn udzial(x: Float) -> Float
  return x as Udzial or 0.5

fn sig(b: Bytes) -> String
  s = b as Sig or bytes([0, 0, 0, 0])
  if s == bytes([0, 0, 0, 0])
    return "zły"
  return to_hex(s)

fn srednia(xs: List<Float>) -> Float
  if not_empty(xs) == false
    return -1
  return sum(xs) / len(xs)

fn not_empty(xs: List<Float>) -> Bool
  return len(xs as Proby or [-1.0]) > 0 && at(xs as Proby or [-1.0], 0) != -1.0

fn liczby() -> String
  xs = [0.1, 0.2]
  pusta = []
  a = to_string(0.0 * -1.0) + " " + to_string(-0.0) + " " + to_string(round(1.005, 2))
  b = " " + to_string(round(-2.5, 0)) + " " + to_string(round(2.5, 0)) + " " + to_string(0.1 + 0.2)
  c = " " + to_string(sum(xs)) + " " + to_string(sum(pusta)) + " " + to_string(sum(pusta) * 1.5)
  return a + b + c + " " + to_string(sum([1, 2.5, 3]))

fn porownania(n: Int) -> String
  f = to_float(9007199254740991)
  a = to_string(9007199254740991 == f)
  b = to_string(f < 9007199254740990)
  return a + " " + b + " " + to_string(9007199254740990 < f)

fn pol(x: Float) -> Float
  return x / 2

fn jako_float(n: Int) -> Float
  return n

type Punkt
  w: Float

fn na_granicach(n: Int) -> String
  p = Punkt(w: n)
  lista = [1.0] + [to_float(n)]
  m = put(put(empty_map(), "a", 0.5), "a", to_float(n))
  v = get(m, "a") as Float or 0.0
  h = put(put(empty_map(), "a", 0.5), "b", to_float(n))
  var s = 0.0
  for y in values(h)
    s = s + y / 2
  a = to_string(p.w / 2) + " " + to_string(pol(n)) + " " + to_string(jako_float(n) / 2)
  return a + " " + to_string(at(lista, 1) / 2) + " " + to_string(v / 2) + " " + to_string(s)

fn grupy(xs: List<Float>) -> String
  g = group_by(xs, x => floor(x))
  return to_string(sort_by(xs, x => x)) + " " + to_string(distinct(xs)) + " " + to_string(g)

fn kolory(xs: List<Int>) -> String
  g = group_by(xs, x => kolor(x))
  var m = empty_map()
  for k in keys(g)
    m = put(m, k, len(get(g, k) as List<Int> or []))
  return to_string(m)

fn kolor(x: Int) -> Kolor
  if x % 2 == 0
    return Czerwony
  return Zielony

fn adler(b: Bytes) -> Int
  var a = 1
  var s = 0
  var i = 0
  while i < len(b)
    a = (a + at(b, i)) % 65521
    s = (s + a) % 65521
    i = i + 1
  return bit_or(shift_left(s, 16), a)

// FNV-1a 32-bitowe; mnożenie przez 16777619 = 2^24 + 403 rozłożone, żeby nie wyjść poza Int.
fn fnv(b: Bytes) -> Int
  var h = 2166136261
  var i = 0
  while i < len(b)
    x = bit_xor(h, at(b, i))
    h = bit_and(x * 403 + shift_left(bit_and(x, 255), 24), 4294967295)
    i = i + 1
  return h

fn opis(b: Bytes) -> String
  napis = to_text(b) as String or "nie tekst"
  var pierwszy_bajt = -1
  if len(b) > 0
    pierwszy_bajt = at(b, 0)
  return to_hex(b) + " " + napis + " " + to_string(len(b)) + " " + to_string(pierwszy_bajt)

fn paczki(nazwa: String) -> String
  p = Paczka(nazwa: nazwa, dane: bytes([]), podpis: bytes([0, 0, 0, 1]))
  q = p with dane: p.dane + p.podpis
  rowne = to_string(p == q) + " " + to_string((q with dane: bytes([])) == p)
  lista = to_string([p.podpis, q.dane] == [bytes([0, 0, 0, 1]), q.podpis])
  dl = [p, q].map(x => len(x.dane))
  return rowne + " " + lista + " " + to_string(dl) + " " + to_string(p)

fn z_pliku(files: Files, tresc: String) -> String
  w = files.write("d.txt", tresc)
  if w is not FileSaved
    return "błąd"
  var m = empty_map()
  match licz(files, "d.txt")
    FileSaved => m = empty_map()
    FileError => return "błąd odczytu"
  for line in files.lines("d.txt") as List<String> or []
    for s in split(line, " ")
      if s != ""
        m = put(m, s, (get(m, s) as Int or 0) + 1)
  pary = keys(m).map(k => k + "=" + to_string(get(m, k) as Int or 0))
  raport = join(pary, " ")
  w2 = files.write("r.txt", raport)
  wrocil = files.read("r.txt") as String or "?"
  return raport + " " + to_string(w2 is FileSaved && wrocil == raport)

fn licz(files: Files, path: String) -> FileSaved | FileError
  for line in try files.lines(path)
    if line == "\t"
      return FileRefused
  return FileSaved

fn wiersze(files: Files, tresc: String) -> String
  w = files.write("w.txt", tresc)
  var xs = []
  for line in files.lines("w.txt") as List<String> or ["brak"]
    xs = xs + [line]
  return to_string(len(xs)) + " " + to_string(xs)

fn dlugie(files: Files, n: Int) -> String
  var s = ""
  var i = 0
  while i < n
    s = s + "x"
    i = i + 1
  w = files.write("dl.txt", "a\r\n" + s + "\r\nkoniec")
  xs = files.lines("dl.txt") as List<String> or []
  return to_string(len(xs)) + " " + to_string(len(at(xs, 1))) + " " + to_string(len(at(xs, 1)) + len(at(xs, 0))) + " " + at(xs, 2)

fn pierwszy(files: Files, tresc: String) -> String
  w = files.write("p.txt", tresc)
  return pierwszy_wiersz(files, "p.txt") as String or "brak"

fn pierwszy_wiersz(files: Files, path: String) -> String | NoKey | FileError
  for line in try files.lines(path)
    if line != ""
      return line
  return NoKey

// Zapis, dopisanie, usunięcie i nowy plik w czasie pętli po jego wierszach: pętla widzi stare.
fn przepisz(files: Files, n: Int) -> String
  var t = ""
  var i = 0
  while i < n
    t = t + to_string(i) + "\n"
    i = i + 1
  w = files.write("a.txt", t)
  wynik = petla_z_zapisem(files) as String or "błąd"
  return wynik + " " + to_string(files.lines("a.txt") as List<String> or [])

fn petla_z_zapisem(files: Files) -> String | FileError
  var n = 0
  var suma = 0
  for line in try files.lines("a.txt")
    match zmien_plik(files, n)
      FileSaved => n = n + 1
      FileError => return FileRefused
    suma = suma + (parse_int(line) as Int or 1000000000)
  return to_string(n) + " " + to_string(suma)

fn zmien_plik(files: Files, n: Int) -> FileSaved | FileError
  if n == 0
    return files.write("a.txt", "nowe\n")
  else if n == 1
    return files.append("a.txt", "dopisane\n")
  else if n == 2
    return files.remove("a.txt")
  else if n == 3
    return files.write("a.txt", "trzecie\n")
  return FileSaved

fn dubluj(files: Files) -> String
  w = files.write("log", "a\nb\n")
  n = dubluj_petla(files) as Int or -1
  return to_string(n) + " " + join(files.lines("log") as List<String> or [], "|")

fn dubluj_petla(files: Files) -> Int | FileError
  var n = 0
  for line in try files.lines("log")
    for inner in try files.lines("log")
      a = files.append("log", line + inner + "\n")
      match a
        FileSaved => n = n + 1
        FileError => return FileRefused
  return n

fn suma(m: Map<String, Int>) -> Int
  var s = 0
  for v in values(m)
    s = s + v
  return s

fn odwroc(b: Bytes) -> Bytes
  var r = bytes([])
  var i = len(b) - 1
  while i >= 0
    r = r + bytes([at(b, i)])
    i = i - 1
  return r

fn czesc(w: Udzial, v: Float) -> Float
  return v * w

fn pola() -> String
  p = Stan(m: put(empty_map(), "a", 1), xs: [5], n: 0)
  q = p
  p2 = p with m: put(p.m, "z", ile_w_stanie(p)), xs: p.xs.map(x => x * 10 + ile_w_stanie(p)), n: len(p.m)
  r = q with m: drop_key(q.m, "a"), n: ile_w_stanie(q)
  return to_string(q) + " " + to_string(p2) + " " + to_string(r)

fn w_petli(n: Int) -> String
  var p = Stan(m: empty_map(), xs: [], n: 0)
  var kopie = [p]
  var i = 0
  while i < n
    k = to_string(i % 2)
    p = p with m: put(p.m, k, (get(p.m, k) as Int or 0) + 1), n: ile_w_stanie(p)
    p = p with xs: p.xs + [len(p.m)]
    kopie = kopie + [p]
    i = i + 1
  return to_string(kopie)

fn ile_w_stanie(s: Stan) -> Int
  return len(s.m) + len(s.xs)

fn obce() -> String
  a = Stan(m: put(empty_map(), "k", 1), xs: [2], n: 3)
  b = Stan(m: empty_map(), xs: [], n: 0)
  c = b with m: put(a.m, "c", len(a.m))
  d = b with m: put(c.m, "d", (get(c.m, "k") as Int or 0) + len(c.m))
  return to_string(d)

fn kolejna(tekst: String) -> Int | NotANumber
  n = try parse_int(tekst)
  return n + 1

fn maly(tekst: String) -> Maly | NotANumber | ZaDuzy
  return try parse_int(tekst) as Maly or ZaDuzy

fn dwa_razy(tekst: String) -> Money | NotANumber
  return try parse_money(tekst) + try parse_money(tekst)

fn polowa(tekst: String) -> Float | NotANumber
  return try parse_float(tekst) / 2

fn okrzyk(b: Bytes) -> String | NotText
  return try to_text(b) + "!"

fn dwa_z_klucza(m: Map<String, Int>, k: String) -> Int | NoKey
  return 2 * try get(m, k)

fn id_z_klucza(m: Map<String, Id>, k: String) -> String | NoKey
  match try get(m, k)
    Int n => return "liczba " + to_string(n)
    String s => return "napis " + s

fn suma_liczb(teksty: List<String>) -> Int | NotANumber
  var suma = 0
  for t in teksty
    suma = suma + try parse_int(t)
  return suma

fn wiersz(linia: String) -> Wiersz | NotANumber | BezZnaku
  czesci = split(linia, "=")
  if len(czesci) != 2
    return BezZnaku
  return Wiersz(nazwa: at(czesci, 0), n: try parse_int(at(czesci, 1)))
