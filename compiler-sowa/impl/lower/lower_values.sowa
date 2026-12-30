// lower.rs:656 (h)
fn helper(c: Ctx, name: String) -> Target
  return HelpTarget(id: get(c.helps, name) as Int or -1)

// Rust kończy się tu przez panic!.
fn known_help(c: Ctx, s: Low, name: String) -> Low
  if has_key(c.helps, name)
    return s
  return bug(s, "nie ma pomocnika " + name)

// lower.rs:663
fn call(c: Ctx, s: Low, name: String, args: List<Operand>) -> Low
  g = known_help(c, s, name)
  return ins(g, CallFn(target: helper(c, name), args: args, result: NoReg, clean: NoClean))

// lower.rs:667
fn call_r(c: Ctx, s: Low, name: String, args: List<Operand>) -> Low
  r = next_reg(s)
  g = known_help(c, new_int(s), name)
  return ins(g, CallFn(target: helper(c, name), args: args, result: Reg(reg: r), clean: NoClean))

// lower.rs:674 (try_)
fn try_call(c: Ctx, s: Low, name: String, args: List<Operand>) -> Low
  r = next_reg(s)
  id = clean_id(s)
  g = known_help(c, risk(new_int(s)), name)
  return ins(g, CallFn(target: helper(c, name), args: args, result: Reg(reg: r), clean: CleanAt(id: id)))

// lower.rs:682
fn call_b(c: Ctx, s: Low, name: String, args: List<Operand>) -> Low
  r = next_reg(s)
  g = call_r(c, s, name, args)
  return int_ins(g, IntOp(op: AluAnd, d: r + 1, left: r, right: Imm(value: 1)))

fn addr_of(s: Low, m: Memory) -> Operand
  match m
    RegAt a =>
      if a.offset == 0
        return InReg(reg: a.reg)
      return InReg(reg: next_reg(s))
    SlotAt => return InReg(reg: next_reg(s))

// lower.rs:688
fn addr(s: Low, m: Memory) -> Low
  a = RegAt(reg: next_reg(s), offset: 0)
  match m
    RegAt x =>
      if x.offset == 0
        return s
      return int_ins(s, AddressOf(d: a.reg, at: m))
    SlotAt => return int_ins(s, AddressOf(d: a.reg, at: m))

fn reg_of(s: Low, o: Operand) -> Int
  match o
    InReg r => return r.reg
    _ => return next_reg(s)

// lower.rs:696
fn reg(s: Low, o: Operand) -> Low
  match o
    InReg => return s
    Imm n => return int_ins(s, LoadInt(d: next_reg(s), value: n.value))
    WideImm n => return int_ins(s, LoadWide(d: next_reg(s), high: n.high, low: n.low))

fn offset_of(m: Memory) -> Int
  match m
    SlotAt a => return a.offset
    RegAt a => return a.offset

// lower.rs:706
fn copy(s: Low, to: Memory, from: Memory, n: Int) -> Low
  if to == from
    return s
  if offset_of(to) % 16 == 0 && offset_of(from) % 16 == 0
    return ins(s, CopyBytes(to: to, from: from, size: n))
  var g = s
  var i = 0
  while i < n
    r = next_reg(g)
    g = int_ins(g, Load(size: SizeX, d: r, at: past(from, i)))
    g = ins(g, Store(size: SizeX, value: InReg(reg: r), at: past(to, i)))
    i = i + 8
  return g

// lower.rs:720
fn zero(s: Low, a: At, k: Kind) -> Low
  match a
    AtMemory m =>
      if k is KText
        return ins(s, Store(size: SizeX, value: Imm(value: 0), at: past(m.at, 8)))
      return ins(s, Store(size: SizeX, value: Imm(value: 0), at: m.at))
    AtOperand o =>
      match o.value
        InReg r => return ins(s, LoadInt(d: r.reg, value: 0))
        _ => return s
    _ => return s

// lower.rs:730
fn held_at(a: At) -> Held
  match a
    AtMemory m => return HeldMemory(at: m.at)
    AtOperand o =>
      match o.value
        InReg r => return HeldReg(reg: r.reg)
        _ => return HeldReg(reg: -1)
    _ => return HeldReg(reg: -1)

