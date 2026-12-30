fn fib(n: Int) -> Int
  if n < 2
    return n
  return fib(n - 1) + fib(n - 2)

fn even(n: Int) -> Bool
  if n == 0
    return true
  return odd(n - 1)

fn odd(n: Int) -> Bool
  if n == 0
    return false
  return even(n - 1)

fn sumr(xs: List<Int>, i: Int) -> Int
  if i >= len(xs)
    return 0
  return at(xs, i) + sumr(xs, i + 1)

fn build(n: Int, acc: List<String>) -> List<String>
  if n == 0
    return acc
  return build(n - 1, acc + ["element numer " + to_string(n)])

fn rep(s: String, n: Int) -> String
  if n == 0
    return ""
  return s + rep(s, n - 1)

fn ack(m: Int, n: Int) -> Int
  if m == 0
    return n + 1
  if n == 0
    return ack(m - 1, 1)
  return ack(m - 1, ack(m, n - 1))

fn perms(prefix: String, rest: List<String>) -> List<String>
  if len(rest) == 0
    return [prefix]
  var out = []
  for c in rest
    out = out + perms(prefix + c, rest.filter(x => x != c))
  return out

type Tree = Leaf | Node(l: Tree, v: Int, r: Tree)

fn insert(t: Tree, v: Int) -> Tree
  match t
    Leaf => return Node(l: Leaf, v: v, r: Leaf)
    Node n =>
      if v < n.v
        return n with l: insert(n.l, v)
      if v > n.v
        return n with r: insert(n.r, v)
      return t

fn inorder(t: Tree) -> List<Int>
  match t
    Leaf => return []
    Node n => return inorder(n.l) + [n.v] + inorder(n.r)

fn height(t: Tree) -> Int
  match t
    Leaf => return 0
    Node n =>
      a = height(n.l)
      b = height(n.r)
      if a > b
        return a + 1
      return b + 1

fn down(n: Int) -> Int
  if n == 0
    return 0
  return down(n - 1) + 1

fn main(terminal: Terminal)
  terminal.write(to_string(fib(20)) + "\n")
  terminal.write(to_string(even(1000)) + to_string(odd(777)) + "\n")
  terminal.write(to_string(sumr([1, 2, 3, 4, 5], 0)) + "\n")
  terminal.write(join(build(5, []), "; ") + "\n")
  terminal.write(rep("ab", 30) + "\n")
  terminal.write(to_string(ack(2, 5)) + "\n")
  terminal.write(join(perms("", ["a", "b", "c", "d"]), " ") + "\n")
  var t = Leaf
  var x = 7
  var snap = t
  var i = 0
  while i < 60
    x = (x * 31 + 17) % 101
    t = insert(t, x)
    if i == 5
      snap = t
    i = i + 1
  terminal.write(to_json(inorder(t)) + "\n")
  terminal.write(to_json(inorder(snap)) + "\n")
  terminal.write(to_string(height(t)) + "\n")
  terminal.write(to_string(down(5000)) + "\n")
