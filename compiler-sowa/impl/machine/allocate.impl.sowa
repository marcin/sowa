// Przydział rejestrów (linear scan): każdy rejestr kodu pośredniego żyje w jednym ciągłym odcinku kodu i przez cały
// ten czas ma jeden dom: rejestr procesora albo miejsce w ramce. Gdy rejestrów brakuje, do ramki idzie ten
// najrzadziej używany, przy czym użycia w pętlach liczą się więcej.

// Rejestr kodu pośredniego, który trzyma teraz rejestr procesora albo miejsce w ramce o numerze p.
type Active
  reg: Int
  class: Class
  p: Int
  to: Int
  cost: Float

// Dom wartości jest albo w regs (numer rejestru procesora), albo w places (miejsce w ramce).
type Scan
  regs: Map<Int, Int>
  places: Map<Int, Int>
  active: List<Active>
  in_frame: List<Active>
  free_slots: List<Int>
  slots: Int
  saved: List<Int>
  saved_floats: List<Int>
  floats: Bool

fn allocate(f: Func) -> Homes
  hints = register_hints(f)
  friends = move_friends(f)
  calls = call_places(f)
  var scan = Scan(
    regs: empty_map(), places: empty_map(), active: [], in_frame: [], free_slots: [], slots: 0, saved: [],
    saved_floats: [], floats: false,
  )
  // Pierwsze wołanie, które nie leży przed bieżącym odcinkiem.
  var call = 0
  for range in live_ranges(f)
    while call < len(calls) && at(calls, call) < range.from
      call = call + 1
    crosses = call < len(calls) && at(calls, call) < range.to
    scan = expire(scan, range.from)
    friend = get(friends, range.reg) as Int or -1
    // Najlepiej rejestr, z którego albo do którego wartość i tak trzeba przepisać.
    wanted = [get(scan.regs, friend) as Int or -1, get(hints, range.reg) as Int or -1, get(hints, friend) as Int or -1]
    entry = Active(reg: range.reg, class: at(f.regs, range.reg), p: 0, to: range.to, cost: use_cost(range))
    scan = settle(scan, entry, crosses, wanted)
  var homes = []
  while len(homes) < len(f.regs)
    homes = homes + [home(scan, len(homes))]
  return Homes(
    homes: homes, slots: scan.slots, saved: scan.saved, saved_floats: scan.saved_floats, calls: len(calls) > 0,
    floats: scan.floats,
  )

fn home(scan: Scan, reg: Int) -> Home
  match get(scan.regs, reg)
    Int p => return RegHome(p: p)
    _ => _ = reg
  match get(scan.places, reg)
    Int slot => return FrameHome(slot: slot)
    _ => return NoHome

// Rejestry, które wołana funkcja zachowuje, stoją na końcu.
fn registers(class: Class, crosses: Bool) -> List<Int>
  match class
    IntClass =>
      if crosses
        return [19, 20, 21, 22, 23, 24, 25, 26, 27]
      return [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 19, 20, 21, 22, 23, 24, 25, 26, 27]
    FloatClass =>
      if crosses
        return [8, 9, 10, 11, 12, 13, 14]
      return [0, 1, 2, 3, 4, 5, 6, 7, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 8, 9, 10, 11, 12, 13, 14]

// Zwalnia rejestry i miejsca wartości, których życie skończyło się przed start.
fn expire(scan: Scan, start: Int) -> Scan
  active = scan.active.filter(x => x.to > start)
  ended = scan.in_frame.filter(x => x.to <= start).map(x => x.p)
  if len(ended) == 0
    return scan with active: active
  in_frame = scan.in_frame.filter(x => x.to > start)
  return scan with active: active, in_frame: in_frame, free_slots: scan.free_slots + ended

