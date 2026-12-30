fn small_of(f: MaybeFunc) -> MaybeSmall
  match f
    NoFunc => return NotSmall
    Func g =>
      var size = 0
      var written = empty_map()
      for b in g.order
        for i in at(g.blocks, b).ins
          size = size + weight(i)
          match machine.written(i)
            Reg d => written = put(written, d.reg, true)
            NoReg => _ = i
        if size > 40
          return NotSmall
      if sum(g.slots) > 256
        return NotSmall
      return Small(func: g, size: size, written: written)

fn weight(i: Ins) -> Int
  match i
    Jump => return 0
    Ret => return 0
    Move => return 0
    LoadInt => return 0
    LoadWide => return 0
    CallFn c => return 2 + len(c.args)
    CopyBytes => return 3
    Release => return 3
    ReleaseMemory => return 3
    Retain => return 3
    _ => return 1

type MaybePaste = NoPaste | Paste(small: Small, args: List<Operand>, result: MaybeReg, err: Int)

fn pasted_call(i: Ins, small: List<MaybeSmall>, room: Int) -> MaybePaste
  match i
    CallFn c =>
      match c.target, c.clean
        FnTarget t, CleanAt err =>
          match at(small, t.id)
            Small g =>
              if g.size <= room
                return Paste(small: g, args: c.args, result: c.result, err: err.id)
              return NoPaste
            NotSmall => return NoPaste
        _, _ => return NoPaste
    _ => return NoPaste

fn inlined(f: Func, small: List<MaybeSmall>) -> Work
  slot = len(f.slots)
  var labels = []
  var code = []
  var depths = []
  var total = len(f.blocks)
  var regs = f.regs
  var slots = f.slots
  var cleans = f.cleans
  // Ile kodu może jeszcze przybyć, w instrukcjach.
  var room = 400
  for b in f.order
    depth = at(f.blocks, b).depth
    var label = b
    var out = []
    for i in at(f.blocks, b).ins
      match pasted_call(i, small, room)
        NoPaste => out = out + [i]
        Paste p =>
          g = p.small.func
          room = room - p.small.size
          first = total
          next = first + len(g.blocks)
          passed = passed_args(p, len(regs), out)
          m = passed.moved with slot: slot, clean: len(cleans), err: p.err, label: first
          regs = regs + g.regs
          slots = shared_slots(slots, slot, g.slots)
          cleans = cleans + g.cleans.map(c => moved_held(m, c))
          labels = labels + [label]
          code = code + [out + passed.ins + [Jump(to: first + at(g.order, 0))]]
          depths = depths + [depth]
          for x in g.order
            block = at(g.blocks, x)
            labels = labels + [first + x]
            code = code + [moved_block(m, block.ins, p.result, next)]
            depths = depths + [block.depth + depth]
          total = next + 1
          label = next
          out = []
    labels = labels + [label]
    code = code + [out]
    depths = depths + [depth]
  func = f with blocks: [], order: [], regs: regs, slots: slots, cleans: cleans
  w = Work(func: func, labels: labels, code: code, depths: depths, place: places(labels, total), total: total)
  if room < 400
    return glue(w)
  return w

// Wklejone funkcje nie działają naraz, więc dzielą te same miejsca w ramce od numeru from.
fn shared_slots(slots: List<Int>, from: Int, more: List<Int>) -> List<Int>
  example shared_slots([8, 16, 24], 1, [32, 8, 40]) == [8, 32, 24, 40]

  var out = []
  while len(out) < len(slots) || len(out) < from + len(more)
    mine = size_at(slots, len(out))
    theirs = size_at(more, len(out) - from)
    if theirs > mine
      out = out + [theirs]
    else
      out = out + [mine]
  return out

fn size_at(slots: List<Int>, k: Int) -> Int
  if k < 0 || k >= len(slots)
    return 0
  return at(slots, k)

