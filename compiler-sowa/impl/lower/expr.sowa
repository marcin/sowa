// expr.rs:19 (Cmp::not)
fn not_cmp(x: Cmp) -> Cmp
  match x
    // Float w Sowie nigdy nie jest NaN, więc zaprzeczenie jest zwykłe.
    IntCmp i => return i with cc: opposite(i.cc)
    FloatCmp f => return f with cc: opposite(f.cc)
    KnownCmp k => return KnownCmp(value: not k.value)

fn opposite(cc: Compare) -> Compare
  match cc
    CcEq => return CcNe
    CcNe => return CcEq
    CcHs => return CcLo
    CcLo => return CcHs
    CcMi => return CcPl
    CcPl => return CcMi
    CcHi => return CcLs
    CcLs => return CcHi
    CcGe => return CcLt
    CcLt => return CcGe
    CcGt => return CcLe
    CcLe => return CcGt

// expr.rs:37
fn is_cmp(op: String) -> Bool
  return contains(["==", "!=", "<", "<=", ">", ">="], op)

// expr.rs:40
fn is_num(k: Kind) -> Bool
  return k is KInt || k is KFloat

// expr.rs:50
fn words(t: String) -> List<Operand>
  b = to_bytes(t)
  n = len(b)
  if n > 15
    return []
  return [wide(half_word(b, 4), half_word(b, 0)), wide(half_word(b, 12) + n * 16777216, half_word(b, 8))]

fn half_word(b: Bytes, from: Int) -> Int
  var out = 0
  var i = 3
  while i >= 0
    out = out * 256
    if from + i < len(b)
      out = out + at(b, from + i)
    i = i - 1
  return out

// expr.rs:63
fn text(s: Low, t: String) -> MadeVal
  var g = temp(s, KText)
  m = last_place(g)
  w = words(t)
  if len(w) == 2
    g = ins(g, Store(size: SizeX, value: at(w, 0), at: m))
    g = ins(g, Store(size: SizeX, value: at(w, 1), at: past(m, 8)))
  else
    o = text_offset(g, t)
    offset = o.value
    p = next_reg(o.state)
    g = int_ins(o.state, DataAt(d: p, offset: offset))
    g = ins(g, Store(size: SizeX, value: InReg(reg: p), at: m))
    g = ins(g, Store(size: SizeX, value: wide(285212672, len(to_bytes(t))), at: past(m, 8)))
  return MadeVal(state: g, value: (new_val(KText, AtMemory(at: m), 0) with konst: true))

// expr.rs:80
fn flt(s: Low, x: Float) -> MadeVal
  r = next_reg(s)
  return MadeVal(state: float_ins(s, LoadFloat(d: r, value: x)), value: new_val(KFloat, AtFloat(reg: r), 0))

// expr.rs:85
fn dyn_out(s: Low) -> MadeOut
  g = temp(s, KDyn)
  m = last_place(g)
  a = addr_of(g, m)
  return MadeOut(state: addr(g, m), at: m, address: a)

// expr.rs:91 (merge)
fn merge_of(s: Low, key: Int, end: Int) -> Merge
  return Merge(ways: ways_of(s, end), key: key, is_known: false, kind: KNever, at: AtNone)

fn merge_way(c: Ctx, s: Low, m: Merge, v: Val) -> MadeMerge
  r = merge_value(c, s, m, v)
  out = r.value
  ways = way_done(r.state, out.ways)
  return MadeMerge(state: way_end(r.state, ways), value: (out with ways: ways))

fn merge_value(c: Ctx, s: Low, m: Merge, v: Val) -> MadeMerge
  if not is_open(s)
    return MadeMerge(state: done(s, v), value: m)
  n = note(s, m.key, v.kind)
  k = n.value
  var g = n.state
  var out = m
  if not m.is_known
    if is_wide(k)
      g = temp(g, k)
      out = m with is_known: true, kind: k, at: AtMemory(at: last_place(g))
    else
      f = fresh(g, k)
      out = m with is_known: true, kind: k, at: f.value
      g = f.state
  if k != out.kind
    // Rodzaj się zmienił: funkcja i tak będzie tłumaczona jeszcze raz.
    return MadeMerge(state: done(g, v), value: out)
  w = coerce(c, g, v, k)
  x = w.value
  o = own(c, w.state, x)
  from = o.value
  return MadeMerge(state: put_at(o.state, from, k, out.at), value: out)

fn merge_end(c: Ctx, s: Low, m: Merge) -> MadeVal
  g = start(ways_end(s, m.ways), m.ways.end)
  if m.is_known
    return owned(c, g, m.kind, m.at)
  return MadeVal(state: g, value: never_val())

// expr.rs:127
fn sequence(c: Ctx, s: Low, items: List<Expr>, order: List<Int>) -> MadeVals
  var g = s
  var by_item = empty_map() as Map<Int, Int>
  var got = []
  var n = 0
  for i in order
    e = at(items, i)
    m = ex(c, g, e)
    v = m.value
    g = m.state
    n = n + 1
    if v.tok == 0 && not is_scalar(v.kind) && not v.konst && upset(g, e, items, order, n)
      p = pin(c, g, v)
      kept = p.value
      g = p.state
      got = got + [kept]
    else
      got = got + [v]
    by_item = put(by_item, i, n - 1)
  var out = []
  n = 0
  while n < len(items)
    out = out + [at(got, get(by_item, n) as Int or 0)]
    n = n + 1
  return MadeVals(state: g, value: out)

// Czy któreś z wyrażeń od miejsca from w order zabiera zmienną, którą czyta e.
// expr.rs:139
fn upset(s: Low, e: Expr, items: List<Expr>, order: List<Int>, from: Int) -> Bool
  var n = from
  var set = empty_map() as moves.Names
  var known = false
  while n < len(order)
    x = at(items, at(order, n))
    if not (x.kind is IntLit || x.kind is StrLit || x.kind is BoolLit)
      if not known
        set = moves.expr_names(e)
        known = true
      for name in sorted_names(set)
        if moves.taken_in(x, name, s.moved)
          return true
    n = n + 1
  return false

// expr.rs:146
fn in_order(c: Ctx, s: Low, items: List<Expr>) -> MadeVals
  return sequence(c, s, items, moves.args_order(items))

// expr.rs:150
fn pair(c: Ctx, s: Low, l: Expr, r: Expr) -> MadePair
  m = sequence(c, s, [l, r], [0, 1])
  a = at(m.value, 0)
  b = at(m.value, 1)
  return MadePair(state: m.state, left: a, right: b)

// expr.rs:159
fn dyn_call(c: Ctx, s: Low, name: String, vs: List<Val>) -> MadeVal
  var g = s
  // Element pustej listy: tego kodu nic nie uruchomi, a przy pierwszej próbie w fix jego rodzaju
  // jeszcze nie znamy.
  if len(vs.filter(v => v.kind is KNever)) > 0
    for v in vs
      g = done(g, v)
    return MadeVal(state: g, value: never_val())
  var all = []
  for v in vs
    m = to_dyn(c, g, v)
    x = m.value
    g = m.state
    all = all + [x]
  out = dyn_out(g)
  to = out.at
  var args = [out.address]
  g = out.state
  for v in all
    o = own(c, g, v)
    from = o.value
    p = mem_at(o.state, from, KDyn)
    here = p.value
    args = args + [addr_of(p.state, here)]
    g = addr(p.state, here)
  return owned(c, try_call(c, g, name, args), KDyn, AtMemory(at: to))

// expr.rs:180
fn seen(c: Ctx, s: Low, v: Val) -> MadeSeen
  d = to_dyn(c, s, v)
  x = d.value
  m = mem(d.state, x)
  from = m.value
  a = addr_of(m.state, from)
  return MadeSeen(state: addr(m.state, from), value: x, address: a)

// expr.rs:187
fn str_addr(s: Low, v: Val) -> MadeOperand
  m = mem(s, v)
  from = m.value
  a = addr_of(m.state, from)
  return MadeOperand(state: addr(m.state, from), value: a)

// expr.rs:194
fn ex(c: Ctx, s: Low, e: Expr) -> MadeVal
  match e.kind
    IntLit n => return MadeVal(state: s, value: num_val(n.value))
    DecLit t => return ex_money(c, s, t.text)
    FloatLit t =>
      match parse_float(t.text)
        Float x => return flt(s, x)
        _ => return MadeVal(state: s, value: unit_val())
    StrLit t => return text(s, t.text)
    BoolLit b => return MadeVal(state: s, value: known_bool(b.value))
    HtmlLit h => return html(c, s, h.parts)
    Ident n => return ex_name(c, s, e, n.name)
    ListLit l => return list_value(c, s, l.items)
    Call x => return call_expr(c, s, e, x.name, x.args)
    MethodCall m => return method(c, s, e, m.object, m.name, m.types, m.args)
    FieldOf f => return field(c, s, e, f.object, f.name)
    Binary b =>
      if b.op == "+"
        m = plus(c, s, e)
        vs = m.value
        return glue(c, m.state, vs, grows(e))
      if is_cmp(b.op)
        m = compare(c, s, b.op, b.left, b.right)
        x = m.value
        return cmp_val(m.state, x)
      if b.op == "&&" || b.op == "||"
        return ex_cond(c, s, e)
      m = pair_num(c, s, b.left, b.right)
      left = m.left
      right = m.right
      return arith(c, m.state, b.op, left, right)
    NotOp x =>
      if x.value.kind is Binary || x.value.kind is IsType || x.value.kind is NotOp
        return ex_cond(c, s, e)
      return ex_not(c, s, x.value)
    IsType => return ex_cond(c, s, e)
    Negate x =>
      m = ex(c, s, x.value)
      v = m.value
      return neg(c, m.state, v)
    AsType a => return convert(c, s, e, a.value, placed(a.shape, "e" + to_string(e.id)), a.alt)
    WithFields w => return with_fields(c, s, w.value, w.fields)
    Lambda l => return ex_lambda(c, s, e, l.param, l.body)
    TryOp x => return try_expr(c, s, x.value)

fn known_bool(on: Bool) -> Val
  if on
    return new_val(KBool, AtOperand(value: Imm(value: 1)), 0)
  return new_val(KBool, AtOperand(value: Imm(value: 0)), 0)

fn ex_money(c: Ctx, s: Low, t: String) -> MadeVal
  o = dyn_out(s)
  to = o.at
  a = o.address
  m = desc_text(o.state, new_desc(), t)
  d = m.value
  p = put_desc(m.state, d)
  offset = p.value
  g = call(c, p.state, "v_dec", [a, Imm(value: offset)])
  return MadeVal(state: g, value: (new_val(KDyn, AtMemory(at: to), 0) with konst: true))