// lower.rs:738
fn owned(c: Ctx, s: Low, k: Kind, a: At) -> MadeVal
  if is_scalar(k) || a is AtNone
    return MadeVal(state: s, value: new_val(k, a, 0))
  var g = s
  var place = a
  match a
    AtOperand o =>
      r = reg_of(g, o.value)
      g = reg(g, o.value)
      place = AtOperand(value: InReg(reg: r))
    _ => _ = a
  m = rep(c, g, k)
  id = m.value
  g = hold(m.state, held_at(place), id)
  tok = last_tok(g)
  return MadeVal(state: g, value: new_val(k, place, tok))

// lower.rs:749
fn temp(s: Low, k: Kind) -> Low
  return temp_place(s, size_of(k))

// lower.rs:752
fn load(s: Low, m: Memory, k: Kind) -> MadeVal
  if is_wide(k)
    return MadeVal(state: s, value: new_val(k, AtMemory(at: m), 0))
  r = next_reg(s)
  if k is KFloat
    return MadeVal(state: float_ins(s, Load(size: SizeD, d: r, at: m)), value: new_val(KFloat, AtFloat(reg: r), 0))
  return MadeVal(state: int_ins(s, Load(size: cell_of(k), d: r, at: m)), value: new_val(k, AtOperand(value: InReg(reg: r)), 0))

// lower.rs:766
fn store(s: Low, a: At, k: Kind, m: Memory) -> Low
  match a
    AtNone => return ins(s, Store(size: SizeX, value: Imm(value: 0), at: m))
    AtOperand o => return ins(s, Store(size: cell_of(k), value: o.value, at: m))
    AtFloat f => return ins(s, Store(size: SizeD, value: InReg(reg: f.reg), at: m))
    AtMemory f => return copy(s, m, f.at, size_of(k))

// lower.rs:775
fn inc(c: Ctx, s: Low, a: At, k: Kind) -> Low
  match a
    AtMemory m =>
      if k is KText
        return inc_wide(c, s, m.at, past(m.at, 15), CcEq, 16, "str_inc")
      if k is KDyn
        return inc_wide(c, s, m.at, m.at, CcHs, 7, "dyn_inc")
      return s
    AtOperand o =>
      match o.value
        InReg r => return ins(s, Retain(reg: r.reg))
        _ => return s
    _ => return s

fn inc_wide(c: Ctx, s: Low, m: Memory, tag: Memory, cc: Compare, edge: Int, name: String) -> Low
  r = next_reg(s)
  var g = int_ins(s, Load(size: SizeB, d: r, at: tag))
  yes = next_label(g)
  g = br(labels(g, 2), cc, r, Imm(value: edge), yes, yes + 1)
  g = start(g, yes)
  a = addr_of(g, m)
  g = call(c, addr(g, m), name, [a])
  return start(jmp(g, yes + 1), yes + 1)

// lower.rs:798
fn own(c: Ctx, s: Low, v: Val) -> MadeAt
  x = sure(s, v)
  w = x.value
  g = x.state
  if w.tok != 0
    return MadeAt(state: let_go(g, w.tok), value: w.at)
  match w.at
    AtOperand o =>
      match o.value
        InReg r =>
          if is_scalar(w.kind)
            return MadeAt(state: g, value: w.at)
          d = next_reg(g)
          moved = int_ins(g, Move(d: d, from: r.reg))
          if w.konst
            return MadeAt(state: moved, value: AtOperand(value: InReg(reg: d)))
          return MadeAt(state: ins(moved, Retain(reg: d)), value: AtOperand(value: InReg(reg: d)))
        _ => return MadeAt(state: g, value: w.at)
    AtMemory m =>
      t = temp(g, w.kind)
      to = last_place(t)
      copied = copy(t, to, m.at, size_of(w.kind))
      if w.konst
        return MadeAt(state: copied, value: AtMemory(at: to))
      return MadeAt(state: inc(c, copied, AtMemory(at: to), w.kind), value: AtMemory(at: to))
    _ => return MadeAt(state: g, value: w.at)

// lower.rs:826
fn own_val(c: Ctx, s: Low, v: Val) -> MadeVal
  if v.tok != 0 || is_scalar(v.kind)
    return MadeVal(state: s, value: v)
  m = own(c, s, v)
  a = m.value
  return owned(c, m.state, v.kind, a)

