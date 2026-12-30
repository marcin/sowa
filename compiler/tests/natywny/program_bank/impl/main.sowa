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

fn main(terminal: Terminal)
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
