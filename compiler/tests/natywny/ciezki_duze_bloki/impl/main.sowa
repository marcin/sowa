fn text(doublings: Int, seed: Int) -> String
  var s = "blok-" + to_string(seed % 10) + "-0123456789"
  var i = 0
  while i < doublings
    s = s + s
    i = i + 1
  return s

fn numbers(doublings: Int, seed: Int) -> List<Int>
  var xs = [seed, seed + 1, seed + 2, seed + 3]
  var i = 0
  while i < doublings
    xs = xs + xs
    i = i + 1
  return xs

fn words(doublings: Int, seed: Int) -> List<String>
  var xs = ["element dłuższy niż piętnaście bajtów nr " + to_string(seed)]
  var i = 0
  while i < doublings
    xs = xs + xs
    i = i + 1
  return xs

fn main(terminal: Terminal)
  var check = 0
  var kept = ""
  var i = 0
  while i < 240
    // setki KB i kilka MB na zmianę, w różnej kolejności
    a = text(14 + i % 4, i)
    b = numbers(13 + (i + 1) % 4, i)
    c = words(12 + (i + 2) % 3, i)
    d = text(18 - i % 4, i + 1)
    check = (check + len(a) + sum(b) + len(c) + len(d)) % 1000000007
    if i % 40 == 7
      kept = a
    e = b.map(x => x + 1)
    f = a + d
    check = (check + sum(e) + len(f)) % 1000000007
    i = i + 1
  terminal.write(to_string(check) + " " + to_string(len(kept)) + "\n")
