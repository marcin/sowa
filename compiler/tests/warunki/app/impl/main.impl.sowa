fn main(terminal: Terminal, db: Db)
  terminal.write(to_string(lib.next(saved(1, db))))

fn rebate(price: Money(α >= 0), pct: Percent) -> Money(α <= price)
  return price - price * pct / 100

fn between(lo: Int, hi: Int(α > lo)) -> Int(α > lo && α <= hi)
  return hi - (hi - lo - 1) / 2

fn answer() -> Int(α == 42)
  return 42

fn totals(net: Money, vat: Money) -> Totals(α.gross == α.net + α.vat)
  return Totals(net: net, vat: vat, gross: net + vat)

fn mixed(p: Int, r: Int, i: Int, x: Map<String, Int>) -> Int(α >= p)
  if r > i
    return p + len(x)
  return p

fn depth(t: Tree) -> Int(α >= 1)
  match t
    Leaf => return 1
    Node n =>
      left = depth(n.left)
      right = depth(n.right)
      if left > right
        return left + 1
      return right + 1

fn comments(c: Comment) -> Int(α >= 1)
  var n = 1
  for x in c.replies + c.quotes + c.links
    n = n + comments(x)
  return n

fn size(e: Expr) -> Int(α >= 1)
  match e
    Num => return 1
    Neg n => return 1 + size(n.e)
    Add n => return 1 + size(n.l) + size(n.r)
    Mul n => return 1 + size(n.l) + size(n.r)

fn items(k: Kids) -> Int(α >= 1)
  match k
    Item => return 1
    Group g => return sum(g.of.map(x => items(x)))

fn discount(price: Money, pct: Percent) -> Money(α <= price)
  return price - price * pct / 100

fn half(n: Int(α >= 3 && α <= 3)) -> Int(α * 2 == n)
  return n / 2

fn share(total: Money(α >= 0), parts: Int(α >= 0)) -> Money(α <= total)
  return total / parts

fn capped(n: Int) -> Percent
  if n < 0
    return 0
  return n

fn found(n: Int) -> Int(α > 0) | Missing
  if n == 0
    return Absent
  return n

fn wrong_totals(net: Money, vat: Money) -> Totals(α.gross == α.net + α.vat)
  return Totals(net: net, vat: vat, gross: net)

fn lowest(x: Money(α >= 0.07 && α <= 0.29)) -> Money(α != 0.07)
  return x

fn highest(x: Money(α >= 0.07 && α <= 0.29)) -> Money(α != 0.29)
  return x

fn above(x: Money(α > 0.07 && α < 0.29)) -> Money(α != 0.08)
  return x

fn below(x: Money(α > 0.07 && α < 0.29)) -> Money(α != 0.28)
  return x

fn half_cent(x: Money(α >= 0.005 && α <= 1.115)) -> Money(α != 0.01)
  return x

fn half_cent_top(x: Money(α >= 0.005 && α <= 1.115)) -> Money(α != 1.11)
  return x

fn negative(x: Money(α < -5)) -> Money(α != -5.01)
  return x

fn nonnegative(x: Money(α >= 0)) -> Money(α != 0)
  return x

fn chain(c: Chain) -> Int(α > 0)
  return chain(c.next)

fn code(c: String(len(α) == 6 && α == "abcdef")) -> Int(α > 6)
  return len(c)

fn tiny(x: Money(α > 0 && α < 0.01)) -> Money(α > 1)
  return x

fn known(s: String) -> Int(α > 4) | Missing
  if s == "sowa"
    return helper(4)
  return Absent

fn saved(n: Int, db: Db) -> Int(α > n)
  db.save("numbers", key: "last", value: n)
  return n

// Prywatna: warunku pilnuje ten, kto ją woła, więc sowa test go nie sprawdza.
fn helper(n: Int) -> Int(α > 4)
  return n