fn ex_name(c: Ctx, s: Low, e: Expr, name: String) -> MadeVal
  i = find(s, name)
  if i >= 0
    if s.stay_expr != e.id && moves.moved(e, s.moved)
      return take_var(c, s, i)
    return MadeVal(state: s, value: read_var(s, i))
  if names.find_variant(c.env, name) is NoKey
    return MadeVal(state: s, value: unit_val())
  return single(c, s, name)

fn ex_not(c: Ctx, s: Low, x: Expr) -> MadeVal
  m = ex(c, s, x)
  v = m.value
  b = boolean(c, m.state, v)
  o = b.value
  g = b.state
  match o
    Imm n => return MadeVal(state: g, value: known_bool(n.value == 0))
    InReg r =>
      d = next_reg(g)
      return MadeVal(state: int_ins(g, IntOp(op: AluXor, d: d, left: r.reg, right: Imm(value: 1))), value: bool_val(d))
    WideImm => return MadeVal(state: bug(g, "Bool jako długa liczba"), value: never_val())

// Warunek, którego wynik jest potrzebny jako wartość.
fn ex_cond(c: Ctx, s: Low, e: Expr) -> MadeVal
  yes = next_label(s)
  no = yes + 1
  end = yes + 2
  d = next_reg(s)
  var g = cond(c, new_int(labels(s, 3)), e, yes, no)
  g = jmp(ins(start(g, yes), LoadInt(d: d, value: 1)), end)
  g = jmp(ins(start(g, no), LoadInt(d: d, value: 0)), end)
  return MadeVal(state: start(g, end), value: bool_val(d))

fn ex_lambda(c: Ctx, s: Low, e: Expr, param: String, body: LambdaBody) -> MadeVal
  g = mark_lambda(s, param, body)
  caps = captured(g, drop_key(moves.expr_names(e), param))
  o = closure_begin(c, g, param, note_key(e.id, 0), caps)
  outer = o.value
  h = closure_end(c, ex_lambda_body(c, o.state, body), outer)
  return closure_value(c, h, outer.id, caps)

fn ex_lambda_body(c: Ctx, s: Low, body: LambdaBody) -> Low
  match body
    ExprBody x =>
      m = ex(c, s, x.value)
      v = m.value
      return return_value(c, m.state, v)
    BlockBody b =>
      var g = s
      for id in moves.ref_lets(b.steps, g.moved)
        g = g with views: put(g.views, id, true)
      return stmts(c, g, b.steps)

// expr.rs:282
fn mark_lambda(s: Low, param: String, body: LambdaBody) -> Low
  outer = drop_key(s.scopes.names, param)
  return s with moved: moves.lambda_moves(body, outer, s.moved)

// expr.rs:290
fn single(c: Ctx, s: Low, name: String) -> MadeVal
  match names.find_variant(c.env, name)
    names.VariantEntry v =>
      if v.fields is NoFields
        return one_val(c, s, name)
    NoKey => _ = name
  o = dyn_out(s)
  to = o.at
  a = o.address
  t = text_desc(o.state, name)
  d = t.value
  return owned(c, call(c, t.state, "v_single", [a, Imm(value: d)]), KDyn, AtMemory(at: to))

// expr.rs:300
fn html(c: Ctx, s: Low, parts: List<HtmlPart>) -> MadeVal
  var items = []
  var order = []
  for p in parts
    match p
      HtmlValue v =>
        order = order + [len(items)]
        items = items + [v.value]
      HtmlText => _ = p
  m = sequence(c, s, items, order)
  vs = m.value
  var g = m.state
  var d = add_words(new_desc(), [len(parts), len(vs)])
  for p in parts
    match p
      HtmlValue => d = add_words(d, [1])
      HtmlText t =>
        r = desc_text(g, add_words(d, [0]), t.text)
        d = r.value
        g = r.state
  o = put_desc(g, d)
  offset = o.value
  return described(c, o.state, "v_html", offset, vs)

// expr.rs:315
fn described(c: Ctx, s: Low, name: String, d: Int, vs: List<Val>) -> MadeVal
  o = dyn_out(s)
  to = o.at
  out = o.address
  m = array(c, o.state, vs)
  p = m.value
  g = try_call(c, m.state, name, [out, Imm(value: d), p])
  return owned(c, g, KDyn, AtMemory(at: to))

// expr.rs:321 (list)
fn list_value(c: Ctx, s: Low, items: List<Expr>) -> MadeVal
  m = in_order(c, s, items)
  vs = m.value
  var g = m.state
  var k = KNever as Kind
  for v in vs
    j = join_kinds(g, k, v.kind)
    k = j.value
    g = j.state
  return new_list(c, g, k, vs)

// expr.rs:327
fn new_list(c: Ctx, s: Low, k: Kind, vs: List<Val>) -> MadeVal
  m = el(c, s, k)
  number = m.value
  var g = m.state
  var all = []
  for v in vs
    r = coerce(c, g, v, k)
    x = r.value
    w = sure(r.state, x)
    y = w.value
    g = w.state
    all = all + [y]
  g = call_r(c, g, "l_new", [Imm(value: number), Imm(value: len(all))])
  l = last_reg(g)
  if len(all) > 0
    g = items_at(g, l)
    p = last_reg(g)
    var off = 0
    for v in all
      o = own(c, g, v)
      from = o.value
      g = store(o.state, from, k, RegAt(reg: p, offset: off))
      off = off + step_of(k)
  return owned(c, g, list_kind(g.kinds, k), AtOperand(value: InReg(reg: l)))

// expr.rs:341 (items)
fn items_at(s: Low, l: Int) -> Low
  return int_ins(s, Load(size: SizeX, d: next_reg(s), at: RegAt(reg: l, offset: 24)))

// expr.rs:346 (len)
fn list_len(s: Low, l: Int) -> Low
  return int_ins(s, Load(size: SizeX, d: next_reg(s), at: RegAt(reg: l, offset: 32)))

// expr.rs:354
fn rec_field(c: Ctx, s: Low, k: Kind, name: String) -> MadeField
  if not is_rec(k)
    return MadeField(state: s, value: NoField)
  m = rec_layout(c, s, k)
  l = m.value
  for f in l.fields
    if f.name == name
      return MadeField(state: m.state, value: f)
  return MadeField(state: m.state, value: NoField)

// expr.rs:359
fn field(c: Ctx, s: Low, e: Expr, object: Expr, name: String) -> MadeVal
  i = field_var(s, object)
  if i < 0 || var_at(s, i).tok == 0 || not moves.takes(e, s.moved)
    return field_read(c, s, e, object, name, i)
  t = field_taken(c, s, i, name)
  out = t.value
  match out
    Val v => return MadeVal(state: t.state, value: v)
    NoVal => return field_read(c, t.state, e, object, name, i)

fn field_read(c: Ctx, s: Low, e: Expr, object: Expr, name: String, i: Int) -> MadeVal
  o = field_object(c, s, e, object, i)
  from = o.value
  if from.kind is KNever
    return MadeVal(state: o.state, value: from)
  f = rec_field(c, o.state, from.kind, name)
  match f.value
    LayoutField x => return field_known(c, f.state, from, x)
    NoField => _ = f
  h = shared(c, f.state, from, name)
  w = h.value
  if h.ok
    return MadeVal(state: h.state, value: w)
  q = seen(c, h.state, w)
  x = q.value
  a = q.address
  d = dyn_out(q.state)
  to = d.at
  n = text_desc(d.state, name)
  number = n.value
  g = try_call(c, n.state, "v_field", [d.address, a, Imm(value: number)])
  return owned(c, done(g, x), KDyn, AtMemory(at: to))

// Numer zmiennej, z której czytamy pole, a -1, gdy to inne wyrażenie albo cała zmienna i tak przechodzi dalej.
fn field_var(s: Low, object: Expr) -> Int
  match object.kind
    Ident x =>
      if moves.moved(object, s.moved)
        return -1
      return find(s, x.name)
    _ => return -1

fn field_object(c: Ctx, s: Low, e: Expr, object: Expr, i: Int) -> MadeVal
  if i < 0
    return ex(c, s, object)
  if moves.moved(e, s.moved)
    return take_var(c, s, i)
  return MadeVal(state: s, value: read_var(s, i))

// Pole wyjęte ze zmiennej, która zostaje bez niego. NoVal: wystarczy zwykły odczyt.
fn field_taken(c: Ctx, s: Low, i: Int, name: String) -> MadeMaybeVal
  v = read_var(s, i)
  f = rec_field(c, s, v.kind, name)
  match f.value
    LayoutField x =>
      if is_scalar(x.kind)
        return MadeMaybeVal(state: f.state, value: NoVal)
      o = opnd(v)
      r = reg_of(f.state, o)
      t = take_out(c, reg(f.state, o), r, x.kind, x.offset)
      out = t.value
      return MadeMaybeVal(state: t.state, value: out)
    NoField => _ = f
  if v.kind is not KDyn
    return MadeMaybeVal(state: f.state, value: NoVal)
  d = dyn_out(f.state)
  to = d.at
  a = str_addr(d.state, v)
  from = a.value
  n = text_desc(a.state, name)
  number = n.value
  g = try_call(c, n.state, "v_take", [d.address, from, Imm(value: number)])
  w = owned(c, g, KDyn, AtMemory(at: to))
  taken = w.value
  return MadeMaybeVal(state: w.state, value: taken)

fn field_known(c: Ctx, s: Low, from: Val, f: LayoutField) -> MadeVal
  o = opnd(from)
  r = reg_of(s, o)
  g = reg(s, o)
  if from.tok == 0
    return load(g, RegAt(reg: r, offset: f.offset), f.kind)
  if is_scalar(f.kind)
    x = load(g, RegAt(reg: r, offset: f.offset), f.kind)
    v = x.value
    return MadeVal(state: done(x.state, from), value: v)
  t = take_out(c, g, r, f.kind, f.offset)
  out = t.value
  return MadeVal(state: done(t.state, from), value: out)

