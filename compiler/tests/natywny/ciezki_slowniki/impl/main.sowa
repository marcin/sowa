fn main(terminal: Terminal)
  var check = 0
  var r = 0
  while r < 15954
    var m = empty_map()
    var i = 0
    while i < 200
      k = "klucz numer " + to_string(i % 120)
      cur = get(m, k) as List<String> or []
      m = put(m, k, cur + ["wartość " + to_string(i + r)])
      i = i + 1
    snap = m
    for k in keys(m)
      if len(k) % 2 == 0
        m = drop_key(m, k)
    g = group_by(keys(snap), k => len(k))
    check = check + len(m) * 1000 + len(snap) + len(g) + len(values(snap))
    r = r + 1
  terminal.write(to_string(check) + "\n")
