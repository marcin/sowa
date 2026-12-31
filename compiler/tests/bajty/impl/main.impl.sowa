fn main(terminal: Terminal, files: Files)
  match terminal.args()
    ["do", x] => terminal.write(run(split(x, "|")) + "\n")
    paths => terminal.exit(sums(paths, terminal, files))

fn sums(paths: List<String>, terminal: Terminal, files: Files) -> Int
  var bad = 0
  for path in paths
    match line(path, files)
      NoFile =>
        terminal.write_error("sums: " + path + ": brak pliku\n")
        bad = 1
      FileRefused =>
        terminal.write_error("sums: " + path + ": nie można otworzyć\n")
        bad = 1
      String text => terminal.write(text)
  return bad

fn line(path: String, files: Files) -> String | FileError
  data = try files.read_bytes(path)
  return join([path, to_string(len(data)), to_hex(word(crc32(data))), to_hex(word(fnv1a(data))), sha256(data)], " ") + "\n"

fn run(words: List<String>) -> String
  match words
    ["bit_and", a, b] => return to_string(bit_and(num(a), num(b)))
    ["bit_or", a, b] => return to_string(bit_or(num(a), num(b)))
    ["bit_xor", a, b] => return to_string(bit_xor(num(a), num(b)))
    ["shift_left", a, b] => return to_string(shift_left(num(a), num(b)))
    ["shift_right", a, b] => return to_string(shift_right(num(a), num(b)))
    ["bytes", xs] => return show(list(xs))
    ["at", xs, i] => return to_string(at(list(xs), num(i)))
    ["len", xs] => return to_string(len(list(xs)))
    ["same", a, b] => return to_string(list(a) == list(b))
    ["join", a, b] => return show(list(a) + list(b))
    ["long", n] => return long(num(n))
    ["text", xs] =>
      match to_text(list(xs))
        String t => return "tekst " + t
        NotText => return "NotText"
    _ => return "nieznane działanie"

fn long(n: Int) -> String
  var w = [1]
  var b = bytes([1])
  var i = 0
  while i < n
    w = w + [(at(w, i) * 3 + 1) % 1000003]
    b = b + bytes([(at(b, i) * 5 + 1) % 256])
    i = i + 1
  return to_string(at(w, n)) + " " + to_string(at(b, n)) + " " + to_string(len(b))

fn growing(n: Int) -> List<List<Int>>
  var w = [1]
  var all = [w]
  var i = 0
  while i < n
    before = w
    w = w + [at(w, i) + len(w)]
    if len(before) == i + 1
      all = all + [w]
    i = i + 1
  return all

fn growing_bytes(n: Int) -> List<Bytes>
  var w = bytes([1])
  var all = [w]
  var i = 0
  while i < n
    before = w
    w = w + bytes([at(w, i) + len(w)])
    if len(before) == i + 1
      all = all + [w]
    i = i + 1
  return all

fn show(b: Bytes) -> String
  return "Bytes(" + to_hex(b) + ")"

fn num(x: String) -> Int
  return parse_int(x) as Int or 0

fn list(xs: String) -> Bytes
  if xs == ""
    return bytes([])
  return bytes(split(xs, ",").map(x => num(x)))

fn bit_laws(a: Word32, b: Word32, n: Int(α >= 0 && α <= 20)) -> List<Bool>
  both = bit_and(a, b)
  power = shift_left(1, n)
  return [
    both + bit_or(a, b) == a + b,
    bit_xor(a, b) == bit_or(a, b) - both,
    bit_xor(bit_xor(a, b), b) == a,
    shift_left(a, n) == a * power,
    shift_right(shift_left(a, n), n) == a,
    shift_left(shift_right(a, n), n) + bit_and(a, power - 1) == a,
  ]

fn byte_laws(s: String, t: String) -> List<Bool>
  a = to_bytes(s)
  b = to_bytes(t)
  return [
    to_text(a) == s,
    to_text(a + b) == s + t,
    len(a + b) == len(a) + len(b),
    len(to_hex(a)) == 2 * len(a),
    (a == b) == (s == t),
  ]

fn crc32(data: Bytes) -> Word32
  table = crc_table()
  var c = 4294967295
  var i = 0
  while i < len(data)
    c = bit_xor(at(table, bit_and(bit_xor(c, at(data, i)), 255)), shift_right(c, 8))
    i = i + 1
  return bit_xor(c, 4294967295)

fn crc_table() -> List<Int>
  var table = []
  var n = 0
  while n < 256
    var c = n
    var k = 0
    while k < 8
      if bit_and(c, 1) == 1
        c = bit_xor(3988292384, shift_right(c, 1))
      else
        c = shift_right(c, 1)
      k = k + 1
    table = table + [c]
    n = n + 1
  return table