// Pole, które ma każdy człon unii. ok = false: nie ma go któryś człon i nic się nie stało.
// expr.rs:414
fn shared(c: Ctx, s: Low, v: Val, name: String) -> MadeShared
  if not is_union(v.kind)
    return MadeShared(state: s, value: v, ok: false)
  arms = arms_of(s.kinds, v.kind)
  var g = s
  var got = []
  for a in arms
    m = rec_field(c, g, a, name)
    f = m.value
    g = m.state
    match f
      LayoutField x => got = got + [x]
      NoField => _ = a
  if len(got) != len(arms)
    return MadeShared(state: g, value: v, ok: false)
  o = opnd(v)
  p = reg_of(g, o)
  u = union_kind(reg(g, o), got.map(f => f.kind))
  k = u.value
  g = u.state
  var to = AtNone as At
  if is_wide(k)
    g = temp(g, k)
    to = AtMemory(at: last_place(g))
  else
    f = fresh(g, k)
    to = f.value
    g = f.state
  g = arm_of(g, p)
  r = last_reg(g)
  first = next_label(g)
  end = first + len(arms)
  g = jmp(labels(g, len(arms) + 1), first)
  var w = ways_of(g, end)
  var i = 0
  for a in arms
    g = start(way_begin(g, w), first + i)
    if i + 1 < len(arms)
      n = arm_rep(c, g, a)
      number = n.value
      here = next_label(n.state)
      g = br(labels(n.state, 1), CcEq, r, Imm(value: number), here, first + i + 1)
      g = start(g, here)
    f = at(got, i)
    x = load(g, RegAt(reg: p, offset: f.offset), f.kind)
    raw = x.value
    m = coerce(c, x.state, raw, k)
    y = m.value
    z = own(c, m.state, y)
    from = z.value
    g = put_at(z.state, from, k, to)
    w = way_done(g, w)
    g = way_end(g, w)
    i = i + 1
  g = done(start(ways_end(g, w), end), v)
  m = owned(c, g, k, to)
  out = m.value
  return MadeShared(state: m.state, value: out, ok: true)

// Wyjmuje pole z rekordu. Gdy rekord ma jeszcze innego właściciela, pole zostaje, a wynik to kopia.
// expr.rs:446
fn take_out(c: Ctx, s: Low, r: Int, k: Kind, offset: Int) -> MadeVal
  m = RegAt(reg: r, offset: offset)
  x = load(s, m, k)
  var a = x.value.at
  var g = x.state
  match a
    AtMemory from =>
      if is_wide(k)
        g = temp(g, k)
        to = last_place(g)
        g = copy(g, to, from.at, size_of(k))
        a = AtMemory(at: to)
    _ => _ = m
  one = next_label(g)
  many = one + 1
  end = one + 2
  g = start(if_only(labels(g, 3), r, one, many), one)
  g = start(jmp(zero(g, AtMemory(at: m), k), end), many)
  g = start(jmp(inc(c, g, a, k), end), end)
  return owned(c, g, k, a)

// expr.rs:469
fn if_only(s: Low, r: Int, yes: Int, no: Int) -> Low
  n = next_reg(s)
  return br(int_ins(s, Load(size: SizeX, d: n, at: RegAt(reg: r, offset: 0))), CcEq, n, Imm(value: 1), yes, no)

// expr.rs:475 (with)
fn with_fields(c: Ctx, s: Low, x: Expr, changes: List<WithField>) -> MadeVal
  m = in_order(c, s, [x] + changes.map(f => f.value))
  all = m.value
  from = at(all, 0)
  var g = m.state
  var known = []
  for f in changes
    k = rec_field(c, g, from.kind, f.name)
    got = k.value
    g = k.state
    match got
      LayoutField y => known = known + [y]
      NoField => _ = f
  match from.kind
    KRec r =>
      if len(known) == len(changes)
        return with_fields_rec(c, g, r.name, from, all, known)
    _ => _ = x
  d = desc_texts(g, add_words(new_desc(), [len(changes)]), changes.map(f => f.name))
  words = d.value
  n = put_desc(d.state, words)
  number = n.value
  t = to_dyn(c, n.state, from)
  o = t.value
  w = dyn_out(t.state)
  to = w.at
  out = w.address
  g = w.state
  var vs = []
  var i = 1
  while i < len(all)
    v = to_dyn(c, g, at(all, i))
    vs = vs + [v.value]
    g = v.state
    i = i + 1
  h = own(c, g, o)
  place = h.value
  q = mem_at(h.state, place, KDyn)
  here = q.value
  a = addr_of(q.state, here)
  p = array(c, addr(q.state, here), vs)
  table = p.value
  g = try_call(c, p.state, "v_with", [out, a, Imm(value: number), table])
  return owned(c, g, KDyn, AtMemory(at: to))

// all: rekord, a po nim nowe wartości pól known.
fn with_fields_rec(c: Ctx, s: Low, name: String, from: Val, all: List<Val>, known: List<LayoutField>) -> MadeVal
  var g = s
  var vs = []
  for f in known
    w = wh_field(g, name, f.name)
    wh_at = w.value
    v = checked(c, w.state, at(all, len(vs) + 1), field_type(c, name, f.name), wh_at, f.kind)
    vs = vs + [v.value]
    g = v.state
  n = rep(c, g, from.kind)
  number = n.value
  o = own(c, n.state, from)
  place = opnd(from with at: o.value)
  g = o.state
  r = reg_of(g, place)
  g = reg(g, place)
  to = next_reg(g)
  g = with_fields_block(c, g, r, number)
  var i = 0
  for f in known
    m = RegAt(reg: to, offset: f.offset)
    if not is_scalar(f.kind)
      e = rep(c, g, f.kind)
      other = e.value
      g = ins(e.state, ReleaseMemory(at: m, rep: other))
    h = own(c, g, at(vs, i))
    here = h.value
    g = store(h.state, here, f.kind, m)
    i = i + 1
  return owned(c, g, from.kind, AtOperand(value: InReg(reg: to)))

// Rekord tylko do naszego użytku: ten sam blok, gdy nie ma innego właściciela, a inaczej kopia.
fn with_fields_block(c: Ctx, s: Low, from: Int, number: Int) -> Low
  r = next_reg(s)
  one = next_label(s)
  many = one + 1
  var g = labels(int_ins(s, Move(d: r, from: from)), 2)
  g = start(if_only(g, r, one, many), many)
  g = call_r(c, g, "rec_copy", [InReg(reg: r), Imm(value: number)])
  g = ins(g, Move(d: r, from: last_reg(g)))
  return start(jmp(g, one), one)

fn field_type(c: Ctx, name: String, field_name: String) -> PlacedType
  match fields(c, name)
    Fields f =>
      var i = 0
      for x in f.list
        if x.name == field_name
          return placed(x.shape, "f" + name + "." + to_string(i))
        i = i + 1
    NoFields => _ = name
  return placed(UnionType(alts: []), "")

// expr.rs:530
fn checked(c: Ctx, s: Low, v: Val, t: PlacedType, wh: Int, to: Kind) -> MadeVal
  k = trusted(c, s, t, v.kind)
  g = k.state
  if k.value
    m = coerce(c, g, v, to)
    x = m.value
    n = sure(m.state, x)
    y = n.value
    return own_val(c, n.state, y)
  if fits(g.kinds, v.kind, to) || v.kind is KInt && to is KFloat
    return checked_here(c, g, v, t, wh, to)
  m = conform(c, g, v, t, wh, to)
  x = m.value
  return own_val(c, m.state, x)

fn checked_here(c: Ctx, s: Low, v: Val, t: PlacedType, wh: Int, to: Kind) -> MadeVal
  m = coerce(c, s, v, to)
  x = m.value
  o = own(c, m.state, x)
  from = o.value
  var g = o.state
  var place = from
  if not is_wide(to) || from is AtNone
    f = fresh(g, to)
    place = f.value
    g = f.state
  g = check_at(c, put_at(g, from, to, place), t, to, place, wh)
  return owned(c, g, to, place)

// expr.rs:550
fn convert(c: Ctx, s: Low, e: Expr, x: Expr, t: PlacedType, alt: MaybeAlt) -> MadeVal
  m = ex(c, s, x)
  first = m.value
  k = kind_of(c, m.state, t.shape)
  to = k.value
  if first.kind is KNever
    return MadeVal(state: k.state, value: first)
  if first.kind != to
    return convert_with(c, k.state, e, first, t, to, alt)
  same = trusted(c, k.state, t, to)
  if same.value
    return MadeVal(state: same.state, value: first)
  return convert_with(c, same.state, e, first, t, to, alt)

// Najczęściej wartość jest już właściwego rodzaju: sprawdzamy ją na miejscu. Dopiero gdy nie
// pasuje, pytamy runtime, bo `as` umie też zamieniać (np. tekst JSON na rekord).
fn convert_with(c: Ctx, s: Low, e: Expr, first: Val, t: PlacedType, to: Kind, alt: MaybeAlt) -> MadeVal
  p = pin(c, s, first)
  var v = p.value
  var g = p.state
  if v.kind is KDyn
    m = mem(g, v)
    v = v with at: AtMemory(at: m.value)
    g = m.state
  fast = next_label(g)
  yes = fast + 1
  no = fast + 2
  g = quick(c, labels(g, 3), t, v.kind, v.at, fast)
  // Obie drogi zaczynają z tą wartością i żadna jej nie zostawia.
  held = g.gen.kept
  // Liczba, tekst i Bool nie powstają przez `as` z niczego innego.
  only = alt is not NoAlt && convert_only(t.shape, to)
  o = dyn_out(g)
  out = o.at
  if only
    g = jmp(done(o.state, v), no)
  else
    g = convert_ask(c, o.state, v, t, alt is not NoAlt, o.address, yes, no)
  after = g.gen.kept
  end = next_label(g)
  g = labels(g, 1)
  var w = merge_of(g, note_key(e.id, 3), end)
  g = start(restore(way_begin(g, w.ways), held), fast)
  a = convert_fast(c, g, v, to)
  here = a.value
  r = merge_way(c, a.state, w, here)
  w = r.value
  g = r.state
  if not only
    g = start(restore(way_begin(g, w.ways), after), yes)
    asked = owned(c, g, KDyn, AtMemory(at: out))
    got = asked.value
    b = coerce(c, asked.state, got, to)
    there = b.value
    q = merge_way(c, b.state, w, there)
    w = q.value
    g = q.state
  if alt is not NoAlt
    g = start(restore(way_begin(g, w.ways), after), no)
    d = convert_alt(c, g, alt, names.flatten(c.env, t.shape).base == "Float")
    other = d.value
    z = merge_way(c, d.state, w, other)
    w = z.value
    g = z.state
  return merge_end(c, g, w)

fn convert_only(t: TypeExpr, to: Kind) -> Bool
  match t
    NamedType n => return n.cond is NoCond && facts.prim(n.name) is not facts.NoPrim && (to is KInt || to is KBool || to is KText)
    UnionType => return false

fn convert_ask(c: Ctx, s: Low, v: Val, t: PlacedType, has_alt: Bool, out: Operand, yes: Int, no: Int) -> Low
  d = to_dyn(c, s, v)
  x = d.value
  m = ty(c, d.state, t)
  shape = m.value
  o = own(c, m.state, x)
  place = o.value
  p = mem_at(o.state, place, KDyn)
  from = p.value
  a = addr_of(p.state, from)
  var g = addr(p.state, from)
  if has_alt
    g = try_call(c, g, "v_as", [out, shape, a])
    return br(g, CcNe, last_reg(g), Imm(value: 0), yes, no)
  n = text_desc(g, names.type_text(t.shape))
  source = n.value
  return jmp(try_call(c, n.state, "v_strict", [out, shape, a, Imm(value: source)]), yes)

