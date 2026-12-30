fn build(n: Int, piece: String) -> String
  var out = ""
  var i = 0
  while i < n
    out = out + piece
    i = i + 1
  return out

fn main(terminal: Terminal)
  for n in [0, 1, 3, 15, 16, 100]
    s = build(n, "a")
    terminal.write(to_string(len(s)) + " " + s + "\n")
  u = build(200, "żó")
  terminal.write(to_string(len(u)) + "\n")
  var acc = "start"
  var snapshots = []
  for i in [1, 2, 3, 4, 5, 6, 7, 8]
    acc = acc + "-" + to_string(i)
    snapshots = snapshots + [acc]
  terminal.write(join(snapshots, "\n") + "\n")
  var self = "xy"
  for i in [1, 2, 3, 4]
    self = self + self
    self = self + to_string(i)
  terminal.write(self + "\n")
  var keep = "0123456789abcdefgh"
  old = keep
  keep = keep + "!"
  keep = keep + keep + old
  terminal.write(old + " " + keep + "\n")
  var pre = "tail"
  pre = "head-" + pre
  pre = "[" + pre + "]" + pre
  terminal.write(pre + "\n")