// Mnożenie przez 16777619 = 2^24 + 403 bez wyjścia poza zakres Int.
fn fnv1a(data: Bytes) -> Word32
  var h = 2166136261
  var i = 0
  while i < len(data)
    h = bit_xor(h, at(data, i))
    h = (h * 403 + shift_left(bit_and(h, 255), 24)) % 4294967296
    i = i + 1
  return h

fn rotr(x: Word32, n: Int(α > 0 && α < 32)) -> Word32
  return bit_or(shift_right(x, n), shift_left(bit_and(x, shift_left(1, n) - 1), 32 - n))

fn sha256(data: Bytes) -> Digest
  k = sha_table()
  full = padded(data)
  var h = [1779033703, 3144134277, 1013904242, 2773480762, 1359893119, 2600822924, 528734635, 1541459225]
  var from = 0
  while from < len(full)
    var w = []
    var i = 0
    while i < 16
      j = from + i * 4
      w = w + [at(full, j) * 16777216 + at(full, j + 1) * 65536 + at(full, j + 2) * 256 + at(full, j + 3)]
      i = i + 1
    while i < 64
      a = at(w, i - 15)
      b = at(w, i - 2)
      s0 = bit_xor(bit_xor(rotr(a, 7), rotr(a, 18)), shift_right(a, 3))
      s1 = bit_xor(bit_xor(rotr(b, 17), rotr(b, 19)), shift_right(b, 10))
      w = w + [(at(w, i - 16) + s0 + at(w, i - 7) + s1) % 4294967296]
      i = i + 1
    h = round_all(h, w, k)
    from = from + 64
  return join(h.map(x => to_hex(word(x))), "")

fn round_all(h: List<Int>, w: List<Int>, k: List<Int>) -> List<Int>
  var a = at(h, 0)
  var b = at(h, 1)
  var c = at(h, 2)
  var d = at(h, 3)
  var e = at(h, 4)
  var f = at(h, 5)
  var g = at(h, 6)
  var p = at(h, 7)
  var i = 0
  while i < 64
    s1 = bit_xor(bit_xor(rotr(e, 6), rotr(e, 11)), rotr(e, 25))
    ch = bit_xor(bit_and(e, f), bit_and(4294967295 - e, g))
    t1 = p + s1 + ch + at(k, i) + at(w, i)
    s0 = bit_xor(bit_xor(rotr(a, 2), rotr(a, 13)), rotr(a, 22))
    maj = bit_xor(bit_xor(bit_and(a, b), bit_and(a, c)), bit_and(b, c))
    t2 = s0 + maj
    p = g
    g = f
    f = e
    e = (d + t1) % 4294967296
    d = c
    c = b
    b = a
    a = (t1 + t2) % 4294967296
    i = i + 1
  return [sum32(at(h, 0), a), sum32(at(h, 1), b), sum32(at(h, 2), c), sum32(at(h, 3), d), sum32(at(h, 4), e), sum32(at(h, 5), f), sum32(at(h, 6), g), sum32(at(h, 7), p)]

fn sum32(a: Int, b: Int) -> Int
  return (a + b) % 4294967296

fn padded(data: Bytes) -> Bytes
  n = len(data)
  var out = data + bytes([128])
  zeros = (119 - n % 64) % 64
  var i = 0
  while i < zeros + 4
    out = out + bytes([0])
    i = i + 1
  bits = n * 8
  return out + bytes([shift_right(bits, 24) % 256, shift_right(bits, 16) % 256, shift_right(bits, 8) % 256, bits % 256])

fn word(x: Int) -> Bytes
  return bytes([shift_right(x, 24), shift_right(x, 16) % 256, shift_right(x, 8) % 256, x % 256])

fn sha_table() -> List<Int>
  return [1116352408, 1899447441, 3049323471, 3921009573, 961987163, 1508970993, 2453635748, 2870763221, 3624381080, 310598401, 607225278, 1426881987, 1925078388, 2162078206, 2614888103, 3248222580, 3835390401, 4022224774, 264347078, 604807628, 770255983, 1249150122, 1555081692, 1996064986, 2554220882, 2821834349, 2952996808, 3210313671, 3336571891, 3584528711, 113926993, 338241895, 666307205, 773529912, 1294757372, 1396182291, 1695183700, 1986661051, 2177026350, 2456956037, 2730485921, 2820302411, 3259730800, 3345764771, 3516065817, 3600352804, 4094571909, 275423344, 430227734, 506948616, 659060556, 883997877, 958139571, 1322822218, 1537002063, 1747873779, 1955562222, 2024104815, 2227730452, 2361852424, 2428436474, 2756734187, 3204031479, 3329325298]