fn convert_fast(c: Ctx, s: Low, v: Val, to: Kind) -> MadeVal
  if v.kind is not KDyn || not (to is KInt || to is KFloat || to is KBool || to is KText || to is KBytes)
    n = narrow(c, s, v, to)
    x = n.value
    return coerce(c, n.state, x, to)
  u = unwrapped(s, v.at, to)
  y = u.value
  if v.tok == 0
    return MadeVal(state: u.state, value: y with konst: v.konst)
  return owned(c, let_go(u.state, v.tok), to, y.at)

// Droga po `or`. Dla Float runtime zamienia Int na Float.
fn convert_alt(c: Ctx, s: Low, alt: MaybeAlt, float: Bool) -> MadeVal
  match alt
    ValueAlt a =>
      m = ex(c, s, a.value)
      v = m.value
      if not float
        return MadeVal(state: m.state, value: v)
      if is_num(v.kind)
        return coerce(c, m.state, v, KFloat)
      return convert_widen(c, m.state, v)
    ReturnAlt a =>
      way = aside_of(s)
      m = convert_result(c, s, a.value)
      v = m.value
      return MadeVal(state: aside_end(return_value(c, m.state, v), way), value: never_val())
    BlockAlt b =>
      way = aside_of(s)
      var g = close_scope(stmts(c, open_scope(s), b.steps))
      if is_open(g)
        g = call_r(c, g, "v_orblock", [])
        g = fail(g, last_reg(g))
      return MadeVal(state: aside_end(g, way), value: never_val())
    NoAlt => return MadeVal(state: s, value: never_val())

fn convert_result(c: Ctx, s: Low, value: MaybeExpr) -> MadeVal
  match value
    NoExpr => return MadeVal(state: s, value: unit_val())
    Expr e => return ex(c, s, e)

fn convert_widen(c: Ctx, s: Low, v: Val) -> MadeVal
  d = to_dyn(c, s, v)
  x = d.value
  o = own(c, d.state, x)
  place = o.value
  m = mem_at(o.state, place, KDyn)
  from = m.value
  a = addr_of(m.state, from)
  g = call(c, addr(m.state, from), "v_widen", [a])
  return owned(c, g, KDyn, AtMemory(at: from))

// expr.rs:659
fn try_expr(c: Ctx, s: Low, x: Expr) -> MadeVal
  rest = names.try_rest(c.env, x)
  m = ex(c, s, x)
  v = m.value
  g = m.state
  if len(rest) == 0 || not (v.kind is KDyn || is_rec(v.kind) || is_one(v.kind) || is_union(v.kind))
    return MadeVal(state: g, value: v)
  t = leaked(x.id, rest)
  if is_union(v.kind) && not has_arm(g.kinds, v.kind, KDyn)
    l = leaf(c, t.shape)
    if not l.more
      return try_uni(c, g, t, l, v)
  return try_expr_dyn(c, g, t, v)

fn try_expr_dyn(c: Ctx, s: Low, t: PlacedType, v: Val) -> MadeVal
  d = to_dyn(c, s, v)
  x = d.value
  m = mem(d.state, x)
  w = x with at: AtMemory(at: m.value)
  go = next_label(m.state)
  bad = go + 1
  var g = fits_type(c, labels(m.state, 2), t, w, go, false)
  g = start(jmp(g, bad), bad)
  if is_open(g)
    a = aside_of(g)
    g = aside_end(return_value(c, g, w), a)
  return MadeVal(state: start(g, go), value: w)

// expr.rs:688
fn try_uni(c: Ctx, s: Low, t: PlacedType, l: Leaf, v: Val) -> MadeVal
  arms = arms_of(s.kinds, v.kind)
  bad = arms.filter(a => is_error(l, a))
  good = arms.filter(a => not is_error(l, a))
  go = next_label(s)
  var g = fits_type(c, labels(s, 1), t, v, go, false)
  if is_open(g)
    a = aside_of(g)
    n = narrow_to(c, g, v, bad)
    w = n.value
    g = aside_end(return_value(c, n.state, w), a)
  return narrow_to(c, start(g, go), v, good)

fn is_error(l: Leaf, k: Kind) -> Bool
  return (is_rec(k) || is_one(k)) && contains(l.labels, label_of(k))

fn narrow_to(c: Ctx, s: Low, v: Val, arms: List<Kind>) -> MadeVal
  if len(arms) == 0
    return MadeVal(state: s, value: v)
  u = union_kind(s, arms)
  k = u.value
  return narrow(c, u.state, v, k)

// expr.rs:706
fn leaf(c: Ctx, t: TypeExpr) -> Leaf
  return leaf_in(c, t, Leaf(labels: [], prims: [], more: false), 0)

// expr.rs:711
fn leaf_in(c: Ctx, t: TypeExpr, l: Leaf, depth: Int) -> Leaf
  var out = l
  for a in names.alts(t)
    match a
      NamedType n =>
        if n.cond is not NoCond || depth > 20
          out = out with more: true
        else
          out = leaf_name(c, n.name, out, depth)
      UnionType => _ = a
  return out

fn leaf_name(c: Ctx, name: String, l: Leaf, depth: Int) -> Leaf
  match facts.prim(name)
    facts.NoPrim => _ = name
    p => return l with prims: l.prims + [p]
  match names.builtin_union(name)
    NoKey => _ = name
    arms => return l with labels: l.labels + arms
  if names.builtin_record(name) is not NoKey
    return l with labels: l.labels + [name]
  match names.find_type(c.env, name)
    names.TypeEntry d =>
      match d.decl.body
        RecordBody => return l with labels: l.labels + [name]
        Rhs r => return leaf_alts(c, r.alts, l, depth)
    NoKey => _ = name
  if has_key(c.env.variants, name) && not names.is_type(c.env, name)
    return l with labels: l.labels + [name]
  return l with more: true

fn leaf_alts(c: Ctx, shapes: List<TypeExpr>, l: Leaf, depth: Int) -> Leaf
  var out = l
  for t in shapes
    match t
      NamedType n =>
        if names.is_type(c.env, n.name)
          out = leaf_in(c, t, out, depth + 1)
        else
          out = out with labels: out.labels + [n.name]
      UnionType => out = leaf_in(c, t, out, depth + 1)
  return out

// expr.rs:742
fn is_strict(c: Ctx, s: Low, t: PlacedType, v: Val, no: Int) -> Low
  return fits_type(c, s, t, v, no, true)

// expr.rs:746
fn inside(s: Low, p: Int, k: Kind) -> MadeVal
  if is_rec(k) || is_one(k)
    return MadeVal(state: s, value: new_val(k, AtOperand(value: InReg(reg: p)), 0))
  return load(s, RegAt(reg: p, offset: 16), k)

// expr.rs:753
fn retag(c: Ctx, s: Low, v: Val, k: Kind) -> MadeVal
  if v.tok == 0
    return MadeVal(state: s, value: v with kind: k)
  return owned(c, let_go(s, v.tok), k, v.at)

// expr.rs:764
fn narrow(c: Ctx, s: Low, v: Val, k: Kind) -> MadeVal
  if not is_union(v.kind) || k is KDyn || k is KNever
    return MadeVal(state: s, value: v)
  if is_union(k)
    if len(arms_of(s.kinds, k).filter(a => not has_arm(s.kinds, v.kind, a))) > 0
      return MadeVal(state: s, value: v)
    return retag(c, s, v, k)
  if not has_arm(s.kinds, v.kind, k)
    return MadeVal(state: s, value: v)
  if is_rec(k) || is_one(k)
    return retag(c, s, v, k)
  return coerce(c, s, v, k)

// expr.rs:776
fn fits_type(c: Ctx, s: Low, t: PlacedType, v: Val, no: Int, strict: Bool) -> Low
  l = leaf(c, t.shape)
  if fits_type_sure(l, strict, v.kind)
    return s
  if is_union(v.kind)
    return fits_type_arms(c, s, t, l, v, no, strict)
  if v.kind is not KDyn && (strict || not l.more)
    return jmp(s, no)
  return fits_type_dyn(c, s, t, l, v, no, strict)

// Czy każda wartość tego rodzaju pasuje.
fn fits_type_sure(l: Leaf, strict: Bool, k: Kind) -> Bool
  match k
    KNever => return true
    KInt => return fits_type_ints(l, strict)
    KFloat => return contains(l.prims, facts.FloatPrim)
    KBool => return contains(l.prims, facts.BoolPrim)
    KText => return contains(l.prims, facts.StringPrim)
    KBytes => return contains(l.prims, facts.BytesPrim)
    KRec r => return contains(l.labels, r.name)
    KOne o => return contains(l.labels, o.name)
    _ => return false

fn fits_type_ints(l: Leaf, strict: Bool) -> Bool
  whole = contains(l.prims, facts.IntPrim)
  others = contains(l.prims, facts.MoneyPrim) || contains(l.prims, facts.FloatPrim)
  if strict
    return whole && not others
  return whole || others

// Numer w bloku mówi, który to człon. O członie, którego typ nie rozstrzyga, decyduje jego wartość.
fn fits_type_arms(c: Ctx, s: Low, t: PlacedType, l: Leaf, v: Val, no: Int, strict: Bool) -> Low
  arms = arms_of(s.kinds, v.kind)
  more = l.more && not strict
  good = arms.filter(a => fits_type_sure(l, strict, a))
  rest = arms.filter(a => not fits_type_sure(l, strict, a))
  open = rest.filter(a => more || a is KDyn)
  if len(good) == 0 && len(open) == 0
    return jmp(s, no)
  if len(rest) == 0
    return s
  o = opnd(v)
  p = reg_of(s, o)
  var g = arm_of(reg(s, o), p)
  r = last_reg(g)
  yes = next_label(g)
  g = labels(g, 1)
  // Prościej zapytać o te człony, których jest mniej.
  if len(open) == 0 && len(rest) < len(good)
    return fits_type_jumps(c, g, rest, r, no)
  g = fits_type_jumps(c, g, good, r, yes)
  for a in open
    n = arm_rep(c, g, a)
    number = n.value
    look = next_label(n.state)
    g = start(br(labels(n.state, 2), CcEq, r, Imm(value: number), look, look + 1), look)
    x = inside(g, p, a)
    w = x.value
    g = jmp(fits_type(c, x.state, t, w, no, strict), yes)
    g = start(g, look + 1)
  return start(jmp(g, no), yes)

