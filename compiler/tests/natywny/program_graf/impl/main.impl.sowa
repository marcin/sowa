type Edge
  to: String
  w: Int

type Dist
  node: String
  d: Int
  path: List<String>

fn add_edge(g: Map<String, List<Edge>>, a: String, b: String, w: Int) -> Map<String, List<Edge>>
  es = get(g, a) as List<Edge> or []
  return put(g, a, es + [Edge(to: b, w: w)])

fn neighbors(g: Map<String, List<Edge>>, n: String) -> List<Edge>
  return get(g, n) as List<Edge> or []

fn shortest(g: Map<String, List<Edge>>, start: String) -> Map<String, Dist>
  var best = put(empty_map(), start, Dist(node: start, d: 0, path: [start]))
  var done = empty_map()
  var queue = [start]
  while len(queue) > 0
    sorted = sort_by(queue, n => cost(best, n))
    cur = at(sorted, 0)
    queue = sorted.filter(n => n != cur)
    if not has_key(done, cur)
      done = put(done, cur, true)
      here = get(best, cur) as Dist or return best
      for e in neighbors(g, cur)
        nd = here.d + e.w
        if nd < cost(best, e.to)
          best = put(best, e.to, Dist(node: e.to, d: nd, path: here.path + [e.to]))
          queue = queue + [e.to]
  return best

fn cost(best: Map<String, Dist>, n: String) -> Int
  match get(best, n)
    Dist d => return d.d
    NoKey => return 1000000000

fn reachable(g: Map<String, List<Edge>>, n: String, seen: List<String>) -> List<String>
  if seen.filter(s => s == n) != []
    return seen
  var out = seen + [n]
  for e in neighbors(g, n)
    out = reachable(g, e.to, out)
  return out

fn main(terminal: Terminal)
  cities = ["Warszawa", "Kraków", "Gdańsk", "Wrocław", "Poznań", "Łódź", "Szczecin", "Lublin", "Białystok", "Zielona Góra nad Odrą"]
  var g = empty_map()
  var i = 0
  for a in cities
    var j = 0
    for b in cities
      w = (i * 7 + j * 13 + i * j) % 23 + 1
      if i != j && (i * 3 + j) % 4 == 0
        g = add_edge(g, a, b, w)
        g = add_edge(g, b, a, w + 1)
      j = j + 1
    i = i + 1
  g = add_edge(g, "Lublin", "Wyspa", 3)
  for start in ["Warszawa", "Szczecin", "Wyspa"]
    best = shortest(g, start)
    terminal.write("z " + start + ":\n")
    for k in keys(best)
      d = get(best, k) as Dist or return
      terminal.write("  " + d.node + " " + to_string(d.d) + " " + join(d.path, " > ") + "\n")
    terminal.write("  osiągalne: " + to_string(len(reachable(g, start, []))) + " z " + to_string(len(cities) + 1) + "\n")
  degrees = keys(g).map(k => len(neighbors(g, k)))
  terminal.write(to_json(degrees) + " " + to_string(sum(degrees)) + "\n")