fn settle(scan: Scan, entry: Active, crosses: Bool, wanted: List<Int>) -> Scan
  pool = registers(entry.class, crosses)
  taken = scan.active.filter(x => x.class == entry.class).map(x => x.p)
  for p in wanted
    if contains(pool, p) && not contains(taken, p)
      return take_reg(scan, entry with p: p)
  for p in pool
    if not contains(taken, p)
      return take_reg(scan, entry with p: p)
  rivals = scan.active.filter(x => x.class == entry.class && contains(pool, x.p))
  if len(rivals) == 0
    return take_slot(scan, entry)
  var victim = at(rivals, 0)
  for x in rivals
    if x.cost < victim.cost
      victim = x
  if victim.cost >= entry.cost
    return take_slot(scan, entry)
  // Wartość wyrzucona do ramki leży tam przez całe swoje życie, więc miejsce musi być nowe.
  active = scan.active.filter(x => x.reg != victim.reg)
  places = put(scan.places, victim.reg, scan.slots)
  next = scan with active: active, places: places, regs: drop_key(scan.regs, victim.reg), slots: scan.slots + 1
  return take_reg(next, entry with p: victim.p)

fn take_reg(scan: Scan, entry: Active) -> Scan
  p = entry.p
  next = scan with regs: put(scan.regs, entry.reg, p), active: scan.active + [entry]
  if entry.class is IntClass
    if p >= 19 && not contains(next.saved, p)
      return next with saved: next.saved + [p]
    return next
  if p < 8 || p > 15
    return next with floats: true
  if not contains(next.saved_floats, p)
    return next with saved_floats: next.saved_floats + [p]
  return next

fn take_slot(scan: Scan, entry: Active) -> Scan
  count = len(scan.free_slots)
  if count == 0
    return keep_slot((scan with slots: scan.slots + 1), entry with p: scan.slots)
  slot = at(scan.free_slots, count - 1)
  return keep_slot((scan with free_slots: without_last(scan.free_slots)), entry with p: slot)

fn keep_slot(scan: Scan, entry: Active) -> Scan
  return scan with places: put(scan.places, entry.reg, entry.p), in_frame: scan.in_frame + [entry]

fn without_last(list: List<Int>) -> List<Int>
  var out = []
  for x in list
    if len(out) + 1 < len(list)
      out = out + [x]
  return out

// ---------- podpowiedzi ----------

// Rejestry, w których wartość przychodzi albo ma się znaleźć: parametry, argumenty i wyniki.
fn register_hints(f: Func) -> Map<Int, Int>
  var out = empty_map()
  for p in argument_places(f, f.params.map(r => InReg(reg: r)))
    out = put(out, at(f.params, len(out)), p)
  for id in f.order
    for ins in at(f.blocks, id).ins
      match ins
        CallFn i =>
          places = argument_places(f, i.args)
          var k = 0
          for a in i.args
            match a
              InReg r => out = first_hint(out, r.reg, at(places, k))
              _ => _ = a
            k = k + 1
          match i.result
            Reg r => out = first_hint(out, r.reg, 0)
            NoReg => _ = ins
        Ret =>
          for r in reads(ins)
            out = first_hint(out, r, 0)
        _ => _ = ins
  return out

fn first_hint(hints: Map<Int, Int>, reg: Int, p: Int) -> Map<Int, Int>
  if has_key(hints, reg)
    return hints
  return put(hints, reg, p)

// Rejestry połączone przepisaniem: gdy mogą mieć ten sam dom, przepisanie znika.
fn move_friends(f: Func) -> Map<Int, Int>
  var out = empty_map()
  for id in f.order
    for ins in at(f.blocks, id).ins
      match ins
        Move i =>
          out = put(out, i.d, i.from)
          if not has_key(out, i.from)
            out = put(out, i.from, i.d)
        _ => _ = ins
  return out

fn call_places(f: Func) -> List<Int>
  var out = []
  var pos = 2
  for id in f.order
    for ins in at(f.blocks, id).ins
      if ins is CallFn
        out = out + [pos]
      pos = pos + 2
  return out
