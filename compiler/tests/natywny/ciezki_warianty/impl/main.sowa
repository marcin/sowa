type Expr = Num(v: Int) | Add(a: Expr, b: Expr) | Mul(a: Expr, b: Expr) | Neg(a: Expr) | Var(name: String)

fn build(depth: Int, seed: Int) -> Expr
  if depth == 0
    if seed % 3 == 0
      return Var(name: "zmienna o dość długiej nazwie")
    return Num(v: seed % 10)
  match seed % 3
    k =>
      if k == 0
        return Add(a: build(depth - 1, seed + 1), b: build(depth - 1, seed + 2))
      if k == 1
        return Mul(a: build(depth - 1, seed + 3), b: build(depth - 1, seed + 1))
      return Neg(a: build(depth - 1, seed + 5))

fn eval(e: Expr, env: Map<String, Int>) -> Int
  match e
    Num n => return n.v
    Add a => return (eval(a.a, env) + eval(a.b, env)) % 100003
    Mul m => return (eval(m.a, env) * eval(m.b, env)) % 100003
    Neg n => return -eval(n.a, env)
    Var v => return get(env, v.name) as Int or 0

fn main(terminal: Terminal)
  env = put(empty_map(), "zmienna o dość długiej nazwie", 7)
  var check = 0
  var i = 0
  while i < 62265
    t = build(9, i)
    check = (check + eval(t, env)) % 1000003
    i = i + 1
  terminal.write(to_string(check) + "\n")
