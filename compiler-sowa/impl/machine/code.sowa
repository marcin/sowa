fn assemble(funcs: List<MaybeFunc>, helpers: Helpers) -> Code
  var words = []
  var refs = []
  var starts = empty_map()
  var id = 0
  for maybe in funcs
    match maybe
      NoFunc => _ = id
      Func f =>
        piece = translate(f, helpers)
        start = len(words)
        starts = put(starts, id, start)
        refs = refs + piece.refs.map(r => r with at: r.at + start)
        words = words + piece.words
    id = id + 1
  return add_thunks(Code(words: words, refs: refs, starts: starts, thunks: []), helpers)

// Procedury wspólne dla programu; na końcu kodu, i tylko te, które ktoś woła.
fn add_thunks(code: Code, helpers: Helpers) -> Code
  used = code.refs.map(r => r.symbol).filter(s => s is ThunkSymbol)
  var out = code
  for thunk in [FreeThunk, FreeFloatThunk, KeepThunk]
    if contains(used, ThunkSymbol(thunk: thunk))
      start = len(out.words)
      out = out with thunks: out.thunks + [ThunkStart(thunk: thunk, at: start)]
      out = out with words: out.words + thunk_start(thunk)
      if thunk is KeepThunk
        // blr s0
        out = out with words: out.words + [3594452992 + s0() * 32] // d63f0000
      else
        // Rodzaj w s1, adres w s0.
        call = start + len(thunk_start(thunk)) + 2
        help = Reference(at: call, page: false, symbol: HelpSymbol(id: helpers.free))
        out = out with refs: out.refs + [help]
        out = out with words: out.words + copy_int(0, s0()) + copy_int(1, s1()) + [2483027968] // 94000000
      out = out with words: out.words + thunk_end(thunk)
  return out

fn thunk_start(thunk: Thunk) -> List<Int>
  pairs = thunk_pairs(thunk, 2835349504, 1828716544) // a9000000, 6d000000
  return add_int(sp(), sp(), -thunk_frame(thunk)) + pairs + store(SizeX, 30, sp(), 128)

fn thunk_end(thunk: Thunk) -> List<Int>
  pairs = thunk_pairs(thunk, 2839543808, 1832910848) // a9400000, 6d400000
  return load(SizeX, 30, sp(), 128) + pairs + add_int(sp(), sp(), thunk_frame(thunk)) + [return_word()]

fn thunk_frame(thunk: Thunk) -> Int
  match thunk
    FreeFloatThunk => return 320
    _ => return 144

// Rejestry, które zachowuje: x0–x15, a w FreeFloatThunk także d0–d7 i d16–d29. KeepThunk oddaje wynik w x0 i x1.
fn thunk_pairs(thunk: Thunk, int_op: Int, float_op: Int) -> List<Int>
  var out = []
  var place = 0
  for r in [0, 2, 4, 6, 8, 10, 12, 14]
    if not (r == 0 && thunk is KeepThunk)
      out = out + [thunk_pair(int_op, r, place)]
      place = place + 2
  if thunk is FreeFloatThunk
    place = 18
    for r in [0, 2, 4, 6, 16, 18, 20, 22, 24, 26, 28]
      out = out + [thunk_pair(float_op, r, place)]
      place = place + 2
  return out

fn thunk_pair(op: Int, r: Int, place: Int) -> Int
  return op + place * 32768 + (r + 1) * 1024 + sp() * 32 + r

// ---------- adresy ----------

// Liczba do dodania do rozkazu o numerze at.
type Patch
  at: Int
  value: Int

