fn tidy_funcs(funcs: List<MaybeFunc>) -> List<MaybeFunc>
  small = funcs.map(f => small_of(f))
  return funcs.map(f => tidy_maybe(f, small))

fn tidy_maybe(f: MaybeFunc, small: List<MaybeSmall>) -> MaybeFunc
  match f
    Func g => return tidy_func(g, small)
    NoFunc => return NoFunc

fn tidy_func(f: Func, small: List<MaybeSmall>) -> Func
  pasted = inlined(f, small)
  shared = reuse(straight_all(pasted))
  used = unused(shared, read_counts(shared))
  return closed(shorten(rotate(choose(early(parity_all(used))))))

fn straight_all(w: Work) -> Work
  reads = read_counts(w)
  writes = write_counts(w)
  return w with code: w.code.map(ins => straight(ins, reads, writes))

// t = a + 1; sprawdzenie t; v = t  →  v = a + 1; sprawdzenie v. Błąd kończy funkcję, więc nikt już nie
// zobaczy, że v ma nową wartość za wcześnie.
fn straight(ins: List<Ins>, reads: Uses, writes: Uses) -> List<Ins>
  var out = []
  // Działanie z wynikiem w rejestrze made i same sprawdzenia tego wyniku po nim.
  var tail = []
  var made = -1
  for i in ins
    match i
      Move m =>
        if m.from == made && m.d != made && get(reads, made) == len(tail) && get(writes, made) == 1
          tail = tail.map(x => redirected(x, m.d))
          made = m.d
        else
          out = out + tail + [i]
          tail = []
          made = -1
      _ =>
        if made >= 0 && checked(i) == made
          tail = tail + [i]
        else
          out = out + tail
          made = movable(i)
          if made >= 0
            tail = [i]
          else
            tail = []
            out = out + [i]
  return out + tail

fn checked(i: Ins) -> Int
  match i
    CheckInt c => return c.reg
    CheckFloat c => return c.reg
    _ => return -1

// Rejestr wyniku, który można zmienić na inny, albo -1.
fn movable(i: Ins) -> Int
  match i
    IntOp x => return x.d
    FloatBin x => return x.d
    FloatUnary x => return x.d
    LoadInt x => return x.d
    LoadWide x => return x.d
    LoadFloat x => return x.d
    ToFloat x => return x.d
    Load x => return x.d
    LoadIndex x => return x.d
    MulCheck x => return x.d
    _ => return -1

fn redirected(i: Ins, d: Int) -> Ins
  match i
    IntOp x => return x with d: d
    FloatBin x => return x with d: d
    FloatUnary x => return x with d: d
    LoadInt x => return x with d: d
    LoadWide x => return x with d: d
    LoadFloat x => return x with d: d
    ToFloat x => return x with d: d
    Load x => return x with d: d
    LoadIndex x => return x with d: d
    MulCheck x => return x with d: d
    CheckInt x => return x with reg: d
    CheckFloat x => return x with reg: d
    _ => return i

fn parity_all(w: Work) -> Work
  if len(w.code.filter(ins => even_test(ins))) == 0
    return w
  reads = read_counts(w)
  writes = write_counts(w)
  return w with code: w.code.map(ins => parity(ins, reads, writes))

fn even_test(ins: List<Ins>) -> Bool
  if len(ins) < 2
    return false
  match at(ins, len(ins) - 1), at(ins, len(ins) - 2)
    Branch b, IntOp o =>
      if b.cc != CcEq && b.cc != CcNe || b.right != Imm(value: 0) || o.op != AluRem || o.d != b.left
        return false
      match o.right
        Imm k => return k.value > 1 && bit_and(k.value, k.value - 1) == 0
        _ => return false
    _, _ => return false

// x % 8 == 0  →  x & 7 == 0: to samo także dla liczb ujemnych.
fn parity(ins: List<Ins>, reads: Uses, writes: Uses) -> List<Ins>
  if not even_test(ins)
    return ins
  match at(ins, len(ins) - 2)
    IntOp o =>
      if get(reads, o.d) == 1 && get(writes, o.d) == 1
        return replaced(ins, len(ins) - 2, masked(o))
      return ins
    _ => return ins

fn replaced(ins: List<Ins>, index: Int, new: Ins) -> List<Ins>
  var out = []
  for i in ins
    if len(out) == index
      out = out + [new]
    else
      out = out + [i]
  return out

fn masked(o: IntOp) -> Ins
  match o.right
    Imm k => return o with op: AluAnd, right: Imm(value: k.value - 1)
    _ => return o

// Pętla sprawdza warunek na końcu, a nie skacze po niego na początek: jeden skok mniej na obrót.
fn rotate(w: Work) -> Work
  var code = []
  for ins in w.code
    match last_ins(ins)
      Jump j => code = code + [with_test(code, at(w.place, j.to), ins)]
      _ => code = code + [ins]
  return w with code: code

