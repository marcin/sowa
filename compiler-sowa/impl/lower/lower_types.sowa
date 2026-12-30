// lower.rs:1386
fn ty_desc(c: Ctx, s: Low, t: TypeExpr, caps: List<Caught>, d: Desc) -> MadeDesc
  match t
    UnionType u =>
      var g = s
      var out = add_words(d, [7, len(u.alts)])
      for x in u.alts
        m = ty_desc(c, g, x, caps, out)
        out = m.value
        g = m.state
      return MadeDesc(state: g, value: out)
    NamedType n =>
      b = base_desc(c, s, n.name, n.args, caps)
      base = b.value
      match n.cond
        NoCond => return MadeDesc(state: b.state, value: join_desc(d, base))
        Cond x =>
          o = closure_begin(c, b.state, x.param, note_key(x.test.id, 1), caps)
          outer = o.value
          v = ex(c, o.state, x.test)
          result = v.value
          g = closure_end(c, return_value(c, v.state, result), outer)
          out = desc_fn(join_desc(add_words(d, [8]), base), outer.id)
          m = desc_text(g, out, names.type_text(t))
          words = m.value
          return hints(m.state, facts.hints(x), words)

fn base_desc(c: Ctx, s: Low, name: String, args: List<TypeExpr>, caps: List<Caught>) -> MadeDesc
  d = new_desc()
  match facts.prim(name)
    facts.NoPrim => _ = name
    p => return MadeDesc(state: s, value: add_words(d, [0, facts.prim_number(p)]))
  if name == "List"
    return arg_descs(c, s, args, 1, caps, add_words(d, [2]))
  if name == "Map"
    return arg_descs(c, s, args, 2, caps, add_words(d, [3]))
  if names.is_cap(name)
    return desc_text(s, add_words(d, [4]), name)
  if names.is_type(c.env, name)
    return desc_text(s, add_words(d, [5]), name)
  if has_key(c.env.variants, name)
    return desc_text(s, add_words(d, [6]), name)
  return MadeDesc(state: s, value: add_words(d, [1]))

fn arg_descs(c: Ctx, s: Low, args: List<TypeExpr>, n: Int, caps: List<Caught>, d: Desc) -> MadeDesc
  var g = s
  var out = d
  var i = 0
  while i < n
    if i < len(args)
      m = ty_desc(c, g, at(args, i), caps, out)
      out = m.value
      g = m.state
    else
      out = add_words(out, [1])
    i = i + 1
  return MadeDesc(state: g, value: out)

// lower.rs:1434
fn hints(s: Low, h: facts.Hints, d: Desc) -> MadeDesc
  var bits = flag(h.min is not facts.NoFloat, 1) + flag(h.max is not facts.NoFloat, 2)
  bits = bits + flag(h.length is not facts.NoInt, 4) + flag(h.min_length is not facts.NoInt, 8) + flag(h.max_length is not facts.NoInt, 16)
  bits = bits + flag(h.pattern is not facts.NoText, 32) + flag(h.prefix is not facts.NoText, 64)
  bits = bits + flag(h.min_open, 128) + flag(h.max_open, 256) + flag(h.digits, 512) + flag(h.email, 1024)
  var out = add_words(d, [bits])
  for x in [h.min, h.max]
    match x
      Float f => out = desc_float(out, f)
      _ => _ = x
  for x in [h.length, h.min_length, h.max_length]
    match x
      Int n => out = desc_long(out, n / 4294967296, n % 4294967296)
      _ => _ = x
  var g = s
  for x in [h.pattern, h.prefix]
    match x
      String t =>
        m = desc_text(g, out, t)
        out = m.value
        g = m.state
      _ => _ = x
  return MadeDesc(state: g, value: out)

fn flag(on: Bool, n: Int) -> Int
  if on
    return n
  return 0

// lower.rs:1458
fn captured(s: Low, set: moves.Names) -> List<Caught>
  var out = []
  for name in sorted_names(set)
    i = find(s, name)
    if i >= 0
      v = var_at(s, i)
      out = out + [Caught(name: name, kind: v.kind, key: v.key)]
  return out

