fn frame_of(f: Func, helpers: Helpers) -> Frame
  homes = allocate(f)
  var slots = []
  var values = 0
  for size in f.slots
    slots = slots + [values]
    values = values + size
  pairs = (len(homes.saved) + 1) / 2 + (len(homes.saved_floats) + 1) / 2
  below = (values + 8 * homes.slots + 15) / 16 * 16 + 16 * pairs
  var size = 0
  if below > 0 || homes.calls || len(f.blocks.filter(b => len(b.ins.filter(i => may_call(i))) > 0)) > 0
    size = below + 16
  return Frame(func: f, homes: homes, slots: slots, values: values, size: size, helpers: helpers, far: false)

// Zwolnienie wartości i błąd wołają funkcje runtime.
fn may_call(ins: Ins) -> Bool
  match ins
    Release => return true
    ReleaseMemory => return true
    _ => return clean_of(ins) is CleanAt

fn enter(frame: Frame) -> List<Int>
  if frame.size == 0
    return []
  pairs = saved_pairs(frame, 2835349504, 1828716544) // a9000000, 6d000000
  return add_int(sp(), sp(), -frame.size) + pairs + add_int(error_reg(), sp(), frame.size - 16)

fn leave(frame: Frame) -> List<Int>
  if frame.size == 0
    return []
  pairs = saved_pairs(frame, 2839543808, 1832910848) // a9400000, 6d400000
  return pairs + add_int(sp(), sp(), frame.size)

// Zapis albo odczyt zachowanych rejestrów, od szczytu ramki w dół. Do dużej ramki adres idzie przez s0.
fn saved_pairs(frame: Frame, int_op: Int, float_op: Int) -> List<Int>
  var base = sp()
  var start = 0
  var out = []
  if frame.size > 496
    base = s0()
    start = frame.size - 256
    out = add_int(s0(), sp(), start)
  var offset = frame.size - 16 - start
  out = out + [pair_word(int_op, 29, 30, base, offset)]
  for first in pair_starts(frame.homes.saved)
    offset = offset - 16
    out = out + [pair_word(int_op, at(frame.homes.saved, first), second(frame.homes.saved, first), base, offset)]
  for first in pair_starts(frame.homes.saved_floats)
    offset = offset - 16
    a = at(frame.homes.saved_floats, first)
    out = out + [pair_word(float_op, a, second(frame.homes.saved_floats, first), base, offset)]
  return out

fn pair_starts(regs: List<Int>) -> List<Int>
  example pair_starts([19, 20, 21]) == [0, 2]

  var out = []
  while 2 * len(out) < len(regs)
    out = out + [2 * len(out)]
  return out

// Rejestr bez pary idzie z zerem albo z roboczym d31; oba mają numer 31.
fn second(regs: List<Int>, first: Int) -> Int
  if first + 1 < len(regs)
    return at(regs, first + 1)
  return 31

fn pair_word(op: Int, a: Int, b: Int, base: Int, offset: Int) -> Int
  return op + offset / 8 * 32768 + b * 1024 + base * 32 + a

fn is_float(frame: Frame, reg: Int) -> Bool
  return at(frame.func.regs, reg) is FloatClass

fn fetch(frame: Frame, reg: Int, tmp: Int) -> Loaded
  match at(frame.homes.homes, reg)
    RegHome h => return Loaded(p: h.p, words: [])
    FrameHome h => return Loaded(p: tmp, words: load(SizeX, tmp, sp(), frame.values + 8 * h.slot))
    NoHome => return Loaded(p: zero(), words: [])

fn fetch_float(frame: Frame, reg: Int, tmp: Int) -> Loaded
  match at(frame.homes.homes, reg)
    RegHome h => return Loaded(p: h.p, words: [])
    FrameHome h => return Loaded(p: tmp, words: load(SizeD, tmp, sp(), frame.values + 8 * h.slot))
    NoHome => return Loaded(p: tmp, words: [])

fn fetch_operand(frame: Frame, value: Operand, tmp: Int) -> Loaded
  match value
    InReg r => return fetch(frame, r.reg, tmp)
    Imm x =>
      if x.value == 0
        return Loaded(p: zero(), words: [])
      return Loaded(p: tmp, words: set_int(tmp, x.value))
    WideImm x => return Loaded(p: tmp, words: set_wide(tmp, Wide(high: x.high, low: x.low)))

fn result_reg(frame: Frame, reg: Int, tmp: Int) -> Int
  match at(frame.homes.homes, reg)
    RegHome h => return h.p
    _ => return tmp

fn keep(frame: Frame, reg: Int, p: Int) -> List<Int>
  match at(frame.homes.homes, reg)
    FrameHome h =>
      if is_float(frame, reg)
        return store(SizeD, p, sp(), frame.values + 8 * h.slot)
      return store(SizeX, p, sp(), frame.values + 8 * h.slot)
    _ => return []

fn spot(frame: Frame, memory: Memory, tmp: Int) -> Spot
  match memory
    SlotAt m => return Spot(base: sp(), offset: at(frame.slots, m.slot) + m.offset, words: [])
    RegAt m =>
      base = fetch(frame, m.reg, tmp)
      return Spot(base: base.p, offset: m.offset, words: base.words)