// lower.rs:835
fn pin(c: Ctx, s: Low, v: Val) -> MadeVal
  if v.tok != 0 || v.konst
    return MadeVal(state: s, value: v)
  match v.at
    AtFloat f =>
      d = next_reg(s)
      return MadeVal(state: float_ins(s, Move(d: d, from: f.reg)), value: v with at: AtFloat(reg: d))
    AtOperand o =>
      match o.value
        InReg r =>
          if is_scalar(v.kind)
            d = next_reg(s)
            return MadeVal(state: int_ins(s, Move(d: d, from: r.reg)), value: v with at: AtOperand(value: InReg(reg: d)))
        _ => _ = v
    _ => _ = v
  return own_val(c, s, v)

// lower.rs:851
fn done(s: Low, v: Val) -> Low
  if v.tok == 0
    return s
  return drop_tok(s, v.tok)

// lower.rs:857
fn mem(s: Low, v: Val) -> MadeMemory
  return mem_at(s, v.at, v.kind)

// lower.rs:867
fn mem_at(s: Low, a: At, k: Kind) -> MadeMemory
  match a
    AtMemory m => return MadeMemory(state: s, value: m.at)
    _ =>
      g = temp(s, k)
      m = last_place(g)
      return MadeMemory(state: store(g, a, k, m), value: m)

// lower.rs:878
fn sure(s: Low, v: Val) -> MadeVal
  match v.at
    AtFloat f =>
      var g = s
      if v.raw
        id = clean_id(g)
        g = ins(risk(g), CheckFloat(reg: f.reg, clean: id))
      if not v.neg0
        return MadeVal(state: g, value: v with raw: false)
      z = next_reg(g)
      g = ins(new_float(new_float(g)), LoadFloat(d: z, value: 0.0))
      g = ins(g, FloatBin(op: FloatAdd, d: z + 1, left: f.reg, right: z))
      return MadeVal(state: g, value: v with at: AtFloat(reg: z + 1), raw: false, neg0: false)
    _ => return MadeVal(state: s, value: v)

// lower.rs:892
fn opnd(v: Val) -> Operand
  match v.at
    AtOperand o => return o.value
    _ => return Imm(value: 0)

fn float_reg(v: Val) -> Int
  match v.at
    AtFloat f => return f.reg
    _ => return -1

// lower.rs:905
fn to_dyn(c: Ctx, s: Low, v: Val) -> MadeVal
  m = sure(s, v)
  x = m.value
  g = m.state
  match x.kind
    KDyn => return MadeVal(state: g, value: x)
    KNever => return MadeVal(state: g, value: unit_val())
    KInt => return dyn_plain(dyn_tag(g, 1, x))
    KFloat => return dyn_plain(dyn_tag(g, 3, x))
    KBool => return dyn_bool(g, x)
    KText => return dyn_same(c, dyn_tag(g, 7, x), x)
    KBytes => return dyn_same(c, dyn_tag(g, 11, x), x)
    KList l =>
      if l.item is KDyn || l.item is KNever
        return dyn_same(c, dyn_tag(g, 9, x), x)
      return dyn_built(c, g, x)
    _ => return dyn_built(c, g, x)

// Numer wariantu V i bity wartości w nowym miejscu.
fn dyn_tag(s: Low, number: Int, v: Val) -> Low
  g = temp(s, KDyn)
  m = last_place(g)
  h = ins(g, Store(size: SizeX, value: Imm(value: number), at: m))
  match v.at
    AtOperand o => return ins(h, Store(size: SizeX, value: o.value, at: past(m, 8)))
    AtFloat f => return ins(h, Store(size: SizeD, value: InReg(reg: f.reg), at: past(m, 8)))
    AtMemory f => return copy(h, past(m, 8), f.at, 16)
    AtNone => return h

fn dyn_plain(s: Low) -> MadeVal
  m = last_place(s)
  return MadeVal(state: s, value: new_val(KDyn, AtMemory(at: m), 0))

fn dyn_bool(s: Low, v: Val) -> MadeVal
  g = temp(s, KDyn)
  m = last_place(g)
  h = ins(g, Store(size: SizeX, value: Imm(value: 4), at: m))
  return MadeVal(state: ins(h, Store(size: SizeB, value: opnd(v), at: past(m, 1))), value: new_val(KDyn, AtMemory(at: m), 0))