fn fits_type_jumps(c: Ctx, s: Low, arms: List<Kind>, r: Int, to: Int) -> Low
  var g = s
  for a in arms
    n = arm_rep(c, g, a)
    number = n.value
    next = next_label(n.state)
    g = start(br(labels(n.state, 1), CcEq, r, Imm(value: number), to, next), next)
  return g

fn fits_type_dyn(c: Ctx, s: Low, t: PlacedType, l: Leaf, v: Val, no: Int, strict: Bool) -> Low
  d = to_dyn(c, s, (v with tok: 0))
  x = d.value
  m = mem(d.state, x)
  from = m.value
  // Kopia rekordu na czas pytania runtime ma własnego właściciela, więc obie drogi ją zwalniają.
  yes = next_label(m.state)
  end = yes + 1
  var g = labels(m.state, 2)
  if x.tok == 0
    g = fits_type_tags(c, g, l, strict, from, yes)
  if strict || not l.more || not is_open(g)
    return start(jmp(done(g, x), no), yes)
  y = ty(c, g, t)
  shape = y.value
  a = addr_of(y.state, from)
  g = call_b(c, addr(y.state, from), "v_is", [shape, a])
  r = last_reg(g)
  if x.tok != 0
    return start(br(done(g, x), CcNe, r, Imm(value: 0), end, no), end)
  return start(br(g, CcNe, r, Imm(value: 0), yes, no), yes)

// Skacze do yes, gdy o typie rozstrzyga numer wariantu albo nazwa.
fn fits_type_tags(c: Ctx, s: Low, l: Leaf, strict: Bool, m: Memory, yes: Int) -> Low
  var tags = []
  if fits_type_ints(l, strict)
    tags = [1]
  for p in l.prims
    if p is not facts.IntPrim
      tags = tags + [fits_type_tag(p)]
  tag = next_reg(s)
  var g = int_ins(s, Load(size: SizeB, d: tag, at: m))
  for n in tags
    next = next_label(g)
    g = start(br(labels(g, 1), CcEq, tag, Imm(value: n), yes, next), next)
  if len(l.labels) == 0
    return g
  check = next_label(g)
  over = check + 1
  d = next_reg(g)
  g = int_ins(labels(g, 2), IntOp(op: AluSub, d: d, left: tag, right: Imm(value: 12)))
  g = start(br(g, CcLo, d, Imm(value: 2), check, over), check)
  a = addr_of(g, m)
  g = addr(g, m)
  for name in l.labels
    w = text_desc(g, name)
    text_at = w.value
    after = next_label(w.state)
    g = call_b(c, labels(w.state, 1), "v_named", [a, Imm(value: text_at)])
    g = start(br(g, CcNe, last_reg(g), Imm(value: 0), yes, after), after)
  return start(jmp(g, over), over)

fn fits_type_tag(p: facts.Prim) -> Int
  match p
    facts.IntPrim => return 1
    facts.MoneyPrim => return 2
    facts.FloatPrim => return 3
    facts.StringPrim => return 7
    facts.BoolPrim => return 4
    facts.HtmlPrim => return 8
    facts.DatePrim => return 5
    facts.DateTimePrim => return 6
    facts.BytesPrim => return 11

// expr.rs:902
fn cond(c: Ctx, s: Low, e: Expr, yes: Int, no: Int) -> Low
  match e.kind
    BoolLit b =>
      if b.value
        return jmp(s, yes)
      return jmp(s, no)
    NotOp x => return cond(c, s, x.value, no, yes)
    Binary b =>
      if b.op == "&&" || b.op == "||"
        return cond_both(c, s, b.op == "&&", b.left, b.right, yes, no)
      if is_cmp(b.op)
        m = compare(c, s, b.op, b.left, b.right)
        x = m.value
        return jump(m.state, x, yes, no)
      return cond_value(c, s, e, yes, no)
    IsType x =>
      t = placed(x.shape, "e" + to_string(e.id))
      if x.negated
        return cond_is(c, s, x.value, t, no, yes)
      return cond_is(c, s, x.value, t, yes, no)
    _ => return cond_value(c, s, e, yes, no)

// Po prawej stronie zmienna jest pusta tylko wtedy, gdy była pusta już przed nią.
fn cond_both(c: Ctx, s: Low, all: Bool, l: Expr, r: Expr, yes: Int, no: Int) -> Low
  mid = next_label(s)
  var g = labels(s, 1)
  if all
    g = cond(c, g, l, mid, no)
  else
    g = cond(c, g, l, yes, mid)
  g = start(g, mid)
  before = empties(g)
  g = cond(c, g, r, yes, no)
  both = both_empty(before, empties(g))
  return set_empties(g, both)

fn cond_is(c: Ctx, s: Low, x: Expr, t: PlacedType, yes: Int, no: Int) -> Low
  m = ex(c, s, x)
  v = m.value
  if v.tok == 0
    return jmp(fits_type(c, m.state, t, v, no, false), yes)
  other = next_label(m.state)
  var g = fits_type(c, labels(m.state, 1), t, v, other, false)
  held = g.gen.kept
  g = start(restore(jmp(done(g, v), yes), held), other)
  return jmp(done(g, v), no)

fn cond_value(c: Ctx, s: Low, e: Expr, yes: Int, no: Int) -> Low
  m = ex(c, s, e)
  v = m.value
  b = boolean(c, m.state, v)
  o = b.value
  match o
    InReg r => return br(b.state, CcNe, r.reg, Imm(value: 0), yes, no)
    Imm n =>
      if n.value != 0
        return jmp(b.state, yes)
      return jmp(b.state, no)
    WideImm => return bug(b.state, "Bool jako długa liczba")

// expr.rs:947
fn jump(s: Low, x: Cmp, yes: Int, no: Int) -> Low
  match x
    IntCmp i => return br(s, i.cc, i.left, i.right, yes, no)
    FloatCmp f => return fbr(s, f.cc, f.left, f.right, yes, no)
    KnownCmp k =>
      if k.value
        return jmp(s, yes)
      return jmp(s, no)

// expr.rs:954
fn cmp_val(s: Low, x: Cmp) -> MadeVal
  // Rejestr powstaje także wtedy, gdy wynik jest znany: tak liczy je Rust.
  d = next_reg(s)
  match x
    IntCmp i => return MadeVal(state: int_ins(s, SetIf(cc: i.cc, d: d, left: i.left, right: i.right)), value: bool_val(d))
    FloatCmp f => return MadeVal(state: int_ins(s, FloatSetIf(cc: f.cc, d: d, left: f.left, right: f.right)), value: bool_val(d))
    KnownCmp k =>
      var n = 0
      if k.value
        n = 1
      return MadeVal(state: new_int(s), value: new_val(KBool, AtOperand(value: Imm(value: n)), 0))

// expr.rs:963
fn compare(c: Ctx, s: Low, op: String, l: Expr, r: Expr) -> MadeCmp
  if op == "==" || op == "!="
    return compare_equal(c, s, op == "!=", l, r)
  cc = op_cc(op)
  // O kolejności wobec tekstu z jednego znaku ASCII rozstrzyga pierwszy bajt.
  right = one_ascii(r)
  if right > 0
    m = ex(c, s, l)
    v = m.value
    if v.kind is KText
      return by_first(m.state, cc, v, right)
    t = text(m.state, literal(r))
    k = t.value
    return by_order(c, t.state, cc, v, k)
  left = one_ascii(l)
  if left > 0
    m = ex(c, s, r)
    v = m.value
    if v.kind is KText
      return by_first(m.state, flip(cc), v, left)
    t = text(m.state, literal(l))
    k = t.value
    return by_order(c, t.state, cc, k, v)
  m = pair_num(c, s, l, r)
  a = m.left
  b = m.right
  if is_num(a.kind) && is_num(b.kind)
    return compare_nums(c, m.state, op, a, b)
  return by_order(c, m.state, cc, a, b)

fn literal(e: Expr) -> String
  match e.kind
    StrLit t => return t.text
    _ => return ""

// Jedyny znak stałego tekstu, od 1 do 127, albo 0.
fn one_ascii(e: Expr) -> Int
  match e.kind
    StrLit t =>
      b = to_bytes(t.text)
      if len(b) == 1 && at(b, 0) < 128
        return at(b, 0)
      return 0
    _ => return 0

fn compare_equal(c: Ctx, s: Low, differs: Bool, l: Expr, r: Expr) -> MadeCmp
  m = compare_same(c, s, l, r)
  if not differs
    return m
  x = not_cmp(m.value)
  return MadeCmp(state: m.state, value: x)

fn compare_same(c: Ctx, s: Low, l: Expr, r: Expr) -> MadeCmp
  // Porównanie z krótkim stałym tekstem nie potrzebuje jego kopii w pamięci.
  if r.kind is StrLit && len(words(literal(r))) == 2
    m = ex(c, s, l)
    v = m.value
    return is_word(c, m.state, v, literal(r), words(literal(r)))
  if l.kind is StrLit && len(words(literal(l))) == 2
    m = ex(c, s, r)
    v = m.value
    return is_word(c, m.state, v, literal(l), words(literal(l)))
  m = pair_num(c, s, l, r)
  a = m.left
  b = m.right
  if is_num(a.kind) && is_num(b.kind)
    return compare_nums(c, m.state, "==", a, b)
  return equal(c, m.state, a, b)

fn compare_nums(c: Ctx, s: Low, op: String, a: Val, b: Val) -> MadeCmp
  cc = op_cc(op)
  if a.kind is KInt && b.kind is KInt
    match opnd(a), opnd(b)
      Imm x, Imm y => return MadeCmp(state: s, value: KnownCmp(value: compare_known(op, x.value, y.value)))
      Imm, InReg y => return MadeCmp(state: s, value: IntCmp(cc: flip(cc), left: y.reg, right: opnd(a)))
      InReg x, _ => return MadeCmp(state: s, value: IntCmp(cc: cc, left: x.reg, right: opnd(b)))
      _, _ => return MadeCmp(state: bug(s, "Int jako długa liczba"), value: KnownCmp(value: false))
  m = finite(c, s, a)
  x = m.value
  n = finite(c, m.state, b)
  y = n.value
  return MadeCmp(state: n.state, value: FloatCmp(cc: float_cc(cc), left: x, right: y))

fn compare_known(op: String, x: Int, y: Int) -> Bool
  match op
    "==" => return x == y
    "<" => return x < y
    "<=" => return x <= y
    ">" => return x > y
    _ => return x >= y

// Po porównaniu ułamków „mniejsze” to inne znaczniki niż po porównaniu liczb całkowitych.
fn float_cc(cc: Compare) -> Compare
  match cc
    CcLt => return CcMi
    CcLe => return CcLs
    _ => return cc

