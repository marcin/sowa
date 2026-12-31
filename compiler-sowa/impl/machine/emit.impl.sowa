fn translate(f: Func, helpers: Helpers) -> Piece
  frame = frame_of(f, helpers)
  piece = emit(frame)
  if piece.short
    return emit(frame with far: true)
  return piece

fn emit(frame: Frame) -> Piece
  f = frame.func
  var out = Out(
    words: early_exits(f) + enter(frame) + take_params(frame), refs: [], blocks: empty_map(), next: -1,
    jumps: [], patches: [], cold: [], released: empty_map(), compared: NotCompared,
  )
  var i = 0
  for id in f.order
    i = i + 1
    start = len(out.words)
    out = out with blocks: put(out.blocks, id, start), next: following(f.order, i), compared: NotCompared
    for ins in at(f.blocks, id).ins
      out = add_ins(frame, out, ins)
  return finish(add_cold(frame, out))

fn following(order: List<Int>, i: Int) -> Int
  if i < len(order)
    return at(order, i)
  return -1

// Wpisuje odległości skoków.
fn finish(out: Out) -> Piece
  to_blocks = out.jumps.map(j => j with to: get(out.blocks, j.to) as Int or j.at)
  jumps = sort_by(to_blocks + out.patches, j => j.at)
  var words = []
  var short = false
  // Następny skok do wpisania.
  var k = 0
  for w in out.words
    if k < len(jumps) && at(jumps, k).at == len(words)
      distance = at(jumps, k).to - len(words)
      k = k + 1
      if is_jump_word(w)
        words = words + [w + low_part(distance, 67108864)]
      else
        words = words + [w + near_distance(distance)]
        if distance < -262144 || distance >= 262144
          short = true
    else
      words = words + [w]
  return Piece(words: words, refs: out.refs, short: short)

fn add_ins(frame: Frame, before: Out, ins: Ins) -> Out
  // Wynik poprzedniego porównania widzi tylko następna instrukcja.
  compared = before.compared
  out = before with compared: NotCompared
  match ins
    Select i =>
      same = compared == JustCompared(left: i.left, right: i.right)
      return add_select(frame, out, i.cc, i.d, i.left, i.right, i.yes, i.no, same)
    DataAt i => return add_symbol(frame, out, i.d, DataSymbol(offset: i.offset))
    CodeAt i => return add_symbol(frame, out, i.d, FnSymbol(id: i.id))
    OneAt i => return add_symbol(frame, out, i.d, OneSymbol(id: i.id))
    CallFn i =>
      call = add_call(add(out, pass_args(frame, i.args)), called(i.target))
      return add_result(frame, add_clean(frame, call, i.clean), i.result)
    CheckInt i => return add_range_check(frame, out, i.reg, i.low, i.high, i.clean)
    MulCheck i =>
      p = result_reg(frame, i.d, s2())
      tested = add(out, wide_product(frame, i.left, i.right))
      checked = add_trap(frame, tested, compare_code(CcNe), ErrorCold(why: WhyMul, clean: i.clean))
      return add(checked, copy_int(p, s2()) + keep(frame, i.d, p))
    CheckFloat i =>
      r = fetch_float(frame, i.reg, 30)
      // fabs d31, r i fcmp d31, d15
      test = r.words + [509657088 + r.p * 32 + 31, three(509616128, 0, 31, 15)]
      return add_trap(frame, add(out, test), compare_code(CcPl), ErrorCold(why: WhyFin, clean: i.clean))
    Trap i =>
      tested = add(out, compare(frame, i.left, i.right))
      return add_trap(frame, tested, compare_code(i.cc), ErrorCold(why: i.why, clean: i.clean))
    Release i =>
      r = fetch(frame, i.reg, s0())
      return add_release(frame, add(out, r.words + copy_int(s0(), r.p)), i.rep)
    ReleaseMemory i => return add_memory_release(frame, out, spot(frame, i.at, s0()), i.rep)
    Jump i => return add_block_jump(out, i.to)
    Branch i =>
      if i.right == Imm(value: 0) && (i.cc is CcEq || i.cc is CcNe)
        r = fetch(frame, i.left, s0())
        if i.cc is CcEq
          return add_fork(frame, add(out, r.words), jump_if_zero(r.p), jump_if_not_zero(r.p), i.yes, i.no)
        return add_fork(frame, add(out, r.words), jump_if_not_zero(r.p), jump_if_zero(r.p), i.yes, i.no)
      return add_compared_fork(frame, add(out, compare(frame, i.left, i.right)), i.cc, i.yes, i.no)
    FloatBranch i =>
      return add_compared_fork(frame, add(out, compare_floats(frame, i.left, i.right)), i.cc, i.yes, i.no)
    Fail i =>
      p = fetch(frame, i.error, 1)
      return add_cleaning(frame, add(out, p.words + copy_int(1, p.p)), i.clean)
    _ => return add(out, plain(frame, ins))