// Bity są te same, więc zmienia się tylko właściciel.
fn dyn_same(c: Ctx, s: Low, v: Val) -> MadeVal
  m = AtMemory(at: last_place(s))
  if v.tok == 0
    return MadeVal(state: s, value: (new_val(KDyn, m, 0) with konst: v.konst))
  return owned(c, let_go(s, v.tok), KDyn, m)

fn dyn_built(c: Ctx, s: Low, v: Val) -> MadeVal
  e = el(c, s, v.kind)
  number = e.value
  o = own(c, e.state, v)
  place = o.value
  f = mem_at(o.state, place, v.kind)
  from = f.value
  var g = temp(f.state, KDyn)
  m = last_place(g)
  to = addr_of(g, m)
  g = addr(g, m)
  a = addr_of(g, from)
  g = call(c, addr(g, from), "tv_", [to, a, Imm(value: number)])
  return owned(c, g, KDyn, AtMemory(at: m))

// lower.rs:955
fn from_dyn(c: Ctx, s: Low, v: Val, k: Kind) -> MadeVal
  if v.at is AtNone && k is KNever
    return MadeVal(state: s, value: never_val())
  w = mem(s, v)
  m = w.value
  e = el(c, w.state, k)
  number = e.value
  tag = from_dyn_tag(k)
  if tag == 0
    return from_dyn_ask(c, e.state, (v with at: AtMemory(at: m)), k, number)
  // Wartości z pamięcią zostają u właściciela: bity są te same.
  r = next_reg(e.state)
  var g = int_ins(e.state, Load(size: SizeB, d: r, at: m))
  good = next_label(g)
  end = good + 2
  d = next_reg(g)
  if k is KFloat
    g = new_float(g)
  else
    g = new_int(g)
  g = start(br(labels(g, 3), CcEq, r, Imm(value: tag), good, good + 1), good + 1)
  g = start(jmp(from_dyn_bad(c, g, m, k, number, d), end), good)
  var to = AtOperand(value: InReg(reg: d)) as At
  if is_wide(k)
    to = AtMemory(at: past(m, 8))
  else
    g = ins(g, Load(size: cell_of(k), d: d, at: past(m, from_dyn_offset(k))))
    if k is KFloat
      to = AtFloat(reg: d)
  g = start(jmp(g, end), end)
  if v.tok == 0
    return MadeVal(state: g, value: new_val(k, to, 0) with konst: v.konst)
  if is_scalar(k)
    return MadeVal(state: drop_tok(g, v.tok), value: new_val(k, to, 0))
  return owned(c, let_go(g, v.tok), k, to)

fn from_dyn_offset(k: Kind) -> Int
  if k is KBool
    return 1
  return 8

// Numer wariantu, gdy wystarczy on do odczytania wartości.
fn from_dyn_tag(k: Kind) -> Int
  match k
    KInt => return 1
    KFloat => return 3
    KBool => return 4
    KText => return 7
    KBytes => return 11
    KList l =>
      if l.item is KDyn
        return 9
      return 0
    _ => return 0

fn from_dyn_ask(c: Ctx, s: Low, v: Val, k: Kind, number: Int) -> MadeVal
  o = own(c, s, v)
  place = o.value
  m = mem_at(o.state, place, KDyn)
  from = m.value
  var g = temp(m.state, k)
  to = last_place(g)
  a = addr_of(g, to)
  g = addr(g, to)
  b = addr_of(g, from)
  g = try_call(c, addr(g, from), "fv_", [a, b, Imm(value: number)])
  x = load(g, to, k)
  out = x.value.at
  return owned(c, x.state, k, out)

// Inny wariant. Udać się może tylko Int na miejscu Float.
fn from_dyn_bad(c: Ctx, s: Low, m: Memory, k: Kind, number: Int, d: Int) -> Low
  var g = temp(s, KDyn)
  from = last_place(g)
  g = inc(c, copy(g, from, m, 32), AtMemory(at: from), KDyn)
  g = temp_place(g, 16)
  to = last_place(g)
  a = addr_of(g, to)
  g = addr(g, to)
  b = addr_of(g, from)
  g = try_call(c, addr(g, from), "fv_", [a, b, Imm(value: number)])
  if is_wide(k)
    return g
  return ins(g, Load(size: cell_of(k), d: d, at: to))