// Tekst wobec jednego znaku: pierwszy bajt, a gdy jest ten sam, to czy jest coś dalej.
// expr.rs:1020
fn by_first(s: Low, cc: Compare, v: Val, char: Int) -> MadeCmp
  w = mem(s, v)
  m = w.value
  r = next_reg(w.state)
  size = r + 1
  b = r + 2
  short = next_label(w.state)
  long = short + 1
  end = short + 2
  var g = labels(new_int(new_int(new_int(w.state))), 3)
  g = ins(g, Load(size: SizeB, d: size, at: past(m, 15)))
  g = start(br(g, CcLo, size, Imm(value: 16), short, long), long)
  g = ins(g, Load(size: SizeX, d: r, at: m))
  g = jmp(ins(g, Load(size: SizeB, d: b, at: RegAt(reg: r, offset: 0))), end)
  // Pusty tekst ma w tym miejscu 0.
  g = jmp(ins(start(g, short), Load(size: SizeB, d: b, at: m)), end)
  g = done(start(g, end), v)
  if cc is CcLt || cc is CcGe
    return MadeCmp(state: g, value: IntCmp(cc: cc, left: b, right: Imm(value: char)))
  more = next_reg(g)
  g = int_ins(g, SetIf(cc: CcNe, d: more, left: size, right: Imm(value: 1)))
  g = int_ins(g, IntOp(op: AluAdd, d: more + 1, left: b, right: InReg(reg: b)))
  g = int_ins(g, IntOp(op: AluAdd, d: more + 2, left: more + 1, right: InReg(reg: more)))
  return MadeCmp(state: g, value: IntCmp(cc: cc, left: more + 2, right: Imm(value: 2 * char)))

// expr.rs:1045
fn by_order(c: Ctx, s: Low, cc: Compare, a: Val, b: Val) -> MadeCmp
  if a.kind is KText && b.kind is KText
    x = str_addr(s, a)
    left = x.value
    y = str_addr(x.state, b)
    right = y.value
    g = call_r(c, y.state, "s_cmp", [left, right])
    r = last_reg(g)
    return MadeCmp(state: done(done(g, b), a), value: IntCmp(cc: cc, left: r, right: Imm(value: 0)))
  x = seen(c, s, a)
  first = x.value
  left = x.address
  y = seen(c, x.state, b)
  second = y.value
  right = y.address
  g = try_call(c, y.state, "v_cmp", [left, right])
  r = last_reg(g)
  return MadeCmp(state: done(done(g, second), first), value: IntCmp(cc: cc, left: r, right: Imm(value: 0)))

// expr.rs:1063
fn finite(c: Ctx, s: Low, v: Val) -> MadeInt
  m = coerce(c, s, v, KFloat)
  x = m.value
  r = float_reg(x)
  if not x.raw
    return MadeInt(state: m.state, value: r)
  clean = clean_id(m.state)
  return MadeInt(state: ins(risk(m.state), CheckFloat(reg: r, clean: clean)), value: r)

// expr.rs:1072
fn is_text(c: Ctx, s: Low, v: Val, t: String) -> MadeCmp
  w = words(t)
  if v.kind is KText && len(w) == 2
    return is_word(c, s, v, t, w)
  return is_text_equal(c, s, v, t)

fn is_text_equal(c: Ctx, s: Low, v: Val, t: String) -> MadeCmp
  m = text(s, t)
  k = m.value
  return equal(c, m.state, v, k)

// expr.rs:1080
fn leaked(id: Int, shapes: List<TypeExpr>) -> PlacedType
  return placed(UnionType(alts: shapes), "try" + to_string(id))

// expr.rs:1083
fn is_word(c: Ctx, s: Low, v: Val, t: String, w: List<Operand>) -> MadeCmp
  if v.kind is not KText
    return is_text_equal(c, s, v, t)
  p = mem(s, v)
  m = p.value
  var g = p.state
  r = next_reg(g)
  if t == ""
    g = int_ins(g, Load(size: SizeB, d: r, at: past(m, 15)))
    return MadeCmp(state: done(g, v), value: IntCmp(cc: CcEq, left: r, right: Imm(value: 0)))
  g = is_word_half(g, past(m, 0), at(w, 0))
  g = is_word_half(g, past(m, 8), at(w, 1))
  g = int_ins(g, IntOp(op: AluOr, d: r + 4, left: r + 1, right: InReg(reg: r + 3)))
  return MadeCmp(state: done(g, v), value: IntCmp(cc: CcEq, left: r + 4, right: Imm(value: 0)))

fn is_word_half(s: Low, m: Memory, w: Operand) -> Low
  a = next_reg(s)
  g = ins(new_int(new_int(s)), Load(size: SizeX, d: a, at: m))
  return ins(g, IntOp(op: AluXor, d: a + 1, left: a, right: w))

// expr.rs:1108
fn equal_arm(c: Ctx, s: Low, a: Val, b: Val) -> MadeCmp
  found = arms_of(s.kinds, a.kind).filter(k => k == b.kind || is_list(k) && is_list(b.kind))
  if len(found) == 0
    return MadeCmp(state: done(done(s, b), a), value: KnownCmp(value: false))
  arm = at(found, 0)
  o = opnd(a)
  p = reg_of(s, o)
  var g = arm_of(reg(s, o), p)
  r = last_reg(g)
  m = arm_rep(c, g, arm)
  number = m.value
  g = m.state
  if is_one(arm)
    return MadeCmp(state: done(g, a), value: IntCmp(cc: CcEq, left: r, right: Imm(value: number)))
  out = next_reg(g)
  g = int_ins(g, LoadInt(d: out, value: 0))
  look = next_label(g)
  yes = look + 1
  end = look + 2
  g = start(br(labels(g, 3), CcEq, r, Imm(value: number), look, end), look)
  i = inside(g, p, arm)
  x = i.value
  e = equal(c, i.state, x, (b with tok: 0))
  same = e.value
  g = start(jump(e.state, same, yes, end), yes)
  g = start(jmp(ins(g, LoadInt(d: out, value: 1)), end), end)
  return MadeCmp(state: done(done(g, b), a), value: IntCmp(cc: CcNe, left: out, right: Imm(value: 0)))

// expr.rs:1138
fn equal(c: Ctx, s: Low, a: Val, b: Val) -> MadeCmp
  if a.kind is KNever
    m = coerce(c, s, a, b.kind)
    x = m.value
    return equal_sides(c, m.state, x, b)
  if b.kind is KNever
    m = coerce(c, s, b, a.kind)
    y = m.value
    return equal_sides(c, m.state, a, y)
  return equal_sides(c, s, a, b)

fn equal_sides(c: Ctx, s: Low, a: Val, b: Val) -> MadeCmp
  if is_union(b.kind) && not is_union(a.kind)
    return equal_kinds(c, s, b, a)
  return equal_kinds(c, s, a, b)

fn equal_kinds(c: Ctx, s: Low, a: Val, b: Val) -> MadeCmp
  if is_one(a.kind) && is_one(b.kind)
    return MadeCmp(state: s, value: KnownCmp(value: a.kind == b.kind))
  if is_union(a.kind) && not has_arm(s.kinds, a.kind, KDyn) && equal_plain(s, a.kind, b.kind)
    return equal_arm(c, s, a, b)
  match a.kind, b.kind
    KBool, KBool => return equal_regs(s, a, b)
    KNever, KNever => return equal_regs(s, a, b)
    KText, KText => return equal_call(c, s, a, b, "s_eq", false)
    KDyn, KText => return equal_call(c, s, a, b, "v_str", false)
    KText, KDyn => return equal_call(c, s, a, b, "v_str", true)
    _, _ => _ = s
  narrow_a = fits(s.kinds, a.kind, b.kind)
  if (narrow_a || fits(s.kinds, b.kind, a.kind)) && (a.kind is KBytes || is_list(a.kind) || is_rec(a.kind) || is_union(a.kind))
    var k = a.kind
    if narrow_a
      k = b.kind
    m = el(c, s, k)
    number = m.value
    x = str_addr(m.state, a)
    left = x.value
    y = str_addr(x.state, b)
    right = y.value
    return equal_end(call_b(c, y.state, "same", [left, right, Imm(value: number)]), a, b)
  x = seen(c, s, a)
  first = x.value
  left = x.address
  y = seen(c, x.state, b)
  second = y.value
  right = y.address
  return equal_end(call_b(c, y.state, "v_eq", [left, right]), first, second)

// Czy wartość rodzaju k może być tylko jednym członem unii.
fn equal_plain(s: Low, union: Kind, k: Kind) -> Bool
  match k
    KUnion => return false
    KDyn => return false
    KFloat => return false
    KInt => return not has_arm(s.kinds, union, KFloat)
    _ => return true

fn equal_regs(s: Low, a: Val, b: Val) -> MadeCmp
  o = opnd(a)
  return MadeCmp(state: reg(s, o), value: IntCmp(cc: CcEq, left: reg_of(s, o), right: opnd(b)))

fn equal_call(c: Ctx, s: Low, a: Val, b: Val, name: String, turned: Bool) -> MadeCmp
  x = str_addr(s, a)
  left = x.value
  y = str_addr(x.state, b)
  right = y.value
  var args = [left, right]
  if turned
    args = [right, left]
  return equal_end(call_b(c, y.state, name, args), a, b)

fn equal_end(s: Low, a: Val, b: Val) -> MadeCmp
  r = last_reg(s)
  return MadeCmp(state: done(done(s, b), a), value: IntCmp(cc: CcNe, left: r, right: Imm(value: 0)))

// expr.rs:1195
fn pair_num(c: Ctx, s: Low, l: Expr, r: Expr) -> MadePair
  m = ex(c, s, l)
  var a = m.value
  var g = m.state
  if a.tok == 0 && not is_scalar(a.kind) && not a.konst && upset(g, l, [r], [0], 0)
    p = pin(c, g, a)
    a = p.value
    g = p.state
  if a.raw
    k = calm(c, g, r)
    quiet = k.value
    g = k.state
    if not quiet
      p = sure(g, a)
      a = p.value
      g = p.state
  n = ex(c, g, r)
  b = n.value
  return MadePair(state: n.state, left: a, right: b)

// expr.rs:1206
fn calm(c: Ctx, s: Low, e: Expr) -> MadeBool
  match e.kind
    IntLit => return MadeBool(state: s, value: true)
    FloatLit => return MadeBool(state: s, value: true)
    Ident n =>
      i = find(s, n.name)
      return MadeBool(state: s, value: i >= 0 && is_num(var_at(s, i).kind))
    Binary b =>
      if b.op != "+" && b.op != "-" && b.op != "*"
        return MadeBool(state: s, value: false)
      return calm_both(c, s, b.left, b.right)
    FieldOf => return floaty(c, s, e)
    _ => return MadeBool(state: s, value: false)