fn called(target: Target) -> Symbol
  match target
    FnTarget t => return FnSymbol(id: t.id)
    HelpTarget t => return HelpSymbol(id: t.id)

fn add_symbol(frame: Frame, out: Out, d: Int, symbol: Symbol) -> Out
  p = result_reg(frame, d, s0())
  return add(add_address(out, p, symbol), keep(frame, d, p))

fn add_select(
  frame: Frame, out: Out, cc: Compare, d: Int, left: Int, right: Operand, yes: Int, no: MaybeReg, compared: Bool,
) -> Out
  var words = []
  if not compared
    words = compare(frame, left, right)
  a = fetch(frame, yes, s0())
  b = fetch_maybe(frame, no)
  p = result_reg(frame, d, s0())
  // csel
  word = three(2592079872, p, a.p, b.p) + compare_code(cc) * 4096 // 9a800000
  next = add(out, words + a.words + b.words + [word] + keep(frame, d, p))
  if d == left || right == InReg(reg: d)
    return next
  return next with compared: JustCompared(left: left, right: right)

fn fetch_maybe(frame: Frame, reg: MaybeReg) -> Loaded
  match reg
    Reg r => return fetch(frame, r.reg, s1())
    NoReg => return Loaded(p: zero(), words: [])

// Iloczyn trafia do s2: wynik może mieć ten sam rejestr co czynnik, a sprzątanie może czynnika potrzebować.
// Flagi mówią, czy iloczyn mieści się w 64 bitach.
fn wide_product(frame: Frame, left: Int, right: Operand) -> List<Int>
  n = fetch(frame, left, s0())
  m = fetch_operand(frame, right, s1())
  low = three(2600500224, s2(), n.p, m.p) // 9b007c00
  high = three(2604694528, s1(), n.p, m.p) // 9b407c00
  // cmp s1, s2, asr #63
  return n.words + m.words + [low, high, three(3951034368, zero(), s1(), s2()) + 64512] // eb800000

fn add_clean(frame: Frame, out: Out, clean: MaybeClean) -> Out
  match clean
    NoClean => return out
    CleanAt c => return add_cold_jump(frame, out, jump_if_not_zero(1), jump_if_zero(1), CleanCold(clean: c.id))

fn add_result(frame: Frame, out: Out, result: MaybeReg) -> Out
  match result
    NoReg => return out
    Reg r => return add(out, copy_reg(is_float(frame, r.reg), result_reg(frame, r.reg, 0), 0) + keep(frame, r.reg, 0))

fn add_range_check(frame: Frame, out: Out, reg: Int, low: Bool, high: Bool, clean: Int) -> Out
  r = fetch(frame, reg, s0())
  what = ErrorCold(why: WhyInt(reg: reg), clean: clean)
  // W x28 jest 2⁵³−1.
  above = compare_regs(r.p, 28)
  if low && high
    // ccmn r, x28, #8, le
    below = three(3124756480, 8, r.p, 28) + compare_code(CcLe) * 4096 // ba400000
    return add_trap(frame, add(out, r.words + [above, below]), compare_code(CcLt), what)
  if low
    // cmn r, x28
    below = three(2868903936, zero(), r.p, 28) // ab000000
    return add_trap(frame, add(out, r.words + [below]), compare_code(CcLt), what)
  if high
    return add_trap(frame, add(out, r.words + [above]), compare_code(CcGt), what)
  return add(out, r.words)

