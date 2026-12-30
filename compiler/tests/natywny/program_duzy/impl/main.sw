type Kind = Wplata | Wyplata | Przelew(to: String)

type Tx
  acc: String
  kind: Kind
  amount: Money
  on: Date

type Account
  owner: String
  balance: Money
  history: List<String>

type Err = NoAccount(name: String) | Funds(missing: Money) | BadAmount

fn apply_tx(accounts: Map<String, Account>, t: Tx) -> Map<String, Account> | NoAccount | Funds | BadAmount
  if t.amount <= 0
    return BadAmount
  a = get(accounts, t.acc) as Account or return NoAccount(name: t.acc)
  day = to_string(t.on)
  match t.kind
    Wplata => return put(accounts, t.acc, a with balance: a.balance + t.amount, history: a.history + [day + " +" + to_string(t.amount)])
    Wyplata =>
      if a.balance < t.amount
        return Funds(missing: t.amount - a.balance)
      return put(accounts, t.acc, a with balance: a.balance - t.amount, history: a.history + [day + " -" + to_string(t.amount)])
    Przelew p =>
      b = get(accounts, p.to) as Account or return NoAccount(name: p.to)
      if a.balance < t.amount
        return Funds(missing: t.amount - a.balance)
      var out = put(accounts, t.acc, a with balance: a.balance - t.amount, history: a.history + [day + " >" + p.to + " " + to_string(t.amount)])
      fresh = get(out, p.to) as Account or b
      out = put(out, p.to, fresh with balance: fresh.balance + t.amount, history: fresh.history + [day + " <" + t.acc + " " + to_string(t.amount)])
      return out

fn interest(a: Account, rate: Float) -> Account
  bonus = round(a.balance * to_money(rate, 4), 2)
  if bonus > 0
    return a with balance: a.balance + bonus, history: a.history + ["odsetki " + to_string(bonus)]
  return a

fn day(n: Int) -> Date
  return parse_date("2026-03-" + pad_left(to_string(n % 28 + 1), 2, "0")) as Date

fn part1(terminal: Terminal)
  var accounts = empty_map()
  for name in ["ala", "bartek", "celina"]
    accounts = put(accounts, name, Account(owner: upper(name), balance: 100, history: []))
  who = ["ala", "bartek", "celina", "dawid"]
  var errors = []
  var snapshots = []
  var i = 0
  while i < 60
    acc = at(who, (i * 7 + 1) % len(who))
    other = at(who, (i * 5 + i / 3) % len(who))
    var kind = Wplata
    if i % 3 == 1
      kind = Wyplata
    else if i % 3 == 2
      kind = Przelew(to: other)
    amount = to_money((i * 37) % 113 - 3, 2) * 1.5
    match apply_tx(accounts, Tx(acc: acc, kind: kind, amount: amount, on: day(i)))
      Map m => accounts = m
      NoAccount e => errors = errors + [to_string(i) + ": brak konta " + e.name]
      Funds f => errors = errors + [to_string(i) + ": brakuje " + to_string(f.missing)]
      BadAmount => errors = errors + [to_string(i) + ": zła kwota " + to_string(amount)]
    if i % 20 == 19
      snapshots = snapshots + [accounts]
      for k in keys(accounts)
        a = get(accounts, k) as Account or return
        accounts = put(accounts, k, interest(a, 0.0125))
    i = i + 1
  for k in keys(accounts)
    a = get(accounts, k) as Account or return
    terminal.write(a.owner + " " + to_string(a.balance) + "\n")
    for h in a.history
      terminal.write("  " + h + "\n")
  for e in errors
    terminal.write(e + "\n")
  for s in snapshots
    terminal.write(to_string(sum(values(s).map(a => a.balance))) + " " + to_string(sum(values(s).map(a => len(a.history)))) + "\n")

type Edge
  to: String
  w: Int

type Dist
  node: String
  d: Int
  path: List<String>

fn add_edge(g: Map<String, List<Edge>>, a: String, b: String, w: Int) -> Map<String, List<Edge>>
  es = get(g, a) as List<Edge> or []
  return put(g, a, es + [Edge(to: b, w: w)])

