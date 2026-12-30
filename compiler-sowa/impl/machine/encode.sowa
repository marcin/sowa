// Kodowanie rozkazów. Numery rozkazów są z dokumentacji ARM64, obok w zapisie szesnastkowym, bo Sowa go nie ma.
// Pola rozkazu na siebie nie zachodzą, więc zamiast sumy bitowej wystarcza dodawanie.
//
// Rejestry stałe: x15–x17 i d29–d31 robocze, x18 należy do systemu, x28 = 2⁵³−1, d15 = nieskończoność.
// Funkcja oddaje wynik w x0 albo d0, a błąd w x1 (0: brak błędu). Tak samo funkcje runtime.

fn sp() -> Int
  return 31

fn zero() -> Int
  return 31

fn s0() -> Int
  return 16

fn s1() -> Int
  return 17

fn s2() -> Int
  return 15

fn error_reg() -> Int
  return 29

fn hex(words: List<Int>) -> String
  return join(words.map(w => hex_word(w)), " ")

fn hex_word(w: Int) -> String
  return to_hex(bytes([w / 16777216, w / 65536 % 256, w / 256 % 256, w % 256]))

fn three(op: Int, d: Int, n: Int, m: Int) -> Int
  return op + m * 65536 + n * 32 + d

fn return_word() -> Int
  return 3596551104 // d65f03c0

fn copy_int(d: Int, s: Int) -> List<Int>
  if d == s
    return []
  return [three(2852126720, d, zero(), s)] // aa000000

fn copy_float(d: Int, s: Int) -> List<Int>
  if d == s
    return []
  return [509624320 + s * 32 + d] // 1e604000

fn copy_reg(float: Bool, d: Int, s: Int) -> List<Int>
  if float
    return copy_float(d, s)
  return copy_int(d, s)

fn set_int(d: Int, x: Int) -> List<Int>
  return set_wide(d, wide(x))

fn set_wide(d: Int, w: Wide) -> List<Int>
  if is_long(w)
    match pattern_constant(w)
      ConstantBits f => return [2986344448 + f.bits + zero() * 32 + d] // b2000000
      NoConstant => _ = w
  parts = [w.low % 65536, w.low / 65536, w.high % 65536, w.high / 65536]
  ones = len(parts.filter(p => p == 65535))
  zeros = len(parts.filter(p => p == 0))
  // Części równe skip są w rejestrze od razu po pierwszym rozkazie.
  var skip = 0
  if ones > zeros
    skip = 65535
  var out = []
  var i = 0
  for p in parts
    if p != skip
      place = i * 2097152
      if len(out) > 0
        out = out + [4068474880 + place + p * 32 + d] // f2800000
      else if ones > zeros
        out = out + [2457862144 + place + (65535 - p) * 32 + d] // 92800000
      else
        out = out + [3531603968 + place + p * 32 + d] // d2800000
    i = i + 1
  if len(out) > 0
    return out
  if ones > zeros
    return [2457862144 + d]
  return [3531603968 + d]

// Czy ani liczba, ani jej dopełnienie nie mieści się w 16 bitach.
fn is_long(w: Wide) -> Bool
  short = w.high == 0 && w.low < 65536
  negative = w.high == 4294967295 && w.low >= 4294901760
  return not short && not negative

fn add_int(d: Int, n: Int, x: Int) -> List<Int>
  if x == 0 && d != sp() && n != sp()
    return copy_int(d, n)
  match small_constant(x)
    ConstantBits f => return [2432696320 + f.bits + n * 32 + d] // 91000000
    NoConstant => _ = x
  match small_constant(-x)
    ConstantBits f => return [3506438144 + f.bits + n * 32 + d] // d1000000
    NoConstant => _ = x
  if x > -16777216 && x < 16777216
    low = x % 4096
    return add_int(d, n, x - low) + add_int(d, d, low)
  return add_wide(d, n, wide(x))

