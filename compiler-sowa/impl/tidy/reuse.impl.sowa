// LoadFact: pod adresem leży wartość rejestru. SameFact: copy jest kopią of. RangeFact: Int jest w zakresie
// z tej strony (dół, góra). IndexFact: indeks mieści się w długości.
type Fact = LoadFact(size: Size, at: Memory, reg: Int)
  | OpFact(op: Alu, left: Int, right: Operand, reg: Int)
  | SameFact(copy: Int, of: Int)
  | RangeFact(reg: Int, low: Bool, high: Bool)
  | IndexFact(index: Int, length: Operand)

type Step
  ins: List<Ins>
  known: List<Fact>

fn reuse(w: Work) -> Work
  ways = ways_in(w)
  mixed = frame_escapes(w)
  var from = empty_map()
  var k = 0
  for ins in w.code
    for t in machine.targets(last_ins(ins))
      from = put(from, t, k)
    k = k + 1
  var code = []
  // Fakty na końcu kolejnych bloków.
  var ends = []
  for ins in w.code
    b = at(w.labels, len(code))
    var known = []
    if len(code) > 0 && at(ways, b) == 1
      before = number_at(from, b)
      if before < len(ends)
        known = at(ends, before)
    var out = []
    for i in ins
      s = step(known, i, mixed)
      out = out + s.ins
      known = s.known
    code = code + [out]
    ends = ends + [known]
  return w with code: code

// Czy adres miejsca w ramce trafia gdzieś poza argumenty pomocników. Wtedy zapis do ramki może zmienić to,
// co czytamy przez rejestr.
fn frame_escapes(w: Work) -> Bool
  var frame = empty_map()
  for ins in w.code
    for i in ins
      match i
        AddressOf a =>
          if a.at is SlotAt
            frame = put(frame, a.d, true)
        _ => _ = i
  if len(frame) == 0
    return false
  for ins in w.code
    for i in ins
      if not i is CallFn
        for r in machine.reads(i)
          if has_key(frame, r)
            return true
  return false

fn step(known: List<Fact>, original: Ins, mixed: Bool) -> Step
  ins = swapped(known, original)
  match ins
    Load i =>
      had = loaded(known, i)
      if had >= 0
        return copied(known, i.d, had)
      if i.at is RegAt && machine.reads(i) == [i.d]
        return Step(ins: [i], known: forget(known, i.d))
      return Step(ins: [i], known: remember(forget(known, i.d), LoadFact(size: i.size, at: i.at, reg: i.d)))
    IntOp i =>
      had = computed(known, i)
      if had >= 0
        return copied(known, i.d, had)
      if i.left == i.d || i.right == InReg(reg: i.d)
        return Step(ins: [i], known: forget(known, i.d))
      return Step(ins: [i], known: remember(forget(known, i.d), OpFact(op: i.op, left: i.left, right: i.right, reg: i.d)))
    Move i => return copied(known, i.d, i.from)
    CheckInt i =>
      c = unchecked(known, i)
      if not c.low && not c.high
        return Step(ins: [], known: known)
      return Step(ins: [c], known: remember(known, RangeFact(reg: c.reg, low: c.low, high: c.high)))
    Trap i =>
      if i.cc == CcHs && i.why is WhyAt
        if in_range(known, i)
          return Step(ins: [], known: known)
        return Step(ins: [i], known: remember(known, IndexFact(index: i.left, length: i.right)))
      return Step(ins: [i], known: known)
    Store i =>
      after = wrote(known, i.at, 8, mixed)
      match i.value
        InReg r =>
          if i.size == SizeX || i.size == SizeD
            return Step(ins: [i], known: remember(after, LoadFact(size: i.size, at: i.at, reg: r.reg)))
          return Step(ins: [i], known: after)
        _ => return Step(ins: [i], known: after)
    CopyBytes i => return Step(ins: [i], known: wrote(known, i.to, i.size, mixed))
    // Po wołaniu nie trzymamy niczego: to, co czekałoby na użycie, zajmowałoby zachowywane rejestry.
    CallFn => return Step(ins: [ins], known: [])
    Retain => return Step(ins: [ins], known: counted(known))
    Release => return Step(ins: [ins], known: counted(known))
    ReleaseMemory => return Step(ins: [ins], known: counted(known))
    _ =>
      match machine.written(ins)
        Reg d => return Step(ins: [ins], known: forget(known, d.reg))
        NoReg => return Step(ins: [ins], known: known)

fn copied(known: List<Fact>, d: Int, from: Int) -> Step
  if d == from
    return Step(ins: [], known: known)
  return Step(ins: [Move(d: d, from: from)], known: remember(forget(known, d), SameFact(copy: d, of: from)))

// Pamiętamy najwyżej 24 fakty: starsze i tak rzadko się przydają, a dłużej trzymałyby rejestry.
fn remember(known: List<Fact>, f: Fact) -> List<Fact>
  if len(known) < 24
    return known + [f]
  var out = []
  var k = 1
  while k < len(known)
    out = out + [at(known, k)]
    k = k + 1
  return out + [f]

fn loaded(known: List<Fact>, i: Load) -> Int
  for f in known
    match f
      LoadFact x =>
        if x.size == i.size && x.at == i.at
          return x.reg
      _ => _ = f
  return -1

fn computed(known: List<Fact>, i: IntOp) -> Int
  for f in known
    match f
      OpFact x =>
        if x.left == i.left && x.op == i.op && x.right == i.right
          return x.reg
      _ => _ = f
  return -1

fn unchecked(known: List<Fact>, i: CheckInt) -> CheckInt
  var low = i.low
  var high = i.high
  for f in known
    match f
      RangeFact x =>
        if x.reg == i.reg
          low = low && not x.low
          high = high && not x.high
      _ => _ = f
  return i with low: low, high: high