// ---------- zwalnianie ----------

// Wskaźnik w s0 oddaje referencję. Ostatnią oddaje runtime, który widzi wtedy licznik równy 1.
fn add_release(frame: Frame, out: Out, rep: Int) -> Out
  // subs s1, s1, #1
  less = load(SizeX, s1(), s0(), 0) + [4043310080 + s1() * 32 + s1()] // f1000400
  save = store(SizeX, s1(), s0(), 0)
  var skipped = 2 + len(less) + len(save)
  if frame.far
    skipped = skipped + 1
  tested = add(out, [jump_if_zero(s0()) + near_distance(skipped)] + less)
  return add(add_trap(frame, tested, 0, FreeCold(rep: rep, pointer: true)), save)

// Rodzaje 0 i 1 mają stałe numery: wartość dynamiczna i tekst. Dalej są listy i rekordy.
fn add_memory_release(frame: Frame, out: Out, place: Spot, rep: Int) -> Out
  if rep > 1
    return add_release(frame, add(out, place.words + load(SizeX, s0(), place.base, place.offset)), rep)
  address = add_int(s0(), place.base, place.offset)
  if rep == 1
    // Długi tekst ma w ostatnim bajcie 16.
    text = place.words + load(SizeB, s1(), place.base, place.offset + 15) + address + compare_int(s1(), 16, s2())
    return add_trap(frame, add(out, text), compare_code(CcEq), FreeCold(rep: rep, pointer: false))
  // Wartości dynamiczne o rodzaju mniejszym niż 7 niczego nie trzymają.
  dynamic = place.words + load(SizeB, s1(), place.base, place.offset) + address + compare_int(s1(), 7, s2())
  return add_trap(frame, add(out, dynamic), compare_code(CcHs), FreeCold(rep: rep, pointer: false))

// ---------- skoki ----------

fn add_block_jump(out: Out, to: Int) -> Out
  if to == out.next
    return out
  place = len(out.words)
  return add((out with jumps: out.jumps + [Skip(at: place, to: to)]), [jump_word()])

// Skok do yes, gdy test jest spełniony, a inaczej do no. inverse to test przeciwny.
fn add_fork(frame: Frame, out: Out, test: Int, inverse: Int, yes: Int, no: Int) -> Out
  if yes == out.next
    return add_near_jump(frame, out, inverse, test, no)
  return add_block_jump(add_near_jump(frame, out, test, inverse, yes), no)

fn add_compared_fork(frame: Frame, out: Out, cc: Compare, yes: Int, no: Int) -> Out
  c = compare_code(cc)
  return add_fork(frame, out, jump_if(c), jump_if(opposite(c)), yes, no)

fn add_near_jump(frame: Frame, out: Out, test: Int, inverse: Int, to: Int) -> Out
  next = add_test(frame, out, test, inverse)
  place = len(next.words) - 1
  return next with jumps: next.jumps + [Skip(at: place, to: to)]

fn add_trap(frame: Frame, out: Out, cc: Int, what: Cold) -> Out
  return add_cold_jump(frame, out, jump_if(cc), jump_if(opposite(cc)), what)

fn add_cold_jump(frame: Frame, out: Out, test: Int, inverse: Int, what: Cold) -> Out
  next = add_test(frame, out, test, inverse)
  place = len(next.words) - 1
  return next with cold: next.cold + [ColdAt(from: place, what: what)]

// W długiej funkcji test przeciwny omija skok, który sięga wszędzie.
fn add_test(frame: Frame, out: Out, test: Int, inverse: Int) -> Out
  if frame.far
    return add(out, [inverse + near_distance(2), jump_word()])
  return add(out, [test])
