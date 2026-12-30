fn new_data() -> Data
  return Data(b: bytes([]), texts: empty_map(), blobs: empty_map(), descs: empty_map(), fns: [])

// Położenie następnego bajtu.
fn data_end(d: Data) -> Int
  return len(d.b) + 4

fn new_desc() -> Desc
  return Desc(w: [], fns: [])

// data.rs:22
fn add_words(d: Desc, words: List<Int>) -> Desc
  var w = d.w
  for x in words
    w = w + [x]
  return d with w: w

// data.rs:26
fn desc_long(d: Desc, high: Int, low: Int) -> Desc
  return d with w: d.w + [low, high]

fn desc_float(d: Desc, x: Float) -> Desc
  if x == 0.0
    return desc_long(d, 0, 0)
  var m = abs(x)
  var sign = 0
  if x < 0.0
    sign = 2147483648
  var e = 1023
  while m >= 2.0
    m = m / 2.0
    e = e + 1
  while m < 1.0
    m = m * 2.0
    e = e - 1
  bits = floor((m - 1.0) * 4503599627370496.0)
  return desc_long(d, sign + e * 1048576 + bits / 4294967296, bits % 4294967296)

// data.rs:29
fn desc_fn(d: Desc, id: Int) -> Desc
  n = len(d.w)
  return d with fns: d.fns + [FnPlace(offset: n, id: id)], w: d.w + [0]

// data.rs:33
fn desc_text(s: Low, d: Desc, text: String) -> MadeDesc
  t = text_offset(s, text)
  offset = t.value
  return MadeDesc(state: t.state, value: add_words(d, [offset, len(to_bytes(text))]))

fn desc_texts(s: Low, d: Desc, texts: List<String>) -> MadeDesc
  var g = s
  var out = d
  for t in texts
    m = desc_text(g, out, t)
    out = m.value
    g = m.state
  return MadeDesc(state: g, value: out)

// data.rs:36
fn desc_bytes(s: Low, d: Desc, b: Bytes) -> MadeDesc
  match to_text(b)
    String t => return desc_text(s, d, t)
    _ =>
      key = to_hex(b)
      match get(s.data.blobs, key)
        Int offset => return MadeDesc(state: s, value: add_words(d, [offset, len(b)]))
        NoKey =>
          offset = data_end(s.data)
          return MadeDesc(state: (s with data: data_blob(s.data, key, b)), value: add_words(d, [offset, len(b)]))

fn data_blob(d: Data, key: String, b: Bytes) -> Data
  n = data_end(d)
  return d with b: d.b + b, blobs: put(d.blobs, key, n)

// data.rs:40
fn desc_opt(s: Low, d: Desc, text: facts.MaybeText) -> MadeDesc
  match text
    String t => return desc_text(s, add_words(d, [1]), t)
    _ => return MadeDesc(state: s, value: add_words(d, [0]))

// data.rs:46
fn join_desc(d: Desc, other: Desc) -> Desc
  n = len(d.w)
  var fns = d.fns
  for f in other.fns
    fns = fns + [FnPlace(offset: f.offset + n, id: f.id)]
  return add_words((d with fns: fns), other.w)

// data.rs:55
fn text_offset(s: Low, text: String) -> MadeInt
  match get(s.data.texts, text)
    Int offset => return MadeInt(state: s, value: offset)
    NoKey =>
      offset = data_end(s.data)
      return MadeInt(state: (s with data: data_text(s.data, text)), value: offset)

fn data_text(d: Data, text: String) -> Data
  n = data_end(d)
  return d with b: d.b + to_bytes(text), texts: put(d.texts, text, n)

// data.rs:64
fn put_desc(s: Low, d: Desc) -> MadeInt
  if d.fns != []
    g = s with data: data_words(s.data, d)
    return MadeInt(state: g, value: data_end(g.data) - 4 * len(d.w))
  key = join(map_words(d.w), " ")
  match get(s.data.descs, key)
    Int offset => return MadeInt(state: s, value: offset)
    NoKey =>
      g = s with data: data_desc(s.data, d, key)
      return MadeInt(state: g, value: data_end(g.data) - 4 * len(d.w))

fn map_words(w: List<Int>) -> List<String>
  return w.map(x => to_string(x))

fn data_desc(d: Data, words: Desc, key: String) -> Data
  whole = data_words(d, words)
  n = data_end(whole) - 4 * len(words.w)
  return whole with descs: put(whole.descs, key, n)

fn data_words(d: Data, words: Desc) -> Data
  gap = 3 - (len(d.b) + 3) % 4
  base = data_end(d) + gap
  return d with b: words_after(d.b, words.w), fns: places_after(d.fns, base, words.fns)

// Słowa leżą od miejsca podzielnego przez 4.
fn words_after(b: Bytes, words: List<Int>) -> Bytes
  var out = b
  while len(out) % 4 != 0
    out = out + bytes([0])
  for x in words
    out = out + le_word(x)
  return out

fn places_after(places: List<FnPlace>, base: Int, more: List<FnPlace>) -> List<FnPlace>
  var out = places
  for f in more
    out = out + [FnPlace(offset: base + f.offset * 4, id: f.id)]
  return out

fn le_word(x: Int) -> Bytes
  return bytes([x % 256, x / 256 % 256, x / 65536 % 256, x / 16777216])
