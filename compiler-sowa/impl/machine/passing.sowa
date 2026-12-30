type RegCopy
  to: Int
  from: Int

fn argument_places(f: Func, args: List<Operand>) -> List<Int>
  var ints = 0
  var floats = 0
  var out = []
  for a in args
    if operand_is_float(f, a)
      out = out + [floats]
      floats = floats + 1
    else
      out = out + [ints]
      ints = ints + 1
  return out

fn operand_is_float(f: Func, value: Operand) -> Bool
  match value
    InReg r => return at(f.regs, r.reg) is FloatClass
    _ => return false

fn param_places(f: Func) -> List<Int>
  return argument_places(f, f.params.map(p => InReg(reg: p)))

fn param_place(f: Func, reg: Int) -> Int
  places = param_places(f)
  var i = 0
  while at(f.params, i) != reg
    i = i + 1
  return at(places, i)

fn early_exits(f: Func) -> List<Int>
  var out = []
  for e in f.early
    exit = early_value(f, e.value) + set_int(1, 0) + [return_word()]
    skip = jump_if(opposite(compare_code(e.cc))) + near_distance(len(exit) + 1)
    out = out + early_compare(f, param_place(f, e.param), e.against) + [skip] + exit
  return out

fn early_compare(f: Func, n: Int, against: Operand) -> List<Int>
  match against
    Imm x => return compare_int(n, x.value, s1())
    WideImm x => return compare_wide(n, Wide(high: x.high, low: x.low), s1())
    InReg r => return [compare_regs(n, param_place(f, r.reg))]

fn early_value(f: Func, value: Operand) -> List<Int>
  match value
    Imm x => return set_int(0, x.value)
    WideImm x => return set_wide(0, Wide(high: x.high, low: x.low))
    InReg r => return copy_int(0, param_place(f, r.reg))

fn take_params(frame: Frame) -> List<Int>
  places = param_places(frame.func)
  var out = []
  var ints = []
  var floats = []
  var i = 0
  for reg in frame.func.params
    from = at(places, i)
    match at(frame.homes.homes, reg)
      RegHome h =>
        if is_float(frame, reg)
          floats = floats + [RegCopy(to: h.p, from: from)]
        else
          ints = ints + [RegCopy(to: h.p, from: from)]
      _ => out = out + keep(frame, reg, from)
    i = i + 1
  return out + copy_all(ints, false) + copy_all(floats, true)

fn pass_args(frame: Frame, args: List<Operand>) -> List<Int>
  places = argument_places(frame.func, args)
  var ints = []
  var floats = []
  // Stałe i wartości z ramki idą na końcu, żeby nie zniszczyć rejestrów, z których trzeba jeszcze czytać.
  var late = []
  var i = 0
  for a in args
    to = at(places, i)
    match a
      InReg r =>
        match at(frame.homes.homes, r.reg)
          RegHome h =>
            if is_float(frame, r.reg)
              floats = floats + [RegCopy(to: to, from: h.p)]
            else
              ints = ints + [RegCopy(to: to, from: h.p)]
          _ =>
            if is_float(frame, r.reg)
              late = late + fetch_float(frame, r.reg, to).words
            else
              late = late + fetch(frame, r.reg, to).words
      Imm x => late = late + set_int(to, x.value)
      WideImm x => late = late + set_wide(to, Wide(high: x.high, low: x.low))
    i = i + 1
  return copy_all(ints, false) + copy_all(floats, true) + late

// Równoczesne przepisanie rejestrów; cykl rozcina rejestr roboczy.
fn copy_all(copies: List<RegCopy>, float: Bool) -> List<Int>
  example hex(copy_all([RegCopy(to: 0, from: 1), RegCopy(to: 1, from: 0)], false)) == "aa0103f0 aa0003e1 aa1003e0"

  var tmp = s0()
  if float
    tmp = 31
  var left = copies.filter(c => c.to != c.from)
  var out = []
  while len(left) > 0
    k = free_copy(left)
    if k >= 0
      out = out + copy_reg(float, at(left, k).to, at(left, k).from)
      left = without(left, k)
    else
      from = at(left, 0).from
      out = out + copy_reg(float, tmp, from)
      left = redirected(left, from, tmp)
  return out

// Pierwsze przepisanie do rejestru, którego nikt już nie czyta; -1, gdy takiego nie ma.
fn free_copy(copies: List<RegCopy>) -> Int
  var i = 0
  for c in copies
    if len(copies.filter(x => x.from == c.to)) == 0
      return i
    i = i + 1
  return -1

// Na miejsce usuniętego elementu wchodzi ostatni.
fn without(copies: List<RegCopy>, k: Int) -> List<RegCopy>
  last = len(copies) - 1
  var out = []
  var i = 0
  for c in copies
    if i == k && k != last
      out = out + [at(copies, last)]
    else if i != k && i != last
      out = out + [c]
    i = i + 1
  return out

fn redirected(copies: List<RegCopy>, from: Int, to: Int) -> List<RegCopy>
  var out = []
  for c in copies
    if c.from == from
      out = out + [RegCopy(to: c.to, from: to)]
    else
      out = out + [c]
  return out
