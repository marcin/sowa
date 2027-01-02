// Typy i nazwy pól w konstruktorze i w `with`, tak samo w wariancie jak w rekordzie. Linia z błędem kończy się
// komentarzem `// błąd: fragment & fragment`. Korzystają z tego bledy.rs, kwoty.rs i kompilator_w_sowie.rs.
#![allow(dead_code)]

pub const WRONG: &str = r#"type Box
  n: Int
type Only = Alone(n: Int)
type Tree = Leaf | Node(left: Tree, value: Int, right: Tree)
type Payment = Free | Paid(amount: Int) | Named(name: String, sizes: List<Int>) | Mixed(v: Int | String)
type Price = Price1(cost: Money, rates: List<Float>)
type Slot = Whole(n: Int, xs: List<Int>) | Label(n: String) | Priced(n: Int, cost: Money)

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

// Wartość, która nie pasuje do pola w żadnym z wariantów.
fn in_any(x: Slot, y: Only | Slot, z: Only | Alone, s: String) -> Slot
  x1 = x with cost: "a" // błąd: pole Priced.cost ma typ Money, a dostaje String
  x2 = x with n: true // błąd: pole Slot.n ma typ Int | String, a dostaje Bool
  x3 = x with n: parse_int(s) // błąd: pole Slot.n dostaje Int | NotANumber
  x4 = x with n: k => k // błąd: pole Slot.n ma typ Int | String, a dostaje lambda
  y1 = y with n: [1] // błąd: pole (Only | Slot).n ma typ Int | String, a dostaje List<Int>
  y2 = y with xs: ["a"] // błąd: pole Whole.xs ma typ List<Int>, a dostaje List<String>
  z1 = z with n: "a" // błąd: pole Alone.n ma typ Int, a dostaje String
  return x with cost: true, n: 2.5 // błąd: pole Priced.cost ma typ Money, a dostaje Bool & pole Slot.n ma typ Int | String, a dostaje Float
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

// Literał w `with`, gdy x ma kilka wariantów: bierze typ pola, a gdy warianty mają tam różne listy liczb, zostaje
// sobą.
pub const LITERALS: &[(&str, &str)] = &[
    ("sowa.toml", "[project]\nname = \"warianty\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n"),
    ("src/main.sowa", "fn main(terminal: Terminal)\n"),
    (
        "impl/main.impl.sowa",
        r#"type Slot = Whole(n: Int, xs: List<Int>, v: Int) | Real(n: Float, xs: List<Float>, v: Float) | Cash(n: Money, xs: List<Money>, cost: Money, costs: List<Money>) | Label(cost: String, costs: Int)

fn main(terminal: Terminal)
  whole = Whole(n: 1, xs: [], v: 1)
  real = Real(n: 1, xs: [], v: 1)
  cash = Cash(n: 1, xs: [], cost: 1, costs: [])
  terminal.write(join([number(whole), number(real), number(cash), half(real)].map(x => to_string(x)), "\n") + "\n")
  terminal.write(join([list(whole), list(real), halves(real)].map(x => to_string(x)), "\n") + "\n")
  terminal.write(join([cost(cash), costs(cash), whole_costs(cash)].map(x => to_string(x)), "\n") + "\n")

fn number(x: Slot) -> Slot
  return x with n: 2

fn half(x: Slot) -> Slot
  return x with v: 2.5

fn list(x: Slot) -> Slot
  return x with xs: [1, 2]

fn halves(x: Slot) -> Slot
  return x with xs: [2.5]

fn cost(x: Slot) -> Slot
  return x with cost: 2.5

fn costs(x: Slot) -> Slot
  return x with costs: [1, 2.5]

// Bez Float i Money w całej funkcji: kwoty widać tylko po polu wariantu.
fn whole_costs(x: Slot) -> Slot
  return x with costs: [1, 2]
"#,
    ),
];

pub const LITERALS_OUT: &str = "\
Whole(n: 2, xs: [], v: 1)
Real(n: 2, xs: [], v: 1)
Cash(n: 2.00, xs: [], cost: 1.00, costs: [])
Real(n: 1, xs: [], v: 2.5)
Whole(n: 1, xs: [1, 2], v: 1)
Real(n: 1, xs: [1, 2], v: 1)
Real(n: 1, xs: [2.5], v: 1)
Cash(n: 1.00, xs: [], cost: 2.50, costs: [])
Cash(n: 1.00, xs: [], cost: 1.00, costs: [1.00, 2.50])
Cash(n: 1.00, xs: [], cost: 1.00, costs: [1.00, 2.00])
";
