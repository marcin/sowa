// Literał w liście i w słowniku, które przyjmują kilka rodzajów liczb, zostaje sobą także obok kwoty i Float.
// Korzystają z niego kwoty.rs i kompilator_w_sowie.rs.
#![allow(dead_code)]

pub const PROJECT: &[(&str, &str)] = &[
    ("sowa.toml", "[project]\nname = \"literaly\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n"),
    ("src/main.sowa", "fn main(terminal: Terminal)\n"),
    (
        "impl/main.impl.sowa",
        r#"type Any = Int | Float | Money | String
type Cash = Int | Money
type Num = Int | Float

type Box
  values: List<Any>

fn main(terminal: Terminal)
  m = to_money(250, 2)
  x = to_float(7) / 2
  terminal.write(show([1, 2.5]) + "\n")
  terminal.write(show([1, m]) + "\n")
  terminal.write(show([2.5, m, -1, x, 2 + 3, -0.5, "a"]) + "\n")
  terminal.write(show(Box(values: [1, m, 2.5]).values) + "\n")
  terminal.write(show([1] + [m] + [2, x]) + "\n")
  terminal.write(join(nested(m, x).map(xs => show(xs)), ", ") + "\n")
  terminal.write(cash(result(m)) + " " + cash(replaced(m)) + " " + cash(mapped(m)) + "\n")
  terminal.write(to_json(slots(m)) + "\n")
  terminal.write(to_string(nums() == [3, 0.5]) + " " + to_string([x + 0.5, 0.5] == [4, 0.5]) + "\n")
  // Bez takiego typu w miejscu listy literał bierze typ od sąsiada.
  both = [3, m]
  terminal.write(to_json(both) + to_json([1, m, 2.5].filter(y => y > 1)) + to_json([3, x].map(y => y / 2)) + "\n")
  terminal.write(to_string(first(m, 2)) + " " + to_string(total(m, 2)) + " " + to_string(first_float(2)) + "\n")

fn show(xs: List<Any>) -> String
  return join(xs.map(x => one(x)), " ")

fn one(x: Any) -> String
  match x
    Int n => return "i" + to_string(n)
    Float f => return "f" + to_string(f)
    Money m => return "m" + to_string(m)
    String s => return s

fn cash(xs: List<Cash>) -> String
  return to_json(xs)

fn result(m: Money) -> List<Cash>
  return [1, m, -2]

fn replaced(m: Money) -> List<Cash>
  return replace_at([m, 2], 0, 1)

fn mapped(m: Money) -> List<Cash>
  return at([m].map(x => [1, x]) as List<List<Cash>> or [], 0)

fn nested(m: Money, x: Float) -> List<List<Any>>
  return [[1, m], [2, x], [2.5, m]]

fn slots(m: Money) -> Map<String, Cash>
  return put(put(empty_map(), "a", m), "b", 1)

fn nums() -> List<Num>
  return [3, 0.5]

// Typ w miejscu ma tu liczba z listy, a nie lista, więc dzielenie nie ucina groszy.
fn first(m: Money, n: Int) -> Cash
  return at([3, m], 0) / n

fn total(m: Money, n: Int) -> Cash
  return sum([3, m - m]) / n

fn first_float(n: Int) -> Num
  return at([3, 0.5], 0) / n
"#,
    ),
];

pub const OUT: &str = r#"i1 f2.5
i1 m250.00
f2.5 m250.00 i-1 f3.5 i5 f-0.5 a
i1 m250.00 f2.5
i1 m250.00 i2 f3.5
i1 m250.00, i2 f3.5, f2.5 m250.00
[1,250.00,-2] [1,2] [1,250.00]
{"a":250.00,"b":1}
true true
[3.00,250.00][250.00,2.50][1.5,1.75]
1.50 1.50 1.5
"#;
