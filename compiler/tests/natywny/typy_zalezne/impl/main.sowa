type Range
  lo: Int
  hi: Int

fn clamp(lo: Int, hi: Int(α >= lo), x: Int) -> Int(α >= lo && α <= hi)
  if x < lo
    return lo
  if x > hi
    return hi
  return x

fn pick(xs: List<String>, i: Int(α >= 0 && α < len(xs))) -> String
  return at(xs, i)

fn pad(s: String, w: Int(α >= len(s))) -> String(len(α) == w)
  return pad_left(s, w, " ")

fn upto(n: Int, xs: List<Int(α <= n)>) -> Int
  return sum(xs) + n * 0

fn grow(x: Int) -> Int(α > x)
  var y = x
  y = y + 1
  return y

fn keep(s: String) -> String(len(α) >= len(s))
  var t = s
  t = t + "!"
  return t

fn main(terminal: Terminal)
  terminal.write(to_string(clamp(1, 10, 50)) + to_string(clamp(1, 10, -5)) + to_string(clamp(5, 5, 7)) + "\n")
  terminal.write(pick(["a", "b", "długi element listy łańcuchów"], 2) + "\n")
  terminal.write("[" + pad("ab", 5) + "]\n")
  terminal.write(to_string(upto(5, [1, 5, 2])) + " " + to_string(grow(3)) + " " + keep("x") + "\n")
  terminal.write(pick(["a"], 1) + "\n")