fn calm_both(c: Ctx, s: Low, l: Expr, r: Expr) -> MadeBool
  a = calm(c, s, l)
  if not a.value
    return a
  b = calm(c, a.state, r)
  if not b.value
    return b
  f = floaty(c, b.state, l)
  if f.value
    return f
  return floaty(c, f.state, r)

// expr.rs:1218
fn floaty(c: Ctx, s: Low, e: Expr) -> MadeBool
  m = plain(c, s, e)
  yes = m.value is KFloat
  return MadeBool(state: m.state, value: yes)

// expr.rs:1221
fn plain(c: Ctx, s: Low, e: Expr) -> MadeMaybeKind
  match e.kind
    FloatLit => return MadeMaybeKind(state: s, value: KFloat)
    Ident n =>
      i = find(s, n.name)
      if i < 0
        return MadeMaybeKind(state: s, value: NoKind)
      return MadeMaybeKind(state: s, value: var_at(s, i).kind)
    FieldOf f => return plain_field(c, s, f.object, f.name)
    Binary b =>
      if b.op != "+" && b.op != "-" && b.op != "*"
        return MadeMaybeKind(state: s, value: NoKind)
      l = plain(c, s, b.left)
      left = l.value is KFloat
      r = plain(c, l.state, b.right)
      if left || r.value is KFloat
        return MadeMaybeKind(state: r.state, value: KFloat)
      return MadeMaybeKind(state: r.state, value: NoKind)
    _ => return MadeMaybeKind(state: s, value: NoKind)

fn plain_field(c: Ctx, s: Low, object: Expr, name: String) -> MadeMaybeKind
  m = plain(c, s, object)
  match m.value
    NoKind => return m
    Kind k =>
      f = rec_field(c, m.state, k, name)
      match f.value
        NoField => return MadeMaybeKind(state: f.state, value: NoKind)
        LayoutField x => return MadeMaybeKind(state: f.state, value: x.kind)

// expr.rs:1237
fn arith(c: Ctx, s: Low, op: String, a: Val, b: Val) -> MadeVal
  if a.kind is KInt && b.kind is KInt
    return ints(s, op, a, b)
  float = a.kind is KFloat || b.kind is KFloat
  if float && op != "%" && is_num(a.kind) && is_num(b.kind)
    return floats(c, s, op, a, b)
  m = dyn_call(c, s, arith_help(op), [a, b])
  if not float
    return m
  v = m.value
  return coerce(c, m.state, v, KFloat)

fn arith_help(op: String) -> String
  match op
    "+" => return "v_add"
    "-" => return "v_sub"
    "*" => return "v_mul"
    "/" => return "v_div"
    _ => return "v_rem"

// expr.rs:1255
fn floats(c: Ctx, s: Low, op: String, a: Val, b: Val) -> MadeVal
  m = coerce(c, s, a, KFloat)
  var left = m.value
  n = coerce(c, m.state, b, KFloat)
  var right = n.value
  var g = n.state
  if op == "/"
    p = sure(g, left)
    left = p.value
    q = sure(p.state, right)
    right = q.value
    g = q.state
  x = float_reg(left)
  y = float_reg(right)
  if op == "/" && not nonzero(b)
    z = next_reg(g)
    g = new_int(float_ins(g, LoadFloat(d: z, value: 0.0)))
    g = ins(g, FloatSetIf(cc: CcEq, d: z + 1, left: y, right: z))
    clean = clean_id(g)
    g = ins(risk(g), Trap(cc: CcNe, left: z + 1, right: Imm(value: 0), why: WhyDiv, clean: clean))
  d = next_reg(g)
  g = float_ins(g, FloatBin(op: float_op(op), d: d, left: x, right: y))
  neg0 = op == "*" || op == "/" || left.neg0 && (op == "-" || right.neg0)
  return MadeVal(state: g, value: (new_val(KFloat, AtFloat(reg: d), 0) with raw: true, neg0: neg0))

// Czy to znana liczba całkowita różna od zera.
fn nonzero(v: Val) -> Bool
  match v.at
    AtOperand o =>
      match o.value
        Imm n => return n.value != 0
        _ => return false
    _ => return false

fn float_op(op: String) -> FloatOp
  match op
    "+" => return FloatAdd
    "-" => return FloatSub
    "*" => return FloatMul
    _ => return FloatDiv

// expr.rs:1279
fn neg(c: Ctx, s: Low, v: Val) -> MadeVal
  match v.kind
    KInt =>
      match opnd(v)
        Imm n => return MadeVal(state: s, value: num_val(-n.value))
        InReg r =>
          z = next_reg(s)
          g = int_ins(reg(s, Imm(value: 0)), IntOp(op: AluSub, d: z + 1, left: z, right: r))
          return MadeVal(state: g, value: within(int_val(z + 1), -v.hi, -v.lo))
        WideImm => return MadeVal(state: bug(s, "Int jako długa liczba"), value: never_val())
    KFloat =>
      z = next_reg(s)
      g = float_ins(flt(s, 0.0).state, FloatBin(op: FloatSub, d: z + 1, left: z, right: float_reg(v)))
      return MadeVal(state: g, value: (new_val(KFloat, AtFloat(reg: z + 1), 0) with raw: v.raw))
    _ => return dyn_call(c, s, "v_neg", [v])

// expr.rs:1297
fn ints(s: Low, op: String, a: Val, b: Val) -> MadeVal
  if op == "/" || op == "%"
    return int_split(s, op == "/", a, b)
  e = int_edges(op, a, b)
  x = opnd(a)
  y = opnd(b)
  if x is Imm && y is Imm && not e.low && not e.high
    return MadeVal(state: s, value: num_val(e.lo))
  if x is Imm && op != "-"
    return int_bin(s, op, y, x, e)
  return int_bin(s, op, x, y, e)

fn int_bin(s: Low, op: String, x: Operand, y: Operand, e: Edges) -> MadeVal
  r = reg_of(s, x)
  var g = reg(s, x)
  d = next_reg(g)
  g = new_int(g)
  if e.far
    clean = clean_id(g)
    g = ins(risk(g), MulCheck(d: d, left: r, right: y, clean: clean))
    // Iloczyn mieści się w 64 bitach, ale Int jest węższy.
    return MadeVal(state: in_range(g, d, true, true), value: int_val(d))
  g = ins(g, IntOp(op: int_op(op), d: d, left: r, right: y))
  if e.low || e.high
    g = in_range(g, d, e.low, e.high)
  return MadeVal(state: g, value: within(int_val(d), e.lo, e.hi))

fn int_op(op: String) -> Alu
  match op
    "+" => return AluAdd
    "-" => return AluSub
    _ => return AluMul

// Dzielenie i reszta.
fn int_split(s: Low, divides: Bool, a: Val, b: Val) -> MadeVal
  x = opnd(a)
  y = opnd(b)
  r = reg_of(s, x)
  var g = reg(s, x)
  if not nonzero(b) && b.lo <= 0 && b.hi >= 0
    q = reg_of(g, y)
    g = reg(g, y)
    var cause = WhyRem(reg: r) as Why
    if divides
      cause = WhyDiv
    clean = clean_id(g)
    g = ins(risk(g), Trap(cc: CcEq, left: q, right: Imm(value: 0), why: cause, clean: clean))
  d = next_reg(g)
  if divides
    g = int_ins(g, IntOp(op: AluDiv, d: d, left: r, right: y))
  else
    g = int_ins(g, IntOp(op: AluRem, d: d, left: r, right: y))
  m = split_limit(divides, a, b)
  var lo = -m
  if a.lo >= 0 && (not divides || b.lo >= 0)
    lo = 0
  return MadeVal(state: g, value: within(int_val(d), lo, m))

// Największa możliwa wartość bezwzględna ilorazu albo reszty.
fn split_limit(divides: Bool, a: Val, b: Val) -> Int
  m = biggest(a)
  if divides
    if nonzero(b)
      return m / abs(b.lo)
    return m
  return smaller(m, larger(biggest(b), 1) - 1)

fn biggest(v: Val) -> Int
  return larger(abs(v.lo), abs(v.hi))

fn smaller(a: Int, b: Int) -> Int
  if a < b
    return a
  return b

fn larger(a: Int, b: Int) -> Int
  if a > b
    return a
  return b

// Jeden koniec zakresu. over: leży poza Int, więc n to najbliższa liczba, która się mieści. far: nie mieści się
// też w 64 bitach.
type Edge
  n: Int
  over: Bool
  far: Bool

type Edges
  lo: Int
  hi: Int
  low: Bool
  high: Bool
  far: Bool

// Zakres sumy, różnicy albo iloczynu. Rust liczy go na 128 bitach.
fn int_edges(op: String, a: Val, b: Val) -> Edges
  if op == "+"
    return edges_of([edge_sum(a.lo, b.lo), edge_sum(a.hi, b.hi)])
  if op == "-"
    return edges_of([edge_sum(a.lo, -b.hi), edge_sum(a.hi, -b.lo)])
  return edges_of([edge_product(a.lo, b.lo), edge_product(a.lo, b.hi), edge_product(a.hi, b.lo), edge_product(a.hi, b.hi)])

fn edges_of(all: List<Edge>) -> Edges
  first = at(all, 0)
  var out = Edges(lo: first.n, hi: first.n, low: false, high: false, far: false)
  for e in all
    out = Edges(lo: smaller(out.lo, e.n), hi: larger(out.hi, e.n), low: out.low || e.over && e.n < 0, high: out.high || e.over && e.n > 0, far: out.far || e.far)
  return out

fn edge_sum(a: Int, b: Int) -> Edge
  top = facts.max_safe()
  if b > 0 && a > top - b
    return Edge(n: top, over: true, far: false)
  if b < 0 && a < -top - b
    return Edge(n: -top, over: true, far: false)
  return Edge(n: a + b, over: false, far: false)

fn edge_product(a: Int, b: Int) -> Edge
  top = facts.max_safe()
  if a == 0 || abs(b) <= top / abs(a)
    return Edge(n: a * b, over: false, far: false)
  // Float zaokrągla iloczyn, a o tym, po której stronie 2^63 leży, rozstrzygają najniższe bity.
  size = abs(to_float(a) * to_float(b))
  limit = 9223372036854775808.0
  under = abs(a) % 67108864 * (abs(b) % 67108864) % 67108864
  if (a > 0) == (b > 0)
    return Edge(n: top, over: true, far: size > limit || size == limit && under <= 1024)
  return Edge(n: -top, over: true, far: size > limit || size == limit && under > 0 && under <= 1024)

