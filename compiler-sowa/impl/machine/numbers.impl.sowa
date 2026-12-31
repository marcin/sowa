fn two_32() -> Int
  return 4294967296

fn wide(x: Int) -> Wide
  if x >= 0
    return Wide(high: x / two_32(), low: x % two_32())
  return flip(wide(-(x + 1)))

fn flip(w: Wide) -> Wide
  return Wide(high: two_32() - 1 - w.high, low: two_32() - 1 - w.low)

fn negate(w: Wide) -> Wide
  f = flip(w)
  if f.low + 1 < two_32()
    return f with low: f.low + 1
  return Wide(high: (f.high + 1) % two_32(), low: 0)

fn bit(w: Wide, i: Int) -> Int
  if i < 32
    return bit_and(shift_right(w.low, i), 1)
  return bit_and(shift_right(w.high, i - 32), 1)

fn power_of_two(w: Wide) -> Int
  var found = -1
  var i = 0
  while i < 64
    if bit(w, i) == 1
      if found >= 0 || i == 63
        return -1
      found = i
    i = i + 1
  return found

fn small_constant(x: Int) -> Constant
  if x >= 0 && x < 4096
    return ConstantBits(bits: x * 1024)
  if x > 0 && x < 16777216 && x % 4096 == 0
    return ConstantBits(bits: 4194304 + x / 4096 * 1024)
  return NoConstant

fn pattern_constant(w: Wide) -> Constant
  size = pattern_size(w)
  var ones = 0
  var runs = 0
  var first = 0
  var i = 0
  while i < size
    if bit(w, i) == 1
      ones = ones + 1
      if bit(w, (i + size - 1) % size) == 0
        runs = runs + 1
        first = i
    i = i + 1
  if runs != 1
    return NoConstant
  rotated = (size - first) % size * 65536
  if size == 64
    return ConstantBits(bits: 4194304 + rotated + (ones - 1) * 1024)
  return ConstantBits(bits: rotated + (64 - 2 * size + ones - 1) * 1024)

fn pattern_size(w: Wide) -> Int
  if w.high != w.low
    return 64
  var size = 32
  while size > 2
    half = shift_left(1, size / 2)
    if w.low % half != w.low / half % half
      return size
    size = size / 2
  return size

fn float_bits(x: Float) -> Wide
  sign = sign_bit(x)
  if x == 0.0
    return Wide(high: sign, low: 0)
  var m = abs(x)
  var exponent = 0
  while m >= 2.0
    m = m / 2.0
    exponent = exponent + 1
  while m < 1.0 && exponent > -1022
    m = m * 2.0
    exponent = exponent - 1
  if m < 1.0
    small = floor(m * 4503599627370496.0)
    return Wide(high: sign + small / two_32(), low: small % two_32())
  fraction = floor((m - 1.0) * 4503599627370496.0)
  return Wide(high: sign + (exponent + 1023) * 1048576 + fraction / two_32(), low: fraction % two_32())

// Generator nie tworzy stałej -0.0, więc znak widać z porównania z zerem.
fn sign_bit(x: Float) -> Int
  if x < 0.0
    return 2147483648
  return 0
