fn p(t: Terminal, b: Bytes)
  t.write(to_hex(b) + " " + to_string(len(b)) + "\n")

fn txt(b: Bytes) -> String
  match to_text(b)
    String s => return "tekst " + s
    NotText => return "nie tekst"

fn main(terminal: Terminal)
  a = bytes([72, 105])
  e = bytes([])
  u = to_bytes("zażółć gęślą jaźń, długi tekst")
  p(terminal, a)
  p(terminal, e)
  p(terminal, u)
  p(terminal, a + u + e + a)
  terminal.write(txt(a) + "\n" + txt(bytes([255, 254])) + "\n" + txt(e) + "\n" + txt(u) + "\n")
  terminal.write(to_string(at(a, 0)) + " " + to_string(at(u, len(u) - 1)) + "\n")
  terminal.write(to_string(a == to_bytes("Hi")) + to_string(a != e) + "\n")
  var acc = bytes([])
  var i = 0
  while i < 40
    acc = acc + bytes([i * 6 % 256])
    i = i + 1
  p(terminal, acc)
  var s = 0
  for k in [0, 5, 39]
    s = s + at(acc, k)
  terminal.write(to_string(s) + "\n")
  keep = acc
  acc = acc + acc
  p(terminal, keep)
  p(terminal, acc)
