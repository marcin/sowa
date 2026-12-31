type P = Ok(s: String) | No(why: String)

fn parse(s: String) -> P
  n = parse_int(s) as Int or return No(why: "to nie liczba: " + s)
  return Ok(s: "liczba " + to_string(n))

fn num(s: String) -> Int | NotANumber
  pad = [s + " długi dodatek", s]
  n = try parse_int(at(pad, 1))
  return n + len(pad)

fn main(terminal: Terminal)
  var check = 0
  var r = 0
  while r < 750030
    pre = "prefiks o sporej długości " + to_string(r)
    xs = ["1", "dwa", "3", pre, "5"]
    ys = xs.map(x => parse(x + ""))
    for y in ys
      match y
        Ok o => check = check + len(o.s)
        No n => check = check + len(n.why)
    zs = xs.map(x =>
      n = num(x) as Int or return pre + x
      return to_string(n) + pre
    )
    check = check + len(join(zs, ""))
    for x in xs
      match num(x + "")
        Int n => check = check + n
        NotANumber => check = check + 1
    r = r + 1
  terminal.write(to_string(check) + "\n")