fn in_range(known: List<Fact>, i: Trap) -> Bool
  for f in known
    match f
      IndexFact x =>
        if x.index == i.left && x.length == i.right
          return true
      _ => _ = f
  return false

// Rejestr dostaje nową wartość.
fn forget(known: List<Fact>, r: Int) -> List<Fact>
  for f in known
    if about(f, r)
      return known.filter(x => not about(x, r))
  // Zwykle nie ma czego zapomnieć i lista zostaje ta sama, bez kopii.
  return known

fn about(f: Fact, r: Int) -> Bool
  match f
    LoadFact x => return x.reg == r || based_on(x.at, r)
    OpFact x => return x.left == r || x.reg == r || is_reg(x.right, r)
    SameFact x => return x.copy == r || x.of == r
    RangeFact x => return x.reg == r
    IndexFact x => return x.index == r || is_reg(x.length, r)

fn based_on(m: Memory, r: Int) -> Bool
  match m
    RegAt x => return x.reg == r
    SlotAt => return false

// Zapis size bajtów pod adres.
fn wrote(known: List<Fact>, to: Memory, size: Int, mixed: Bool) -> List<Fact>
  return known.filter(f => survives(f, to, size, mixed))

fn survives(f: Fact, to: Memory, size: Int, mixed: Bool) -> Bool
  match f
    LoadFact x =>
      match x.at, to
        SlotAt a, SlotAt b => return a.slot != b.slot || apart(a.offset, x.size, b.offset, size)
        RegAt a, RegAt b => return a.reg == b.reg && apart(a.offset, x.size, b.offset, size)
        _, _ => return not mixed
    _ => return true

fn apart(offset: Int, read: Size, to: Int, size: Int) -> Bool
  return offset + bytes_of(read) <= to || to + size <= offset

fn bytes_of(size: Size) -> Int
  match size
    SizeB => return 1
    SizeW => return 4
    _ => return 8

// Zmienia się licznik któregoś bloku.
fn counted(known: List<Fact>) -> List<Fact>
  return known.filter(f => not reads_count(f))

fn reads_count(f: Fact) -> Bool
  match f
    LoadFact x =>
      match x.at
        RegAt m => return m.offset == 0
        SlotAt => return false
    _ => return false

// Czyta oryginał zamiast kopii, więc kopia często staje się zbędna.
fn swapped(known: List<Fact>, ins: Ins) -> Ins
  if not any_same(known)
    return ins
  match ins
    Move i => return i with from: origin(known, i.from)
    FloatUnary i => return i with value: origin(known, i.value)
    ToFloat i => return i with value: origin(known, i.value)
    FloorOf i => return i with value: origin(known, i.value)
    CheckInt i => return i with reg: origin(known, i.reg)
    CheckFloat i => return i with reg: origin(known, i.reg)
    IntOp i => return i with left: origin(known, i.left), right: origin_operand(known, i.right)
    SetIf i => return i with left: origin(known, i.left), right: origin_operand(known, i.right)
    MulCheck i => return i with left: origin(known, i.left), right: origin_operand(known, i.right)
    Branch i => return i with left: origin(known, i.left), right: origin_operand(known, i.right)
    FloatBin i => return i with left: origin(known, i.left), right: origin(known, i.right)
    FloatSetIf i => return i with left: origin(known, i.left), right: origin(known, i.right)
    FloatBranch i => return i with left: origin(known, i.left), right: origin(known, i.right)
    LoadIndex i => return i with base: origin(known, i.base), index: origin(known, i.index)
    Load i => return i with at: origin_memory(known, i.at)
    Store i => return i with value: origin_operand(known, i.value), at: origin_memory(known, i.at)
    CopyBytes i => return i with to: origin_memory(known, i.to), from: origin_memory(known, i.from)
    Trap i =>
      right = origin_operand(known, i.right)
      return i with left: origin(known, i.left), right: right, why: origin_why(known, i.why)
    _ => return ins

fn any_same(known: List<Fact>) -> Bool
  for f in known
    if f is SameFact
      return true
  return false

fn origin(known: List<Fact>, r: Int) -> Int
  for f in known
    match f
      SameFact x =>
        if x.copy == r
          return x.of
      _ => _ = f
  return r

fn origin_operand(known: List<Fact>, o: Operand) -> Operand
  match o
    InReg r => return InReg(reg: origin(known, r.reg))
    _ => return o

fn origin_memory(known: List<Fact>, m: Memory) -> Memory
  match m
    RegAt r => return r with reg: origin(known, r.reg)
    SlotAt => return m

fn origin_why(known: List<Fact>, w: Why) -> Why
  match w
    WhyInt x => return WhyInt(reg: origin(known, x.reg))
    WhyRem x => return WhyRem(reg: origin(known, x.reg))
    WhyAt x => return WhyAt(index: origin(known, x.index), length: origin(known, x.length))
    _ => return w

fn unused(w: Work, reads: Uses) -> Work
  var left_reads = reads
  var code = []
  for ins in w.code.reverse()
    var left = []
    for i in ins.reverse()
      d = removable(i)
      if d >= 0 && (get(left_reads, d) as Int or 0) == 0
        for r in machine.reads(i)
          left_reads = put(left_reads, r, (get(left_reads, r) as Int or 0) - 1)
      else
        left = left + [i]
    code = code + [left.reverse()]
  return w with code: code.reverse()

// Rejestr wyniku działania, które poza tym niczego nie zmienia, albo -1.
fn removable(i: Ins) -> Int
  match i
    Load x => return x.d
    Move x => return x.d
    IntOp x => return x.d
    LoadInt x => return x.d
    LoadWide x => return x.d
    SetIf x => return x.d
    _ => return -1
