// Odcinki życia rejestrów kodu pośredniego. Instrukcja k ma miejsca 2k (odczyt) i 2k + 1 (zapis), a parametry
// są gotowe w miejscu 1.

// Rejestr w bloku.
type Place
  reg: Int
  block: Int

// Miejsca, w których rejestr żyje na przejściu między blokami.
type Crossing
  reg: Int
  start: Int
  finish: Int

// Przejście do bloku z bloku from, którego instrukcje kończą się przed miejscem finish. next to numer następnego
// przejścia do tego samego bloku, a -1 oznacza koniec.
type Edge
  from: Int
  finish: Int
  next: Int

fn live_ranges(f: Func) -> List<Range>
  var from = empty_map()
  var to = empty_map()
  var weight = empty_map()
  // Blok, w którym rejestr był ostatnio czytany albo zapisany.
  var seen_in = empty_map()
  var writes = []
  var early_reads = []
  for p in f.params
    from = put(from, p, 1)
    to = put(to, p, 1)
  var pos = 2
  for id in f.order
    block = at(f.blocks, id)
    step = loop_weight(block.depth)
    for ins in block.ins
      used = reads(ins)
      for r in used
        weight = put(weight, r, single((get(weight, r) as Int or 0) + step))
        to = put(to, r, pos)
        if not has_key(from, r)
          from = put(from, r, pos)
      // Sprzątanie jest po wołaniu, więc jego rejestry muszą je przeżyć.
      cleaned = cleaned_regs(f, ins)
      for r in cleaned
        to = put(to, r, pos + 1)
        if not has_key(from, r)
          from = put(from, r, pos + 1)
      for r in used + cleaned
        if (get(seen_in, r) as Int or -1) != id
          seen_in = put(seen_in, r, id)
          early_reads = early_reads + [Place(reg: r, block: id)]
      match written(ins)
        Reg d =>
          weight = put(weight, d.reg, single((get(weight, d.reg) as Int or 0) + step))
          to = put(to, d.reg, pos + 1)
          writes = writes + [Place(reg: d.reg, block: id)]
          if (get(seen_in, d.reg) as Int or -1) != id
            seen_in = put(seen_in, d.reg, id)
            if not has_key(from, d.reg)
              from = put(from, d.reg, pos + 1)
        NoReg => _ = ins
      pos = pos + 2
  for x in crossings(f, early_reads, writes)
    from = put(from, x.reg, smaller(get(from, x.reg) as Int or x.start, x.start))
    to = put(to, x.reg, larger(get(to, x.reg) as Int or x.finish, x.finish))
  var out = []
  var r = 0
  while r < len(f.regs)
    match get(from, r)
      Int start =>
        out = out + [Range(reg: r, from: start, to: get(to, r) as Int or start, weight: get(weight, r) as Int or 0)]
      _ => _ = r
    r = r + 1
  return sort_by(out, x => x.from)

fn smaller(a: Int, b: Int) -> Int
  if a < b
    return a
  return b

fn larger(a: Int, b: Int) -> Int
  if a > b
    return a
  return b

fn loop_weight(depth: Int) -> Int
  example loop_weight(0) == 1
  example loop_weight(20) == loop_weight(8)

  return shift_left(1, 3 * smaller(depth, 8))

// Wzorzec liczy wagi w liczbach z 24 bitami. Większą sumę zaokrągla do najbliższej takiej liczby, a z dwóch
// równie bliskich do tej z parzystą końcówką.
fn single(x: Int) -> Int
  example single(16777217) == 16777216
  example single(16777219) == 16777220

  if x < 16777216
    return x
  var step = 1
  while x / step >= 16777216
    step = step * 2
  low = x % step
  even = x / step % 2 == 0
  if low * 2 < step || (low * 2 == step && even)
    return x - low
  return x - low + step

// Większość wartości żyje w jednym bloku. Rejestr czytany w bloku przed zapisem żyje też od początku tego bloku
// i do końca każdego poprzedniego, i tak dalej wstecz aż do zapisu.
fn crossings(f: Func, early_reads: List<Place>, writes: List<Place>) -> List<Crossing>
  var out = []
  if len(early_reads) == 0
    return out
  count = len(f.blocks)
  // Rejestry i bloki, dla których nie trzeba szukać dalej wstecz. Para to jedna liczba: reg * count + block.
  var done = empty_map()
  var crossing = empty_map()
  for x in early_reads
    crossing = put(crossing, x.reg, true)
    done = put(done, x.reg * count + x.block, true)
  for x in writes
    if has_key(crossing, x.reg)
      done = put(done, x.reg * count + x.block, true)
  var starts = empty_map()
  var edges = []
  var last_edge = empty_map()
  var pos = 2
  for id in f.order
    ins = at(f.blocks, id).ins
    starts = put(starts, id, pos)
    pos = pos + 2 * len(ins)
    if len(ins) > 0
      for to in targets(at(ins, len(ins) - 1))
        edges = edges + [Edge(from: id, finish: pos, next: get(last_edge, to) as Int or -1)]
        last_edge = put(last_edge, to, len(edges) - 1)
  var queue = early_reads
  var i = 0
  while i < len(queue)
    x = at(queue, i)
    start = get(starts, x.block) as Int or 0
    var finish = start
    var e = get(last_edge, x.block) as Int or -1
    while e >= 0
      edge = at(edges, e)
      finish = larger(finish, edge.finish)
      pair = x.reg * count + edge.from
      if not has_key(done, pair)
        done = put(done, pair, true)
        queue = queue + [Place(reg: x.reg, block: edge.from)]
      e = edge.next
    out = out + [Crossing(reg: x.reg, start: start, finish: finish)]
    i = i + 1
  return out

fn use_cost(range: Range) -> Float
  x = to_float(range.weight) / to_float(single(range.to - range.from + 1))
  far = x * 536870913.0
  return far - (far - x)