fn sorted_names(set: moves.Names) -> List<String>
  return sort_by(keys(set), n => n)

// lower.rs:1464
fn ty(c: Ctx, s: Low, t: PlacedType) -> MadeOperand
  caps = captured(s, moves.type_names(t.shape))
  if len(caps) == 0
    match get(s.ty_ids, t.place)
      Int i => return MadeOperand(state: s, value: Imm(value: i))
      NoKey => _ = t
  m = ty_desc(c, s, t.shape, caps, new_desc())
  d = m.value
  id = m.state.type_count
  g = new_type(m.state, d)
  if len(caps) == 0
    return MadeOperand(state: (g with ty_ids: put(g.ty_ids, t.place, id)), value: Imm(value: id))
  e = make_env(c, g, caps)
  env = e.reg
  number = e.rep
  made = call_r(c, e.state, "ty_new", [Imm(value: id), InReg(reg: env), Imm(value: number)])
  r = last_reg(made)
  return MadeOperand(state: made, value: InReg(reg: r))

// lower.rs:1484
fn env_rep(c: Ctx, s: Low, caps: List<Caught>) -> MadeInt
  key = join(caps.map(x => x.name + ":" + kind_key(x.kind)), ",")
  match get(s.envs, key)
    Int id => return MadeInt(state: s, value: id)
    NoKey =>
      id = s.rep_count
      g = s with envs: put(s.envs, key, id), rep_count: id + 1
      m = layout(c, g, id, 5, "λ", caps.map(x => LayoutField(name: x.name, kind: x.kind, offset: 0)))
      d = m.value
      return MadeInt(state: keep_rep(m.state, id, d), value: id)

// lower.rs:1499
fn make_env(c: Ctx, s: Low, caps: List<Caught>) -> MadeEnv
  m = env_rep(c, s, caps)
  number = m.value
  l = layout_at(m.state, number)
  var g = call_r(c, m.state, "alloc", [Imm(value: l.size)])
  r = last_reg(g)
  for f in l.fields
    v = read_var(g, find(g, f.name))
    o = own(c, g, v)
    from = o.value
    g = store(o.state, from, f.kind, RegAt(reg: r, offset: f.offset))
  return MadeEnv(state: g, reg: r, rep: number)

// lower.rs:1525 (closure_fn)
fn closure_begin(c: Ctx, s: Low, param: String, key: Int, caps: List<Caught>) -> MadeOuter
  id = s.func_count
  var g = s with func_count: id + 1
  var l = Layout(fields: [], size: 0)
  if len(caps) > 0
    m = env_rep(c, g, caps)
    number = m.value
    g = m.state
    l = layout_at(g, number)
  outer = Outer(gen: g.gen, scopes: g.scopes, ret: g.ret, id: id)
  g = g with gen: new_gen("λ"), scopes: no_scopes()
  g = add_param(new_int(g), 0)
  g = add_param(new_int(g), 1)
  g = add_param(new_int(g), 2)
  exit = next_label(g)
  g = labels(g, 1)
  g = g with ret: (no_ret() with at: AtMemory(at: RegAt(reg: 2, offset: 0)), exit: exit)
  var i = 0
  for x in caps
    v = load(g, RegAt(reg: 0, offset: at(l.fields, i).offset), x.kind)
    from = v.value.at
    g = borrow_var(v.state, x.name, x.key, x.kind, from)
    i = i + 1
  g = note(g, key, KDyn).state
  g = add_var(c, g, param, key, KDyn, AtMemory(at: RegAt(reg: 1, offset: 0)))
  return MadeOuter(state: open_scope(g), value: outer)

fn closure_end(c: Ctx, s: Low, outer: Outer) -> Low
  g = ret(start(close_scope(fall_off(c, s)), outer_exit(s)), NoReg)
  f = gen_func(g.gen)
  return keep_func((g with gen: outer.gen, scopes: outer.scopes, ret: outer.ret), outer.id, f)

fn outer_exit(s: Low) -> Int
  return s.ret.exit