// lower.rs:1025
fn coerce(c: Ctx, s: Low, v: Val, k: Kind) -> MadeVal
  if v.kind == k
    return MadeVal(state: s, value: v)
  if v.kind is KNever
    return coerce_never(s, k)
  if fits(s.kinds, v.kind, k)
    if v.tok == 0
      return MadeVal(state: s, value: v with kind: k)
    return owned(c, let_go(s, v.tok), k, v.at)
  if is_union(k) && not is_union(v.kind)
    match arm_for(s.kinds, v.kind, k)
      NoKind => _ = k
      Kind arm => return boxed(c, s, v, arm, k)
  // Na Dyn zamienia `to_dyn`: w unii z członem Dyn może leżeć też rekord.
  if k is KDyn
    return to_dyn(c, s, v)
  if is_union(v.kind) && has_arm(s.kinds, v.kind, k)
    return unboxed(c, s, v, k)
  if v.kind is KDyn
    return from_dyn(c, s, v, k)
  if v.kind is KInt && k is KFloat
    o = opnd(v)
    r = reg_of(s, o)
    g = reg(s, o)
    d = next_reg(g)
    return MadeVal(state: float_ins(g, ToFloat(d: d, value: r)), value: new_val(KFloat, AtFloat(reg: d), 0))
  return coerce_conv(c, s, v, k)

// Wartość, której nie ma: kod, który jej używa, nigdy się nie wykona.
fn coerce_never(s: Low, k: Kind) -> MadeVal
  match k
    KDyn => return MadeVal(state: s, value: unit_val())
    KFloat =>
      r = next_reg(s)
      return MadeVal(state: float_ins(s, LoadFloat(d: r, value: 0.0)), value: new_val(KFloat, AtFloat(reg: r), 0))
    KText =>
      g = temp(s, k)
      m = last_place(g)
      return MadeVal(state: copy_zero(g, m), value: (new_val(KText, AtMemory(at: m), 0) with konst: true))
    _ => return MadeVal(state: s, value: new_val(k, AtOperand(value: Imm(value: 0)), 0))

fn coerce_conv(c: Ctx, s: Low, v: Val, k: Kind) -> MadeVal
  e = el(c, s, v.kind)
  a = e.value
  f = el(c, e.state, k)
  b = f.value
  o = own(c, f.state, v)
  place = o.value
  p = mem_at(o.state, place, v.kind)
  from = p.value
  var g = temp(p.state, k)
  to = last_place(g)
  x = addr_of(g, to)
  g = addr(g, to)
  y = addr_of(g, from)
  g = try_call(c, addr(g, from), "conv", [x, Imm(value: b), y, Imm(value: a)])
  w = load(g, to, k)
  z = w.value.at
  return owned(c, w.state, k, z)

// Człon unii, którym stanie się wartość rodzaju k.
// lower.rs:1089
fn arm_for(u: Kinds, k: Kind, union: Kind) -> MaybeKind
  arms = arms_of(u, union)
  if k is not KDyn && contains(arms, k)
    return k
  lists = arms.filter(a => is_list(a))
  if k is KDyn
    return NoKind
  if is_list(k) && len(lists) > 0
    return at(lists, 0)
  if k is KInt && contains(arms, KFloat) && not contains(arms, KDyn)
    return KFloat
  if contains(arms, KDyn)
    return KDyn
  return NoKind

// Wartość w pudełku, jako unia.
// lower.rs:1102
fn boxed(c: Ctx, s: Low, v: Val, arm: Kind, to: Kind) -> MadeVal
  m = coerce(c, s, v, arm)
  x = m.value
  o = own(c, m.state, x)
  from = o.value
  n = arm_rep(c, o.state, arm)
  number = n.value
  var g = call_r(c, n.state, "alloc", [Imm(value: 16 + (size_of(arm) + 15) / 16 * 16)])
  p = last_reg(g)
  g = ins(g, Store(size: SizeX, value: Imm(value: number), at: RegAt(reg: p, offset: 8)))
  g = store(g, from, arm, RegAt(reg: p, offset: 16))
  return owned(c, g, to, AtOperand(value: InReg(reg: p)))

// lower.rs:1113
fn arm_of(s: Low, p: Int) -> Low
  return int_ins(s, Load(size: SizeX, d: next_reg(s), at: RegAt(reg: p, offset: 8)))