fn neighbors(g: Map<String, List<Edge>>, n: String) -> List<Edge>
  return get(g, n) as List<Edge> or []

fn shortest(g: Map<String, List<Edge>>, start: String) -> Map<String, Dist>
  var best = put(empty_map(), start, Dist(node: start, d: 0, path: [start]))
  var done = empty_map()
  var queue = [start]
  while len(queue) > 0
    sorted = sort_by(queue, n => cost(best, n))
    cur = at(sorted, 0)
    queue = sorted.filter(n => n != cur)
    if not has_key(done, cur)
      done = put(done, cur, true)
      here = get(best, cur) as Dist or return best
      for e in neighbors(g, cur)
        nd = here.d + e.w
        if nd < cost(best, e.to)
          best = put(best, e.to, Dist(node: e.to, d: nd, path: here.path + [e.to]))
          queue = queue + [e.to]
  return best

fn cost(best: Map<String, Dist>, n: String) -> Int
  match get(best, n)
    Dist d => return d.d
    NoKey => return 1000000000

fn reachable(g: Map<String, List<Edge>>, n: String, seen: List<String>) -> List<String>
  if seen.filter(s => s == n) != []
    return seen
  var out = seen + [n]
  for e in neighbors(g, n)
    out = reachable(g, e.to, out)
  return out

fn part2(terminal: Terminal)
  cities = ["Warszawa", "Kraków", "Gdańsk", "Wrocław", "Poznań", "Łódź", "Szczecin", "Lublin", "Białystok", "Zielona Góra nad Odrą"]
  var g = empty_map()
  var i = 0
  for a in cities
    var j = 0
    for b in cities
      w = (i * 7 + j * 13 + i * j) % 23 + 1
      if i != j && (i * 3 + j) % 4 == 0
        g = add_edge(g, a, b, w)
        g = add_edge(g, b, a, w + 1)
      j = j + 1
    i = i + 1
  g = add_edge(g, "Lublin", "Wyspa", 3)
  for start in ["Warszawa", "Szczecin", "Wyspa"]
    best = shortest(g, start)
    terminal.write("z " + start + ":\n")
    for k in keys(best)
      d = get(best, k) as Dist or return
      terminal.write("  " + d.node + " " + to_string(d.d) + " " + join(d.path, " > ") + "\n")
    terminal.write("  osiągalne: " + to_string(len(reachable(g, start, []))) + " z " + to_string(len(cities) + 1) + "\n")
  degrees = keys(g).map(k => len(neighbors(g, k)))
  terminal.write(to_json(degrees) + " " + to_string(sum(degrees)) + "\n")

type Op = Push(n: Int) | Add | Mul | Sub | Div | Dup | Swap | Drop | Print | Jnz(to: Int) | Store(name: String) | Load(name: String) | Say(text: String) | Halt

type Vm
  stack: List<Int>
  vars: Map<String, Int>
  pc: Int
  out: List<String>
  steps: Int

type Fault = Underflow | DivZero | BadJump | Unknown

fn top(s: List<Int>, depth: Int) -> Int | Underflow
  if len(s) <= depth
    return Underflow
  return at(s, len(s) - 1 - depth)

fn pop(s: List<Int>, n: Int) -> List<Int>
  var out = []
  var i = 0
  for x in s
    if i < len(s) - n
      out = out + [x]
    i = i + 1
  return out

fn parse_op(w: List<String>) -> Op | Unknown
  match w
    ["push", n] => return Push(n: parse_int(n) as Int or 0)
    ["add"] => return Add
    ["mul"] => return Mul
    ["sub"] => return Sub
    ["div"] => return Div
    ["dup"] => return Dup
    ["swap"] => return Swap
    ["drop"] => return Drop
    ["print"] => return Print
    ["jnz", n] => return Jnz(to: parse_int(n) as Int or -1)
    ["store", v] => return Store(name: v)
    ["load", v] => return Load(name: v)
    ["halt"] => return Halt
    [a, b] =>
      if a == "say"
        return Say(text: b)
      return Unknown
    _ => return Unknown

