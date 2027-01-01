// Nieznane pola, złe argumenty funkcji tekstowych i złe warunki w typach. Linia z błędem kończy się
// komentarzem `// błąd: fragment & fragment`. Korzystają z tego bledy.rs i kompilator_w_sowie.rs.

pub const WRONG: &str = r#"type Person
  name: String
  born: Date
type Team
  size: Int
  members: List<Person>
type Names = List<String>
type Shape = Circle(r: Int) | Rect(width: Int, height: Int) | Dot

fn on_records(p: Person, t: Team, now: DateTime) -> Bool
  a1 = p.nam // błąd: Person nie ma pola nam; dostępne: name, born
  a2 = p.born.moth // błąd: Date nie ma pola moth; dostępne: year, month, day
  a3 = now.hours // błąd: DateTime nie ma pola hours; dostępne: year, month, day, hour, minute, second
  a4 = t.members.length // błąd: List<Person> nie ma pola length; długość daje len(t.members)
  a5 = at(t.members, 0).surname // błąd: Person nie ma pola surname; dostępne: name, born
  a6 = t.members.map(m => m.nam) // błąd: Person nie ma pola nam
  a7 = (t with size: 1).sise // błąd: Team nie ma pola sise; dostępne: size, members
  a8 = Person(name: "a", born: p.born).age // błąd: Person nie ma pola age
  return true

fn on_values(s: String, n: Int, names: Names, m: Map<String, Int>, b: Bytes) -> Bool
  a1 = s.length // błąd: String nie ma pola length; długość daje len(s)
  a2 = s.trim // błąd: String nie ma pola trim; to funkcja: trim(s)
  a3 = s.twice // błąd: String nie ma pola twice; to funkcja: twice(s)
  a4 = names.count // błąd: nie ma pola count; długość daje len(names)
  a5 = m.size // błąd: Map<String, Int> nie ma pola size; długość daje len(m)
  a6 = b.size // błąd: Bytes nie ma pola size; długość daje len(b)
  a7 = n.value // błąd: Int nie ma pola value
  a8 = (n > 1).value // błąd: Bool nie ma pola value
  return true

fn on_unions(s: Shape, p: Person | NotANumber, r: Int | NotANumber) -> Bool
  a1 = s.diameter // błąd: Shape nie ma pola diameter; dostępne: r, width, height
  a2 = p.surname // błąd: Person | NotANumber nie ma pola surname; dostępne: name, born
  a3 = r.value // błąd: Int | NotANumber nie ma pola value
  match s
    Circle c => return c.width == 1 // błąd: Circle nie ma pola width; dostępne: r
    Dot d => return d.r == 1 // błąd: Dot nie ma pola r
    _ => return true

fn twice(s: String) -> String
  return s + s

fn texts(n: Int, k: Money, x: Float, d: Date, s: String, xs: List<Int>, m: Map<String, Int>, b: Bytes) -> Bool
  a1 = trim(n) // błąd: trim bierze String, a dostaje Int; tekst robi to_string(x)
  a2 = lower(k) // błąd: lower bierze String, a dostaje Money; tekst robi to_string(x)
  a3 = upper(x) // błąd: upper bierze String, a dostaje Float; tekst robi to_string(x)
  a4 = chars(d) // błąd: chars bierze String, a dostaje Date; tekst robi to_string(x)
  a5 = segments(xs) // błąd: segments bierze String, a dostaje List
  a6 = only_digits(true) // błąd: only_digits bierze String, a dostaje Bool; tekst robi to_string(x)
  a7 = nip_checksum_ok(n) // błąd: nip_checksum_ok bierze String, a dostaje Int
  a8 = valid_email(m) // błąd: valid_email bierze String, a dostaje Map
  a9 = parse_int(n) // błąd: parse_int bierze String, a dostaje Int
  b1 = parse_money(k) // błąd: parse_money bierze String, a dostaje Money
  b2 = starts_with(n, "1") // błąd: starts_with bierze String, a dostaje Int
  b3 = starts_with(s, 1) // błąd: starts_with bierze String, a dostaje Int
  b4 = drop_prefix(s, xs) // błąd: drop_prefix bierze String, a dostaje List
  b5 = remove(s, 1) // błąd: remove bierze String, a dostaje Int
  b6 = split(b, ",") // błąd: split bierze String, a dostaje Bytes
  b7 = matches(n, "[0-9]+") // błąd: matches bierze String, a dostaje Int
  b8 = pad_left(n, 3, "0") // błąd: pad_left bierze String, a dostaje Int; tekst robi to_string(x)
  b9 = pad_left(s, "3", "0") // błąd: pad_left bierze Int, a dostaje String
  c1 = pad_left(s, 3, 0) // błąd: pad_left bierze String, a dostaje Int
  c2 = char("a") // błąd: char bierze Int, a dostaje String
  c3 = trim(parse_int(s)) // błąd: trim
  c4 = parse_ints(n) // błąd: parse_ints bierze String, a dostaje Int
  return true