fn add_wide(d: Int, n: Int, w: Wide) -> List<Int>
  // Postać z rozszerzeniem: tylko w niej n może być sp.
  return set_wide(s1(), w) + [three(2334154752, d, n, s1())] // 8b206000

fn compare_int(n: Int, x: Int, tmp: Int) -> List<Int>
  match small_constant(x)
    ConstantBits f => return [4043309056 + f.bits + n * 32 + zero()] // f1000000
    NoConstant => _ = x
  match small_constant(-x)
    ConstantBits f => return [2969567232 + f.bits + n * 32 + zero()] // b1000000
    NoConstant => _ = x
  return compare_wide(n, wide(x), tmp)

fn compare_wide(n: Int, w: Wide, tmp: Int) -> List<Int>
  return set_wide(tmp, w) + [compare_regs(n, tmp)]

fn compare_regs(n: Int, m: Int) -> Int
  return three(3942645760, zero(), n, m) // eb000000

// Odczyt albo zapis pod adresem z przesunięciem. scale to potęga dwójki z rozmiaru.
fn access(op: Int, scale: Int, t: Int, base: Int, offset: Int, tmp: Int) -> List<Int>
  step = shift_left(1, scale)
  if offset >= 0 && offset % step == 0 && offset / step < 4096
    return [op + offset / step * 1024 + base * 32 + t]
  if offset >= -256 && offset < 256
    // Ta postać ma numer mniejszy o 01000000.
    return [op - 16777216 + (offset + 512) % 512 * 4096 + base * 32 + t]
  return set_int(tmp, offset) + [three(2334154752, tmp, base, tmp), op + tmp * 32 + t] // 8b206000

fn load(size: Size, t: Int, base: Int, offset: Int) -> List<Int>
  if size != SizeD && t != base
    return access(load_op(size), size_scale(size), t, base, offset, t)
  return access(load_op(size), size_scale(size), t, base, offset, s1())

fn store(size: Size, t: Int, base: Int, offset: Int) -> List<Int>
  // Zapis ma numer mniejszy o 00400000.
  op = load_op(size) - 4194304
  if t == s1()
    return access(op, size_scale(size), t, base, offset, s2())
  return access(op, size_scale(size), t, base, offset, s1())

fn load_op(size: Size) -> Int
  match size
    SizeB => return 960495616 // 39400000
    SizeW => return 3107979264 // b9400000
    SizeX => return 4181721088 // f9400000
    SizeD => return 4248829952 // fd400000

fn size_scale(size: Size) -> Int
  match size
    SizeB => return 0
    SizeW => return 2
    SizeX => return 3
    SizeD => return 3

fn copy_memory(to: Spot, from: Spot, size: Int) -> List<Int>
  var out = []
  var i = 0
  while i < size
    out = out + access(1035993088, 4, 31, from.base, from.offset + i, s1()) // 3dc00000
    out = out + access(1031798784, 4, 31, to.base, to.offset + i, s1()) // 3d800000
    i = i + 16
  return out

// ---------- skoki ----------

fn jump_word() -> Int
  return 335544320 // 14000000

fn is_jump_word(w: Int) -> Bool
  return w / 67108864 == 5

fn jump_if(cc: Int) -> Int
  return 1409286144 + cc // 54000000

fn jump_if_zero(r: Int) -> Int
  return 3019898880 + r // b4000000

fn jump_if_not_zero(r: Int) -> Int
  return 3036676096 + r // b5000000

fn near_distance(words: Int) -> Int
  return low_part(words, 524288) * 32

fn low_part(x: Int, size: Int) -> Int
  if x < 0
    return size + x
  return x

fn compare_code(cc: Compare) -> Int
  match cc
    CcEq => return 0
    CcNe => return 1
    CcHs => return 2
    CcLo => return 3
    CcMi => return 4
    CcPl => return 5
    CcHi => return 8
    CcLs => return 9
    CcGe => return 10
    CcLt => return 11
    CcGt => return 12
    CcLe => return 13

fn opposite(cc: Int) -> Int
  return bit_xor(cc, 1)