fn link(code: Code, bases: Bases) -> List<Int> | LinkError
  var patches = []
  for r in code.refs
    to = try address(code, bases, r.symbol)
    from = bases.code + 4 * r.at
    if r.page
      // adrp: odległość w stronach po 4096 bajtów, a w add reszta adresu.
      pages = to / 4096 - from / 4096
      if pages < -1048576 || pages >= 1048576
        return LinkError(message: "dane programu za daleko od kodu")
      p = low_part(pages, 2097152)
      patches = patches + [Patch(at: r.at, value: p % 4 * 536870912 + p / 4 * 32)]
      patches = patches + [Patch(at: r.at + 1, value: to % 4096 * 1024)]
    else
      words = (to - from) / 4
      if words < -33554432 || words >= 33554432
        return LinkError(message: "program większy niż 128 MB")
      patches = patches + [Patch(at: r.at, value: low_part(words, 67108864))]
  var out = []
  // Następna liczba do dodania.
  var k = 0
  for w in code.words
    if k < len(patches) && at(patches, k).at == len(out)
      out = out + [w + at(patches, k).value]
      k = k + 1
    else
      out = out + [w]
  return out

// Testy link: rozkaz spod adresu 4096 odnosi się do funkcji runtime pod adresem helper.
fn linked_call(helper: Int) -> List<Int> | LinkError
  example linked_call(4088) == [2550136830, 2432696320] // bl o dwa rozkazy wstecz
  example linked_call(1073741824) == LinkError(message: "program większy niż 128 MB")

  return linked_reference(2483027968, false, helper)

fn linked_address(helper: Int) -> List<Int> | LinkError
  example linked_address(12296) == [3489660928, 2432704512] // dwie strony dalej i 8 bajtów
  example linked_address(1099511627776) == LinkError(message: "dane programu za daleko od kodu")

  return linked_reference(2415919104, true, helper)

fn linked_reference(word: Int, page: Bool, helper: Int) -> List<Int> | LinkError
  refs = [Reference(at: 0, page: page, symbol: HelpSymbol(id: 0))]
  code = Code(words: [word, 2432696320], refs: refs, starts: empty_map(), thunks: [])
  return link(code, Bases(code: 4096, data: 0, ones: 0, helpers: [helper]))

fn address(code: Code, bases: Bases, symbol: Symbol) -> Int | LinkError
  match symbol
    FnSymbol s =>
      match get(code.starts, s.id)
        Int start => return bases.code + 4 * start
        _ => return LinkError(message: "funkcja bez kodu")
    HelpSymbol s => return at(bases.helpers, s.id)
    DataSymbol s => return bases.data + s.offset
    OneSymbol s => return bases.ones + 16 * s.id
    ThunkSymbol s =>
      for t in code.thunks
        if t.thunk == s.thunk
          return bases.code + 4 * t.at
      return LinkError(message: "funkcja bez kodu")

// ---------- tekst ----------

type Label
  at: Int
  name: String

fn code_text(code: Code) -> String
  words = code.words.map(w => hex_word(w) + "\n")
  refs = code.refs.map(r => reference_text(r))
  var labels = code.thunks.map(t => Label(at: t.at, name: thunk_name(t.thunk)))
  for id in keys(code.starts)
    labels = labels + [Label(at: get(code.starts, id) as Int or 0, name: "fn " + to_string(id))]
  sorted = sort_by(sort_by(labels, x => x.name), x => x.at)
  return join(words + refs + sorted.map(x => to_string(x.at) + " " + x.name + "\n"), "")

fn reference_text(r: Reference) -> String
  if r.page
    return to_string(r.at) + " page " + symbol_text(r.symbol) + "\n"
  return to_string(r.at) + " call " + symbol_text(r.symbol) + "\n"

fn symbol_text(symbol: Symbol) -> String
  match symbol
    FnSymbol s => return "Fn(" + to_string(s.id) + ")"
    HelpSymbol s => return "Help(" + to_string(s.id) + ")"
    DataSymbol s => return "Data(" + to_string(s.offset) + ")"
    OneSymbol s => return "One(" + to_string(s.id) + ")"
    ThunkSymbol s => return "Thunk(" + thunk_name(s.thunk) + ")"

fn thunk_name(thunk: Thunk) -> String
  match thunk
    FreeThunk => return "Free"
    FreeFloatThunk => return "FreeF"
    KeepThunk => return "Keep"