// lower.rs:1120
fn unboxed(c: Ctx, s: Low, v: Val, k: Kind) -> MadeVal
  o = opnd(v)
  p = reg_of(s, o)
  n = arm_rep(c, reg(s, o), k)
  number = n.value
  var g = arm_of(n.state, p)
  r = last_reg(g)
  good = next_label(g)
  end = good + 2
  g = br(labels(g, 3), CcEq, r, Imm(value: number), good, good + 1)
  d = next_reg(g)
  if k is KFloat
    g = new_float(g)
  else
    g = new_int(g)
  g = start(jmp(unboxed_bad(c, start(g, good + 1), p, v.kind, k, d), end), good)
  m = RegAt(reg: p, offset: 16)
  if is_scalar(k) && not is_one(k)
    g = ins(g, Load(size: cell_of(k), d: d, at: m))
  g = start(jmp(g, end), end)
  if is_rec(k) || is_one(k)
    if v.tok == 0
      return MadeVal(state: g, value: v with kind: k)
    return owned(c, let_go(g, v.tok), k, v.at)
  if k is KFloat
    return MadeVal(state: done(g, v), value: new_val(k, AtFloat(reg: d), 0))
  if is_scalar(k)
    return MadeVal(state: done(g, v), value: new_val(k, AtOperand(value: InReg(reg: d)), 0))
  x = load(g, m, k)
  w = x.value
  if v.tok == 0
    return MadeVal(state: x.state, value: w)
  y = own_val(c, x.state, w)
  out = y.value
  return MadeVal(state: done(y.state, v), value: out)

fn unboxed_bad(c: Ctx, s: Low, p: Int, f: Kind, k: Kind, d: Int) -> Low
  var g = temp(ins(s, Retain(reg: p)), f)
  from = last_place(g)
  g = temp_place(store(g, AtOperand(value: InReg(reg: p)), f, from), 32)
  to = last_place(g)
  a = addr_of(g, to)
  g = addr(g, to)
  b = addr_of(g, from)
  t = el(c, addr(g, from), k)
  number = t.value
  e = el(c, t.state, f)
  other = e.value
  g = try_call(c, e.state, "conv", [a, Imm(value: number), b, Imm(value: other)])
  if is_scalar(k)
    return ins(g, Load(size: cell_of(k), d: d, at: to))
  return g

// lower.rs:1169
fn one_val(c: Ctx, s: Low, name: String) -> MadeVal
  o = one(s, name)
  n = o.value
  p = rep(c, o.state, KOne(name: name))
  g = p.state
  r = next_reg(g)
  v = new_val(KOne(name: name), AtOperand(value: InReg(reg: r)), 0)
  return MadeVal(state: int_ins(g, OneAt(d: r, id: n)), value: v with konst: true)

// lower.rs:1177
fn copy_zero(s: Low, m: Memory) -> Low
  g = ins(s, Store(size: SizeX, value: Imm(value: 0), at: m))
  return ins(g, Store(size: SizeX, value: Imm(value: 0), at: past(m, 8)))

// lower.rs:1181
fn boolean(c: Ctx, s: Low, v: Val) -> MadeOperand
  if v.kind is KBool || v.kind is KNever
    return MadeOperand(state: s, value: opnd(v))
  d = to_dyn(c, s, v)
  x = d.value
  o = own(c, d.state, x)
  place = o.value
  m = mem_at(o.state, place, KDyn)
  from = m.value
  a = addr_of(m.state, from)
  g = try_call(c, addr(m.state, from), "v_bool", [a])
  r = last_reg(g)
  return MadeOperand(state: g, value: InReg(reg: r))

// lower.rs:1195
fn array(c: Ctx, s: Low, vs: List<Val>) -> MadeOperand
  var g = s
  var all = []
  for v in vs
    d = to_dyn(c, g, v)
    all = all + [d.value]
    g = d.state
  var n = len(vs)
  if n == 0
    n = 1
  g = temp_place(g, 32 * n)
  m = last_place(g)
  var i = 0
  for v in all
    o = own(c, g, v)
    place = o.value
    g = store(o.state, place, KDyn, past(m, 32 * i))
    i = i + 1
  a = addr_of(g, m)
  return MadeOperand(state: addr(g, m), value: a)
