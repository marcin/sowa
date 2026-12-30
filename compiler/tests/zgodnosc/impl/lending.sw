fn count_tag(tags: List<String>, tag: String) -> Int
  var n = 0
  for t in tags
    if t == tag
      n = n + 1
  return n

fn count_tags(tags: List<String>, first: String, second: String) -> Int
  if first == second
    return count_tag(tag: first, tags: tags)
  return count_tag(tags, first) + count_tag(tag: second, tags: tags)

fn tag_kinds(people: List<Person>) -> List<String>
  var out = []
  for p in people
    for t in p.tags
      if count_tag(out, t) == 0 && len(people) > 0
        out = out + [t]
  return out

fn even_size(items: List<Int>, i: Int) -> Bool
  if i == len(items)
    return true
  return odd_size(items, i + 1)

fn odd_size(items: List<Int>, i: Int) -> Bool
  if i == len(items)
    return false
  return even_size(items, i + 1)

fn short_badge(p: Person) -> String
  return p.name + " (" + to_string(len(p.tags)) + ")"

fn badge(p: Person, short: Bool) -> String
  if short
    return short_badge(p)
  return p.name + "!"

fn called(p: Person, keep: Bool) -> Person
  if keep
    return p
  return p with name: badge(p, false)

fn greeting(p: Person) -> String
  other = called(p, false)
  name = badge(called(p, true), false)
  if other.name != name
    return "?"
  return other.name + join(p.tags, "+")

fn guest_name(g: Guest) -> String
  match g
    Person p => return p.name
    Nobody => return "-"

fn welcome(p: Person, g: Guest) -> String
  return guest_name(p) + " i " + guest_name(g)

fn starts_like(name: String, wanted: String) -> Bool
  return starts_with(name, wanted)

fn like(names: List<String>, wanted: String) -> Int
  found = names.filter(n => starts_like(n, wanted))
  return len(found)

fn longest(names: List<String>(len(α) > 0)) -> String
  var best = ""
  for n in names
    if len(n) > len(best)
      best = n
  return best

fn longest_of(names: List<String>) -> String
  if names == []
    return "brak"
  return longest(names)

fn is_vowel(c: String) -> Bool
  return c == "a" || c == "e" || c == "o" || c == "A"

fn vowels(text: String) -> Int
  var n = 0
  for c in chars(text)
    if is_vowel(c)
      n = n + 1
  return n

fn between(low: String, c: String, high: String) -> Bool
  return low <= c && c <= high

fn dashed(text: String, n: Int) -> String
  if n == 0
    return text
  return dashed(text + "-", n - 1)
