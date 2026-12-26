fn has_mark(marks: List<String>, wanted: String) -> Bool
  for m in marks
    if m == wanted
      return true
  return false

fn marked(marks: List<String>, more: String) -> List<String>
  return marks + [more]

fn common_marks(marks: List<String>, more: List<String>) -> Int
  var n = 0
  for m in more
    if has_mark(marks, m)
      n = n + 1
  return n

fn both_same(marks: List<String>) -> Int
  return common_marks(marks, marks)

fn grown_both(marks: List<String>) -> Int
  return common_marks(marks, marked(marks, "z"))

fn grown_first(marks: List<String>) -> Int
  return common_marks(marked(marks, "z"), marks)

fn marked_text(marks: List<String>, word: String) -> String
  return join(marked(marks, word), ",") + " " + to_string(has_mark(marks, word))

fn turned(first: String, second: String, n: Int) -> String
  if n == 0
    return first + second
  return turned(first: second, second: first, n: n - 1)

fn leaves(t: Shrub) -> Int
  match t
    Twig l => return 1
    Split f => return leaves(f.left) + leaves(f.right)

fn deepest(t: Shrub, depth: Int) -> Int
  match t
    Twig l => return depth
    Split f =>
      a = deepest(f.left, depth + 1)
      b = deepest(f.right, depth + 1)
      if a > b
        return a
      return b

fn all_names(t: Shrub) -> List<String>
  match t
    Twig l => return [l.name]
    Split f => return all_names(f.left) + all_names(f.right)

fn find_leaf(t: Shrub, name: String) -> FoundTwig
  match t
    Twig l =>
      if l.name == name
        return l
      return NoTwig
    Split f =>
      a = find_leaf(f.left, name)
      if a is Twig
        return a
      return find_leaf(f.right, name)

fn found_marks(t: Shrub, name: String) -> Int
  match find_leaf(t, name)
    Twig l => return len(l.marks)
    NoTwig => return 0 - 1

fn kept(words: List<String>, marks: List<String>) -> List<String>
  return words.filter(w => has_mark(marks, w))

fn word_sizes(words: List<String>) -> List<Int>
  return words.map(w => size_of(w))

fn size_of(word: String) -> Int
  if word == ""
    return 0
  return len(word)

fn last_mark(marks: List<String>, i: Int(α >= 0)) -> String
  if i >= len(marks)
    return "?"
  if i == len(marks) - 1
    return at(marks, i)
  return last_mark(marks, i + 1)

fn at_most_marks(marks: List<String>, i: Int) -> Int(α <= len(marks))
  if i > len(marks)
    return at_most_marks(marks, i - 8)
  return i

fn renamed_leaf(l: Twig, name: String) -> Twig
  return l with name: name

fn relabel(l: Twig) -> Bool
  return renamed_leaf(l, "z") == l && has_mark(l.marks, l.name)

fn put_back(marks: List<String>, out: List<String>) -> List<String>
  if has_mark(marks, "a")
    return out + ["z"]
  return out

fn same_both(marks: List<String>) -> List<String>
  var xs = put_back(marks, marks)
  xs = put_back(xs, xs)
  xs = put_back(out: xs, marks: xs)
  var i = 0
  while i < 1
    xs = put_back(xs, put_back(marks, xs))
    i = i + 1
  return xs

fn same_field(l: Twig) -> List<String>
  xs = put_back(l.marks, l.marks)
  return put_back(out: xs, marks: l.marks)

fn mark_leaf(marks: List<String>, l: Twig) -> Twig
  return l with name: l.name + "!", marks: put_back(marks, l.marks)

fn same_leaf(l: Twig) -> Twig
  return mark_leaf(l.marks, l)

fn picked_marks(marks: List<String>, i: Int, out: List<String>) -> List<String>
  if i >= len(marks)
    return out
  if at(marks, i) == "a"
    return picked_marks(marks, i + 1, out + [at(marks, i)])
  return picked_marks(marks, i + 1, out)

fn each_back(words: List<String>) -> List<List<String>>
  return words.map(w => put_back(words, [w]))

fn pick_tree(t: Shrub, u: Shrub) -> Shrub
  if leaves(t) > leaves(u)
    return t
  return u

fn pick_same(t: Shrub) -> Shrub
  return pick_tree(t, pick_tree(t, t))

fn less_text(first: String, second: String) -> String
  if first == ""
    return second
  return first + "<" + second

fn joined_same(word: String) -> String
  a = less_text(word, word)
  b = less_text(word, word + "b")
  return a + "|" + b + "|" + less_text(first: word + "b", second: word)

fn no_worse(marks: List<String>, more: List<String>) -> Int(α <= len(more))
  return common_marks(marks, more)