// lower.rs:1513 (closure)
fn closure_value(c: Ctx, s: Low, id: Int, caps: List<Caught>) -> MadeVal
  var g = s
  var number = 0
  env = next_reg(g)
  if len(caps) == 0
    g = reg(g, Imm(value: 0))
  else
    m = make_env(c, g, caps)
    number = m.rep
    g = m.state
  code = next_reg(g)
  g = temp(int_ins(g, CodeAt(d: code, id: id)), KDyn)
  to = last_place(g)
  o = addr_of(g, to)
  g = call(c, addr(g, to), "v_fn", [o, InReg(reg: code), InReg(reg: env), Imm(value: number)])
  return owned(c, g, KDyn, AtMemory(at: to))

// lower.rs:1558
fn fall_off(c: Ctx, s: Low) -> Low
  if not is_open(s)
    return s
  check = s.ret.check
  g = return_value(c, (s with ret: set_check(s.ret, NoCheck)), unit_val())
  return g with ret: set_check(g.ret, check)

fn set_check(r: RetTo, check: MaybeCheck) -> RetTo
  return r with check: check

fn set_got(r: RetTo, k: Kind) -> RetTo
  return r with got: k

// lower.rs:1567 (return_)
fn return_value(c: Ctx, s: Low, v: Val) -> Low
  j = join_kinds(s, s.ret.got, v.kind)
  got = j.value
  var g = j.state
  g = g with ret: set_got(g.ret, got)
  r = g.ret
  if r.key != 0
    n = note(g, r.key, got)
    now = n.value
    g = n.state
    if now != r.kind
      return jmp(done(g, v), r.exit)
  m = returned(c, g, v, r)
  x = m.value
  o = own(c, m.state, x)
  from = o.value
  g = put_at(o.state, from, r.kind, r.at)
  return jmp(drop_down_to(g, r.keep, g.scopes.empty), r.exit)

// Inny rodzaj niż w typie wyniku: pełne sprawdzenie w runtime.
fn returned(c: Ctx, s: Low, v: Val, r: RetTo) -> MadeVal
  match r.check
    NoCheck => return coerce(c, s, v, r.kind)
    CheckType t =>
      widens = v.kind is KInt && r.kind is KFloat
      if r.kind is KDyn || v.kind is KNever || fits(s.kinds, v.kind, r.kind) || widens
        return coerce(c, s, v, r.kind)
      scopes = s.scopes
      m = conform(c, (s with scopes: scopes_of(r.seen)), v, t.shape, t.wh, r.kind)
      out = m.value
      return MadeVal(state: (m.state with scopes: scopes), value: out)

// lower.rs:1597
fn conform(c: Ctx, s: Low, v: Val, t: PlacedType, wh: Int, to: Kind) -> MadeVal
  d = to_dyn(c, s, v)
  x = d.value
  m = ty(c, d.state, t)
  shape = m.value
  o = own(c, m.state, x)
  place = o.value
  f = mem_at(o.state, place, KDyn)
  from = f.value
  var g = temp(f.state, KDyn)
  out = last_place(g)
  a = addr_of(g, out)
  g = addr(g, out)
  b = addr_of(g, from)
  g = try_call(c, addr(g, from), "conform_", [a, shape, b, Imm(value: wh)])
  w = owned(c, g, KDyn, AtMemory(at: out))
  y = w.value
  return coerce(c, w.state, y, to)

// lower.rs:1609
fn wh(s: Low, text: String) -> MadeInt
  d = desc_text(s, add_words(new_desc(), [0]), text)
  words = d.value
  return put_desc(d.state, words)

// lower.rs:1614
fn wh_field(s: Low, rec: String, field: String) -> MadeInt
  d = desc_texts(s, add_words(new_desc(), [1]), [rec, field])
  words = d.value
  return put_desc(d.state, words)

