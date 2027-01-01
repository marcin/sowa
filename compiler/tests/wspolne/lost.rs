// Błąd, który jest rekordem (`type NoStock` z polami), a nie wariantem. Linia z błędem kończy się komentarzem
// `// błąd: fragment & fragment`. Korzystają z tego bledy.rs i kompilator_w_sowie.rs.

pub const WRONG: &str = r#"type NoStock
  left: Int

type Empty = NoStock(value.left == 0)

type Gone = NoStock

type Item
  name: String

type Missing
  name: String

type Found = Item | Missing

type Box
  n: Int

fn take(n: Int) -> Int | NoStock
  if n > 1
    return NoStock(left: n)
  return n

fn empty(n: Int) -> Int | Empty
  if n > 1
    return NoStock(left: 0)
  return n

fn gone(n: Int) -> Int | Gone
  return take(n)

fn many(n: Int) -> List<Int> | NoStock
  if n > 1
    return NoStock(left: n)
  return [n]

fn load(name: String) -> Item | Missing
  if name == ""
    return Missing(name: name)
  return Item(name: name)

fn find(name: String) -> Found
  if name == ""
    return Missing(name: name)
  return Item(name: name)

fn twice(n: Int) -> Int
  return n * 2

fn label(item: Item) -> String
  return item.name

fn ignored(n: Int) -> Int
  take(n) // błąd: take może się nie udać, a wynik ginie: napisz `try` przed wywołaniem albo obsłuż NoStock
  load("a") // błąd: load może się nie udać, a wynik ginie: napisz `try` przed wywołaniem albo obsłuż Missing
  empty(n) // błąd: empty może się nie udać, a wynik ginie: napisz `try` przed wywołaniem albo obsłuż Empty
  gone(n) // błąd: gone może się nie udać, a wynik ginie: napisz `try` przed wywołaniem albo obsłuż Gone
  find("a") // błąd: wynik find ginie, a może to być Item | Missing: obsłuż go przez `match`
  return n

fn in_sum(n: Int) -> Int
  return 1 + take(n) // błąd: + dostaje Int | NoStock & obsłuż NoStock

fn in_narrow_sum(n: Int) -> Int
  return 1 + empty(n) // błąd: + dostaje Int | Empty & obsłuż Empty

fn in_renamed_sum(n: Int) -> Int
  return 1 + gone(n) // błąd: + dostaje Int | Gone & obsłuż Gone

fn in_argument(n: Int) -> Int
  return twice(take(n)) // błąd: twice: parametr n dostaje Int | NoStock & obsłuż NoStock

fn in_record_argument(name: String) -> String
  return label(load(name)) // błąd: label: parametr item dostaje Item | Missing & obsłuż Missing

fn in_field(n: Int) -> Box
  return Box(n: take(n)) // błąd: dostaje Int | NoStock & obsłuż NoStock

fn in_loop(n: Int) -> Int
  var sum = 0
  for x in many(n) // błąd: List<Int> | NoStock & obsłuż NoStock
    sum = sum + x
  return sum

fn in_result(n: Int) -> Int
  return take(n) // błąd: NoStock
"#;

pub const RIGHT: &str = r#"type NoStock
  left: Int

type Empty = NoStock(value.left == 0)

type Gone = NoStock

type Id = Int | String

type Name = String

type Price
  amount: Int

fn take(n: Int) -> Int | NoStock
  if n > 1
    return NoStock(left: n)
  return n

fn price(n: Int) -> Price
  return Price(amount: n)

fn id(n: Int) -> Id
  if n > 1
    return "a"
  return n

fn named(n: Int) -> Int | Name
  return n

fn renamed(n: Int) -> Int | Gone
  return take(n)

fn passed(n: Int) -> Int | NoStock
  try take(n)
  price(n)
  id(n)
  named(n)
  return renamed(n)

fn handled(n: Int) -> Int
  match take(n)
    Int x => return x
    NoStock e => return e.left

fn replaced(n: Int) -> Int
  return 1 + (take(n) as Int or 0)

fn empty(n: Int) -> Int | Empty
  if n > 1
    return NoStock(left: 0)
  return n

fn widened(n: Int) -> Int | NoStock
  return empty(n)

fn either(n: Int) -> Money | Int
  if n > 1
    return 2.5
  return n

fn compared(n: Int) -> Bool
  either(n)
  return either(n) > 0
"#;