fn binary(vm: Vm, op: Op) -> Vm | Underflow | DivZero
  a = try top(vm.stack, 1)
  b = try top(vm.stack, 0)
  var r = 0
  match op
    Add => r = a + b
    Mul => r = (a * b) % 1000003
    Sub => r = a - b
    Div =>
      if b == 0
        return DivZero
      r = a / b
    _ => r = 0
  return vm with stack: pop(vm.stack, 2) + [r], pc: vm.pc + 1

fn step(vm: Vm, op: Op, size: Int) -> Vm | Underflow | DivZero | BadJump
  match op
    Push p => return vm with stack: vm.stack + [p.n], pc: vm.pc + 1
    Add => return binary(vm, op)
    Mul => return binary(vm, op)
    Sub => return binary(vm, op)
    Div => return binary(vm, op)
    Dup =>
      x = try top(vm.stack, 0)
      return vm with stack: vm.stack + [x], pc: vm.pc + 1
    Swap =>
      x = try top(vm.stack, 0)
      y = try top(vm.stack, 1)
      return vm with stack: pop(vm.stack, 2) + [x, y], pc: vm.pc + 1
    Drop =>
      x = try top(vm.stack, 0)
      return vm with stack: pop(vm.stack, 1), pc: vm.pc + 1, out: vm.out + ["drop " + to_string(x)]
    Print =>
      x = try top(vm.stack, 0)
      return vm with out: vm.out + [to_string(x)], pc: vm.pc + 1
    Jnz j =>
      x = try top(vm.stack, 0)
      if x == 0
        return vm with pc: vm.pc + 1
      if j.to < 0 || j.to > size
        return BadJump
      return vm with pc: j.to
    Store s =>
      x = try top(vm.stack, 0)
      return vm with stack: pop(vm.stack, 1), vars: put(vm.vars, s.name, x), pc: vm.pc + 1
    Load l => return vm with stack: vm.stack + [get(vm.vars, l.name) as Int or 0], pc: vm.pc + 1
    Say s => return vm with out: vm.out + [s.text], pc: vm.pc + 1
    Halt => return vm with pc: size

fn run(src: String) -> String
  var ops = []
  for part in split(src, ";")
    words = split(trim(part), " ").filter(w => w != "")
    if len(words) > 0
      o = parse_op(words) as Op or return "nieznane polecenie: " + trim(part)
      ops = ops + [o]
  var vm = Vm(stack: [], vars: empty_map(), pc: 0, out: [], steps: 0)
  while vm.pc < len(ops)
    if vm.steps > 2000
      return "za długo, out=" + to_string(len(vm.out))
    match step(vm, at(ops, vm.pc), len(ops))
      Vm next => vm = next with steps: next.steps + 1
      Underflow => return "pusty stos w " + to_string(vm.pc) + " " + to_json(at(ops, vm.pc))
      DivZero => return "dzielenie przez zero w " + to_string(vm.pc)
      BadJump => return "zły skok w " + to_string(vm.pc)
  return join(vm.out, " ") + " | stos " + to_json(vm.stack) + " | " + to_json(vm.vars) + " | kroki " + to_string(vm.steps)

fn part3(terminal: Terminal)
  programs = [
    "push 2; push 3; add; print; push 10; mul; print",
    "push 1; store acc; push 10; store i; load acc; load i; mul; store acc; load i; push 1; sub; dup; store i; jnz 4; load acc; print; say silnia",
    "push 1; push 0; div",
    "add",
    "push 1; jnz 99",
    "push 1; jnz 0",
    "push 5; dup; swap; drop; halt; print",
    "say start; push 100; push 7; swap; div; print; bzdura tutaj jest bardzo długa",
    "push 7; push 3; sub; print; swap",
    "",
  ]
  for p in programs
    terminal.write(run(p) + "\n")

fn main(terminal: Terminal)
  for round_ in [1, 2]
    terminal.write("== runda " + to_string(round_) + " ==\n")
    part1(terminal)
    part2(terminal)
    part3(terminal)
