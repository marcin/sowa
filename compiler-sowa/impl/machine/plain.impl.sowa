fn plain(frame: Frame, ins: Ins) -> List<Int>
  match ins
    LoadInt i =>
      p = result_reg(frame, i.d, s0())
      return set_int(p, i.value) + keep(frame, i.d, p)
    LoadWide i =>
      p = result_reg(frame, i.d, s0())
      return set_wide(p, Wide(high: i.high, low: i.low)) + keep(frame, i.d, p)
    LoadFloat i =>
      p = result_reg(frame, i.d, 31)
      return set_float(p, float_bits(i.value)) + keep(frame, i.d, p)
    Move i => return move_value(frame, i.d, i.from)
    IntOp i =>
      n = fetch(frame, i.left, s0())
      p = result_reg(frame, i.d, s0())
      return n.words + compute(frame, i.op, p, n.p, i.right) + keep(frame, i.d, p)
    FloatBin i =>
      n = fetch_float(frame, i.left, 30)
      m = fetch_float(frame, i.right, 31)
      p = result_reg(frame, i.d, 31)
      return n.words + m.words + [three(float_op(i.op), p, n.p, m.p)] + keep(frame, i.d, p)
    FloatUnary i => return convert(frame, float_fn(i.op), i.d, fetch_float(frame, i.value, 30), 31)
    ToFloat i => return convert(frame, 2657222656, i.d, fetch(frame, i.value, s0()), 31) // 9e620000
    FloorOf i => return convert(frame, 2658140160, i.d, fetch_float(frame, i.value, 30), s0()) // 9e700000
    Load i =>
      from = spot(frame, i.at, s0())
      p = loaded_reg(frame, i.size, i.d)
      return from.words + load(i.size, p, from.base, from.offset) + keep(frame, i.d, p)
    Store i =>
      value = stored_value(frame, i.size, i.value)
      to = spot(frame, i.at, s0())
      return value.words + to.words + store(i.size, value.p, to.base, to.offset)
    LoadIndex i =>
      base = fetch(frame, i.base, s0())
      index = fetch(frame, i.index, s1())
      p = loaded_reg(frame, i.size, i.d)
      return base.words + index.words + [three(index_op(i.size), p, base.p, index.p)] + keep(frame, i.d, p)
    AddressOf i =>
      from = spot(frame, i.at, s0())
      p = result_reg(frame, i.d, s0())
      return from.words + add_int(p, from.base, from.offset) + keep(frame, i.d, p)
    CopyBytes i =>
      from = spot(frame, i.from, s0())
      to = spot(frame, i.to, s2())
      return from.words + to.words + copy_memory(to, from, i.size)
    SetIf i => return compare(frame, i.left, i.right) + set_flag(frame, i.cc, i.d)
    FloatSetIf i => return compare_floats(frame, i.left, i.right) + set_flag(frame, i.cc, i.d)
    Retain i =>
      r = fetch(frame, i.reg, s0())
      return r.words + load(SizeX, s1(), r.p, 0) + add_int(s1(), s1(), 1) + store(SizeX, s1(), r.p, 0)
    Ret i => return return_value(frame, i.value) + leave(frame) + set_int(1, 0) + [return_word()]
    _ => return []

fn set_float(p: Int, w: Wide) -> List<Int>
  if w == wide(0)
    return [2657550336 + zero() * 32 + p] // 9e670000
  return set_wide(s0(), w) + [2657550336 + s0() * 32 + p]

fn move_value(frame: Frame, d: Int, from: Int) -> List<Int>
  if is_float(frame, d)
    p = result_reg(frame, d, 31)
    q = fetch_float(frame, from, p)
    return q.words + copy_float(p, q.p) + keep(frame, d, p)
  p = result_reg(frame, d, s0())
  q = fetch(frame, from, p)
  return q.words + copy_int(p, q.p) + keep(frame, d, p)

fn float_op(op: FloatOp) -> Int
  match op
    FloatAdd => return 509618176 // 1e602800
    FloatSub => return 509622272 // 1e603800
    FloatMul => return 509609984 // 1e600800
    FloatDiv => return 509614080 // 1e601800

fn float_fn(op: FloatFn) -> Int
  match op
    FloatSqrt => return 509722624 // 1e61c000
    FloatAbs => return 509657088 // 1e60c000

// Rozkaz z jednym argumentem.
fn convert(frame: Frame, op: Int, d: Int, value: Loaded, tmp: Int) -> List<Int>
  p = result_reg(frame, d, tmp)
  return value.words + [op + value.p * 32 + p] + keep(frame, d, p)

fn loaded_reg(frame: Frame, size: Size, d: Int) -> Int
  if size is SizeD
    return result_reg(frame, d, 31)
  return result_reg(frame, d, s0())

fn stored_value(frame: Frame, size: Size, value: Operand) -> Loaded
  match value, size
    InReg r, SizeD => return fetch_float(frame, r.reg, 31)
    _, _ => return fetch_operand(frame, value, s2())

// Odczyt spod base + index * rozmiar.
fn index_op(size: Size) -> Int
  match size
    SizeB => return 945842176 // 38606800
    SizeW => return 3093329920 // b8607800
    SizeX => return 4167071744 // f8607800
    SizeD => return 4234180608 // fc607800

// 1, gdy warunek jest spełniony, a inaczej 0.
fn set_flag(frame: Frame, cc: Compare, d: Int) -> List<Int>
  p = result_reg(frame, d, s0())
  return [2594113504 + opposite(compare_code(cc)) * 4096 + p] + keep(frame, d, p) // 9a9f07e0

fn return_value(frame: Frame, value: MaybeReg) -> List<Int>
  match value
    NoReg => return []
    Reg r =>
      if is_float(frame, r.reg)
        p = fetch_float(frame, r.reg, 0)
        return p.words + copy_float(0, p.p)
      p = fetch(frame, r.reg, 0)
      return p.words + copy_int(0, p.p)
