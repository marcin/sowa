type State
  a: Int
  b: Int
  c: Int
  d: Int
  e: Int
  f: Int
  g: Int
  h: Int

fn sha256(b: Bytes, from: Int, to: Int) -> Bytes
  keys = round_keys()
  // Początki ułamków z pierwiastków kwadratowych pierwszych ośmiu liczb pierwszych.
  var s = State(a: 1779033703, b: 3144134277, c: 1013904242, d: 2773480762, e: 1359893119, f: 2600822924, g: 528734635, h: 1541459225)
  var k = from
  while k + 64 <= to
    s = mixed(s, words(b, k), keys)
    k = k + 64
  end = ending(b, k, to, to - from)
  s = mixed(s, words(end, 0), keys)
  if len(end) > 64
    s = mixed(s, words(end, 64), keys)
  return bytes(big32(s.a) + big32(s.b) + big32(s.c) + big32(s.d) + big32(s.e) + big32(s.f) + big32(s.g) + big32(s.h))

// Reszta danych, bajt 128, zera i długość całości w bitach: 64 albo 128 bajtów.
fn ending(b: Bytes, from: Int, to: Int, size: Int) -> Bytes
  var out = []
  var k = from
  while k < to
    out = out + [at(b, k)]
    k = k + 1
  out = out + [128]
  while len(out) % 64 != 56
    out = out + [0]
  bits = size * 8
  return bytes(out + big32(shift_right(bits, 32)) + big32(low32(bits)))

fn big32(x: Int) -> List<Int>
  return [shift_right(x, 24), bit_and(shift_right(x, 16), 255), bit_and(shift_right(x, 8), 255), bit_and(x, 255)]

fn low32(x: Int) -> Int
  return bit_and(x, 4294967295)

// 16 słów bloku i 48 policzonych z nich.
fn words(b: Bytes, from: Int) -> List<Int>
  var w = []
  var k = from
  while len(w) < 16
    high = shift_left(at(b, k), 24) + shift_left(at(b, k + 1), 16)
    w = w + [high + shift_left(at(b, k + 2), 8) + at(b, k + 3)]
    k = k + 4
  var i = 16
  while i < 64
    x = twice(at(w, i - 15))
    y = twice(at(w, i - 2))
    s0 = bit_xor(bit_xor(shift_right(x, 7), shift_right(x, 18)), shift_right(at(w, i - 15), 3))
    s1 = bit_xor(bit_xor(shift_right(y, 17), shift_right(y, 19)), shift_right(at(w, i - 2), 10))
    w = w + [low32(at(w, i - 16) + s0 + at(w, i - 7) + s1)]
    i = i + 1
  return w

// Najniższe 20 bitów powtórzone nad 32 bitami. Dolne 32 bity po przesunięciu w prawo o n, najwyżej 20, to obrót o n.
// Wyższe bity obcina dopiero low32 całej sumy.
fn twice(x: Int) -> Int
  return x + shift_left(bit_and(x, 1048575), 32)

fn mixed(s: State, w: List<Int>, keys: List<Int>) -> State
  var a = s.a
  var b = s.b
  var c = s.c
  var d = s.d
  var e = s.e
  var f = s.f
  var g = s.g
  var h = s.h
  var i = 0
  while i < 64
    choice = bit_xor(g, bit_and(e, bit_xor(f, g)))
    most = bit_or(bit_and(a, b), bit_and(c, bit_or(a, b)))
    // Obroty e o 6, 11 i 25 oraz a o 2, 13 i 22: wspólna część obrotu na końcu.
    e2 = twice(e)
    e3 = twice(low32(bit_xor(e, bit_xor(shift_right(e2, 5), shift_right(e2, 19)))))
    a2 = twice(a)
    a3 = twice(low32(bit_xor(a, bit_xor(shift_right(a2, 11), shift_right(a2, 20)))))
    t = h + shift_right(e3, 6) + choice + at(keys, i) + at(w, i)
    h = g
    g = f
    f = e
    e = low32(d + t)
    d = c
    c = b
    b = a
    a = low32(t + shift_right(a3, 2) + most)
    i = i + 1
  return State(a: low32(s.a + a), b: low32(s.b + b), c: low32(s.c + c), d: low32(s.d + d), e: low32(s.e + e), f: low32(s.f + f), g: low32(s.g + g), h: low32(s.h + h))

// Stałe z normy SHA-256: początki ułamków z pierwiastków sześciennych kolejnych 64 liczb pierwszych.
fn round_keys() -> List<Int>
  return [
    1116352408, 1899447441, 3049323471, 3921009573, 961987163, 1508970993, 2453635748, 2870763221,
    3624381080, 310598401, 607225278, 1426881987, 1925078388, 2162078206, 2614888103, 3248222580,
    3835390401, 4022224774, 264347078, 604807628, 770255983, 1249150122, 1555081692, 1996064986,
    2554220882, 2821834349, 2952996808, 3210313671, 3336571891, 3584528711, 113926993, 338241895,
    666307205, 773529912, 1294757372, 1396182291, 1695183700, 1986661051, 2177026350, 2456956037,
    2730485921, 2820302411, 3259730800, 3345764771, 3516065817, 3600352804, 4094571909, 275423344,
    430227734, 506948616, 659060556, 883997877, 958139571, 1322822218, 1537002063, 1747873779,
    1955562222, 2024104815, 2227730452, 2361852424, 2428436474, 2756734187, 3204031479, 3329325298,
  ]
