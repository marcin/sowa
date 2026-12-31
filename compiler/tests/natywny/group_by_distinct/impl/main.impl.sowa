type Sale
  who: String
  day: Int
  amount: Money

type Color = Red | Green | Blue

fn who(s: Sale) -> String
  return s.who

fn show(t: Terminal, m: Map<String, List<Sale>>)
  for k in keys(m)
    t.write(k + ": " + join((get(m, k) as List<Sale> or []).map(s => to_string(s.day) + "/" + to_string(s.amount)), " ") + "\n")

fn main(terminal: Terminal)
  sales = [Sale(who: "ola", day: 1, amount: 10), Sale(who: "jan", day: 2, amount: 20.5), Sale(who: "ola", day: 2, amount: 0.5), Sale(who: "ewa", day: 1, amount: 3), Sale(who: "jan", day: 1, amount: 1)]
  show(terminal, group_by(sales, s => who(s)))
  show(terminal, group_by(sales, s => s.who + "!"))
  byday = group_by(sales, s => s.day)
  for d in keys(byday)
    g = get(byday, d) as List<Sale> or return
    terminal.write(to_string(d) + " " + to_string(sum(g.map(s => s.amount))) + "\n")
  even = group_by([1, 2, 3, 4, 5, 6, 7], x => x % 2 == 0)
  terminal.write(to_json(keys(even)) + to_json(values(even)) + "\n")
  byl = group_by(["a", "bb", "cc", "d"], w => len(w))
  terminal.write(to_json(keys(byl)) + to_json(values(byl)) + "\n")
  e = group_by(sales.filter(s => s.day > 99), s => who(s))
  terminal.write(to_string(len(e)) + "\n")
  cs = [Red, Blue, Red, Green, Blue]
  terminal.write(to_json(distinct(cs)) + "\n")
  g = group_by(cs, c => c)
  terminal.write(to_json(keys(g)) + to_json(values(g)) + "\n")
  terminal.write(to_string(len(distinct(sales + sales))) + "\n")