fn searches(s: String, xs: List<Int>, names: Names, m: Map<String, Int>, b: Bytes) -> Bool
  a1 = contains(3, 3) // błąd: contains bierze List albo String, a dostaje Int
  a2 = contains(m, "a") // błąd: contains bierze List albo String, a dostaje Map; czy klucz jest w słowniku, sprawdza has_key(m, k)
  a3 = contains(b, 1) // błąd: contains bierze List albo String, a dostaje Bytes; bajt o numerze i daje at(b, i)
  a4 = contains(xs, "a") // błąd: contains szuka Int w List<Int>, a dostaje String
  a5 = contains(names, 1) // błąd: contains szuka String w Names, a dostaje Int
  a6 = contains(s, 1) // błąd: contains szuka String w String, a dostaje Int
  a7 = join(s, ",") // błąd: join bierze List, a dostaje String
  a8 = join(xs, ",") // błąd: join bierze listę String, a dostaje List<Int> (element Int)
  a9 = join(names, 1) // błąd: join bierze String, a dostaje Int
  b1 = join(m, ",") // błąd: join bierze List, a dostaje Map; join działa tylko na liście; listę daje keys(m) albo values(m)
  b2 = join(b, ",") // błąd: join bierze List, a dostaje Bytes; join działa tylko na liście; tekst z bajtów daje to_text(b)
  return true

type Short = String(value.length < 5) // błąd: String nie ma pola length; długość daje len(value)
type Even = Int(value % 2) // błąd: warunek typu musi być Bool, a jest Int
type Named = Good(name: String(value == 3)) // błąd: == nie działa na String i Int
type Span
  from: Int(value > "a") // błąd: > nie działa na Int i String
  word: String(trim(len(value)) == value) // błąd: trim bierze String, a dostaje Int
  low: Int(min(value, "a") > 3) // błąd: min bierze Int albo Money albo Float, a dostaje String

fn first(xs: List<Int(value.x > 0)>) -> Int(value > "a") // błąd: Int nie ma pola x & > nie działa na Int i String
  n = at(xs, 0) as Int(value < len(1)) or 0 // błąd: len bierze String albo List albo Map albo Bytes, a dostaje Int
  if n is Int(value && true) // błąd: && łączy wartości Bool, a dostaje Int
    return 1
  return n
"#;

// Checker nie śledzi, co już sprawdziło `is`, więc pole jednej z możliwości unii nie jest błędem.
pub const RIGHT: &str = r#"type Shape = Circle(r: Int) | Rect(width: Int, height: Int) | Dot
type Person
  name: String
  born: Date
type Names = List<String>
type Word = String(len(trim(value)) > 0 && not contains(value, " "))
type Span
  from: Int(value >= 0)
  to: Int
type Long = Span(value.to - value.from > 10)

fn on_union(s: Shape, p: Person | NotANumber) -> Int
  if p is not Person
    return 0
  if s is Circle
    return s.r + p.born.year
  return len(p.name)

fn generic(xs: List<Person>, limit: Int) -> Int
  var all = []
  for x in xs
    all = all + [x]
  small = limit as Int(value < limit + 1) or 0
  return len(all.map(x => x.name)) + small + at(all, 0).born.day

fn texts(names: Names, prices: List<Money>, shapes: List<Shape>, words: List<Word>) -> Bool
  label = join(names, ", ") + join(words, trim(" ")) + pad_left(at(words, 0), 3, "0")
  return contains(prices, 1) || contains(names, at(words, 0)) || contains(shapes, Dot) || contains(label, "a")

fn span(s: Long, n: Int(value > s.from)) -> Int(value <= n)
  return n - 1
"#;
