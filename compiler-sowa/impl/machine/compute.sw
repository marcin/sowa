fn compute(frame: Frame, op: Alu, d: Int, n: Int, right: Operand) -> List<Int>
  match right
    InReg =>
      m = fetch_operand(frame, right, s1())
      return m.words + compute_regs(op, d, n, m.p)
    Imm x =>
      match op
        AluAdd => return add_int(d, n, x.value)
        AluSub => return add_int(d, n, -x.value)
        _ => return compute_constant(op, d, n, wide(x.value))
    WideImm x => return compute_constant(op, d, n, Wide(high: x.high, low: x.low))

fn compute_regs(op: Alu, d: Int, n: Int, m: Int) -> List<Int>
  match op
    AluAdd => return [three(2332033024, d, n, m)] // 8b000000
    AluSub => return [three(3405774848, d, n, m)] // cb000000
    AluMul => return [three(2600500224, d, n, m)] // 9b007c00
    AluAnd => return [three(2315255808, d, n, m)] // 8a000000
    AluOr => return [three(2852126720, d, n, m)] // aa000000
    AluXor => return [three(3388997632, d, n, m)] // ca000000
    AluShl => return [three(2596282368, d, n, m)] // 9ac02000
    AluShr => return [three(2596284416, d, n, m)] // 9ac02800
    AluDiv => return [three(2596277248, d, n, m)] // 9ac00c00
    // Reszta to n - n / m * m; msub 9b008000.
    AluRem => return [three(2596277248, s2(), n, m), three(2600501248, d, s2(), m) + n * 1024]

fn compute_constant(op: Alu, d: Int, n: Int, w: Wide) -> List<Int>
  example hex(compute_constant(AluMul, 0, 1, wide(8))) == "d37df020"
  example hex(compute_constant(AluMul, 0, 1, wide(5))) == "8b010820"
  example hex(compute_constant(AluDiv, 0, 1, wide(2))) == "8b41fc2f 9341fde0"

  match op
    AluAdd => return add_wide(d, n, w)
    AluSub => return add_wide(d, n, negate(w))
    AluAnd => return with_pattern(op, 2449473536, d, n, w) // 92000000
    AluOr => return with_pattern(op, 2986344448, d, n, w) // b2000000
    AluXor => return with_pattern(op, 3523215360, d, n, w) // d2000000
    AluShl => return left_shift(d, n, w.low)
    AluShr => return [right_shift(d, n, w.low)]
    AluMul =>
      k = power_of_two(w)
      if k >= 0
        return left_shift(d, n, k)
      if w == wide(3) || w == wide(5) || w == wide(9)
        // n + (n << k)
        return [three(2332033024, d, n, n) + power_of_two(wide(w.low - 1)) * 1024] // 8b000000
      return with_loaded(op, d, n, w)
    _ =>
      k = power_of_two(w)
      if k < 1
        return with_loaded(op, d, n, w)
      return divide_by_power(op, d, n, w, k)

fn with_loaded(op: Alu, d: Int, n: Int, w: Wide) -> List<Int>
  if w == wide(0)
    return compute_regs(op, d, n, zero())
  return set_wide(s1(), w) + compute_regs(op, d, n, s1())

fn with_pattern(op: Alu, code: Int, d: Int, n: Int, w: Wide) -> List<Int>
  match pattern_constant(w)
    ConstantBits c => return [code + c.bits + n * 32 + d]
    NoConstant => return with_loaded(op, d, n, w)

fn left_shift(d: Int, n: Int, k: Int) -> List<Int>
  if k == 0
    return copy_int(d, n)
  return [3544186880 + (64 - k) * 65536 + (63 - k) * 1024 + n * 32 + d] // d3400000

// Powiela bit znaku.
fn right_shift(d: Int, n: Int, k: Int) -> Int
  return 2470445056 + k * 65536 + 63 * 1024 + n * 32 + d // 93400000

// Dzielenie zaokrągla w stronę zera, więc do ujemnej liczby trzeba najpierw dodać 2^k - 1.
fn divide_by_power(op: Alu, d: Int, n: Int, w: Wide, k: Int) -> List<Int>
  var out = []
  var sign = n
  if k > 1
    out = [right_shift(s2(), n, 63)]
    sign = s2()
  // n + (sign >> (64 - k)), bez znaku
  out = out + [three(2336227328, s2(), n, sign) + (64 - k) * 1024] // 8b400000
  if op is AluDiv
    return out + [right_shift(d, s2(), k)]
  return out + with_pattern(AluAnd, 2449473536, s2(), s2(), negate(w)) + compute_regs(AluSub, d, n, s2()) // 92000000

fn compare(frame: Frame, left: Int, right: Operand) -> List<Int>
  a = fetch(frame, left, s0())
  match right
    Imm x => return a.words + compare_int(a.p, x.value, s1())
    WideImm x => return a.words + compare_wide(a.p, Wide(high: x.high, low: x.low), s1())
    InReg r =>
      b = fetch(frame, r.reg, s1())
      return a.words + b.words + [compare_regs(a.p, b.p)]

fn compare_floats(frame: Frame, left: Int, right: Int) -> List<Int>
  a = fetch_float(frame, left, 30)
  b = fetch_float(frame, right, 31)
  return a.words + b.words + [three(509616128, 0, a.p, b.p)] // 1e602000
