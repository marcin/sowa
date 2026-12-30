fn parse(s: String) -> String
  match parse_date(s)
    Date d => return to_string(d) + " y=" + to_string(d.year) + " m=" + to_string(d.month) + " d=" + to_string(d.day)
    NotADate => return "zła: " + s

type Ev
  on: Date
  at: DateTime

fn main(terminal: Terminal, clock: Clock)
  for s in ["2026-01-31", "2024-02-29", "2023-02-29", "1999-12-31", "2026-13-01", "abc", ""]
    terminal.write(parse(s) + "\n")
  d = clock.today()
  n = clock.now()
  terminal.write(to_string(d) + " " + to_string(n) + "\n")
  early = parse_date("2000-01-01") as Date or d
  terminal.write(to_string(early < d) + to_string(early == d) + to_string(d >= early) + "\n")
  e = Ev(on: early, at: n)
  terminal.write(to_json(e) + "\n")
  back = to_json(e) as Ev or return
  terminal.write(to_string(back == e) + " " + to_string(back.on.year) + " " + to_string(back.at.hour) + " " + to_string(back.at.minute) + "\n")
  xs = sort_by([d, early, d], x => x)
  for x in xs
    terminal.write(to_string(x) + ";")
  terminal.write("\n")
