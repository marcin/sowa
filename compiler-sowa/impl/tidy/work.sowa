fn opened(f: Func) -> Work
  code = f.order.map(b => at(f.blocks, b).ins)
  depths = f.order.map(b => at(f.blocks, b).depth)
  total = len(f.blocks)
  func = f with blocks: [], order: []
  return Work(func: func, labels: f.order, code: code, depths: depths, place: places(f.order, total), total: total)

fn closed(w: Work) -> Func
  var blocks = []
  for k in w.place
    if k >= 0
      blocks = blocks + [Block(ins: at(w.code, k), depth: at(w.depths, k))]
    else
      blocks = blocks + [Block(ins: [], depth: 0)]
  return w.func with blocks: blocks, order: w.labels

fn places(labels: List<Int>, total: Int) -> List<Int>
  var place = empty_map()
  var k = 0
  for b in labels
    place = put(place, b, k)
    k = k + 1
  return listed(place, total, -1)

fn number_at(m: Map<Int, Int>, key: Int) -> Int
  match get(m, key)
    Int n => return n
    NoKey => return 0

fn current(w: Work, done: List<List<Ins>>, k: Int) -> List<Ins>
  if k < len(done)
    return at(done, k)
  return at(w.code, k)

fn last_ins(ins: List<Ins>) -> Ins
  if len(ins) == 0
    return Ret(value: NoReg)
  return at(ins, len(ins) - 1)

fn without_last(ins: List<Ins>) -> List<Ins>
  var out = []
  for i in ins
    if len(out) + 1 < len(ins)
      out = out + [i]
  return out

fn read_counts(w: Work) -> Uses
  var reads = empty_map()
  for ins in w.code
    for i in ins
      for r in machine.reads(i)
        match get(reads, r)
          Int n => reads = put(reads, r, n + 1)
          NoKey => reads = put(reads, r, 1)
  for c in w.func.cleans
    match held_reg(c)
      Reg r => reads = put(reads, r.reg, (get(reads, r.reg) as Int or 0) + 1000)
      NoReg => _ = c
  return reads

fn write_counts(w: Work) -> Uses
  var writes = empty_map()
  for ins in w.code
    for i in ins
      match machine.written(i)
        Reg d =>
          match get(writes, d.reg)
            Int n => writes = put(writes, d.reg, n + 1)
            NoKey => writes = put(writes, d.reg, 1)
        NoReg => _ = i
  return writes

// Wartości spod kluczy 0, 1, …, count - 1.
fn listed(m: Map<Int, Int>, count: Int, missing: Int) -> List<Int>
  var out = []
  while len(out) < count
    match get(m, len(out))
      Int n => out = out + [n]
      NoKey => out = out + [missing]
  return out

fn ways_in(w: Work) -> List<Int>
  var ways = empty_map()
  for ins in w.code
    for t in machine.targets(last_ins(ins))
      match get(ways, t)
        Int n => ways = put(ways, t, n + 1)
        NoKey => ways = put(ways, t, 1)
  return listed(ways, w.total, 0)

fn without(w: Work, gone: Map<Int, Bool>) -> Work
  if len(gone) == 0
    return w
  var labels = []
  var code = []
  var depths = []
  var k = 0
  for b in w.labels
    if not has_key(gone, b)
      labels = labels + [b]
      code = code + [at(w.code, k)]
      depths = depths + [at(w.depths, k)]
    k = k + 1
  return w with labels: labels, code: code, depths: depths, place: places(labels, w.total)

fn glue(w: Work) -> Work
  ways = ways_in(w)
  var code = []
  var gone = empty_map()
  for b in w.labels
    k = len(code)
    var ins = at(w.code, k)
    if not has_key(gone, b)
      var out = []
      var next = only_next(w, ways, k, ins)
      while next >= 0
        gone = put(gone, at(w.labels, next), true)
        out = out + without_last(ins)
        ins = current(w, code, next)
        next = only_next(w, ways, k, ins)
      ins = out + ins
    code = code + [ins]
  return without((w with code: code), gone)

// Pozycja bloku, który można dokleić do k-tego, gdy ten kończy się na ins, albo -1.
fn only_next(w: Work, ways: List<Int>, k: Int, ins: List<Ins>) -> Int
  match last_ins(ins)
    Jump j =>
      next = at(w.place, j.to)
      // Do pierwszego bloku prowadzi jeszcze wejście do funkcji.
      if next != k && next != 0 && at(ways, j.to) == 1 && at(w.depths, next) == at(w.depths, k)
        return next
      return -1
    _ => return -1

fn held_reg(c: Clean) -> MaybeReg
  match c.what
    HeldReg h => return Reg(reg: h.reg)
    HeldMemory h =>
      match h.at
        RegAt m => return Reg(reg: m.reg)
        SlotAt => return NoReg

fn is_reg(o: Operand, r: Int) -> Bool
  match o
    InReg x => return x.reg == r
    _ => return false

fn opposite(cc: Compare) -> Compare
  match cc
    CcEq => return CcNe
    CcNe => return CcEq
    CcHs => return CcLo
    CcLo => return CcHs
    CcMi => return CcPl
    CcPl => return CcMi
    CcHi => return CcLs
    CcLs => return CcHi
    CcGe => return CcLt
    CcLt => return CcGe
    CcGt => return CcLe
    CcLe => return CcGt