// expr.rs:1355
fn plus(c: Ctx, s: Low, e: Expr) -> MadeVals
  match e.kind
    Binary x =>
      if x.op == "+"
        return plus_sides(c, s, x.left, x.right)
    _ => _ = e
  return plus_one(ex(c, s, e))

fn plus_one(m: MadeVal) -> MadeVals
  v = m.value
  return MadeVals(state: m.state, value: [v])

fn plus_sides(c: Ctx, s: Low, l: Expr, r: Expr) -> MadeVals
  if moves.right_first(l, r)
    m = right_side(c, s, r)
    b = m.value
    w = ex(c, (m.state with stay_expr: -1, stay_var: -1), l)
    a = w.value
    return plus_one(append_list(c, w.state, a, b))
  m = plus(c, s, l)
  got = m.value
  p = plus_kept(c, m.state, l, r, got)
  vs = p.value
  if at(vs, 0).kind is not KText
    w = right_side(c, p.state, r)
    b = w.value
    return plus_one(append_list(c, w.state, at(vs, len(vs) - 1), b))
  w = ex(c, p.state, r)
  b = w.value
  if b.kind is KText && len(vs) < 16
    return MadeVals(state: w.state, value: vs + [b])
  o = glue(c, w.state, vs, grows(l))
  a = o.value
  if b.kind is KText
    return MadeVals(state: o.state, value: [a, b])
  return plus_one(arith(c, o.state, "+", a, b))

// Kawałki z lewej strony, których prawa strona już nie zmieni.
fn plus_kept(c: Ctx, s: Low, l: Expr, r: Expr, vs: List<Val>) -> MadeVals
  var g = s
  if len(vs) > 1
    if not upset(g, l, [r], [0], 0)
      return MadeVals(state: g, value: vs)
    var all = []
    for v in vs
      p = pin(c, g, v)
      x = p.value
      g = p.state
      all = all + [x]
    return MadeVals(state: g, value: all)
  var v = at(vs, 0)
  if v.tok == 0 && not is_scalar(v.kind) && not v.konst && upset(g, l, [r], [0], 0)
    p = pin(c, g, v)
    v = p.value
    g = p.state
  if v.raw
    m = calm(c, g, r)
    quiet = m.value
    g = m.state
    if not quiet
      w = sure(g, v)
      v = w.value
      g = w.state
  return MadeVals(state: g, value: [v])

// expr.rs:1392
fn glue(c: Ctx, s: Low, vs: List<Val>, grows_on: Bool) -> MadeVal
  first = at(vs, 0)
  if s.stay_var >= 0 && first.tok == 0 && first.at == var_at(s, s.stay_var).at
    m = take_var(c, (s with stay_expr: -1, stay_var: -1), s.stay_var)
    a = m.value
    return glue_parts(c, m.state, a, vs, grows_on)
  return glue_parts(c, s, first, vs, grows_on)

// Skleja kawałki vs, z których pierwszy to a.
fn glue_parts(c: Ctx, s: Low, a: Val, vs: List<Val>, grows_on: Bool) -> MadeVal
  if len(vs) == 1
    return MadeVal(state: s, value: a)
  rest = glue_rest(vs)
  if grows_on && a.tok != 0
    return MadeVal(state: grow(c, s, a, rest), value: a)
  t = parts_table(s, [a] + rest)
  table = t.address
  var g = temp(t.state, KText)
  to = last_place(g)
  o = addr_of(g, to)
  g = call(c, addr(g, to), "s_cat", [o, table, Imm(value: len(vs))])
  m = owned(c, g, KText, AtMemory(at: to))
  v = m.value
  return MadeVal(state: done(all_done(m.state, rest), a), value: v)

fn glue_rest(vs: List<Val>) -> List<Val>
  var out = []
  var i = 1
  while i < len(vs)
    out = out + [at(vs, i)]
    i = i + 1
  return out

// expr.rs:1418
fn grow(c: Ctx, s: Low, a: Val, vs: List<Val>) -> Low
  m = str_addr(s, a)
  to = m.value
  if len(vs) == 1
    p = str_addr(m.state, at(vs, 0))
    from = p.value
    return all_done(call(c, p.state, "s_one", [to, from]), vs)
  t = parts_table(m.state, vs)
  table = t.address
  return all_done(call(c, t.state, "s_add", [to, table, Imm(value: len(vs))]), vs)

// expr.rs:1432 (table)
fn parts_table(s: Low, vs: List<Val>) -> MadeOut
  size = 8 * len(vs)
  var g = temp_place(s, size + size % 16)
  tab = last_place(g)
  var offset = 0
  for v in vs
    m = str_addr(g, v)
    a = m.value
    g = ins(m.state, Store(size: SizeX, value: a, at: past(tab, offset)))
    offset = offset + 8
  a = addr_of(g, tab)
  return MadeOut(state: addr(g, tab), at: tab, address: a)

// expr.rs:1441 (right)
fn right_side(c: Ctx, s: Low, r: Expr) -> MadeRight
  match r.kind
    ListLit l =>
      if len(l.items) >= 1 && len(l.items) <= 4
        m = in_order(c, s, l.items)
        vs = m.value
        return MadeRight(state: m.state, value: ItemsRight(items: vs))
    _ => _ = r
  m = ex(c, s, r)
  v = m.value
  return MadeRight(state: m.state, value: OneRight(value: v))

// expr.rs:1450 (append)
fn append_list(c: Ctx, s: Low, a: Val, b: Right) -> MadeVal
  match b
    OneRight x => return append_list_one(c, s, a, x.value)
    ItemsRight x => return append_list_items(c, s, a, x.items)

fn append_list_one(c: Ctx, s: Low, a: Val, b: Val) -> MadeVal
  if a.kind is KBytes && b.kind is KBytes
    m = dyn_call(c, s, "v_add", [a, b])
    v = m.value
    return coerce(c, m.state, v, KBytes)
  if not (is_list(a.kind) && is_list(b.kind))
    return arith(c, s, "+", a, b)
  j = join_kinds(s, a.kind, b.kind)
  k = j.value
  e = el(c, j.state, item_kind(k))
  number = e.value
  m = coerce(c, e.state, a, k)
  x = m.value
  n = coerce(c, m.state, b, k)
  y = n.value
  p = own_val(c, n.state, x)
  xs = p.value
  q = own_val(c, p.state, y)
  ys = q.value
  t = own(c, q.state, xs)
  left = t.value
  w = own(c, t.state, ys)
  right = w.value
  g = call_r(c, w.state, "l_cat", [append_list_opnd(left), append_list_opnd(right), Imm(value: number)])
  return owned(c, g, k, AtOperand(value: InReg(reg: last_reg(g))))

fn append_list_opnd(a: At) -> Operand
  match a
    AtOperand o => return o.value
    _ => return Imm(value: 0)

fn append_list_items(c: Ctx, s: Low, a: Val, vs: List<Val>) -> MadeVal
  var g = s
  var k = KNever as Kind
  for v in vs
    j = join_kinds(g, k, v.kind)
    k = j.value
    g = j.state
  if not is_list(a.kind)
    m = new_list(c, g, k, vs)
    b = m.value
    return arith(c, m.state, "+", a, b)
  j = join_kinds(g, a.kind, list_kind(g.kinds, k))
  k = j.value
  item = item_kind(k)
  m = coerce(c, j.state, a, k)
  xs = m.value
  g = m.state
  var all = []
  for v in vs
    p = coerce(c, g, v, item)
    x = p.value
    q = sure(p.state, x)
    y = q.value
    g = q.state
    all = all + [y]
  o = own(c, g, xs)
  from = append_list_opnd(o.value)
  var l = reg_of(o.state, from)
  e = el(c, reg(o.state, from), item)
  number = e.value
  g = e.state
  for v in all
    // Dopisanie nie może się nie udać, więc między własnością a zapisem nie ma błędów.
    p = own(c, g, v)
    x = p.value
    q = push(c, p.state, l, x, item, number)
    l = q.value
    g = q.state
  return owned(c, g, k, AtOperand(value: InReg(reg: l)))

// expr.rs:1493
fn push(c: Ctx, s: Low, l: Int, a: At, k: Kind, number: Int) -> MadeInt
  r = next_reg(s)
  var g = int_ins(s, Move(d: r, from: l))
  one = next_label(g)
  room = one + 1
  slow = one + 2
  end = one + 3
  g = list_len(start(if_only(labels(g, 4), l, one, slow), one), l)
  n = last_reg(g)
  cap = n + 1
  g = int_ins(g, Load(size: SizeX, d: cap, at: RegAt(reg: l, offset: 16)))
  g = items_at(start(br(g, CcLt, n, InReg(reg: cap), room, slow), room), l)
  m = elem_at(g, last_reg(g), n, k)
  to = m.value
  g = store(m.state, a, k, to)
  size = next_reg(g)
  g = int_ins(g, IntOp(op: AluAdd, d: size, left: n, right: Imm(value: 1)))
  g = ins(g, Store(size: SizeX, value: InReg(reg: size), at: RegAt(reg: l, offset: 32)))
  g = start(jmp(g, end), slow)
  p = cell_at(g, new_val(k, a, 0))
  from = p.value
  x = addr_of(p.state, from)
  g = call_r(c, addr(p.state, from), "l_push", [InReg(reg: l), x, Imm(value: number)])
  g = ins(g, Move(d: r, from: last_reg(g)))
  return MadeInt(state: start(jmp(g, end), end), value: r)

// expr.rs:1528
fn elem_at(s: Low, p: Int, i: Int, k: Kind) -> MadeMemory
  o = next_reg(s)
  a = o + 1
  var from = i
  var shift = 0
  var g = new_int(new_int(s))
  while shift_left(1, shift) < step_of(k)
    shift = shift + 1
  if shift > 0
    g = ins(g, IntOp(op: AluShl, d: o, left: i, right: Imm(value: shift)))
    from = o
  g = ins(g, IntOp(op: AluAdd, d: a, left: p, right: InReg(reg: from)))
  return MadeMemory(state: g, value: RegAt(reg: a, offset: 0))

// expr.rs:1540
fn op_cc(op: String) -> Compare
  match op
    "==" => return CcEq
    "!=" => return CcNe
    "<" => return CcLt
    "<=" => return CcLe
    ">" => return CcGt
    _ => return CcGe

// expr.rs:1550
fn flip(cc: Compare) -> Compare
  match cc
    CcLt => return CcGt
    CcLe => return CcGe
    CcGt => return CcLt
    CcGe => return CcLe
    _ => return cc

// Czy `a + b + c` zaczyna się od zmiennej, do której program może dopisywać dalej.
// expr.rs:1561
fn grows(e: Expr) -> Bool
  match e.kind
    Binary x =>
      if x.op == "+"
        return grows(x.left)
      return false
    k => return k is Ident
