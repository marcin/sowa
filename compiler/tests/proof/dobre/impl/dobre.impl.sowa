fn apply_discount(price: Money(α >= 0), pct: Percent) -> Money(α <= price)
  return price - price * pct / 100

fn discounted(price: Cents, pct: Percent) -> Money
  return price - round(price * pct / 100, 2)

fn line_net(line: Line, discount: Percent) -> Money
  return round(line.unit * line.quantity * (100 - discount) / 100, 2)

fn total(lines: List<Line>, discount: Percent) -> Money
  return sum(lines.map(line => line_net(line, discount)))

fn totals(net: Cents, vat: Cents) -> Totals
  return Sum(net: net, vat: vat, gross: net + vat)

fn half(price: Money) -> Money
  return price * 0.5

fn digit(n: Int(α >= 0 && α <= 999999999)) -> Int
  return n % 10

fn whole(value: Money(α >= 0 && α <= 999999999)) -> Int
  return floor(round(value, 2))

fn clamp(x: Int, lo: Int, hi: Int(α >= lo)) -> Int
  if x < lo
    return lo
  if x > hi
    return hi
  return x

fn square(x: Int) -> Int
  return x * x

fn status_name(s: Status) -> String
  match s
    Draft => return "szkic"
    Sent => return "wysłana"
    Paid p => return "zapłacona " + to_string(p.day)

fn code(s: Status) -> Int(α >= 1 && α <= 3)
  match s
    Draft => return 1
    Sent => return 2
    Paid => return 3

fn status(n: Int) -> Status
  if n == 1
    return Draft
  if n == 2
    return Sent
  return Paid(day: 1)

fn is_sent(s: Status) -> Bool
  return s != Draft

fn is_money(x: Int | Money) -> Bool
  return x is Money

fn mean(xs: List<Money(α >= 0)>) -> Money
  return (sum(xs) + 1) / 2

fn first(xs: List<Int>) -> Int
  if xs == []
    return 0
  return at(xs, 0)

fn picked(xs: List<Percent>, x: Percent) -> List<Percent>
  return xs + [x]

fn count_of(m: Map<String, Percent>, name: String) -> Int
  return get(m, name) as Int or 0

fn more(line: Line, n: Int(α > 0)) -> Line
  return line with quantity: n

fn below(xs: List<Int>, n: Int) -> List<Int(α < n)>
  return xs.filter(x => x < n)

fn all_below(xs: List<Int>, n: Int) -> Bool
  limit = n
  return xs is List<Int(α < limit)>

fn doubled(xs: List<Int>) -> List<Int>
  return xs.map(x => 2 * x)
