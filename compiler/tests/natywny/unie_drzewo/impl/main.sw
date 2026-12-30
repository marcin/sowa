type Tree = Leaf | Node(l: Tree, v: Int, tag: String, r: Tree)

fn insert(t: Tree, v: Int) -> Tree
  match t
    Leaf => return Node(l: Leaf, v: v, tag: "węzeł z długim opisem numer " + to_string(v), r: Leaf)
    Node n =>
      if v < n.v
        return n with l: insert(n.l, v)
      if v > n.v
        return n with r: insert(n.r, v)
      return n

fn total(t: Tree) -> Int
  match t
    Leaf => return 0
    Node n => return total(n.l) + n.v + total(n.r)

fn depth(t: Tree) -> Int
  match t
    Leaf => return 0
    Node n =>
      a = depth(n.l)
      b = depth(n.r)
      if a > b
        return a + 1
      return b + 1

fn inorder(t: Tree) -> List<Int>
  match t
    Leaf => return []
    Node n => return inorder(n.l) + [n.v] + inorder(n.r)

fn mirror(t: Tree) -> Tree
  match t
    Leaf => return t
    Node n => return n with l: mirror(n.r), r: mirror(n.l)

fn main(terminal: Terminal)
  var t = Leaf
  var i = 1
  while i <= 40
    t = insert(t, i * 17 % 41)
    i = i + 1
  old = t
  t = insert(t, 100)
  terminal.write(to_string(total(old)) + " " + to_string(total(t)) + " " + to_string(depth(t)) + "\n")
  terminal.write(to_json(inorder(t)) + "\n")
  m = mirror(t)
  terminal.write(to_json(inorder(m)) + "\n")
  terminal.write(to_string(mirror(m) == t) + to_string(m == t) + to_string(m != t) + to_string(old == t) + to_string(insert(old, 100) == t) + to_string(t is Node) + to_string(t is Leaf) + "\n")
  terminal.write(to_json(insert(insert(Leaf, 2), 1)) + "\n")
  var k = 0
  var sum = 0
  while k < 2000
    u = insert(t, k % 150)
    sum = sum + total(u) - total(t)
    k = k + 1
  terminal.write(to_string(sum) + " " + to_string(total(t)) + "\n")
