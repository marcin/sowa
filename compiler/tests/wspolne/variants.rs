// Typy i nazwy pól w konstruktorze i w `with`, tak samo w wariancie jak w rekordzie. Linia z błędem kończy się
// komentarzem `// błąd: fragment & fragment`. Korzystają z tego bledy.rs i kompilator_w_sowie.rs.

pub const WRONG: &str = r#"type Box
  n: Int
type Only = Alone(n: Int)
type Tree = Leaf | Node(left: Tree, value: Int, right: Tree)
type Payment = Free | Paid(amount: Int) | Named(name: String, sizes: List<Int>) | Mixed(v: Int | String)
type Price = Price1(cost: Money, rates: List<Float>)

fn in_constructor() -> List<Payment>
  return [
    Paid(amount: "a"), // błąd: pole Paid.amount ma typ Int, a dostaje String
    Paid(amount: 1.5), // błąd: pole Paid.amount ma typ Int, a dostaje Float
    Paid(amount: x => x), // błąd: pole Paid.amount ma typ Int, a dostaje lambda
    Paid(amount: Free), // błąd: pole Paid.amount ma typ Int, a dostaje Free
    Paid(amount: [1]), // błąd: pole Paid.amount ma typ Int, a dostaje List<Int>
    Mixed(v: true), // błąd: pole Mixed.v ma typ Int | String, a dostaje Bool
    Named(name: "a", sizes: ["b"]), // błąd: pole Named.sizes ma typ List<Int>, a dostaje List<String>
    Named(name: 1, sizes: 2), // błąd: pole Named.name ma typ String, a dostaje Int & pole Named.sizes ma typ List<Int>, a dostaje Int
  ]

fn with_error(s: String, m: Map<String, Int>) -> List<Payment>
  return [
    Paid(amount: parse_int(s)), // błąd: pole Paid.amount dostaje Int | NotANumber
    Paid(amount: get(m, s)), // błąd: pole Paid.amount dostaje Int | NoKey
  ]

fn nested(t: Tree) -> Tree
  return Node(left: t, value: 1, right: Node(left: Leaf, value: "a", right: 2)) // błąd: pole Node.value ma typ Int, a dostaje String & pole Node.right ma typ Tree, a dostaje Int

fn amounts() -> Price
  return Price1(cost: "1.50", rates: ["a"]) // błąd: pole Price1.cost ma typ Money, a dostaje String & pole Price1.rates ma typ List<Float>, a dostaje List<String>

fn names(b: Box) -> List<Box | Payment>
  return [
    Paid(cost: 1), // błąd: Paid: brak pól amount & Paid nie ma pól cost
    Box(m: 1), // błąd: Box: brak pól n & Box nie ma pól m
  ]

fn copied(b: Box, o: Only, x: Payment) -> Box
  b1 = b with n: "a" // błąd: pole Box.n ma typ Int, a dostaje String
  b2 = b with m: 1 // błąd: Box nie ma pola m; dostępne: n
  o1 = o with n: "a" // błąd: pole Alone.n ma typ Int, a dostaje String
  o2 = o with m: 1 // błąd: Only nie ma pola m; dostępne: n
  x1 = x with m: 1 // błąd: Payment nie ma pola m; dostępne: amount, name, sizes, v
  p = x as Paid or return b
  p1 = p with amount: true // błąd: pole Paid.amount ma typ Int, a dostaje Bool
  p2 = p with amount: parse_int("1") // błąd: pole Paid.amount dostaje Int | NotANumber
  s1 = "a" with length: 2 // błąd: String nie ma pola length
  match x
    Named y => return b with n: len(to_string(y with len: 1)) // błąd: Named nie ma pola len; dostępne: name, sizes
    _ => return b
"#;

pub const RIGHT: &str = r#"type Short = String(len(value) < 9)
type Pair = First(v: Int) | Second(v: String)
type Only = Alone(n: Int)
type Tree = Leaf | Node(left: Tree, value: Int, right: Tree)
type Payment = Free | Paid(amount: Int) | Named(name: Short, day: Date | NoValue, sizes: List<Int>) | Mixed(v: Int | String)
type Found = Hit(n: Int | NoKey) | Price(cost: Money, rates: List<Float>, half: Float)

fn in_constructor(s: String, m: Map<String, Int>, whole: List<Int>) -> List<Payment | Found>
  return [
    Paid(amount: parse_int(s) as Int or 0),
    Mixed(v: "a"),
    Mixed(v: 1),
    Named(name: "a", day: NoValue, sizes: []),
    Hit(n: get(m, s)),
    Price(cost: 2, rates: [1, 2.5], half: 0.5),
    Price(cost: 2.50, rates: whole, half: 1),
  ]

fn nested(t: Tree) -> Tree
  return Node(left: t, value: 1, right: Node(left: Leaf, value: 2, right: Leaf))

fn copied(o: Only, x: Payment) -> Payment
  o1 = o with n: 2
  match x
    Paid p => return p with amount: o1.n
    Named y => return y with sizes: y.sizes + [1], name: "b"
    _ => return x

fn in_any(x: Payment) -> Payment
  if x is Paid
    return x with amount: 3
  return Free

fn same_name(x: Pair) -> Pair
  if x is Second
    return x with v: "a"
  return x with v: 2
"#;