// Nowe numery wszystkiego, co należy do wklejanej funkcji.
type Moved
  // Rejestr r to base + r, chyba że parametr czyta wprost rejestr wołającego.
  base: Int
  same: Map<Int, Int>
  // Rejestry wołającego, o których wiadomo, na jakie miejsce w ramce wskazują.
  places: Map<Int, Memory>
  slot: Int
  clean: Int
  err: Int
  label: Int

type Passed
  moved: Moved
  ins: List<Ins>

fn passed_args(p: Paste, base: Int, before: List<Ins>) -> Passed
  var same = empty_map()
  var places = empty_map()
  var out = []
  var k = 0
  for a in p.args
    if k < len(p.small.func.params)
      param = at(p.small.func.params, k)
      match a
        Imm x => out = out + [LoadInt(d: base + param, value: x.value)]
        WideImm x => out = out + [LoadWide(d: base + param, high: x.high, low: x.low)]
        InReg r =>
          if has_key(p.small.written, param)
            out = out + [Move(d: base + param, from: r.reg)]
          else
            same = put(same, param, r.reg)
            match place(before, r.reg)
              Place at => places = put(places, r.reg, at.at)
              NoPlace => _ = r
    k = k + 1
  return Passed(moved: Moved(base: base, same: same, places: places, slot: 0, clean: 0, err: 0, label: 0), ins: out)

type MaybePlace = NoPlace | Place(at: Memory)

// Miejsce w ramce, którego adres trzyma rejestr.
fn place(ins: List<Ins>, r: Int) -> MaybePlace
  var k = len(ins) - 1
  while k >= 0
    i = at(ins, k)
    if machine.written(i) == Reg(reg: r)
      match i
        AddressOf a =>
          match a.at
            SlotAt s => return Place(at: s)
            RegAt => return NoPlace
        _ => return NoPlace
    k = k - 1
  return NoPlace

fn moved_block(m: Moved, ins: List<Ins>, result: MaybeReg, next: Int) -> List<Ins>
  match last_ins(ins)
    Ret r =>
      if len(ins) == 0
        return []
      body = without_last(ins).map(i => moved_ins(m, i))
      match result, r.value
        Reg d, Reg v => return body + [Move(d: d.reg, from: moved_reg(m, v.reg)), Jump(to: next)]
        _, _ => return body + [Jump(to: next)]
    _ => return ins.map(i => moved_ins(m, i))

fn moved_reg(m: Moved, r: Int) -> Int
  match get(m.same, r)
    Int own => return own
    NoKey => return m.base + r

fn moved_maybe(m: Moved, r: MaybeReg) -> MaybeReg
  match r
    Reg x => return Reg(reg: moved_reg(m, x.reg))
    NoReg => return NoReg

fn moved_operand(m: Moved, o: Operand) -> Operand
  match o
    InReg r => return InReg(reg: moved_reg(m, r.reg))
    _ => return o

fn moved_memory(m: Moved, at: Memory) -> Memory
  match at
    SlotAt s => return s with slot: s.slot + m.slot
    RegAt r =>
      reg = moved_reg(m, r.reg)
      match get(m.places, reg)
        NoKey => return RegAt(reg: reg, offset: r.offset)
        SlotAt s => return s with offset: s.offset + r.offset
        RegAt x => return x with offset: x.offset + r.offset

// Po własnym sprzątaniu funkcji idzie sprzątanie wołającego.
fn moved_clean(m: Moved, id: Int) -> Int
  if id < 0
    return m.err
  return id + m.clean

fn moved_held(m: Moved, c: Clean) -> Clean
  match c.what
    HeldReg h => return c with what: HeldReg(reg: moved_reg(m, h.reg)), next: moved_clean(m, c.next)
    HeldMemory h => return c with what: HeldMemory(at: moved_memory(m, h.at)), next: moved_clean(m, c.next)

fn moved_why(m: Moved, w: Why) -> Why
  match w
    WhyInt x => return WhyInt(reg: moved_reg(m, x.reg))
    WhyRem x => return WhyRem(reg: moved_reg(m, x.reg))
    WhyAt x => return WhyAt(index: moved_reg(m, x.index), length: moved_reg(m, x.length))
    _ => return w

