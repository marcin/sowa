type Pos = Int(α > 0)
type NonEmpty = List<Int>(len(α) > 0)
type Positives = List<Pos>(len(α) > 0)

fn pos(xs: List<Int>) -> Int
  ys = xs as List<Int(α > 0)> or return -1
  return sum(ys)

fn named(xs: List<Int>) -> Int
  ys = xs as Positives or [100]
  return sum(ys)

fn block(t: Terminal, xs: List<Int>) -> Int
  ys = xs as NonEmpty or
    t.write("pusta\n")
    return 0
  return at(ys, 0)

fn sized(n: Int, xs: List<Int>) -> Int
  ys = xs as List<Int(α < n)>(len(α) == n) or return -1
  return len(ys) * n

fn main(terminal: Terminal)
  for xs in [[1, 2], [1, 0], [], [5]]
    terminal.write(to_string(pos(xs)) + " " + to_string(named(xs)) + " " + to_string(block(terminal, xs)) + " " + to_string(sized(2, xs)) + " " + to_string(xs is NonEmpty) + to_string(xs is Positives) + " " + to_json(xs) + "\n")
  terminal.write(to_string(sized(2, [1, 0])) + " " + to_string(sized(2, [1, 2])) + "\n")
  zs = [4, 0] as List<Int(100 / α > 0)> or [1]
  terminal.write(to_json(zs) + " " + to_string([4, 0] is List<Int(100 / α > 0)>) + to_string([4, 5] is List<Int(100 / α > 0)>) + "\n")
  words = ["", "słowo które ma ponad piętnaście bajtów"]
  ws = words as List<String(len(α) > 0)> or words.filter(w => len(w) > 0)
  terminal.write(to_json(ws) + to_json(words) + "\n")
