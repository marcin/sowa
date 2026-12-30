type Sku = String(len(α) >= 2)
type Qty = Int(α >= 0)
type Price = Money(α >= 0)

type Product
  sku: Sku
  name: String
  qty: Qty
  price: Price
  tags: List<String>

type Cmd = Add(p: Product) | Sell(sku: String, n: Int) | Restock(sku: String, n: Int) | Retag(sku: String, tag: String) | Report | Bad(line: String, why: String)

type State
  stock: Map<String, Product>
  revenue: Money
  log: List<String>

fn parse(line: String) -> Cmd
  words = split(line, " ")
  match words
    ["add", sku, name, qty, price] =>
      q = parse_int(qty) as Qty or return Bad(line: line, why: "ilość")
      p = parse_money(price) as Price or return Bad(line: line, why: "cena")
      s = sku as Sku or return Bad(line: line, why: "sku")
      return Add(p: Product(sku: s, name: name, qty: q, price: p, tags: []))
    ["sell", sku, n] =>
      k = parse_int(n) as Int or return Bad(line: line, why: "liczba")
      return Sell(sku: sku, n: k)
    ["restock", sku, n] =>
      k = parse_int(n) as Int or return Bad(line: line, why: "liczba")
      return Restock(sku: sku, n: k)
    ["tag", sku, tag] => return Retag(sku: sku, tag: tag)
    ["report"] => return Report
    [] => return Bad(line: line, why: "pusto")
    _ => return Bad(line: line, why: "nieznane polecenie")

fn note(s: State, msg: String) -> State
  return s with log: s.log + [msg]

fn lookup(s: State, sku: String) -> Product | NoKey
  return get(s.stock, sku)

fn store(s: State, p: Product) -> State
  return s with stock: put(s.stock, p.sku, p)

fn sell(s: State, sku: String, n: Int) -> State
  if n <= 0
    return note(s, "zła liczba sztuk " + to_string(n))
  match lookup(s, sku)
    NoKey => return note(s, "brak towaru " + sku)
    Product p =>
      if p.qty < n
        return note(s, "za mało " + p.name + ": " + to_string(p.qty) + " < " + to_string(n))
      value = p.price * n
      t = store(s, p with qty: p.qty - n)
      u = t with revenue: t.revenue + value
      return note(u, "sprzedano " + p.name + " x" + to_string(n) + " za " + to_string(value))

fn restock(s: State, sku: String, n: Int) -> State
  p = lookup(s, sku) as Product or return note(s, "brak towaru " + sku)
  q = p.qty + n as Qty or return note(s, "ujemny stan " + sku)
  return note(store(s, p with qty: q), "dostawa " + sku + " " + to_string(n))

fn retag(s: State, sku: String, tag: String) -> State
  p = lookup(s, sku) as Product or return note(s, "brak towaru " + sku)
  tags = sort_by(distinct(p.tags + [lower(tag)]), t => t)
  return store(s, p with tags: tags)

fn line_of(p: Product) -> String
  return pad_left(p.sku, 6, " ") + " " + pad_left(to_string(p.qty), 4, " ") + " x " + pad_left(to_string(p.price), 8, " ") + " " + p.name + " [" + join(p.tags, ",") + "]"

fn total(s: State) -> Money
  var sum_ = 0
  for p in values(s.stock)
    sum_ = sum_ + p.price * p.qty
  return sum_

fn report(t: Terminal, s: State)
  t.write("== raport ==\n")
  for p in sort_by(values(s.stock), p => p.sku)
    t.write(line_of(p) + "\n")
  t.write("magazyn: " + to_string(total(s)) + "\n")
  t.write("przychód: " + to_string(s.revenue) + "\n")
  empty = values(s.stock).filter(p => p.qty == 0).map(p => p.name)
  if len(empty) > 0
    t.write("wyprzedane: " + join(empty, ", ") + "\n")
  by = group_by(values(s.stock), p => len(p.tags))
  for k in keys(by)
    g = get(by, k) as List<Product> or []
    t.write("tagów " + to_string(k) + ": " + join(g.map(p => p.sku), " ") + "\n")

fn main(terminal: Terminal)
  var s = State(stock: empty_map(), revenue: 0, log: [])
  var history = []
  var n = 0
  for line in terminal.lines()
    n = n + 1
    match parse(trim(line))
      Add a =>
        s = store(s, a.p)
        s = note(s, "dodano " + a.p.name)
      Sell c => s = sell(s, c.sku, c.n)
      Restock c => s = restock(s, c.sku, c.n)
      Retag c => s = retag(s, c.sku, c.tag)
      Report =>
        report(terminal, s)
        history = history + [s]
      Bad b => s = note(s, "wiersz " + to_string(n) + " (" + b.why + "): " + b.line)
  report(terminal, s)
  terminal.write("== dziennik ==\n")
  for l in s.log
    terminal.write(l + "\n")
  terminal.write("== historia ==\n")
  for h in history
    terminal.write(to_string(h.revenue) + " " + to_string(len(h.log)) + " " + to_string(total(h)) + "\n")
