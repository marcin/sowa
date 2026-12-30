fn rounded(price: Money(α >= 0), pct: Percent) -> Money
  return price - round(price * pct / 100, 2)

fn half(price: Money) -> Money
  return price * 0.5

fn third(x: Money) -> Money
  return x / 3

fn split(n: Int, parts: Int) -> Int
  return n / parts

fn rest(x: Int, n: Int(α != 0)) -> Int
  return x % n

fn line_net(line: Line, discount: Percent) -> Money
  return round(line.unit * line.quantity * (100 - discount) / 100, 2)

fn square(x: Money) -> Money
  return x * x

fn huge(x: Int, y: Int) -> Int
  return x * 1000000000 + y

fn is_sent(s: Status) -> Bool
  match s
    Sent => return true
    Draft => return false
    Paid => return false

fn is_fine(o: Odd) -> Bool
  return o == Fine

fn first(xs: List<Nothing>) -> Int
  match xs
    [] => return 0
    [x] => return x
    _ => return 1

fn is_money(x: Int | Money) -> Bool
  return x is Money

fn total(xs: List<Money(α >= 0)>, n: Int(α == 1), m: Int(α == 2)) -> Money | Int
  return (sum(xs) + n) / m

fn halves(xs: List<Int>) -> List<Int>
  return xs.map(x => 1 / 2)

fn half_prices(xs: List<Int>) -> List<Money>
  return xs.map(x => 1 / 2)

fn pick(xs: List<Int>, i: Int) -> Int
  return at(xs, i)

fn others(xs: List<Int>) -> Int
  some = xs.filter(x => x != 0)
  return sum(some.map(x => sum(some.filter(y => y != x))))

fn above(xs: List<Int(α >= 0)>, x: Int) -> Int
  return sum(xs) + x

fn below(a: Money, b: Money(α > a)) -> Money
  return a / 3

fn minus(a: Int, b: Int) -> Int
  return a - b

fn types(n: Int, s: String, xs: List<Int>, m: Map<String, Int>, line: Line) -> Int
  return n

fn more(line: Line, n: Int) -> Line
  return line with quantity: n

fn label(n: Int) -> String
  return to_string(n)

fn never(x: Nothing) -> Int
  return x

fn tiny(x: Money) -> Money
  return x

fn negated(xs: List<Int(α > 0)>) -> Int
  f = x => 0 - x
  return sum(xs.map(f))

fn inverses(xs: List<Int>) -> Int
  f = x => 1 / x
  return len(xs.map(f)) - len(xs)

fn same_name(xss: List<List<Int>>) -> Bool
  var k = 0
  if len(xss) >= 0
    y = 0
    k = y
  return xss.map(r => r.map(y => y)) != xss.map(r => r.map(y => 0)) || k == 1

fn blocks(xss: List<List<Int>>) -> Bool
  a = xss.map(r => r.map(x =>
    return x))
  b = xss.map(r => r.map(x =>
    return 0))
  return a == b

fn as_float(v: Float | NoValue, n: Int) -> Bool
  return (v as Float or n) is Int

fn as_money(x: Int | Money) -> Bool
  match x
    Money m => return m is Int
    Int n => return false

fn all_below(xs: List<Int>, n: Int) -> Bool
  return xs is List<Int(α < n)>

fn read_twice(text: String) -> Int
  var n = 1000
  a = text as Range(α.size < n) or return 1
  n = a.size
  b = text as Range(α.size < n)
  return 1

fn no_return(x: Int | NoValue) -> Int
  n = x as Int or
    m = 1
  return 1

fn reverse(xs: List<Int>) -> List<Int>
  for x in xs
    return [x]
  return xs

fn only(xs: List<Money(α > 0)> | List<Int>) -> Money
  match xs
    [x] => return x / 2 * 2
    _ => return 0

fn only_one(x: Int(α < 0)) -> Money
  return only([x])

// Pętli i rekurencji dowód nie rozwija, więc te prawdziwe twierdzenia też są błędem.
fn count(n: Int(α >= 0 && α <= 50)) -> Int
  proof count(n) == n
  var i = 0
  while i < n
    i = i + 1
  return i

fn down(n: Int(α >= 0 && α <= 50)) -> Int
  proof down(n) == 0
  if n == 0
    return 0
  return down(n - 1)

fn read_list(text: String) -> Int
  return len(text as List<Int> or [])

fn read_map(text: String) -> Int
  return len(text as Map<String, Int> or empty_map())
