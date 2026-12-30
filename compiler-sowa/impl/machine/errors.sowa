fn add_cold(frame: Frame, out: Out) -> Out
  var next = out
  for c in out.cold
    start = len(next.words)
    next = next with patches: next.patches + [Skip(at: c.from, to: start)]
    match c.what
      ErrorCold e => next = add_error(frame, next, e.why, e.clean)
      CleanCold e => next = add_cleaning(frame, next, e.clean)
      FreeCold e => next = add_free(frame, next, c.from, e.rep, e.pointer)
  return next

// Zwalnia wartość i wraca za skok.
fn add_free(frame: Frame, out: Out, from: Int, rep: Int, pointer: Bool) -> Out
  var kind = rep
  var back = from + 1
  if pointer
    kind = rep + free_pointer()
    // Także za zapis licznika.
    back = from + 2
  next = add(out, set_int(s1(), kind))
  if frame.homes.floats
    return add_jump(add_call(next, ThunkSymbol(thunk: FreeFloatThunk)), back)
  return add_jump(add_call(next, ThunkSymbol(thunk: FreeThunk)), back)

// Cechy w argumencie funkcji zwalniającej: x0 to sam wskaźnik, a nie adres miejsca z wartością; trzeba oddać
// jedną referencję, a nie zwolnić wartość, której licznik już sprawdzono.
fn free_pointer() -> Int
  return 1073741824

fn free_reference() -> Int
  return 2147483648

fn add_error(frame: Frame, out: Out, why: Why, clean: Int) -> Out
  asked = add_address(add(out, error_args(frame, why)), s0(), HelpSymbol(id: error_helper(frame.helpers, why)))
  called = add_call(asked, ThunkSymbol(thunk: KeepThunk))
  // ldp x0, x1, [sp]: mogły z nich korzystać wartości do zwolnienia.
  error = copy_int(1, 0) + copy_int(s1(), 1) + [2839545824] + add_int(sp(), sp(), 16) + copy_int(error_reg(), s1())
  return add_releases(frame, add(called, error), clean)

// Zachowuje x0 i x1 na stosie, a potem wpisuje do nich dane do komunikatu.
fn error_args(frame: Frame, why: Why) -> List<Int>
  match why
    WhyInt w => return one_arg(frame, w.reg)
    WhyRem w => return one_arg(frame, w.reg)
    WhyAt w =>
      index = fetch(frame, w.index, s0())
      length = fetch(frame, w.length, s1())
      ready = index.words + length.words + copy_int(s0(), index.p) + copy_int(s1(), length.p)
      return ready + [keep_pair()] + copy_int(0, s0()) + copy_int(1, s1())
    _ => return [keep_pair()]

fn one_arg(frame: Frame, reg: Int) -> List<Int>
  value = fetch(frame, reg, s0())
  return value.words + copy_int(s0(), value.p) + [keep_pair()] + copy_int(0, s0())

// stp x0, x1, [sp, #-16]!
fn keep_pair() -> Int
  return 2847868896 // a9bf07e0

fn error_helper(helpers: Helpers, why: Why) -> Int
  match why
    WhyInt => return helpers.err_int
    WhyMul => return helpers.err_mul
    WhyFin => return helpers.err_fin
    WhyDiv => return helpers.err_div
    WhyRem => return helpers.err_rem
    WhyAt => return helpers.err_at

fn add_cleaning(frame: Frame, out: Out, clean: Int) -> Out
  return add_releases(frame, add(out, copy_int(error_reg(), 1)), clean)

// Listy sprzątania mają wspólne końce, więc każde zwolnienie jest w funkcji raz.
fn add_releases(frame: Frame, out: Out, clean: Int) -> Out
  var next = out
  var id = clean
  while true
    match get(next.released, id)
      Int place => return add_jump(next, place)
      _ => next = next with released: put(next.released, id, len(next.words))
    if id < 0
      return add(next, copy_int(s1(), error_reg()) + leave(frame) + copy_int(1, s1()) + [return_word()])
    x = at(frame.func.cleans, id)
    next = add_call(add(next, held_value(frame, x)), ThunkSymbol(thunk: FreeThunk))
    id = x.next
  return next

fn held_value(frame: Frame, x: Clean) -> List<Int>
  match x.what
    HeldReg h =>
      value = fetch(frame, h.reg, s0())
      return value.words + copy_int(s0(), value.p) + set_int(s1(), x.rep + free_pointer() + free_reference())
    HeldMemory h =>
      place = spot(frame, h.at, s0())
      return place.words + add_int(s0(), place.base, place.offset) + set_int(s1(), x.rep + free_reference())