fn moved_ins(m: Moved, i: Ins) -> Ins
  match i
    LoadInt x => return x with d: moved_reg(m, x.d)
    LoadWide x => return x with d: moved_reg(m, x.d)
    LoadFloat x => return x with d: moved_reg(m, x.d)
    DataAt x => return x with d: moved_reg(m, x.d)
    CodeAt x => return x with d: moved_reg(m, x.d)
    OneAt x => return x with d: moved_reg(m, x.d)
    Retain x => return Retain(reg: moved_reg(m, x.reg))
    Release x => return x with reg: moved_reg(m, x.reg)
    Move x => return Move(d: moved_reg(m, x.d), from: moved_reg(m, x.from))
    FloatUnary x => return x with d: moved_reg(m, x.d), value: moved_reg(m, x.value)
    ToFloat x => return x with d: moved_reg(m, x.d), value: moved_reg(m, x.value)
    FloorOf x => return x with d: moved_reg(m, x.d), value: moved_reg(m, x.value)
    IntOp x => return x with d: moved_reg(m, x.d), left: moved_reg(m, x.left), right: moved_operand(m, x.right)
    SetIf x => return x with d: moved_reg(m, x.d), left: moved_reg(m, x.left), right: moved_operand(m, x.right)
    Select x =>
      y = x with d: moved_reg(m, x.d), left: moved_reg(m, x.left), right: moved_operand(m, x.right)
      return y with yes: moved_reg(m, x.yes), no: moved_maybe(m, x.no)
    MulCheck x =>
      y = x with d: moved_reg(m, x.d), left: moved_reg(m, x.left), right: moved_operand(m, x.right)
      return y with clean: moved_clean(m, x.clean)
    FloatBin x => return x with d: moved_reg(m, x.d), left: moved_reg(m, x.left), right: moved_reg(m, x.right)
    FloatSetIf x => return x with d: moved_reg(m, x.d), left: moved_reg(m, x.left), right: moved_reg(m, x.right)
    LoadIndex x => return x with d: moved_reg(m, x.d), base: moved_reg(m, x.base), index: moved_reg(m, x.index)
    Load x => return x with d: moved_reg(m, x.d), at: moved_memory(m, x.at)
    AddressOf x => return x with d: moved_reg(m, x.d), at: moved_memory(m, x.at)
    Store x => return x with value: moved_operand(m, x.value), at: moved_memory(m, x.at)
    CopyBytes x => return x with to: moved_memory(m, x.to), from: moved_memory(m, x.from)
    CallFn x =>
      y = x with args: x.args.map(a => moved_operand(m, a)), result: moved_maybe(m, x.result)
      match x.clean
        CleanAt c => return y with clean: CleanAt(id: moved_clean(m, c.id))
        NoClean => return y
    CheckInt x => return x with reg: moved_reg(m, x.reg), clean: moved_clean(m, x.clean)
    CheckFloat x => return x with reg: moved_reg(m, x.reg), clean: moved_clean(m, x.clean)
    Fail x => return x with error: moved_reg(m, x.error), clean: moved_clean(m, x.clean)
    Trap x =>
      y = x with left: moved_reg(m, x.left), right: moved_operand(m, x.right)
      return y with why: moved_why(m, x.why), clean: moved_clean(m, x.clean)
    ReleaseMemory x => return x with at: moved_memory(m, x.at)
    Jump x => return Jump(to: x.to + m.label)
    Branch x =>
      y = x with left: moved_reg(m, x.left), right: moved_operand(m, x.right)
      return y with yes: x.yes + m.label, no: x.no + m.label
    FloatBranch x =>
      y = x with left: moved_reg(m, x.left), right: moved_reg(m, x.right)
      return y with yes: x.yes + m.label, no: x.no + m.label
    Ret x => return Ret(value: moved_maybe(m, x.value))