// Skok na koniec ins do wcześniejszego, krótkiego bloku k z warunkiem zastępuje kopia tego bloku.
fn with_test(done: List<List<Ins>>, k: Int, ins: List<Ins>) -> List<Ins>
  if k >= len(done)
    return ins
  head = at(done, k)
  if len(head) <= 6 && len(machine.targets(last_ins(head))) == 2
    return without_last(ins) + head
  return ins

// Krótkie drogi od wejścia do wyniku, np. `if n < 2: return n`, nie potrzebują ramki ani zachowanych rejestrów.
fn early(w: Work) -> Work
  var code = w.code
  var exits = w.func.early
  var label = at(w.labels, 0)
  var steps = 0
  while steps < 8
    steps = steps + 1
    match at(code, at(w.place, label))
      [one] =>
        match one
          Jump j => label = j.to
          Branch b =>
            match early_exit(w.func, code, w.place, b)
              Exit e =>
                exits = exits + [e.early]
                code = replaced_block(code, [Jump(to: e.to)])
                label = e.to
              NoExit => steps = 8
          _ => steps = 8
      _ => steps = 8
  return w with code: code, func: (w.func with early: exits)

fn replaced_block(code: List<List<Ins>>, first: List<Ins>) -> List<List<Ins>>
  var out = [first]
  while len(out) < len(code)
    out = out + [at(code, len(out))]
  return out

type MaybeExit = NoExit | Exit(early: Early, to: Int)

fn early_exit(f: Func, code: List<List<Ins>>, place: List<Int>, b: Branch) -> MaybeExit
  if not int_param(f, b.left) || not int_operand(f, b.right)
    return NoExit
  match known(f, code, place, b.yes), known(f, code, place, b.no)
    Known v, _ => return Exit(early: Early(cc: b.cc, param: b.left, against: b.right, value: v.value), to: b.no)
    _, Known v =>
      return Exit(early: Early(cc: opposite(b.cc), param: b.left, against: b.right, value: v.value), to: b.yes)
    _, _ => return NoExit

fn int_param(f: Func, r: Int) -> Bool
  return at(f.regs, r) == IntClass && len(f.params.filter(p => p == r)) > 0

fn int_operand(f: Func, o: Operand) -> Bool
  match o
    InReg r => return int_param(f, r.reg)
    _ => return true

type MaybeKnown = Unknown | Known(value: Operand)

// Wynik funkcji od tego bloku, gdy to stała albo parametr.
fn known(f: Func, code: List<List<Ins>>, place: List<Int>, start: Int) -> MaybeKnown
  var values = empty_map()
  var label = start
  var steps = 0
  while steps < 6
    steps = steps + 1
    for i in at(code, at(place, label))
      match i
        LoadInt x => values = put(values, x.d, Imm(value: x.value) as Operand)
        LoadWide x => values = put(values, x.d, WideImm(high: x.high, low: x.low) as Operand)
        Move x => values = put(values, x.d, value_of(values, x.from))
        Jump x => label = x.to
        Ret x =>
          match x.value
            Reg r =>
              value = value_of(values, r.reg)
              if at(f.regs, r.reg) == IntClass && int_operand(f, value)
                return Known(value: value)
              return Unknown
            NoReg => return Unknown
        _ => return Unknown
  return Unknown

fn value_of(values: Map<Int, Operand>, r: Int) -> Operand
  match get(values, r)
    NoKey => return InReg(reg: r)
    Operand o => return o

// Skok do bloku, który tylko skacze dalej, idzie od razu do celu. Bloki, do których nic nie prowadzi, znikają.
fn shorten(w: Work) -> Work
  var ends = empty_map()
  for b in w.labels
    ends = put(ends, b, end_of(w.code, w.place, b))
  code = w.code.map(ins => shortened(ins, ends))
  var seen = empty_map()
  var todo = [at(w.labels, 0)]
  var k = 0
  while k < len(todo)
    b = at(todo, k)
    k = k + 1
    if not has_key(seen, b)
      seen = put(seen, b, true)
      todo = todo + machine.targets(last_ins(at(code, at(w.place, b))))
  var gone = empty_map()
  for b in w.labels
    if not has_key(seen, b)
      gone = put(gone, b, true)
  return without((w with code: code), gone)

fn end_of(code: List<List<Ins>>, place: List<Int>, start: Int) -> Int
  var label = start
  var steps = 0
  while steps < 8
    steps = steps + 1
    match at(code, at(place, label))
      [one] =>
        match one
          Jump j => label = j.to
          _ => return label
      _ => return label
  return label

fn shortened(ins: List<Ins>, ends: Map<Int, Int>) -> List<Ins>
  last = last_ins(ins)
  short = short_jump(last, ends)
  if short == last
    return ins
  return without_last(ins) + [short]

fn short_jump(last: Ins, ends: Map<Int, Int>) -> Ins
  match last
    Jump j => return Jump(to: number_at(ends, j.to))
    Branch b => return b with yes: number_at(ends, b.yes), no: number_at(ends, b.no)
    FloatBranch b => return b with yes: number_at(ends, b.yes), no: number_at(ends, b.no)
    _ => return last