// lower.rs:1631
fn quick(c: Ctx, s: Low, t: PlacedType, k: Kind, a: At, ok: Int) -> Low
  parts = alts(t)
  var item = NotList as ListItem
  if is_list(k)
    item = list_of(c, t)
  var flat = names.Flat(base: "", conds: [])
  if len(parts) == 1
    flat = names.flatten(c.env, at(parts, 0).shape)
    plain = facts.prim(flat.base) is not facts.NoPrim || is_record(c, flat.base)
    if not plain && item is NotList && len(flat.conds) > 0
      return s
  no = next_label(s)
  v = new_val(k, a, 0)
  var g = labels(s, 1)
  m = mark(g)
  g = quick_shape(c, g, t, v, item, flat, no)
  return quick_end(quick_conds(c, g, v, flat, no), m, ok, no)

fn quick_shape(c: Ctx, s: Low, t: PlacedType, v: Val, item: ListItem, flat: names.Flat, no: Int) -> Low
  match item
    PlacedType x => return quick_items(c, s, x, item_kind(v.kind), v, no)
    AnyItem => return s
    NotList => _ = item
  if len(flat.conds) > 0
    return is_strict(c, s, name_type(flat.base), v, no)
  return is_strict(c, s, t, v, no)

fn quick_conds(c: Ctx, s: Low, v: Val, flat: names.Flat, no: Int) -> Low
  if not is_open(s) || len(flat.conds) == 0
    return s
  k = prim_kind(flat.base, v.kind)
  x = quick_value(s, v, k)
  from = x.value.at
  var g = borrow_var(open_scope(x.state), "α", 0, k, from)
  label = g.gen.soft_label
  held = g.gen.soft_held
  g = set_soft(g, no, held_count(g))
  for test in flat.conds
    next = next_label(g)
    g = start(cond(c, labels(g, 1), test, next, no), next)
  return forget_scope(set_soft(g, label, held))

fn quick_value(s: Low, v: Val, k: Kind) -> MadeVal
  if k == v.kind
    return MadeVal(state: s, value: v)
  if is_union(v.kind)
    p = opnd(v)
    return inside(reg(s, p), reg_of(s, p), k)
  return unwrapped(s, v.at, k)

fn quick_end(s: Low, m: GenMark, ok: Int, no: Int) -> Low
  // Warunek, który sam może zgłosić błąd: niech policzy go runtime.
  if risky(s, m)
    return undo(s, m)
  return start(jmp(s, ok), no)

fn prim_kind(name: String, other: Kind) -> Kind
  match name
    "Int" => return KInt
    "Float" => return KFloat
    "Bool" => return KBool
    "String" => return KText
    "Bytes" => return KBytes
    _ => return other

// lower.rs:1696
fn list_of(c: Ctx, t: PlacedType) -> ListItem
  parts = alts(t)
  if len(parts) != 1
    return NotList
  match at(parts, 0).shape
    UnionType => return NotList
    NamedType n =>
      if n.name == "List"
        args = type_args(at(parts, 0))
        if len(args) == 0
          return AnyItem
        return at(args, 0)
      return list_named(c, n.name)

fn list_named(c: Ctx, name: String) -> ListItem
  match names.find_type(c.env, name)
    NoKey => return NotList
    names.TypeEntry d =>
      match d.decl.body
        RecordBody => return NotList
        Rhs r =>
          if len(r.alts) == 1 && names.is_refine(c.env, at(r.alts, 0))
            return list_of(c, at(type_alts(name, r.alts), 0))
          return NotList

// Skacze do no, gdy któryś element listy na pewno nie pasuje albo trzeba o niego zapytać runtime.
// lower.rs:1711
fn quick_items(c: Ctx, s: Low, t: PlacedType, k: Kind, l: Val, no: Int) -> Low
  sure = trusted(c, s, t, k)
  if sure.value
    return sure.state
  e = each_begin(sure.state, l)
  loop = e.value
  next = next_label(e.state)
  x = load(labels(e.state, 1), loop.item, k)
  from = x.value.at
  var g = quick(c, x.state, t, k, from, next)
  g = start(jmp(g, no), next)
  return each_end(g, loop)

// lower.rs:1725
fn unwrapped(s: Low, a: At, k: Kind) -> MadeVal
  match a
    AtMemory m =>
      if k is KBool
        return load(s, past(m.at, 1), k)
      return load(s, past(m.at, 8), k)
    _ => return MadeVal(state: bug(s, "Dyn poza pamięcią"), value: never_val())
